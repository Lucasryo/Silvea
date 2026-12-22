//! Plano alimentar: alimentos com fonte, refeições, trocas, soma na hora e lista de compras. Contrato em `docs/API-AREAS.md`.

use axum::Router;
use nucleo::{App, desfazer::Area};

pub fn rotas() -> Router<App> {
    Router::new()
}

#[must_use]
pub const fn area() -> Area {
    Area::nova("nutricao", &[], &[], &[])
}
