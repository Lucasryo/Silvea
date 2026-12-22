//! Agenda, pacientes, lista de espera e aviso ao vivo.

mod bloqueios;
mod compromissos;
mod espera;
mod grade;
mod pacientes;
mod papel;
mod situacao;
mod tipos;
mod vagas;
mod vivo;

use std::sync::Arc;

use axum::{
    Extension, Router,
    routing::{delete, get, patch, post},
};
use nucleo::App;

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/pacientes", get(pacientes::lista).post(pacientes::cria))
        .route("/pacientes/{id}", get(pacientes::um).patch(pacientes::muda))
        .route("/agenda", get(grade::agenda))
        .route("/agenda/papel", get(papel::agenda))
        .route("/compromissos/{id}/comprovante", get(papel::comprovante))
        .route("/agenda/vagas", get(vagas::vagas))
        .route("/agenda/compromissos", post(compromissos::marca))
        .route("/agenda/compromissos/{id}", patch(compromissos::move_).get(compromissos::um))
        .route("/agenda/compromissos/{id}/situacao", post(compromissos::situacao))
        .route("/agenda/espera", get(espera::lista).post(espera::entra))
        .route("/agenda/espera/{id}", delete(espera::sai))
        .route("/agenda/bloqueios", post(bloqueios::cria))
        .route("/agenda/bloqueios/{id}", delete(bloqueios::tira))
        .layer(Extension(Arc::new(grade::Memoria::default())))
}

/// Rotas que ficam abertas o dia inteiro e não ocupam vaga de pedido comum.
pub fn rotas_ao_vivo() -> Router<App> {
    Router::new().route("/ao-vivo", get(vivo::ao_vivo)).layer(Extension(Arc::new(vivo::Prontos::default())))
}
