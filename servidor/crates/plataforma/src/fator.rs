//! O segundo passo de quem entra na plataforma. Aqui ninguém escolhe: sem ele não há sessão, nenhum aparelho é de
//! confiança e não há como desligar. Quem perdeu o celular e as reservas volta por `silvea plataforma`, no servidor.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Method, header},
    response::IntoResponse,
};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::Corpo,
    fator::{self, Digitado, Guardado},
    medidas::aparelho,
    novo_id,
    sessao::{exige_marca, novo_token, resume},
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    Casa,
    entrar::{HORAS, cookie},
    quem::{no_painel, origem},
};

fn assunto(usuario: Uuid) -> String {
    format!("fator/plataforma/{usuario}")
}

async fn do_passe(tx: &mut Tx, passe: &str) -> Resposta<(Uuid, String)> {
    sqlx::query_as(
        "select u.id, u.email from plataforma_passes p join plataforma_usuarios u on u.id = p.usuario_id and u.ativo \
           and sha256(convert_to(u.senha_hash, 'UTF8')) = p.senha_resumo \
         where p.token_hash = $1 and p.expira_em > now()",
    )
    .bind(resume(passe).as_slice())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| Erro::invalido("passe_vencido", "Passou do tempo. Digite a senha de novo."))
}

#[derive(Deserialize)]
pub struct Ligar {
    passe: String,
}

pub async fn liga(State(casa): State<Casa>, h: HeaderMap, Corpo(e): Corpo<Ligar>) -> Resposta<Json<Value>> {
    no_painel(&casa, &h)?;
    exige_marca(&Method::POST, &h)?;
    let mut tx = casa.tx().await?;
    let (id, email) = do_passe(&mut tx, &e.passe).await?;
    let segredo = fator::novo_segredo()?;
    let fez = sqlx::query(
        "insert into plataforma_fatores as f (usuario_id, segredo) values ($1, $2) on conflict (usuario_id) do update \
           set segredo = excluded.segredo, erros = 0, trancas = 0, preso_ate = null, ultimo_passo = 0 where f.ligado_em is null",
    )
    .bind(id)
    .bind(casa.app.cofre()?.fecha(&assunto(id), &segredo)?)
    .execute(&mut *tx)
    .await?;
    if fez.rows_affected() == 0 {
        return Err(Erro::conflito("fator_ligado", "O segundo fator já está ligado."));
    }
    tx.commit().await?;
    Ok(Json(json!({
        "otpauth": fator::otpauth("Silvea plataforma", &email, &segredo), "segredo": fator::base32(&segredo),
    })))
}

#[derive(Deserialize)]
pub struct ComCodigo {
    passe: String,
    codigo: String,
}

/// O que o código mudou: ligou agora, ou foi por reserva.
pub struct Passou {
    ligou: bool,
    reserva: bool,
}

