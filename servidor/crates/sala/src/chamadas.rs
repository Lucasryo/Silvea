//! Chamar uma pessoa. Chamar de novo é outra linha: a televisão toca outra vez, e dá para ver quantas foram.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, auditoria,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Serialize, FromRow)]
struct Chamada {
    id: Uuid,
    compromisso_id: Uuid,
    sala: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    quando: OffsetDateTime,
    por: String,
    vezes: i64,
}

macro_rules! chamada {
    ($resto:literal) => {
        concat!(
            "select distinct on (c.compromisso_id) c.id, c.compromisso_id, s.nome as sala, c.quando, u.nome as por, \
                 count(*) over (partition by c.compromisso_id) as vezes \
             from chamadas c join usuarios u on u.id = c.por left join salas s on s.id = c.sala_id \
             where c.tirada_em is null and ",
            $resto,
            " order by c.compromisso_id, c.quando desc"
        )
    };
}

/// A última chamada de cada pessoa, hoje.
pub async fn de_hoje(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Chamada> =
        sqlx::query_as(chamada!("c.quando >= date_trunc('day', now() at time zone $1) at time zone $1"))
            .bind(&s.clinica.fuso)
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    compromisso_id: Uuid,
    /// Sem ela, vale a sala do horário, e depois a de quem atende.
    sala_id: Option<Uuid>,
}

pub async fn chama(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::MovimentarFila)?;
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    // Trava o horário: dois toques juntos viram uma chamada, não duas.
    let c: Option<(String, Option<Uuid>, bool)> = sqlx::query_as(
        "select c.situacao, coalesce($2, c.sala_id, f.sala_id), \
             exists (select 1 from chamadas k where k.compromisso_id = c.id and k.tirada_em is null \
                 and k.quando > now() - interval '4 seconds') \
         from compromissos c join profissionais f on f.id = c.profissional_id where c.id = $1 for no key update of c",
    )
    .bind(e.compromisso_id)
    .bind(e.sala_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (situacao, sala, agorinha) = c.ok_or(Erro::NaoEncontrado)?;
    if !matches!(situacao.as_str(), "chegou" | "atendimento") {
        return Err(Erro::conflito("nao_chegou", "Marque a chegada antes de chamar."));
    }
    if !agorinha {
        let nova = sqlx::query(
            "insert into chamadas (clinica_id, id, compromisso_id, sala_id, por) \
             select $1, $2, $3, $4, $5 where $4::uuid is null or exists (select 1 from salas where id = $4) \
             on conflict do nothing",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(e.compromisso_id)
        .bind(sala)
        .bind(s.usuario)
        .execute(&mut *tx)
        .await?;
        if nova.rows_affected() > 0 {
            auditoria::registra(&mut tx, &s, "chamou", "compromisso", Some(e.compromisso_id), None).await?;
            sqlx::query("select avisa('chamada', $1, 1)").bind(e.compromisso_id).execute(&mut *tx).await?;
        }
    }
    let c: Chamada =
        sqlx::query_as(chamada!("c.compromisso_id = $1")).bind(e.compromisso_id).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!(c))))
}

/// Chamou a pessoa errada: sai da televisão. A linha fica, com a hora em que saiu.
pub async fn tira(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<StatusCode> {
    s.exige(Permissao::MovimentarFila)?;
    let mut tx = app.tx(&s).await?;
    let c: Option<Uuid> = sqlx::query_scalar(
        "update chamadas set tirada_em = coalesce(tirada_em, now()) where id = $1 returning compromisso_id",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let c = c.ok_or(Erro::NaoEncontrado)?;
    auditoria::registra(&mut tx, &s, "tirou_da_tela", "compromisso", Some(c), None).await?;
    sqlx::query("select avisa('chamada', $1, 1)").bind(c).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
