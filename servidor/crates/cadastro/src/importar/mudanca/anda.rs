//! Quem leva a mudança de ponta a ponta, em lotes curtos. Cada lote é uma transação: se o servidor cair, o que entrou está
//! marcado e o próximo continua dali. Entre um lote e outro os pedidos comuns passam na frente.

use std::{sync::Arc, time::Duration};

use nucleo::{App, Resposta, banco::Tx, clinica::Clinica, eventos::publica};
use serde_json::Value;
use uuid::Uuid;

use super::{super::entende::Achada, confere, entra, prova, recebe, tipos};

const RESPIRO: Duration = Duration::from_millis(10);
const SINAL: Duration = Duration::from_secs(5);
const LOTE_DESFAZ: i32 = 250;

#[derive(sqlx::FromRow)]
pub struct Mudanca {
    pub id: Uuid,
    pub fonte: String,
    pub situacao: String,
    pub nomes: Value,
    /// Quem começou ou, depois de confirmada, quem confirmou.
    #[sqlx(rename = "criada_por")]
    pub quem: Uuid,
}

#[derive(sqlx::FromRow)]
pub struct Parte {
    pub id: Uuid,
    pub tipo: String,
    pub arquivo: String,
    pub situacao: String,
    #[sqlx(json)]
    pub colunas: Vec<Achada>,
    pub passou: i32,
    pub total: i32,
}

pub fn comeca(app: App, clinica: Arc<Clinica>, id: Uuid) {
    tokio::spawn(async move {
        let mut falhas = 0;
        loop {
            match Box::pin(passo(&app, &clinica, id)).await {
                Ok(true) => falhas = 0,
                Ok(false) => return,
                Err(e) if falhas < 5 => {
                    falhas += 1;
                    tracing::warn!(mudanca = %id, regra = e.regra(), erro = %e, "lote da mudança falhou, tentando de novo");
                    tokio::time::sleep(Duration::from_millis(300 * falhas)).await;
                }
                Err(_) => {
                    // Quem abrir a mudança põe para andar de novo.
                    tracing::error!(mudanca = %id, "a mudança parou");
                    return;
                }
            }
            tokio::time::sleep(RESPIRO).await;
        }
    });
}

/// Dá sinal enquanto um arquivo grande está sendo lido, para nenhum outro servidor achar que este caiu.
async fn com_sinal<T>(
    app: &App,
    clinica: Uuid,
    id: Uuid,
    faz: impl Future<Output = Resposta<T>>,
) -> Resposta<T> {
    let bate = async {
        loop {
            tokio::time::sleep(SINAL).await;
            if let Ok(mut tx) = app.tx_da_clinica(clinica).await
                && recebe::vivo(&mut tx, id).await.is_ok()
            {
                let _ = tx.commit().await;
            }
        }
    };
    tokio::select! { r = faz => r, () = bate => Err(nucleo::Erro::Cheio) }
}

