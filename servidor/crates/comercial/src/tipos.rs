//! O que as rotas do comercial dividem: datas, lista, texto e a escrita do histórico.

use nucleo::{Erro, Resposta, Sessao, banco::Tx, novo_id};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

/// Dia puro da clínica: `2026-12-21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Dia(#[serde(with = "dia")] pub Date);

/// Instante com fuso: `2026-12-21T10:15:00Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Hora(#[serde(with = "nucleo::hora")] pub OffsetDateTime);

/// Uma pessoa, uma origem ou um plano: o id e como se chama.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Nome {
    pub id: Uuid,
    pub nome: String,
}
pub type NomeDoBanco = Option<Json<Nome>>;

#[derive(Serialize)]
pub struct Lista<T> {
    pub itens: Vec<T>,
    pub cursor: Option<Uuid>,
}

impl<T> Lista<T> {
    /// Quem busca pede um a mais: se ele veio, há outra página.
    pub fn corta(mut itens: Vec<T>, limite: usize, id: impl Fn(&T) -> Uuid) -> Self {
        let tem_mais = itens.len() > limite;
        itens.truncate(limite);
        let cursor = itens.last().filter(|_| tem_mais).map(id);
        Self { itens, cursor }
    }
}

#[derive(Deserialize)]
pub struct Versao {
    pub versao: i32,
}

/// Tira espaço das pontas, vazio vira nada, e recusa o que passa do limite.
pub fn texto(t: Option<String>, limite: usize, campo: &str) -> Resposta<Option<String>> {
    let t = t.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
    if t.as_ref().is_some_and(|t| t.chars().count() > limite) {
        return Err(Erro::invalido("texto_longo", format!("{campo}: use até {limite} letras.")));
    }
    if t.as_ref().is_some_and(|t| t.chars().count() < 2) {
        return Err(Erro::invalido("falta_texto", format!("{campo}: escreva um pouco mais.")));
    }
    Ok(t)
}

pub fn exige(t: Option<String>, limite: usize, campo: &str) -> Resposta<String> {
    texto(t, limite, campo)?
        .ok_or_else(|| Erro::invalido("falta_texto", format!("{campo}: escreva para continuar.")))
}

/// Só os números, com DDD. O 55 e o zero da frente saem, pela leitura única de `nucleo::registros`.
pub fn telefone(t: Option<String>) -> Resposta<Option<String>> {
    if let Some(n) = t.as_deref().and_then(nucleo::registros::telefone_lido) {
        return Ok(Some(n));
    }
    let t: Option<String> =
        t.map(|t| t.chars().filter(char::is_ascii_digit).collect()).filter(|t: &String| !t.is_empty());
    match t {
        Some(t) if !(10..=13).contains(&t.len()) => {
            Err(Erro::invalido("telefone_invalido", "Confira o telefone, com DDD."))
        }
        t => Ok(t),
    }
}

/// Histórico e aviso ao vivo numa ida só ao banco.
pub async fn registra(
    tx: &mut Tx,
    s: &Sessao,
    acao: &'static str,
    (alvo, id, versao): (&'static str, Uuid, i32),
    detalhe: Value,
) -> Resposta<()> {
    sqlx::query(
        "with h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    values ($1, $2, $3, $4, $5, $6, $7)) select avisa($5, $6, $8)",
    )
    .bind(s.clinica.id)
    .bind(novo_id())
    .bind(s.usuario)
    .bind(acao)
    .bind(alvo)
    .bind(id)
    .bind(detalhe)
    .bind(versao)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Troca a regra do banco que barrou por um recado claro.
pub fn traduz(e: impl Into<Erro>) -> Erro {
    let e = e.into();
    match e.regra() {
        Some("origem_repetida" | "plano_repetido") => {
            Erro::conflito("nome_repetido", "Já existe um com este nome.")
        }
        Some("um_plano_por_pessoa") => {
            Erro::conflito("ja_tem_plano", "Esta pessoa já está em um plano. Cancele o outro antes.")
        }
        // Id que não existe ou é de outra clínica dá no mesmo: não contamos qual dos dois.
        Some(r) if r.ends_with("_fkey") => Erro::NaoEncontrado,
        _ => e,
    }
}

/// O dia de hoje no fuso da clínica.
pub async fn hoje(tx: &mut Tx, s: &Sessao) -> Resposta<Date> {
    Ok(sqlx::query_scalar("select (now() at time zone $1)::date")
        .bind(&s.clinica.fuso)
        .fetch_one(&mut **tx)
        .await?)
}
