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
    registra_de(tx, s.clinica.id, Some(s.usuario), acao, alvo, alvo_id, detalhe).await
}

/// Para quando ainda não há sessão, como na hora de entrar.
///
/// # Errors
/// Quando o banco recusa.
pub async fn registra_de(
    tx: &mut Tx,
    clinica: Uuid,
    usuario: Option<Uuid>,
    acao: &'static str,
    alvo: &'static str,
    alvo_id: Option<Uuid>,
    detalhe: Option<Value>,
) -> Resposta<()> {
    sqlx::query(
        "insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
         values ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(clinica)
    .bind(novo_id())
    .bind(usuario)
    .bind(acao)
    .bind(alvo)
    .bind(alvo_id)
    .bind(detalhe)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
