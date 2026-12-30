//! De onde vem a receita da Silvea e quanto ela gasta. Só registra, conta e prevê: ninguém é cobrado por aqui.
//!
//! Tudo sai de `plataforma_receita`, que guarda cada mudança e nunca é reescrita. O começo do mês, mais o que entrou,
//! voltou e cresceu, menos o que encolheu e saiu, dá o fim: a conta fecha porque o fim é essa soma.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use time::Date;
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::{historia, medido, uma_inteira},
    cobranca::{do_mes_ou_hoje, primeiro_dia},
    pecas::{Tela, veio},
    quem::{Cobra, Quem},
    recursos::{dia, hoje},
};

const PAGINA: usize = 50;
const TETO: i64 = 100_000_000;
const MOVIMENTOS: [&str; 5] = ["nova", "voltou", "cresceu", "encolheu", "perdida"];
const GASTOS: [&str; 6] = ["servidor", "ferramenta", "gente", "imposto", "venda", "outro"];
/// Quantos meses para a frente.
const ADIANTE: i64 = 6;

/// Um mês da conta. Tudo positivo: quem diminui é o nome.
#[derive(FromRow, Serialize, Debug, Clone, Default)]
pub struct Mes {
    mes: String,
    comeco: i64,
    nova: i64,
    voltou: i64,
    cresceu: i64,
    encolheu: i64,
    perdida: i64,
    #[sqlx(skip)]
    fim: i64,
    recebido: i64,
    gasto: i64,
    clinicas: i64,
    /// Quanto o mês mudou, sem contar desconto que acabou: esse já está no valor certo da previsão.
    #[serde(skip)]
    ritmo: i64,
    #[serde(skip)]
    tem: bool,
}

async fn meses(tx: &mut Tx, mes: Date, quantos: i32) -> Resposta<Vec<Mes>> {
    let mut l: Vec<Mes> = sqlx::query_as(
        "with m as (select ($1 - make_interval(months => g))::date as mes from generate_series(0, $2 - 1) g), \
           p as (select mes, sum(muda) as saldo, \
               coalesce(sum(muda) filter (where o_que <> 'acabou_desconto'), 0) as ritmo, \
               coalesce(sum(muda) filter (where tipo = 'nova'), 0) as nova, \
               coalesce(sum(muda) filter (where tipo = 'voltou'), 0) as voltou, \
               coalesce(sum(muda) filter (where tipo = 'cresceu'), 0) as cresceu, \
               coalesce(-sum(muda) filter (where tipo = 'encolheu'), 0) as encolheu, \
               coalesce(-sum(muda) filter (where tipo = 'perdida'), 0) as perdida, \
               count(*) filter (where tipo in ('nova', 'voltou')) - count(*) filter (where tipo = 'perdida') as gente \
             from receita_passos where tipo is not null group by mes) \
         select m.mes::text as mes, coalesce((select sum(x.saldo) from p x where x.mes < m.mes), 0)::bigint as comeco, \
           coalesce(p.nova, 0)::bigint as nova, coalesce(p.voltou, 0)::bigint as voltou, \
           coalesce(p.cresceu, 0)::bigint as cresceu, coalesce(p.encolheu, 0)::bigint as encolheu, \
           coalesce(p.perdida, 0)::bigint as perdida, coalesce(p.ritmo, 0)::bigint as ritmo, \
           coalesce((select sum(x.gente) from p x where x.mes <= m.mes), 0)::bigint as clinicas, \
           exists (select from p x where x.mes < m.mes) as tem, \
           coalesce((select sum(f.valor) from plataforma_faturas f where f.mes = m.mes and f.situacao = 'paga'), 0)::bigint as recebido, \
           coalesce((select sum(g.valor) from plataforma_gastos g where g.mes = m.mes \
             or (g.todo_mes and g.mes < m.mes and (g.ate is null or g.ate >= m.mes))), 0)::bigint as gasto \
         from m left join p on p.mes = m.mes order by m.mes",
    )
    .bind(mes)
    .bind(quantos)
    .fetch_all(&mut **tx)
    .await?;
    for m in &mut l {
        m.fim = m.comeco + m.nova + m.voltou + m.cresceu - m.encolheu - m.perdida;
    }
    Ok(l)
}

