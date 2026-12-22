use axum::{
    Json,
    extract::State,
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::IntoResponse,
};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::Corpo,
    sessao::{exige_marca, novo_token, resume},
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::historia,
    quem::{COOKIE, Quem, no_painel},
};

/// Menos que a jornada da clínica: esta porta abre todas elas.
pub const HORAS: i32 = 8;
const ERROS: i16 = 5;
const PRESA_SEG: i32 = 300;

#[derive(Deserialize)]
pub struct Entrada {
    email: String,
    senha: String,
}

/// Conta a tentativa antes da senha, para qualquer e-mail, como na entrada da clínica.
async fn tenta(tx: &mut Tx, chave: &[u8; 32], email: &str) -> Resposta<Option<(Uuid, String)>> {
    let (pode, id, senha): (bool, Option<Uuid>, Option<String>) = sqlx::query_as(
        "with t as ( \
           insert into plataforma_entradas as e (chave) values ($1) \
           on conflict (chave) do update set em = now(), \
             erros = case when e.presa_ate is not null or e.em < now() - interval '15 minutes' then 1 \
                          else e.erros + 1 end, \
             presa_ate = case when e.presa_ate is null and e.em >= now() - interval '15 minutes' \
                                and e.erros + 1 >= $2 then now() + make_interval(secs => $3) end \
           where e.presa_ate is null or e.presa_ate <= now() returning 1), \
         limpa as (delete from plataforma_entradas where chave in (select chave from plataforma_entradas \
             where em < now() - interval '1 day' and chave <> $1 limit 20 for update skip locked)) \
         select exists (select 1 from t), u.id, u.senha_hash \
         from (select 1) um left join plataforma_usuarios u on u.email = $4 and u.ativo",
    )
    .bind(chave.as_slice())
    .bind(ERROS)
    .bind(f64::from(PRESA_SEG))
    .bind(email)
    .fetch_one(&mut **tx)
    .await?;
    if pode {
        return Ok(id.zip(senha));
    }
    let segundos: i64 = sqlx::query_scalar(
        "select greatest(1, ceil(extract(epoch from presa_ate - now())))::bigint \
         from plataforma_entradas where chave = $1",
    )
    .bind(chave.as_slice())
    .fetch_optional(&mut **tx)
    .await?
    .flatten()
    .unwrap_or(1);
    Err(Erro::MuitasTentativas { segundos })
}

pub async fn entrar(
    State(casa): State<Casa>,
    h: HeaderMap,
    Corpo(e): Corpo<Entrada>,
) -> Resposta<Json<Value>> {
    no_painel(&casa, &h)?;
    exige_marca(&Method::POST, &h)?;
    if e.senha.len() > 200 || e.email.len() > 200 {
        return Err(Erro::invalido("pedido_invalido", "E-mail ou senha longos demais."));
    }
    // A mesma fila das clínicas: a conta da senha é pesada e a máquina é a mesma.
    let lugar = casa.app.lugar_para_entrar().await?;
    let email = e.email.trim().to_lowercase();
    let chave = resume(&email);
    let mut tx = casa.tx().await?;
    let p = tenta(&mut tx, &chave, &email).await?;
    tx.commit().await?;
    let certa = casa.app.confere_entrada(&lugar, e.senha, p.as_ref().map(|p| p.1.clone())).await?;
    let errada = || Erro::invalido("entrada_errada", "E-mail ou senha não conferem.");
    let (id, senha_hash) = p.filter(|_| certa).ok_or_else(errada)?;

    // Sem a chave do servidor não há segundo fator, e sem segundo fator ninguém entra aqui.
    casa.app.cofre()?;
    let (passe, resumo) = novo_token()?;
    let mut tx = casa.tx().await?;
    let ligado: Option<bool> = sqlx::query_scalar(
        "with zera as (delete from plataforma_entradas where chave = $4), \
              limpa as (delete from plataforma_passes where expira_em < now()) \
         insert into plataforma_passes (token_hash, usuario_id, senha_resumo, expira_em) \
         select $1, id, sha256(convert_to(senha_hash, 'UTF8')), now() + interval '5 minutes' from plataforma_usuarios \
         where id = $2 and ativo and senha_hash = $3 \
         returning exists (select 1 from plataforma_fatores f where f.usuario_id = plataforma_passes.usuario_id \
                             and f.ligado_em is not null)",
    )
    .bind(resumo.as_slice())
    .bind(id)
    .bind(senha_hash)
    .bind(chave.as_slice())
    .fetch_optional(&mut *tx)
    .await?;
    let ligado = ligado.ok_or_else(errada)?;
    tx.commit().await?;
    Ok(Json(json!({ "falta": if ligado { "codigo" } else { "ligar" }, "passe": passe, "segundos": 300 })))
}

pub fn cookie(casa: &Casa, valor: &str, segundos: i64) -> Resposta<HeaderValue> {
    let seguro = if casa.app.config.cookie_seguro { "; Secure" } else { "" };
    format!("{COOKIE}={valor}; Path=/; HttpOnly; SameSite=Strict; Max-Age={segundos}{seguro}")
        .parse()
        .map_err(|_| Erro::Interno("cookie".into()))
}

pub async fn sair(State(casa): State<Casa>, q: Quem) -> Resposta<impl IntoResponse> {
    let mut tx = casa.tx().await?;
    sqlx::query("delete from plataforma_sessoes where token_hash = $1")
        .bind(q.resumo.as_slice())
        .execute(&mut *tx)
        .await?;
    historia(&mut tx, &q, "saiu", None, json!({})).await?;
    tx.commit().await?;
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie(&casa, "", 0)?)]))
}

pub async fn eu(q: Quem) -> Json<Value> {
    Json(json!({ "id": q.id, "nome": q.nome, "email": q.email, "papel": q.papel.nome() }))
}
