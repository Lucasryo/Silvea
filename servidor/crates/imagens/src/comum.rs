//! O que as telas e a Ponte usam: quem entra, texto conferido, datas e o histórico.

use nucleo::{App, Erro, Permissao, Resposta, Sessao, auditoria, banco::Tx, eventos, modulos};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

pub const MODULO: &str = "imagens";

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Dia(#[serde(with = "dia")] pub Date);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Hora(#[serde(with = "time::serde::rfc3339")] pub OffsetDateTime);

/// Quem abre imagem: a mesma pessoa que abre o prontuário.
pub async fn entra(app: &App, s: &Sessao, p: Permissao) -> Resposta<Tx> {
    s.exige(p)?;
    app.exige_modulo(s, MODULO).await?;
    app.tx(s).await
}

/// Exame pedido por outra profissão não aparece. Sem pedido, ninguém sabe de quem foi, e continua à vista.
macro_rules! da_profissao {
    ($n:literal) => {
        concat!(
            " not exists (select from imagem_pedidos q where q.clinica_id = e.clinica_id and q.id = e.pedido_id \
                 and q.profissional_id = any(",
            $n,
            ")) "
        )
    };
}
pub(crate) use da_profissao;

/// O exame existe para quem pergunta. Vale antes de abrir, medir, ligar, soltar e tirar.
pub async fn alcanca(tx: &mut Tx, s: &Sessao, estudo: Uuid) -> Resposta<()> {
    let outra = nucleo::areas::de_outra(tx, s).await?.profissionais;
    sqlx::query(concat!("select 1 from estudos e where e.id = $1 and", da_profissao!("$2")))
        .bind(estudo)
        .bind(outra)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    Ok(())
}

/// Dizer de quem é a imagem é trabalho de quem atende e de quem cadastra.
pub async fn entra_quem_liga(app: &App, s: &Sessao) -> Resposta<Tx> {
    if !s.permissoes.tem(Permissao::EditarProntuario) && !s.permissoes.tem(Permissao::EditarPaciente) {
        return Err(Erro::SemAcesso);
    }
    entra(app, s, Permissao::VerFichaPaciente).await
}

/// O módulo vale para a clínica, sem haver ninguém da equipe no pedido.
pub async fn ligado(app: &App, clinica: Uuid) -> Resposta<bool> {
    let a = app.ajustes(clinica).await?;
    Ok(modulos::acha(MODULO).is_some_and(|m| modulos::funciona(&a, m)))
}

pub fn recusa(status: u16, codigo: &'static str, mensagem: impl Into<String>, espera: Option<i64>) -> Erro {
    Erro::Recusa {
        status: axum::http::StatusCode::from_u16(status).unwrap_or(axum::http::StatusCode::BAD_REQUEST),
        codigo,
        mensagem: mensagem.into(),
        espera,
    }
}

/// Uma linha só, sem as pontas; vazio vira nada.
pub fn texto(t: Option<&str>, max: usize, campo: &str) -> Resposta<Option<String>> {
    let t = t.map(limpo).filter(|t| !t.is_empty());
    if t.as_ref().is_some_and(|t| t.chars().count() > max) {
        return Err(Erro::invalido("texto_longo", format!("{campo}: use até {max} letras.")));
    }
    Ok(t)
}
pub fn exige(t: &str, minimo: usize, max: usize, campo: &str) -> Resposta<String> {
    texto(Some(t), max, campo)?
        .filter(|t| t.chars().count() >= minimo)
        .ok_or_else(|| Erro::invalido("falta_texto", format!("{campo}: escreva pelo menos {minimo} letras.")))
}
fn limpo(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).collect()
}
/// O que veio de outro programa não é recusado por ser comprido: é cortado.
pub fn corta(t: &str, max: usize) -> String {
    limpo(t).chars().take(max).collect::<String>().trim().to_owned()
}

/// US, DX, CT: o nome do aparelho no DICOM, em duas a quatro letras.
pub fn modalidade(t: Option<&str>) -> Resposta<Option<String>> {
    let Some(t) = t.map(|t| t.trim().to_ascii_uppercase()).filter(|t| !t.is_empty()) else { return Ok(None) };
    if (2..=4).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_uppercase()) {
        Ok(Some(t))
    } else {
        Err(Erro::invalido("tipo_desconhecido", "Escolha o tipo de exame na lista."))
    }
}

/// Histórico e aviso às telas. O detalhe nunca leva nome nem texto clínico: a gerência lê o histórico sem abrir prontuário.
pub async fn anota(
    tx: &mut Tx,
    s: &Sessao,
    (alvo, acao): (&'static str, &'static str),
    id: Uuid,
    detalhe: Value,
    avisa: (&'static str, Uuid),
) -> Resposta<()> {
    auditoria::registra(tx, s, acao, alvo, Some(id), Some(detalhe)).await?;
    eventos::publica(tx, s.clinica.id, avisa.0, avisa.1, 0).await
}

/// A leitura do prontuário fica anotada, uma vez por hora.
pub async fn leu(tx: &mut Tx, s: &Sessao, paciente: Uuid) -> Resposta<()> {
    sqlx::query("select anota_leitura($1, p.id) from pacientes p where p.id = $2")
        .bind(s.usuario)
        .bind(paciente)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    Ok(())
}
