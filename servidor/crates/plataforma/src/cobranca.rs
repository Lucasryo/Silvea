//! Planos e mensalidades. De quem não assina, uma pessoa diz aqui o que recebeu, e o painel mostra quem falta. Quem
//! assina é cobrado pelo fornecedor (`assinatura`), e a linha do mês se escreve quando o pagamento entra.

use axum::{Json, extract::State};
use nucleo::{
    Erro, Resposta,
    erro::{Busca, Caminho, Corpo},
    eventos::publica,
    modulos::{Padrao, acha},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use time::Date;
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::{historia, medido},
    quem::{Cobra, Quem},
    recursos::{dia, hoje},
};

#[derive(Serialize, FromRow)]
pub struct Plano {
    id: String,
    nome: String,
    /// Centavos por mês.
    preco: i64,
    usuarios_ate: Option<i32>,
    /// Centavos por mês de cada pessoa além do limite. Nulo não vende.
    pessoa_a_mais: Option<i64>,
    /// Os recursos que o plano não leva.
    fora: Vec<String>,
    versao: i32,
}

pub async fn planos(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let l: Vec<Plano> = sqlx::query_as(
        "select id, nome, preco, usuarios_ate, pessoa_a_mais, fora, versao from planos order by usuarios_ate nulls last, preco, id limit 40",
    )
    .fetch_all(&casa.banco)
    .await?;
    Ok(Json(json!({ "itens": l })))
}

#[derive(Deserialize)]
pub struct MudaPlano {
    /// Zero cria.
    versao: i32,
    nome: String,
    preco: i64,
    usuarios_ate: Option<i32>,
    /// Centavos por mês de cada pessoa além do limite. Nulo não vende.
    pessoa_a_mais: Option<i64>,
    #[serde(default)]
    fora: Vec<String>,
}

/// Cria ou muda um plano. O que sai do plano sai na hora de quem está nele, menos de quem ganhou à parte.
pub async fn muda_plano(
    State(casa): State<Casa>,
    Cobra(q): Cobra,
    Caminho(id): Caminho<String>,
    Corpo(p): Corpo<MudaPlano>,
) -> Resposta<Json<Value>> {
    let nome = medido(&p.nome, 2, 40, "Nome do plano")?;
    let id_serve = (2..=40).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !id_serve
        || !(0..=100_000_000).contains(&p.preco)
        || p.usuarios_ate.is_some_and(|n| !(1..=100_000).contains(&n))
        || p.pessoa_a_mais.is_some_and(|v| !(50..=100_000_000).contains(&v))
    {
        return Err(Erro::invalido("plano_invalido", "Confira o nome, o preço e o limite de pessoas."));
    }
    let mut fora = p.fora;
    fora.sort_unstable();
    fora.dedup();
    if fora.iter().any(|m| acha(m).is_none_or(|m| matches!(m.padrao, Padrao::Fixo | Padrao::EmBreve))) {
        return Err(Erro::invalido("recurso_da_base", "A base do sistema vai em todos os planos."));
    }
    let mut tx = casa.tx().await?;
    let antes: Option<Plano> = sqlx::query_as(
        "select id, nome, preco, usuarios_ate, pessoa_a_mais, fora, versao from planos where id = $1 for update",
    )
    .bind(&id)
    .fetch_optional(&mut *tx)
    .await?;
    if antes.as_ref().map_or(0, |a| a.versao) != p.versao {
        return Err(Erro::VersaoAntiga);
    }
    let novo: Plano = sqlx::query_as(
        "insert into planos as p (id, nome, preco, usuarios_ate, fora, pessoa_a_mais) values ($1, $2, $3, $4, $5, $7) \
         on conflict (id) do update set nome = $2, preco = $3, usuarios_ate = $4, fora = $5, pessoa_a_mais = $7, versao = p.versao + 1 \
         where p.versao = $6 returning id, nome, preco, usuarios_ate, pessoa_a_mais, fora, versao",
    )
    .bind(&id)
    .bind(&nome)
    .bind(p.preco)
    .bind(p.usuarios_ate)
    .bind(&fora)
    .bind(p.versao)
    // Em plano sem limite não há o que vender.
    .bind(p.pessoa_a_mais.filter(|_| p.usuarios_ate.is_some()))
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    let nomes = |l: Vec<&String>| l.into_iter().filter_map(|m| acha(m)).map(|m| m.nome).collect::<Vec<_>>();
    let velho: &[String] = antes.as_ref().map_or(&[], |a| &a.fora);
    let detalhe = json!({
        "plano": id, "nome": nome, "criou": antes.is_none(),
        "preco": { "de": antes.as_ref().map(|a| a.preco), "para": p.preco },
        "pessoa": { "de": antes.as_ref().and_then(|a| a.pessoa_a_mais), "para": novo.pessoa_a_mais },
        "saiu": nomes(fora.iter().filter(|m| !velho.contains(m)).collect()),
        "entrou": nomes(velho.iter().filter(|m| !fora.contains(m)).collect()),
    });
    historia(&mut tx, &q, "mudou_plano", None, detalhe).await?;
    let mexeu = velho != fora.as_slice();
    if mexeu {
        publica(&mut tx, Uuid::nil(), "modulos", Uuid::nil(), novo.versao).await?;
    }
    tx.commit().await?;
    if mexeu {
        casa.app.esquece_modulos_de_todas();
    }
    Ok(Json(json!(novo)))
}

