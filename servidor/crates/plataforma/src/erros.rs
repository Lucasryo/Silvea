//! O mesmo defeito mil vezes é uma linha só, com começo, fim, dono e quem sentiu.

use std::collections::HashMap;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    erro::{Busca, Caminho, Corpo},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::historia,
    quem::{Opera, Quem},
    sistema,
};

#[derive(Deserialize)]
pub struct Filtro {
    estado: Option<String>,
    origem: Option<String>,
    busca: Option<String>,
    ordem: Option<String>,
}

const CAMPOS: &str = "e.id, e.origem, e.titulo, e.onde, e.primeira, e.ultima, e.vezes, e.versao_primeira, e.versao_ultima, \
    e.estado, e.resolvido_em, e.resolvido_na, e.voltou_em, e.versao, \
    case when u.id is not null then jsonb_build_object('id', u.id, 'nome', u.nome) end as dono, \
    e.primeira > now() - interval '24 hours' as novo, \
    (select count(*) from plataforma_erros_clinicas k where k.erro_id = e.id) as clinicas, erro_e_lentidao(e) as lento, \
    (select array_agg(coalesce(x.vezes, 0) order by g desc) from generate_series(0, 23) g left join plataforma_erros_horas x \
       on x.erro_id = e.id and x.hora = date_trunc('hour', now()) - make_interval(hours => g)) as horas";

pub async fn lista(State(casa): State<Casa>, _q: Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    let estado = f.estado.unwrap_or_else(|| "aberto".into());
    if !matches!(estado.as_str(), "aberto" | "resolvido" | "ignorado" | "todos") {
        return Err(Erro::invalido("estado_desconhecido", "Escolha um estado da lista."));
    }
    let ordem = match f.ordem.as_deref() {
        None | Some("ultima") => "x.ultima desc",
        Some("vezes") => "(select sum(v) from unnest(x.horas) v) desc, x.ultima desc",
        Some("novo") => "x.primeira desc",
        Some("clinicas") => "x.clinicas desc, x.ultima desc",
        _ => return Err(Erro::invalido("ordem_desconhecida", "Escolha uma ordem da lista.")),
    };
    let busca: String = f.busca.unwrap_or_default().trim().chars().take(80).collect();
    let mut tx = casa.tx().await?;
    // Só junta os pedaços fixos acima.
    let l: J<Value> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select coalesce(jsonb_agg(to_jsonb(x) order by {ordem}), '[]') from (select {CAMPOS} from plataforma_erros e \
           left join plataforma_usuarios u on u.id = e.dono_id \
           where ($1 = 'todos' or e.estado = $1) and ($2::text is null or e.origem = $2) \
             and ($3 = '' or position(lower($3) in lower(e.titulo || ' ' || e.onde)) > 0) order by e.ultima desc limit 200) x"
    )))
    .bind(&estado)
    .bind(&f.origem)
    .bind(&busca)
    .fetch_one(&mut *tx)
    .await?;
    let contas: Vec<(String, i64)> =
        sqlx::query_as("select estado, count(*) from plataforma_erros group by 1")
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    let somas: HashMap<String, i64> = contas.into_iter().collect();
    Ok(Json(json!({ "itens": l, "somas": somas })))
}

pub async fn um(State(casa): State<Casa>, _q: Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let e: Option<J<Value>> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select to_jsonb(x) from (select {CAMPOS}, e.pilha, \
           (select coalesce(jsonb_agg(jsonb_build_object('hora', h.hora, 'vezes', h.vezes) order by h.hora), '[]') from plataforma_erros_horas h \
              where h.erro_id = e.id and h.hora > now() - interval '14 days') as linha, \
           (select coalesce(jsonb_agg(jsonb_build_object('id', c.id, 'nome', c.nome, 'vezes', k.vezes, 'ultima', k.ultima) order by k.vezes desc), '[]') \
              from (select * from plataforma_erros_clinicas k where k.erro_id = e.id order by k.vezes desc limit 20) k join clinicas c on c.id = k.clinica_id) as onde_foi, \
           (select coalesce(jsonb_agg(to_jsonb(r)), '[]') from (select r.id, r.em, r.servidor, r.versao, r.metodo, r.rota, r.status, r.ms, r.aparelho, c.nome as clinica \
              from plataforma_registros r left join clinicas c on c.id = r.clinica_id where r.erro_id = e.id order by r.em desc limit 20) r) as vezes_recentes, \
           (select coalesce(jsonb_agg(jsonb_build_object('aparelho', a.aparelho, 'vezes', a.n) order by a.n desc), '[]') from (select aparelho, count(*) as n \
              from plataforma_registros where erro_id = e.id and aparelho is not null group by 1 order by 2 desc limit 6) a) as aparelhos, \
           (select coalesce(jsonb_agg(jsonb_build_object('id', h.id, 'quando', h.quando, 'acao', h.acao, 'quem', q.nome, 'detalhe', h.detalhe) order by h.n), '[]') \
              from plataforma_historico h left join plataforma_usuarios q on q.id = h.usuario_id where h.detalhe ? 'erro' and h.detalhe->>'erro' = e.id::text) as passos \
         from plataforma_erros e left join plataforma_usuarios u on u.id = e.dono_id where e.id = $1) x"
    )))
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut v = e.ok_or(Erro::NaoEncontrado)?.0;
    v["rodando"] = json!(sistema::versao());
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Muda {
    versao: i32,
    estado: Option<String>,
    /// A correção sai só na próxima versão: esta pode continuar falhando sem reabrir.
    #[serde(default)]
    na_proxima: bool,
    /// `eu` assume, `ninguem` larga.
    dono: Option<String>,
}

pub async fn muda(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Muda>,
) -> Resposta<StatusCode> {
    if m.estado.as_deref().is_some_and(|e| !matches!(e, "aberto" | "resolvido" | "ignorado")) {
        return Err(Erro::invalido("estado_desconhecido", "Escolha um estado da lista."));
    }
    if m.dono.as_deref().is_some_and(|d| !matches!(d, "eu" | "ninguem")) {
        return Err(Erro::invalido("dono_desconhecido", "Diga se você assume ou larga."));
    }
    let mut tx = casa.tx().await?;
    let titulo: Option<String> = sqlx::query_scalar(
        "update plataforma_erros set versao = versao + 1, estado = coalesce($3, estado), \
           resolvido_em = case when $3 = 'resolvido' then now() when $3 is not null then null else resolvido_em end, \
           resolvido_na = case when $3 = 'resolvido' then $4 when $3 is not null then null else resolvido_na end, \
           voltou_em = case when $3 is not null then null else voltou_em end, \
           dono_id = case $5 when 'eu' then $6 when 'ninguem' then null else dono_id end \
         where id = $1 and versao = $2 returning titulo",
    )
    .bind(id)
    .bind(m.versao)
    .bind(&m.estado)
    .bind(m.na_proxima.then(sistema::versao))
    .bind(&m.dono)
    .bind(q.id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(titulo) = titulo else {
        let existe: bool = sqlx::query_scalar("select exists (select 1 from plataforma_erros where id = $1)")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        return Err(if existe { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    };
    let acao = match (m.estado.as_deref(), m.dono.as_deref()) {
        (Some("resolvido"), _) => "resolveu_erro",
        (Some("ignorado"), _) => "ignorou_erro",
        (Some(_), _) => "reabriu_erro",
        (_, Some("eu")) => "assumiu_erro",
        _ => "largou_erro",
    };
    historia(&mut tx, &q, acao, None, json!({ "erro": id, "titulo": titulo, "na_proxima": m.na_proxima }))
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
