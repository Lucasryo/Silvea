//! Cada área da saúde: a palavra, a ficha e as ferramentas que só ela usa. Contrato em `docs/API-AREAS.md`.

mod aplicacoes;
mod avaliacoes;
mod comum;
mod contas;
mod desfazer;
pub mod fichas;
mod papel;
mod quais;
mod sigilosas;
mod tratamentos;
mod vacinas;

use axum::{
    Router,
    routing::{delete, get, patch, post, put},
};
use nucleo::App;

pub use desfazer::area;

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/areas", get(quais::ve).put(quais::escolhe))
        .route("/profissionais/{id}/area", put(quais::do_profissional))
        .route("/fichas", get(avaliacoes::fichas))
        .route("/fichas/{id}/conta", post(avaliacoes::conta))
        .route("/pacientes/{id}/avaliacoes", get(avaliacoes::lista).post(avaliacoes::cria))
        .route("/pacientes/{id}/avaliacoes/linhas", get(avaliacoes::linhas))
        .route("/avaliacoes/{id}", patch(avaliacoes::muda).delete(avaliacoes::apaga))
        .route("/pacientes/{id}/vacinas", get(vacinas::lista).post(vacinas::cria))
        .route("/pacientes/{id}/vacinas/papel", get(papel::carteira))
        .route("/vacinas/vencendo", get(vacinas::vencendo))
        .route("/vacinas/{id}", patch(vacinas::muda).delete(vacinas::apaga))
        .route("/pacientes/{id}/tratamentos", get(tratamentos::lista).post(tratamentos::cria))
        .route("/tratamentos/acabando", get(tratamentos::acabando))
        .route("/tratamentos/na-agenda", get(tratamentos::na_agenda))
        .route("/tratamentos/{id}", patch(tratamentos::muda))
        .route("/tratamentos/{id}/sessoes", post(tratamentos::conta))
        .route("/tratamentos/{id}/sessoes/{sessao}", delete(tratamentos::tira))
        .route("/pacientes/{id}/sigilosas", get(sigilosas::lista).post(sigilosas::cria))
        .route("/sigilosas/{id}", get(sigilosas::abre).put(sigilosas::grava).delete(sigilosas::apaga))
        .route("/pacientes/{id}/aplicacoes", get(aplicacoes::lista).post(aplicacoes::cria))
        .route("/aplicacoes/{id}", put(aplicacoes::grava))
        .route("/aplicacoes/{id}/repetir", post(aplicacoes::repete))
}
