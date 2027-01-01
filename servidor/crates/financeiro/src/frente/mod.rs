//! O caixa para a frente: noventa dias numa linha só, com o primeiro dia em que falta. Junta o saldo, o que já tem
//! data, o que volta todo mês e o que costuma acontecer, e diz sempre de onde veio cada parte. Sem saldo, não inventa.

mod conta;

use std::collections::{BTreeMap, HashMap};

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, Sessao, banco::Tx, erro::Corpo, novo_id, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

use crate::{
    dinheiro::TETO,
    extrato::{self, DoBanco, ENTRE_CONTAS, Mov, Repete, repetidas},
    tipos::{Dia, com_historico, escrita, traduz},
};
use conta::{BLOCO, Costume, DIAS, Fonte, Item, Passado, casa, demora, falta, ja_esta, vencimentos};

/// Conta vencida há mais que isto, sem ninguém confirmar, quase sempre já foi paga ou não vale mais.
const ESQUECIDA: i64 = 30;
/// Saldo mais velho que isto pede outro.
const VELHO: i64 = 7;

#[derive(Serialize)]
struct Saldo {
    /// O de agora: o que se sabia mais o que o caixa confirmou depois.
    valor: i64,
    /// O que se sabia.
    base: i64,
    dia: Dia,
    /// `extrato` ou `pessoa`.
    fonte: &'static str,
    /// Quanto o caixa confirmou depois dele.
    desde: i64,
    velho: bool,
    contas: Vec<Value>,
}

/// Venda no débito sem relatório da maquininha: o dinheiro costuma cair no dia útil seguinte. `$1` e `$2` são o primeiro
/// dia de fora e o último de dentro. O que voltou pelo próprio débito não cai.
macro_rules! do_debito {
    () => {
        "select c.cai, count(*) as vendas, sum(c.valor) as valor from ( \
           select (select g.d::date from generate_series(l.dia + 1, l.dia + 15, interval '1 day') g(d) \
                     where dia_util(l.clinica_id, g.d::date) order by g.d limit 1) as cai, \
             l.valor - l.taxa - coalesce((select sum(e.valor) from lancamentos e where e.estorno_de = l.id \
               and e.situacao = 'confirmado' and e.forma = 'debito'), 0) as valor \
           from lancamentos l where l.tipo = 'entrada' and l.situacao = 'confirmado' and l.forma = 'debito' and l.estorno_de is null \
             and l.dia > $1::date - 16 and l.dia <= $2 \
             and not exists (select 1 from extrato_fechadas f where f.lancamento_id = l.id and f.vale) \
             and not exists (select 1 from maquininha_vendas v where v.vale and v.vendida_em >= l.dia)) c \
         where c.valor > 0 and c.cai > $1 and c.cai <= $2 group by c.cai"
    };
}