#[derive(Deserialize)]
pub struct DoMes {
    mes: Option<String>,
}

pub fn primeiro_dia(t: &str) -> Resposta<Date> {
    dia(&format!("{}-01", t.get(..7).unwrap_or_default()))
}

/// `AAAA-MM`, ou o mês de agora em Brasília.
pub fn do_mes_ou_hoje(t: Option<&str>) -> Resposta<Date> {
    t.map_or_else(|| Ok(hoje().replace_day(1).unwrap_or_else(|_| hoje())), primeiro_dia)
}

/// Quem paga neste mês, quanto, até quando e se já pagou. Clínica que ainda está chegando, ou que nunca fez o primeiro
/// pagamento, não entra: não deve nada.
pub async fn do_mes(State(casa): State<Casa>, _q: Quem, Busca(f): Busca<DoMes>) -> Resposta<Json<Value>> {
    let mes = do_mes_ou_hoje(f.mes.as_deref())?;
    let mut tx = casa.tx().await?;
    let itens: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(x order by x.vence, x.nome), '[]') from ( \
           select c.id, c.nome, k.responsavel, k.telefone, k.email, k.situacao as contrato, p.nome as plano, \
             coalesce(f.valor, receita_vale(c.id, v.vence), coalesce(k.valor, p.preco) + k.a_mais_valor) as valor, k.valor is not null as combinado, \
             v.vence, coalesce(f.situacao, 'aberta') as situacao, f.em, f.como, \
             coalesce(f.versao, 0) as versao, \
             exists (select from assinaturas a where a.clinica_id = k.clinica_id and a.situacao in ('marcada', 'ativa', 'atrasada')) as sozinha \
           from contratos k join clinicas c on c.id = k.clinica_id join planos p on p.id = k.plano_id \
           cross join lateral (select mensalidade_vence(k.clinica_id, $1) as vence) v \
           left join plataforma_faturas f on f.clinica_id = k.clinica_id and f.mes = $1 \
           where f.mes is not null or (k.situacao in ('ativa','atencao','suspensa') and not k.a_pagar \
             and k.desde < ($1 + interval '1 month')::date)) x",
    )
    .bind(mes)
    .fetch_one(&mut *tx)
    .await?;
    // O que já entrou nos últimos seis meses, para saber se cresce.
    let meses: J<Value> = sqlx::query_scalar(
        "select jsonb_agg(jsonb_build_object('mes', m::date, 'recebido', coalesce((select sum(f.valor) from plataforma_faturas f \
             where f.mes = m::date and f.situacao = 'paga'), 0)) order by m) \
         from generate_series($1 - interval '5 months', $1, interval '1 month') m",
    )
    .bind(mes)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "mes": mes.to_string(), "hoje": hoje().to_string(), "itens": itens, "meses": meses })))
}

