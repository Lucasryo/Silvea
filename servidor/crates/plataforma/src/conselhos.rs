//! Quem assina nas clínicas: os registros de conselho, que a Silvea confere à mão no site de cada um, e quem pediu um PIN
//! novo sem o antigo e espera. Aqui só chegam nome, cargo, conselho e número: nada de paciente.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    erro::{Caminho, Corpo},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::historia,
    quem::{Atende, Quem},
};

/// Os que esperam, do mais antigo ao mais novo, e os que não conferiram.
pub async fn lista(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let itens: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select r.clinica_id, c.nome as clinica, r.profissional_id as id, r.nome, r.conselho, r.numero, r.uf, \
           r.desde, r.certo, u.nome as quem, r.conferido_em from registros_a_conferir r join clinicas c on c.id = r.clinica_id \
           left join plataforma_usuarios u on u.id = r.conferido_por \
         where r.certo is distinct from true order by r.certo nulls last, r.desde limit 200) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resultado {
    /// O número que a pessoa leu na tela: mudou na clínica, ela lê de novo.
    numero: String,
    /// Nulo devolve para a fila: foi toque errado.
    certo: Option<bool>,
}

pub async fn confere(
    State(casa): State<Casa>,
    Atende(q): Atende,
    Caminho((clinica, id)): Caminho<(Uuid, Uuid)>,
    Corpo(r): Corpo<Resultado>,
) -> Resposta<StatusCode> {
    let mut tx = casa.tx().await?;
    let era: (String, String, String) = sqlx::query_as(
        "select nome, conselho || ' ' || numero || ' ' || uf, numero from registros_a_conferir \
         where clinica_id = $1 and profissional_id = $2 for update",
    )
    .bind(clinica)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if era.2 != r.numero {
        return Err(Erro::VersaoAntiga);
    }
    sqlx::query(
        "update registros_a_conferir set conferido_em = case when $4 is not null then now() end, \
           conferido_por = case when $4 is not null then $3 end, certo = $4 where clinica_id = $1 and profissional_id = $2",
    )
    .bind(clinica)
    .bind(id)
    .bind(q.id)
    .bind(r.certo)
    .execute(&mut *tx)
    .await?;
    let detalhe = json!({ "nome": era.0, "registro": era.1, "certo": r.certo });
    historia(&mut tx, &q, "conferiu_registro", clinica, detalhe).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct Espera {
    clinica_id: Uuid,
    clinica: String,
    id: Uuid,
    nome: String,
    cargo: String,
    registro: Option<String>,
    /// Quem deu a senha. Nulo é a própria pessoa, que esqueceu o PIN.
    por: Option<String>,
    #[serde(with = "nucleo::hora")]
    libera_em: OffsetDateTime,
}

/// Quem espera um PIN novo sem nenhum meio de provar que é ela, a que termina antes na frente.
pub async fn esperas(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let itens: Vec<Espera> = sqlx::query_as("select * from esperas_de_pin() order by libera_em limit 200")
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

/// A pessoa disse à Silvea que não pediu: a espera acaba, e a conta sai de todos os aparelhos. Para entrar e esperar de
/// novo, começa do zero, com os avisos de novo.
pub async fn cancela_espera(
    State(casa): State<Casa>,
    Atende(q): Atende,
    Caminho((clinica, id)): Caminho<(Uuid, Uuid)>,
) -> Resposta<StatusCode> {
    let mut tx = casa.tx().await?;
    let nome: Option<String> = sqlx::query_scalar("select cancela_espera_de_pin($1, $2)")
        .bind(clinica)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    let nome = nome.ok_or_else(|| Erro::conflito("ja_acabou", "Esta espera já não está correndo."))?;
    historia(&mut tx, &q, "cancelou_espera", clinica, json!({ "nome": nome })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
