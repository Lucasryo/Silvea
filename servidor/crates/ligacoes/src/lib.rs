//! A clínica ligada a outros sistemas: chaves, avisos, calendário e quem responde de volta. Contrato em
//! `docs/API-LIGACOES.md`; o guia de quem integra, em `docs/INTEGRAR.md`.

pub mod aberta;
mod avisos;
mod botao;
mod calendario;
mod central;
mod chaves;
mod chega;
mod comum;
mod desfazer;
mod envio;
mod whatsapp;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{delete, get, patch, post, put},
};
use nucleo::App;

pub use aberta::{Futuro, Livre, Procura, Vagas};
pub use desfazer::area;
pub use envio::{assina, trabalha, uma_volta};
#[doc(hidden)]
pub use whatsapp::meta_de_teste;

/// Tudo o que mora em `/api/v1`. As de `/aberta` entram com chave; as outras, com a sessão de quem cuida das ligações.
/// `vagas` é quem sabe da agenda.
pub fn rotas(vagas: Vagas) -> Router<App> {
    Router::new()
        .route("/ligacoes", get(central::lista))
        .route("/ligacoes/registro", get(central::registro))
        .route("/ligacoes/{id}", put(central::liga))
        .route("/ligacoes/{id}/testar", post(central::testa))
        .route("/ligacoes/{id}/desligar", post(central::desliga))
        .route("/ligacoes/chaves", get(chaves::lista).post(chaves::cria))
        .route("/ligacoes/chaves/{id}", delete(chaves::corta))
        .route("/ligacoes/avisos", get(avisos::lista).post(avisos::cria))
        .route("/ligacoes/avisos/{id}", patch(avisos::muda).delete(avisos::apaga))
        .route("/ligacoes/avisos/{id}/testar", post(avisos::testa))
        .route("/ligacoes/avisos/{id}/segredo", post(avisos::troca_segredo))
        .route("/ligacoes/avisos/{id}/entregas", get(avisos::entregas))
        .route("/ligacoes/entregas/{id}/reenviar", post(avisos::reenvia))
        .route("/ligacoes/calendarios", get(calendario::lista).post(calendario::cria))
        .route("/ligacoes/calendarios/{id}", delete(calendario::apaga))
        .route("/ligacoes/botao", get(botao::trecho))
        .route("/ligacoes/entrada", get(chega::entrada))
        .route("/ligacoes/entrada/{id}/lida", post(chega::lida))
        .route("/ligacoes/sugestoes/{id}/aceitar", post(chega::aceita))
        .route("/ligacoes/sugestoes/{id}/recusar", post(chega::recusa_sugestao))
        .merge(aberta::rotas(vagas))
}

/// O que se abre sem sessão e fora de `/api/v1`: o calendário, a notícia da Meta, o botão e a página dele. A Meta junta
/// até mil notícias num pedido, e por isso a dela cabe mais.
pub fn rotas_publicas() -> Router<App> {
    Router::new()
        .route("/chega/{ligacao}/{segredo}", get(chega::verifica).post(chega::chega))
        .layer(DefaultBodyLimit::max(3 * 1024 * 1024))
        .route("/calendario/{arquivo}", get(calendario::le))
        .route("/botao.js", get(botao::arquivo))
        .route("/marcar", get(botao::mostra).post(botao::comeca))
}
