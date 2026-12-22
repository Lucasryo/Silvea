//! Ligar uma televisão à clínica e o que ela vê. O segredo fica só no aparelho, no cabeçalho `x-tela`; o banco
//! conhece o resumo. Perdeu a televisão? Desligar corta na hora.

use std::fmt::Write as _;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Method, StatusCode},
};
use nucleo::{
    App, Erro, Permissao, Resposta, auditoria,
    clinica::DoEndereco,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::{Quem, exige_marca, novo_token, resume},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

/// O código da porta troca sozinho: foto antiga dele não avisa chegada de casa.
const JANELA: i64 = 600;

/// Sai do segredo da tela e da hora, sem guardar nada. Vale a janela de agora e a anterior.
fn codigo_da_porta(resumo: &[u8], janela: i64) -> String {
    let mut base = String::with_capacity(96);
    for b in resumo {
        let _ = write!(base, "{b:02x}");
    }
    let _ = write!(base, ":porta:{janela}");
    resume(&base).iter().take(8).fold(String::with_capacity(16), |mut t, b| {
        let _ = write!(t, "{b:02x}");
        t
    })
}

pub fn porta_vale(resumo: &[u8], codigo: &str, agora: i64) -> bool {
    let j = agora.div_euclid(JANELA);
    codigo == codigo_da_porta(resumo, j) || codigo == codigo_da_porta(resumo, j - 1)
}

fn segredo(h: &HeaderMap) -> Resposta<[u8; 32]> {
    h.get("x-tela")
        .and_then(|v| v.to_str().ok())
        .filter(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(resume)
        .ok_or(Erro::NaoEncontrado)
}

/// Uma televisão nova pede um código. Quem não for confirmada em quinze minutos some, e cabem vinte à espera.
pub async fn comeca(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
) -> Resposta<(StatusCode, Json<Value>)> {
    exige_marca(&Method::POST, &h)?;
    let (segredo, resumo) = novo_token()?;
    let mut tx = app.tx_da_clinica(c.id).await?;
    sqlx::query("delete from telas_sala where ligada_em is null and codigo_ate < now()")
        .execute(&mut *tx)
        .await?;
    let codigo: Option<String> = sqlx::query_scalar(
        "insert into telas_sala (clinica_id, id, segredo_hash, codigo, codigo_ate) \
         select $1, $2, $3, n.codigo, now() + interval '15 minutes' \
         from (select lpad((('x' || encode(substr($3::bytea, i, 4), 'hex'))::bit(32)::bigint % 1000000)::text, 6, '0') as codigo \
               from generate_series(1, 25, 4) i) n \
         where (select count(*) from telas_sala where ligada_em is null) < 20 \
             and not exists (select 1 from telas_sala t where t.codigo = n.codigo) limit 1 returning codigo",
    )
    .bind(c.id)
    .bind(novo_id())
    .bind(resumo.as_slice())
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let codigo = codigo.ok_or(Erro::MuitasTentativas { segundos: 300 })?;
    Ok((StatusCode::CREATED, Json(json!({ "segredo": segredo, "codigo": codigo }))))
}

#[derive(FromRow)]
struct Ligada {
    id: Uuid,
    codigo: Option<String>,
    nome: Option<String>,
    recado: Option<String>,
    so_o_primeiro: bool,
    ligada_em: Option<OffsetDateTime>,
    agora: OffsetDateTime,
}

#[derive(Serialize, FromRow)]
struct NaTela {
    id: Uuid,
    nome: String,
    sala: Option<String>,
    profissional: String,
    #[serde(with = "time::serde::rfc3339")]
    quando: OffsetDateTime,
}

/// O que a televisão mostra. Ela pergunta a cada poucos segundos: uma consulta curta, por índice.
pub async fn ve(State(app): State<App>, DoEndereco(c): DoEndereco, h: HeaderMap) -> Resposta<Json<Value>> {
    let resumo = segredo(&h)?;
    let mut tx = app.tx_da_clinica(c.id).await?;
    let t: Ligada = sqlx::query_as(
        "select id, codigo, nome, recado, so_o_primeiro, ligada_em, now() as agora from telas_sala \
         where segredo_hash = $1 and desligada_em is null and (ligada_em is not null or codigo_ate > now())",
    )
    .bind(resumo.as_slice())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if t.ligada_em.is_none() {
        return Ok(Json(json!({ "ligada": false, "codigo": t.codigo })));
    }
    let chamadas: Vec<NaTela> = sqlx::query_as(
        "select k.id, k.quando, s.nome as sala, f.curto as profissional, \
             split_part(n.nome, ' ', 1) || case when $2 or n.nome !~ ' ' then '' \
                 else ' ' || left(regexp_replace(n.nome, '^.* ', ''), 1) || '.' end as nome \
         from chamadas k join compromissos c on c.id = k.compromisso_id join profissionais f on f.id = c.profissional_id \
             left join salas s on s.id = k.sala_id \
             join lateral (select btrim(coalesce(p.nome_social, p.nome)) as nome from pacientes p where p.id = c.paciente_id) n on true \
         where k.quando >= date_trunc('day', now() at time zone $1) at time zone $1 and k.tirada_em is null \
         order by k.quando desc, k.id limit 8",
    )
    .bind(&c.fuso)
    .bind(t.so_o_primeiro)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let j = t.agora.unix_timestamp().div_euclid(JANELA);
    Ok(Json(json!({
        "ligada": true, "id": t.id, "nome": t.nome, "recado": t.recado, "clinica": c.nome, "fuso": c.fuso,
        "agora": t.agora.format(&time::format_description::well_known::Rfc3339).ok(),
        "porta": codigo_da_porta(&resumo, j), "chamadas": chamadas,
    })))
}

#[derive(Serialize, FromRow)]
struct Tela {
    id: Uuid,
    nome: String,
    recado: Option<String>,
    so_o_primeiro: bool,
    #[serde(with = "time::serde::rfc3339")]
    ligada_em: OffsetDateTime,
    por: String,
    versao: i32,
}

macro_rules! tela {
    ($antes:literal, $origem:literal, $resto:literal) => {
        concat!(
            $antes,
            " select t.id, t.nome, t.recado, t.so_o_primeiro, t.ligada_em, u.nome as por, t.versao from ",
            $origem,
            " t join usuarios u on u.id = t.ligada_por ",
            $resto
        )
    };
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::MovimentarFila)?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Tela> =
        sqlx::query_as(tela!("", "telas_sala", "where t.desligada_em is null order by t.ligada_em limit 50"))
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

#[derive(Deserialize)]
pub struct Liga {
    codigo: String,
    nome: String,
}

fn nome_vale(n: &str) -> Resposta<&str> {
    let n = n.trim();
    if (2..=60).contains(&n.chars().count()) {
        Ok(n)
    } else {
        Err(Erro::invalido("nome_invalido", "Dê um nome para a tela, como Recepção."))
    }
}

pub async fn liga(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Liga>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::MovimentarFila)?;
    let nome = nome_vale(&e.nome)?;
    let codigo: String = e.codigo.chars().filter(char::is_ascii_digit).collect();
    let mut tx = app.tx(&s).await?;
    let t: Option<Tela> = sqlx::query_as(tela!(
        "with t as (update telas_sala set nome = $2, ligada_por = $3, ligada_em = now(), codigo = null, codigo_ate = null \
          where codigo = $1 and codigo_ate > now() and ligada_em is null returning *)",
        "t",
        ""
    ))
    .bind(codigo)
    .bind(nome)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    let t = t.ok_or_else(|| {
        Erro::invalido("codigo_errado", "Este código não vale mais. Veja o que está na tela agora.")
    })?;
    auditoria::registra(&mut tx, &s, "ligou_tela", "tela", Some(t.id), Some(json!({ "nome": t.nome })))
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!(t))))
}

