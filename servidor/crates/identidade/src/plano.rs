//! O plano da clínica com a Silvea e quanto dele já foi usado.

use axum::{Json, extract::State};
use nucleo::{App, Permissao, Resposta, limites_plano, sessao::Quem};
use serde_json::{Value, json};
use sqlx::types::Json as J;

pub async fn plano(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let mut tx = app.tx(&s).await?;
    let plano: Option<J<Value>> = sqlx::query_scalar(
        "select jsonb_build_object('id', p.id, 'nome', p.nome) from contratos c join planos p on p.id = c.plano_id where c.clinica_id = $1",
    )
    .bind(s.clinica.id)
    .fetch_optional(&mut *tx)
    .await?;
    let limites = limites_plano::contas(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "plano": plano, "limites": limites })))
}
