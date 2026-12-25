//! De onde cada pessoa veio, quanto se gastou para isso e o que voltou.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    erro::{Busca, Caminho, Corpo},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::Date;
use uuid::Uuid;

use crate::tipos::{Dia, exige, registra, traduz};

#[derive(Serialize, FromRow)]
pub struct Origem {
    id: Uuid,
    nome: String,
    ativa: bool,
    versao: i32,
}

async fn entra(app: &App, s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::GerenciarCampanhas)?;
    app.exige_modulo(s, "novos_contatos").await
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let l: Vec<Origem> = sqlx::query_as(
        "select id, nome, ativa, versao from origens order by ativa desc, lower(nome) limit 200",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l })))
}

#[derive(Deserialize)]
pub struct Gravar {
    /// Sem versão, é uma origem nova.
    versao: Option<i32>,
    nome: String,
    ativa: Option<bool>,
}

pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(g): Corpo<Gravar>,
) -> Resposta<Json<Origem>> {
    entra(&app, &s).await?;
    let nome = exige(Some(g.nome), 60, "Nome")?;
    let mut tx = app.tx(&s).await?;
    let o: Origem = if let Some(v) = g.versao {
        sqlx::query_as(
            "update origens set nome = $3, ativa = coalesce($4, ativa), versao = versao + 1 \
             where id = $1 and versao = $2 returning id, nome, ativa, versao",
        )
        .bind(id)
        .bind(v)
    } else {
        sqlx::query_as(
            "insert into origens (clinica_id, id, nome, ativa) values ($1, $2, $3, coalesce($4, true)) \
             on conflict (clinica_id, id) do nothing returning id, nome, ativa, versao",
        )
        .bind(s.clinica.id)
        .bind(id)
    }
    .bind(nome)
    .bind(g.ativa)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?
    .ok_or(Erro::VersaoAntiga)?;
    registra(&mut tx, &s, "gravou_origem", ("contato", id, o.versao), json!({})).await?;
    tx.commit().await?;
    Ok(Json(o))
}

/// `2026-12` vira o primeiro dia do mês.
fn mes(t: &str) -> Resposta<Date> {
    let errado = || Erro::invalido("mes_invalido", "Confira o mês.");
    let (a, m) = t.split_once('-').filter(|(a, m)| a.len() == 4 && m.len() == 2).ok_or_else(errado)?;
    let (a, m) = (a.parse::<i32>().map_err(|_| errado())?, m.parse::<u8>().map_err(|_| errado())?);
    let m = time::Month::try_from(m).map_err(|_| errado())?;
    if !(2000..2200).contains(&a) {
        return Err(errado());
    }
    Date::from_calendar_date(a, m, 1).map_err(|_| errado())
}

#[derive(Deserialize)]
pub struct Gasto {
    versao: Option<i32>,
    valor: i64,
}

/// O gasto já anotado, para quem vai corrigir. Nulo quando o mês está em branco.
pub async fn le_gasto(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((id, m)): Caminho<(Uuid, String)>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    s.exige(Permissao::VerIndicadores)?;
    let m = mes(&m)?;
    let mut tx = app.tx(&s).await?;
    let g: Option<(i64, i32)> =
        sqlx::query_as("select valor, versao from origem_gastos where origem_id = $1 and mes = $2")
            .bind(id)
            .bind(m)
            .fetch_optional(&mut *tx)
            .await?;
    Ok(Json(g.map_or(Value::Null, |(valor, versao)| json!({ "valor": valor, "versao": versao }))))
}

