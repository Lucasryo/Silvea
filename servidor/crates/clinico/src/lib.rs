//! Prontuário e receita. Texto clínico não se perde nem muda depois de encerrado, sugestão avisa e nunca
//! decide, e toda leitura entra no histórico. Conteúdo clínico não vai para registro, erro, evento nem histórico.

mod arcada;
pub mod assinar;
mod atendimentos;
pub mod avisos;
mod boca;
mod catalogo;
pub mod cita;
mod cobre;
mod corta;
mod cuidado;
mod dentro;
mod desfazer;
mod duvida;
mod eletrolito;
mod engano;
pub mod escrita;
mod estranha;
pub mod farmacia;
mod ficha;
mod frases;
mod gramatica;
mod infusao;
mod jeito;
mod leitura;
mod marcas;
mod pacientes;
pub mod papel;
pub mod passado;
mod receitas;
mod relido;
pub mod resumo;
mod ritmo;
mod selo;
mod texto;
mod trechos;

use axum::{
    Router,
    routing::{get, post, put},
};
pub use desfazer::area;
use nucleo::App;
pub use selo::{confere_os_selos, confere_sempre};

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/atendimentos", post(atendimentos::abre))
        .route("/atendimentos/abertos", get(atendimentos::abertos))
        .route("/atendimentos/{id}", get(atendimentos::le))
        .route("/atendimentos/{id}/rascunho", put(atendimentos::rascunho))
        .route("/atendimentos/{id}/servicos", get(atendimentos::servicos))
        .route("/atendimentos/{id}/encerrar", post(atendimentos::encerra))
        .route("/atendimentos/{id}/papel", get(papel::atendimento))
        .route("/atendimentos/{id}/selo", get(selo::ve))
        .route("/atendimentos/{id}/adendos", post(atendimentos::adendo))
        .route("/atendimentos/{id}/relido", get(relido::ve))
        .route("/atendimentos/{id}/alergias-de-outro", post(relido::nao_e_da_pessoa))
        .route("/atendimentos/{id}/trechos", get(trechos::ve).post(trechos::nao_vai))
        .route("/pacientes/papel", get(ficha::vazia))
        .route("/pacientes/{id}/papel", get(ficha::do_paciente))
        .route("/atendimentos/{id}/mover", get(engano::ve).post(engano::move_de_paciente))
        .route("/atendimentos/{id}/engano", post(engano::marca))
        .route("/pacientes/{id}/linha", get(pacientes::linha))
        .route("/pacientes/{id}/alergias", get(pacientes::alergias).post(pacientes::registra_alergia))
        .route("/pacientes/{id}/alergias-de-outro", post(passado::nao_e_da_pessoa))
        .route("/pacientes/{id}/alergias/nenhuma", post(pacientes::sem_alergia))
        .route("/pacientes/{id}/alergias/{alergia}/retirar", post(pacientes::retira_alergia))
        .route("/frases", get(frases::lista))
        .route("/frases/{atalho}", put(frases::grava).delete(frases::apaga))
        .route("/medicamentos", get(catalogo::busca))
        .route("/medicamentos/duvida", get(duvida::ve))
        .route("/receitas", get(receitas::minhas).post(receitas::cria))
        .route("/receitas/como-sai", post(receitas::como_sai))
        .route("/receitas/costumo", get(receitas::costumo))
        .route("/receitas/{id}", get(receitas::le).put(receitas::grava).delete(receitas::apaga))
        .route("/receitas/{id}/papel", get(papel::receita))
        .route("/receitas/{id}/assinar", post(receitas::assina))
        .route("/receitas/{id}/cancelar", post(receitas::cancela))
        .route("/pacientes/{id}/arcada", get(arcada::le).put(arcada::grava))
        .route("/pacientes/{id}/arcada/versoes", get(arcada::versoes))
        .route("/pacientes/{id}/arcada/versoes/{versao}", get(arcada::versao))
        .route("/pacientes/{id}/arcada/orcamento", post(arcada::orca))
        .route("/infusoes", get(infusao::lista).post(infusao::cria))
        .route("/infusoes/sala", get(infusao::sala))
        .route("/infusoes/{id}", get(infusao::le).put(infusao::grava))
        .route("/infusoes/{id}/papel", get(infusao::papel))
        .route("/infusoes/{id}/assinar", post(infusao::assina))
        .route("/infusoes/{id}/checagens", post(infusao::checa))
        .route("/infusoes/{id}/poltrona", put(infusao::poltrona))
        .route("/infusoes/{id}/encerrar", post(infusao::encerra))
        .route("/infusoes/{id}/suspender", post(infusao::suspende))
}
