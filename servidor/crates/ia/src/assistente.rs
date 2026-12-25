//! As conversas do Assistente. O servidor só guarda: o que cada fala mostra é da tela, e quem faz o que foi pedido são
//! as rotas de sempre. Só quem escreveu lê, nem a gerência, e a conversa some sozinha.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

const POR_PAGINA: usize = 50;
const POR_VEZ: usize = 20;
const POR_CONVERSA: i64 = 400;
const CONTEUDO_MAX: usize = 16 * 1024;
const TITULO_MAX: usize = 80;

#[derive(Serialize, sqlx::FromRow)]
pub struct Conversa {
    id: Uuid,
    titulo: String,
    #[serde(with = "rfc3339")]
    mexido_em: OffsetDateTime,
}

#[derive(Deserialize)]
pub struct Pagina {
    cursor: Option<String>,
}

/// A hora e o id da última da página, e não só o id: se alguém continua aquela conversa, ela sobe, e a página seguinte
/// segue de onde estava.
fn le_cursor(c: &str) -> Option<(OffsetDateTime, Uuid)> {
    let (micros, id) = c.split_once('.')?;
    let quando = OffsetDateTime::from_unix_timestamp_nanos(micros.parse::<i128>().ok()? * 1000).ok()?;
    Some((quando, id.parse().ok()?))
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(p): Busca<Pagina>) -> Resposta<Json<Value>> {
    app.exige_modulo(&s, "assistente").await?;
    let desde = match p.cursor.as_deref() {
        None => None,
        Some(c) => Some(
            le_cursor(c)
                .ok_or_else(|| Erro::invalido("pedido_invalido", "Abra a lista de conversas de novo."))?,
        ),
    };
    let mut tx = app.tx(&s).await?;
    let mut l: Vec<Conversa> = match desde {
        None => {
            sqlx::query_as(
                "select id, titulo, mexido_em from assistente_conversas \
                 where clinica_id = clinica_atual() and usuario_id = $1 and apagada_em is null \
                 order by mexido_em desc, id desc limit 51",
            )
            .bind(s.usuario)
            .fetch_all(&mut *tx)
            .await?
        }
        Some((quando, id)) => {
            sqlx::query_as(
                "select id, titulo, mexido_em from assistente_conversas \
                 where clinica_id = clinica_atual() and usuario_id = $1 and apagada_em is null and (mexido_em, id) < ($2, $3) \
                 order by mexido_em desc, id desc limit 51",
            )
            .bind(s.usuario)
            .bind(quando)
            .bind(id)
            .fetch_all(&mut *tx)
            .await?
        }
    };
    tx.commit().await?;
    let mais = l.len() > POR_PAGINA;
    l.truncate(POR_PAGINA);
    let cursor =
        l.last().filter(|_| mais).map(|c| format!("{}.{}", c.mexido_em.unix_timestamp_nanos() / 1000, c.id));
    Ok(Json(json!({ "itens": l, "cursor": cursor })))
}

pub async fn le(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    app.exige_modulo(&s, "assistente").await?;
    let mut tx = app.tx(&s).await?;
    let v: Option<Value> = sqlx::query_scalar(
        "select jsonb_build_object('id', c.id, 'titulo', c.titulo, 'mexido_em', c.mexido_em, 'falas', \
           (select coalesce(jsonb_agg(jsonb_build_object('id', f.id, 'quem', f.quem, 'conteudo', f.conteudo, \
                      'criado_em', f.criado_em) order by f.n), '[]') \
            from assistente_falas f where f.clinica_id = c.clinica_id and f.conversa_id = c.id)) \
         from assistente_conversas c where c.id = $1 and c.usuario_id = $2 and c.apagada_em is null",
    )
    .bind(id)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    v.map(Json).ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize, Serialize)]
pub struct Fala {
    id: Uuid,
    quem: String,
    conteudo: Value,
}

#[derive(Deserialize)]
pub struct Falas {
    titulo: String,
    falas: Vec<Fala>,
}

fn confere(e: &Falas) -> Resposta<()> {
    let titulo = e.titulo.trim().chars().count();
    if !(1..=TITULO_MAX).contains(&titulo) {
        return Err(Erro::invalido("titulo_invalido", "Dê um título à conversa, com até 80 letras."));
    }
    if !(1..=POR_VEZ).contains(&e.falas.len()) {
        return Err(Erro::invalido("falas_demais", "Guarde de 1 a 20 falas por vez."));
    }
    let mut ids: Vec<Uuid> = e.falas.iter().map(|f| f.id).collect();
    ids.sort_unstable();
    ids.dedup();
    let certa =
        |f: &Fala| matches!(f.quem.as_str(), "pessoa" | "silvea") && f.conteudo.is_object() && !f.id.is_nil();
    if ids.len() != e.falas.len() || !e.falas.iter().all(certa) {
        return Err(Erro::invalido("pedido_invalido", "As falas não chegaram inteiras."));
    }
    if e.falas.iter().any(|f| f.conteudo.to_string().len() > CONTEUDO_MAX) {
        return Err(Erro::invalido("fala_longa", "Esta fala é grande demais para guardar."));
    }
    Ok(())
}

