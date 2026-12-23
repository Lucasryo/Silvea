//! Nutrição: catálogo de alimentos, alimentos e receitas da clínica, plano alimentar, trocas e lista de compras.
//!
//! O nutriente que a fonte não mediu fica ausente em toda conta. A soma diz de qual falta dado, e nunca põe zero.

mod alimentos;
mod avisos;
mod compras;
mod desfazer;
mod despensa;
mod nutrientes;
mod papel;
mod planos;
mod receitas;
mod tipos;
mod trocas;

use axum::{
    Router,
    routing::{get, patch, post},
};
pub use desfazer::area;
use nucleo::App;

/// Dentro de `/api/v1`.
pub fn rotas() -> Router<App> {
    Router::new()
        .route("/alimentos", get(alimentos::lista).post(alimentos::cria))
        .route("/alimentos/{id}", patch(alimentos::muda).delete(alimentos::tira))
        .route("/alimentos/{id}/trocas", get(trocas::ve))
        .route("/receitas-de-cozinha", get(receitas::lista).post(receitas::cria))
        .route("/receitas-de-cozinha/{id}", get(receitas::ve).put(receitas::muda).delete(receitas::tira))
        .route("/modelos-alimentares", get(planos::modelos))
        .route("/pacientes/{id}/planos-alimentares", get(planos::lista).post(planos::cria))
        .route("/planos-alimentares", get(planos::em_uso))
        .route("/planos-alimentares/{id}", get(planos::ve).put(planos::grava).delete(planos::apaga))
        .route("/planos-alimentares/{id}/valer", post(planos::vale))
        .route("/planos-alimentares/{id}/encerrar", post(planos::encerra))
        .route("/planos-alimentares/{id}/copiar", post(planos::copia))
        .route("/planos-alimentares/{id}/modelo", post(planos::vira_modelo))
        .route("/planos-alimentares/{id}/compras", get(compras::ve))
        .route("/planos-alimentares/{id}/papel", get(papel::ve))
}
