//! Quem ainda vai virar paciente, de onde veio, campanha com permissão e o plano da própria clínica.
//! Contrato em `docs/API-GESTAO.md`.

mod adesoes;
mod campanhas;
mod contatos;
mod origens;
mod papel;
mod planos;
mod tipos;
mod usos;

use axum::{
    Router,
    routing::{get, post, put},
};
use nucleo::App;

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/contatos", get(contatos::lista).post(contatos::cria))
        .route("/contatos/quadro", get(contatos::quadro))
        .route("/contatos/parecidos", get(contatos::parecidos))
        .route("/contatos/{id}", get(contatos::um).put(contatos::muda))
        .route("/contatos/{id}/etapa", post(contatos::etapa))
        .route("/contatos/{id}/passos", post(contatos::anota))
        .route("/contatos/{id}/paciente", post(contatos::vira_paciente))
        .route("/contatos/{id}/soltar", post(contatos::solta))
        .route("/contatos/{id}/apagar", post(contatos::apaga))
        .route("/origens", get(origens::lista))
        .route("/origens/resultado", get(origens::resultado))
        .route("/origens/{id}", put(origens::grava))
        .route("/origens/{id}/gastos/{mes}", get(origens::le_gasto).put(origens::gasto))
        .route("/campanhas", get(campanhas::lista))
        .route("/campanhas/{id}", get(campanhas::uma).put(campanhas::grava))
        .route("/campanhas/{id}/previa", get(campanhas::previa))
        .route("/campanhas/{id}/preparar", post(campanhas::prepara))
        .route("/campanhas/{id}/recolher", post(campanhas::recolhe))
        .route("/clube/planos", get(planos::lista))
        .route("/clube/planos/{id}", put(planos::grava))
        .route("/clube/adesoes", get(adesoes::lista).post(adesoes::vende))
        .route("/clube/adesoes/{id}", get(adesoes::uma))
        .route("/clube/adesoes/{id}/papel", get(papel::contrato))
        .route("/clube/adesoes/{id}/conta", get(adesoes::conta))
        .route("/clube/adesoes/{id}/pessoas/{paciente_id}", put(adesoes::pessoa))
        .route("/clube/adesoes/{id}/renovar", post(adesoes::renova))
        .route("/clube/adesoes/{id}/cancelar", post(adesoes::cancela))
        .route("/clube/adesoes/{id}/reabrir", post(adesoes::reabre))
        .route("/clube/adesoes/{id}/usos", post(usos::usa))
        .route("/clube/usos/{id}/desfazer", post(usos::desfaz))
        .route("/pacientes/{id}/clube", get(adesoes::do_paciente))
}