/// Mensalidade aberta: a que alguém marcou assim, ou a de um mês em que a clínica contava no dia do vencimento. Só dos
/// meses em que o painel já registrava pagamento dela, para não chamar de atraso o que ninguém anotou.
pub const ABERTAS: &str = "with k as (select k.clinica_id, k.dia_vence, \
        least((select min(f.mes) from plataforma_faturas f where f.clinica_id = k.clinica_id), \
          (select date_trunc('month', min(r.anotado_em) at time zone 'America/Sao_Paulo')::date from plataforma_receita r \
             where r.clinica_id = k.clinica_id and r.conta)) as inicio from contratos k), \
      a as (select k.clinica_id, (m.mes + (k.dia_vence - 1))::date as vence, f.situacao, \
          coalesce(f.valor, receita_vale(k.clinica_id, (m.mes + (k.dia_vence - 1))::date), 0) as valor \
        from k cross join lateral (select (date_trunc('month', $1::date) - make_interval(months => g))::date as mes \
          from generate_series(0, 11) g) m \
        left join plataforma_faturas f on f.clinica_id = k.clinica_id and f.mes = m.mes where m.mes >= k.inicio), \
      ab as (select clinica_id, vence, valor, $1::date - vence as dias from a \
        where coalesce(situacao, 'aberta') = 'aberta' and valor > 0)";

#[derive(FromRow)]
struct Hoje {
    recorrente: i64,
    clinicas: i64,
}

fn media(v: impl Iterator<Item = i64>) -> i64 {
    let (n, s) = v.fold((0i64, 0i64), |(n, s), x| (n + 1, s + x));
    if n == 0 { 0 } else { s / n }
}
/// `12.345` reais, sem centavo: aqui é conta de cabeça, não recibo.
fn reais(c: i64) -> String {
    let t = (c.abs() / 100).to_string();
    let n = t.len();
    let mut s = String::from(if c < 0 { "menos R$ " } else { "R$ " });
    for (i, d) in t.chars().enumerate() {
        if i > 0 && (n - i).is_multiple_of(3) {
            s.push('.');
        }
        s.push(d);
    }
    s
}

/// O que já está contratado para o fim de cada mês, e o provável, se os próximos meses andarem como os últimos.
/// `certo` é um por mês, a começar do que vem.
fn preve(certo: &[(String, i64)], passados: &[Mes]) -> Vec<Value> {
    let fechados: Vec<&Mes> = passados.iter().filter(|m| m.tem || m.ritmo != 0).collect();
    let ultimos = &fechados[fechados.len().saturating_sub(3)..];
    let ritmo = (ultimos.len() == 3).then(|| media(ultimos.iter().map(|m| m.ritmo)));
    certo
        .iter()
        .zip(1i64..)
        .map(|((mes, certo), i)| {
            let (provavel, conta) = match ritmo {
                None => (
                    *certo,
                    "Só o que está contratado hoje. O provável aparece depois de três meses fechados.".into(),
                ),
                Some(r) => (
                    (certo + i * r).max(0),
                    format!(
                        "{} já contratados, com os descontos que acabam até lá, {} {} {}: a média do que os três últimos meses mudaram.",
                        reais(*certo),
                        if r < 0 { "menos" } else { "mais" },
                        if i == 1 { "uma vez".into() } else { format!("{i} vezes") },
                        reais(r.abs())
                    ),
                ),
            };
            json!({ "mes": mes, "certo": certo, "provavel": provavel, "conta": conta })
        })
        .collect()
}

#[derive(Deserialize)]
pub struct Quantos {
    meses: Option<i32>,
}

/// `GET /plataforma/financeiro`
pub async fn financeiro(
    State(casa): State<Casa>,
    _q: Quem,
    Busca(f): Busca<Quantos>,
) -> Resposta<Json<Value>> {
    let quantos = f.meses.unwrap_or(12);
    if !(1..=36).contains(&quantos) {
        return Err(Erro::invalido("periodo_invalido", "Escolha de 1 a 36 meses."));
    }
    // O ano é o que a tela abre. Outro tamanho é raro e vai direto.
    if quantos == 12 {
        casa.guarda(Tela::Financeiro, 10, conta(&casa, 12)).await.map(Json)
    } else {
        conta(&casa, quantos).await.map(Json)
    }
}

