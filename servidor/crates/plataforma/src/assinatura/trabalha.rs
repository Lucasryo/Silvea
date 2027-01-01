//! Pergunta ao fornecedor como cada assinatura está. É daqui que a Silvea sabe quem pagou: o aviso e a volta do
//! navegador só apressam a pergunta, e sem nenhum dos dois o pagamento é visto do mesmo jeito.
//!
//! Nada fica preso enquanto a rede não responde: lê o que precisa, fecha, pergunta, e só então abre a transação.

use std::time::{Duration, Instant};

use nucleo::{App, Resposta};
use serde_json::json;
use sqlx::FromRow;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::{
    Conta, anota,
    aplica::aplica,
    aumento, conta, devolve,
    fornecedor::{ComoFicou, Falha, Foto},
    stripe,
};
use crate::{Casa, clinicas::historia_de, recursos::hoje};

const PAUSA: Duration = Duration::from_secs(3);
/// Uma clínica por inteiro. Quatro cabem nos três minutos que a fila dá a quem pegou.
const CONVERSA: Duration = Duration::from_secs(40);
const JUNTOS: i32 = 4;

/// O que se sabe antes de perguntar. A hora é a do banco, e a vez diz se alguém pediu de novo no meio.
#[derive(FromRow)]
struct Antes {
    agora: OffsetDateTime,
    vez: OffsetDateTime,
    fora: Option<String>,
    tentativa: Option<Uuid>,
    pagina: Option<String>,
}

/// O que não deu certo numa conversa: lá fora, ou aqui dentro.
pub enum Deu {
    La(Falha),
    Aqui(nucleo::Erro),
}
impl From<Falha> for Deu {
    fn from(f: Falha) -> Self {
        Self::La(f)
    }
}
impl From<nucleo::Erro> for Deu {
    fn from(e: nucleo::Erro) -> Self {
        Self::Aqui(e)
    }
}
impl From<sqlx::Error> for Deu {
    fn from(e: sqlx::Error) -> Self {
        Self::Aqui(e.into())
    }
}

/// A página terminou, venceu ou continua aberta? Terminou, já deixa tudo como o fornecedor conta.
pub async fn ve_pagina(
    casa: &Casa,
    c: &Conta,
    clinica: Uuid,
    tentativa: Uuid,
    como: ComoFicou,
) -> Result<bool, Deu> {
    match como {
        ComoFicou::Aberta => {}
        ComoFicou::Venceu => venceu(casa, tentativa).await?,
        ComoFicou::Assinou(fora) => {
            let agora = sqlx::query_scalar("select clock_timestamp()").fetch_one(&casa.banco).await?;
            let foto = stripe::assinatura(&casa.app, c, &fora).await?;
            aplica(casa, clinica, &foto, Some(tentativa), agora).await?;
            // Quem pagou com a clínica já encerrada não pode esperar a volta de amanhã.
            devolve::cuida(casa, c, clinica, &foto).await?;
            return Ok(true);
        }
    }
    Ok(false)
}

/// A clínica vai ser encerrada: a página de pagamento aberta morre lá fora antes, para ninguém pagar por uma clínica
/// fechada. Se ela acabou de ser paga, a assinatura entra, e quem encerra fica sabendo. Cobrança desligada não tem página.
pub async fn fecha_a_pagina(casa: &Casa, clinica: Uuid) -> Resposta<()> {
    let t: Option<(Uuid, Option<String>)> = sqlx::query_as(
        "select id, fora from assinatura_tentativas where clinica_id = $1 and situacao = 'aberta'",
    )
    .bind(clinica)
    .fetch_optional(&casa.banco)
    .await?;
    let Some((id, fora)) = t else { return Ok(()) };
    let (Some(c), Some(fora)) = (conta(casa).await?, fora) else { return venceu(casa, id).await };
    let fecha = async {
        let como = match stripe::fecha_pagina(&casa.app, &c, &fora).await {
            Ok(ComoFicou::Aberta) => {
                return Err(Falha { porque: "a página não fechou".into(), de_vez: false }.into());
            }
            Err(f) if f.nao_tem() => ComoFicou::Venceu,
            r => r?,
        };
        ve_pagina(casa, &c, clinica, id, como).await
    };
    match tokio::time::timeout(super::rotas::PRAZO, fecha).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(Deu::Aqui(e))) => Err(e),
        Ok(Err(Deu::La(_))) | Err(_) => Err(nucleo::Erro::conflito(
            "pagina_aberta",
            "Há uma página de pagamento aberta, e o Stripe não respondeu para fechá-la. Tente de novo em instantes.",
        )),
    }
}

