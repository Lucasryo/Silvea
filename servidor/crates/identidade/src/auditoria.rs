use axum::{Json, extract::State};
use nucleo::{App, Permissao, Resposta, erro::Busca, sessao::Quem};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{Postgres, QueryBuilder, types::Json as Jsonb};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

const PAGINA: i64 = 50;

#[derive(Deserialize)]
pub struct Filtro {
    /// Id da última linha recebida. Ele cresce com o tempo, então serve de marcador.
    cursor: Option<Uuid>,
    alvo_id: Option<Uuid>,
    usuario_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
struct Linha {
    id: Uuid,
    quando: OffsetDateTime,
    usuario_id: Option<Uuid>,
    nome: Option<String>,
    acao: String,
    alvo: String,
    alvo_id: Option<Uuid>,
    detalhe: Option<Jsonb<Value>>,
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerAuditoria)?;
    // O texto muda com o filtro. Com "$1 is null or" num texto só, o Postgres guardaria um plano que não usa
    // o índice de nenhum dos dois.
    let mut q = QueryBuilder::<Postgres>::new(
        "select a.id, a.quando, a.usuario_id, u.nome, a.acao, a.alvo, a.alvo_id, a.detalhe \
         from (select * from auditoria where id < ",
    );
    q.push_bind(f.cursor.unwrap_or(Uuid::max()));
    if let Some(alvo) = f.alvo_id {
        q.push(" and alvo_id = ").push_bind(alvo);
    }
    if let Some(usuario) = f.usuario_id {
        q.push(" and usuario_id = ").push_bind(usuario);
    }
    q.push(" order by id desc limit ").push_bind(PAGINA + 1);
    q.push(
        ") a left join usuarios u on u.clinica_id = a.clinica_id and u.id = a.usuario_id order by a.id desc",
    );
    let mut tx = app.tx(&s).await?;
    let mut l: Vec<Linha> = q.build_query_as().fetch_all(&mut *tx).await?;
    tx.commit().await?;
    // Pede uma a mais só para saber se existe próxima página.
    let tem_mais = l.len() as i64 > PAGINA;
    if tem_mais {
        l.pop();
    }
    let cursor = l.last().filter(|_| tem_mais).map(|x| x.id);
    let itens: Vec<Value> = l
        .into_iter()
        .map(|x| {
            json!({
                "id": x.id,
                "quando": x.quando.format(&Rfc3339).ok(),
                "usuario": x.usuario_id.map(|id| json!({ "id": id, "nome": x.nome })),
                "acao": x.acao,
                "alvo": x.alvo,
                "alvo_id": x.alvo_id,
                "detalhe": x.detalhe.map(|d| d.0),
            })
        })
        .collect();
    Ok(Json(json!({ "itens": itens, "cursor": cursor })))
}
