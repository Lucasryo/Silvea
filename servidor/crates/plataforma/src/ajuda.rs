//! Pedir ajuda à Silvea, de dentro da clínica. Quem abriu vê o seu, e a gerência vê todos. O texto não pode levar
//! paciente: a tela avisa, e daqui saem documento, telefone e e-mail antes de gravar.
//!
//! Vale também com a clínica suspensa, que é quando mais se precisa falar com alguém.

use std::fmt::Write as _;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos::publica,
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use time::{Duration, OffsetDateTime, UtcOffset, Weekday};
use uuid::Uuid;

use crate::clinicas::medido;

const PAGINA: usize = 50;
/// Chamados e respostas de uma pessoa por hora. Acima disto é tela em laço.
const POR_HORA: i64 = 30;

/// Dia do calendário, com ou sem o ano, para um retorno não virar telefone.
fn e_data(p: &str) -> bool {
    let corta = |c: char| p.split(c).map(str::len).collect::<Vec<_>>();
    matches!(corta('/')[..], [1..=2, 1..=2] | [1..=2, 1..=2, 2 | 4]) || matches!(corta('-')[..], [4, 2, 2])
}

/// Um número de documento ou de telefone tem oito algarismos ou mais, com ou sem ponto, traço e espaço no meio.
fn solta(sai: &mut String, junto: &mut String) {
    if junto.chars().filter(char::is_ascii_digit).count() >= 8 {
        let resto = junto.len() - junto.trim_end().len();
        let espaco = junto[junto.len() - resto..].to_owned();
        sai.push_str("[número]");
        sai.push_str(&espaco);
    } else {
        sai.push_str(junto);
    }
    junto.clear();
}

/// Tira do texto CPF, CNPJ, telefone e e-mail, e deixa o resto como a pessoa escreveu.
pub fn sem_documento(t: &str) -> String {
    let mut sai = String::with_capacity(t.len());
    let mut junto = String::new();
    for pedaco in t.split_inclusive(char::is_whitespace) {
        let p = pedaco.trim_end();
        let espaco = &pedaco[p.len()..];
        let miolo = p.trim_matches(|c: char| !c.is_alphanumeric());
        let numero = !miolo.is_empty()
            && miolo.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '/' | '(' | ')'))
            && !e_data(miolo);
        if numero || (p.is_empty() && !junto.is_empty()) {
            junto.push_str(pedaco);
            continue;
        }
        solta(&mut sai, &mut junto);
        if e_data(miolo) {
            sai.push_str(pedaco);
            continue;
        }
        if p.contains('@') && p.len() > 3 {
            let _ = write!(sai, "[e-mail]{espaco}");
            continue;
        }
        // Colado em outra coisa: `CPF:12345678909`, `tel.11987654321`.
        let mut dentro = String::new();
        for c in p.chars() {
            if c.is_ascii_digit() || (!dentro.is_empty() && matches!(c, '.' | '-' | '/')) {
                dentro.push(c);
            } else {
                solta(&mut sai, &mut dentro);
                sai.push(c);
            }
        }
        solta(&mut sai, &mut dentro);
        sai.push_str(espaco);
    }
    solta(&mut sai, &mut junto);
    sai.trim().to_owned()
}

/// Até quando a Silvea responde: quem parou de trabalhar, uma hora; alta, quatro; o resto, um dia útil.
pub fn prazo(prioridade: &str, agora: OffsetDateTime) -> OffsetDateTime {
    match prioridade {
        "parou" => return agora + Duration::hours(1),
        "alta" => return agora + Duration::hours(4),
        _ => {}
    }
    let mut t = agora.to_offset(UtcOffset::from_hms(-3, 0, 0).unwrap_or(UtcOffset::UTC));
    let fim_de_semana = |t: OffsetDateTime| matches!(t.weekday(), Weekday::Saturday | Weekday::Sunday);
    // Escrito no fim de semana, o dia começa a contar na segunda.
    while fim_de_semana(t) {
        t = t.replace_time(time::Time::MIDNIGHT) + Duration::days(1);
    }
    t += Duration::days(1);
    while fim_de_semana(t) {
        t += Duration::days(1);
    }
    t
}

/// As oito letras do erro, como a tela mostrou: `3F9A-21BC`.
fn codigo(t: &str) -> Resposta<String> {
    let c: String =
        t.chars().filter(|c| *c != '-' && !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
    if c.len() == 8 && c.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(c)
    } else {
        Err(Erro::invalido("codigo_invalido", "O código do erro tem oito letras e números."))
    }
}

