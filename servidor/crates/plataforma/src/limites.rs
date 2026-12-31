//! Até onde vai cada plano, e o que foi combinado à parte com uma clínica. A conta e os nomes são de
//! `nucleo::limites_plano`; aqui se escolhem os números. Quem está perto do fim é conversa de venda, não castigo.

use std::collections::BTreeMap;

use axum::{Json, extract::State};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    limites_plano::{LIMITES, acha},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::{FromRow, types::Json as J};
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::{historia, medido},
    cobranca::{Guardados, QuemJaEsta},
    pecas::Tela,
    quem::{AtendeOuCobra, Cobra, Quem},
    recursos::{dia, hoje},
};

/// O maior número que faz sentido. Acima disto é sem limite.
const TETO: i32 = 999_999_999;

fn confere(id: &str, teto: Option<i32>) -> Resposta<()> {
    if acha(id).is_none() {
        return Err(Erro::invalido("limite_desconhecido", "Escolha um limite da lista."));
    }
    if teto.is_some_and(|t| !(0..=TETO).contains(&t)) {
        return Err(Erro::invalido("teto_invalido", "O limite é um número de zero para cima."));
    }
    Ok(())
}

#[derive(FromRow)]
struct Plano {
    nome: String,
    versao: i32,
    limites: J<Map<String, Value>>,
}
async fn plano(tx: &mut Tx, id: &str) -> Resposta<Value> {
    let p: Plano = sqlx::query_as("select nome, versao, limites from planos where id = $1")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    // Todos os nomes, para a tela não ter de saber quais existem.
    let l: Map<String, Value> =
        LIMITES.iter().map(|l| (l.id.to_owned(), p.limites.get(l.id).cloned().unwrap_or_default())).collect();
    Ok(json!({ "plano": { "id": id, "nome": p.nome }, "versao": p.versao, "limites": l }))
}

pub async fn do_plano(
    State(casa): State<Casa>,
    _q: Quem,
    Caminho(id): Caminho<String>,
) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let v = plano(&mut tx, &id).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct MudaPlano {
    versao: i32,
    /// Só os que vierem mudam. Nulo é sem limite.
    limites: BTreeMap<String, Option<i32>>,
    #[serde(default)]
    quem_ja_esta: QuemJaEsta,
}
/// Vale na hora para todas as clínicas do plano, menos para quem ficou como estava. Quem já passou não perde nada: só não
/// faz mais um.
pub async fn muda_do_plano(
    State(casa): State<Casa>,
    Cobra(q): Cobra,
    Caminho(id): Caminho<String>,
    Corpo(m): Corpo<MudaPlano>,
) -> Resposta<Json<Value>> {
    for (id, t) in &m.limites {
        confere(id, *t)?;
    }
    let mut tx = casa.tx().await?;
    let antes = plano(&mut tx, &id).await?;
    m.quem_ja_esta.avisa(&mut tx).await?;
    let guardados = Guardados::le(&mut tx, &id).await?;
    let mudou = sqlx::query(
        "update planos set limites = jsonb_strip_nulls(limites || $3), versao = versao + 1 where id = $1 and versao = $2",
    )
    .bind(&id)
    .bind(m.versao)
    .bind(json!(m.limites))
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let mut v = plano(&mut tx, &id).await?;
    let d = json!({ "plano": id, "nome": v["plano"]["nome"], "fica": m.quem_ja_esta == QuemJaEsta::Fica, "de": antes["limites"], "para": v["limites"] });
    historia(&mut tx, &q, "mudou_limites_do_plano", None, d).await?;
    v["desfaz"] = json!(guardados.continua(&mut tx).await?);
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(FromRow)]
struct Conta {
    clinica_id: Uuid,
    recurso: String,
    usado: i64,
    teto: Option<i32>,
    do_plano: Option<i32>,
}

async fn da_casa(tx: &mut Tx, clinica: Uuid) -> Resposta<Value> {
    let tem: bool = sqlx::query_scalar("select exists (select from contratos where clinica_id = $1)")
        .bind(clinica)
        .fetch_one(&mut **tx)
        .await?;
    if !tem {
        return Err(Erro::NaoEncontrado);
    }
    let contas: Vec<Conta> =
        sqlx::query_as("select clinica_id, recurso, usado, teto, do_plano from limites_das_clinicas($1)")
            .bind(clinica)
            .fetch_all(&mut **tx)
            .await?;
    let a: Option<(J<Value>, i32)> =
        sqlx::query_as("select limites, versao from limites_clinica where clinica_id = $1")
            .bind(clinica)
            .fetch_optional(&mut **tx)
            .await?;
    let (excecoes, versao) = a.map_or((Value::Null, 0), |(l, v)| (l.0, v));
    let itens: Vec<Value> = contas
        .iter()
        .filter_map(|c| {
            let l = acha(&c.recurso)?;
            // A que já acabou não vale, e mostrar confundiria.
            let e = excecoes
                .get(l.id)
                .filter(|e| e["ate"].as_str().is_none_or(|a| dia(a).is_ok_and(|a| a >= hoje())));
            Some(json!({
                "id": l.id, "nome": l.nome, "passou": l.passou, "usado": c.usado, "teto": c.teto,
                "do_plano": c.do_plano, "excecao": e,
            }))
        })
        .collect();
    Ok(json!({ "itens": itens, "versao": versao }))
}

