//! Quem entra e o que pode: sessão, equipe, módulos, histórico, e acessos.

mod acessos;
mod auditoria;
mod desfazer;
mod entrar;
mod equipe;
mod fator;
mod modulos;
mod plano;
mod recupera;
mod senha;
mod teste;

use axum::{
    Router,
    routing::{get, patch, post, put},
};
pub use desfazer::area;
use nucleo::App;

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/clinica", get(entrar::clinica))
        .route("/sair", post(entrar::sair))
        .route("/eu", get(entrar::eu))
        .route("/eu/pin", put(senha::pin))
        .route("/eu/senha", put(senha::senha))
        .route("/eu/conferir", post(senha::confere))
        .route("/eu/email/codigo", post(recupera::codigo))
        .route("/eu/email/confirmar", post(recupera::confirma))
        .route("/eu/email/link", post(recupera::pelo_link))
        .route("/modulos", get(modulos::lista))
        .route("/modulos/{id}", put(modulos::muda))
        .route("/modulos/{id}/pedir", post(modulos::pede))
        .route("/plano", get(plano::plano))
        .route("/comunicados", get(entrar::comunicados))
        .route("/equipe", get(equipe::lista).post(equipe::cria))
        .route("/equipe/colegas", get(equipe::colegas))
        .route("/equipe/{id}", patch(equipe::muda))
        .route("/equipe/{id}/senha", post(senha::da_provisoria))
        .route("/auditoria", get(auditoria::lista))
        .route("/auditoria/acoes", get(auditoria::acoes))
        .route("/acessos", get(acessos::lista))
        .route("/acessos/encerrar", post(acessos::encerra))
        .route("/entrar/chegada", post(entrar::chegada))
        .route("/entrar/esqueci", post(recupera::esqueci))
        .route("/entrar/nova-senha", post(recupera::nova_senha))
        .route("/teste/visto", post(teste::visto))
        .route("/entrar/ligar", post(entrar::liga))
        .route("/entrar/codigo", post(entrar::codigo))
        .route("/eu/fator", get(fator::meu).post(fator::comeca))
        .route("/eu/fator/confirmar", post(fator::confirma))
        .route("/eu/fator/desligar", post(fator::desliga))
        .route("/eu/fator/reservas", post(fator::novas_reservas))
        .route("/eu/aparelhos", get(acessos::meus))
        .route("/eu/aparelhos/encerrar", post(acessos::encerra_minhas))
        .route("/eu/aparelhos/esquecer", post(fator::esquece))
        .route("/equipe/{id}/fator/zerar", post(fator::zera))
        .route("/acessos/fator", get(fator::regra).put(fator::muda_regra))
}

/// Separada das outras porque tem fila própria: não passa pelo limite geral.
pub fn rota_de_entrar() -> Router<App> {
    Router::new().route("/entrar", post(entrar::entrar))
}