/// Quanto se gastou com esta origem no mês. Só para a conta: não lança nada no caixa.
pub async fn gasto(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((id, m)): Caminho<(Uuid, String)>,
    Corpo(g): Corpo<Gasto>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    s.exige(Permissao::VerIndicadores)?;
    let m = mes(&m)?;
    if !(0..=100_000_000_000).contains(&g.valor) {
        return Err(Erro::invalido("valor_invalido", "Confira o valor."));
    }
    let mut tx = app.tx(&s).await?;
    let versao: i32 = sqlx::query_scalar(
        "insert into origem_gastos as g (clinica_id, origem_id, mes, valor) select $1, $2, $3, $4 where $5::int is null \
         or exists (select 1 from origem_gastos where origem_id = $2 and mes = $3) \
         on conflict (clinica_id, origem_id, mes) do update set valor = excluded.valor, versao = g.versao + 1 \
           where g.versao = $5 returning versao",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(m)
    .bind(g.valor)
    .bind(g.versao)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?
    .ok_or(Erro::VersaoAntiga)?;
    registra(
        &mut tx,
        &s,
        "gravou_gasto",
        ("contato", id, versao),
        json!({ "mes": Dia(m), "valor": g.valor }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "valor": g.valor, "versao": versao })))
}

#[derive(Deserialize)]
pub struct Periodo {
    de: Dia,
    ate: Dia,
}

#[derive(Serialize, FromRow)]
struct Resultado {
    origem_id: Option<Uuid>,
    nome: Option<String>,
    contatos: i64,
    marcaram: i64,
    vieram: i64,
    desistiram: i64,
    /// Meses inteiros que tocam o período. Só para quem vê indicadores.
    gasto: Option<i64>,
    recebido: Option<i64>,
    /// Gasto dividido por quem veio. Nulo quando ninguém veio ou nada foi gasto.
    custo_por_pessoa: Option<i64>,
}

/// Uma linha por origem, e uma sem nome para quem chegou sem dizer. O recebido é tudo que entrou das pessoas que
/// chegaram no período, até hoje.
pub async fn resultado(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(p): Busca<Periodo>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    if p.ate < p.de || (p.ate.0 - p.de.0).whole_days() > 731 {
        return Err(Erro::invalido("periodo_invalido", "Escolha um período de até dois anos."));
    }
    let mut tx = app.tx(&s).await?;
    let l: Vec<Resultado> = sqlx::query_as(
        "with v as materialized (select origem_id, passo, paciente_id from contatos_vivos \
                where criado_em >= $1::date::timestamp at time zone $3 and criado_em < ($2::date + 1)::timestamp at time zone $3), \
              c as (select origem_id, count(*) as contatos, count(*) filter (where passo in ('marcou', 'veio')) as marcaram, \
                           count(*) filter (where passo = 'veio') as vieram, count(*) filter (where passo = 'perdido') as desistiram \
                    from v group by origem_id), \
              r as (select x.origem_id, sum(l.valor - l.taxa - coalesce((select sum(e.valor) from lancamentos e \
                                where e.clinica_id = l.clinica_id and e.estorno_de = l.id and e.situacao = 'confirmado'), 0))::bigint as recebido \
                    from (select distinct on (paciente_id) paciente_id, origem_id from v where paciente_id is not null \
                          order by paciente_id, origem_id) x \
                    join lancamentos l on l.paciente_id = x.paciente_id and l.tipo = 'entrada' and l.situacao = 'confirmado' \
                      and l.dia >= $1 group by x.origem_id), \
              g as (select origem_id, sum(valor)::bigint as gasto from origem_gastos \
                    where mes between date_trunc('month', $1::date)::date and $2 group by origem_id), \
              t as (select origem_id from c union select origem_id from g) \
         select t.origem_id, o.nome, coalesce(c.contatos, 0) as contatos, coalesce(c.marcaram, 0) as marcaram, \
                coalesce(c.vieram, 0) as vieram, coalesce(c.desistiram, 0) as desistiram, case when $5 then coalesce(g.gasto, 0) end as gasto, \
                case when $4 then coalesce(r.recebido, 0) end as recebido, \
                case when $5 then g.gasto / nullif(c.vieram, 0) end as custo_por_pessoa \
         from t left join origens o on o.id = t.origem_id \
         left join c on c.origem_id is not distinct from t.origem_id \
         left join r on r.origem_id is not distinct from t.origem_id \
         left join g on g.origem_id = t.origem_id \
         order by contatos desc, o.nome",
    )
    .bind(p.de)
    .bind(p.ate)
    .bind(&s.clinica.fuso)
    .bind(s.permissoes.tem(Permissao::VerFinanceiro))
    .bind(s.permissoes.tem(Permissao::VerIndicadores))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l })))
}
