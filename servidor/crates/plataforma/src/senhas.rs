//! O sinal de senha dividida: o mesmo acesso em dois computadores ao mesmo tempo, em vários dias. Só mostra a conta para
//! uma pessoa da Silvea conversar com a clínica. Não barra ninguém, e nunca diz de quem é o acesso.

use axum::{Json, extract::State};
use nucleo::Resposta;
use serde_json::{Value, json};
use sqlx::types::Json as J;

use crate::{Casa, quem::Quem};

/// Olha quem está usando agora e guarda o maior número do dia. Rodar de novo, ou em dois servidores, não soma.
pub async fn anota(casa: &Casa) -> Resposta<()> {
    sqlx::query("select anota_acessos_juntos()").execute(&casa.banco).await?;
    Ok(())
}

/// `GET /plataforma/senhas-divididas`
pub async fn lista(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let itens: Vec<J<Value>> = sqlx::query_scalar(
        "select to_jsonb(x) from (select c.id, c.nome, j.acessos, j.dias, j.maior from acessos_juntos_das_clinicas() j \
           join clinicas c on c.id = j.clinica_id order by j.dias desc, j.acessos desc, c.nome limit 200) x",
    )
    .fetch_all(&casa.banco)
    .await?;
    Ok(Json(json!({ "itens": itens })))
}