async fn conta(casa: &Casa, quantos: i32) -> Resposta<Value> {
    let h = hoje();
    let mes = h.replace_day(1).unwrap_or(h);
    let mut tx = casa.tx().await?;
    let linha = meses(&mut tx, mes, quantos).await?;
    let agora: Hoje = sqlx::query_as(
        "select coalesce(sum(v), 0)::bigint as recorrente, count(v) as clinicas from (select receita_vale(clinica_id, $1) as v from contratos) x",
    )
    .bind(h)
    .fetch_one(&mut *tx)
    .await?;
    let abertas: J<Value> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        // Texto nosso, sem nada de fora.
        "{ABERTAS} select jsonb_build_object( \
           'a_receber', coalesce(sum(valor) filter (where dias <= 0), 0), 'atrasado', coalesce(sum(valor) filter (where dias > 0), 0), \
           'faixas', (select jsonb_agg(jsonb_build_object('faixa', x.id, 'clinicas', x.n, 'valor', x.v) order by x.o) from ( \
              select q.id, q.o, count(distinct ab.clinica_id) as n, coalesce(sum(ab.valor), 0) as v \
              from (values (1, '1a7', 1, 7), (2, '8a30', 8, 30), (3, '31a60', 31, 60), (4, 'mais', 61, 9999)) q(o, id, de, ate) \
              left join ab on ab.dias between q.de and q.ate group by 1, 2) x)) from ab"
    )))
    .bind(h)
    .fetch_one(&mut *tx)
    .await?;
    // Das que pagavam no começo do período, quanto continua. Em centésimos de por cento, para não perder casa.
    let retencao: J<Value> = sqlx::query_scalar(
        "select jsonb_build_object('liquida', round(sum(coalesce(agora, 0)) * 10000 / nullif(sum(antes), 0))::int, \
             'bruta', round(sum(least(coalesce(agora, 0), antes)) * 10000 / nullif(sum(antes), 0))::int, \
             'clinicas', round(count(agora) * 10000.0 / nullif(count(*), 0))::int) \
         from (select receita_vale(clinica_id, $1 - 1) as antes, receita_vale(clinica_id, $2) as agora from contratos) x \
         where antes is not null",
    )
    .bind(linha.first().and_then(|m| dia(&m.mes).ok()).unwrap_or(mes))
    .bind(h)
    .fetch_one(&mut *tx)
    .await?;
    let planos: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x) order by x.valor desc, x.plano), '[]') from ( \
           select p.nome as plano, count(*) as clinicas, sum(v)::bigint as valor \
           from (select plano_id, receita_vale(clinica_id, $1) as v from contratos) k join planos p on p.id = k.plano_id \
           where v is not null group by p.id, p.nome) x",
    )
    .bind(h)
    .fetch_one(&mut *tx)
    .await?;
    let certo: Vec<(String, i64)> = sqlx::query_as(
        "select m.mes::text, coalesce((select sum(receita_vale(k.clinica_id, (m.mes + interval '1 month')::date - 1)) \
             from contratos k where k.situacao in ('ativa', 'atencao')), 0)::bigint \
         from (select ($1 + make_interval(months => g::int))::date as mes from generate_series(1, $2) g) m order by 1",
    )
    .bind(mes)
    .bind(ADIANTE)
    .fetch_all(&mut *tx)
    .await?;
    // Quem entrou em cada mês, e quantas dessas continuavam no fim dele e de cada um dos seguintes.
    let turmas: J<Value> = sqlx::query_scalar(
        "with t as (select mes, clinica_id from receita_passos where tipo = 'nova' and mes >= $1), \
           f as (select t.mes, g.m, count(*) filter (where receita_vale(t.clinica_id, least((g.m + interval '1 month')::date - 1, $2)) is not null) as n \
             from t cross join lateral generate_series(t.mes, $2, interval '1 month') g(m) group by 1, 2) \
         select coalesce(jsonb_agg(to_jsonb(x) order by x.mes), '[]') from ( \
           select f.mes, (select count(*) from t where t.mes = f.mes) as entraram, array_agg(f.n order by f.m) as ficaram from f group by f.mes) x",
    )
    .bind(linha.first().and_then(|m| dia(&m.mes).ok()).unwrap_or(mes))
    .bind(h)
    .fetch_one(&mut *tx)
    .await?;
    // A migração montou o passado pelo histórico. Daqui para a frente, cada mudança foi anotada na hora.
    let seguro: Option<Date> = sqlx::query_scalar(
        "select max(anotado_em at time zone 'America/Sao_Paulo')::date from plataforma_receita where deduzido",
    )
    .fetch_one(&mut *tx)
    .await?;
    let passados = if quantos >= 4 { linha.clone() } else { meses(&mut tx, mes, 4).await? };
    tx.commit().await?;
    let fechados = &passados[..passados.len().saturating_sub(1)];
    Ok(json!({
        "hoje": {
            "recorrente": agora.recorrente, "clinicas": agora.clinicas,
            "media": if agora.clinicas == 0 { 0 } else { agora.recorrente / agora.clinicas },
            "a_receber": abertas["a_receber"], "atrasado": abertas["atrasado"],
        },
        "meses": linha, "retencao": retencao, "planos": planos, "atraso": abertas["faixas"],
        "previsao": preve(&certo, fechados), "turmas": turmas,
        "seguro_desde": seguro.map(|d| d.to_string()),
    }))
}