macro_rules! chamado {
    ($mensagens:literal, $resto:literal) => {
        concat!(
            "select jsonb_build_object('id', c.id, 'n', c.n, 'quem', c.quem, 'meu', c.usuario_id = $2, 'assunto', c.assunto, \
                'situacao', c.situacao, 'prioridade', c.prioridade, 'codigo', c.codigo, 'tela', c.tela, 'criado_em', c.criado_em, \
                'mexeu_em', c.mexeu_em, 'prazo_em', c.prazo_em, 'nota', c.nota, 'versao', c.versao",
            $mensagens,
            ") from ajuda_chamados c where c.clinica_id = $1 and ($3 or c.usuario_id = $2) ",
            $resto
        )
    };
}

/// A gerência vê os da clínica toda.
fn ve_todos(s: &Sessao) -> bool {
    s.permissoes.tem(Permissao::ConfigurarModulos)
}

async fn inteiro(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Value> {
    let v: Option<J<Value>> = sqlx::query_scalar(chamado!(
        ", 'mensagens', (select coalesce(jsonb_agg(jsonb_build_object('quando', m.quando, 'de', m.de, 'quem', m.quem, 'texto', m.texto) order by m.quando, m.id), '[]') \
             from (select * from ajuda_mensagens m where m.clinica_id = c.clinica_id and m.chamado_id = c.id and m.de <> 'nota' order by m.quando desc, m.id desc limit 200) m)",
        "and c.id = $4"
    ))
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(ve_todos(s))
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(v.ok_or(Erro::NaoEncontrado)?.0)
}

#[derive(Deserialize)]
pub struct Pagina {
    cursor: Option<i64>,
}
pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(p): Busca<Pagina>) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let mut l: Vec<J<Value>> =
        sqlx::query_scalar(chamado!("", "and ($4::bigint is null or c.n < $4) order by c.n desc limit $5"))
            .bind(s.clinica.id)
            .bind(s.usuario)
            .bind(ve_todos(&s))
            .bind(p.cursor)
            .bind(PAGINA as i64 + 1)
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let cursor = l.last().filter(|_| mais).map(|c| c["n"].clone());
    Ok(Json(json!({ "itens": l, "cursor": cursor })))
}

pub async fn um(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let v = inteiro(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(v))
}

/// Uma pessoa por vez, e um teto por hora.
async fn cabe(tx: &mut Tx, s: &Sessao) -> Resposta<()> {
    let n: i64 = sqlx::query_scalar(
        "select count(*) from auditoria where clinica_id = $1 and usuario_id = $2 and alvo = 'ajuda' and quando > now() - interval '1 hour'",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .fetch_one(&mut **tx)
    .await?;
    if n < POR_HORA { Ok(()) } else { Err(Erro::MuitasTentativas { segundos: 600 }) }
}

async fn fala(tx: &mut Tx, s: &Sessao, chamado: Uuid, id: Uuid, texto: &str) -> Resposta<bool> {
    Ok(sqlx::query(
        "insert into ajuda_mensagens (clinica_id, id, chamado_id, de, quem, texto) values ($1, $2, $3, 'clinica', $4, $5) \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(chamado)
    .bind(&s.nome)
    .bind(texto)
    .execute(&mut **tx)
    .await?
    .rows_affected()
        == 1)
}

fn texto_limpo(t: &str) -> Resposta<String> {
    Ok(sem_documento(&medido(t, 1, 4000, "Mensagem")?).chars().take(4000).collect())
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    assunto: String,
    texto: String,
    tela: Option<String>,
    codigo: Option<String>,
    /// É o pedido do dinheiro de volta: Meu plano mostra o andamento dele.
    #[serde(default)]
    devolver: bool,
}
pub async fn abre(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let assunto: String = sem_documento(&medido(&n.assunto, 3, 120, "Assunto")?).chars().take(120).collect();
    let texto = texto_limpo(&n.texto)?;
    let codigo = n.codigo.as_deref().filter(|c| !c.trim().is_empty()).map(codigo).transpose()?;
    // O nome da tela é do nosso código. Qualquer outra coisa não entra.
    let tela = n.tela.filter(|t| {
        (1..=60).contains(&t.len())
            && t.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'/'))
    });
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let entrou = sqlx::query(
        "insert into ajuda_chamados (clinica_id, id, usuario_id, quem, assunto, tela, codigo, prazo_em, devolver) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9) on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .bind(&s.nome)
    .bind(assunto)
    .bind(tela)
    .bind(codigo)
    .bind(prazo("normal", OffsetDateTime::now_utc()))
    .bind(n.devolver)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        let e = Erro::from(e);
        if e.regra() == Some("ajuda_chamados_id_key") {
            Erro::conflito("id_repetido", "Este pedido já foi usado. Abra outro.")
        } else {
            e
        }
    })?
    .rows_affected()
        == 1;
    if entrou {
        cabe(&mut tx, &s).await?;
        fala(&mut tx, &s, id, novo_id(), &texto).await?;
        auditoria::registra(&mut tx, &s, "pediu_ajuda", "ajuda", Some(id), None).await?;
        publica(&mut tx, s.clinica.id, "ajuda", id, 1).await?;
    }
    let v = inteiro(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Deserialize)]
