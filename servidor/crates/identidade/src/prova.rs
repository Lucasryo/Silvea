//! A pessoa diz que é ela. A senha que outra pessoa deu abre a conta, a agenda e o cadastro. O prontuário, a assinatura, o
//! PIN e o que é só dela pedem um meio que já era dela antes disso. São três, e qualquer um serve: o PIN de antes, um código
//! no e-mail que ela já tinha confirmado, ou o segundo fator que ela já tinha ligado. Sem nenhum, há uma espera, com aviso a
//! ela, à gerência e a todos que atendem, para ninguém ficar trancado para sempre. A Silvea vê a espera e pode parar.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Resposta, Sessao, auditoria, banco::Tx, erro::Corpo, eventos::publica, prova::falta_prova,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::{fator, recupera};

/// Quanto espera quem não tem nenhum meio: três dias para quem já assinava com PIN, um para quem nunca criou um.
const ESPERA_HORAS: i32 = 72;
const ESPERA_SEM_PIN_HORAS: i32 = 24;
/// Quanto a prova vale na tela em que foi dada.
const VALE_MIN: i32 = 15;

#[derive(sqlx::FromRow)]
struct Estado {
    tem_pin: bool,
    pendente: bool,
    /// Alguém deu a senha. Falso quando a própria pessoa esqueceu só o PIN.
    dada: bool,
    por: Option<String>,
    desde: Option<OffsetDateTime>,
    libera_em: Option<OffsetDateTime>,
    livre: bool,
    /// O e-mail que já era dela.
    email: Option<String>,
    fator: bool,
    provada: bool,
}

async fn estado(tx: &mut Tx, s: &Sessao) -> Resposta<Estado> {
    Ok(sqlx::query_as(
        "select u.pin_hash is not null as tem_pin, p.usuario_id is not null as pendente, p.dada_por is not null as dada, \
           d.nome as por, p.desde, p.libera_em, coalesce(p.libera_em <= now(), false) as livre, \
           case when k.confirmado_em < coalesce(p.desde, now()) then k.email end as email, \
           coalesce(f.ligado_em < coalesce(p.desde, now() - interval '1 day'), false) as fator, \
           exists (select from sessoes t where t.token_hash = $2 and t.provada_em > now() - make_interval(mins => $3)) as provada \
         from usuarios u left join provas_pendentes p on p.clinica_id = u.clinica_id and p.usuario_id = u.id \
         left join usuarios d on d.clinica_id = p.clinica_id and d.id = p.dada_por \
         left join emails_confirmados k on k.clinica_id = u.clinica_id and k.usuario_id = u.id and k.email = u.email \
         left join fatores f on f.clinica_id = u.clinica_id and f.usuario_id = u.id where u.id = $1",
    )
    .bind(s.usuario)
    .bind(s.resumo_token.as_slice())
    .bind(VALE_MIN)
    .fetch_one(&mut **tx)
    .await?)
}

/// `marina@lumiar.exemplo` vira `m***@lumiar.exemplo`: quem é dela reconhece.
fn sem_o_meio(email: &str) -> String {
    let (a, b) = email.split_once('@').unwrap_or((email, ""));
    format!("{}***@{b}", a.chars().next().unwrap_or('*'))
}