pub async fn venceu(casa: &Casa, tentativa: Uuid) -> Resposta<()> {
    sqlx::query("update assinatura_tentativas set situacao = 'venceu' where id = $1 and situacao = 'aberta'")
        .bind(tentativa)
        .execute(&casa.banco)
        .await?;
    Ok(())
}

async fn conversa(casa: &Casa, c: &Conta, clinica: Uuid, a: &Antes) -> Result<(), Deu> {
    if let (Some(t), Some(p)) = (a.tentativa, &a.pagina) {
        let como = stripe::pagina(&casa.app, c, p).await?;
        if ve_pagina(casa, c, clinica, t, como).await? {
            return Ok(());
        }
    }
    leva_o_email(casa, c, clinica).await?;
    if let Some(fora) = &a.fora {
        let foto = stripe::assinatura(&casa.app, c, fora).await?;
        aplica(casa, clinica, &foto, None, a.agora).await?;
        depois(casa, c, clinica, &foto).await?;
    }
    Ok(())
}

/// Com a foto já aplicada: o que volta, o que para e o preço que muda.
async fn depois(casa: &Casa, c: &Conta, clinica: Uuid, foto: &Foto) -> Result<(), Deu> {
    devolve::cuida(casa, c, clinica, foto).await?;
    volta_ao_cheio(casa, c, clinica).await?;
    aumento::no_cartao(casa, c, clinica).await
}

/// O e-mail da compra foi corrigido: os recibos passam a ir para ele.
async fn leva_o_email(casa: &Casa, c: &Conta, clinica: Uuid) -> Result<(), Deu> {
    let l: Option<(String, String)> = sqlx::query_as(
        "select a.cliente, q.email from assinaturas a, quem_comprou(a.clinica_id) q where a.clinica_id = $1 and a.email_a_levar",
    )
    .bind(clinica)
    .fetch_optional(&casa.banco)
    .await?;
    let Some((cliente, email)) = l else { return Ok(()) };
    match stripe::muda_email(&casa.app, c, &cliente, &email).await {
        // O cliente não existe na conta de agora: o próximo nasce com o e-mail certo.
        Err(f) if !f.nao_tem() => return Err(f.into()),
        _ => {}
    }
    sqlx::query("update assinaturas set email_a_levar = false where clinica_id = $1")
        .bind(clinica)
        .execute(&casa.banco)
        .await?;
    Ok(())
}

#[derive(FromRow)]
struct Acaba {
    fora: String,
    valor: i64,
    para: i64,
    em: Date,
    /// Alguém da Silvea esticou o desconto: até quando.
    esticou: Option<Date>,
}

