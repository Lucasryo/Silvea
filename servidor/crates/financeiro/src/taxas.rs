//! A taxa que a maquininha tira de cada venda. A clínica combina uma vez, e quem recebe não precisa saber de cor.

use axum::{Json, extract::State};
use nucleo::{App, Resposta, banco::Tx, sessao::Quem};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::FromRow;

use crate::{balcao, dinheiro::porcento};

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Combinada {
    pub forma: String,
    pub de: i16,
    pub ate: i16,
    /// Em centésimos: 349 é 3,49%.
    pub taxa: i32,
}

pub async fn combinadas(tx: &mut Tx) -> Resposta<Vec<Combinada>> {
    Ok(sqlx::query_as("select forma, de, ate, taxa from maquininha_combinado order by forma, de limit 300")
        .fetch_all(&mut **tx)
        .await?)
}

/// `GET /caixa/taxas`: as combinadas, para a janela de receber já mostrar quanto fica para a clínica.
pub async fn ve(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    balcao::exige(&s)?;
    let mut tx = app.tx(&s).await?;
    let itens = combinadas(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

/// A taxa desta venda. A que a pessoa disse vale sempre, zero também. Sem dizer, vale a combinada para uma parcela.
pub async fn desta_venda(tx: &mut Tx, forma: &str, valor: i64, dita: Option<i64>) -> Resposta<i64> {
    if let Some(taxa) = dita {
        return Ok(taxa);
    }
    if !matches!(forma, "credito" | "debito") {
        return Ok(0);
    }
    let certa: Option<i32> = sqlx::query_scalar(
        "select taxa from maquininha_combinado where forma = $1 and 1 between de and ate order by de limit 1",
    )
    .bind(forma)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(certa.map_or(0, |c| porcento(valor, c.into())))
}
