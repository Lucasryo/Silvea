//! A clínica pronta para a vigilância sanitária: temperatura por turno, ocorrência com ação, roteiros, validades e
//! esterilização. Contrato em `docs/API-AREAS.md`.

mod aparelhos;
mod ciclos;
mod desfazer;
mod etiquetas;
mod hoje;
mod listas;
mod ocorrencias;
mod papeis;
mod pasta;
mod roteiros;
mod tipos;

use axum::{
    Router,
    routing::{get, patch, post},
};
use nucleo::App;

pub use desfazer::area;

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/vigilancia/hoje", get(hoje::hoje))
        .route("/vigilancia/pasta", get(pasta::pasta))
        .route("/aparelhos", get(aparelhos::lista).post(aparelhos::cria))
        .route("/aparelhos/{id}", patch(aparelhos::muda))
        .route("/aparelhos/{id}/leituras", get(aparelhos::leituras).post(aparelhos::le_agora))
        .route("/ocorrencias", get(ocorrencias::lista).post(ocorrencias::cria))
        .route("/ocorrencias/{id}", patch(ocorrencias::muda))
        .route("/ocorrencias/{id}/conferir", post(ocorrencias::confere))
        .route("/listas", get(listas::lista).post(listas::cria))
        .route("/listas/respostas", get(listas::respostas))
        .route("/listas/{id}", patch(listas::muda))
        .route("/listas/{id}/respostas", post(listas::guarda))
        .route("/papeis-da-casa", get(papeis::lista).post(papeis::cria))
        .route("/papeis-da-casa/{id}", patch(papeis::muda))
        .route("/ciclos", get(ciclos::lista).post(ciclos::cria))
        .route("/ciclos/{id}", get(ciclos::abre))
        .route("/ciclos/{id}/resultado", post(ciclos::resultado))
        .route("/ciclos/{id}/liberar", post(ciclos::libera))
        .route("/ciclos/{id}/reprovar", post(ciclos::reprova))
        .route("/ciclos/{id}/etiquetas", get(etiquetas::imprime))
        .route("/pacotes/{codigo}", get(ciclos::acha))
        .route("/pacotes/{codigo}/usar", post(ciclos::usa))
        .route("/pacotes/{codigo}/recolher", post(ciclos::recolhe))
        .route("/pacientes/{id}/pacotes", get(ciclos::do_paciente))
}
