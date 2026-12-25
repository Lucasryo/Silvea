//! Cada área da saúde: a palavra, a ficha e as ferramentas que só ela usa. Contrato em `docs/API-AREAS.md`.

mod aplicacoes;
mod avaliacoes;
mod calculos;
mod comum;
mod contas;
mod desfazer;
mod entre_sessoes;
pub mod fichas;
mod mapas;
mod metas;
mod papel;
mod para_casa;
mod quais;
mod relacoes;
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
        .route("/areas", get(quais::ve))
        .route("/profissionais/{id}/area", put(quais::do_profissional))
        .route("/fichas", get(avaliacoes::fichas))
        .route("/fichas/{id}/conta", post(avaliacoes::conta))
        .route("/pacientes/{id}/avaliacoes", get(avaliacoes::lista).post(avaliacoes::cria))
        .route("/pacientes/{id}/avaliacoes/linhas", get(avaliacoes::linhas))
        .route("/avaliacoes/{id}", patch(avaliacoes::muda).delete(avaliacoes::apaga))
        .route("/pacientes/{id}/calculos", get(calculos::ve).post(calculos::refaz))
        .route("/pacientes/{id}/vacinas", get(vacinas::lista).post(vacinas::cria))
        .route("/pacientes/{id}/vacinas/papel", get(papel::carteira))
        .route("/vacinas/vencendo", get(vacinas::vencendo))
        .route("/vacinas/{id}", patch(vacinas::muda).delete(vacinas::apaga))
        .route("/pacientes/{id}/tratamentos", get(tratamentos::lista).post(tratamentos::cria))
        .route("/tratamentos", get(tratamentos::da_clinica))
        .route("/tratamentos/acabando", get(tratamentos::acabando))
        .route("/tratamentos/na-agenda", get(tratamentos::na_agenda))
        .route("/tratamentos/{id}", patch(tratamentos::muda))
        .route("/tratamentos/{id}/sessoes", post(tratamentos::conta))
        .route("/tratamentos/{id}/sessoes/{sessao}", delete(tratamentos::tira))
        .route("/tratamentos/{id}/metas", get(metas::lista).post(metas::cria))
        .route("/tratamentos/metas/{id}", patch(metas::muda))
        .route("/tratamentos/metas/{id}/passos", post(metas::anda))
        .route("/tratamentos/metas/{id}/passos/{passo}", delete(metas::tira))
        .route("/pacientes/{id}/para-casa", get(para_casa::lista).post(para_casa::cria))
        .route("/para-casa/modelos", get(para_casa::modelos).post(para_casa::guarda_modelo))
        .route("/para-casa/modelos/{id}", delete(para_casa::apaga_modelo))
        .route("/para-casa/{id}", put(para_casa::grava))
        .route("/para-casa/{id}/encerrar", post(para_casa::encerra))
        .route("/para-casa/{id}/retomar", post(para_casa::retoma))
        .route("/para-casa/{id}/registros", get(para_casa::registros))
        .route("/pacientes/{id}/relacoes", get(relacoes::ve).put(relacoes::grava))
        .route("/pacientes/{id}/relacoes/versoes", get(relacoes::versoes))
        .route("/pacientes/{id}/relacoes/versoes/{dia}", get(relacoes::de_um_dia))
        .route("/pacientes/{id}/entre-sessoes", get(entre_sessoes::ve))
        .route("/pacientes/{id}/mapas/{mapa}", get(mapas::lista).post(mapas::cria))
        .route("/mapas/{mapa}/{id}", patch(mapas::muda))
        .route("/pacientes/{id}/degluticoes", post(mapas::prova))
        .route("/pacientes/{id}/sigilosas", get(sigilosas::lista).post(sigilosas::cria))
        .route("/sigilosas/{id}", get(sigilosas::abre).put(sigilosas::grava).delete(sigilosas::apaga))
        .route("/pacientes/{id}/aplicacoes", get(aplicacoes::lista).post(aplicacoes::cria))
        .route("/aplicacoes/{id}", put(aplicacoes::grava))
        .route("/aplicacoes/{id}/repetir", post(aplicacoes::repete))
}
