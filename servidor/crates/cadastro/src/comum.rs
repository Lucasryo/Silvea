//! O que as rotas daqui dividem.

use nucleo::{Erro, Resposta, Sessao, banco::Tx, novo_id};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

/// Dia puro da clínica: `2026-12-21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Dia(#[serde(with = "dia")] pub Date);

/// Instante com fuso: `2026-12-21T10:15:00Z`.
#[derive(Debug, Clone, Copy, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Hora(#[serde(with = "time::serde::rfc3339")] pub OffsetDateTime);

pub struct Mudanca<'a> {
    pub acao: &'static str,
    pub alvo: &'static str,
    pub id: Uuid,
    pub detalhe: Value,
    /// Tipo do aviso ao vivo e a versão nova. Sem ele, nenhuma tela precisa buscar de novo.
    pub avisa: Option<(&'a str, i32)>,
}

/// Histórico e aviso numa ida só ao banco.
///
/// # Errors
/// Quando o banco recusa.
pub async fn registra(tx: &mut Tx, s: &Sessao, m: Mudanca<'_>) -> Resposta<()> {
    sqlx::query(
        "with h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    values ($1, $2, $3, $4, $5, $6, $7)) \
         select avisa($8, $6, $9) where $8 is not null",
    )
    .bind(s.clinica.id)
    .bind(novo_id())
    .bind(s.usuario)
    .bind(m.acao)
    .bind(m.alvo)
    .bind(m.id)
    .bind(m.detalhe)
    .bind(m.avisa.map(|a| a.0))
    .bind(m.avisa.map_or(0, |a| a.1))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Motivo que vai para o histórico.
///
/// # Errors
/// `falta_motivo`.
pub fn motivo(t: &str) -> Resposta<String> {
    let t = t.trim();
    if (5..=200).contains(&t.chars().count()) {
        Ok(t.to_owned())
    } else {
        Err(Erro::invalido("falta_motivo", "Escreva o motivo, de 5 a 200 letras."))
    }
}

/// Troca a regra do banco que barrou por um recado claro.
pub fn traduz(e: Erro) -> Erro {
    match e.regra() {
        Some("paciente_cpf") => Erro::conflito(
            "cpf_repetido",
            "Este CPF já está em outra ficha. Procure a pessoa antes de continuar.",
        ),
        // Id que não existe ou é de outra clínica dá no mesmo: não contamos qual dos dois.
        Some(r) if r.ends_with("_fkey") => Erro::NaoEncontrado,
        _ => e,
    }
}
