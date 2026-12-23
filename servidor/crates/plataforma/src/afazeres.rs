//! O que a equipe da Silvea combinou de fazer: uma linha, de alguém, com ou sem dia.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::{historia, medido},
    pecas::veio,
    quem::{Equipe, Quem},
    recursos::dia,
};

macro_rules! tarefa {
    ($resto:literal) => {
        concat!(
            "select jsonb_build_object('id', t.id, 'texto', t.texto, \
                'clinica', case when c.id is not null then jsonb_build_object('id', c.id, 'nome', c.nome) end, \
                'para', case when p.id is not null then jsonb_build_object('id', p.id, 'nome', p.nome) end, 'ate', t.ate, \
                'feita_em', t.feito_em, 'feita_por', f.nome, 'pediu', q.nome, 'criada_em', t.criado_em, 'versao', t.versao) \
             from plataforma_afazeres t left join clinicas c on c.id = t.clinica_id left join plataforma_usuarios p on p.id = t.para_id \
               left join plataforma_usuarios f on f.id = t.feito_por join plataforma_usuarios q on q.id = t.criado_por ",
            $resto
        )
    };
}

/// As abertas, a que vence antes primeiro, e as feitas na última semana.
pub async fn lista(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let l: Vec<J<Value>> = sqlx::query_scalar(tarefa!(
        "where t.feito_em is null or t.feito_em > now() - interval '7 days' \
         order by t.feito_em desc nulls first, t.ate nulls last, t.criado_em, t.id limit 300"
    ))
    .fetch_all(&casa.banco)
    .await?;
    Ok(Json(json!({ "itens": l })))
}

async fn uma(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    let v: Option<J<Value>> =
        sqlx::query_scalar(tarefa!("where t.id = $1")).bind(id).fetch_optional(&mut **tx).await?;
    Ok(v.ok_or(Erro::NaoEncontrado)?.0)
}
fn liga(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some("plataforma_afazeres_clinica_id_fkey") => {
            Erro::invalido("clinica_desconhecida", "Esta clínica não existe mais.")
        }
        Some("plataforma_afazeres_para_id_fkey") => {
            Erro::invalido("pessoa_desconhecida", "Esta pessoa não é da equipe.")
        }
        _ => e,
    }
}
fn clinica_de(v: &Value) -> Option<Uuid> {
    v["clinica"]["id"].as_str()?.parse().ok()
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    texto: String,
    clinica_id: Option<Uuid>,
    para: Option<Uuid>,
    ate: Option<String>,
}
pub async fn poe(
    State(casa): State<Casa>,
    Equipe(q): Equipe,
    Corpo(n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let texto = medido(&n.texto, 3, 300, "Tarefa")?;
    let ate = n.ate.as_deref().map(dia).transpose()?;
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = casa.tx().await?;
    let entrou = sqlx::query(
        "insert into plataforma_afazeres (id, texto, clinica_id, para_id, ate, criado_por) values ($1, $2, $3, $4, $5, $6) on conflict (id) do nothing",
    )
    .bind(id)
    .bind(&texto)
    .bind(n.clinica_id)
    .bind(n.para)
    .bind(ate)
    .bind(q.id)
    .execute(&mut *tx)
    .await
    .map_err(liga)?
    .rows_affected()
        == 1;
    let v = uma(&mut tx, id).await?;
    if entrou {
        let d = json!({ "texto": texto, "para": v["para"]["nome"], "ate": v["ate"] });
        historia(&mut tx, &q, "pos_tarefa", n.clinica_id, d).await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Deserialize)]
pub struct Mudar {
    versao: i32,
    texto: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    clinica_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "veio")]
    para: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "veio")]
    ate: Option<Option<String>>,
    feita: Option<bool>,
}
pub async fn muda(
    State(casa): State<Casa>,
    Equipe(q): Equipe,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    let texto = m.texto.as_deref().map(|t| medido(t, 3, 300, "Tarefa")).transpose()?;
    let ate = m.ate.map(|a| a.as_deref().map(dia).transpose()).transpose()?;
    let mut tx = casa.tx().await?;
    let mudou = sqlx::query(
        "update plataforma_afazeres set texto = coalesce($3, texto), clinica_id = case when $4 then $5 else clinica_id end, \
           para_id = case when $6 then $7 else para_id end, ate = case when $8 then $9 else ate end, \
           feito_em = case when $10::boolean is null then feito_em when $10 then coalesce(feito_em, now()) end, \
           feito_por = case when $10::boolean is null then feito_por when $10 then coalesce(feito_por, $11) end, \
           versao = versao + 1 where id = $1 and versao = $2",
    )
    .bind(id)
    .bind(m.versao)
    .bind(texto)
    .bind(m.clinica_id.is_some())
    .bind(m.clinica_id.flatten())
    .bind(m.para.is_some())
    .bind(m.para.flatten())
    .bind(ate.is_some())
    .bind(ate.flatten())
    .bind(m.feita)
    .bind(q.id)
    .execute(&mut *tx)
    .await
    .map_err(liga)?
    .rows_affected();
    // Sem linha, ou ela não existe ou alguém mudou antes.
    let v = uma(&mut tx, id).await?;
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let d = json!({ "texto": v["texto"], "para": v["para"]["nome"], "ate": v["ate"], "feita": m.feita });
    historia(&mut tx, &q, "mudou_tarefa", clinica_de(&v), d).await?;
    tx.commit().await?;
    Ok(Json(v))
}

pub async fn tira(
    State(casa): State<Casa>,
    Equipe(q): Equipe,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    let mut tx = casa.tx().await?;
    let v = uma(&mut tx, id).await?;
    sqlx::query("delete from plataforma_afazeres where id = $1").bind(id).execute(&mut *tx).await?;
    historia(&mut tx, &q, "tirou_tarefa", clinica_de(&v), json!({ "texto": v["texto"] })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