/// O desconto não alcança a próxima cobrança: ela já sai cheia, no valor que a clínica leu quando assinou. Se alguém da
/// Silvea esticou o mesmo desconto no contrato, só o dia muda. Com uma troca de plano esperando resposta, o preço é o dela: fica
/// para a próxima vez.
async fn volta_ao_cheio(casa: &Casa, c: &Conta, clinica: Uuid) -> Result<(), Deu> {
    let a: Option<Acaba> = sqlx::query_as(
        "select a.fora, a.valor, a.volta_para as para, a.volta_em as em, \
           case when k.desconto_ate >= x.cobra and k.plano_id = a.plano_id and a.volta_para - k.desconto = a.valor then k.desconto_ate end as esticou \
         from assinaturas a join contratos k on k.clinica_id = a.clinica_id, \
           lateral (select case when a.situacao = 'atrasada' then $2 else coalesce(a.cobra_em, $2) end as cobra) x \
         where a.clinica_id = $1 and a.situacao in ('marcada', 'ativa', 'atrasada') and a.cancela_em is null and a.volta_em < x.cobra \
           and not exists (select from assinatura_mudancas m where m.clinica_id = a.clinica_id and m.situacao = 'aberta')",
    )
    .bind(clinica)
    .bind(hoje())
    .fetch_optional(&casa.banco)
    .await?;
    let Some(a) = a else { return Ok(()) };
    if a.esticou.is_none() {
        stripe::muda_valor(&casa.app, c, &a.fora, a.para).await?;
    }
    let mut tx = casa.tx().await?;
    let foi = sqlx::query(
        "update assinaturas set valor = case when $4::date is null then volta_para else valor end, \
           volta_para = case when $4::date is null then null else volta_para end, volta_em = $4, versao = versao + 1 \
         where clinica_id = $1 and fora = $2 and volta_em = $3",
    )
    .bind(clinica)
    .bind(&a.fora)
    .bind(a.em)
    .bind(a.esticou)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if foi == 1 && a.esticou.is_none() {
        let d = json!({ "de": a.valor, "para": a.para, "ate": a.em.to_string() });
        historia_de(&mut tx, None, "acabou_desconto", clinica, d, None, None).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Pergunta, aplica e marca a próxima vez. Fornecedor fora do ar não é erro: conta em `falhas` e tenta mais tarde.
async fn uma(casa: &Casa, c: &Conta, clinica: Uuid) -> Resposta<()> {
    // Página que nunca chegou a existir: o servidor caiu no meio e ninguém voltou a pedir.
    sqlx::query(
        "update assinatura_tentativas set situacao = 'venceu' \
         where clinica_id = $1 and situacao = 'aberta' and fora is null and expira_em < now()",
    )
    .bind(clinica)
    .execute(&casa.banco)
    .await?;
    let a: Option<Antes> = sqlx::query_as(
        "select clock_timestamp() as agora, a.proxima_em as vez, a.fora, t.id as tentativa, t.fora as pagina \
         from assinaturas a left join assinatura_tentativas t on t.clinica_id = a.clinica_id and t.situacao = 'aberta' \
         where a.clinica_id = $1",
    )
    .bind(clinica)
    .fetch_optional(&casa.banco)
    .await?;
    let Some(a) = a else { return Ok(()) };
    let r = tokio::time::timeout(CONVERSA, conversa(casa, c, clinica, &a)).await;
    let falha = match r {
        Ok(Ok(())) => None,
        Ok(Err(Deu::La(f))) => Some(f.porque),
        Ok(Err(Deu::Aqui(e))) => {
            // O que falhou aqui também espera mais a cada vez: sem isso, uma clínica torta ocupa a fila inteira.
            marca(casa, clinica, a.vez, Some("o defeito é nosso, em Erros")).await?;
            return Err(e);
        }
        Err(_) => Some("quem cobra não respondeu a tempo".into()),
    };
    if let Some(porque) = &falha {
        tracing::warn!(%clinica, %porque, "quem cobra não respondeu direito");
    }
    marca(casa, clinica, a.vez, falha.as_deref()).await?;
    anota(casa, falha.as_deref()).await
}

/// Quando perguntar de novo. Se um aviso chegou enquanto se perguntava, a vez dele fica: a resposta pode ser velha.
async fn marca(casa: &Casa, clinica: Uuid, vez: OffsetDateTime, porque: Option<&str>) -> Resposta<()> {
    if porque.is_some() {
        sqlx::query(
            "update assinaturas set falhas = least(falhas + 1, 1000), falhou_porque = left($3, 200), \
               proxima_em = case when proxima_em = $2 \
                 then now() + least(interval '1 hour', interval '30 seconds' * power(2, least(falhas, 8))) else proxima_em end \
             where clinica_id = $1",
        )
    } else {
        // Dia de cobrar também é de hora em hora. Sem nada a perguntar, a próxima vez fica longe: quem abre a página
        // de pagamento é que chama.
        sqlx::query(
            "update assinaturas a set falhas = 0, falhou_porque = $3, proxima_em = case when a.proxima_em <> $2 then a.proxima_em else least( \
               coalesce((select now() + case when t.criada_em > now() - interval '1 hour' then interval '20 seconds' \
                                             else interval '10 minutes' end \
                 from assinatura_tentativas t where t.clinica_id = a.clinica_id and t.situacao = 'aberta'), 'infinity'), \
               now() + case when a.fora is null then interval '100 years' \
                 when exists (select from assinatura_mudancas m where m.clinica_id = a.clinica_id and m.situacao = 'aberta') then interval '1 minute' \
                 when a.situacao in ('espera', 'atrasada') \
                   or a.cobra_em <= (now() at time zone 'America/Sao_Paulo')::date then interval '1 hour' \
                 when a.situacao in ('marcada', 'ativa') then interval '12 hours' \
                 when a.cancela_em >= (now() at time zone 'America/Sao_Paulo')::date - 30 then interval '1 day' \
                 else interval '100 years' end, \
               coalesce(a.leitura_em, 'infinity')) end \
             where a.clinica_id = $1",
        )
    }
    .bind(clinica)
    .bind(vez)
    .bind(porque)
    .execute(&casa.banco)
    .await?;
    Ok(())
}

/// Pergunta agora, sem esperar a vez. Cobrança desligada ou fornecedor fora do ar não são erro.
pub async fn pergunta(casa: &Casa, clinica: Uuid) -> Resposta<()> {
    match conta(casa).await? {
        Some(c) => uma(casa, &c, clinica).await,
        None => Ok(()),
    }
}

/// Uma volta: quem está na vez, uma clínica depois da outra. Devolve quantas pegou.
async fn volta(casa: &Casa) -> Resposta<usize> {
    sqlx::query("delete from assinatura_avisos where chegou_em < now() - interval '30 days'")
        .execute(&casa.banco)
        .await?;
    let Some(c) = conta(casa).await? else { return Ok(0) };
    // Quem pega leva três minutos: caiu no meio, outro pega depois disso. O dia de ficar só para leitura também chama,
    // mesmo a assinatura que terminou faz tempo e que ninguém mais pergunta.
    let vez: Vec<Uuid> = sqlx::query_scalar(
        "update assinaturas a set proxima_em = now() + interval '3 minutes' from \
           (select clinica_id from assinaturas where proxima_em <= now() \
              or (leitura_em <= now() and falhas = 0 and proxima_em > now() + interval '3 minutes') order by proxima_em limit $1 for update skip locked) v \
         where a.clinica_id = v.clinica_id returning a.clinica_id",
    )
    .bind(JUNTOS)
    .fetch_all(&casa.banco)
    .await?;
    for v in &vez {
        // Uma clínica com problema não atrasa as outras.
        if let Err(e) = uma(casa, &c, *v).await {
            tracing::error!(clinica = %v, erro = %e, "a assinatura não foi conferida");
        }
    }
    Ok(vez.len())
}

/// O que não depende de quem cobra, uma vez por hora: o endereço de quem nunca pagou, o aumento de quem paga por fora e o
/// pedido de aviso que passou de um ano.
async fn de_hora_em_hora(casa: &Casa) -> Resposta<()> {
    aumento::sem_cartao(casa).await?;
    let mut tx = casa.tx().await?;
    let soltos: Vec<(Uuid, String)> =
        sqlx::query_as("select clinica, slug from solta_enderecos()").fetch_all(&mut *tx).await?;
    for (clinica, slug) in &soltos {
        historia_de(&mut tx, None, "soltou_endereco", *clinica, json!({ "slug": slug }), None, None).await?;
        nucleo::eventos::publica(&mut tx, *clinica, "cache", *clinica, 0).await?;
    }
    sqlx::query("delete from abertura_interesses where em < now() - interval '1 year'")
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    for (clinica, _) in &soltos {
        casa.app.esquece(*clinica).await;
    }
    Ok(())
}

/// Corre enquanto o servidor viver.
pub async fn cobra_sempre(casa: &Casa) {
    let mut da_hora: Option<Instant> = None;
    loop {
        if da_hora.is_none_or(|t| t.elapsed() > Duration::from_secs(3600)) {
            da_hora = Some(Instant::now());
            if let Err(e) = de_hora_em_hora(casa).await {
                tracing::warn!(erro = %e, "os prazos da venda não andaram");
            }
        }
        let t = Instant::now();
        let r = volta(casa).await;
        nucleo::diario::rodou("Conferir as assinaturas", 60, r.is_ok(), t.elapsed());
        match r {
            // Pegou o que cabia: pode haver mais.
            Ok(n) if n == usize::try_from(JUNTOS).unwrap_or(0) => continue,
            Ok(_) => {}
            Err(e) => tracing::warn!(erro = %e, "a cobrança não andou"),
        }
        tokio::time::sleep(PAUSA).await;
    }
}

/// Uma volta, já. Para os testes não esperarem o relógio.
#[doc(hidden)]
pub async fn cobra_ja(app: &App) -> Resposta<usize> {
    de_hora_em_hora(&Casa::nova(app)).await?;
    volta(&Casa::nova(app)).await
}
