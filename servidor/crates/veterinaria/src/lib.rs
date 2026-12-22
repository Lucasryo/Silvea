//! O animal é o paciente e o tutor é quem responde: cadastro, conta de dose e internação. Contrato em `docs/API-AREAS.md`.

use axum::Router;
use nucleo::{App, desfazer::Area};

pub fn rotas() -> Router<App> {
    Router::new()
}

#[must_use]
pub const fn area() -> Area {
    Area::nova("veterinaria", &[], &[], &[])
}
