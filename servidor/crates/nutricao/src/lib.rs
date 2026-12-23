//! Nutrição: catálogo de alimentos, alimentos e receitas da clínica, plano alimentar, trocas e lista de compras. E a
//! nutricionista fora do consultório: recordatório, grupos e empresas em visita técnica.
//!
//! O nutriente que a fonte não mediu fica ausente em toda conta. A soma diz de qual falta dado, e nunca põe zero.

mod alimentos;
mod avisos;
mod compras;
mod desfazer;
mod despensa;
mod empresas;
mod grupos;
mod nutrientes;
mod papel;
mod planos;
mod receitas;
mod recordatorios;
mod roteiros;
mod tipos;
mod trocas;
mod visitas;

use axum::{
    Router,
    routing::{delete, get, patch, post},
};
pub use desfazer::area;
use nucleo::App;

/// Dentro de `/api/v1`.
pub fn rotas() -> Router<App> {
    Router::new()
        .route("/alimentos", get(alimentos::lista).post(alimentos::cria))
        .route("/alimentos/{id}", patch(alimentos::muda).delete(alimentos::tira))
        .route("/alimentos/{id}/trocas", get(trocas::ve))
        .route("/receitas-de-cozinha", get(receitas::lista).post(receitas::cria))
        .route("/receitas-de-cozinha/{id}", get(receitas::ve).put(receitas::muda).delete(receitas::tira))
        .route("/modelos-alimentares", get(planos::modelos))
        .route("/pacientes/{id}/planos-alimentares", get(planos::lista).post(planos::cria))
        .route("/planos-alimentares", get(planos::em_uso))
        .route("/planos-alimentares/{id}", get(planos::ve).put(planos::grava).delete(planos::apaga))
        .route("/planos-alimentares/{id}/valer", post(planos::vale))
        .route("/planos-alimentares/{id}/encerrar", post(planos::encerra))
        .route("/planos-alimentares/{id}/copiar", post(planos::copia))
        .route("/planos-alimentares/{id}/modelo", post(planos::vira_modelo))
        .route("/planos-alimentares/{id}/compras", get(compras::ve))
        .route("/planos-alimentares/{id}/papel", get(papel::ve))
        .route("/pacientes/{id}/recordatorios", get(recordatorios::lista).post(recordatorios::cria))
        .route(
            "/recordatorios/{id}",
            get(recordatorios::ve).put(recordatorios::muda).delete(recordatorios::apaga),
        )
        .route("/grupos", get(grupos::lista).post(grupos::cria))
        .route("/grupos/{id}", get(grupos::ve).patch(grupos::muda))
        .route("/grupos/{id}/pessoas", post(grupos::poe))
        .route("/grupos/{id}/pessoas/{paciente}", delete(grupos::tira))
        .route("/grupos/{id}/metas-sugeridas", get(grupos::metas))
        .route("/grupos/{id}/planos", post(grupos::planos))
        .route("/empresas", get(empresas::lista).post(empresas::cria))
        .route("/empresas/roteiros", get(empresas::roteiros))
        .route("/empresas/pendencias", get(empresas::pendencias))
        .route("/empresas/pendencias/{id}", patch(empresas::muda_pendencia))
        .route("/empresas/{id}", get(empresas::ve).patch(empresas::muda))
        .route("/empresas/{id}/visitas", get(visitas::lista).post(visitas::cria))
        .route("/empresas/{id}/pendencias", post(empresas::anota))
        .route("/visitas-tecnicas/{id}", get(visitas::ve).put(visitas::grava).delete(visitas::apaga))
        .route("/visitas-tecnicas/{id}/fechar", post(visitas::fecha))
        .route("/visitas-tecnicas/{id}/papel", get(visitas::papel))
}