pub struct Mensagem {
    id: Option<Uuid>,
    texto: String,
}
/// Escrever de novo num chamado resolvido abre outra vez.
pub async fn escreve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mensagem>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let texto = texto_limpo(&m.texto)?;
    let mut tx = app.tx(&s).await?;
    let c = inteiro(&mut tx, &s, id).await?;
    if fala(&mut tx, &s, id, m.id.unwrap_or_else(novo_id), &texto).await? {
        cabe(&mut tx, &s).await?;
        let prioridade = c["prioridade"].as_str().unwrap_or("normal");
        let versao: i32 = sqlx::query_scalar(
            "update ajuda_chamados set situacao = case when situacao = 'novo' then 'novo' else 'andando' end, resolvido_em = null, \
               mexeu_em = now(), prazo_em = coalesce(prazo_em, $3), versao = versao + 1 where clinica_id = $1 and id = $2 returning versao",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(prazo(prioridade, OffsetDateTime::now_utc()))
        .fetch_one(&mut *tx)
        .await?;
        auditoria::registra(&mut tx, &s, "escreveu_ajuda", "ajuda", Some(id), None).await?;
        publica(&mut tx, s.clinica.id, "ajuda", id, versao).await?;
    }
    let v = inteiro(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Deserialize)]
pub struct Resolvido {
    nota: Option<i16>,
}
pub async fn resolve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(r): Corpo<Resolvido>,
) -> Resposta<Json<Value>> {
    if r.nota.is_some_and(|n| !(1..=5).contains(&n)) {
        return Err(Erro::invalido("nota_invalida", "A nota vai de 1 a 5."));
    }
    let mut tx = app.tx(&s).await?;
    inteiro(&mut tx, &s, id).await?;
    let versao: i32 = sqlx::query_scalar(
        "update ajuda_chamados set situacao = 'resolvido', resolvido_em = coalesce(resolvido_em, now()), prazo_em = null, \
           mexeu_em = now(), nota = coalesce($3, nota), versao = versao + 1 where clinica_id = $1 and id = $2 returning versao",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(r.nota)
    .fetch_one(&mut *tx)
    .await?;
    auditoria::registra(&mut tx, &s, "resolveu_ajuda", "ajuda", Some(id), None).await?;
    publica(&mut tx, s.clinica.id, "ajuda", id, versao).await?;
    let v = inteiro(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use time::macros::datetime;

    #[test]
    fn documento_e_telefone_nao_passam() {
        for (de, para) in [
            ("O CPF 123.456.789-09 não entra", "O CPF [número] não entra"),
            ("CPF:12345678909, e agora?", "CPF:[número], e agora?"),
            ("ligue (11) 98765-4321 por favor", "ligue [número] por favor"),
            ("ligue 11 98765 4321", "ligue [número]"),
            ("+55 11 98765-4321 é o dela", "[número] é o dela"),
            ("CNPJ 12.345.678/0001-95\ne o resto", "CNPJ [número]\ne o resto"),
            ("escrevi para nair@exemplo.com ontem", "escrevi para [e-mail] ontem"),
            ("tel.11987654321", "tel.[número]"),
            // O que explica o problema fica.
            ("Dia 21/12/2026 às 10:20 deu erro 500", "Dia 21/12/2026 às 10:20 deu erro 500"),
            ("De 2026-12-21 a 2026-12-22", "De 2026-12-21 a 2026-12-22"),
            ("São R$ 1.234,56 em 3 parcelas", "São R$ 1.234,56 em 3 parcelas"),
            ("  Não  abre\n\na agenda  ", "Não  abre\n\na agenda"),
            ("", ""),
        ] {
            assert_eq!(sem_documento(de), para);
        }
    }

    #[test]
    fn prazo_conta_dia_util() {
        let t = |p, a| prazo(p, a).to_offset(UtcOffset::UTC);
        let sexta = datetime!(2026-12-18 15:00 UTC);
        assert_eq!(t("parou", sexta), datetime!(2026-12-18 16:00 UTC));
        assert_eq!(t("alta", sexta), datetime!(2026-12-18 19:00 UTC));
        assert_eq!(t("normal", sexta), datetime!(2026-12-21 15:00 UTC), "sexta vira segunda");
        assert_eq!(t("normal", datetime!(2026-12-21 15:00 UTC)), datetime!(2026-12-22 15:00 UTC));
        assert_eq!(
            t("normal", datetime!(2026-12-19 20:00 UTC)),
            datetime!(2026-12-22 03:00 UTC),
            "sábado conta da segunda"
        );
        assert_eq!(codigo(" 3F9A-21BC").unwrap(), "3f9a21bc");
        assert!(codigo("3f9a21bz").is_err() && codigo("3f9a").is_err());
    }
}