#[derive(Deserialize)]
pub struct Quais {
    /// Sem mês vale o de agora, ou todos quando se pede uma clínica só.
    mes: Option<String>,
    clinica: Option<Uuid>,
    tipo: Option<String>,
    cursor: Option<String>,
}

/// De onde veio cada número do mês. Somar esta lista dá a coluna do mesmo nome.
pub async fn movimentos(State(casa): State<Casa>, _q: Quem, Busca(f): Busca<Quais>) -> Resposta<Json<Value>> {
    if f.tipo.as_deref().is_some_and(|t| !MOVIMENTOS.contains(&t)) {
        return Err(Erro::invalido("tipo_desconhecido", "Escolha um movimento da lista."));
    }
    let mes = match (&f.mes, f.clinica) {
        (None, Some(_)) => None,
        (m, _) => Some(do_mes_ou_hoje(m.as_deref())?),
    };
    let (n, vez) = match f.cursor.as_deref() {
        None => (None, None),
        Some(c) => {
            let (n, v) = c.split_once('_').ok_or(Erro::NaoEncontrado)?;
            let ruim = |_| Erro::NaoEncontrado;
            (Some(n.parse::<i64>().map_err(ruim)?), Some(v.parse::<i32>().map_err(ruim)?))
        }
    };
    let mut l: Vec<J<Value>> = sqlx::query_scalar(
        "select to_jsonb(x) from (select p.n || '_' || p.vez as id, p.quando, \
             jsonb_build_object('id', c.id, 'nome', c.nome) as clinica, p.tipo, p.o_que, \
             case when p.contava then p.de end as de, case when p.conta then p.para end as para, p.motivo, p.deduzido \
           from receita_passos p join clinicas c on c.id = p.clinica_id \
           where ($1::date is null or p.mes = $1) and ($6::uuid is null or p.clinica_id = $6) and p.tipo is not null and ($2::text is null or p.tipo = $2) \
             and ($3::bigint is null or (p.quando, p.n, p.vez) < (select a.quando, a.n, a.vez from receita_passos a where a.n = $3 and a.vez = $4)) \
           order by p.quando desc, p.n desc, p.vez desc limit $5) x",
    )
    .bind(mes)
    .bind(&f.tipo)
    .bind(n)
    .bind(vez)
    .bind(PAGINA as i64 + 1)
    .bind(f.clinica)
    .fetch_all(&casa.banco)
    .await?;
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let cursor = l.last().filter(|_| mais).map(|v| v["id"].clone());
    Ok(Json(json!({ "mes": mes.map(|m| m.to_string()), "itens": l, "cursor": cursor })))
}

