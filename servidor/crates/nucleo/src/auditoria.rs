//! Histórico que ninguém apaga. Grava na mesma transação da mudança: ou vão as duas, ou nenhuma.

use serde_json::Value;
use uuid::Uuid;

use crate::{Resposta, Sessao, banco::Tx, novo_id};

/// `detalhe` leva o que mudou, sem dado de saúde nem documento: ids, situação e motivo bastam.
///
/// # Errors
/// Quando o banco recusa.
pub async fn registra(
    tx: &mut Tx,
    s: &Sessao,
    acao: &'static str,
    alvo: &'static str,
    alvo_id: Option<Uuid>,
    detalhe: Option<Value>,
) -> Resposta<()> {
    sqlx::query(
        "insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
         values ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(s.clinica.id)
    .bind(novo_id())
    .bind(s.usuario)
    .bind(acao)
    .bind(alvo)
    .bind(alvo_id)
    .bind(detalhe)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
