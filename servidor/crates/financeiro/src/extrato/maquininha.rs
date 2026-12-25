//! O relatório da maquininha explica a diferença entre o vendido e o que caiu na conta: a taxa de cada venda, o dia
//! em que o dinheiro cai e a taxa que não é a combinada.

use std::collections::BTreeMap;

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Busca, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{Date, Duration};

use super::{anota, hoje};
use crate::{
    dinheiro::{CEM, porcento},
    tipos::{Dia, Mes},
};

#[derive(Debug, Clone, FromRow)]
struct Venda {
    vendida_em: Date,
    recebe_em: Option<Date>,
    bruto: i64,
    taxa: i64,
    forma: String,
    parcela: i16,
    parcelas: i16,
}

#[derive(Debug, Clone, FromRow, Serialize)]
struct Combinado {
    forma: String,
    de: i16,
    ate: i16,
    taxa: i32,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Grupo {
    forma: String,
    parcelas: i16,
    vendas: usize,
    bruto: i64,
    taxa: i64,
    /// A taxa que mais aparece, em centésimos.
    cobra: i64,
    combinada: Option<i64>,
    /// Quanto foi cobrado além do combinado.
    a_mais: i64,
    /// As vendas que passaram do combinado, a maior diferença primeiro.
    passaram: Vec<Passou>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Passou {
    dia: Dia,
    bruto: i64,
    cobrada: i64,
    certa: i64,
}

fn taxa_de(v: &Venda) -> i64 {
    (v.taxa * CEM + v.bruto / 2) / v.bruto.max(1)
}

fn grupos(vendas: &[&Venda], combinado: &[Combinado]) -> Vec<Grupo> {
    let mut m: BTreeMap<(&str, i16), Vec<&Venda>> = BTreeMap::new();
    for v in vendas {
        m.entry((&v.forma, v.parcelas)).or_default().push(v);
    }
    let mut r: Vec<Grupo> = m
        .into_iter()
        .map(|((forma, parcelas), v)| {
            let mut vezes: BTreeMap<i64, usize> = BTreeMap::new();
            for x in &v {
                *vezes.entry(taxa_de(x)).or_default() += 1;
            }
            let cobra = vezes.iter().max_by_key(|(t, n)| (**n, -**t)).map_or(0, |(t, _)| *t);
            let combinada = combinado
                .iter()
                .find(|c| c.forma == forma && (c.de..=c.ate).contains(&parcelas))
                .map(|c| i64::from(c.taxa));
            let mut passaram: Vec<Passou> = combinada
                .map(|c| {
                    v.iter()
                        .filter_map(|x| {
                            let certa = porcento(x.bruto, c);
                            // Um centavo é arredondamento, não é cobrança.
                            (x.taxa > certa + 1).then_some(Passou {
                                dia: Dia(x.vendida_em),
                                bruto: x.bruto,
                                cobrada: x.taxa,
                                certa,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let a_mais = passaram.iter().map(|p| p.cobrada - p.certa).sum();
            passaram.sort_by_key(|p| (p.certa - p.cobrada, p.dia));
            passaram.truncate(10);
            Grupo {
                forma: forma.to_owned(),
                parcelas,
                vendas: v.len(),
                bruto: v.iter().map(|x| x.bruto).sum(),
                taxa: v.iter().map(|x| x.taxa).sum(),
                cobra,
                combinada,
                a_mais,
                passaram,
            }
        })
        .collect();
    r.sort_by_key(|g| (std::cmp::Reverse(g.bruto), g.parcelas));
    r
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Caiu {
    Certo,
    Diferente,
    Falta,
    ACair,
    /// Ainda não há extrato deste dia.
    SemExtrato,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct DoDia {
    dia: Dia,
    esperado: i64,
    caiu: Option<i64>,
    como: Caiu,
}

/// O que era para cair em cada dia e o que o banco mostra. O depósito pode vir somado ou separado por bandeira, e até
/// três dias depois, por causa de feriado e fim de semana.
fn dias(
    esperado: BTreeMap<Date, i64>,
    mut depositos: Vec<(Date, i64)>,
    hoje: Date,
    ate: Option<Date>,
) -> Vec<DoDia> {
    depositos.sort_unstable();
    esperado
        .into_iter()
        .map(|(dia, quanto)| {
            if dia > hoje {
                return DoDia { dia: Dia(dia), esperado: quanto, caiu: None, como: Caiu::ACair };
            }
            for d in 0..=3 {
                let quando = dia + Duration::days(d);
                let do_dia: i64 = depositos.iter().filter(|x| x.0 == quando).map(|x| x.1).sum();
                if (do_dia - quanto).abs() <= 1 {
                    depositos.retain(|x| x.0 != quando);
                    return DoDia { dia: Dia(dia), esperado: quanto, caiu: Some(do_dia), como: Caiu::Certo };
                }
                if let Some(i) = depositos.iter().position(|x| x.0 == quando && (x.1 - quanto).abs() <= 1) {
                    let v = depositos.remove(i).1;
                    return DoDia { dia: Dia(dia), esperado: quanto, caiu: Some(v), como: Caiu::Certo };
                }
            }
            let do_dia: i64 = depositos.iter().filter(|x| x.0 == dia).map(|x| x.1).sum();
            if do_dia > 0 {
                depositos.retain(|x| x.0 != dia);
                return DoDia { dia: Dia(dia), esperado: quanto, caiu: Some(do_dia), como: Caiu::Diferente };
            }
            // Três dias de folga: antes disso ainda pode cair.
            let como = if ate.is_some_and(|a| a >= dia + Duration::days(3)) {
                Caiu::Falta
            } else {
                Caiu::SemExtrato
            };
            DoDia { dia: Dia(dia), esperado: quanto, caiu: None, como }
        })
        .collect()
}

#[derive(Deserialize)]
pub struct DoMes {
    mes: Mes,
}

/// `GET /extrato/maquininha?mes=2026-12`
pub async fn ve(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<DoMes>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    let hoje = hoje(&mut tx, &s).await?;
    let fim = q.mes.ultimo().0;
    let vendas: Vec<Venda> = sqlx::query_as(
        "select vendida_em, recebe_em, bruto, taxa, forma, parcela, parcelas from maquininha_vendas \
         where vale and (vendida_em between $1 and $2 or recebe_em between $1 and $2) order by vendida_em, id",
    )
    .bind(q.mes)
    .bind(fim)
    .fetch_all(&mut *tx)
    .await?;
    let combinado: Vec<Combinado> =
        sqlx::query_as("select forma, de, ate, taxa from maquininha_combinado order by forma, de")
            .fetch_all(&mut *tx)
            .await?;
    let depositos: Vec<(Date, i64)> = sqlx::query_as(
        "select m.dia, m.valor from extrato_movimentos m left join extrato_aprendidos a on a.grupo = m.grupo \
         where m.vale and m.valor > 0 and m.dia between $1 and $2::date + 4 \
           and coalesce(m.categoria, a.categoria, \
                        case when m.forma in ('credito','debito') then 'cartao' end) = 'cartao'",
    )
    .bind(q.mes)
    .bind(fim)
    .fetch_all(&mut *tx)
    .await?;
    let ate: Option<Date> = sqlx::query_scalar(
        "select max(g.ate) from extrato_cargas g join extrato_contas c on c.id = g.conta_id \
         where g.desfeita_em is null and not c.cartao",
    )
    .fetch_one(&mut *tx)
    .await?;
    // Venda no cartão que o caixa tem e a maquininha não, e o contrário. A compra parcelada conta inteira.
    let no_caixa: Vec<(Date, i64)> = sqlx::query_as(
        "select dia, valor from lancamentos where tipo = 'entrada' and situacao = 'confirmado' and forma in ('credito','debito') \
           and categoria <> 'cartao' and dia between $1::date - 1 and $2::date + 1",
    )
    .bind(q.mes)
    .bind(fim)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let no_mes: Vec<&Venda> = vendas.iter().filter(|v| Mes::de(v.vendida_em) == q.mes).collect();
    let mut esperado: BTreeMap<Date, i64> = BTreeMap::new();
    for v in &vendas {
        if let Some(d) = v.recebe_em.filter(|d| Mes::de(*d) == q.mes) {
            *esperado.entry(d).or_default() += v.bruto - v.taxa;
        }
    }
    let fora = fora_do_caixa(&no_mes, no_caixa);
    let g = grupos(&no_mes, &combinado);
    Ok(Json(json!({
        "vendido": no_mes.iter().map(|v| v.bruto).sum::<i64>(),
        "taxa": no_mes.iter().map(|v| v.taxa).sum::<i64>(),
        "a_mais": g.iter().map(|g| g.a_mais).sum::<i64>(),
        "grupos": g,
        "combinado": combinado,
        "dias": dias(esperado, depositos, hoje, ate),
        "fora_do_caixa": { "quantas": fora.len(), "soma": fora.iter().map(|f| f.1).sum::<i64>(),
            "itens": fora.iter().take(10).map(|f| json!({ "dia": Dia(f.0), "valor": f.1 })).collect::<Vec<_>>() },
    })))
}

/// Compras que passaram na maquininha e o caixa não tem, com um dia de folga.
fn fora_do_caixa(vendas: &[&Venda], mut caixa: Vec<(Date, i64)>) -> Vec<(Date, i64)> {
    // Alguns relatórios trazem uma linha por parcela, outros uma por compra: a primeira parcela puxa as outras.
    let mut resto: BTreeMap<(Date, &str, i16, i16, i64), usize> = BTreeMap::new();
    for v in vendas.iter().filter(|v| v.parcela > 1) {
        *resto.entry((v.vendida_em, &v.forma, v.parcelas, v.parcela, v.bruto)).or_default() += 1;
    }
    let mut fora = vec![];
    for v in vendas.iter().filter(|v| v.parcela == 1) {
        let mut total = v.bruto;
        for p in 2..=v.parcelas {
            // O centavo que sobra da divisão fica numa parcela só.
            let achada = [0, -1, 1]
                .iter()
                .map(|d| (v.vendida_em, v.forma.as_str(), v.parcelas, p, v.bruto + d))
                .find(|k| resto.get(k).is_some_and(|n| *n > 0));
            if let Some(k) = achada {
                if let Some(n) = resto.get_mut(&k) {
                    *n -= 1;
                }
                total += k.4;
            }
        }
        let i = caixa.iter().position(|(d, x)| *x == total && (*d - v.vendida_em).whole_days().abs() <= 1);
        match i {
            Some(i) => {
                caixa.swap_remove(i);
            }
            None => fora.push((v.vendida_em, total)),
        }
    }
    fora
}

#[derive(Deserialize)]
pub struct Combina {
    forma: String,
    de: i16,
    ate: i16,
    /// Em centésimos: 349 é 3,49%.
    taxa: i32,
}

/// `PUT /extrato/maquininha/combinado`: a taxa do contrato, para conferir a que foi cobrada.
pub async fn combina(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Combina>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    if !matches!(&*c.forma, "credito" | "debito" | "pix")
        || !(1..=99).contains(&c.de)
        || !(c.de..=99).contains(&c.ate)
        || !(0..=5000).contains(&c.taxa)
    {
        return Err(Erro::invalido("taxa_invalida", "Confira a forma, as parcelas e a taxa, de 0% a 50%."));
    }
    let mut tx = app.tx(&s).await?;
    anota(&mut tx, &s, "combinou", novo_id(), json!({ "forma": c.forma, "taxa": c.taxa })).await?;
    // Uma faixa só para cada número de parcelas.
    sqlx::query("delete from maquininha_combinado where forma = $1 and de <> $2 and de <= $3 and ate >= $2")
        .bind(&c.forma)
        .bind(c.de)
        .bind(c.ate)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "insert into maquininha_combinado (clinica_id, forma, de, ate, taxa) values ($1, $2, $3, $4, $5) \
         on conflict (clinica_id, forma, de) do update set ate = excluded.ate, taxa = excluded.taxa, \
           versao = maquininha_combinado.versao + 1",
    )
    .bind(s.clinica.id)
    .bind(&c.forma)
    .bind(c.de)
    .bind(c.ate)
    .bind(c.taxa)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "forma": c.forma, "de": c.de, "ate": c.ate, "taxa": c.taxa })))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;

    fn venda(dia: Date, bruto: i64, taxa: i64, forma: &str, (parcela, parcelas): (i16, i16)) -> Venda {
        Venda { vendida_em: dia, recebe_em: None, bruto, taxa, forma: forma.into(), parcela, parcelas }
    }

    #[test]
    fn taxa_que_passou_da_combinada() {
        let d = date!(2026 - 12 - 01);
        let v = [
            venda(d, 40_000, 1396, "credito", (1, 1)),
            venda(d, 10_000, 349, "credito", (1, 1)),
            venda(d, 10_000, 499, "credito", (1, 1)),
            venda(d, 10_000, 350, "credito", (1, 1)),
            venda(d, 10_000, 149, "debito", (1, 1)),
        ];
        let c = [Combinado { forma: "credito".into(), de: 1, ate: 1, taxa: 349 }];
        let g = grupos(&v.iter().collect::<Vec<_>>(), &c);
        assert_eq!((g[0].cobra, g[0].combinada, g[0].a_mais, g[0].passaram.len()), (349, Some(349), 150, 1));
        assert_eq!((g[1].cobra, g[1].combinada, g[1].a_mais), (149, None, 0));
    }

    #[test]
    fn o_que_caiu_em_cada_dia() {
        let d = |n: u8| date!(2026 - 12 - 01).replace_day(n).unwrap();
        let e = BTreeMap::from([(d(4), 100), (d(5), 200), (d(8), 300), (d(9), 50), (d(19), 70), (d(30), 90)]);
        // O de sexta caiu separado, o de sábado só na segunda, o do dia 8 veio com menos.
        let dep = vec![(d(4), 60), (d(4), 40), (d(7), 200), (d(8), 280)];
        let r = dias(e, dep, d(21), Some(d(20)));
        assert_eq!(
            r.iter().map(|x| (x.dia.0.day(), x.caiu, &x.como)).collect::<Vec<_>>(),
            [
                (4, Some(100), &Caiu::Certo),
                (5, Some(200), &Caiu::Certo),
                (8, Some(280), &Caiu::Diferente),
                (9, None, &Caiu::Falta),
                (19, None, &Caiu::SemExtrato),
                (30, None, &Caiu::ACair)
            ]
        );
    }

    #[test]
    fn venda_que_o_caixa_nao_tem() {
        let d = date!(2026 - 12 - 10);
        let v = [
            venda(d, 40_000, 0, "credito", (1, 1)),
            venda(d, 10_000, 0, "credito", (1, 3)),
            venda(d, 10_000, 0, "credito", (2, 3)),
            venda(d, 10_000, 0, "credito", (3, 3)),
            venda(d, 90_000, 0, "credito", (1, 6)),
            venda(d, 7_000, 0, "debito", (1, 1)),
        ];
        let caixa = vec![(d, 30_000), (date!(2026 - 12 - 09), 90_000), (d, 40_000)];
        assert_eq!(fora_do_caixa(&v.iter().collect::<Vec<_>>(), caixa), [(d, 7_000)]);
    }
}
