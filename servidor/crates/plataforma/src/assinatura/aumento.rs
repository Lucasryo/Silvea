//! Preço que sobe se avisa trinta dias antes: é o que os termos prometem. Por aqui passa todo aumento de quem já paga, e
//! ninguém no painel cobra a mais antes do dia. Preço que desce vale na hora. Quem assina muda no cartão quando a próxima
//! cobrança já é depois do prazo; quem paga por fora muda no dia.

use nucleo::{Resposta, banco::Tx, eventos::publica, novo_id};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use time::{Date, Duration};
use uuid::Uuid;

use super::{Conta, cupons::MINIMO, stripe, trabalha::Deu};
use crate::{Casa, clinicas::historia_de, recursos::hoje};

/// Quantos dias antes a clínica fica sabendo.
pub const DIAS: i64 = 30;

/// Marca o aumento, no lugar do que houver, e avisa a gerência por e-mail. `de` e `para` são por mês, com as pessoas a
/// mais. Devolve o que o painel mostra: o dia, e para quantos e-mails provados o aviso foi.
pub async fn marca(tx: &mut Tx, clinica: Uuid, de: i64, para: i64, por: Uuid) -> Resposta<Value> {
    larga(tx, clinica).await?;
    let em = hoje() + Duration::days(DIAS);
    let id = novo_id();
    sqlx::query(
        "insert into assinatura_aumentos (clinica_id, id, plano_id, de, para, vale_em, por) \
         select clinica_id, $2, plano_id, $3, $4, $5, $6 from contratos where clinica_id = $1",
    )
    .bind(clinica)
    .bind(id)
    .bind(de)
    .bind(para)
    .bind(em)
    .bind(por)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "select avisa_da_silvea($1, null, 'preco', $2, jsonb_build_object('de', $3::bigint, 'para', $4::bigint, 'em', $5::date), now(), now() + interval '5 days')",
    )
    .bind(clinica)
    .bind(id.to_string())
    .bind(de)
    .bind(para)
    .bind(em)
    .execute(&mut **tx)
    .await?;
    let avisados: i32 = sqlx::query_scalar(
        "update assinatura_aumentos set avisados = preco_avisado($1, $2) where clinica_id = $1 and id = $2 returning avisados",
    )
        .bind(clinica)
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
    Ok(json!({ "de": de, "para": para, "em": em.to_string(), "avisados": avisados }))
}

/// O aumento deixa de valer: a clínica trocou de plano, ou alguém voltou atrás.
pub async fn larga(tx: &mut Tx, clinica: Uuid) -> Resposta<bool> {
    let n = sqlx::query(
        "update assinatura_aumentos set situacao = 'desistiu', mudou_em = now() where clinica_id = $1 and situacao = 'marcado'",
    )
    .bind(clinica)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    Ok(n > 0)
}

