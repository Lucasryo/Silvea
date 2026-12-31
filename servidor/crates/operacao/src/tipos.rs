//! O que as rotas da operação dividem: datas, lista com marcador e a escrita do histórico.

use nucleo::{Erro, Permissao, Resposta, Sessao, banco::Tx, novo_id};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

/// Dia puro da clínica: `2026-12-21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Dia(#[serde(with = "dia")] pub Date);

/// Instante com fuso: `2026-12-21T10:15:00Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Hora(#[serde(with = "time::serde::rfc3339")] pub OffsetDateTime);

/// Separa "não veio" (`None`) de "veio vazio" (`Some(None)`): o segundo limpa o campo.
///
/// # Errors
/// Quando o valor não é do tipo certo.
#[allow(clippy::option_option)]
pub fn veio<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(d).map(Some)
}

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pessoa {
    pub id: Uuid,
    pub nome: String,
}

/// Paciente citado num recado ou tarefa. Quem não vê ficha de paciente sabe que existe um, mas não quem é.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Citado {
    Aberto(Pessoa),
    Fechado { oculto: bool },
}

impl Citado {
    pub fn para(s: &Sessao, id: Option<Uuid>, nome: Option<String>) -> Option<Self> {
        let p = Pessoa { id: id?, nome: nome? };
        let ve = s.permissoes.tem(Permissao::VerFichaPaciente);
        Some(if ve { Self::Aberto(p) } else { Self::Fechado { oculto: true } })
    }
}

/// Uma mudança: o que vai para o histórico e o aviso que sai para as telas.
pub struct Mudanca {
    pub acao: &'static str,
    /// Alvo no histórico.
    pub alvo: &'static str,
    pub id: Uuid,
    pub versao: i32,
    pub detalhe: Value,
    /// Tipo do aviso ao vivo e o id que vai nele. Só ids: texto de recado não passa por aqui.
    pub avisa: Option<(&'static str, Uuid)>,
}

/// Histórico e aviso numa ida só ao banco.
pub async fn registra(tx: &mut Tx, s: &Sessao, m: Mudanca) -> Resposta<()> {
    let (tipo, id) = m.avisa.unzip();
    sqlx::query(
        "with h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    values ($1, $2, $3, $4, $5, $6, $7)) \
         select avisa($8, $9, $10) where $8 is not null",
    )
    .bind(s.clinica.id)
    .bind(novo_id())
    .bind(s.usuario)
    .bind(m.acao)
    .bind(m.alvo)
    .bind(m.id)
    .bind(m.detalhe)
    .bind(tipo)
    .bind(id)
    .bind(m.versao)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Troca a regra do banco que barrou por um recado claro.
pub fn traduz(e: impl Into<Erro>) -> Erro {
    let e = e.into();
    match e.regra() {
        Some("sem_saldo") => sem_saldo(),
        Some("rotina_sem_par") => ja_ha_uma(),
        Some("estoque_nome") => Erro::conflito("nome_repetido", "Já existe um item com este nome."),
        Some("canal_nome") => Erro::conflito("nome_repetido", "Já existe um canal com este nome."),
        Some("tem_compromisso") => Erro::conflito(
            "tem_compromisso",
            "Já há gente marcada neste dia. Remarque antes ou feche assim mesmo.",
        ),
        // Id que não existe ou é de outra clínica dá no mesmo: não contamos qual dos dois.
        Some(r) if r.ends_with("_fkey") => Erro::NaoEncontrado,
        _ => e,
    }
}

pub fn ja_ha_uma() -> Erro {
    Erro::conflito(
        "ja_ha_uma",
        "Já há uma rotina ligada para isto, e a pessoa receberia em dobro. Mude aquela.",
    )
}

pub fn sem_saldo() -> Erro {
    Erro::conflito("sem_saldo", "Não há tudo isso no estoque. Conte o que existe e acerte a quantidade.")
}

/// Tira espaço das pontas, vazio vira nada, e recusa o que passa do limite.
pub fn texto(t: Option<String>, limite: usize, campo: &str) -> Resposta<Option<String>> {
    let t = t.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    if t.as_ref().is_some_and(|t| t.chars().count() > limite) {
        return Err(Erro::invalido("texto_longo", format!("{campo}: use até {limite} letras.")));
    }
    Ok(t)
}

/// Texto que não pode faltar.
pub fn exige_texto(t: String, minimo: usize, limite: usize, campo: &str) -> Resposta<String> {
    texto(Some(t), limite, campo)?
        .filter(|t| t.chars().count() >= minimo)
        .ok_or_else(|| Erro::invalido("falta_texto", format!("{campo}: escreva para continuar.")))
}