async fn passo(app: &App, c: &Arc<Clinica>, id: Uuid) -> Resposta<bool> {
    let mut tx = app.tx_da_clinica(c.id).await?;
    // Se outro servidor está neste lote agora, ele cuida.
    let m: Option<Mudanca> = sqlx::query_as(
        "select id, fonte, situacao, nomes, criada_por from mudancas where id = $1 for update skip locked",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(m) = m else { return Ok(false) };
    match m.situacao.as_str() {
        "lendo" => {
            let a: Option<(Uuid, String, i64, bool)> = sqlx::query_as(
                "select id, caminho, tamanho, de_id is not null from mudanca_arquivos where mudanca_id = $1 and situacao = 'chegando' \
                 order by ordem, id limit 1",
            )
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some((arquivo, caminho, tamanho, dentro)) = a {
                recebe::vivo(&mut tx, id).await?;
                tx.commit().await?;
                let a = recebe::Arquivo { id: arquivo, caminho, tamanho, dentro };
                Box::pin(com_sinal(app, c.id, id, recebe::arquivo(app, c, id, m.quem, &a))).await?;
                return Ok(true);
            }
            vira(&mut tx, id, "conferindo").await?;
        }
        "conferindo" => {
            let Some(p) = proxima(&mut tx, id, &["conferindo", "lida"], false).await? else {
                vira(&mut tx, id, "conferida").await?;
                tx.commit().await?;
                return Ok(false);
            };
            if p.situacao == "lida" {
                abre(&mut tx, p.id, "conferindo").await?;
            }
            let feitas = confere::lote(&mut tx, c, &m, &p).await?;
            if feitas == 0 {
                confere::fecha(&mut tx, &p).await?;
                sqlx::query("update importacoes set situacao = 'conferida', andou = total, passou = 0, versao = versao + 1 where id = $1")
                    .bind(p.id)
                    .execute(&mut *tx)
                    .await?;
            }
            andou(&mut tx, id, p.id, feitas).await?;
        }
        "entrando" => {
            let Some(p) = proxima(&mut tx, id, &["entrando", "conferida"], false).await? else {
                vira(&mut tx, id, "provando").await?;
                tx.commit().await?;
                return Ok(true);
            };
            if p.situacao == "conferida" {
                abre(&mut tx, p.id, "entrando").await?;
            }
            let feitas = if p.tipo == "arquivos" {
                recebe::vivo(&mut tx, id).await?;
                tx.commit().await?;
                let k = com_sinal(app, c.id, id, super::midias::lote(app, c, &m, &p)).await?;
                tx = app.tx_da_clinica(c.id).await?;
                k
            } else {
                // O banco guarda na conexão o plano com que confere cada chave estrangeira. Na primeira mudança de uma
                // instalação ele nasce com as tabelas quase vazias, e cada lote sairia mais lento que o outro.
                sqlx::raw_sql("discard plans").execute(&mut *tx).await?;
                entra::lote(&mut tx, c, &m, &p).await?
            };
            if feitas == 0 {
                sqlx::query("update importacoes set situacao = 'pronta', passou = 0, versao = versao + 1 where id = $1")
                    .bind(p.id)
                    .execute(&mut *tx)
                    .await?;
                avisa(&mut tx, c.id, &p).await?;
            }
            andou(&mut tx, id, p.id, feitas).await?;
        }
        "provando" => {
            let Some(p) = sqlx::query_as::<_, Parte>(sqlx::AssertSqlSafe(format!(
                "{PARTE} where mudanca_id = $1 and situacao = 'pronta' and not prova ? 'fechada' order by ordem, id limit 1"
            )))
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            else {
                // Tudo no lugar: os arquivos que chegaram e as pistas de quem é quem não servem mais.
                sqlx::raw_sql("set local statement_timeout = '60s'").execute(&mut *tx).await?;
                sqlx::query("delete from mudanca_pedacos where arquivo_id in (select id from mudanca_arquivos where mudanca_id = $1)")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("delete from mudanca_pessoas where mudanca_id = $1").bind(id).execute(&mut *tx).await?;
                vira(&mut tx, id, "pronta").await?;
                sqlx::query("update mudancas set pronta_em = now() where id = $1").bind(id).execute(&mut *tx).await?;
                tx.commit().await?;
                return Ok(false);
            };
            prova::lote(&mut tx, &p).await?;
            recebe::vivo(&mut tx, id).await?;
        }
        "desfazendo" => {
            let Some(p) = proxima(&mut tx, id, &["desfazendo", "pronta"], true).await? else {
                vira(&mut tx, id, "desfeita").await?;
                sqlx::query("update mudancas set desfeita_em = now() where id = $1")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                return Ok(false);
            };
            if p.situacao == "pronta" {
                abre(&mut tx, p.id, "desfazendo").await?;
            }
            sqlx::raw_sql("set local statement_timeout = '30s'").execute(&mut *tx).await?;
            let n: i32 = sqlx::query_scalar("select tira_importados($1, $2)")
                .bind(p.id)
                .bind(LOTE_DESFAZ)
                .fetch_one(&mut *tx)
                .await?;
            if n == 0 {
                sqlx::query("update importacoes set situacao = 'desfeita', versao = versao + 1, desfeita_em = now() where id = $1")
                    .bind(p.id)
                    .execute(&mut *tx)
                    .await?;
                avisa(&mut tx, c.id, &p).await?;
            }
            andou(&mut tx, id, p.id, i64::from(n)).await?;
        }
        _ => return Ok(false),
    }
    tx.commit().await?;
    Ok(true)
}

pub const PARTE: &str = "select id, tipo, arquivo, situacao, colunas, passou, total from importacoes";

async fn proxima(tx: &mut Tx, id: Uuid, em: &[&str], do_fim: bool) -> Resposta<Option<Parte>> {
    let ordem = if do_fim { "order by ordem desc, id desc" } else { "order by ordem, id" };
    // Texto fixo: só a ordem muda.
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PARTE} where mudanca_id = $1 and situacao = any($2) {ordem} limit 1"
    )))
    .bind(id)
    .bind(em)
    .fetch_optional(&mut **tx)
    .await?)
}

