//! O caminho de todo pedido à IA: confere o acordo e o teto, anota, pergunta fora do pedido da tela e guarda o que
//! voltou. A pessoa pode fechar a tela que o trabalho não se perde.

use axum::{
    Extension, Json,
    extract::{Query, State},
};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos::publica,
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::{
    ajuda::{self, Ajuda},
    porta::{Falha, Ia, Pergunta},
};

const TETO_PADRAO: i32 = 1000;
const POR_PAGINA: i64 = 50;

pub struct Novo {
    pub id: Uuid,
    pub assunto: &'static str,
    pub atendimento: Option<Uuid>,
    pub saiu: Value,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Pedido {
    id: Uuid,
    assunto: String,
    atendimento_id: Option<Uuid>,
    situacao: String,
    saiu: Value,
    resultado: Option<Value>,
    erro: Option<String>,
    total: i32,
    aceitos: Option<i32>,
    #[serde(with = "rfc3339")]
    criado_em: OffsetDateTime,
    #[serde(with = "rfc3339::option")]
    pronto_em: Option<OffsetDateTime>,
}

/// O servidor pode ter parado no meio: pedido que passou de quatro minutos não volta mais.
macro_rules! situacao {
    () => {
        "case when p.situacao = 'indo' and p.criado_em < now() - interval '4 minutes' then 'falhou' else p.situacao end as situacao, \
         case when p.situacao = 'indo' and p.criado_em < now() - interval '4 minutes' \
              then 'Demorou demais. Tente de novo.' else p.erro end as erro"
    };
}

async fn acha(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Option<Pedido>> {
    Ok(sqlx::query_as(concat!(
        "select id, assunto, atendimento_id, saiu, resultado, total, aceitos, criado_em, pronto_em, ",
        situacao!(),
        " from ia_pedidos p where p.id = $1 and p.usuario_id = $2"
    ))
    .bind(id)
    .bind(s.usuario)
    .fetch_optional(&mut **tx)
    .await?)
}

#[derive(sqlx::FromRow)]
struct Conta {
    aceita: Option<bool>,
    teto: Option<i32>,
    usados: i64,
    sugeridas: i64,
    aceitas: i64,
    custo: i64,
    indo: i64,
    aceito_em: Option<OffsetDateTime>,
    aceito_por: Option<String>,
}

/// `null` até alguém responder. O mês é o da clínica, no fuso dela.
async fn conta(tx: &mut Tx, s: &Sessao) -> Resposta<Conta> {
    Ok(sqlx::query_as(
        "with a as (select * from ia_acordos order by quando desc, id desc limit 1), \
              p as (select count(*) as usados, coalesce(sum(total) filter (where decidido_em is not null), 0)::bigint as sugeridas, \
                      coalesce(sum(aceitos), 0)::bigint as aceitas, coalesce(sum(custo), 0)::bigint as custo, \
                      count(*) filter (where situacao = 'indo' and usuario_id = $1 and criado_em > now() - interval '4 minutes') as indo \
                    from ia_pedidos where criado_em >= date_trunc('month', now() at time zone \
                      (select fuso from clinicas where id = clinica_atual())) at time zone \
                      (select fuso from clinicas where id = clinica_atual())) \
         select a.aceita, a.teto_mes as teto, a.quando as aceito_em, u.nome as aceito_por, p.usados, p.sugeridas, p.aceitas, p.custo, p.indo \
         from p left join a on true left join usuarios u on u.id = a.usuario_id",
    )
    .bind(s.usuario)
    .fetch_one(&mut **tx)
    .await?)
}

/// Anota o pedido e solta a conversa com o fornecedor. `arruma` confere o que voltou e diz quantas linhas são.
///
/// # Errors
/// `ia_fora`, `sem_acordo`, `teto_da_ia` ou `ia_ocupada`.
pub async fn comeca<F>(
    app: &App,
    ia: &Ia,
    s: &Sessao,
    novo: Novo,
    pergunta: Pergunta,
    arruma: F,
) -> Resposta<Pedido>
where
    F: FnOnce(Value) -> Result<(Value, i32), Falha> + Send + 'static,
{
    let Some(cabeca) = ia.cabeca.clone() else {
        return Err(Erro::conflito("ia_fora", "A IA não está ligada neste servidor."));
    };
    let mut tx = app.tx(s).await?;
    // O mesmo pedido de novo, depois de uma queda de rede: não paga duas vezes.
    if let Some(p) = acha(&mut tx, s, novo.id).await? {
        return Ok(p);
    }
    let c = conta(&mut tx, s).await?;
    if c.aceita != Some(true) {
        return Err(Erro::conflito("sem_acordo", "A gerência ainda não ligou a IA para esta clínica."));
    }
    if c.usados >= i64::from(c.teto.unwrap_or(0)) {
        return Err(Erro::conflito("teto_da_ia", "A clínica chegou ao limite de usos deste mês."));
    }
    if c.indo >= 3 {
        return Err(Erro::conflito("ia_ocupada", "Espere terminar o que você já pediu."));
    }
    sqlx::query(
        "insert into ia_pedidos (clinica_id, id, usuario_id, assunto, atendimento_id, saiu) values ($1, $2, $3, $4, $5, $6)",
    )
    .bind(s.clinica.id)
    .bind(novo.id)
    .bind(s.usuario)
    .bind(novo.assunto)
    .bind(novo.atendimento)
    .bind(&novo.saiu)
    .execute(&mut *tx)
    .await?;
    let p = acha(&mut tx, s, novo.id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;

    let (app, ia, clinica, id) = (app.clone(), ia.clone(), s.clinica.id, novo.id);
    tokio::spawn(async move {
        let Ok(_vaga) = ia.vagas.clone().acquire_owned().await else { return };
        let r = cabeca.responde(pergunta).await;
        let gasto = r.as_ref().map(|r| (r.entrada, r.saida, ia.custo(r))).unwrap_or_default();
        let r = r.and_then(|r| arruma(r.valor));
        if let Err(e) = termina(&app, clinica, id, r, gasto).await {
            tracing::error!(erro = %e, "o que a IA respondeu não foi guardado");
        }
    });
    Ok(p)
}

async fn termina(
    app: &App,
    clinica: Uuid,
    id: Uuid,
    r: Result<(Value, i32), Falha>,
    (entrada, saida, custo): (i32, i32, i64),
) -> Resposta<()> {
    let (situacao, resultado, total, erro) = match r {
        Ok((v, n)) => ("pronto", Some(v), n, None),
        Err(f) => ("falhou", None, 0, Some(f.recado())),
    };
    let mut tx = app.tx_da_clinica(clinica).await?;
    sqlx::query(
        "update ia_pedidos set situacao = $2, resultado = $3, total = $4, erro = $5, entrada = $6, saida = $7, \
           custo = $8, pronto_em = now(), versao = versao + 1 where id = $1 and situacao = 'indo'",
    )
    .bind(id)
    .bind(situacao)
    .bind(resultado)
    .bind(total)
    .bind(erro)
    .bind(entrada)
    .bind(saida)
    .bind(custo)
    .execute(&mut *tx)
    .await?;
    publica(&mut tx, clinica, "ia", id, 2).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn le(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Pedido>> {
    let mut tx = app.tx(&s).await?;
    Ok(Json(acha(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?))
}

#[derive(Deserialize)]
pub struct Decisao {
    aceitos: i32,
}

#[derive(Serialize)]
pub struct Decidido {
    #[serde(flatten)]
    pedido: Pedido,
    /// Só quando o que entrou foi para o texto de um atendimento.
    #[serde(flatten)]
    ajuda: Option<Ajuda>,
}

/// Quantas linhas entraram. Desfazer manda de novo, com zero: vale a última. No texto de um atendimento, fica escrito
/// nele na mesma gravação: ou os dois ficam, ou nenhum.
pub async fn decide(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Decisao>,
) -> Resposta<Json<Decidido>> {
    let mut tx = app.tx(&s).await?;
    let p = acha(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    if p.situacao != "pronto" || !(0..=p.total).contains(&e.aceitos) {
        return Err(Erro::invalido("pedido_invalido", "Isto não combina com o que a IA sugeriu."));
    }
    let ajuda = match p.atendimento_id {
        // Só a frase ouvida traz o momento da conversa.
        Some(a) if p.assunto == "organiza" => {
            let frases = p.resultado.as_ref().and_then(|r| r["frases"].as_array());
            let da_conversa = frases.is_some_and(|l| l.iter().any(|f| !f["de"].is_null()));
            Some(ajuda::anota(&mut tx, &s, a, id, da_conversa, e.aceitos).await?)
        }
        _ => None,
    };
    sqlx::query("update ia_pedidos set aceitos = $2, decidido_em = now(), versao = versao + 1 where id = $1")
        .bind(id)
        .bind(e.aceitos)
        .execute(&mut *tx)
        .await?;
    let pedido = acha(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(Json(Decidido { pedido, ajuda }))
}

async fn painel(tx: &mut Tx, ia: &Ia, s: &Sessao) -> Resposta<Json<Value>> {
    let c = conta(tx, s).await?;
    let quando = c.aceito_em.and_then(|q| q.format(&time::format_description::well_known::Rfc3339).ok());
    Ok(Json(json!({
        "cabeca": ia.cabeca.is_some(),
        "ouvido": ia.ouvido.is_some(),
        "acordo": c.aceita.map(|a| json!({ "aceita": a, "por": c.aceito_por, "quando": quando })),
        "usados": c.usados,
        "sugeridas": c.sugeridas,
        "aceitas": c.aceitas,
        "custo": s.exige(Permissao::ConfigurarModulos).is_ok().then_some(c.custo),
        "teto": c.teto.unwrap_or(TETO_PADRAO),
    })))
}

/// O que há ligado aqui. A tela só oferece o que existe.
pub async fn situacao(
    State(app): State<App>,
    Extension(ia): Extension<Ia>,
    Quem(s): Quem,
) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    painel(&mut tx, &ia, &s).await
}

#[derive(Deserialize)]
pub struct Acordo {
    aceita: bool,
    teto: Option<i32>,
    pin: String,
}

/// Ligar manda dado de saúde para fora, então pede PIN. Desligar também: é decisão, não esbarrão.
pub async fn acorda(
    State(app): State<App>,
    Extension(ia): Extension<Ia>,
    Quem(s): Quem,
    Corpo(e): Corpo<Acordo>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let teto = e.teto.unwrap_or(TETO_PADRAO);
    if !(0..=1_000_000).contains(&teto) {
        return Err(Erro::invalido("teto_invalido", "Escolha um limite de usos por mês."));
    }
    app.exige_pin(&s, &e.pin).await?;
    let mut tx = app.tx(&s).await?;
    sqlx::query(
        "insert into ia_acordos (clinica_id, id, usuario_id, aceita, teto_mes) values ($1, $2, $3, $4, $5)",
    )
    .bind(s.clinica.id)
    .bind(novo_id())
    .bind(s.usuario)
    .bind(e.aceita)
    .bind(teto)
    .execute(&mut *tx)
    .await?;
    let acao = if e.aceita { "ligou_ia" } else { "desligou_ia" };
    auditoria::registra(&mut tx, &s, acao, "ia", None, Some(json!({ "teto": teto }))).await?;
    let r = painel(&mut tx, &ia, &s).await?;
    tx.commit().await?;
    Ok(r)
}

#[derive(Deserialize)]
pub struct Filtro {
    cursor: Option<Uuid>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Linha {
    id: Uuid,
    assunto: String,
    quem: String,
    saiu: Value,
    situacao: String,
    erro: Option<String>,
    total: i32,
    aceitos: Option<i32>,
    #[serde(with = "rfc3339")]
    criado_em: OffsetDateTime,
    demorou_ms: Option<i64>,
    custo: i64,
}

/// Tudo que a IA fez, do mais novo para o mais antigo. Sem conteúdo: o texto da consulta é do prontuário.
pub async fn lista(State(app): State<App>, Quem(s): Quem, Query(f): Query<Filtro>) -> Resposta<Json<Value>> {
    let todos = s.exige(Permissao::VerAuditoria).is_ok();
    let mut tx = app.tx(&s).await?;
    let mut l: Vec<Linha> = sqlx::query_as(concat!(
        "select p.id, p.assunto, u.nome as quem, p.saiu, p.total, p.aceitos, p.criado_em, p.custo, \
            (extract(epoch from p.pronto_em - p.criado_em) * 1000)::bigint as demorou_ms, ",
        situacao!(),
        " from ia_pedidos p join usuarios u on u.id = p.usuario_id \
         where ($1 or p.usuario_id = $2) and ($3::uuid is null or (p.criado_em, p.id) < \
            (select x.criado_em, x.id from ia_pedidos x where x.id = $3)) \
         order by p.criado_em desc, p.id desc limit $4"
    ))
    .bind(todos)
    .bind(s.usuario)
    .bind(f.cursor)
    .bind(POR_PAGINA + 1)
    .fetch_all(&mut *tx)
    .await?;
    let mais = l.len() > usize::try_from(POR_PAGINA).unwrap_or(0);
    if mais {
        l.pop();
    }
    let cursor = mais.then(|| l.last().map(|x| x.id)).flatten();
    Ok(Json(json!({ "itens": l, "cursor": cursor })))
}
