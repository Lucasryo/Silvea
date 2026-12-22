//! A fila das notas: pega uma, manda, anota a resposta. Rede nenhuma com transação aberta.
//!
//! Quem pega marca `enviando_em`. Se o programa cair no meio, dois minutos depois outra vez alguém pega, e aí o
//! emissor pergunta antes se a primeira chegou.

use std::time::Duration;

use assinatura::certificados::da_empresa;
use nucleo::{App, Erro, Resposta};
use serde_json::json;
use uuid::Uuid;

use crate::{
    Porta, dps,
    emissor::{Envio, Falha},
    notas::assinada,
    tipos::{Hora, registra},
};

const PAUSA: Duration = Duration::from_secs(30);
/// Menos que os dois minutos em que outra vez alguém pega a mesma nota.
const LIMITE: Duration = Duration::from_secs(90);
/// O motivo, em `recusa_codigo`, de um rascunho que voltou da fila.
pub const SEM_ASSINATURA: &str = "sem_assinatura";

/// Corre enquanto o servidor viver. Sem emissor, não há o que fazer.
pub async fn manda_sempre(app: App, porta: Porta) {
    if !porta.ligado() {
        return;
    }
    loop {
        tokio::time::sleep(PAUSA).await;
        let t = std::time::Instant::now();
        let rodou = |certo| nucleo::diario::rodou("Mandar as notas de serviço", 30, certo, t.elapsed());
        let espera: Vec<(Uuid, Uuid)> =
            match sqlx::query_as("select clinica_id, nota_id from notas_para_enviar()")
                .fetch_all(&app.banco)
                .await
            {
                Ok(l) => l,
                Err(e) => {
                    tracing::warn!(erro = %Erro::from(e), "a fila das notas não abriu");
                    rodou(false);
                    continue;
                }
            };
        for (clinica, nota) in espera {
            if let Err(e) = manda(&app, &porta, clinica, nota).await {
                tracing::warn!(erro = %e, "a nota não andou");
            }
        }
        rodou(true);
    }
}

/// O `Id` está no próprio arquivo.
fn id_da_dps(xml: &str) -> String {
    xml.split_once(" Id=\"")
        .and_then(|(_, r)| r.split_once('"'))
        .map(|(i, _)| i.to_owned())
        .unwrap_or_default()
}

fn corta(t: &str, n: usize) -> String {
    t.chars().take(n).collect()
}

/// Nota que entrou na fila antes do envio ligado pode estar sem assinatura. Quem a pôs na fila já deu o PIN, então ela
/// é assinada na saída. Sem certificado que sirva, volta para a mão com o motivo: `false` é que não há o que mandar.
async fn assina_na_saida(app: &App, clinica: Uuid, id: Uuid) -> Resposta<bool> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    let nota: Option<(i32, String)> = sqlx::query_as(
        "select n.versao, a.xml from notas n join nota_arquivos a on a.nota_id = n.id and a.tipo = 'dps' \
         where n.id = $1 and n.situacao = 'na_fila'",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some((versao, xml)) = nota else { return Ok(false) };
    if dps::assinado(&xml) {
        return Ok(true);
    }
    let certificado = match da_empresa(app, clinica).await {
        Ok(Some(c)) => Ok(c),
        Ok(None) => Err("Falta o certificado A1 da empresa.".to_owned()),
        Err(Erro::Conflito { mensagem, .. }) => Err(mensagem),
        Err(e) => return Err(e),
    };
    let mut tx = app.tx_da_clinica(clinica).await?;
    let certa = match certificado {
        Ok(c) => {
            let (corpo, id_dps) = dps::corpo_da_dps(&xml)
                .ok_or_else(|| Erro::Interno("a declaração guardada não tem corpo".into()))?;
            let certa = dps::fecha("DPS", &corpo, assinada(&corpo, &id_dps, Some(&c))?.as_deref());
            // Se alguém tirou da fila e emitiu de novo no meio, o arquivo já é outro.
            sqlx::query("update nota_arquivos set xml = $2, em = now() where nota_id = $1 and tipo = 'dps' and xml = $3")
                .bind(id)
                .bind(certa)
                .bind(&xml)
                .execute(&mut *tx)
                .await?;
            true
        }
        Err(porque) => {
            let volta: Option<i32> = sqlx::query_scalar(
                "update notas set situacao = 'rascunho', enviando_em = null, recusa_codigo = $3, recusa_texto = $4, \
                     versao = versao + 1 where id = $1 and versao = $2 and situacao = 'na_fila' and not incerta returning versao",
            )
            .bind(id)
            .bind(versao)
            .bind(SEM_ASSINATURA)
            .bind(corta(&format!("A nota não saiu porque não foi assinada. {porque} Depois, emita de novo."), 1000))
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(v) = volta {
                let detalhe = json!({ "porque": porque });
                registra(&mut tx, (clinica, None), "voltou_sem_assinar", ("nota", id, v), detalhe).await?;
            }
            false
        }
    };
    tx.commit().await?;
    Ok(certa)
}