#[derive(Deserialize)]
pub struct Muda {
    versao: i32,
    nome: String,
    recado: Option<String>,
    #[serde(default)]
    so_o_primeiro: bool,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Muda>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::MovimentarFila)?;
    let nome = nome_vale(&e.nome)?;
    let recado = e.recado.as_deref().map(str::trim).filter(|r| !r.is_empty());
    if recado.is_some_and(|r| !(2..=160).contains(&r.chars().count())) {
        return Err(Erro::invalido("recado_invalido", "O recado cabe em até 160 letras."));
    }
    let mut tx = app.tx(&s).await?;
    let t: Option<Tela> = sqlx::query_as(tela!(
        "with t as (update telas_sala set nome = $3, recado = $4, so_o_primeiro = $5, versao = versao + 1 \
          where id = $1 and versao = $2 and ligada_em is not null and desligada_em is null returning *)",
        "t",
        ""
    ))
    .bind(id)
    .bind(e.versao)
    .bind(nome)
    .bind(recado)
    .bind(e.so_o_primeiro)
    .fetch_optional(&mut *tx)
    .await?;
    let t = t.ok_or(Erro::VersaoAntiga)?;
    auditoria::registra(&mut tx, &s, "mudou_tela", "tela", Some(id), Some(json!({ "nome": t.nome }))).await?;
    tx.commit().await?;
    Ok(Json(json!(t)))
}

pub async fn desliga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::MovimentarFila)?;
    let mut tx = app.tx(&s).await?;
    let nome: Option<String> = sqlx::query_scalar(
        "update telas_sala set desligada_em = coalesce(desligada_em, now()) where id = $1 and ligada_em is not null returning nome",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let nome = nome.ok_or(Erro::NaoEncontrado)?;
    auditoria::registra(&mut tx, &s, "desligou_tela", "tela", Some(id), Some(json!({ "nome": nome })))
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_codigo_da_porta_vale_por_duas_janelas_e_so_na_propria_tela() {
        let (a, b) = ([1u8; 32], [2u8; 32]);
        let c = codigo_da_porta(&a, 100);
        assert_eq!(c.len(), 16);
        assert!(porta_vale(&a, &c, 100 * JANELA) && porta_vale(&a, &c, 101 * JANELA + 5));
        assert!(!porta_vale(&a, &c, 102 * JANELA) && !porta_vale(&a, &c, 99 * JANELA));
        assert!(!porta_vale(&b, &c, 100 * JANELA));
    }
}
