//! Quem entra e o que pode: sessão, equipe, módulos e histórico.

mod entrar;

use axum::{
    Router,
    routing::{get, post},
};
use nucleo::App;

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/clinica", get(entrar::clinica))
        .route("/entrar", post(entrar::entrar))
        .route("/sair", post(entrar::sair))
        .route("/eu", get(entrar::eu))
}