/// Vale o saldo mais novo: o do banco ou o que a pessoa disse. O que o caixa confirmou depois entra por cima, menos a
/// venda no cartão, que ainda não caiu.
async fn saldo(tx: &mut Tx, b: &DoBanco, hoje: Date) -> Resposta<Option<Saldo>> {
    let dito: Option<(i64, Dia, OffsetDateTime)> =
        sqlx::query_as("select valor, dia, em from caixa_saldos where vale order by em desc limit 1")
            .fetch_optional(&mut **tx)
            .await?;
    let do_banco = b.saldos.iter().map(|x| x.2).max();
    let dito = dito.filter(|d| do_banco.is_none_or(|x| d.1 >= x));
    let (base, dia, fonte, em) = match (dito, do_banco) {
        (Some((v, d, em)), _) => (v, d, "pessoa", Some(em)),
        (None, Some(d)) => (b.saldos.iter().map(|x| x.1).sum(), d, "extrato", None),
        (None, None) => return Ok(None),
    };
    let desde: i64 = sqlx::query_scalar(concat!(
        "select (select coalesce(sum(case l.tipo when 'entrada' then l.valor - l.taxa else -l.valor end), 0) from lancamentos l \
                 where l.situacao = 'confirmado' and l.dia >= $1 and l.dia <= $2 \
                   and (case when $3::timestamptz is null then l.dia > $1 else l.confirmado_em > $3 end) \
                   and not ((l.tipo = 'entrada' or l.estorno_de is not null) and l.forma in ('credito','debito')) \
                   and not exists (select 1 from extrato_fechadas f where f.lancamento_id = l.id and f.vale))::bigint \
              + (select coalesce(sum(v.bruto - v.taxa), 0) from maquininha_vendas v \
                 where v.vale and v.recebe_em > $1 and v.recebe_em <= $2)::bigint \
              + (select coalesce(sum(d.valor), 0) from (",
        do_debito!(),
        ") d where d.cai > $1 and d.cai <= $2)::bigint"
    ))
    .bind(dia)
    .bind(hoje)
    .bind(em)
    .fetch_one(&mut **tx)
    .await?;
    let contas: Vec<Value> = if fonte == "extrato" {
        b.saldos.iter().map(|(n, v, d)| json!({ "nome": n, "valor": v, "dia": d })).collect()
    } else {
        vec![]
    };
    let antigo = if fonte == "extrato" { b.saldos.iter().map(|x| x.2).min().unwrap_or(dia) } else { dia };
    Ok(Some(Saldo {
        valor: base + desde,
        base,
        dia,
        fonte,
        desde,
        velho: (hoje - antigo.0).whole_days() > VELHO,
        contas,
    }))
}

#[derive(FromRow)]
struct Previsto {
    id: Uuid,
    versao: i32,
    entrada: bool,
    vence_em: Dia,
    valor: i64,
    descricao: String,
    categoria: String,
    paciente: Option<String>,
    convenio_id: Option<Uuid>,
    convenio: Option<String>,
    fixa: bool,
}

/// Quantos dias cada convênio costuma passar do vencimento, pelo que já pagou. O prazo da guia entregue é o do contrato;
/// o lançamento que nasceu no dia em que ela foi paga não tem atraso para contar.
async fn demora_dos_convenios(tx: &mut Tx, hoje: Date) -> Resposta<HashMap<Uuid, i64>> {
    let v: Vec<(Uuid, Vec<i32>)> = sqlx::query_as(
        "select convenio_id, array_agg(passou) from ( \
           select l.convenio_id, l.dia - coalesce(l.adiado_de, l.vence_em) as passou from lancamentos l \
             where l.convenio_id is not null and l.tipo = 'entrada' and l.situacao = 'confirmado' and l.dia > $1 \
               and not exists (select 1 from producao p where p.lancamento_id = l.id and p.entrega_id is not null) \
           union all select e.convenio_id, max(p.recebido_em) - e.paga_ate from convenio_entregas e \
             join producao p on p.entrega_id = e.id and p.situacao = 'recebido' \
             where e.paga_ate is not null group by e.clinica_id, e.id, e.convenio_id, e.paga_ate having max(p.recebido_em) > $1) x \
         group by 1",
    )
    .bind(hoje - Duration::days(180))
    .fetch_all(&mut **tx)
    .await?;
    Ok(v.into_iter()
        .filter_map(|(id, d)| Some((id, demora(d.into_iter().map(i64::from).collect())?)))
        .collect())
}

/// Quem já devia ter pago. Não entra na linha: é o que se pode ir buscar.
#[derive(Default, Serialize)]
struct Deve {
    nome: String,
    quantas: usize,
    soma: i64,
    desde: Option<Dia>,
}

#[derive(Default)]
struct DoCaixa {
    itens: Vec<Item>,
    devem: Vec<Deve>,
    esquecidas: (usize, i64),
}

#[derive(FromRow)]
struct Entregue {
    convenio_id: Uuid,
    convenio: String,
    enviada_em: Dia,
    paga_ate: Dia,
    quantos: i64,
    valor: i64,
    /// O que o caixa já espera deste convênio, sem dizer de qual guia: não conta duas vezes.
    esperado: i64,
}

