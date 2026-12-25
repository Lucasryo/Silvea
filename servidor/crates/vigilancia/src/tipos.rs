//! O que as rotas daqui dividem: datas, texto conferido, histórico e as recusas do banco em português.

use nucleo::{App, Erro, Permissao, Resposta, Sessao, banco::Tx, novo_id};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use time::Date;
use uuid::Uuid;

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

/// Dia puro da clínica: `2026-12-21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Dia(#[serde(with = "dia")] pub Date);

/// Separa "não veio" (`None`) de "veio vazio" (`Some(None)`): o segundo limpa o campo.
#[allow(clippy::option_option)]
pub fn veio<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(d).map(Some)
}

#[derive(Serialize)]
pub struct Lista {
    pub itens: Vec<Value>,
    pub cursor: Option<Uuid>,
}

impl Lista {
    pub const fn inteira(itens: Vec<Value>) -> Self {
        Self { itens, cursor: None }
    }
    /// Quem busca pede um a mais: se ele veio, há outra página.
    pub fn corta(mut itens: Vec<Value>, limite: usize) -> Self {
        let tem_mais = itens.len() > limite;
        itens.truncate(limite);
        let cursor = itens.last().filter(|_| tem_mais).and_then(|v| v["id"].as_str()?.parse().ok());
        Self { itens, cursor }
    }
}

/// Quem faz a rotina, com o módulo ligado.
pub async fn rotina(app: &App, s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::RegistrarRotina)?;
    app.exige_modulo(s, "vigilancia").await
}

/// Os papéis que vencem. Quem não tem a vigilância inteira pode ter só eles.
pub async fn papeis(app: &App, s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::RegistrarRotina)?;
    if app.modulo_ligado(s, "vigilancia").await? {
        return Ok(());
    }
    app.exige_modulo(s, "papeis_em_dia").await
}

pub async fn configura(app: &App, s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::ConfigurarModulos)?;
    app.exige_modulo(s, "vigilancia").await
}

pub async fn esteriliza(app: &App, s: &Sessao) -> Resposta<()> {
    rotina(app, s).await?;
    app.exige_modulo(s, "esterilizacao").await
}

/// Histórico e aviso para as telas numa ida só. O aviso leva o id da coisa, e nada do que está escrito nela.
pub async fn registra(
    tx: &mut Tx,
    s: &Sessao,
    alvo: &str,
    acao: &str,
    id: Uuid,
    versao: i32,
    detalhe: Value,
) -> Resposta<()> {
    sqlx::query(
        "with h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    values ($1, $2, $3, $4, $5, $6, $7)) \
         select avisa('vigilancia', $6, $8)",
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

/// O nome da regra do banco vira um recado claro.
pub fn traduz(e: impl Into<Erro>) -> Erro {
    let e = e.into();
    let c = Erro::conflito;
    match e.regra() {
        Some("vig_aparelho_nome") => c("nome_repetido", "Já existe um aparelho com este nome."),
        Some("vig_lista_nome") => c("nome_repetido", "Já existe um roteiro com este nome."),
        Some("vig_aparelho_parado") => {
            c("aparelho_parado", "Este aparelho está fora de uso. Volte a usar antes de registrar.")
        }
        Some("vig_minima_e_maxima") => Erro::invalido(
            "minima_e_maxima",
            "A mínima não passa da atual, e a máxima não fica abaixo dela. Confira o visor.",
        ),
        Some("vig_ja_corrigida") => {
            c("ja_corrigida", "Esta leitura já foi corrigida. Corrija a que está valendo.")
        }
        Some("vig_ocorrencia_do_item") => c("ja_aberta", "Este item já virou ocorrência."),
        Some("vig_ciclo_reprovado") => {
            c("ciclo_reprovado", "Este lote foi reprovado, e isso não volta. Esterilize de novo.")
        }
        Some("vig_libera_com_indicador") => {
            c("falta_indicador", "Falta o resultado do indicador para liberar este lote.")
        }
        Some("vig_pacote_usado") => {
            c("pacote_usado", "Este pacote já foi usado em alguém. Pegue outro e confira a etiqueta.")
        }
        Some("vig_pacote_vencido") => {
            c("pacote_vencido", "Este pacote venceu. Separe para esterilizar de novo.")
        }
        Some("vig_pacote_recolhido") => {
            c("pacote_recolhido", "Este pacote foi recolhido. Não use em ninguém.")
        }
        Some("vig_pacote_esperando") => {
            c("pacote_esperando", "O lote deste pacote ainda não foi liberado. Espere o indicador.")
        }
        // Id que não existe ou é de outra clínica dá no mesmo: não contamos qual dos dois.
        Some(r) if r.ends_with("_fkey") => Erro::NaoEncontrado,
        _ => e,
    }
}

/// Tira espaço das pontas, vazio vira nada, e recusa o que passa do limite.
pub fn texto(t: Option<String>, limite: usize, campo: &str) -> Resposta<Option<String>> {
    let t = t.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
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

/// Campo que pode não vir, vir vazio para limpar, ou vir com texto: devolve se mudou e o que gravar.
#[allow(clippy::option_option)]
pub fn troca(v: Option<Option<String>>, limite: usize, campo: &str) -> Resposta<(bool, Option<String>)> {
    Ok((v.is_some(), texto(v.flatten(), limite, campo)?))
}

pub fn repetido() -> Erro {
    Erro::conflito("id_repetido", "Este registro já foi usado para outra coisa. Tente de novo.")
}

/// Uma linha que virou JSON no próprio banco, ou 404.
pub fn achou(v: Option<Value>) -> Resposta<Value> {
    v.ok_or(Erro::NaoEncontrado)
}

/// Quem é: só o id e o nome.
macro_rules! pessoa {
    ($t:literal) => {
        concat!(
            "case when ",
            $t,
            ".id is not null then jsonb_build_object('id', ",
            $t,
            ".id, 'nome', ",
            $t,
            ".nome) end"
        )
    };
}
pub(crate) use pessoa;
