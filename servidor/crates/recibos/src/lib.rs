//! O papel do dinheiro: recibo numerado, recibo anual para o imposto de renda e nota de serviço no padrão nacional.
//! Contrato em `docs/API-GESTAO.md`.
//!
//! - [`recibos`] e [`anual`]: a clínica mesma dá;
//! - [`notas`] cuida do rascunho até a fila, [`dps`] monta o arquivo, [`assina`] assina e [`fila`] manda;
//! - [`reforma`] diz o IBS e a CBS de cada nota, com as datas e os códigos num lugar só;
//! - [`emissor`] é a porta de quem emite. Hoje só há o desligado: ver o que falta lá.

mod anual;
mod assina;
mod atendeu;
mod config;
mod desfazer;
mod dps;
pub mod emissor;
mod fila;
mod notas;
mod recebe;
mod receita_arquivo;
mod receita_saude;
mod recibos;
mod reforma;
mod tipos;

use std::sync::Arc;

use axum::{
    Extension, Router,
    routing::{get, post, put},
};
use nucleo::App;

pub use desfazer::area;
pub use emissor::{Desligado, Emissor};
pub use fila::{manda, manda_sempre};

/// Quem emite as notas, dividido por todas as rotas.
pub type Porta = Arc<dyn Emissor>;

pub fn rotas(porta: Porta) -> Router<App> {
    Router::new()
        .route("/recibos", get(recibos::lista).post(recibos::cria))
        .route("/recibos/{id}", get(recibos::um))
        .route("/recibos/{id}/pdf", get(recibos::pdf))
        .route("/recibos/{id}/cancelar", post(recibos::cancela))
        .route("/pacientes/{id}/pagamentos", get(anual::pagamentos))
        .route("/pacientes/{id}/recibo-anual", get(anual::pdf))
        .route("/pagamentos/{id}/quem-atendeu", put(atendeu::diz))
        .route("/receita-saude", get(receita_saude::lista).post(receita_saude::marca))
        .route("/receita-saude/arquivo", get(receita_arquivo::arquivo))
        .route("/receita-saude/aviso", get(receita_saude::aviso))
        .route("/receita-saude/desmarcar", post(receita_saude::desmarca))
        .route("/notas", get(notas::lista).post(notas::cria))
        .route("/notas/por-fazer", get(notas::por_fazer))
        .route("/notas/configuracao", get(config::le).put(config::grava))
        .route("/notas/{id}", get(notas::um).put(notas::muda))
        .route("/notas/{id}/emitir", post(notas::emite))
        .route("/notas/{id}/recolher", post(notas::recolhe))
        .route("/notas/{id}/cancelar", post(notas::cancela))
        .route("/notas/{id}/substituir", post(notas::substitui))
        .route("/notas/{id}/xml", get(notas::xml))
        .layer(Extension(porta))
}