/// As guias que o convênio já tem em mãos, no dia em que o contrato diz que ele paga. Sem prazo na ficha dele, não há dia.
async fn entregues(tx: &mut Tx) -> Resposta<Vec<Entregue>> {
    Ok(sqlx::query_as(
        "with espera as (select l.convenio_id, sum(l.valor) as valor from lancamentos l \
           where l.convenio_id is not null and l.tipo = 'entrada' and l.situacao = 'previsto' \
             and not exists (select 1 from producao x where x.lancamento_id = l.id) group by 1) \
         select e.convenio_id, c.nome as convenio, e.enviada_em, e.paga_ate, count(*) as quantos, \
                sum(p.valor - p.abatido)::bigint as valor, coalesce(max(s.valor), 0)::bigint as esperado \
         from convenio_entregas e join producao p on p.entrega_id = e.id and p.situacao = 'aguarda' and p.lancamento_id is null \
         join convenios c on c.id = e.convenio_id left join espera s on s.convenio_id = e.convenio_id where e.paga_ate is not null \
         group by e.clinica_id, e.id, e.convenio_id, c.nome, e.enviada_em, e.paga_ate \
         having sum(p.valor - p.abatido) > 0 order by e.paga_ate, e.id limit 5000",
    )
    .fetch_all(&mut **tx)
    .await?)
}

