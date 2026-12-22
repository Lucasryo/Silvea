//! Documentos, links do paciente, pré-consulta, chegada pelo celular e consentimentos.
//! Contrato em `docs/API-GESTAO.md`.

use axum::Router;
use nucleo::App;

pub fn rotas() -> Router<App> {
    Router::new()
}
