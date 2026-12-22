//! Quem quer um horário e ainda não achou.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

use crate::tipos::{Hora, Lista, Mudanca, Pessoa, registra_e_avisa, texto, traduz};

const PAGINA: u8 = 100;

#[derive(Serialize, FromRow)]
pub struct Espera {
    id: Uuid,
    #[sqlx(flatten)]
    paciente: Pessoa,
    profissional_id: Option<Uuid>,
    tipo_id: Uuid,
    preferencia: Option<String>,
    criado_em: Hora,
    versao: i32,
}

#[derive(Deserialize)]
pub struct Pagina {
    cursor: Option<Uuid>,
}

macro_rules! colunas {
    () => {
        "e.id, e.paciente_id, coalesce(p.nome_social, p.nome) as paciente_nome, e.profissional_id, e.tipo_id, \
         e.preferencia, e.criado_em, e.versao"
    };
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Pagina>,
) -> Resposta<Json<Lista<Espera>>> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as::<_, Espera>(concat!(
        "select ",
        colunas!(),
        " from espera e join pacientes p on p.clinica_id = e.clinica_id and p.id = e.paciente_id \
          where e.situacao = 'esperando' \
            and ($1::uuid is null \
                 or (e.criado_em, e.id) > (select x.criado_em, x.id from espera x where x.id = $1)) \
          order by e.criado_em, e.id limit $2"
    ))
    .bind(q.cursor)
    .bind(i64::from(PAGINA) + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(itens, PAGINA.into(), |e| e.id)))
}

#[derive(Deserialize)]
pub struct Entrar {
    id: Option<Uuid>,
    paciente_id: Uuid,
    profissional_id: Option<Uuid>,
    tipo_id: Uuid,
    preferencia: Option<String>,
}

pub async fn entra(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Entrar>,
) -> Resposta<(StatusCode, Json<Espera>)> {
    s.exige(Permissao::EditarAgenda)?;
    let id = n.id.unwrap_or_else(novo_id);
    let preferencia = texto(n.preferencia, 200, "Preferência")?;
    let mut tx = app.tx(&s).await?;
    let nova = sqlx::query_as::<_, Espera>(concat!(
        "with e as (insert into espera (clinica_id, id, paciente_id, profissional_id, tipo_id, preferencia) \
                    values ($1, $2, $3, $4, $5, $6) on conflict (clinica_id, id) do nothing returning *) \
         select ",
        colunas!(),
        " from e join pacientes p on p.clinica_id = e.clinica_id and p.id = e.paciente_id"
    ))
    .bind(s.clinica.id)
    .bind(id)
    .bind(n.paciente_id)
    .bind(n.profissional_id)
    .bind(n.tipo_id)
    .bind(preferencia)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let e = if let Some(e) = nova {
        let detalhe = json!({ "paciente_id": n.paciente_id });
        let m = Mudanca { acao: "entrou_na_espera", alvo: "espera", id, versao: 1, detalhe, avisa: true };
        registra_e_avisa(&mut tx, &s, m).await?;
        e
    } else {
        sqlx::query_as(concat!(
            "select ",
            colunas!(),
            " from espera e join pacientes p on p.clinica_id = e.clinica_id and p.id = e.paciente_id \
              where e.id = $1"
        ))
        .bind(id)
        .fetch_one(&mut *tx)
        .await?
    };
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(e)))
}

pub async fn sai(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<StatusCode> {
    s.exige(Permissao::EditarAgenda)?;
    let mut tx = app.tx(&s).await?;
    let versao: i32 = sqlx::query_scalar(
        "update espera set situacao = 'desistiu', versao = versao + 1 \
         where id = $1 and situacao = 'esperando' returning versao",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let m = Mudanca { acao: "saiu_da_espera", alvo: "espera", id, versao, detalhe: json!({}), avisa: true };
    registra_e_avisa(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