async fn do_caixa(tx: &mut Tx, hoje: Date, fim: Date) -> Resposta<DoCaixa> {
    let demora = demora_dos_convenios(tx, hoje).await?;
    let v: Vec<Previsto> = sqlx::query_as(
        "select l.id, l.versao, l.tipo = 'entrada' as entrada, l.vence_em, l.valor, l.descricao, l.categoria, \
                coalesce(p.nome_social, p.nome) as paciente, l.convenio_id, c.nome as convenio, l.fixa_id is not null as fixa \
         from lancamentos l left join pacientes p on p.id = l.paciente_id left join convenios c on c.id = l.convenio_id \
         where l.situacao = 'previsto' and l.dia between $1 and $2 order by l.dia, l.id limit 20000",
    )
    .bind(hoje - Duration::days(400))
    .bind(fim)
    .fetch_all(&mut **tx)
    .await?;
    let mut r = DoCaixa::default();
    let mut devem: HashMap<String, Deve> = HashMap::new();
    // Parcela de paciente no mesmo dia vira uma linha só.
    let mut parcelas: BTreeMap<Date, Vec<Previsto>> = BTreeMap::new();
    for p in v {
        let passa = p.convenio_id.filter(|_| p.entrada).and_then(|c| demora.get(&c).copied()).unwrap_or(0);
        let esperado = p.vence_em.0 + Duration::days(passa);
        if p.entrada && esperado < hoje {
            let nome = p.paciente.or(p.convenio).unwrap_or(p.descricao);
            let d = devem.entry(nome.clone()).or_insert_with(|| Deve {
                nome,
                desde: Some(p.vence_em),
                ..Deve::default()
            });
            (d.quantas, d.soma) = (d.quantas + 1, d.soma + p.valor);
            continue;
        }
        if !p.entrada && (hoje - p.vence_em.0).whole_days() > ESQUECIDA {
            r.esquecidas = (r.esquecidas.0 + 1, r.esquecidas.1 + p.valor);
            continue;
        }
        if p.entrada && p.paciente.is_some() && p.convenio_id.is_none() {
            parcelas.entry(esperado).or_default().push(p);
            continue;
        }
        let porque = if passa > 0 {
            let dias = if passa == 1 { "1 dia".to_owned() } else { format!("{passa} dias") };
            Some(format!(
                "{} costuma pagar {dias} depois do vencimento",
                p.convenio.as_deref().unwrap_or("O convênio")
            ))
        } else {
            (esperado < hoje).then(|| "Já venceu e ninguém confirmou: conta como se saísse hoje".to_owned())
        };
        let dia = esperado.max(hoje);
        r.itens.push(Item {
            id: Some(p.id),
            versao: Some(p.versao),
            dia: Dia(dia),
            era: (dia != p.vence_em.0).then_some(p.vence_em),
            valor: if p.entrada { p.valor } else { -p.valor },
            nome: match p.convenio {
                Some(c) if p.entrada && !p.descricao.contains(&c) => format!("{c}, {}", p.descricao),
                _ => p.descricao,
            },
            categoria: p.categoria,
            fonte: Fonte::Caixa,
            porque,
            mensal: p.fixa,
        });
    }
    for (dia, v) in parcelas {
        let um = <[Previsto; 1]>::try_from(v);
        r.itens.push(match um {
            Ok([p]) => Item {
                id: Some(p.id),
                versao: Some(p.versao),
                dia: Dia(dia),
                era: None,
                valor: p.valor,
                nome: format!("{}, {}", p.paciente.unwrap_or_default(), p.descricao),
                categoria: p.categoria,
                fonte: Fonte::Caixa,
                porque: None,
                mensal: false,
            },
            Err(v) => Item {
                id: None,
                versao: None,
                dia: Dia(dia),
                era: None,
                valor: v.iter().map(|p| p.valor).sum(),
                nome: format!("{} pagamentos de pacientes", v.len()),
                categoria: "atendimentos".into(),
                fonte: Fonte::Caixa,
                porque: None,
                mensal: false,
            },
        });
    }
    let mut ja: HashMap<Uuid, i64> = HashMap::new();
    for e in entregues(tx).await? {
        let resta = ja.entry(e.convenio_id).or_insert(e.esperado);
        let valor = (e.valor - *resta).max(0);
        *resta -= e.valor - valor;
        if valor == 0 {
            continue;
        }
        let passa = demora.get(&e.convenio_id).copied().unwrap_or(0);
        let dia = e.paga_ate.0 + Duration::days(passa);
        if dia < hoje {
            let d = devem.entry(e.convenio.clone()).or_insert_with(|| Deve {
                nome: e.convenio,
                desde: Some(e.paga_ate),
                ..Deve::default()
            });
            (d.quantas, d.soma) = (d.quantas + usize::try_from(e.quantos).unwrap_or(1), d.soma + valor);
            d.desde = d.desde.min(Some(e.paga_ate));
            continue;
        }
        let quantos =
            if e.quantos == 1 { "1 atendimento".to_owned() } else { format!("{} atendimentos", e.quantos) };
        let mandou = format!("{:02}/{:02}", e.enviada_em.0.day(), u8::from(e.enviada_em.0.month()));
        r.itens.push(Item {
            id: None,
            versao: None,
            dia: Dia(dia),
            era: (passa > 0).then_some(e.paga_ate),
            valor,
            nome: format!("{}, {quantos}", e.convenio),
            categoria: "atendimentos".into(),
            fonte: Fonte::Caixa,
            porque: Some(if passa > 0 {
                let dias = if passa == 1 { "1 dia".to_owned() } else { format!("{passa} dias") };
                format!("Entregue em {mandou}. {} costuma pagar {dias} depois do prazo", e.convenio)
            } else {
                format!("Entregue em {mandou}, no prazo de pagar do contrato")
            }),
            mensal: false,
        });
    }
    r.devem = devem.into_values().collect();
    r.devem.sort_by(|a, b| b.soma.cmp(&a.soma).then_with(|| a.nome.cmp(&b.nome)));
    Ok(r)
}

/// O que a maquininha já disse que vai cair.
async fn da_maquininha(tx: &mut Tx, hoje: Date, fim: Date) -> Resposta<Vec<Item>> {
    let v: Vec<(Dia, i64, i64)> = sqlx::query_as(
        "select recebe_em, sum(bruto - taxa)::bigint, count(*) from maquininha_vendas \
         where vale and recebe_em > $1 and recebe_em <= $2 group by 1 having sum(bruto - taxa) > 0 order by 1",
    )
    .bind(hoje)
    .bind(fim)
    .fetch_all(&mut **tx)
    .await?;
    Ok(v.into_iter()
        .map(|(dia, valor, n)| Item {
            id: None,
            versao: None,
            dia,
            era: None,
            valor,
            nome: if n == 1 { "Maquininha, 1 venda".into() } else { format!("Maquininha, {n} vendas") },
            categoria: "cartao".into(),
            fonte: Fonte::Maquininha,
            porque: Some("O relatório da maquininha dá este dia, já sem a taxa".into()),
            mensal: false,
        })
        .collect())
}

