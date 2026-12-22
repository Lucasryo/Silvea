//! A clínica pronta para a vigilância sanitária: temperatura por turno, ocorrência com ação, listas, validades e
//! esterilização. Contrato em `docs/API-AREAS.md`.

use axum::Router;
use nucleo::{App, desfazer::Area};

pub fn rotas() -> Router<App> {
    Router::new()
}

#[must_use]
pub const fn area() -> Area {
    Area::nova("vigilancia", &[], &[], &[])
}
