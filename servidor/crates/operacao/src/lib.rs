//! Painel do dia, estoque, recados, tarefas, ajustes, regras e mensagens.
//! Contrato em `docs/API-GESTAO.md`.

use axum::Router;
use nucleo::App;

pub fn rotas() -> Router<App> {
    Router::new()
}
