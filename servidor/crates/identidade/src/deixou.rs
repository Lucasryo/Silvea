//! O que a pessoa criou e continuaria de pé sem ela: chaves, IAs ligadas, calendários, avisos para fora e aparelhos.
//! Encerrou o acesso dela, tudo sai junto, menos o que quem encerra disser que fica.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, Sessao, auditoria, banco::Tx, erro::Caminho, sessao::Quem};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Serialize, FromRow)]
pub struct Deixado {
    pub id: Uuid,
    /// `chave`, `ia`, `calendario`, `aviso` ou `aparelho`.
    pub tipo: String,
    pub nome: String,
    #[serde(with = "nucleo::hora")]
    pub criado_em: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub usado_em: Option<OffsetDateTime>,
}

/// O que ainda funciona em nome dela.
pub async fn le(tx: &mut Tx, pessoa: Uuid) -> Resposta<Vec<Deixado>> {
    Ok(sqlx::query_as(
        "select id, case when modo is null then 'chave' else 'ia' end as tipo, nome, criada_em as criado_em, usada_em as usado_em \
           from ligacoes_chaves where coalesce(responsavel, criada_por) = $1 and cortada_em is null and expira_em > now() \
         union all select k.id, 'calendario', coalesce(p.nome, 'Toda a agenda'), k.criado_em, k.lido_em from ligacoes_calendarios k \
           left join profissionais p on p.clinica_id = k.clinica_id and p.id = k.profissional_id where coalesce(k.responsavel, k.criado_por) = $1 \
         union all select id, 'aviso', nome, criado_em, null from ligacoes_avisos where criado_por = $1 and ativo \
         union all select id, 'aparelho', maquina, pareada_em, vista_em from pontes where pareada_por = $1 and cortada_em is null \
         order by 2, 3, 1",
    )
    .bind(pessoa)
    .fetch_all(&mut **tx)
    .await?)
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::GerenciarUsuarios)?;
    let mut tx = app.tx(&s).await?;
    let ha: bool = sqlx::query_scalar("select exists (select from usuarios where id = $1)")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if !ha {
        return Err(Erro::NaoEncontrado);
    }
    let itens = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

/// Corta o que não está em `fica`. O que fica passa a responder por quem encerrou.
pub async fn encerra(tx: &mut Tx, s: &Sessao, pessoa: Uuid, fica: &[Uuid]) -> Resposta<()> {
    let tudo = le(tx, pessoa).await?;
    if !fica.iter().all(|f| tudo.iter().any(|d| d.id == *f)) {
        return Err(Erro::conflito("lista_mudou", "O que esta pessoa criou mudou. Confira a lista de novo."));
    }
    sqlx::query("delete from aparelhos_confiaveis where usuario_id = $1")
        .bind(pessoa)
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "with k as (update ligacoes_chaves set responsavel = $2, versao = versao + 1 where id = any($1)) \
         update ligacoes_calendarios set responsavel = $2, versao = versao + 1 where id = any($1)",
    )
    .bind(fica)
    .bind(s.usuario)
    .execute(&mut **tx)
    .await?;
    for d in tudo.iter().filter(|d| !fica.contains(&d.id)) {
        let (acao, alvo, sql) = match d.tipo.as_str() {
            "chave" | "ia" => (
                "cortou",
                "chave",
                "with p as (update ligacoes_ia_pedidos set situacao = 'vencido', versao = versao + 1 where chave_id = $1 and situacao = 'espera') \
                 update ligacoes_chaves set cortada_em = now(), cortada_por = $2, cortada_motivo = $3, versao = versao + 1 where id = $1",
            ),
            "calendario" => (
                "apagou",
                "calendario",
                "delete from ligacoes_calendarios where id = $1 and $2::uuid is not null and $3::text is not null",
            ),
            "aviso" => (
                "apagou",
                "aviso_fora",
                "delete from ligacoes_avisos where id = $1 and $2::uuid is not null and $3::text is not null",
            ),
            _ => (
                "cortou",
                "ponte",
                "update pontes set cortada_em = now(), cortada_por = $2 where id = $1 and $3::text is not null",
            ),
        };
        sqlx::query(sql).bind(d.id).bind(s.usuario).bind(PORQUE).execute(&mut **tx).await?;
        let detalhe = json!({ "nome": d.nome, "motivo": PORQUE });
        auditoria::registra(tx, s, acao, alvo, Some(d.id), Some(detalhe)).await?;
    }
    Ok(())
}

const PORQUE: &str = "O acesso de quem criou foi encerrado.";