/// Cria a conversa se é a primeira fala, acrescenta o que é novo e troca o conteúdo do que já estava: o cartão mudou de
/// estado. Repetir o mesmo pedido não duplica nada.
pub async fn fala(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Falas>,
) -> Resposta<Json<Conversa>> {
    app.exige_modulo(&s, "assistente").await?;
    confere(&e)?;
    let mut tx = app.tx(&s).await?;
    // A linha da conversa fica presa até o fim: duas abas falando ao mesmo tempo entram uma depois da outra. De outra
    // pessoa, ou apagada, nada muda e a resposta é a de quem não existe.
    let conversa: Conversa = sqlx::query_as(
        "insert into assistente_conversas as c (clinica_id, id, usuario_id, titulo) values ($1, $2, $3, $4) \
         on conflict (clinica_id, id) do update set titulo = excluded.titulo, mexido_em = now(), \
           some_em = now() + interval '90 days' where c.usuario_id = $3 and c.apagada_em is null \
         returning id, titulo, mexido_em",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .bind(e.titulo.trim())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let total = grava(&mut tx, &s, id, &e.falas).await?;
    if total > POR_CONVERSA {
        return Err(cheia());
    }
    tx.commit().await?;
    Ok(Json(conversa))
}

fn cheia() -> Erro {
    Erro::conflito("conversa_cheia", "Esta conversa ficou longa demais. Comece outra.")
}

/// As novas entram depois da última, na ordem em que vieram. Devolve quantas falas a conversa tem agora.
async fn grava(tx: &mut Tx, s: &Sessao, conversa: Uuid, falas: &[Fala]) -> Resposta<i64> {
    sqlx::query_scalar(
        "with vieram as (select (x.f ->> 'id')::uuid as id, x.f ->> 'quem' as quem, x.f -> 'conteudo' as conteudo, x.i \
                         from jsonb_array_elements($3) with ordinality x(f, i)), \
              ultima as (select coalesce(max(n), 0) as n from assistente_falas where clinica_id = $1 and conversa_id = $2), \
              trocadas as (update assistente_falas f set conteudo = v.conteudo from vieram v \
                           where f.clinica_id = $1 and f.conversa_id = $2 and f.id = v.id returning f.id), \
              novas as (select v.*, (select n from ultima) + row_number() over (order by v.i) as n from vieram v \
                        where not exists (select from assistente_falas f \
                                          where f.clinica_id = $1 and f.conversa_id = $2 and f.id = v.id)), \
              entraram as (insert into assistente_falas (clinica_id, conversa_id, id, n, quem, conteudo) \
                           select $1, $2, id, n, quem, conteudo from novas where n <= 400) \
         select (select n from ultima) + (select count(*) from novas)",
    )
    .bind(s.clinica.id)
    .bind(conversa)
    .bind(sqlx::types::Json(falas))
    .fetch_one(&mut **tx)
    .await
    .map_err(Erro::from)
}

/// Sai da lista na hora e some de vez em uma semana. Até lá, `voltar` traz de novo.
pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    app.exige_modulo(&s, "assistente").await?;
    let mut tx = app.tx(&s).await?;
    let n = sqlx::query(
        "update assistente_conversas set \
           some_em = case when apagada_em is null then least(some_em, now() + interval '7 days') else some_em end, \
           apagada_em = coalesce(apagada_em, now()) where id = $1 and usuario_id = $2",
    )
    .bind(id)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    if n == 0 { Err(Erro::NaoEncontrado) } else { Ok(StatusCode::NO_CONTENT) }
}

pub async fn volta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Conversa>> {
    app.exige_modulo(&s, "assistente").await?;
    let mut tx = app.tx(&s).await?;
    let c: Option<Conversa> = sqlx::query_as(
        "update assistente_conversas set apagada_em = null, some_em = mexido_em + interval '90 days' \
         where id = $1 and usuario_id = $2 returning id, titulo, mexido_em",
    )
    .bind(id)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    c.map(Json).ok_or(Erro::NaoEncontrado)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cursor_estranho_nao_quebra() {
        let id = Uuid::now_v7();
        assert!(le_cursor(&format!("1766327000123456.{id}")).is_some());
        for c in ["", ".", "1", "x.y", &format!("9999999999999999999999.{id}"), &format!("1.{id}x")] {
            assert!(le_cursor(c).is_none(), "{c}");
        }
    }
}
