//! O plano que a clínica vende: preço por mês, o que inclui e o desconto no resto. Não é plano de saúde.
//! Mudar aqui vale para quem entrar depois: cada adesão guarda a própria cópia.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::tipos::{exige, registra, texto, traduz};

/// Vai junto em toda resposta: a tela mostra perto do preço.
pub const AVISO: &str = "Não é plano de saúde. É um combinado de preço e quantidade com esta clínica.";

pub async fn entra(app: &App, s: &Sessao, p: Permissao) -> Resposta<()> {
    s.exige(p)?;
    app.exige_modulo(s, "planos").await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Incluido {
    pub procedimento_id: Uuid,
    pub nome: String,
    /// Nulo é sem limite.
    pub vezes: Option<i16>,
    pub cada: String,
}

#[derive(Serialize, FromRow)]
pub struct Plano {
    pub id: Uuid,
    pub nome: String,
    texto: Option<String>,
    pub preco: i64,
    pub carencia_dias: i16,
    pub dependentes: i16,
    pub desconto: i16,
    pub ativo: bool,
    versao: i32,
    pub inclui: Jsonb<Vec<Incluido>>,
    /// Quanto custaria por mês, na tabela, usar tudo que tem limite.
    na_tabela: i64,
    pessoas: i64,
    /// O que as mensalidades de quem está dentro somam, pelo preço que cada um contratou.
    por_mes: i64,
    titulares: i64,
}

macro_rules! plano {
    ($filtro:literal) => {
        concat!(
            "select k.id, k.nome, k.texto, k.preco, k.carencia_dias, k.dependentes, k.desconto, k.ativo, k.versao, \
                    coalesce(i.inclui, '[]') as inclui, coalesce(i.na_tabela, 0)::bigint as na_tabela, \
                    (select count(*) from clube_pessoas x join clube_adesoes a on a.clinica_id = x.clinica_id and a.id = x.adesao_id \
                      where a.plano_id = k.id and a.situacao = 'ativa' and x.saiu_em is null) as pessoas, \
                    q.por_mes, q.titulares \
             from clube_planos k cross join lateral ( \
                 select coalesce(sum((a.contrato->>'preco')::bigint), 0)::bigint as por_mes, count(*) as titulares \
                 from clube_adesoes a where a.plano_id = k.id and a.situacao = 'ativa') q left join lateral ( \
                 select jsonb_agg(jsonb_build_object('procedimento_id', p.id, 'nome', p.nome, 'vezes', c.vezes, 'cada', c.cada) \
                                  order by p.nome) as inclui, \
                        sum(p.preco * coalesce(c.vezes, 0) / case c.cada when 'ano' then 12 else 1 end) as na_tabela \
                 from clube_inclui c join procedimentos p on p.clinica_id = c.clinica_id and p.id = c.procedimento_id \
                 where c.plano_id = k.id) i on true ",
            $filtro
        )
    };
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    entra(&app, &s, Permissao::VenderPacote).await?;
    let mut tx = app.tx(&s).await?;
    let l: Vec<Plano> =
        sqlx::query_as(plano!("order by k.ativo desc, k.preco, k.id limit 100")).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l, "aviso": AVISO })))
}

pub async fn le(tx: &mut Tx, id: Uuid) -> Resposta<Plano> {
    sqlx::query_as(plano!("where k.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Item {
    procedimento_id: Uuid,
    vezes: Option<i16>,
    cada: String,
}

#[derive(Deserialize)]
pub struct Gravar {
    /// Sem versão, é um plano novo.
    versao: Option<i32>,
    nome: String,
    texto: Option<String>,
    preco: i64,
    #[serde(default)]
    carencia_dias: i16,
    #[serde(default)]
    dependentes: i16,
    #[serde(default)]
    desconto: i16,
    ativo: Option<bool>,
    inclui: Vec<Item>,
}

pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(g): Corpo<Gravar>,
) -> Resposta<Json<Plano>> {
    entra(&app, &s, Permissao::EditarFinanceiro).await?;
    let nome = exige(Some(g.nome), 60, "Nome")?;
    let conta = texto(g.texto, 500, "Descrição")?;
    if !(1..=100_000_000).contains(&g.preco) {
        return Err(Erro::invalido("valor_invalido", "Confira o preço por mês."));
    }
    if !(0..=365).contains(&g.carencia_dias)
        || !(0..=10).contains(&g.dependentes)
        || !(0..=100).contains(&g.desconto)
    {
        return Err(Erro::invalido("plano_invalido", "Confira espera, dependentes e desconto."));
    }
    let certo =
        |i: &Item| matches!(i.cada.as_str(), "mes" | "ano") && i.vezes.is_none_or(|v| (1..=365).contains(&v));
    if g.inclui.len() > 50 || !g.inclui.iter().all(certo) {
        return Err(Erro::invalido("plano_invalido", "Confira o que o plano inclui."));
    }
    if g.inclui.is_empty() && g.desconto == 0 {
        return Err(Erro::invalido("plano_vazio", "Diga o que o plano inclui, ou o desconto que ele dá."));
    }
    let mut ids: Vec<Uuid> = g.inclui.iter().map(|i| i.procedimento_id).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() != g.inclui.len() {
        return Err(Erro::invalido("repetido", "Cada procedimento entra uma vez só."));
    }
    let mut tx = app.tx(&s).await?;
    let versao: i32 = sqlx::query_scalar(
        "insert into clube_planos as k (clinica_id, id, nome, texto, preco, carencia_dias, dependentes, desconto, ativo) \
         select $1, $2, $3, $4, $5, $6, $7, $8, coalesce($9, true) \
         where $10::int is null or exists (select 1 from clube_planos where id = $2) \
         on conflict (clinica_id, id) do update set nome = excluded.nome, texto = excluded.texto, preco = excluded.preco, \
             carencia_dias = excluded.carencia_dias, dependentes = excluded.dependentes, desconto = excluded.desconto, \
             ativo = coalesce($9, k.ativo), versao = k.versao + 1 where k.versao = $10 returning versao",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(nome)
    .bind(conta)
    .bind(g.preco)
    .bind(g.carencia_dias)
    .bind(g.dependentes)
    .bind(g.desconto)
    .bind(g.ativo)
    .bind(g.versao)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?
    .ok_or(Erro::VersaoAntiga)?;
    sqlx::query("delete from clube_inclui where plano_id = $1").bind(id).execute(&mut *tx).await?;
    let (vezes, cada): (Vec<Option<i16>>, Vec<String>) =
        g.inclui.iter().map(|i| (i.vezes, i.cada.clone())).unzip();
    let ids: Vec<Uuid> = g.inclui.iter().map(|i| i.procedimento_id).collect();
    sqlx::query(
        "insert into clube_inclui (clinica_id, plano_id, procedimento_id, vezes, cada) \
         select $1, $2, p, v, c from unnest($3::uuid[], $4::smallint[], $5::text[]) x(p, v, c)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(ids)
    .bind(vezes)
    .bind(cada)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    registra(&mut tx, &s, "gravou_plano", ("clube", id, versao), json!({ "preco": g.preco })).await?;
    let p = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(p))
}