/// O débito que ainda vai cair, quando nenhum relatório diz o dia.
async fn do_debito(tx: &mut Tx, hoje: Date, fim: Date) -> Resposta<Vec<Item>> {
    let v: Vec<(Dia, i64, i64)> = sqlx::query_as(concat!(
        "select d.cai, d.valor::bigint, d.vendas from (",
        do_debito!(),
        ") d order by 1"
    ))
    .bind(hoje)
    .bind(fim)
    .fetch_all(&mut **tx)
    .await?;
    Ok(v.into_iter()
        .map(|(dia, valor, n)| Item {
            id: None,
            versao: None,
            dia,
            era: None,
            valor,
            nome: if n == 1 { "Débito, 1 venda".into() } else { format!("Débito, {n} vendas") },
            categoria: "cartao".into(),
            fonte: Fonte::Maquininha,
            porque: Some("Previsão: o débito costuma cair no dia útil seguinte, já sem a taxa".into()),
            mensal: false,
        })
        .collect())
}

/// O caixa confirmado, no formato do extrato: quem não traz arquivo também tem costume.
async fn passado_do_caixa(tx: &mut Tx, hoje: Date) -> Resposta<Vec<Mov>> {
    Ok(sqlx::query_as(
        "select l.id, l.id as conta_id, l.dia, case l.tipo when 'entrada' then l.valor - l.taxa else -l.valor end as valor, \
                l.descricao as texto, l.descricao as quem, coalesce(l.forma, 'outros') as forma, l.categoria, 2::smallint as certeza, \
                coalesce(f.grupo, case l.tipo when 'entrada' then '+' else '-' end || lower(l.descricao)) as grupo, \
                null::text as porque, null::uuid as par_id, null::uuid as lancamento_id, true as fechado \
         from lancamentos l left join extrato_fixas f on f.id = l.fixa_id \
         where l.situacao = 'confirmado' and l.estorno_de is null and l.dia >= $1 and l.dia <= $2 and l.valor > l.taxa \
         order by l.dia, l.id limit 60000",
    )
    .bind(hoje - Duration::days(200))
    .bind(hoje)
    .fetch_all(&mut **tx)
    .await?)
}

/// As contas que a pessoa disse que voltam, depois do último vencimento que já está no caixa.
async fn das_fixas(tx: &mut Tx, hoje: Date, fim: Date) -> Resposta<Vec<Item>> {
    let v: Vec<(String, String, i64, i16, Option<Date>)> = sqlx::query_as(
        "select f.nome, f.categoria, f.valor, f.dia, max(coalesce(l.adiado_de, l.vence_em)) from extrato_fixas f \
         left join lancamentos l on l.fixa_id = f.id where f.repete \
         group by f.clinica_id, f.id, f.nome, f.categoria, f.valor, f.dia",
    )
    .fetch_all(&mut **tx)
    .await?;
    Ok(v.into_iter()
        .flat_map(|(nome, categoria, valor, dia, ultimo)| {
            let desde = ultimo
                .map_or(hoje, |u| {
                    (u.replace_day(1).unwrap_or(u) + Duration::days(32)).replace_day(1).unwrap_or(u)
                })
                .max(hoje);
            vencimentos(u8::try_from(dia).unwrap_or(1), desde, fim).into_iter().map(move |d| Item {
                id: None,
                versao: None,
                dia: Dia(d),
                era: None,
                valor: -valor,
                nome: nome.clone(),
                categoria: categoria.clone(),
                fonte: Fonte::Repete,
                porque: Some("Você disse que esta conta volta todo mês".into()),
                mensal: true,
            })
        })
        .collect())
}

