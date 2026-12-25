//! Quanto custa abrir a porta. O servidor junta os fatos dos últimos meses inteiros: o que saiu, o que entrou, as horas
//! abertas e as atendidas. A conta por hora, o preço que não paga e a simulação são da tela, com as mesmas três linhas.

use std::collections::{BTreeMap, HashSet};

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, erro::Corpo, novo_id, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as Jsonb};
use time::{Date, Duration};
use uuid::Uuid;

use crate::{
    dinheiro::TETO,
    extrato,
    ocupacao::{Bloqueio, Expediente, Grade, Trecho},
    tipos::{Dia, com_historico, escrita, traduz},
};

const MESES: usize = 3;
/// O que toda clínica paga, mesmo que ninguém tenha escrito: a tela pergunta por eles.
const SEMPRE: [&str; 3] = ["aluguel", "contas_da_casa", "equipe"];

/// Onde cada gasto entra se a pessoa não disser outra coisa.
fn onde(categoria: &str) -> &'static str {
    match categoria {
        // Só existe porque houve atendimento.
        "material" | "materiais" | "repasse" | "repasses" | "impostos" => "atendimento",
        // Não é gasto da casa, ou já apareceu em outro lugar.
        "retiradas" | "emprestimos" | "devolucoes" | "transferencia" | "cartao" => "fora",
        _ => "casa",
    }
}

fn media(soma: i64, meses: i64) -> i64 {
    if meses <= 0 { 0 } else { (soma + meses / 2) / meses }
}

/// Os últimos meses inteiros em que o caixa já tinha vida. O mês em que a clínica começou no meio não entra na média.
fn meses(hoje: Date, primeiro: Option<Date>) -> Vec<Date> {
    let Some(primeiro) = primeiro else { return vec![] };
    let mut v = vec![];
    let mut m = hoje.replace_day(1).unwrap_or(hoje);
    while v.len() < MESES {
        m = (m - Duration::DAY).replace_day(1).unwrap_or(m);
        if m + Duration::days(6) < primeiro {
            break;
        }
        v.push(m);
    }
    v.reverse();
    v
}

#[derive(FromRow)]
struct Gasto {
    categoria: String,
    soma: i64,
}

#[derive(FromRow)]
struct Dito {
    categoria: String,
    onde: String,
    valor: Option<i64>,
    versao: i32,
}

#[derive(Serialize)]
struct ParteDoCusto {
    categoria: String,
    /// `casa`, `atendimento` ou `fora`.
    onde: String,
    /// A média do caixa por mês.
    media: i64,
    /// O que a pessoa disse no lugar da média.
    dito: Option<i64>,
    versao: i32,
    /// Onde ela entraria sem ninguém dizer nada.
    de_fabrica: &'static str,
}

fn partes(gastos: Vec<Gasto>, ditos: Vec<Dito>, meses: i64) -> Vec<ParteDoCusto> {
    let mut m: BTreeMap<String, i64> = SEMPRE.iter().map(|c| ((*c).to_owned(), 0)).collect();
    for g in gastos {
        *m.entry(g.categoria).or_default() += g.soma;
    }
    let mut ditos: BTreeMap<String, Dito> = ditos.into_iter().map(|d| (d.categoria.clone(), d)).collect();
    for c in ditos.keys() {
        m.entry(c.clone()).or_default();
    }
    let mut v: Vec<ParteDoCusto> = m
        .into_iter()
        .map(|(categoria, soma)| {
            let d = ditos.remove(&categoria);
            let de_fabrica = onde(&categoria);
            ParteDoCusto {
                onde: d.as_ref().map_or_else(|| de_fabrica.to_owned(), |d| d.onde.clone()),
                dito: d.as_ref().and_then(|d| d.valor),
                versao: d.map_or(0, |d| d.versao),
                media: media(soma, meses),
                categoria,
                de_fabrica,
            }
        })
        .collect();
    v.sort_by(|a, b| {
        b.dito.unwrap_or(b.media).cmp(&a.dito.unwrap_or(a.media)).then_with(|| a.categoria.cmp(&b.categoria))
    });
    v
}

#[derive(FromRow)]
struct Agenda {
    expedientes: Jsonb<Vec<Expediente>>,
    bloqueios: Jsonb<Vec<Bloqueio>>,
    feriados: Jsonb<Vec<Dia>>,
    atendimentos: i64,
    minutos: i64,
}

