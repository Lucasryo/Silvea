//! O que todas as ferramentas usam: texto que entra, página, versão e o registro no fim de cada mudança.

use nucleo::{Erro, Resposta, Sessao, areas, auditoria, banco::Tx, eventos};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};
use time::{Date, OffsetDateTime, macros::datetime};
use uuid::Uuid;

pub const PAGINA: usize = 30;

time::serde::format_description!(pub dia, Date, "[year]-[month]-[day]");

#[derive(Deserialize)]
pub struct Pagina {
    pub cursor: Option<String>,
}

#[derive(Deserialize)]
pub struct Versao {
    pub versao: i32,
}

/// Num `PATCH`, separa o campo que não veio do que veio vazio.
pub fn veio<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

/// O mesmo para dia.
pub fn veio_dia<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<Date>>, D::Error> {
    dia::option::deserialize(d).map(Some)
}

/// Sem as pontas, e vazio vira nada. `campo` é como a tela chama: "O lote".
pub fn texto(t: Option<String>, max: usize, campo: &str) -> Resposta<Option<String>> {
    let Some(t) = t else { return Ok(None) };
    let t = t.trim();
    if t.contains('\0') || t.chars().count() > max {
        return Err(Erro::invalido("texto_longo", format!("{campo} passa de {max} letras.")));
    }
    Ok((!t.is_empty()).then(|| t.to_owned()))
}

/// Nome de uma linha só, que não pode faltar.
pub fn nome(t: &str, max: usize, campo: &str) -> Resposta<String> {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    texto(Some(t), max, campo)?
        .filter(|t| t.chars().count() >= 2)
        .ok_or_else(|| Erro::invalido("falta_nome", format!("{campo} precisa de pelo menos 2 letras.")))
}

fn estranho() -> Erro {
    Erro::invalido("pedido_invalido", "O endereço veio incompleto.")
}

/// Microssegundos e id do último que apareceu. Sem ele, começa do mais novo.
pub fn le_cursor(c: Option<&str>) -> Resposta<(OffsetDateTime, Uuid)> {
    let Some(c) = c.filter(|c| !c.is_empty()) else {
        return Ok((datetime!(9999-12-31 0:00 UTC), Uuid::max()));
    };
    c.split_once('_')
        .and_then(|(q, id)| {
            let q = OffsetDateTime::from_unix_timestamp_nanos(i128::from(q.parse::<i64>().ok()?) * 1000);
            Some((q.ok()?, id.parse().ok()?))
        })
        .ok_or_else(estranho)
}

pub fn cursor(quando: OffsetDateTime, id: Uuid) -> String {
    format!("{}_{}", quando.unix_timestamp_nanos() / 1000, id.simple())
}

/// O mesmo por dia. Sem ele, começa em `comeco`.
pub fn le_cursor_de_dia(c: Option<&str>, comeco: (Date, Uuid)) -> Resposta<(Date, Uuid)> {
    let Some(c) = c.filter(|c| !c.is_empty()) else { return Ok(comeco) };
    c.split_once('_')
        .and_then(|(q, id)| Some((Date::from_julian_day(q.parse().ok()?).ok()?, id.parse().ok()?)))
        .ok_or_else(estranho)
}

pub fn cursor_de_dia(dia: Date, id: Uuid) -> String {
    format!("{}_{}", dia.to_julian_day(), id.simple())
}

/// Corta a linha a mais que diz se tem outra página, e escreve o cursor da última que fica.
pub fn em_pagina<T>(mut itens: Vec<(Value, T)>, cursor: impl FnOnce(&T) -> String) -> Value {
    let mais = itens.len() > PAGINA;
    itens.truncate(PAGINA);
    let cursor = itens.last().filter(|_| mais).map(|(_, m)| cursor(m));
    json!({ "itens": itens.into_iter().map(|(v, _)| v).collect::<Vec<_>>(), "cursor": cursor })
}

/// Histórico e aviso ao vivo, sempre com o paciente como dono. No detalhe vai só o id: nem o nome da ficha nem o
/// da vacina entram no histórico, que a gerência lê sem abrir prontuário.
pub async fn anota(
    tx: &mut Tx,
    s: &Sessao,
    acao: &'static str,
    paciente: Uuid,
    tipo: &'static str,
    id: Uuid,
    versao: i32,
) -> Resposta<()> {
    anota_calado(tx, s, acao, paciente, id).await?;
    eventos::publica(tx, s.clinica.id, tipo, paciente, versao).await
}

/// Só o histórico, sem avisar as outras telas.
pub async fn anota_calado(
    tx: &mut Tx,
    s: &Sessao,
    acao: &'static str,
    paciente: Uuid,
    id: Uuid,
) -> Resposta<()> {
    auditoria::registra(tx, s, acao, "paciente", Some(paciente), Some(json!({ "id": id }))).await
}

/// O paciente existe nesta clínica, e a leitura do prontuário dele fica anotada.
pub async fn leu(tx: &mut Tx, s: &Sessao, paciente: Uuid) -> Resposta<()> {
    let ha: Option<i32> =
        sqlx::query_scalar("select anota_leitura($2, p.id) from pacientes p where p.id = $1")
            .bind(paciente)
            .bind(s.usuario)
            .fetch_optional(&mut **tx)
            .await?;
    ha.map(|_| ()).ok_or(Erro::NaoEncontrado)
}

