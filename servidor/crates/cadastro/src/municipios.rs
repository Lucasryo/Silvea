//! Municípios do IBGE, para o endereço sair com o código certo. Igual para todas as clínicas.

use axum::{Json, extract::State, http::header, response::IntoResponse};
use nucleo::{App, Resposta, erro::Busca, sessao::Quem};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct Qual {
    #[serde(default)]
    busca: String,
    #[serde(default)]
    uf: String,
}

/// Com `busca`, os 20 mais parecidos. Só com `uf`, o estado inteiro (o maior tem 853).
pub async fn busca(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Qual>,
) -> Resposta<impl IntoResponse> {
    let texto: String = q.busca.chars().take(80).collect();
    let mut tx = app.tx(&s).await?;
    // `position` não tem coringa: `%` digitado é só uma letra. Quem começa pelo que foi digitado vem antes.
    let l: Vec<Value> = sqlx::query_scalar(
        "with q as (select ' ' || btrim(regexp_replace(sem_acento($1), '[^a-z0-9]+', ' ', 'g')) as t, nullif(upper(btrim($2)), '') as uf) \
         select jsonb_build_object('ibge', m.ibge, 'nome', m.nome, 'uf', m.uf) from municipios m, q \
         where (q.uf is null or m.uf = q.uf) and case when q.t = ' ' then q.uf is not null else position(q.t in m.busca) > 0 end \
         order by q.t <> ' ' and not starts_with(m.busca, q.t), case when q.t = ' ' then 0 else length(m.busca) end, m.busca, m.uf \
         limit (select case when t = ' ' then 1000 else 20 end from q)",
    )
    .bind(texto)
    .bind(&q.uf)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    // Não é dado de ninguém e quase não muda: o navegador pode guardar por um dia.
    Ok(([(header::CACHE_CONTROL, "private, max-age=86400")], Json(json!({ "itens": l }))))
}