/// `GET /eu/prova`: o que falta e por onde dá para provar.
pub async fn ve(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let e = estado(&mut tx, &s).await?;
    let correio = app.correio_ligado(&mut tx).await?;
    tx.commit().await?;
    let hora = |t: Option<OffsetDateTime>| t.and_then(|t| t.format(&Rfc3339).ok());
    Ok(Json(json!({
        "falta": e.pendente && e.dada && !e.livre, "por": e.por, "desde": hora(e.desde), "libera_em": hora(e.libera_em),
        "livre": e.livre, "provada": e.provada, "pin": e.tem_pin, "correio": correio,
        "espera_horas": if e.tem_pin { ESPERA_HORAS } else { ESPERA_SEM_PIN_HORAS },
        "email": e.email.as_deref().map(sem_o_meio), "fator": e.fator,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prova {
    pin: Option<String>,
    /// Os seis números que chegaram no e-mail, pedidos em `/eu/email/codigo`.
    email: Option<String>,
    /// O código do aplicativo, ou um de reserva.
    fator: Option<String>,
    /// Vai passar a usar outra conta: a ficha de quem atende pode ir com ela, uma vez, por quinze minutos.
    #[serde(default)]
    troca: bool,
}

fn sem_este() -> Erro {
    Erro::conflito(
        "sem_este_meio",
        "Este meio foi ligado depois da troca da senha, e não serve. Escolha outro.",
    )
}

/// `POST /eu/prova`: um dos três meios, e só um.
pub async fn da(State(app): State<App>, Quem(s): Quem, Corpo(c): Corpo<Prova>) -> Resposta<StatusCode> {
    let (mut tx, meio) = match (c.pin, c.email, c.fator) {
        (Some(pin), None, None) => {
            app.exige_pin(&s, &pin).await?;
            (app.tx(&s).await?, "pin")
        }
        (None, Some(codigo), None) => {
            let mut tx = app.tx(&s).await?;
            if estado(&mut tx, &s).await?.email.is_none() {
                return Err(sem_este());
            }
            if let Err(e) = recupera::confere_codigo(&mut tx, s.usuario, &codigo).await? {
                // O erro só conta se a transação fechar.
                tx.commit().await?;
                return Err(e);
            }
            sqlx::query("update correio set resumo = null, expira_em = null, situacao = 'saiu' where usuario_id = $1 and tipo = 'confirma'")
                .bind(s.usuario)
                .execute(&mut *tx)
                .await?;
            (tx, "email")
        }
        (None, None, Some(codigo)) => {
            let mut tx = app.tx(&s).await?;
            if !estado(&mut tx, &s).await?.fator {
                return Err(sem_este());
            }
            if let Err(e) = fator::confere(&app, &mut tx, s.clinica.id, s.usuario, &codigo).await? {
                tx.commit().await?;
                return Err(e);
            }
            (tx, "fator")
        }
        _ => {
            return Err(Erro::invalido(
                "pedido_invalido",
                "Mande o PIN, o código do e-mail ou o do aplicativo.",
            ));
        }
    };
    sqlx::query(
        "with foi as (delete from provas_pendentes where usuario_id = $1) update sessoes set provada_em = now(), \
           troca_em = case when $3 then now() else troca_em end where token_hash = $2",
    )
    .bind(s.usuario)
    .bind(s.resumo_token.as_slice())
    .bind(c.troca)
    .execute(&mut *tx)
    .await?;
    let acao = if c.troca { "vai_trocar_de_conta" } else { "provou_ser_ela" };
    let detalhe = Some(json!({ "meio": meio }));
    auditoria::registra(&mut tx, &s, acao, "usuario", Some(s.usuario), detalhe).await?;
    publica(&mut tx, s.clinica.id, "sessao", s.usuario, 0).await?;
    tx.commit().await?;
    app.esquece_pessoa(s.clinica.id, s.usuario).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /eu/prova/esperar`: sem nenhum meio, começa a contar. Pedir de novo não muda a hora.
pub async fn espera(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let e = estado(&mut tx, &s).await?;
    // O primeiro PIN de quem escolheu a própria senha não pede nada: não há o que esperar.
    if !e.tem_pin && !e.pendente {
        return Err(Erro::conflito(
            "nada_a_esperar",
            "Você ainda não tem PIN. Crie o primeiro em Minha conta.",
        ));
    }
    sqlx::query(
        "insert into provas_pendentes (clinica_id, usuario_id) values ($1, $2) on conflict do nothing",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    let nova: Option<OffsetDateTime> = sqlx::query_scalar(
        "update provas_pendentes set libera_em = now() + make_interval(hours => $2) \
         where usuario_id = $1 and libera_em is null returning libera_em",
    )
    .bind(s.usuario)
    .bind(if e.tem_pin { ESPERA_HORAS } else { ESPERA_SEM_PIN_HORAS })
    .fetch_optional(&mut *tx)
    .await?;
    let ate: OffsetDateTime =
        sqlx::query_scalar("select libera_em from provas_pendentes where usuario_id = $1")
            .bind(s.usuario)
            .fetch_one(&mut *tx)
            .await?;
    if nova.is_some() {
        auditoria::registra(&mut tx, &s, "pediu_espera", "usuario", Some(s.usuario), None).await?;
        sqlx::query("select avisa_da_espera($1, $1, $2)").bind(s.usuario).bind(ate).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "libera_em": ate.format(&Rfc3339).ok() })))
}

/// Trocar o PIN sem dizer o de antes: só com a prova nesta tela, ou depois da espera. Gasta a prova.
pub async fn para_o_pin(tx: &mut Tx, s: &Sessao) -> Resposta<()> {
    let e = estado(tx, s).await?;
    // O primeiro PIN de quem escolheu a própria senha não pede nada.
    let solto = !e.tem_pin && !(e.pendente && e.dada);
    if !(solto || e.provada || e.livre) {
        return Err(if e.pendente && e.dada {
            falta_prova()
        } else {
            Erro::invalido(
                "falta_pin_antigo",
                "Diga também o PIN de agora. Esqueceu? Confirme que é você de outro jeito.",
            )
        });
    }
    sqlx::query(
        "with foi as (delete from provas_pendentes where usuario_id = $1) update sessoes set provada_em = null where token_hash = $2",
    )
    .bind(s.usuario)
    .bind(s.resumo_token.as_slice())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Outra pessoa deu a senha de quem assina ou lê prontuário. A espera que já corria recomeça.
pub async fn marca(tx: &mut Tx, clinica: Uuid, usuario: Uuid, por: Uuid) -> Resposta<()> {
    sqlx::query(
        "insert into provas_pendentes (clinica_id, usuario_id, dada_por) values ($1, $2, $3) \
         on conflict (clinica_id, usuario_id) do update set dada_por = excluded.dada_por, libera_em = null",
    )
    .bind(clinica)
    .bind(usuario)
    .bind(por)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Entrou com o segundo fator que já era dela, ou trocou a senha pelo e-mail que já era dela: está provado.
pub async fn provou_ao_entrar(tx: &mut Tx, usuario: Uuid) -> Resposta<()> {
    sqlx::query(
        "delete from provas_pendentes p where p.usuario_id = $1 and ( \
           exists (select from fatores f where f.usuario_id = $1 and f.ligado_em < p.desde))",
    )
    .bind(usuario)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// `GET /eu/avisos`: o que mexeram na conta de quem está na tela. Os que faltam ver primeiro.
pub async fn avisos(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let itens: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from ( \
           select a.id, a.tipo, a.em, a.visto_em is not null or ja_se_sabe(a.tipo, a.dados, a.em) as visto, a.dados - '{por,pessoa}'::text[] as dados, \
             a.tipo in ('prova_espera', 'prova_de_outro') and not exists (select from provas_pendentes p \
               where p.usuario_id = (a.dados ->> 'pessoa')::uuid and p.libera_em = (a.dados ->> 'ate')::timestamptz) as acabou, \
             q.nome as por, d.nome as pessoa \
           from avisos_da_conta a \
           left join usuarios q on q.clinica_id = a.clinica_id and q.id = (a.dados ->> 'por')::uuid and q.id <> a.usuario_id \
           left join usuarios d on d.clinica_id = a.clinica_id and d.id = (a.dados ->> 'pessoa')::uuid \
           where a.usuario_id = $1 and (a.visto_em is null or a.em > now() - interval '60 days') \
           order by a.visto_em is not null or ja_se_sabe(a.tipo, a.dados, a.em), a.em desc limit 30) x",
    )
    .bind(s.usuario)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

/// `POST /eu/avisos/vistos`: a pessoa leu.
pub async fn vistos(State(app): State<App>, Quem(s): Quem) -> Resposta<StatusCode> {
    let mut tx = app.tx(&s).await?;
    sqlx::query("update avisos_da_conta set visto_em = now() where usuario_id = $1 and visto_em is null")
        .bind(s.usuario)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
