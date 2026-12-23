//! O que quem desenvolve olha antes de mexer: a versão no ar, o que o banco já recebeu, o que está na fila e como andam
//! as portas para fora.

use axum::{Json, extract::State};
use nucleo::Resposta;
use serde_json::{Value, json};
use sqlx::types::Json as J;

use crate::{Casa, pecas::Tela, quem::Quem, sistema::versao};

pub async fn dev(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    casa.guarda(Tela::Dev, 10, conta(&casa)).await.map(Json)
}

async fn conta(casa: &Casa) -> Resposta<Value> {
    let mut tx = casa.tx().await?;
    let migracoes: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(jsonb_build_object('n', version, 'nome', description, 'em', installed_on) order by version desc), '[]') \
         from (select version, description, installed_on from _sqlx_migrations order by version desc limit 100) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    let filas: J<Value> = sqlx::query_scalar(
        "select jsonb_agg(to_jsonb(x)) from (select nome, esperando, coalesce(mais_velha_s, 0) as mais_velha_s, falhas from filas_das_clinicas() \
           union all select 'Avisos para outros sistemas', count(*), coalesce(greatest(0, extract(epoch from now() - min(aconteceu_em)))::bigint, 0), \
             count(*) filter (where tentativa > 1) from ligacoes_entregas where situacao in ('espera', 'mandando')) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    let tarefas: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(jsonb_build_object('nome', nome, 'servidor', servidor, 'ultima', ultima, 'certo', certo, 'ms', ms, 'cada_s', cada_s, \
             'falhas', falhas) order by nome, servidor), '[]') from (select * from plataforma_tarefas order by nome, servidor limit 200) t",
    )
    .fetch_one(&mut *tx)
    .await?;
    let banco: J<Value> = sqlx::query_scalar(
        "select jsonb_build_object('conexoes', count(*), 'cabem', current_setting('max_connections')::int, \
             'travas', count(*) filter (where wait_event_type = 'Lock'), \
             'consultas', count(*) filter (where state = 'active' and pid <> pg_backend_pid()), \
             'mais_longa_s', coalesce(floor(extract(epoch from now() - min(query_start) filter (where state = 'active' and pid <> pg_backend_pid()))), 0)) \
         from pg_stat_activity where datname = current_database() and backend_type = 'client backend'",
    )
    .fetch_one(&mut *tx)
    .await?;
    // A API aberta mede a própria rota como qualquer outra. O que falha por culpa de quem chama conta como recusado.
    let api: J<Value> = sqlx::query_scalar(
        "with r as (select rota, sum(pedidos) as n, sum(falhas + recusados) as ruins, sum(soma_ms) as ms from plataforma_rotas_horas \
             where hora > now() - interval '24 hours' and rota ~ '^[A-Z]+ (/api/v1)?/aberta(/|$)' group by rota) \
         select jsonb_build_object('chamadas_24h', coalesce((select sum(n) from r), 0), 'erradas', coalesce((select sum(ruins) from r), 0), \
           'chaves_ativas', (select count(*) from ligacoes_chaves where cortada_em is null and expira_em > now()), \
           'por_rota', (select coalesce(jsonb_agg(jsonb_build_object('rota', rota, 'chamadas', n, 'erradas', ruins, 'ms', round(ms / greatest(n, 1))) order by n desc, rota), '[]') \
              from (select * from r order by n desc, rota limit 30) z))",
    )
    .fetch_one(&mut *tx)
    .await?;
    let avisos: J<Value> = sqlx::query_scalar(
        "select jsonb_build_object('certos', coalesce(sum(certas), 0), 'errados', coalesce(sum(erradas), 0), \
             'esperando', (select count(*) from ligacoes_entregas where situacao in ('espera', 'mandando'))) \
         from ligacoes_contas where ligacao = 'avisos' and hora > now() - interval '24 hours'",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(json!({
        "versao": versao(), "migracoes": migracoes, "filas": filas, "tarefas": tarefas, "banco": banco, "api": api, "avisos": avisos,
    }))
}