#[derive(Serialize, FromRow, Debug, Clone)]
pub struct Gasto {
    id: Uuid,
    nome: String,
    valor: i64,
    mes: String,
    todo_mes: bool,
    ate: Option<String>,
    tipo: String,
    versao: i32,
}
macro_rules! gasto {
    ($resto:literal) => {
        concat!(
            "select id, nome, valor, mes::text as mes, todo_mes, ate::text as ate, tipo, versao from plataforma_gastos ",
            $resto
        )
    };
}

#[derive(Deserialize)]
pub struct DoMes {
    mes: Option<String>,
}
/// O que se gasta num mês: o que é só dele e o que se repete e alcança ele.
pub async fn gastos(State(casa): State<Casa>, _q: Quem, Busca(f): Busca<DoMes>) -> Resposta<Json<Value>> {
    let mes = do_mes_ou_hoje(f.mes.as_deref())?;
    let l: Vec<Gasto> = sqlx::query_as(gasto!(
        "where mes = $1 or (todo_mes and mes < $1 and (ate is null or ate >= $1)) order by valor desc, nome, id limit 300"
    ))
    .bind(mes)
    .fetch_all(&casa.banco)
    .await?;
    let total: i64 = l.iter().map(|g| g.valor).sum();
    Ok(Json(json!({ "mes": mes.to_string(), "itens": l, "total": total })))
}