#[derive(Deserialize)]
pub struct MudaFatura {
    versao: i32,
    /// `paga`, `perdoada` ou `aberta`, que desfaz as duas.
    situacao: String,
    valor: i64,
    em: Option<String>,
    como: Option<String>,
}

pub async fn marca(
    State(casa): State<Casa>,
    Cobra(q): Cobra,
    Caminho((clinica, mes)): Caminho<(Uuid, String)>,
    Corpo(m): Corpo<MudaFatura>,
) -> Resposta<Json<Value>> {
    let mes = primeiro_dia(&mes)?;
    if !["paga", "perdoada", "aberta"].contains(&m.situacao.as_str()) || !(0..=100_000_000).contains(&m.valor)
    {
        return Err(Erro::invalido(
            "fatura_invalida",
            "Confira o valor e o que aconteceu com a mensalidade.",
        ));
    }
    if m.situacao == "paga" && m.valor == 0 {
        return Err(Erro::invalido(
            "nada_entrou",
            "Escreva quanto entrou. Se o mês não vai ser cobrado, perdoe a mensalidade.",
        ));
    }
    let em = match m.em.as_deref() {
        Some(d) => Some(dia(d)?),
        None => Some(hoje()),
    }
    .filter(|_| m.situacao == "paga");
    if em.is_some_and(|d| d > hoje()) {
        return Err(Erro::invalido("dia_futuro", "O pagamento não pode ser de um dia que ainda não chegou."));
    }
    let como = m.como.as_deref().map(|c| medido(c, 2, 40, "Como pagou")).transpose()?;
    let como = como.filter(|_| m.situacao == "paga");
    let mut tx = casa.tx().await?;
    // Anotar um Pix à mão enquanto o cartão também é cobrado faria a clínica pagar duas vezes.
    let sozinha: bool = sqlx::query_scalar(
        "select exists (select from assinaturas where clinica_id = $1 and situacao in ('marcada', 'ativa', 'atrasada'))",
    )
    .bind(clinica)
    .fetch_one(&mut *tx)
    .await?;
    if sozinha && m.situacao == "paga" {
        return Err(Erro::conflito(
            "cobra_sozinho",
            "O fornecedor cobra esta clínica sozinho. Para receber por fora, pare a assinatura antes.",
        ));
    }
    let versao: Option<i32> = sqlx::query_scalar(
        "insert into plataforma_faturas as f (clinica_id, mes, situacao, valor, em, como) \
         select k.clinica_id, $2, $3, $4, $5, $6 from contratos k where k.clinica_id = $1 and ($7 = 0 or exists \
           (select from plataforma_faturas x where x.clinica_id = $1 and x.mes = $2)) \
         on conflict (clinica_id, mes) do update set situacao = $3, valor = $4, em = $5, como = $6, versao = f.versao + 1 \
         where f.versao = $7 returning versao",
    )
    .bind(clinica)
    .bind(mes)
    .bind(&m.situacao)
    .bind(m.valor)
    .bind(em)
    .bind(&como)
    .bind(m.versao)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(versao) = versao else {
        let tem: bool = sqlx::query_scalar("select exists (select from contratos where clinica_id = $1)")
            .bind(clinica)
            .fetch_one(&mut *tx)
            .await?;
        return Err(if tem { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    };
    let detalhe = json!({ "mes": mes.to_string(), "situacao": m.situacao, "valor": m.valor, "como": como });
    historia(&mut tx, &q, "marcou_mensalidade", clinica, detalhe).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "situacao": m.situacao, "valor": m.valor, "em": em.map(|d| d.to_string()), "como": como, "versao": versao,
    })))
}