/// Manda uma nota, se ela ainda espera e ninguém está mandando.
///
/// # Errors
/// Quando o banco recusa. Recusa do governo não é erro: fica anotada na nota.
pub async fn manda(app: &App, porta: &Porta, clinica: Uuid, id: Uuid) -> Resposta<()> {
    if !assina_na_saida(app, clinica, id).await? {
        return Ok(());
    }
    let mut tx = app.tx_da_clinica(clinica).await?;
    let pega: Option<(i16, i32, String, bool)> = sqlx::query_as(
        "with v as (select id, incerta from notas where id = $1 for update) \
         update notas n set enviando_em = now(), incerta = true, tentativas = tentativas + 1 from nota_arquivos a, v \
         where n.id = v.id and n.situacao = 'na_fila' and coalesce(n.enviando_em < now() - interval '2 minutes', true) \
           and a.nota_id = n.id and a.tipo = 'dps' returning n.ambiente, n.tentativas, a.xml, v.incerta",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some((ambiente, tentativas, xml, antes)) = pega else { return Ok(()) };
    let envio = Envio { clinica, ambiente, id_dps: id_da_dps(&xml), xml, de_novo: tentativas > 1 };
    let r = tokio::time::timeout(LIMITE, porta.emite(&envio))
        .await
        .unwrap_or_else(|_| Err(Falha::SemResposta("demorou demais".into())));

    let mut tx = app.tx_da_clinica(clinica).await?;
    match r {
        Ok(e) => {
            let (versao, troca): (i32, Option<Uuid>) = sqlx::query_as(
                "update notas set situacao = 'emitida', chave = $2, numero_nfse = $3, emitida_em = $4, enviando_em = null, incerta = false, \
                     recusa_codigo = null, recusa_texto = null, versao = versao + 1 \
                 where id = $1 and situacao = 'na_fila' returning versao, substitui",
            )
            .bind(id)
            .bind(&e.chave)
            .bind(corta(&e.numero, 20))
            .bind(Hora(e.em))
            .fetch_one(&mut *tx)
            .await?;
            guarda(&mut tx, clinica, id, "nfse", &e.xml).await?;
            if let Some(velha) = troca {
                let v: i32 = sqlx::query_scalar(
                    "update notas set situacao = 'substituida', versao = versao + 1 where id = $1 returning versao",
                )
                .bind(velha)
                .fetch_one(&mut *tx)
                .await?;
                // Os pagamentos passam da velha para a nova.
                sqlx::query(
                    "insert into nota_lancamentos (clinica_id, nota_id, lancamento_id, valor) \
                     select clinica_id, $1, lancamento_id, valor from nota_lancamentos where nota_id = $2",
                )
                .bind(id)
                .bind(velha)
                .execute(&mut *tx)
                .await?;
                registra(&mut tx, (clinica, None), "substituiu", ("nota", velha, v), json!({ "por": id }))
                    .await?;
            }
            let detalhe = json!({ "numero": e.numero });
            registra(&mut tx, (clinica, None), "emitiu", ("nota", id, versao), detalhe).await?;
        }
        Err(Falha::Recusada { codigo, texto }) => {
            let versao: i32 = sqlx::query_scalar(
                "update notas set situacao = 'recusada', recusa_codigo = $2, recusa_texto = $3, enviando_em = null, incerta = false, \
                     versao = versao + 1 where id = $1 and situacao = 'na_fila' returning versao",
            )
            .bind(id)
            .bind(corta(&codigo, 20))
            .bind(corta(&texto, 1000))
            .fetch_one(&mut *tx)
            .await?;
            let detalhe = json!({ "codigo": corta(&codigo, 20) });
            registra(&mut tx, (clinica, None), "recusada", ("nota", id, versao), detalhe).await?;
        }
        Err(f @ (Falha::NaoSaiu(_) | Falha::SemResposta(_))) => {
            let incerta = matches!(f, Falha::SemResposta(_));
            tracing::info!(falha = ?f, tentativas, "nota fica para depois");
            // 2, 4, 8 minutos, até uma hora.
            sqlx::query(
                "update notas set enviando_em = null, incerta = $2, \
                     tentar_em = now() + make_interval(mins => least(60, 2 ^ least(tentativas, 6))::int) where id = $1",
            )
            .bind(id)
            // Se antes já ficou a dúvida, só uma resposta tira.
            .bind(incerta || envio.de_novo && antes)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

pub async fn guarda(
    tx: &mut nucleo::banco::Tx,
    clinica: Uuid,
    nota: Uuid,
    tipo: &'static str,
    xml: &str,
) -> Resposta<()> {
    sqlx::query(
        "insert into nota_arquivos (clinica_id, nota_id, tipo, xml) values ($1, $2, $3, $4) \
         on conflict (clinica_id, nota_id, tipo) do update set xml = excluded.xml, em = now()",
    )
    .bind(clinica)
    .bind(nota)
    .bind(tipo)
    .bind(xml)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
