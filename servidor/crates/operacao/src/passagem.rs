//! Passagem do dia: quem sai conta o que ficou, e quem recebe confirma com o PIN. As tarefas abertas da lista
//! passam para quem recebeu.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::{
    recados::entra,
    tipos::{Dia, Hora, Lista, Pessoa, exige_texto, traduz},
};

#[derive(Serialize, FromRow)]
pub struct Passagem {
    id: Uuid,
    dia: Dia,
    de: Jsonb<Pessoa>,
    para: Jsonb<Pessoa>,
    texto: String,
    tarefas: Jsonb<Vec<NaLista>>,
    criada_em: Hora,
    lida_em: Option<Hora>,
}

#[derive(Serialize, Deserialize)]
struct NaLista {
    id: Uuid,
    texto: String,
    feita_em: Option<Hora>,
}

/// Quem passou, quem recebe e quem cuida da equipe. `$1` é a pessoa e `$2` diz se vê todas.
macro_rules! passagem {
    ($filtro:literal) => {
        concat!(
            "select g.id, g.dia, g.texto, g.criada_em, g.lida_em, jsonb_build_object('id', d.id, 'nome', d.nome) as de, \
                    jsonb_build_object('id', p.id, 'nome', p.nome) as para, \
                    (select coalesce(jsonb_agg(jsonb_build_object('id', t.id, 'texto', t.texto, 'feita_em', t.feita_em) \
                            order by t.prazo nulls last, t.id), '[]') from tarefas t where t.id = any (g.tarefas)) as tarefas \
             from passagens g join usuarios d on d.clinica_id = g.clinica_id and d.id = g.usuario_id \
             join usuarios p on p.clinica_id = g.clinica_id and p.id = g.para \
             where ($2 or g.usuario_id = $1 or g.para = $1) and ",
            $filtro
        )
    };
}

fn ve_todas(s: &Sessao) -> bool {
    s.permissoes.tem(Permissao::GerenciarEquipe)
}

#[derive(Deserialize)]
pub struct Filtro {
    /// Sem ele, hoje.
    dia: Option<Dia>,
}

pub async fn do_dia(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Lista<Passagem>>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as(passagem!(
        "g.dia = coalesce($3, (now() at time zone $4)::date) order by g.criada_em desc limit 100"
    ))
    .bind(s.usuario)
    .bind(ve_todas(&s))
    .bind(f.dia)
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista { itens, cursor: None }))
}

async fn uma(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Passagem> {
    sqlx::query_as(passagem!("g.id = $3"))
        .bind(s.usuario)
        .bind(ve_todas(s))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    para: Uuid,
    texto: String,
    #[serde(default)]
    tarefas: Vec<Uuid>,
}

pub async fn passa(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(mut n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Passagem>)> {
    entra(&app, &s).await?;
    if n.para == s.usuario {
        return Err(Erro::invalido("consigo_mesma", "Escolha quem recebe."));
    }
    let texto = exige_texto(n.texto, 2, 4000, "Passagem")?;
    n.tarefas.sort_unstable();
    n.tarefas.dedup();
    if n.tarefas.len() > 100 {
        return Err(Erro::invalido("tarefas_demais", "Passe até 100 tarefas de uma vez."));
    }
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let (para, minhas): (bool, i64) = sqlx::query_as(
        "with ok as (select exists (select 1 from usuarios where id = $4 and ativo) as para, \
                (select count(*) from tarefas where id = any ($6) and feita_em is null \
                   and (para = $3 or para_cargo = $7)) as minhas), \
              g as (insert into passagens (clinica_id, id, dia, usuario_id, para, texto, tarefas) \
                    select $1, $2, (now() at time zone $8)::date, $3, $4, $5, $6 from ok \
                    where para and minhas = cardinality($6) on conflict (clinica_id, id) do nothing returning id), \
              h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    select $1, id_em_ordem(), $3, 'passou_o_dia', 'passagem', id, \
                           jsonb_build_object('para', $4, 'tarefas', $6) from g), \
              a as (select avisa('tarefa', id, 1) from g) \
         select para, minhas from ok left join a on true",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .bind(n.para)
    .bind(&texto)
    .bind(&n.tarefas)
    .bind(s.cargo.nome())
    .bind(&s.clinica.fuso)
    .fetch_one(&mut *tx)
    .await
    .map_err(traduz)?;
    if !para {
        return Err(Erro::NaoEncontrado);
    }
    let r = uma(&mut tx, &s, id).await;
    if r.is_err() && minhas != n.tarefas.len() as i64 {
        return Err(Erro::invalido("tarefa_de_outro", "Só dá para passar tarefa sua que ainda está aberta."));
    }
    let g = r?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(g)))
}

#[derive(Deserialize)]
pub struct Receber {
    pin: String,
}

pub async fn recebe(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(r): Corpo<Receber>,
) -> Resposta<Json<Passagem>> {
    entra(&app, &s).await?;
    app.exige_pin(&s, &r.pin).await?;
    let mut tx = app.tx(&s).await?;
    sqlx::query(
        "with g as (update passagens set lida_em = now() where id = $1 and para = $2 and lida_em is null \
                    returning clinica_id, id, tarefas), \
              t as (update tarefas t set para = $2, para_cargo = null, versao = versao + 1 from g \
                    where t.id = any (g.tarefas) and t.feita_em is null), \
              h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    select clinica_id, id_em_ordem(), $2, 'recebeu_o_dia', 'passagem', id, \
                           jsonb_build_object('tarefas', tarefas) from g) \
         select avisa('tarefa', id, 2) from g",
    )
    .bind(id)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    let g = uma(&mut tx, &s, id).await?;
    tx.commit().await?;
    // Quem passou e quem cuida da equipe leem, mas só quem foi escolhida recebe.
    if g.para.id == s.usuario { Ok(Json(g)) } else { Err(Erro::SemAcesso) }
}