/// As áreas da clínica e a deste profissional: a que a gerência disse, senão a do conselho dele. Sem ninguém, a
/// principal da clínica.
async fn as_areas(tx: &mut Tx, profissional: Option<Uuid>) -> Resposta<(Vec<String>, &'static str)> {
    let (casa, dita, conselho): (Vec<String>, Option<String>, Option<String>) = sqlx::query_as(
        "select coalesce((select c.areas from clinica_areas c), '{}'), p.area, coalesce(f.conselho, p.conselho) \
         from (values (1)) x left join profissionais p on p.id = $1 \
         left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id",
    )
    .bind(profissional)
    .fetch_one(&mut **tx)
    .await?;
    let area = areas::da_pessoa(dita.as_deref(), conselho.as_deref(), &casa).id;
    Ok((casa, area))
}

pub async fn area_de(tx: &mut Tx, profissional: Option<Uuid>) -> Resposta<&'static str> {
    as_areas(tx, profissional).await.map(|(_, area)| area)
}

/// Uma profissão não vê nada da outra. Quem atende, em clínica de mais de uma, só alcança a própria área; quem não
/// atende e a clínica de uma área só não têm o que separar. O que nunca teve área escrita continua à vista.
pub async fn so_a_dela(tx: &mut Tx, s: &Sessao) -> Resposta<Option<&'static str>> {
    if s.profissional.is_none() {
        return Ok(None);
    }
    let (casa, area) = as_areas(tx, s.profissional).await?;
    Ok((areas::da_clinica(&casa).len() > 1).then_some(area))
}

pub fn outra_area() -> Erro {
    Erro::invalido("outra_area", "Isto é de outra profissão. Use a sua área.")
}

/// O dia de hoje na hora da clínica.
pub async fn hoje(tx: &mut Tx, s: &Sessao) -> Resposta<Date> {
    Ok(sqlx::query_scalar("select (now() at time zone $1)::date")
        .bind(&s.clinica.fuso)
        .fetch_one(&mut **tx)
        .await?)
}

/// Ninguém registra o que ainda não aconteceu. Cinco minutos de folga para o relógio do aparelho.
pub fn ja_foi(quando: OffsetDateTime) -> Resposta<OffsetDateTime> {
    if quando > OffsetDateTime::now_utc() + time::Duration::minutes(5) {
        return Err(Erro::invalido("data_futura", "A data é depois de agora. Confira."));
    }
    if quando.year() < 1900 {
        return Err(Erro::invalido("data_invalida", "Confira a data."));
    }
    Ok(quando)
}

/// O banco barra o que é de atendimento encerrado, ou de mais de um dia. `outra` diz o que fazer no lugar.
pub fn fixo(e: Erro, outra: &str) -> Erro {
    match e.regra() {
        Some("ja_encerrado") => {
            Erro::conflito("ja_encerrado", format!("O atendimento já foi encerrado. {outra}"))
        }
        Some("passou_um_dia") => {
            Erro::conflito("passou_um_dia", format!("Passou um dia desde o registro. {outra}"))
        }
        Some("atendimento_de_outro") => Erro::NaoEncontrado,
        _ => e,
    }
}

/// Versão certa grava; se não gravou, ou não existe, ou alguém mudou antes.
pub fn velha<T>(achou: Option<T>) -> Resposta<T> {
    achou.ok_or(Erro::VersaoAntiga)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;

    #[test]
    fn cursor_vai_e_volta_e_recusa_lixo() {
        let (q, id) = (datetime!(2026-12-21 13:20:01.123456 UTC), Uuid::from_u128(7));
        assert_eq!(le_cursor(Some(&cursor(q, id))).unwrap(), (q, id));
        let d = date!(2026 - 12 - 21);
        assert_eq!(le_cursor_de_dia(Some(&cursor_de_dia(d, id)), (Date::MIN, id)).unwrap(), (d, id));
        for t in ["x", "1_2", "_", "99999999999999999999_00000000000000000000000000000007"] {
            assert!(le_cursor(Some(t)).is_err() && le_cursor_de_dia(Some(t), (d, id)).is_err(), "{t}");
        }
        assert_eq!(le_cursor(None).unwrap().1, Uuid::max());
    }

    #[test]
    fn texto_vazio_vira_nada_e_o_comprido_diz_o_campo() {
        assert_eq!(texto(Some("  ".into()), 5, "O lote").unwrap(), None);
        assert_eq!(texto(Some(" ação ".into()), 4, "O lote").unwrap().as_deref(), Some("ação"));
        assert!(texto(Some("abcdef".into()), 5, "O lote").unwrap_err().to_string().contains("O lote"));
        assert!(texto(Some("a\0".into()), 5, "O lote").is_err());
        assert_eq!(nome(" Dose   única ", 40, "O nome").unwrap(), "Dose única");
        assert!(nome("a", 40, "O nome").is_err());
    }
}
