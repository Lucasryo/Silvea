//! Quem usa, quanto, e quanto ocupa. Conta pessoas, nunca diz quem.

use axum::{Json, extract::State};
use nucleo::Resposta;
use serde_json::{Value, json};
use sqlx::types::Json as J;

use crate::{Casa, quem::Quem, recursos::hoje};

const LINHAS: &str = "select to_jsonb(x) from ( \
    with dia as (select clinica_id, dia, count(*) as n from plataforma_uso_dias where dia > $1 - 60 group by 1, 2), \
      d as (select clinica_id, count(*) filter (where dia > $1 - 30) as dias, max(dia) as ultima, \
           round(avg(n) filter (where dia > $1 - 30), 1) as media, coalesce(round(avg(n) filter (where dia <= $1 - 30), 1), 0) as antes from dia group by 1), \
      h as (select clinica_id, sum(pedidos) as pedidos, sum(falhas) as falhas from plataforma_uso_horas where hora > now() - interval '30 days' group by 1), \
      f as (select * from contas_das_clinicas()), \
      s as (select d.clinica_id, array_agg(coalesce(z.n, 0) order by g desc) as linha from d cross join generate_series(0, 29) g \
           left join dia z on z.clinica_id = d.clinica_id and z.dia = $1 - g group by 1) \
    select c.id, c.nome, p.nome as plano, limite_do_contrato(k, p, 'pessoas') as usuarios_ate, k.a_mais, teto_do_limite(c.id, 'pessoas') as cabem, k.situacao, coalesce(f.pessoas, 0) as pessoas, coalesce(f.com_fator, 0) as com_fator, \
      coalesce(f.sessoes, 0) as sessoes, coalesce(f.arquivos_mb, 0) as arquivos_mb, coalesce(d.dias, 0) as dias, coalesce(d.media, 0) as media, \
      coalesce(d.antes, 0) as antes, d.ultima, coalesce(h.pedidos, 0) as pedidos, coalesce(h.falhas, 0) as falhas, \
      coalesce(s.linha, array_fill(0::bigint, array[30])) as linha \
    from clinicas c join contratos k on k.clinica_id = c.id join planos p on p.id = k.plano_id \
      left join d on d.clinica_id = c.id left join h on h.clinica_id = c.id left join f on f.clinica_id = c.id left join s on s.clinica_id = c.id \
    order by coalesce(d.media, 0) desc, c.nome) x";

pub async fn linhas(casa: &Casa) -> Resposta<Vec<J<Value>>> {
    Ok(sqlx::query_scalar(LINHAS).bind(hoje()).fetch_all(&casa.banco).await?)
}

/// `GET /plataforma/uso`
pub async fn uso(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let itens = linhas(&casa).await?;
    let dias: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select $1 - g as dia, count(d.dia) as pessoas, count(distinct d.clinica_id) as clinicas \
           from generate_series(89, 0, -1) g left join plataforma_uso_dias d on d.dia = $1 - g group by g order by g desc) x",
    )
    .bind(hoje())
    .fetch_one(&casa.banco)
    .await?;
    Ok(Json(json!({ "itens": itens, "dias": dias })))
}
