//! Números da clínica: o RDO de cada dia, os relatórios e a opinião dos pacientes. Aqui só se lê o que as outras
//! áreas gravam, e um número tem uma conta só: tela, planilha e papel saem da mesma função.

mod anotacoes;
mod arquivo;
mod contador;
mod desfazer;
mod desfeito;
mod fecha;
mod forma;
mod lista;
mod modelos;
mod opinioes;
mod palavras;
mod papel;
mod rdo;
mod retorno;

use axum::{
    Router,
    routing::{get, patch, post},
};
pub use desfazer::area;
use nucleo::App;
pub use rdo::{fecha_ontem, fecha_os_dias};

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/rdo", get(rdo::le))
        .route("/rdo/{dia}/papel", get(papel::rdo))
        .route("/rdo/anotacoes", post(anotacoes::anota))
        .route("/rdo/anotacoes/{id}", patch(anotacoes::muda))
        .route("/relatorios", get(lista::quais))
        .route("/relatorios/{id}", get(lista::um))
        .route("/relatorios/{id}/papel", get(papel::relatorio))
        .route("/contador", get(contador::ve).post(contador::baixa))
        .route("/caixa/mes", get(fecha::ve))
        .route("/caixa/mes/fechar", post(fecha::fecha))
        .route("/caixa/mes/reabrir", post(fecha::reabre))
        .route("/retorno", get(retorno::le))
        .route("/opinioes", get(opinioes::lista))
        .route("/opinioes/{id}/tratar", post(opinioes::trata))
}
