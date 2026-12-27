//! O que fica no prontuário quando a IA ajudou no texto: de onde ela partiu, quantas linhas a pessoa conferiu e pôs, e
//! se quem foi atendido soube. Encerrou, não muda mais.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos::publica,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Uso {
    pedido_id: Uuid,
    /// `notas`, do que a pessoa escreveu, ou `conversa`, do que foi ouvido.
    de: String,
    linhas: i32,
    #[serde(with = "rfc3339")]
    em: OffsetDateTime,
}

/// Com os nomes que `GET /atendimentos/{id}` usa.
#[derive(Serialize)]
pub struct Ajuda {
    #[serde(rename = "ajuda_ia")]
    usos: Vec<Uso>,
    #[serde(rename = "ajuda_ia_contada_em", with = "rfc3339::option")]
    contada_em: Option<OffsetDateTime>,
}

#[derive(sqlx::FromRow)]
struct Linha {
    aberto: bool,
    versao: i32,
    ajuda_ia: sqlx::types::Json<Vec<Uso>>,
    ajuda_ia_contada_em: Option<OffsetDateTime>,
    /// O sim de quem deixou a consulta ser ouvida: a pergunta já conta que é uma IA.
    disse_sim_em: Option<OffsetDateTime>,
    agora: OffsetDateTime,
}

/// Segura a linha até o fim: encerrar ao mesmo tempo espera, ou chega antes e aqui já é tarde.
async fn segura(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Linha> {
    sqlx::query_as(
        "select a.situacao = 'aberto' as aberto, a.versao, a.ajuda_ia, a.ajuda_ia_contada_em, now() as agora, \
             (select min(g.comecou_em) from gravacoes g where g.atendimento_id = a.id) as disse_sim_em \
         from atendimentos a where a.id = $1 and a.profissional_id = $2 for update of a",
    )
    .bind(id)
    .bind(s.exige_profissional()?)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

/// Não mexe na versão: quem está escrevendo continua salvando sem choque. Quem só olha é avisado.
async fn guarda(tx: &mut Tx, s: &Sessao, id: Uuid, versao: i32, a: &Ajuda) -> Resposta<()> {
    sqlx::query("update atendimentos set ajuda_ia = $2, ajuda_ia_contada_em = $3 where id = $1")
        .bind(id)
        .bind(sqlx::types::Json(&a.usos))
        .bind(a.contada_em)
        .execute(&mut **tx)
        .await?;
    publica(tx, s.clinica.id, "atendimento", id, versao).await
}

/// As linhas deste pedido que entraram no texto. Zero tira a ajuda dele: a pessoa desfez, ou apagou o que entrou.
///
/// # Errors
/// `encerrado`: o prontuário já foi assinado.
pub async fn anota(
    tx: &mut Tx,
    s: &Sessao,
    atendimento: Uuid,
    pedido: Uuid,
    da_conversa: bool,
    linhas: i32,
) -> Resposta<Ajuda> {
    let l = segura(tx, s, atendimento).await?;
    let mut usos = l.ajuda_ia.0;
    let antes = usos.iter().find(|u| u.pedido_id == pedido).map_or(0, |u| u.linhas);
    // O mesmo envio de novo, depois de uma queda de rede.
    if antes == linhas {
        return Ok(Ajuda { usos, contada_em: l.ajuda_ia_contada_em });
    }
    if !l.aberto {
        return Err(Erro::conflito("encerrado", "Este atendimento já foi encerrado."));
    }
    usos.retain(|u| u.pedido_id != pedido);
    if linhas > 0 {
        let de = if da_conversa { "conversa" } else { "notas" };
        usos.push(Uso { pedido_id: pedido, de: de.into(), linhas, em: l.agora });
    }
    let contada_em = l.ajuda_ia_contada_em.or(l.disse_sim_em).filter(|_| !usos.is_empty());
    let a = Ajuda { usos, contada_em };
    guarda(tx, s, atendimento, l.versao, &a).await?;
    let acao = if linhas > 0 { "usou_ia" } else { "tirou_ia" };
    let detalhe = json!({ "pedido": pedido, "linhas": if linhas > 0 { linhas } else { antes } });
    auditoria::registra(tx, s, acao, "atendimento", Some(atendimento), Some(detalhe)).await?;
    Ok(a)
}

#[derive(Deserialize)]
pub struct Contou {
    contada: bool,
}

/// `PUT /atendimentos/{id}/ajuda-ia`: quem foi atendido soube que a IA ajudou, ou o toque foi engano.
pub async fn conta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Contou>,
) -> Resposta<Json<Ajuda>> {
    s.exige(Permissao::EditarProntuario)?;
    let mut tx = app.tx(&s).await?;
    let l = segura(&mut tx, &s, id).await?;
    let a = |contada_em| Ajuda { usos: l.ajuda_ia.0.clone(), contada_em };
    if l.ajuda_ia_contada_em.is_some() == e.contada {
        return Ok(Json(a(l.ajuda_ia_contada_em)));
    }
    if !l.aberto {
        return Err(Erro::conflito("encerrado", "Este atendimento já foi encerrado. Escreva um adendo."));
    }
    if l.ajuda_ia.0.is_empty() {
        return Err(Erro::conflito("sem_ajuda", "A IA não ajudou neste texto."));
    }
    let a = a(e.contada.then_some(l.agora));
    guarda(&mut tx, &s, id, l.versao, &a).await?;
    let detalhe: Value = json!({ "contada": e.contada });
    auditoria::registra(&mut tx, &s, "contou_da_ia", "atendimento", Some(id), Some(detalhe)).await?;
    tx.commit().await?;
    Ok(Json(a))
}
