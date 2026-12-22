use axum::Router;
use nucleo::App;

pub fn rotas() -> Router<App> {
    Router::new()
}

/// Rotas que ficam abertas o dia inteiro e não ocupam vaga de pedido comum.
pub fn rotas_ao_vivo() -> Router<App> {
    Router::new()
}
