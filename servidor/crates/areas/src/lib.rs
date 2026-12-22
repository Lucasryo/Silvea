//! Cada área da saúde: a palavra, a ficha e as ferramentas que só ela usa. Contrato em `docs/API-AREAS.md`.

use axum::Router;
use nucleo::{App, desfazer::Area};

pub fn rotas() -> Router<App> {
    Router::new()
}

#[must_use]
pub const fn area() -> Area {
    Area::nova("areas", &[], &[], &[])
}
