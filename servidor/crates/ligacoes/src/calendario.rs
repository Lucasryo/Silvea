//! A agenda no calendário do celular, só para olhar. O endereço é a chave: quem o tem lê, e por isso vai o mínimo, só
//! ocupado ou as iniciais. Formato iCalendar, RFC 5545.

use std::fmt::Write as _;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use nucleo::{
    App, Erro, Resposta,
    clinica::DoEndereco,
    diario::minuto_de_agora,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::{Quem, novo_token, resume},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{OffsetDateTime, UtcOffset, macros::format_description};
use uuid::Uuid;

use crate::comum::{Hora, MODULO, anota, endereco, entra, ligado};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Mostra {
    Ocupado,
    Iniciais,
}

#[derive(Serialize, FromRow)]
pub struct Item {
    id: Uuid,
    profissional_id: Option<Uuid>,
    /// Nulo é a agenda de todos.
    profissional: Option<String>,
    mostra: Mostra,
    quem: String,
    quem_ativo: bool,
    criado_em: Hora,
    lido_em: Option<Hora>,
    versao: i32,
}

macro_rules! item {
    ($depois:literal) => {
        concat!(
            "select k.id, k.profissional_id, d.nome as profissional, k.mostra, u.nome as quem, u.ativo as quem_ativo, k.criado_em, k.lido_em, k.versao \
             from ligacoes_calendarios k join usuarios u on u.clinica_id = k.clinica_id and u.id = coalesce(k.responsavel, k.criado_por) \
             left join profissionais d on d.clinica_id = k.clinica_id and d.id = k.profissional_id ",
            $depois
        )
    };
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Item> = sqlx::query_as(item!("order by k.id desc limit 100")).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Novo {
    id: Option<Uuid>,
    profissional_id: Option<Uuid>,
    mostra: Mostra,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    h: HeaderMap,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    entra(&app, &s).await?;
    let id = n.id.unwrap_or_else(novo_id);
    let (segredo, resumo) = novo_token()?;
    let mut tx = app.tx(&s).await?;
    let novo = sqlx::query(
        "insert into ligacoes_calendarios (clinica_id, id, profissional_id, mostra, resumo, criado_por) values ($1, $2, $3, $4, $5, $6) \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(n.profissional_id)
    .bind(n.mostra)
    .bind(resumo.as_slice())
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        let e = Erro::from(e);
        if e.regra().is_some_and(|r| r.ends_with("_fkey")) { Erro::NaoEncontrado } else { e }
    })?
    .rows_affected()
        > 0;
    if novo {
        anota(
            &mut tx,
            &s,
            "criou",
            "calendario",
            Some(id),
            json!({ "profissional_id": n.profissional_id, "mostra": n.mostra }),
        )
        .await?;
    }
    let item: Item = sqlx::query_as(item!("where k.id = $1"))
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    let mut v = serde_json::to_value(item).map_err(|e| Erro::Interno(e.to_string()))?;
    v["endereco"] =
        if novo { format!("{}/calendario/{segredo}.ics", endereco(&app, &h)?).into() } else { Value::Null };
    Ok((StatusCode::CREATED, Json(v)))
}

/// O endereço para na hora. Outro calendário tem outro endereço.
pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let foi = sqlx::query("delete from ligacoes_calendarios where id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if foi == 0 {
        return Err(Erro::NaoEncontrado);
    }
    anota(&mut tx, &s, "apagou", "calendario", Some(id), json!({})).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(FromRow)]
struct Visita {
    id: Uuid,
    inicio: Hora,
    fim: Hora,
    nome: Option<String>,
    curto: String,
    versao: i32,
}

/// Google, Apple e Outlook perguntam de tempos em tempos. Um mês para trás e seis para a frente.
pub async fn le(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    Caminho(arquivo): Caminho<String>,
) -> Resposta<Response> {
    let segredo = arquivo.strip_suffix(".ics").filter(|s| s.len() == 64).ok_or(Erro::NaoEncontrado)?;
    let resumo = resume(segredo);
    if !ligado(&app, c.id, MODULO).await? {
        return Err(Erro::NaoEncontrado);
    }
    let mut marca = [0u8; 16];
    marca.copy_from_slice(&resumo[..16]);
    if !app.freios.passa(Uuid::from_bytes(marca), minuto_de_agora(), 20) {
        return Err(Erro::MuitasTentativas { segundos: 60 });
    }
    let mut tx = app.tx_da_clinica(c.id).await?;
    let (de_quem, mostra): (Option<Uuid>, Mostra) = sqlx::query_as(
        "with k as (update ligacoes_calendarios set lido_em = now() where resumo = $1 and not exists (select 1 from ligacoes_paradas p where p.ligacao = 'calendario') \
                      and exists (select from usuarios u where u.id = coalesce(responsavel, criado_por) and u.ativo) \
                    returning profissional_id, mostra) \
         select k.profissional_id, k.mostra from k cross join lateral (select conta_ligacao('calendario', true)) z",
    )
    .bind(resumo.as_slice())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let l: Vec<Visita> = sqlx::query_as(
        "select c.id, c.inicio, c.fim, case when $2 then coalesce(p.nome_social, p.nome) end as nome, d.curto, c.versao \
         from compromissos c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
         join profissionais d on d.clinica_id = c.clinica_id and d.id = c.profissional_id \
         where c.inicio > now() - interval '30 days' and c.inicio < now() + interval '180 days' \
           and ($1::uuid is null or c.profissional_id = $1) and c.situacao not in ('cancelado', 'faltou') \
         order by c.inicio, c.id limit 5000",
    )
    .bind(de_quem)
    .bind(mostra == Mostra::Iniciais)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let texto = escreve(&c.nome, &l, de_quem.is_none());
    Ok((
        [
            (header::CONTENT_TYPE, "text/calendar; charset=utf-8"),
            (header::CACHE_CONTROL, "private, max-age=300"),
            (header::HeaderName::from_static("x-robots-tag"), "noindex, nofollow"),
        ],
        texto,
    )
        .into_response())
}

