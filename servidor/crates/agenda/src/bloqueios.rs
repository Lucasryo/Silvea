//! Hora em que não se marca: reunião, feriado, sala em conserto.

use std::sync::Arc;

use axum::{Extension, Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    grade::Memoria,
    tipos::{Hora, Mudanca, confere_periodo, registra_e_avisa, texto, traduz},
};

#[derive(Serialize, FromRow)]
pub struct Bloqueio {
    id: Uuid,
    profissional_id: Option<Uuid>,
    sala_id: Option<Uuid>,
    inicio: Hora,
    fim: Hora,
    motivo: String,
}

#[derive(Deserialize)]
pub struct Bloquear {
    id: Option<Uuid>,
    profissional_id: Option<Uuid>,
    sala_id: Option<Uuid>,
    inicio: Hora,
    fim: Hora,
    motivo: String,
    /// A pessoa viu que há gente marcada e quer bloquear assim mesmo.
    #[serde(default)]
    manter: bool,
}

pub async fn cria(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Corpo(b): Corpo<Bloquear>,
) -> Resposta<(StatusCode, Json<Bloqueio>)> {
    s.exige(Permissao::EditarAgenda)?;
    confere_periodo(b.inicio, b.fim)?;
    let motivo = texto(Some(b.motivo), 200, "Motivo")?
        .ok_or_else(|| Erro::invalido("falta_motivo", "Diga o motivo do bloqueio."))?;
    let id = b.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let novo = sqlx::query_as::<_, Bloqueio>(
        "insert into bloqueios (clinica_id, id, profissional_id, sala_id, inicio, fim, motivo, sobre_marcados, criado_por) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9) on conflict (clinica_id, id) do nothing \
         returning id, profissional_id, sala_id, inicio, fim, motivo",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(b.profissional_id)
    .bind(b.sala_id)
    .bind(b.inicio)
    .bind(b.fim)
    .bind(&motivo)
    .bind(b.manter)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let bloqueio = if let Some(x) = novo {
        let detalhe = json!({ "inicio": x.inicio, "fim": x.fim, "profissional_id": x.profissional_id,
            "sala_id": x.sala_id, "manter": b.manter });
        let m = Mudanca { acao: "bloqueou", alvo: "bloqueio", id, versao: 1, detalhe, avisa: true };
        registra_e_avisa(&mut tx, &s, m).await?;
        x
    } else {
        sqlx::query_as(
            "select id, profissional_id, sala_id, inicio, fim, motivo from bloqueios where id = $1",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?
    };
    tx.commit().await?;
    memoria.esquece(s.clinica.id).await;
    Ok((StatusCode::CREATED, Json(bloqueio)))
}

pub async fn tira(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::EditarAgenda)?;
    let mut tx = app.tx(&s).await?;
    let x = sqlx::query_as::<_, Bloqueio>(
        "delete from bloqueios where id = $1 returning id, profissional_id, sala_id, inicio, fim, motivo",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let detalhe = json!({ "inicio": x.inicio, "fim": x.fim, "motivo": x.motivo });
    let m = Mudanca { acao: "tirou_o_bloqueio", alvo: "bloqueio", id, versao: 0, detalhe, avisa: true };
    registra_e_avisa(&mut tx, &s, m).await?;
    tx.commit().await?;
    memoria.esquece(s.clinica.id).await;
    Ok(StatusCode::NO_CONTENT)
}
