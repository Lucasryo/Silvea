//! Quem entra e o que pode: sessão, equipe, módulos e histórico.

mod auditoria;
mod entrar;
mod equipe;
mod modulos;
mod senha;

use axum::{
    Router,
    routing::{get, patch, post, put},
};
use nucleo::App;

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/clinica", get(entrar::clinica))
        .route("/sair", post(entrar::sair))
        .route("/eu", get(entrar::eu))
        .route("/eu/pin", put(senha::pin))
        .route("/eu/senha", put(senha::senha))
        .route("/modulos", get(modulos::lista))
        .route("/modulos/{id}", put(modulos::muda))
        .route("/equipe", get(equipe::lista).post(equipe::cria))
        .route("/equipe/{id}", patch(equipe::muda))
        .route("/auditoria", get(auditoria::lista))
}

/// Separada das outras porque tem fila própria: não passa pelo limite geral.
pub fn rota_de_entrar() -> Router<App> {
    Router::new().route("/entrar", post(entrar::entrar))
}