/// As que saem todo mês sem ninguém ter confirmado. A que já está no caixa com outro nome não conta de novo.
fn das_que_costumam(itens: &mut Vec<Item>, v: &[Repete], fim: Date) {
    for r in v {
        for d in vencimentos(r.dia, r.proxima, fim) {
            if let Some(n) = ja_esta(itens, r.valor, d) {
                itens[n].mensal = true;
                continue;
            }
            itens.push(Item {
                id: None,
                versao: None,
                dia: Dia(d),
                era: None,
                valor: -r.valor,
                nome: r.nome.clone(),
                categoria: r.categoria.clone().unwrap_or_else(|| "outros".into()),
                fonte: Fonte::Costuma,
                porque: Some(if r.igual {
                    format!("Saiu {} meses seguidos, sempre este valor", r.meses)
                } else {
                    format!("Saiu {} meses seguidos. O valor é a média dos últimos", r.meses)
                }),
                mensal: true,
            });
        }
    }
}

/// Dinheiro que anda entre contas, ou que veio e foi uma vez, não diz nada do mês que vem.
fn conta_como_costume(m: &Mov) -> bool {
    !matches!(m.categoria.as_deref(), Some(ENTRE_CONTAS | "emprestimos" | "devolucoes"))
}

#[derive(Serialize)]
struct OCostume {
    semanas: i64,
    /// `extrato` ou `caixa`.
    fonte: &'static str,
    /// O que falta, em cada dia, para chegar ao que costuma entrar e sair.
    entra: Vec<i64>,
    sai: Vec<i64>,
}

/// `GET /caixa/frente`
pub async fn ve(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFinanceiro)?;
    app.exige_modulo(&s, "previsao_caixa").await?;
    let mut tx = app.tx(&s).await?;
    let hoje = extrato::hoje(&mut tx, &s).await?;
    let r = monta(&mut tx, &s, hoje).await?;
    tx.commit().await?;
    Ok(Json(r))
}