/// A lista vai para outro passo e recomeça da primeira linha.
async fn abre(tx: &mut Tx, parte: Uuid, para: &str) -> Resposta<()> {
    sqlx::query("update importacoes set situacao = $2, andou = 0, passou = 0, vivo_em = now() where id = $1")
        .bind(parte)
        .bind(para)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn andou(tx: &mut Tx, id: Uuid, parte: Uuid, n: i64) -> Resposta<()> {
    sqlx::query("update importacoes set andou = andou + $2, vivo_em = now() where id = $1")
        .bind(parte)
        .bind(i32::try_from(n).unwrap_or(0))
        .execute(&mut **tx)
        .await?;
    recebe::vivo(tx, id).await
}

async fn vira(tx: &mut Tx, id: Uuid, para: &str) -> Resposta<()> {
    sqlx::query("update mudancas set situacao = $2, vivo_em = now(), versao = versao + 1 where id = $1")
        .bind(id)
        .bind(para)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Um aviso por lista: as telas abertas buscam de novo uma vez, e não vinte mil.
async fn avisa(tx: &mut Tx, clinica: Uuid, p: &Parte) -> Resposta<()> {
    let o_que = match p.tipo.as_str() {
        "agenda" => "bloqueio",
        "procedimentos" => "procedimento",
        "arquivos" => "anexo",
        "fora" | "indice" => return Ok(()),
        _ => "paciente",
    };
    publica(tx, clinica, o_que, p.id, 0).await
}

/// Põe de volta na fila da conferência o que a pessoa mudou. Quem é quem vem das primeiras listas: mexeu nelas, tudo se
/// confere de novo.
pub async fn confere_de_novo(
    tx: &mut Tx,
    id: Uuid,
    so: Option<&[&str]>,
    parte: Option<Uuid>,
) -> Resposta<()> {
    if so.is_none() && parte.is_none() {
        sqlx::query("delete from mudanca_pessoas where mudanca_id = $1").bind(id).execute(&mut **tx).await?;
        sqlx::query("delete from importacoes where mudanca_id = $1 and folha = 'agenda' and origem is null and tipo = 'pacientes'")
            .bind(id)
            .execute(&mut **tx)
            .await?;
    }
    sqlx::query(
        "update importacoes set situacao = 'lida', andou = 0, passou = 0, prova = jsonb_build_object('sistema', prova->'sistema') \
         where mudanca_id = $1 and situacao in ('lida','conferida','conferindo') and not (origem is null and folha = 'agenda') \
           and ($2::text[] is null or tipo = any($2)) and ($3::uuid is null or id = $3)",
    )
    .bind(id)
    .bind(so)
    .bind(parte)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// O que cada lista tem de cada situação, guardado para a tela não contar duzentas mil linhas a cada olhada.
pub async fn contas(tx: &mut Tx, parte: Uuid) -> Resposta<Value> {
    let c: Value = sqlx::query_scalar(
        "select coalesce(jsonb_object_agg(situacao, n), '{}') || jsonb_build_object('com_aviso', coalesce(sum(a), 0)) \
         from (select situacao, count(*) as n, count(porque) filter (where situacao = 'nova') as a \
               from importacao_linhas where importacao_id = $1 group by situacao) x",
    )
    .bind(parte)
    .fetch_one(&mut **tx)
    .await?;
    Ok(c)
}

pub fn mexe_em_quem(tipo: &str) -> bool {
    tipos::ordem(tipo) <= tipos::ordem("indice") || tipo == "agenda"
}
