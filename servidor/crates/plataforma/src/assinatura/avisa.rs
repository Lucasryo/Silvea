//! O que a cobrança faz e quem paga precisa saber por e-mail, mesmo sem entrar no sistema. Uma carta por fato: a chave diz qual
//! é, e a mesma não entra duas vezes na fila.

use nucleo::{Resposta, banco::Tx, sessao::resume};
use serde_json::{Value, json};
use time::{Date, OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

/// O tempo de desfazer a marca no painel sem a clínica ler o que já não vale.
const FOLGA: i32 = 10;

async fn poe(tx: &mut Tx, clinica: Uuid, tipo: &str, fato: &str, dados: Value, minutos: i32) -> Resposta<()> {
    let chave: String = resume(fato).iter().take(16).map(|b| format!("{b:02x}")).collect();
    sqlx::query("select avisa_quem_paga($1, $2, $3, $4, make_interval(mins => $5))")
        .bind(clinica)
        .bind(tipo)
        .bind(chave)
        .bind(dados)
        .bind(minutos)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub(super) async fn recusada(
    tx: &mut Tx,
    clinica: Uuid,
    desde: Option<Date>,
    valor: Option<i64>,
) -> Resposta<()> {
    let fato = desde.map(|d| d.to_string()).unwrap_or_default();
    poe(tx, clinica, "cobranca_recusada", &fato, json!({ "valor": valor }), 0).await
}

/// `versao` é a da marca: desistir e marcar de novo é outro fato.
pub(super) async fn vai_para_leitura(
    tx: &mut Tx,
    clinica: Uuid,
    em: OffsetDateTime,
    versao: i32,
) -> Resposta<()> {
    let em = em.format(&Rfc3339).map_err(|e| nucleo::Erro::Interno(e.to_string()))?;
    poe(tx, clinica, "vai_para_leitura", &versao.to_string(), json!({ "em": em }), FOLGA).await
}
pub(super) async fn nao_vai_mais(tx: &mut Tx, clinica: Uuid) -> Resposta<()> {
    sqlx::query("select larga_carta_de_quem_paga($1, 'vai_para_leitura')")
        .bind(clinica)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub(super) async fn acabou(tx: &mut Tx, clinica: Uuid, assinatura: &str) -> Resposta<()> {
    poe(tx, clinica, "assinatura_acabou", assinatura, json!({}), 0).await
}

/// `fato` diz quais mensalidades e quanto já voltou de cada uma.
pub(super) async fn devolvido(
    tx: &mut Tx,
    clinica: Uuid,
    fato: &str,
    valor: i64,
    acabou: bool,
) -> Resposta<()> {
    poe(tx, clinica, "devolvido", fato, json!({ "valor": valor, "acabou": acabou }), 0).await
}
pub(super) async fn nao_devolvido(tx: &mut Tx, clinica: Uuid, pedido: Uuid, valor: i64) -> Resposta<()> {
    poe(tx, clinica, "nao_devolvido", &pedido.to_string(), json!({ "valor": valor }), 0).await
}
