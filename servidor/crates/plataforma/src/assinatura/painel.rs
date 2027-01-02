//! As assinaturas vistas pela Silvea. O fornecedor cobra sozinho; deixar uma clínica só para leitura, mudar o valor e
//! parar de cobrar é sempre uma pessoa.

use axum::{Json, extract::State};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use super::{aumento, avisa, conta, devolve, fornecedor::Falha, stripe, trabalha};
use crate::{
    Casa,
    clinicas::{historia, medido},
    fator,
    quem::{Cobra, Quem},
    recursos::hoje,
};

/// Dias sem pagar até uma pessoa poder deixar a clínica só para leitura. É o tempo de o cartão ser tentado de novo e de a
/// clínica ler o aviso.
pub const DIAS_PARA_LEITURA: i32 = 7;

async fn le(tx: &mut Tx, so: Option<Uuid>) -> Resposta<Vec<J<Value>>> {
    // `devolver`: o que entrou nos últimos 90 dias e ainda não voltou, e o que já se pediu. Os 7 dias são de cada compra: a
    // primeira mensalidade, e a diferença paga numa troca de plano.
    Ok(sqlx::query_scalar(
        "select to_jsonb(x) from (select a.clinica_id as clinica, c.nome, a.situacao, p.nome as plano, a.valor, \
             coalesce(m.cheio, coalesce(k.valor, q.preco) + k.a_mais_valor) - case when k.desconto_ate >= coalesce(a.cobra_em, $1) then coalesce(k.desconto, 0) else 0 end as valor_contrato, \
             a.como, a.final, a.cobra_em, a.pago_ate, a.cancela_em, a.atrasada_desde, $1 - a.atrasada_desde as dias_atraso, \
             (a.situacao in ('atrasada', 'cancelada') and a.leitura_em is null and not c.suspensa and $1 - a.atrasada_desde >= $2) is true as pode_leitura, \
             k.a_mais, case when m.id is not null then jsonb_build_object('plano', d.nome, 'a_mais', m.a_mais, 'valor', m.valor, 'em', m.vale_em) end as troca, \
             case when u.id is not null then jsonb_build_object('de', u.de, 'para', u.para, 'em', u.vale_em, \
               'avisados', u.avisados) end as aumento, \
             case when not a.olhar_visto then a.olhar end as olhar, jsonb_build_object( \
               'pagas', (select coalesce(jsonb_agg(jsonb_build_object('id', f.fora, 'valor', f.valor - coalesce(f.devolvido, 0), 'devolvido', coalesce(f.devolvido, 0), 'em', f.paga_em, \
               'no_prazo', f.paga_em + 7 >= $1 and (f.acerto or f.paga_em = (select min(x.paga_em) from assinatura_faturas x where x.clinica_id = f.clinica_id and x.paga_em is not null))) \
               order by f.paga_em desc, f.fora), '[]') from assinatura_faturas f \
               where f.clinica_id = a.clinica_id and f.situacao = 'paga' and f.valor > coalesce(f.devolvido, 0) and f.paga_em > $1 - 90 \
               and not exists (select from assinatura_devolucoes d where d.clinica_id = f.clinica_id and d.fatura = f.fora and d.situacao <> 'recusada')), \
               'pedidas', (select coalesce(jsonb_agg(jsonb_build_object('valor', d.valor, 'situacao', d.situacao, 'porque', d.porque, 'motivo', d.motivo, 'em', d.pedida_em) \
               order by d.pedida_em desc), '[]') from assinatura_devolucoes d where d.clinica_id = a.clinica_id)) as devolver, \
             a.volta_para, a.volta_em, a.leitura_em, c.suspensa as so_leitura, a.falhas, case when a.falhas > 0 then a.falhou_porque end as falhou_porque, a.visto_em, a.versao \
           from assinaturas a join clinicas c on c.id = a.clinica_id join contratos k on k.clinica_id = a.clinica_id \
             join planos q on q.id = k.plano_id join planos p on p.id = a.plano_id \
             left join assinatura_mudancas m on m.clinica_id = a.clinica_id and m.situacao = 'marcada' left join planos d on d.id = m.plano_id \
             left join assinatura_aumentos u on u.clinica_id = a.clinica_id and u.situacao = 'marcado' \
           where a.situacao <> 'espera' and ($3::uuid is null or a.clinica_id = $3) limit 2000) x \
         order by x.olhar is null, not x.pode_leitura, array_position(array['atrasada', 'cancelada'], x.situacao) nulls last, x.valor = x.valor_contrato, x.nome",
    )
    .bind(hoje())
    .bind(DIAS_PARA_LEITURA)
    .bind(so)
    .fetch_all(&mut **tx)
    .await?)
}

