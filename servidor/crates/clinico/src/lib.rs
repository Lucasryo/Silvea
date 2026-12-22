//! Prontuário e receita. Texto clínico não se perde nem muda depois de encerrado, sugestão avisa e nunca
//! decide, e toda leitura entra no histórico. Conteúdo clínico não vai para registro, erro, evento nem histórico.

mod atendimentos;
pub mod avisos;
mod catalogo;
mod frases;
mod leitura;
mod pacientes;
mod receitas;
pub mod resumo;
mod texto;

use axum::{
    Router,
    routing::{get, post, put},
};
use nucleo::App;

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/atendimentos", post(atendimentos::abre))
        .route("/atendimentos/{id}", get(atendimentos::le))
        .route("/atendimentos/{id}/rascunho", put(atendimentos::rascunho))
        .route("/atendimentos/{id}/encerrar", post(atendimentos::encerra))
        .route("/atendimentos/{id}/adendos", post(atendimentos::adendo))
        .route("/pacientes/{id}/linha", get(pacientes::linha))
        .route("/pacientes/{id}/alergias", get(pacientes::alergias).post(pacientes::registra_alergia))
        .route("/pacientes/{id}/alergias/{alergia}/retirar", post(pacientes::retira_alergia))
        .route("/frases", get(frases::lista))
        .route("/frases/{atalho}", put(frases::grava).delete(frases::apaga))
        .route("/medicamentos", get(catalogo::busca))
        .route("/receitas", post(receitas::cria))
        .route("/receitas/{id}", get(receitas::le).put(receitas::grava).delete(receitas::apaga))
        .route("/receitas/{id}/assinar", post(receitas::assina))
        .route("/receitas/{id}/cancelar", post(receitas::cancela))
}