pub async fn confere(casa: &Casa, tx: &mut Tx, id: Uuid, digitado: &str) -> Resposta<Result<Passou, Erro>> {
    let lido = match fator::le(digitado) {
        Ok(l) => l,
        Err(e) => return Ok(Err(e)),
    };
    let g: Guardado = sqlx::query_as(
        "select segredo, ligado_em is not null as ligado, ultimo_passo, erros, trancas, \
                ceil(extract(epoch from preso_ate - now()))::bigint as preso from plataforma_fatores \
         where usuario_id = $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| Erro::conflito("fator_desligado", "Ligue o segundo fator antes."))?;
    if let Err(e) = g.solto() {
        return Ok(Err(e));
    }
    let cofre = casa.app.cofre()?;
    let (passo, reserva) = match lido {
        Digitado::Codigo(c) => {
            let s = cofre.abre(&assunto(id), &g.segredo)?;
            (fator::confere(&s, &c, OffsetDateTime::now_utc().unix_timestamp(), g.ultimo_passo), false)
        }
        Digitado::Reserva(r) => {
            let n = sqlx::query(
                "update plataforma_reservas set usada_em = now() where usuario_id = $1 and resumo = any($2) and usada_em is null",
            )
            .bind(id)
            .bind(cofre.resumos(&assunto(id), &r))
            .execute(&mut **tx)
            .await?;
            ((n.rows_affected() == 1 && g.ligado).then_some(g.ultimo_passo), true)
        }
    };
    let (erros, trancas, preso) = if passo.is_some() { (0, 0, None) } else { g.errou() };
    sqlx::query(
        "update plataforma_fatores set erros = $2, trancas = $3, preso_ate = now() + make_interval(secs => $4::float8), \
           ultimo_passo = coalesce($5, ultimo_passo), \
           ligado_em = case when $5 is null then ligado_em else coalesce(ligado_em, now()) end where usuario_id = $1",
    )
    .bind(id)
    .bind(erros)
    .bind(trancas)
    .bind(preso)
    .bind(passo)
    .execute(&mut **tx)
    .await?;
    Ok(match (passo, preso) {
        (Some(_), _) => Ok(Passou { ligou: !g.ligado, reserva }),
        (None, Some(segundos)) => Err(Erro::MuitasTentativas { segundos }),
        (None, None) => Err(fator::errado()),
    })
}

pub async fn codigo(
    State(casa): State<Casa>,
    h: HeaderMap,
    Corpo(e): Corpo<ComCodigo>,
) -> Resposta<impl IntoResponse> {
    no_painel(&casa, &h)?;
    exige_marca(&Method::POST, &h)?;
    let mut tx = casa.tx().await?;
    let (id, _) = do_passe(&mut tx, &e.passe).await?;
    let passou = match confere(&casa, &mut tx, id, &e.codigo).await? {
        Ok(p) => p,
        Err(e) => {
            // O erro só conta se a transação fechar.
            tx.commit().await?;
            return Err(e);
        }
    };
    let mut novas = None;
    if passou.ligou {
        let l = fator::reservas()?;
        let cofre = casa.app.cofre()?;
        let resumos: Vec<Vec<u8>> = l
            .iter()
            .filter_map(|r| cofre.resumos(&assunto(id), &r.replace('-', "")).into_iter().next())
            .collect();
        sqlx::query("insert into plataforma_reservas (usuario_id, resumo) select $1, unnest($2::bytea[])")
            .bind(id)
            .bind(resumos)
            .execute(&mut *tx)
            .await?;
        novas = Some(l);
    }
    let (token, resumo) = novo_token()?;
    let restam: i64 = sqlx::query_scalar(
        "with gasto as (delete from plataforma_passes where usuario_id = $2), \
              limpa as (delete from plataforma_sessoes where expira_em < now()), \
              s as (insert into plataforma_sessoes (token_hash, usuario_id, expira_em, origem, aparelho) \
                    values ($1, $2, now() + make_interval(hours => $3), $6, $7) returning usuario_id), \
              h as (insert into plataforma_historico (id, usuario_id, acao, origem, aparelho) \
                    select unnest($4::uuid[]), usuario_id, unnest($5::text[]), $6, $7 from s) \
         select count(*) from plataforma_reservas where usuario_id = $2 and usada_em is null",
    )
    .bind(resumo.as_slice())
    .bind(id)
    .bind(HORAS)
    .bind(if passou.ligou { vec![novo_id(), novo_id()] } else { vec![novo_id()] })
    .bind(match (passou.ligou, passou.reserva) {
        (true, _) => vec!["ligou_fator", "entrou"],
        (_, true) => vec!["entrou_com_reserva"],
        _ => vec!["entrou"],
    })
    .bind(origem(&h))
    .bind(aparelho(&h))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let c = cookie(&casa, &token, i64::from(HORAS) * 3600)?;
    Ok(([(header::SET_COOKIE, c)], Json(json!({ "reservas": novas, "restam": restam }))))
}