pub async fn da_clinica(
    State(casa): State<Casa>,
    _q: Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let v = da_casa(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Excecao {
    teto: Option<i32>,
    ate: Option<String>,
    motivo: String,
}
#[derive(Deserialize)]
pub struct MudaClinica {
    /// Zero quando ainda não havia nada combinado.
    versao: i32,
    /// Só os que vierem mudam. Nulo volta ao plano.
    limites: BTreeMap<String, Option<Excecao>>,
}
pub async fn muda_da_clinica(
    State(casa): State<Casa>,
    AtendeOuCobra(q): AtendeOuCobra,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<MudaClinica>,
) -> Resposta<Json<Value>> {
    let mut novos = Map::new();
    for (l, e) in m.limites {
        confere(&l, e.as_ref().and_then(|e| e.teto))?;
        let v = match e {
            None => Value::Null,
            Some(e) => {
                let motivo = medido(&e.motivo, 3, 200, "Motivo")?;
                let ate = e.ate.as_deref().map(dia).transpose()?;
                if ate.is_some_and(|a| a < hoje()) {
                    return Err(Erro::invalido("dia_invalido", "O último dia já passou."));
                }
                json!({ "teto": e.teto, "ate": ate.map(|a| a.to_string()), "motivo": motivo })
            }
        };
        novos.insert(l, v);
    }
    let mut tx = casa.tx().await?;
    da_casa(&mut tx, id).await?;
    // Nulo tira a chave de fora; o nulo de dentro, que é "sem limite", fica.
    let tira: Vec<&String> = novos.iter().filter(|(_, v)| v.is_null()).map(|(k, _)| k).collect();
    let poe: Map<String, Value> =
        novos.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), v.clone())).collect();
    let mudou = sqlx::query(
        "insert into limites_clinica as l (clinica_id, limites) select $1, $3 where $2 = 0 or exists (select from limites_clinica where clinica_id = $1) \
         on conflict (clinica_id) do update set limites = (l.limites - $4::text[]) || $3, mudou_em = now(), versao = l.versao + 1 where l.versao = $2",
    )
    .bind(id)
    .bind(m.versao)
    .bind(json!(poe))
    .bind(&tira)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    historia(&mut tx, &q, "mudou_limites_da_clinica", id, json!({ "limites": novos })).await?;
    let v = da_casa(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(v))
}

/// Quem já usou oito de cada dez, o mais cheio primeiro.
pub async fn perto(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let faz = async {
        let mut tx = casa.tx().await?;
        // Plano de uma pessoa nasce cheio, e é assim que se quer: não é aperto, e não entra.
        let contas: Vec<Conta> = sqlx::query_as(
            "select clinica_id, recurso, usado, teto, do_plano from limites_das_clinicas() where teto is not null and usado > 0 and usado * 10 >= teto::bigint * 8 \
               and not (recurso = 'pessoas' and teto = 1 and usado = 1) \
             order by usado::float8 / greatest(teto, 1) desc, recurso, clinica_id limit 200",
        )
        .fetch_all(&mut *tx)
        .await?;
        let nomes: Vec<(Uuid, String, String)> = sqlx::query_as(
            "select c.id, c.nome, p.nome from clinicas c join contratos k on k.clinica_id = c.id join planos p on p.id = k.plano_id \
             where c.id = any($1) and k.situacao <> 'encerrada'",
        )
        .bind(contas.iter().map(|c| c.clinica_id).collect::<Vec<_>>())
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let itens: Vec<Value> = contas
            .iter()
            .filter_map(|c| {
                let (id, nome, plano) = nomes.iter().find(|n| n.0 == c.clinica_id)?;
                let l = acha(&c.recurso)?;
                Some(json!({
                    "clinica": { "id": id, "nome": nome }, "plano": plano, "id": l.id, "nome": l.nome, "passou": l.passou,
                    "usado": c.usado, "teto": c.teto,
                }))
            })
            .collect();
        Ok(json!({ "itens": itens }))
    };
    casa.guarda(Tela::Limites, 60, faz).await.map(Json)
}