async fn monta(tx: &mut Tx, s: &Sessao, hoje: Date) -> Resposta<Value> {
    let fim = hoje + Duration::days(i64::try_from(DIAS).unwrap_or(1) - 1);
    let b = extrato::do_banco(tx, s, hoje).await?;
    let saldo = saldo(tx, &b, hoje).await?;
    let respondidas = extrato::respondidas(tx).await?;
    let c = do_caixa(tx, hoje, fim).await?;
    let mut itens = c.itens;
    itens.extend(da_maquininha(tx, hoje, fim).await?);
    itens.extend(do_debito(tx, hoje, fim).await?);
    itens.extend(das_fixas(tx, hoje, fim).await?);

    // Quem conta o passado: o banco, se chega perto de hoje e tem semanas que bastem; senão, o caixa.
    let primeiro = |v: &[Mov]| v.iter().map(|m| m.dia.0).min();
    let do_banco = primeiro(&b.movs).zip(b.ate).and_then(|(de, ate)| {
        let depois = ate.0 + Duration::DAY;
        let perto = (hoje - ate.0).whole_days() <= 45;
        Costume::semanas(de, depois.min(hoje)).filter(|_| perto).map(|n| (n, depois.min(hoje)))
    });
    let (movs, fonte, olha) = if let Some(x) = do_banco {
        (b.movs, "extrato", Some(x))
    } else {
        let v = passado_do_caixa(tx, hoje).await?;
        let n = primeiro(&v).and_then(|de| Costume::semanas(de, hoje)).map(|n| (n, hoje));
        (v, "caixa", n)
    };
    let mensais = repetidas(&movs, hoje);
    let novas: Vec<Repete> =
        mensais.iter().filter(|r| !respondidas.contains_key(&r.grupo) && r.proxima <= fim).cloned().collect();
    das_que_costumam(
        &mut itens,
        &novas.into_iter().map(|r| Repete { proxima: r.proxima.max(hoje), ..r }).collect::<Vec<_>>(),
        fim,
    );
    itens.retain(|i| casa(i.dia.0, hoje).is_some());
    itens.sort_by(|a, b| a.dia.cmp(&b.dia).then(a.valor.cmp(&b.valor)).then_with(|| a.nome.cmp(&b.nome)));

    let soma = |quais: &dyn Fn(&Item) -> bool| {
        let mut v = vec![0_i64; DIAS];
        for i in itens.iter().filter(|i| quais(i)) {
            if let Some(n) = casa(i.dia.0, hoje) {
                v[n] += i.valor;
            }
        }
        v
    };
    let costume = olha.map(|(semanas, ate)| {
        let fixa = |m: &Mov| {
            mensais.iter().any(|r| r.grupo == m.grupo) || respondidas.get(&m.grupo).copied().unwrap_or(false)
        };
        let lado = |entra: bool| -> Vec<Passado<'_>> {
            movs.iter()
                .filter(|m| (m.valor > 0) == entra && conta_como_costume(m) && (entra || !fixa(m)))
                .map(|m| (m.dia.0, m.valor.abs(), m.grupo.as_str()))
                .collect()
        };
        let gasta = Costume::novo(&lado(false), semanas, ate);
        // Uma compra maior do que o mês inteiro de costume é outra coisa: ela não toma o lugar do gasto de sempre.
        let mes = gasta.bloco(BLOCO);
        let variam: Vec<i64> =
            soma(&|i| i.valor < 0 && !i.mensal && -i.valor <= mes).into_iter().map(|v| -v).collect();
        OCostume {
            semanas,
            fonte,
            entra: Costume::novo(&lado(true), semanas, ate).completa(hoje, &soma(&|i| i.valor > 0), BLOCO),
            sai: gasta.completa(hoje, &variam, BLOCO),
        }
    });
    let certo = soma(&|_| true);
    let com: Vec<i64> = match &costume {
        Some(c) => certo.iter().zip(c.entra.iter().zip(&c.sai)).map(|(v, (e, s))| v + e - s).collect(),
        None => certo.clone(),
    };
    // Venda no cartão sem dia para cair: a pessoa precisa saber que ela não está na linha. O que foi devolvido no
    // próprio crédito não cai mais.
    let sem_dia: i64 = sqlx::query_scalar(
        "select case when exists (select 1 from maquininha_vendas where vale and recebe_em > $1) then 0 else \
           (select coalesce(sum(greatest(0, l.valor - l.taxa - coalesce((select sum(d.valor) from lancamentos d where d.estorno_de = l.id \
                and d.situacao = 'confirmado' and d.forma = 'credito'), 0))), 0)::bigint from lancamentos l \
              where l.tipo = 'entrada' and l.situacao = 'confirmado' and l.forma = 'credito' and l.dia > $1 - 30 and l.dia <= $1) end",
    )
    .bind(hoje)
    .fetch_one(&mut **tx)
    .await?;
    Ok(json!({
        "hoje": Dia(hoje),
        "ate": Dia(fim),
        "falta": saldo.as_ref().and_then(|x| falta(x.valor, &com, hoje)),
        "falta_certa": saldo.as_ref().and_then(|x| falta(x.valor, &certo, hoje)),
        "saldo": saldo,
        "itens": itens,
        "costume": costume,
        "devem": { "quantas": c.devem.iter().map(|d| d.quantas).sum::<usize>(), "soma": c.devem.iter().map(|d| d.soma).sum::<i64>(),
                   "quem": &c.devem[..c.devem.len().min(30)] },
        "esquecidas": { "quantas": c.esquecidas.0, "soma": c.esquecidas.1 },
        "cartao_sem_dia": sem_dia,
    }))
}

#[derive(Deserialize)]
pub struct Dizer {
    id: Option<Uuid>,
    /// Tudo o que há nas contas agora, em centavos. Pode ser negativo.
    valor: i64,
}

/// `POST /caixa/saldo`: quanto há nas contas agora. Vale até o próximo, ou até um extrato mais novo.
pub async fn diz_o_saldo(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(d): Corpo<Dizer>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    if !(-TETO..=TETO).contains(&d.valor) {
        return Err(Erro::invalido("valor_invalido", "Confira o valor."));
    }
    let id = d.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    escrita(
        concat!(
            "with m as (insert into caixa_saldos (clinica_id, id, valor, dia, por) \
                          values ($1, $3, $4, (now() at time zone $5)::date, $2) on conflict (clinica_id, id) do nothing \
                        returning id, versao, jsonb_build_object('valor', valor) as detalhe)",
            com_historico!("disse_saldo", "caixa")
        ),
        &s,
    )
    .bind(id)
    .bind(d.valor)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id })))
}