/// `GET /plataforma/assinaturas`.
pub async fn lista(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let itens = le(&mut tx, None).await?;
    let ligada: bool = sqlx::query_scalar(
        "select exists (select from plataforma_provedores where id = 'cobranca' and ligado)",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "ligada": ligada, "dias_para_leitura": DIAS_PARA_LEITURA, "itens": itens })))
}

#[derive(Deserialize)]
pub struct Mexe {
    versao: i32,
    /// `leitura`, `desiste`, `valor`, `mantem`, `cancela`, `devolve`, `visto` ou `conferir`.
    faz: String,
    /// De `leitura`: o que a gerência vai ler.
    aviso: Option<String>,
    /// De `devolve`: as mensalidades, por que, e o código do segundo fator.
    #[serde(default)]
    faturas: Vec<String>,
    motivo: Option<String>,
    codigo: Option<String>,
}

#[allow(clippy::needless_pass_by_value)]
fn nao_deu(f: Falha) -> Erro {
    Erro::conflito("fornecedor_recusou", format!("O fornecedor não aceitou: {}.", f.porque))
}

/// `POST /plataforma/clinicas/{id}/assinatura`.
pub async fn mexe(
    State(casa): State<Casa>,
    Cobra(q): Cobra,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mexe>,
) -> Resposta<Json<Value>> {
    let sem = || Erro::conflito("sem_assinatura", "Esta clínica não está assinando.");
    let mut tx = casa.tx().await?;
    let a = le(&mut tx, Some(id)).await?.pop().ok_or(Erro::NaoEncontrado)?.0;
    let fora: Option<String> = sqlx::query_scalar("select fora from assinaturas where clinica_id = $1")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    if a["versao"] != json!(m.versao) {
        return Err(Erro::VersaoAntiga);
    }
    let fora = fora.ok_or_else(sem)?;
    if m.faz == "devolve" {
        return devolve(&casa, &q, id, &m).await;
    }
    let viva = a["situacao"] != "cancelada";
    // O que fala com o fornecedor vai antes, sem segurar o banco. Repetir não cobra nem muda duas vezes.
    let mut d = json!({ "faz": m.faz });
    match m.faz.as_str() {
        "conferir" => {}
        "leitura" => {
            if a["pode_leitura"] != true {
                return Err(Erro::conflito(
                    "cedo_demais",
                    format!(
                        "Só depois de {DIAS_PARA_LEITURA} dias sem pagar, e se ainda não estiver marcado."
                    ),
                ));
            }
            d["aviso"] = medido(m.aviso.as_deref().unwrap_or_default(), 3, 300, "Aviso")?.into();
        }
        "mantem" if a["aumento"].is_null() => {
            return Err(Erro::conflito("nada_marcado", "Não há aumento marcado para esta clínica."));
        }
        "visto" if a["olhar"].is_null() => {
            return Err(Erro::conflito("nada_marcado", "Não há nada a conferir nesta clínica."));
        }
        "mantem" | "visto" => {}
        "desiste" => {
            if a["leitura_em"].is_null() {
                return Err(Erro::conflito("nada_marcado", "Não há dia marcado para esta clínica."));
            }
        }
        "valor" | "cancela" => {
            if !viva {
                return Err(sem());
            }
            let desligada = || Erro::conflito("cobranca_desligada", "A cobrança está desligada no painel.");
            let c = conta(&casa).await?.ok_or_else(desligada)?;
            // O preço de lá é o da troca, e aqui ainda não se sabe se ela valeu.
            let espera: bool = sqlx::query_scalar(
                "select exists (select from assinatura_mudancas where clinica_id = $1 and situacao = 'aberta')",
            )
            .bind(id)
            .fetch_one(&casa.banco)
            .await?;
            if m.faz == "valor" && espera {
                return Err(Erro::conflito(
                    "troca_marcada",
                    "A clínica está mudando de plano agora. Espere o pagamento responder.",
                ));
            }
            if m.faz == "cancela" {
                stripe::cancela(&casa.app, &c, &fora).await.map_err(nao_deu)?;
            } else {
                let para = a["valor_contrato"].as_i64().filter(|v| *v > 0).ok_or_else(|| {
                    Erro::conflito(
                        "valor_zero",
                        "O contrato está sem valor. Para não cobrar, pare a assinatura.",
                    )
                })?;
                if let Some(v) = sobe(&casa, &q, &a, id, para).await? {
                    return Ok(Json(v));
                }
                d["de"] = a["valor"].clone();
                d["para"] = para.into();
                stripe::muda_valor(&casa.app, &c, &fora, para).await.map_err(nao_deu)?;
            }
        }
        _ => return Err(Erro::invalido("pedido_invalido", "Escolha o que fazer com a assinatura.")),
    }
    if m.faz != "conferir" {
        let mut tx = casa.tx().await?;
        // Sempre de madrugada, na hora da clínica, e nunca na que já começou: ninguém para no meio de uma consulta. O que o
        // fornecedor já fez fica anotado, mesmo que a volta de sempre tenha mudado a versão enquanto ele respondia.
        let versao: Option<i32> = sqlx::query_scalar(
            "update assinaturas a set valor = coalesce($4, a.valor), plano_id = case when $3 = 'valor' then k.plano_id else a.plano_id end, versao = a.versao + 1, \
               proxima_em = case when $3 in ('valor', 'cancela') then now() else a.proxima_em end, \
               volta_para = case when $3 <> 'valor' then a.volta_para when k.desconto_ate >= coalesce(a.cobra_em, $7) then $4 + k.desconto end, \
               volta_em = case when $3 <> 'valor' then a.volta_em when k.desconto_ate >= coalesce(a.cobra_em, $7) then k.desconto_ate end, \
               leitura_aviso = case $3 when 'leitura' then $5 when 'desiste' then null else a.leitura_aviso end, \
               leitura_em = case $3 when 'leitura' then ((now() at time zone c.fuso)::date + 1 + time '03:00') at time zone c.fuso \
                 when 'desiste' then null else a.leitura_em end \
             from clinicas c join contratos k on k.clinica_id = c.id where c.id = a.clinica_id and a.clinica_id = $1 and a.fora = $6 \
               and (a.versao = $2 or $3 in ('valor', 'cancela')) returning a.versao",
        )
        .bind(id)
        .bind(m.versao)
        .bind(&m.faz)
        .bind(d["para"].as_i64())
        .bind(d["aviso"].as_str())
        .bind(&fora)
        .bind(hoje())
        .fetch_optional(&mut *tx)
        .await?;
        let versao = versao.ok_or(Erro::VersaoAntiga)?;
        if matches!(m.faz.as_str(), "valor" | "cancela" | "mantem") {
            aumento::larga(&mut tx, id).await?;
        }
        if m.faz == "visto" {
            sqlx::query("update assinaturas set olhar_visto = true where clinica_id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            d["olhar"] = a["olhar"].clone();
        }
        if m.faz == "leitura" {
            let em = sqlx::query_scalar("select leitura_em from assinaturas where clinica_id = $1")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
            avisa::vai_para_leitura(&mut tx, id, em, versao).await?;
        } else if m.faz == "desiste" {
            avisa::nao_vai_mais(&mut tx, id).await?;
        }
        historia(&mut tx, &q, "mexeu_assinatura", id, d).await?;
        nucleo::eventos::publica(&mut tx, id, "cache", id, versao).await?;
        tx.commit().await?;
        casa.app.esquece(id).await;
    }
    if matches!(m.faz.as_str(), "conferir" | "valor" | "cancela") {
        trabalha::pergunta(&casa, id).await?;
    }
    Ok(Json(uma(&casa, id).await?))
}

async fn uma(casa: &Casa, id: Uuid) -> Resposta<Value> {
    let mut tx = casa.tx().await?;
    let v = le(&mut tx, Some(id)).await?.pop().ok_or(Erro::NaoEncontrado)?.0;
    tx.commit().await?;
    Ok(v)
}

/// O novo é mais do que a próxima cobrança promete? Então ninguém cobra agora: marca o aumento e avisa. Nulo é para mudar
/// na hora.
async fn sobe(casa: &Casa, q: &Quem, a: &Value, id: Uuid, para: i64) -> Resposta<Option<Value>> {
    let mut tx = casa.tx().await?;
    let (promete, cheio, novo): (i64, i64, i64) = sqlx::query_as(
        "select case when a.volta_em < coalesce(a.cobra_em, $2) then a.volta_para else a.valor end, coalesce(a.volta_para, a.valor), \
           coalesce(k.valor, p.preco) + k.a_mais_valor \
         from assinaturas a join contratos k on k.clinica_id = a.clinica_id join planos p on p.id = k.plano_id where a.clinica_id = $1 for update of a",
    )
    .bind(id)
    .bind(hoje())
    .fetch_one(&mut *tx)
    .await?;
    if para <= promete {
        return Ok(None);
    }
    if a["aumento"]["para"] == json!(novo) {
        return Err(Erro::conflito(
            "ja_avisado",
            "Este aumento já foi avisado. Ele vale sozinho no dia marcado.",
        ));
    }
    // Desconto tirado antes da hora também é preço que sobe.
    let d = aumento::marca(&mut tx, id, if novo > cheio { cheio } else { promete }, novo, q.id).await?;
    historia(&mut tx, q, "marcou_aumento", id, d).await?;
    tx.commit().await?;
    Ok(Some(uma(casa, id).await?))
}

/// Devolve e para de cobrar, num pedido só: fica anotado, e a conversa com o fornecedor cancela antes e devolve depois. Caiu
/// no meio, a volta de sempre termina.
async fn devolve(casa: &Casa, q: &Quem, id: Uuid, m: &Mexe) -> Resposta<Json<Value>> {
    let motivo = medido(m.motivo.as_deref().unwrap_or_default(), 3, 300, "Motivo")?;
    if conta(casa).await?.is_none() {
        return Err(Erro::conflito("cobranca_desligada", "A cobrança está desligada no painel."));
    }
    let mut tx = casa.tx().await?;
    let passou = fator::confere(casa, &mut tx, q.id, m.codigo.as_deref().unwrap_or_default()).await?;
    tx.commit().await?;
    passou?;
    let mut tx = casa.tx().await?;
    let valores = devolve::anota(&mut tx, id, &m.faturas, &motivo, q.id).await?;
    if valores.is_empty() {
        return Err(Erro::conflito(
            "nada_a_devolver",
            "Escolha uma mensalidade paga que ainda não foi devolvida.",
        ));
    }
    let mut d = devolve::valores(&valores);
    d["faz"] = "devolve".into();
    d["motivo"] = motivo.into();
    historia(&mut tx, q, "mexeu_assinatura", id, d).await?;
    aumento::larga(&mut tx, id).await?;
    sqlx::query("update assinaturas set proxima_em = now(), versao = versao + 1 where clinica_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    trabalha::pergunta(casa, id).await?;
    Ok(Json(uma(casa, id).await?))
}
