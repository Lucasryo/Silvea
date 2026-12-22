//! Avisos para a clínica inteira, com quem já leu.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::{
    recados::entra,
    tipos::{Dia, Hora, Lista, Mudanca, Pessoa, exige_texto, registra, texto},
};

#[derive(Serialize, FromRow)]
pub struct Aviso {
    id: Uuid,
    titulo: String,
    texto: String,
    de: Jsonb<Pessoa>,
    ate: Option<Dia>,
    criado_em: Hora,
    lido_em: Option<Hora>,
    leram: i64,
    /// Só para quem publica: é com ela que se cobra quem falta.
    faltam: Option<Jsonb<Vec<Pessoa>>>,
}

/// `$1` é a pessoa e `$2` diz se ela publica.
macro_rules! aviso {
    ($filtro:literal) => {
        concat!(
            "select m.id, m.titulo, m.texto, m.ate, m.criado_em, jsonb_build_object('id', u.id, 'nome', u.nome) as de, \
                    (select quando from mural_leituras l where l.aviso_id = m.id and l.usuario_id = $1) as lido_em, \
                    (select count(*) from mural_leituras l where l.aviso_id = m.id) as leram, \
                    case when $2 then (select coalesce(jsonb_agg(jsonb_build_object('id', f.id, 'nome', f.nome) order by f.nome), '[]') \
                      from usuarios f where f.ativo and not exists (select 1 from mural_leituras l \
                        where l.aviso_id = m.id and l.usuario_id = f.id)) end as faltam \
             from mural m join usuarios u on u.clinica_id = m.clinica_id and u.id = m.de where ",
            $filtro
        )
    };
}

fn publica_(s: &Sessao) -> bool {
    s.permissoes.tem(Permissao::GerenciarEquipe)
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Lista<Aviso>>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as(aviso!(
        "coalesce(m.ate >= (now() at time zone $3)::date, true) order by m.criado_em desc, m.id desc limit 50"
    ))
    .bind(s.usuario)
    .bind(publica_(&s))
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista { itens, cursor: None }))
}

async fn um(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Aviso> {
    sqlx::query_as(aviso!("m.id = $3"))
        .bind(s.usuario)
        .bind(publica_(s))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    titulo: String,
    texto: Option<String>,
    /// Último dia no mural. Sem ele, fica até alguém tirar.
    ate: Option<Dia>,
}

pub async fn publica(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Aviso>)> {
    s.exige(Permissao::GerenciarEquipe)?;
    entra(&app, &s).await?;
    let titulo = exige_texto(n.titulo, 2, 120, "Título")?;
    let texto = texto(n.texto, 1000, "Aviso")?.unwrap_or_default();
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    // Quem escreveu já leu.
    sqlx::query(
        "with m as (insert into mural (clinica_id, id, titulo, texto, de, ate) values ($1, $2, $3, $4, $5, $6) \
                    on conflict (clinica_id, id) do nothing returning id), \
              l as (insert into mural_leituras (clinica_id, aviso_id, usuario_id) select $1, id, $5 from m), \
              h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
                    select $1, id_em_ordem(), $5, 'publicou', 'mural', id from m) \
         select avisa('mural', id, 1) from m",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&titulo)
    .bind(&texto)
    .bind(s.usuario)
    .bind(n.ate)
    .execute(&mut *tx)
    .await?;
    let a = um(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(a)))
}

pub async fn lido(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<StatusCode> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let existe: bool = sqlx::query_scalar(
        "with m as (select id from mural where id = $2), \
              l as (insert into mural_leituras (clinica_id, aviso_id, usuario_id) select $1, id, $3 from m \
                    on conflict do nothing) \
         select exists (select 1 from m)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    if existe { Ok(StatusCode::NO_CONTENT) } else { Err(Erro::NaoEncontrado) }
}

pub async fn tira(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<StatusCode> {
    s.exige(Permissao::GerenciarEquipe)?;
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let titulo: String = sqlx::query_scalar("delete from mural where id = $1 returning titulo")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let m = Mudanca {
        acao: "tirou",
        alvo: "mural",
        id,
        versao: 0,
        detalhe: json!({ "titulo": titulo }),
        avisa: Some(("mural", id)),
    };
    registra(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
