//! O que o paciente autorizou e o que recusou. Cada resposta é uma linha nova: vale a última, e as outras contam
//! a história.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use time::{OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::texto::aceita;

const FINALIDADES: [&str; 5] = ["mensagens", "campanhas", "imagem", "pesquisa", "gravacao"];

#[derive(Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Consentimento {
    id: Uuid,
    finalidade: String,
    aceita: bool,
    origem: String,
    usuario: Option<String>,
    #[serde(with = "rfc3339")]
    quando: OffsetDateTime,
}

/// `atual` traz uma entrada por finalidade, nula quando nunca foi perguntado. Sem resposta não é sim.
pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFichaPaciente)?;
    let mut tx = app.tx(&s).await?;
    // Ninguém muda de ideia cem vezes; se mudar, valem as cem últimas.
    let Jsonb(itens): Jsonb<Vec<Consentimento>> = sqlx::query_scalar(
        "select (select coalesce(jsonb_agg(jsonb_build_object('id', c.id, 'finalidade', c.finalidade, 'aceita', c.aceita, \
                 'origem', c.origem, 'quando', c.quando, 'usuario', (select u.nome from usuarios u where u.id = c.usuario_id)) \
                 order by c.quando desc, c.id desc), '[]') \
             from (select * from consentimentos x where x.paciente_id = p.id order by x.quando desc, x.id desc limit 100) c) \
         from pacientes p where p.id = $1",
    )
    .bind(paciente)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    let atual: serde_json::Map<String, Value> = FINALIDADES
        .iter()
        .map(|f| ((*f).to_owned(), json!(itens.iter().find(|c| c.finalidade == *f))))
        .collect();
    Ok(Json(json!({ "atual": atual, "itens": itens })))
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    finalidade: String,
    aceita: bool,
    /// Como a pessoa respondeu: no balcão, por telefone, no papel.
    origem: String,
}

pub async fn registra(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Consentimento>)> {
    s.exige(Permissao::EditarPaciente)?;
    let origem = aceita(&e.origem, 120)?;
    if !FINALIDADES.contains(&e.finalidade.as_str()) || origem.chars().count() < 2 {
        return Err(Erro::invalido("pedido_invalido", "Diga para quê e como o paciente respondeu."));
    }
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let c = sqlx::query_as::<_, Consentimento>(
        "with novo as ( \
             insert into consentimentos (clinica_id, id, paciente_id, finalidade, aceita, origem, usuario_id) \
             select $1, $2, p.id, $4, $5, $6, $7 from pacientes p where p.id = $3 on conflict do nothing returning *), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
             select $1, $8, $7, 'registrou_consentimento', 'paciente', $3, \
                 jsonb_build_object('finalidade', $4, 'aceita', $5) from novo) \
         select x.id, x.finalidade, x.aceita, x.origem, x.quando, (select u.nome from usuarios u where u.id = x.usuario_id) as usuario \
         from (select * from novo union all \
               select * from consentimentos where id = $2 and paciente_id = $3 and finalidade = $4 and aceita = $5) x",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(&e.finalidade)
    .bind(e.aceita)
    .bind(origem)
    .bind(s.usuario)
    .bind(novo_id())
    .fetch_optional(&mut *tx)
    .await?;
    let Some(c) = c else {
        let existe: bool = sqlx::query_scalar("select exists (select from pacientes where id = $1)")
            .bind(paciente)
            .fetch_one(&mut *tx)
            .await?;
        return Err(if existe {
            Erro::conflito("id_repetido", "Este registro já existe em outro lugar. Tente de novo.")
        } else {
            Erro::NaoEncontrado
        });
    };
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(c)))
}