/// `GET /custo`
pub async fn ve(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    let hoje = extrato::hoje(&mut tx, &s).await?;
    let primeiro: Option<Date> = sqlx::query_scalar(
        "select min(dia) from lancamentos where situacao = 'confirmado' and tipo = 'saida'",
    )
    .fetch_one(&mut *tx)
    .await?;
    let meses = meses(hoje, primeiro);
    let ate = hoje.replace_day(1).unwrap_or(hoje);
    let de = meses.first().copied().unwrap_or(ate);
    let n = i64::try_from(meses.len()).unwrap_or(0);
    let gastos: Vec<Gasto> = sqlx::query_as(
        "select categoria, sum(valor)::bigint as soma from lancamentos \
         where situacao = 'confirmado' and tipo = 'saida' and estorno_de is null and dia >= $1 and dia < $2 group by 1",
    )
    .bind(de)
    .bind(ate)
    .fetch_all(&mut *tx)
    .await?;
    let ditos: Vec<Dito> =
        sqlx::query_as("select categoria, onde, valor, versao from custos_da_casa where vale")
            .fetch_all(&mut *tx)
            .await?;
    // O que foi devolvido não entrou.
    let (entrou, taxas): (i64, i64) = sqlx::query_as(
        "select coalesce(sum(case l.tipo when 'entrada' then l.valor else -l.valor end), 0)::bigint, \
                coalesce(sum(l.taxa) filter (where l.tipo = 'entrada'), 0)::bigint \
         from lancamentos l where l.situacao = 'confirmado' and l.dia >= $1 and l.dia < $2 \
           and ((l.tipo = 'entrada' and l.categoria not in ('emprestimos','transferencia','rendimentos')) or l.estorno_de is not null)",
    )
    .bind(de)
    .bind(ate)
    .fetch_one(&mut *tx)
    .await?;
    let a: Agenda = sqlx::query_as(
        "with d as materialized (select $1::date::timestamp at time zone $3 as i, $2::date::timestamp at time zone $3 as f) \
         select (select coalesce(jsonb_agg(jsonb_build_object('profissional_id', e.profissional_id, 'dia', e.dia, \
                   'de', e.de_min, 'ate', e.ate_min)), '[]') from expedientes e \
                 join profissionais p on p.id = e.profissional_id and p.ativo) as expedientes, \
           (select coalesce(jsonb_agg(jsonb_build_object('profissional_id', b.profissional_id, \
                   'de', (extract(epoch from (b.inicio at time zone $3) - $1::date::timestamp) / 60)::int, \
                   'ate', (extract(epoch from least(b.fim at time zone $3, $2::date::timestamp) - $1::date::timestamp) / 60)::int)), '[]') \
              from bloqueios b where b.sala_id is null and b.fim > d.i and b.inicio < d.f) as bloqueios, \
           (select coalesce(jsonb_agg(f.dia), '[]') from feriados f where f.dia >= $1 and f.dia < $2) as feriados, \
           (select count(*) from compromissos c where c.inicio >= d.i and c.inicio < d.f \
              and c.situacao not in ('cancelado','faltou')) as atendimentos, \
           (select coalesce(sum(extract(epoch from c.fim - c.inicio) / 60), 0)::bigint from compromissos c \
              where c.inicio >= d.i and c.inicio < d.f and c.situacao not in ('cancelado','faltou')) as minutos \
         from d",
    )
    .bind(de)
    .bind(ate)
    .bind(&s.clinica.fuso)
    .fetch_one(&mut *tx)
    .await?;
    let servicos: Value = sqlx::query_scalar(
        "select coalesce(jsonb_agg(jsonb_build_object('id', t.id, 'nome', t.nome, 'preco', t.preco, 'minutos', t.duracao_min) \
           order by t.ordem, t.nome), '[]') from tipos_atendimento t where t.ativo",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    let trecho = Trecho { de: 0, ate: i32::try_from((ate - de).whole_days()).unwrap_or(0) };
    let pessoas: HashSet<Uuid> = a.expedientes.iter().map(|e| e.profissional_id).collect();
    let grade =
        Grade::nova(de, a.expedientes.0, a.bloqueios.0, a.feriados.0.into_iter().map(|d| d.0).collect());
    let abertos: i64 = pessoas.iter().map(|p| grade.abertos(*p, trecho)).sum();
    Ok(Json(json!({
        "meses": meses.iter().map(|m| format!("{:04}-{:02}", m.year(), u8::from(m.month()))).collect::<Vec<_>>(),
        "partes": partes(gastos, ditos, n),
        "entrou": media(entrou, n),
        "taxas": media(taxas, n),
        "atendimentos": media(a.atendimentos, n),
        "atendidos_min": media(a.minutos, n),
        "abertos_min": media(abertos, n),
        "dias": media(grade.dias_abertos(trecho), n),
        "servicos": servicos,
    })))
}

#[derive(Deserialize)]
pub struct Diz {
    versao: i32,
    categoria: String,
    onde: String,
    /// Vazio volta para a média do caixa.
    valor: Option<i64>,
}

/// `PUT /custo`: o que a pessoa sabe e o caixa não. Vale no lugar da média.
pub async fn diz(State(app): State<App>, Quem(s): Quem, Corpo(d): Corpo<Diz>) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    let nome_certo = (2..=40).contains(&d.categoria.len())
        && d.categoria.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if !nome_certo || !matches!(&*d.onde, "casa" | "atendimento" | "fora") {
        return Err(Erro::invalido("custo_invalido", "Confira o gasto e onde ele entra."));
    }
    if d.valor.is_some_and(|v| !(0..=TETO).contains(&v)) {
        return Err(Erro::invalido("valor_invalido", "Confira o valor."));
    }
    let mut tx = app.tx(&s).await?;
    let nova = escrita(
        concat!(
            "with m as (insert into custos_da_casa as x (clinica_id, id, categoria, onde, valor) \
                          select $1, $3, $4, $5, $6 where $7 = 0 or exists (select 1 from custos_da_casa where categoria = $4) \
                        on conflict (clinica_id, categoria) do update set onde = excluded.onde, valor = excluded.valor, \
                          vale = true, versao = x.versao + 1 where x.versao = $7 or not x.vale \
                        returning x.id, x.versao, jsonb_build_object('onde', x.onde, 'valor', x.valor) as detalhe)",
            com_historico!("mudou", "custo")
        ),
        &s,
    )
    .bind(novo_id())
    .bind(&d.categoria)
    .bind(&d.onde)
    .bind(d.valor)
    .bind(d.versao)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let (onde, valor, versao): (String, Option<i64>, i32) =
        sqlx::query_as("select onde, valor, versao from custos_da_casa where categoria = $1")
            .bind(&d.categoria)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Erro::VersaoAntiga)?;
    // O mesmo pedido de novo dá no mesmo.
    if nova.is_none() && (&onde, valor) != (&d.onde, d.valor) {
        return Err(Erro::VersaoAntiga);
    }
    tx.commit().await?;
    Ok(Json(json!({ "categoria": d.categoria, "onde": onde, "valor": valor, "versao": versao })))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;

    #[test]
    fn mes_que_comecou_no_meio_fica_fora_da_media() {
        let hoje = date!(2026 - 12 - 21);
        assert_eq!(meses(hoje, None), Vec::<Date>::new());
        assert_eq!(meses(hoje, Some(date!(2026 - 11 - 20))), Vec::<Date>::new());
        assert_eq!(meses(hoje, Some(date!(2026 - 11 - 05))), vec![date!(2026 - 11 - 01)]);
        assert_eq!(
            meses(hoje, Some(date!(2025 - 01 - 05))),
            vec![date!(2026 - 09 - 01), date!(2026 - 10 - 01), date!(2026 - 11 - 01)]
        );
        assert_eq!((media(100, 3), media(101, 2), media(5, 0)), (33, 51, 0));
    }

    #[test]
    fn a_media_fica_ao_lado_do_que_a_pessoa_disse() {
        let g = |c: &str, soma| Gasto { categoria: c.into(), soma };
        let d =
            |c: &str, onde: &str, valor| Dito { categoria: c.into(), onde: onde.into(), valor, versao: 2 };
        let v = partes(
            vec![g("aluguel", 900_000), g("material", 60_000), g("retiradas", 3_000_000)],
            vec![
                d("equipe", "casa", Some(1_200_000)),
                d("contador", "casa", Some(50_000)),
                d("material", "fora", None),
            ],
            3,
        );
        let acha =
            |c: &str| v.iter().find(|p| p.categoria == c).map(|p| (&*p.onde, p.media, p.dito)).unwrap();
        assert_eq!(acha("aluguel"), ("casa", 300_000, None));
        assert_eq!(acha("equipe"), ("casa", 0, Some(1_200_000)));
        assert_eq!(acha("contador"), ("casa", 0, Some(50_000)));
        assert_eq!(acha("material"), ("fora", 20_000, None));
        assert_eq!(acha("retiradas"), ("fora", 1_000_000, None));
        assert_eq!(acha("contas_da_casa"), ("casa", 0, None), "a pergunta que falta responder");
        assert_eq!(v[0].categoria, "equipe");
    }
}
