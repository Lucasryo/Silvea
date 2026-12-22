//! A clínica ligada a outros sistemas: chaves, avisos, calendário e quem responde de volta. Contrato em `docs/API-LIGACOES.md`.

use axum::Router;
use nucleo::{App, desfazer::Area};

pub fn rotas() -> Router<App> {
    Router::new()
}

#[must_use]
pub const fn area() -> Area {
    Area::nova("ligacoes", &[], &[], &[])
}
