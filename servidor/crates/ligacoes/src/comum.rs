//! O que toda ligação usa: quem pode mexer, texto conferido, datas e o histórico.

use axum::http::{HeaderMap, header};
use nucleo::{App, Erro, Permissao, Resposta, Sessao, auditoria, banco::Tx, modulos};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

pub const MODULO: &str = "api";
pub const PAGINA: i64 = 50;

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Dia(#[serde(with = "dia")] pub Date);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Hora(#[serde(with = "time::serde::rfc3339")] pub OffsetDateTime);

/// Quem cuida das ligações, numa clínica que as usa.
pub async fn entra(app: &App, s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::GerenciarLigacoes)?;
    app.exige_modulo(s, MODULO).await
}

/// O módulo vale para a clínica, sem haver ninguém da equipe no pedido.
pub async fn ligado(app: &App, clinica: Uuid, modulo: &str) -> Resposta<bool> {
    let a = app.ajustes(clinica).await?;
    Ok(modulos::acha(modulo).is_some_and(|m| modulos::funciona(&a, m)))
}

/// Tira espaço das pontas, vazio vira nada, e recusa o que passa do limite.
pub fn texto(t: Option<String>, limite: usize, campo: &str) -> Resposta<Option<String>> {
    let t = t.map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty());
    if t.as_ref().is_some_and(|t| t.chars().count() > limite) {
        return Err(Erro::invalido("texto_longo", format!("{campo}: use até {limite} letras.")));
    }
    Ok(t)
}

pub fn exige(t: &str, minimo: usize, limite: usize, campo: &str) -> Resposta<String> {
    texto(Some(t.to_owned()), limite, campo)?
        .filter(|t| t.chars().count() >= minimo)
        .ok_or_else(|| Erro::invalido("falta_texto", format!("{campo}: escreva pelo menos {minimo} letras.")))
}

pub fn so_numeros(t: &str) -> String {
    t.chars().filter(char::is_ascii_digit).collect()
}

/// As quatro últimas letras: dá para reconhecer qual é, e não serve para usar.
pub fn fim(t: &str) -> String {
    let n = t.chars().count();
    if n < 12 { String::new() } else { t.chars().skip(n - 4).collect() }
}

/// O endereço da clínica como a pessoa o abriu. O nome já foi conferido na entrada da rota.
pub fn endereco(app: &App, h: &HeaderMap) -> Resposta<String> {
    let host = h.get(header::HOST).and_then(|h| h.to_str().ok()).ok_or(Erro::NaoEncontrado)?;
    let (nome, porta) = host.rsplit_once(':').unwrap_or((host, ""));
    let https = if app.config.cookie_seguro { "https" } else { "http" };
    Ok(match porta.parse::<u16>() {
        Ok(p) => format!("{https}://{nome}:{p}"),
        Err(_) => format!("{https}://{nome}"),
    })
}

/// Histórico. O segredo não passa por aqui: quem chama manda só nome e escolha.
pub async fn anota(
    tx: &mut Tx,
    s: &Sessao,
    acao: &'static str,
    alvo: &'static str,
    id: Option<Uuid>,
    detalhe: Value,
) -> Resposta<()> {
    auditoria::registra(tx, s, acao, alvo, id, Some(detalhe)).await
}

/// Uma linha do registro. `o_que` é frase nossa, nunca texto que veio de fora.
pub struct Linha<'a> {
    pub ligacao: &'a str,
    pub sentido: &'a str,
    pub o_que: &'a str,
    pub certa: bool,
    pub status: Option<i16>,
    pub ms: Option<i32>,
    pub erro: Option<&'a str>,
}

pub async fn registra(tx: &mut Tx, clinica: Uuid, l: Linha<'_>) -> Resposta<()> {
    sqlx::query(
        "with c as (select conta_ligacao($3, $6, $9)) \
         insert into ligacoes_registro (clinica_id, id, ligacao, sentido, o_que, situacao, status, ms, erro) \
         select $1, $2, $3, $4, $5, case when $6 then 'certa' else 'errada' end, $7, $8, left($9, 200) from c",
    )
    .bind(clinica)
    .bind(nucleo::novo_id())
    .bind(l.ligacao)
    .bind(l.sentido)
    .bind(l.o_que)
    .bind(l.certa)
    .bind(l.status)
    .bind(l.ms)
    .bind(l.erro)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub fn recusa(status: u16, codigo: &'static str, mensagem: impl Into<String>, espera: Option<i64>) -> Erro {
    Erro::Recusa {
        status: axum::http::StatusCode::from_u16(status).unwrap_or(axum::http::StatusCode::BAD_REQUEST),
        codigo,
        mensagem: mensagem.into(),
        espera,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn segredo_curto_nao_mostra_o_fim() {
        assert_eq!(fim("abcdefghijklmnop"), "mnop");
        assert_eq!(fim("abcdefgh"), "", "quatro letras de oito já é meia senha");
    }
}
