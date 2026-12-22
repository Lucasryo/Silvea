//! A sala de espera: a televisão que chama, quem chama, e a chegada pelo código que a televisão mostra.
//! Contrato em `docs/API-GESTAO.md`.
//!
//! O que aparece ali é lido por qualquer pessoa sentada na sala: primeiro nome e inicial, sala e profissional. Nunca
//! motivo, tipo de atendimento, telefone ou nome inteiro.

mod aqui;
mod chamadas;
mod telas;

use axum::{
    Router,
    routing::{get, patch, post},
};
use nucleo::App;

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/chamadas", get(chamadas::de_hoje).post(chamadas::chama))
        .route("/chamadas/{id}/tirar", post(chamadas::tira))
        .route("/telas", get(telas::lista))
        .route("/telas/ligar", post(telas::liga))
        .route("/telas/{id}", patch(telas::muda))
        .route("/telas/{id}/desligar", post(telas::desliga))
        .route("/tv", get(telas::ve).post(telas::comeca))
        .route("/p/aqui", post(aqui::chega))
}
