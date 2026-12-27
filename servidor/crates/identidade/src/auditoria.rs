use std::{collections::HashMap, sync::Arc};

use axum::{Extension, Json, extract::State};
use nucleo::{
    App, Permissao, Resposta,
    desfazer::{self, Motor},
    erro::Busca,
    modulos::acha,
    sessao::Quem,
};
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
    /// A ficha e tudo o que é dela: horário, receita, pagamento, recibo.
    paciente_id: Option<Uuid>,
    usuario_id: Option<Uuid>,
    /// Uma das que vêm em `/auditoria/acoes`.
    acao: Option<String>,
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
    alvo_nome: Option<String>,
    paciente_id: Option<Uuid>,
    paciente: Option<String>,
    detalhe: Option<Jsonb<Value>>,
}

/// O que já aconteceu nesta clínica, para a tela montar o filtro.
pub async fn acoes(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerAuditoria)?;
    let mut tx = app.tx(&s).await?;
    let l: Vec<String> = sqlx::query_scalar("select acoes_do_historico()").fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l })))
}

pub async fn lista(
    State(app): State<App>,
    motor: Option<Extension<Arc<Motor>>>,
    Quem(s): Quem,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerAuditoria)?;
    if f.paciente_id.is_some() {
        s.exige(Permissao::VerFichaPaciente)?;
    }
    // O texto muda com o filtro. Com "$1 is null or" num texto só, o Postgres guardaria um plano que não usa
    // o índice de nenhum dos dois.
    let mut q = QueryBuilder::<Postgres>::new(
        "select a.id, a.quando, a.usuario_id, u.nome, a.acao, a.alvo, a.alvo_id, a.detalhe, \
                x.nome as alvo_nome, p.id as paciente_id, coalesce(p.nome_social, p.nome) as paciente \
         from (select * from auditoria where id < ",
    );
    q.push_bind(f.cursor.unwrap_or(Uuid::max()));
    if let Some(alvo) = f.alvo_id {
        q.push(" and alvo_id = ").push_bind(alvo);
    }
    if let Some(paciente) = f.paciente_id {
        q.push(" and alvo_id = any (array(select coisas_da_pessoa(").push_bind(paciente).push(")))");
    }
    if let Some(usuario) = f.usuario_id {
        q.push(" and usuario_id = ").push_bind(usuario);
    }
    if let Some(acao) = f.acao {
        q.push(" and acao = ").push_bind(acao);
    }
    // O tamanho da página vai escrito: com `$n` ali o Postgres não guarda o plano, e montar este leva mais que rodar.
    q.push(" order by id desc limit ").push(PAGINA + 1);
    // `offset 0` calcula o paciente antes de procurar. Sem ele, a conta entra no filtro e o índice de pacientes não serve.
    q.push(
        ") a left join usuarios u on u.clinica_id = a.clinica_id and u.id = a.usuario_id \
         left join lateral (select * from alvo_do_historico(a.alvo, a.alvo_id) offset 0) x on true \
         left join pacientes p on p.clinica_id = a.clinica_id and p.id = x.paciente_id order by a.id desc",
    );
    let mut tx = app.tx(&s).await?;
    let mut l: Vec<Linha> = q.build_query_as().fetch_all(&mut *tx).await?;
    // De quanto para quanto: o mesmo que a lista do Desfazer conta.
    let mut mudancas = match motor {
        Some(Extension(m)) => {
            let quais: Vec<(Uuid, OffsetDateTime)> = l.iter().map(|x| (x.id, x.quando)).collect();
            desfazer::mudancas(&mut tx, &s, &m, &quais).await?
        }
        None => HashMap::new(),
    };
    tx.commit().await?;
    // Pede uma a mais só para saber se existe próxima página.
    let tem_mais = l.len() as i64 > PAGINA;
    if tem_mais {
        l.pop();
    }
    let cursor = l.last().filter(|_| tem_mais).map(|x| x.id);
    let ve = s.permissoes.tem(Permissao::VerFichaPaciente);
    let itens: Vec<Value> = l
        .into_iter()
        .map(|x| {
            // Módulo não mora no banco: o nome vem do código.
            let modulo = x.detalhe.as_ref().and_then(|d| d.0["modulo"].as_str()).and_then(acha).map(|m| m.nome.to_owned());
            json!({
                "id": x.id,
                "quando": x.quando.format(&Rfc3339).ok(),
                "usuario": x.usuario_id.map(|id| json!({ "id": id, "nome": x.nome })),
                "acao": x.acao,
                "alvo": x.alvo,
                "alvo_id": x.alvo_id,
                "alvo_nome": x.alvo_nome.or_else(|| x.paciente.clone().filter(|_| ve && x.alvo == "paciente")).or(modulo),
                "paciente": x.paciente_id.filter(|_| ve).map(|id| json!({ "id": id, "nome": x.paciente })),
                "mudanca": mudancas.remove(&x.id),
                "detalhe": x.detalhe.map(|d| d.0),
            })
        })
        .collect();
    Ok(Json(json!({ "itens": itens, "cursor": cursor })))
}
