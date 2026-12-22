//! Preços, orçamentos, caixa, produção, repasses e a visão da direção.
//! Contrato em `docs/API-GESTAO.md`.

use axum::Router;
use nucleo::App;

pub fn rotas() -> Router<App> {
    Router::new()
}
