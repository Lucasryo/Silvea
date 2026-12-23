//! Vários preços de uma vez. Quem calcula é a tela, na prévia: aqui entra o preço que a pessoa viu e aprovou,
//! e vale tudo ou nada. Um passo só no histórico, que o desfazer volta inteiro.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, erro::Corpo, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    dinheiro::TETO,
    tipos::{com_historico, escrita},
};

const MAIOR: usize = 1000;

#[derive(Deserialize)]
pub struct Reajuste {
    #[serde(default)]
    atendimentos: Vec<Atendimento>,
    #[serde(default)]
    procedimentos: Vec<Linha>,
}

#[derive(Deserialize, Serialize)]
struct Linha {
    id: Uuid,
    versao: i32,
    preco: i64,
}

#[derive(Deserialize, Serialize)]
struct Atendimento {
    id: Uuid,
    versao: i32,
    /// Vazio é atendimento sem preço próprio: só mudou o de alguém da equipe.
    preco: Option<i64>,
    /// Quem cobra diferente do preço da casa.
    #[serde(default)]
    pessoas: Vec<DePessoa>,
}

#[derive(Deserialize, Serialize)]
struct DePessoa {
    id: Uuid,
    preco: i64,
}

/// Repetido no mesmo pedido, o banco escolheria um dos dois sem dizer qual.
fn sem_repetir(ids: impl Iterator<Item = Uuid>) -> bool {
    let mut v: Vec<_> = ids.collect();
    let n = v.len();
    v.sort_unstable();
    v.dedup();
    v.len() == n
}

/// `POST /precos/reajuste`
pub async fn reajusta(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(r): Corpo<Reajuste>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarFaturamento)?;
    if !r.atendimentos.is_empty() {
        s.exige(Permissao::GerenciarEquipe)?;
    }
    let quantos = r.atendimentos.len() + r.procedimentos.len();
    if quantos == 0 || quantos > MAIOR {
        return Err(Erro::invalido("nada_escolhido", "Escolha pelo menos um preço para mudar."));
    }
    let certo = |p: i64| (0..=TETO).contains(&p);
    let todos = r.procedimentos.iter().all(|x| certo(x.preco))
        && r.atendimentos
            .iter()
            .all(|x| x.preco.is_none_or(certo) && x.pessoas.iter().all(|p| certo(p.preco)));
    let unicos = sem_repetir(r.procedimentos.iter().map(|x| x.id))
        && sem_repetir(r.atendimentos.iter().map(|x| x.id))
        && r.atendimentos.iter().all(|x| sem_repetir(x.pessoas.iter().map(|p| p.id)));
    if !todos || !unicos {
        return Err(Erro::invalido("valor_invalido", "Confira os preços."));
    }
    let pessoas: Vec<Value> = r
        .atendimentos
        .iter()
        .flat_map(|x| x.pessoas.iter().map(|p| json!({ "tipo": x.id, "id": p.id, "preco": p.preco })))
        .collect();

    let mut tx = app.tx(&s).await?;
    let mudou: i32 = escrita(
        concat!(
            "with t as (update tipos_atendimento x set preco = coalesce(n.preco, x.preco), versao = x.versao + 1 \
                 from jsonb_to_recordset($3) n(id uuid, versao int, preco bigint) \
                 where x.id = n.id and x.versao = n.versao returning x.id), \
               q as (update profissional_tipos x set preco = n.preco \
                 from jsonb_to_recordset($4) n(tipo uuid, id uuid, preco bigint) \
                 where x.tipo_id = n.tipo and x.profissional_id = n.id returning 1), \
               p as (update procedimentos x set preco = n.preco, versao = x.versao + 1 \
                 from jsonb_to_recordset($5) n(id uuid, versao int, preco bigint) \
                 where x.id = n.id and x.versao = n.versao returning x.id), \
               c as (select (select count(*) from t)::int as t, (select count(*) from q)::int as q, \
                            (select count(*) from p)::int as p), \
               m as (select $1::uuid as id, c.t + c.q + c.p as versao, \
                            jsonb_build_object('atendimentos', c.t, 'procedimentos', c.p) as detalhe from c)",
            com_historico!("reajustou_precos", "clinica")
        ),
        &s,
    )
    .bind(json!(r.atendimentos))
    .bind(json!(pessoas))
    .bind(json!(r.procedimentos))
    .fetch_one(&mut *tx)
    .await?;
    // Faltou uma linha: alguém mexeu nela depois da prévia, ou ela é de outra clínica. Nada fica pela metade.
    if usize::try_from(mudou).ok() != Some(quantos + pessoas.len()) {
        return Err(Erro::VersaoAntiga);
    }
    tx.commit().await?;
    Ok(Json(json!({ "mudaram": quantos })))
}