/// "Nair de Souza Coelho" vira "N. C.". Só a primeira e a última: as do meio já ajudam a adivinhar.
fn iniciais(nome: &str) -> String {
    let l: Vec<char> =
        nome.split_whitespace().filter_map(|p| p.chars().next()).filter(|c| c.is_alphabetic()).collect();
    match (l.first(), l.last()) {
        (Some(a), Some(b)) if l.len() > 1 => format!("{}. {}.", a.to_uppercase(), b.to_uppercase()),
        (Some(a), _) => format!("{}.", a.to_uppercase()),
        _ => "Ocupado".into(),
    }
}

fn escapa(t: &str) -> String {
    t.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace(['\n', '\r'], " ")
}

/// Linha de no máximo 75 bytes. A que passa continua na seguinte, com um espaço na frente.
fn linha(sai: &mut String, t: &str) {
    let mut n = 0;
    for c in t.chars() {
        if n + c.len_utf8() > 74 {
            sai.push_str("\r\n ");
            n = 1;
        }
        sai.push(c);
        n += c.len_utf8();
    }
    sai.push_str("\r\n");
}

fn hora(t: OffsetDateTime) -> String {
    t.to_offset(UtcOffset::UTC)
        .format(format_description!("[year][month][day]T[hour][minute][second]Z"))
        .unwrap_or_default()
}

fn escreve(clinica: &str, l: &[Visita], todos: bool) -> String {
    let agora = hora(OffsetDateTime::now_utc());
    let mut s = String::with_capacity(300 + l.len() * 220);
    for t in [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//Silvea//Agenda//PT",
        "CALSCALE:GREGORIAN",
        "METHOD:PUBLISH",
    ] {
        linha(&mut s, t);
    }
    linha(&mut s, &format!("X-WR-CALNAME:{}", escapa(clinica)));
    linha(&mut s, "REFRESH-INTERVAL;VALUE=DURATION:PT15M");
    for v in l {
        let mut titulo = v.nome.as_deref().map_or_else(|| "Ocupado".into(), iniciais);
        if todos {
            let _ = write!(titulo, ", {}", v.curto);
        }
        linha(&mut s, "BEGIN:VEVENT");
        linha(&mut s, &format!("UID:{}@silvea", v.id));
        linha(&mut s, &format!("DTSTAMP:{agora}"));
        linha(&mut s, &format!("SEQUENCE:{}", v.versao));
        linha(&mut s, &format!("DTSTART:{}", hora(v.inicio.0)));
        linha(&mut s, &format!("DTEND:{}", hora(v.fim.0)));
        linha(&mut s, &format!("SUMMARY:{}", escapa(&titulo)));
        linha(&mut s, "CLASS:PRIVATE");
        linha(&mut s, "END:VEVENT");
    }
    linha(&mut s, "END:VCALENDAR");
    s
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn as_iniciais_nao_dizem_quem_e() {
        assert_eq!(iniciais("Nair de Souza Coelho"), "N. C.");
        assert_eq!(iniciais("Érica"), "É.");
        assert_eq!(iniciais("  "), "Ocupado");
    }

    #[test]
    fn linha_comprida_continua_na_de_baixo() {
        let mut s = String::new();
        linha(&mut s, &format!("X-WR-CALNAME:{}", "Clínica ".repeat(20)));
        assert!(s.split("\r\n").all(|l| l.len() <= 75), "{s}");
        assert_eq!(
            s.replace("\r\n ", "").trim_end(),
            format!("X-WR-CALNAME:{}", "Clínica ".repeat(20)).trim_end()
        );
        assert_eq!(escapa("a;b,c\\d\ne"), "a\\;b\\,c\\\\d e");
    }
}
