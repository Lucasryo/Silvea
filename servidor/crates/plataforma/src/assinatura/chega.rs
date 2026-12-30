//! O aviso do fornecedor. Só apressa a pergunta: nada do que ele diz é usado, nem a clínica de que ele fala.

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use time::OffsetDateTime;

use super::{conta, stripe};
use crate::Casa;

pub const CORPO: usize = 1024 * 1024;

/// `POST /chega/cobranca/stripe`, só em `abrir.<base>`. A recusa não diz por quê.
pub async fn chega(State(casa): State<Casa>, h: HeaderMap, corpo: Bytes) -> StatusCode {
    if !casa.app.na_abertura(&h) {
        return StatusCode::NOT_FOUND;
    }
    let c = match conta(&casa).await {
        Ok(Some(c)) => c,
        Ok(None) => return StatusCode::NOT_FOUND,
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE,
    };
    let assinado = h.get("stripe-signature").and_then(|v| v.to_str().ok()).unwrap_or("");
    let Some(a) = stripe::confere_aviso(&c.segredos.aviso, &corpo, assinado, OffsetDateTime::now_utc())
    else {
        return StatusCode::BAD_REQUEST;
    };
    let foi = sqlx::query(
        "with novo as (insert into assinatura_avisos (fornecedor, evento, tipo) \
           values ('stripe', left($1, 200), left($2, 100)) on conflict do nothing returning 1) \
         update assinaturas set proxima_em = now() where fornecedor = 'stripe' and cliente = $3 and exists (select 1 from novo)",
    )
    .bind(&a.evento)
    .bind(&a.tipo)
    .bind(&a.cliente)
    .execute(&casa.banco)
    .await;
    match foi {
        Ok(_) => StatusCode::OK,
        Err(e) => {
            tracing::warn!(erro = %e, "o aviso da cobrança não foi guardado");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}
