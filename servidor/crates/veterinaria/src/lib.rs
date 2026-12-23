//! O animal é o paciente e o tutor é quem responde: cadastro, conta de dose e internação. Contrato em `docs/API-AREAS.md`.

use axum::{
    Router,
    routing::{get, post},
};
use nucleo::App;

mod animais;
mod desfazer;
mod doses;
mod internacao;
mod racas;
mod tipos;
mod tutores;

pub use desfazer::area;

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/tutores", get(tutores::lista).post(tutores::cria))
        .route("/tutores/{id}", get(tutores::ve).patch(tutores::muda))
        .route("/animais", get(animais::lista).post(animais::cria))
        .route("/pacientes/{id}/animal", get(animais::ve).patch(animais::muda))
        .route("/pacientes/{id}/animal/tutor", post(animais::troca_tutor))
        .route("/racas", get(racas::lista))
        .route("/doses", post(doses::faz))
        .route("/internacao", get(internacao::painel).post(internacao::interna))
        .route("/internacao/{id}", get(internacao::ve).patch(internacao::muda))
        .route("/internacao/{id}/cuidados/{cuidado}/fiz", post(internacao::fiz))
        .route("/internacao/{id}/alta", post(internacao::alta))
        .route("/pacientes/{id}/internacoes", get(internacao::do_paciente))
}
