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
mod ia;
mod whatsapp;

use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::HeaderMap,
    routing::{delete, get, patch, post, put},
};
use nucleo::{
    App,
    clinica::DoEndereco,
    erro::{Caminho, Corpo},
    sessao::Quem,
};
use uuid::Uuid;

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
        .route("/ligacoes/ia", get(ia::lista).post(ia::cria))
        .route("/ligacoes/ia/entrada", get(ia::entrada::mostra).post(ia::entrada::aceita))
        .route("/ligacoes/ia/pedidos", get(ia::pedidos::lista))
        .route(
            "/ligacoes/ia/pedidos/{id}/aprovar",
            post(
                move |State(app): State<App>,
                      Quem(s): Quem,
                      Caminho(id): Caminho<Uuid>,
                      Corpo(sim): Corpo<_>| { ia::pedidos::aprova(app, vagas, s, id, sim) },
            ),
        )
        .route("/ligacoes/ia/pedidos/{id}/recusar", post(ia::pedidos::recusa))
        .merge(aberta::rotas(vagas))
}

/// O que se abre sem sessão e fora de `/api/v1`: o calendário, a notícia da Meta, o botão e a página dele. A Meta junta
/// até mil notícias num pedido, e por isso a dela cabe mais.
pub fn rotas_publicas(vagas: Vagas) -> Router<App> {
    Router::new()
        .route("/chega/{ligacao}/{segredo}", get(chega::verifica).post(chega::chega))
        .layer(DefaultBodyLimit::max(3 * 1024 * 1024))
        .route("/calendario/{arquivo}", get(calendario::le))
        .route("/botao.js", get(botao::arquivo))
        .route("/marcar", get(botao::mostra).post(botao::comeca))
        // A IA, e por onde ela entra quando não aceita chave colada.
        .route(
            "/mcp",
            post(move |State(app): State<App>, DoEndereco(c): DoEndereco, h: HeaderMap, corpo: Bytes| {
                ia::mcp::atende(app, c, vagas, h, corpo)
            }),
        )
        .route("/.well-known/oauth-protected-resource", get(ia::entrada::do_recurso))
        .route("/.well-known/oauth-protected-resource/mcp", get(ia::entrada::do_recurso))
        .route("/.well-known/oauth-authorization-server", get(ia::entrada::do_servidor))
        .route("/oauth/passe", post(ia::entrada::passe))
        .route("/oauth/sair", post(ia::entrada::sai))
}