fn confere(valor: i64, tipo: &str) -> Resposta<()> {
    if !(1..=TETO).contains(&valor) {
        return Err(Erro::invalido("valor_invalido", "Escreva quanto custou."));
    }
    if GASTOS.contains(&tipo) {
        Ok(())
    } else {
        Err(Erro::invalido("tipo_desconhecido", "Escolha o tipo do gasto."))
    }
}
async fn um_gasto(tx: &mut Tx, id: Uuid) -> Resposta<Gasto> {
    sqlx::query_as(gasto!("where id = $1 for update"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct NovoGasto {
    id: Option<Uuid>,
    nome: String,
    valor: i64,
    mes: String,
    #[serde(default)]
    todo_mes: bool,
    tipo: String,
}
pub async fn poe_gasto(
    State(casa): State<Casa>,
    Cobra(q): Cobra,
    Corpo(g): Corpo<NovoGasto>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let nome = medido(&g.nome, 2, 80, "Nome do gasto")?;
    confere(g.valor, &g.tipo)?;
    let mes = primeiro_dia(&g.mes)?;
    let id = g.id.unwrap_or_else(novo_id);
    let mut tx = casa.tx().await?;
    let entrou = sqlx::query(
        "insert into plataforma_gastos (id, nome, valor, mes, todo_mes, tipo, criado_por) values ($1, $2, $3, $4, $5, $6, $7) \
         on conflict (id) do nothing",
    )
    .bind(id)
    .bind(&nome)
    .bind(g.valor)
    .bind(mes)
    .bind(g.todo_mes)
    .bind(&g.tipo)
    .bind(q.id)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if entrou {
        let d = json!({ "nome": nome, "valor": g.valor, "mes": mes.to_string(), "todo_mes": g.todo_mes, "tipo": g.tipo });
        historia(&mut tx, &q, "pos_gasto", None, d).await?;
    }
    let g = um_gasto(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!(g))))
}

#[derive(Deserialize)]
pub struct MudaGasto {
    versao: i32,
    nome: Option<String>,
    valor: Option<i64>,
    tipo: Option<String>,
    /// O último mês do que se repete. Nulo volta a repetir sem fim.
    #[serde(default, deserialize_with = "veio")]
    ate: Option<Option<String>>,
    /// O valor novo vale também para os meses que já passaram, porque estava errado.
    #[serde(default)]
    desde_sempre: bool,
}
/// Valor novo do que se repete vale deste mês em diante, em outra linha: o que já passou custou o que custou.
pub async fn muda_gasto(
    State(casa): State<Casa>,
    Cobra(q): Cobra,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<MudaGasto>,
) -> Resposta<Json<Value>> {
    let nome = m.nome.as_deref().map(|n| medido(n, 2, 80, "Nome do gasto")).transpose()?;
    let ate = m.ate.map(|a| a.as_deref().map(primeiro_dia).transpose()).transpose()?;
    let mes = do_mes_ou_hoje(None)?;
    let mut tx = casa.tx().await?;
    let g = um_gasto(&mut tx, id).await?;
    confere(m.valor.unwrap_or(g.valor), m.tipo.as_deref().unwrap_or(&g.tipo))?;
    let desde = dia(&g.mes)?;
    if ate.flatten().is_some_and(|a| !g.todo_mes || a < desde) {
        return Err(Erro::invalido("mes_invalido", "O último mês precisa vir depois do primeiro."));
    }
    let corrente =
        g.todo_mes && desde < mes && g.ate.as_deref().is_none_or(|a| dia(a).is_ok_and(|a| a >= mes));
    let parte = corrente && !m.desde_sempre && m.valor.is_some_and(|v| v != g.valor);
    let mudou = sqlx::query(
        "update plataforma_gastos set nome = coalesce($3, nome), tipo = coalesce($4, tipo), \
           valor = case when $7 then valor else coalesce($5, valor) end, \
           ate = case when $7 then ($8::date - interval '1 month')::date when $6 then $9 else ate end, \
           versao = versao + 1 where id = $1 and versao = $2",
    )
    .bind(id)
    .bind(m.versao)
    .bind(&nome)
    .bind(&m.tipo)
    .bind(m.valor)
    .bind(ate.is_some())
    .bind(parte)
    .bind(mes)
    .bind(ate.flatten())
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let novo = if parte {
        let novo = novo_id();
        sqlx::query(
            "insert into plataforma_gastos (id, nome, valor, mes, todo_mes, ate, tipo, criado_por) \
             select $1, nome, $3, $4, true, $5, tipo, $6 from plataforma_gastos where id = $2",
        )
        .bind(novo)
        .bind(id)
        .bind(m.valor)
        .bind(mes)
        .bind(match ate {
            Some(a) => a,
            None => g.ate.as_deref().map(dia).transpose()?,
        })
        .bind(q.id)
        .execute(&mut *tx)
        .await?;
        novo
    } else {
        id
    };
    let r = um_gasto(&mut tx, novo).await?;
    let d = json!({ "nome": r.nome, "valor": { "de": g.valor, "para": r.valor }, "desde": r.mes, "ate": r.ate, "tipo": r.tipo });
    historia(&mut tx, &q, "mudou_gasto", None, d).await?;
    tx.commit().await?;
    Ok(Json(json!(r)))
}

#[derive(Deserialize)]
pub struct Versao {
    pub versao: Option<i32>,
}
/// O que se repete para no mês passado, e o que já foi gasto continua na conta. O resto sai.
pub async fn tira_gasto(
    State(casa): State<Casa>,
    Cobra(q): Cobra,
    Caminho(id): Caminho<Uuid>,
    Busca(v): Busca<Versao>,
) -> Resposta<StatusCode> {
    let mes = do_mes_ou_hoje(None)?;
    let mut tx = casa.tx().await?;
    let g = um_gasto(&mut tx, id).await?;
    if v.versao.is_some_and(|v| v != g.versao) {
        return Err(Erro::VersaoAntiga);
    }
    let para = g.todo_mes && dia(&g.mes)? < mes;
    if para {
        sqlx::query(
            "update plataforma_gastos set ate = least(ate, ($2::date - interval '1 month')::date), versao = versao + 1 where id = $1",
        )
        .bind(id)
        .bind(mes)
        .execute(&mut *tx)
        .await?;
    } else {
        sqlx::query("delete from plataforma_gastos where id = $1").bind(id).execute(&mut *tx).await?;
    }
    let d = json!({ "nome": g.nome, "valor": g.valor, "mes": g.mes, "parou": para });
    historia(&mut tx, &q, "tirou_gasto", None, d).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Desconto {
    versao: i32,
    /// Quanto sai da mensalidade, em centavos.
    valor: i64,
    ate: String,
    motivo: String,
}
/// Acaba sozinho no dia: a conta da receita sabe a data, e ninguém precisa lembrar.
pub async fn da_desconto(
    State(casa): State<Casa>,
    Cobra(q): Cobra,
    Caminho(id): Caminho<Uuid>,
    Corpo(d): Corpo<Desconto>,
) -> Resposta<Json<Value>> {
    let motivo = medido(&d.motivo, 3, 200, "Motivo")?;
    let ate = dia(&d.ate)?;
    if ate < hoje() || ate > hoje() + time::Duration::days(1100) {
        return Err(Erro::invalido("dia_invalido", "Escolha até que dia vale, de hoje a três anos."));
    }
    let mut tx = casa.tx().await?;
    let cheio: i64 = sqlx::query_scalar(
        "select coalesce(k.valor, p.preco) + k.a_mais_valor from contratos k join planos p on p.id = k.plano_id where k.clinica_id = $1 for update of k",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if !(1..=cheio).contains(&d.valor) {
        return Err(Erro::invalido(
            "desconto_invalido",
            "O desconto vai de um centavo à mensalidade inteira.",
        ));
    }
    let mudou = sqlx::query(
        "update contratos set desconto = $3, desconto_ate = $4, desconto_motivo = $5, versao = versao + 1 where clinica_id = $1 and versao = $2",
    )
    .bind(id)
    .bind(d.versao)
    .bind(d.valor)
    .bind(ate)
    .bind(&motivo)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let h = json!({ "valor": d.valor, "de": cheio, "ate": ate.to_string(), "motivo": motivo });
    historia(&mut tx, &q, "deu_desconto", id, h).await?;
    let r = uma_inteira(&casa, &mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(r))
}
pub async fn tira_desconto(
    State(casa): State<Casa>,
    Cobra(q): Cobra,
    Caminho(id): Caminho<Uuid>,
    Busca(v): Busca<Versao>,
) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let antes: Option<(i32, Option<i64>)> =
        sqlx::query_as("select versao, desconto from contratos where clinica_id = $1 for update")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let (versao, desconto) = antes.ok_or(Erro::NaoEncontrado)?;
    if v.versao.is_some_and(|v| v != versao) {
        return Err(Erro::VersaoAntiga);
    }
    if let Some(valor) = desconto {
        sqlx::query(
            "update contratos set desconto = null, desconto_ate = null, desconto_motivo = null, versao = versao + 1 where clinica_id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
        historia(&mut tx, &q, "tirou_desconto", id, json!({ "valor": valor })).await?;
    }
    let r = uma_inteira(&casa, &mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(r))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn previsao_diz_a_conta() {
        let m = |ritmo| Mes { ritmo, tem: true, ..Mes::default() };
        let certo = [("2027-01-01".to_owned(), 1_000_000), ("2027-02-01".to_owned(), 1_050_000)];
        let v = preve(&certo, &[m(9_999_999), m(30_000), m(60_000), m(90_000)]);
        assert_eq!((v[0]["certo"].as_i64(), v[0]["provavel"].as_i64()), (Some(1_000_000), Some(1_060_000)));
        assert_eq!(v[1]["provavel"], 1_170_000, "dois meses no mesmo ritmo");
        let t = v[1]["conta"].as_str().unwrap();
        assert!(t.contains("R$ 10.500") && t.contains("mais 2 vezes R$ 600"), "{t}");
        let v = preve(&certo, &[m(-900_000), m(-900_000), m(-900_000)]);
        assert_eq!(v[1]["provavel"], 0, "ninguém paga menos que nada");
        assert!(v[0]["conta"].as_str().unwrap().contains("menos uma vez R$ 9.000"));
        // Mês antes do primeiro cliente não é mês parado.
        let v = preve(&certo, &[Mes::default(), m(5), m(5)]);
        assert_eq!(v[0]["provavel"], 1_000_000);
        assert!(v[0]["conta"].as_str().unwrap().contains("três meses fechados"));
        assert_eq!(
            (reais(0), reais(99_999), reais(-123_456_789)),
            ("R$ 0".into(), "R$ 999".into(), "menos R$ 1.234.567".into())
        );
    }
}