/// Gente a mais ou a menos no mesmo plano: o aumento continua o mesmo, sobre a conta nova.
pub(super) async fn soma(tx: &mut Tx, clinica: Uuid, mudou: i64) -> Resposta<()> {
    sqlx::query(
        "update assinatura_aumentos set de = greatest(de + $2, 0), para = greatest(de + $2, 0) + para - de, mudou_em = now() \
         where clinica_id = $1 and situacao = 'marcado'",
    )
    .bind(clinica)
    .bind(mudou)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// O que a clínica lê em Meu plano. O dia é o da primeira cobrança no preço novo.
pub(super) async fn da_clinica(banco: &sqlx::PgPool, clinica: Uuid) -> Resposta<Value> {
    let v: Option<J<Value>> = sqlx::query_scalar(
        "select jsonb_build_object('de', u.de, 'para', u.para, 'em', coalesce( \
             (select min(d)::date from generate_series(a.cobra_em::timestamp, (u.vale_em + 40)::timestamp, interval '1 month') d where d::date >= u.vale_em), u.vale_em)) \
         from assinatura_aumentos u left join assinaturas a on a.clinica_id = u.clinica_id and a.situacao in ('marcada', 'ativa') \
         where u.clinica_id = $1 and u.situacao = 'marcado'",
    )
    .bind(clinica)
    .fetch_optional(banco)
    .await?;
    Ok(v.map_or(Value::Null, |v| v.0))
}

/// Quem já paga, e quanto: sem desconto, com as pessoas a mais. Nulo é quem ainda não paga nada.
pub async fn paga_hoje(tx: &mut Tx, clinica: Uuid) -> Resposta<Option<i64>> {
    Ok(sqlx::query_scalar(
        "select coalesce(case when a.clinica_id is not null then coalesce(a.volta_para, a.valor) end, coalesce(k.valor, p.preco) + k.a_mais_valor) \
         from contratos k join planos p on p.id = k.plano_id \
           left join assinaturas a on a.clinica_id = k.clinica_id and a.situacao in ('marcada', 'ativa', 'atrasada') \
         where k.clinica_id = $1 and k.situacao in ('ativa', 'atencao', 'suspensa') and k.teste_ate is null and not k.a_pagar \
           and coalesce(k.valor, p.preco) > 0",
    )
    .bind(clinica)
    .fetch_optional(&mut **tx)
    .await?)
}

/// O plano encareceu para todas: marca o aumento de cada uma que paga e ficou no preço de antes. Quem assina não entra,
/// porque paga o que assinou.
pub async fn do_plano(tx: &mut Tx, plano: &str, por: Uuid) -> Resposta<usize> {
    let l: Vec<(Uuid, i64, i64)> = sqlx::query_as(
        "select k.clinica_id, k.valor + k.a_mais_valor, p.preco + k.a_mais_valor from contratos k join planos p on p.id = k.plano_id \
         where k.plano_id = $1 and k.valor_de_antes and k.valor < p.preco and k.situacao in ('ativa', 'atencao', 'suspensa') \
           and k.teste_ate is null and not k.a_pagar \
           and not exists (select from assinaturas a where a.clinica_id = k.clinica_id and a.situacao in ('marcada', 'ativa', 'atrasada')) \
         order by k.clinica_id",
    )
    .bind(plano)
    .fetch_all(&mut **tx)
    .await?;
    for (clinica, de, para) in &l {
        marca(tx, *clinica, *de, *para, por).await?;
    }
    Ok(l.len())
}

/// O plano voltou atrás, ou ficou igual ao que elas já pagam: o aumento avisado perde o sentido.
pub async fn larga_do_plano(tx: &mut Tx, plano: &str) -> Resposta<()> {
    sqlx::query(
        "update assinatura_aumentos u set situacao = 'desistiu', mudou_em = now() from contratos k join planos p on p.id = k.plano_id \
         where k.clinica_id = u.clinica_id and u.situacao = 'marcado' and k.plano_id = $1 and (k.valor is null or k.valor_de_antes) \
           and p.preco + k.a_mais_valor <> u.para",
    )
    .bind(plano)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[derive(FromRow)]
struct Sobe {
    id: Uuid,
    fora: String,
    de: i64,
    para: i64,
    /// O que sai no cartão, com o desconto que ainda alcança a próxima cobrança.
    cobra: i64,
    desconto_ate: Option<Date>,
}

/// A próxima cobrança desta assinatura já é depois dos trinta dias? Então o cartão passa a pagar o novo. Nunca mais do que
/// o avisado.
pub(super) async fn no_cartao(casa: &Casa, c: &Conta, clinica: Uuid) -> Result<(), Deu> {
    let a: Option<Sobe> = sqlx::query_as(
        "select u.id, a.fora, u.de, u.para, greatest($2, u.para - case when d.vale then k.desconto else 0 end) as cobra, \
           case when d.vale then k.desconto_ate end as desconto_ate \
         from assinatura_aumentos u join assinaturas a on a.clinica_id = u.clinica_id join contratos k on k.clinica_id = u.clinica_id, \
           lateral (select (k.desconto is not null and k.desconto_ate >= a.cobra_em) is true as vale) d \
         where u.clinica_id = $1 and u.situacao = 'marcado' and a.situacao in ('marcada', 'ativa') and a.cancela_em is null \
           and a.cobra_em >= u.vale_em \
           and not exists (select from assinatura_mudancas m where m.clinica_id = u.clinica_id and m.situacao in ('aberta', 'marcada'))",
    )
    .bind(clinica)
    .bind(MINIMO)
    .fetch_optional(&casa.banco)
    .await?;
    let Some(a) = a else { return Ok(()) };
    stripe::muda_valor(&casa.app, c, &a.fora, a.cobra).await?;
    let mut tx = casa.tx().await?;
    sqlx::query(
        "update assinaturas set valor = $3, volta_para = case when $4::date is not null then $5::bigint end, volta_em = $4, \
           versao = versao + 1 where clinica_id = $1 and fora = $2",
    )
    .bind(clinica)
    .bind(&a.fora)
    .bind(a.cobra)
    .bind(a.desconto_ate)
    .bind(a.para)
    .execute(&mut *tx)
    .await?;
    vale(&mut tx, clinica, a.id, a.de, a.para).await?;
    tx.commit().await?;
    casa.app.esquece(clinica).await;
    Ok(())
}

/// Quem paga por fora: no dia, o contrato passa ao preço novo.
pub(super) async fn sem_cartao(casa: &Casa) -> Resposta<()> {
    let mut tx = casa.tx().await?;
    let l: Vec<(Uuid, Uuid, i64, i64)> = sqlx::query_as(
        "select u.clinica_id, u.id, u.de, u.para from assinatura_aumentos u where u.situacao = 'marcado' and u.vale_em <= $1 \
           and not exists (select from assinaturas a where a.clinica_id = u.clinica_id and a.situacao in ('marcada', 'ativa', 'atrasada')) \
         order by u.clinica_id limit 20 for update skip locked",
    )
    .bind(hoje())
    .fetch_all(&mut *tx)
    .await?;
    for (clinica, id, de, para) in &l {
        vale(&mut tx, *clinica, *id, *de, *para).await?;
    }
    tx.commit().await?;
    for l in &l {
        casa.app.esquece(l.0).await;
    }
    Ok(())
}

async fn vale(tx: &mut Tx, clinica: Uuid, id: Uuid, de: i64, para: i64) -> Resposta<()> {
    sqlx::query("select set_config('app.o_de_antes', 'sim', true)").execute(&mut **tx).await?;
    // No preço do plano, a clínica volta a seguir o plano.
    let versao: i32 = sqlx::query_scalar(
        "update contratos k set valor = nullif(greatest($2 - k.a_mais_valor, 0), p.preco), valor_de_antes = false, versao = k.versao + 1 \
         from planos p where p.id = k.plano_id and k.clinica_id = $1 returning k.versao",
    )
    .bind(clinica)
    .bind(para)
    .fetch_one(&mut **tx)
    .await?;
    sqlx::query("select set_config('app.o_de_antes', '', true)").execute(&mut **tx).await?;
    sqlx::query("update assinatura_aumentos set situacao = 'feito', mudou_em = now() where clinica_id = $1 and id = $2")
        .bind(clinica)
        .bind(id)
        .execute(&mut **tx)
        .await?;
    historia_de(tx, None, "preco_subiu", clinica, json!({ "de": de, "para": para }), None, None).await?;
    publica(tx, clinica, "cache", clinica, versao).await
}
