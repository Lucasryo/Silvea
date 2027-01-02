//! Agenda, pacientes, lista de espera e aviso ao vivo.

mod abertas;
mod bloqueios;
mod catalogo;
mod compromissos;
mod confirmacoes;
mod desfazer;
mod espera;
mod grade;
mod movimentos;
mod pacientes;
mod papel;
mod precos;
mod quem;
mod retornos;
mod series;
mod situacao;
mod tipos;
mod troca;
pub mod vagas;
mod vazamento;
mod vivo;

use std::sync::Arc;

use axum::{
    Extension, Router,
    routing::{delete, get, patch, post, put},
};
use nucleo::App;

pub use desfazer::area;
pub use tipos::{Dia, Hora, traduz};

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/pacientes", get(pacientes::lista).post(pacientes::cria))
        .route("/pacientes/parecidas", post(pacientes::parecidas))
        .route("/pacientes/{id}", get(pacientes::um).patch(pacientes::muda))
        .route("/pacientes/{id}/movimentos", get(movimentos::lista))
        .route("/agenda", get(grade::agenda))
        .route("/agenda/papel", get(papel::agenda))
        .route("/compromissos/{id}/comprovante", get(papel::comprovante))
        .route("/agenda/vagas", get(vagas::vagas))
        .route("/agenda/compromissos", post(compromissos::marca))
        .route("/agenda/compromissos/{id}", patch(compromissos::move_).get(compromissos::um))
        .route("/agenda/compromissos/{id}/conta", get(compromissos::ve_conta))
        .route("/agenda/compromissos/{id}/situacao", post(compromissos::situacao))
        .route("/agenda/compromissos/{id}/retorno", post(retornos::pede))
        .route("/agenda/compromissos/{id}/pedido", post(confirmacoes::pede))
        .route("/agenda/confirmacoes", get(confirmacoes::lista))
        .route("/agenda/precos", get(precos::precos))
        .route("/agenda/quem/{paciente_id}", get(quem::quem))
        .route("/agenda/abertas", get(abertas::lista))
        .route("/agenda/abertas/{id}", post(abertas::cuida))
        .route("/agenda/abertas/{id}/chamados", post(abertas::chama))
        .route("/agenda/chamados/{id}", patch(abertas::responde))
        .route("/agenda/vazamento", get(vazamento::mapa))
        .route("/agenda/trocar", post(troca::troca))
        .route("/agenda/encaixe", get(troca::encaixe))
        .route("/agenda/retornos", get(retornos::lista))
        .route("/agenda/series", post(series::cria))
        .route("/agenda/series/ver", post(series::ve))
        .route("/agenda/series/{id}", get(series::uma).patch(series::muda))
        .route("/agenda/series/{id}/cancelar", post(series::cancela))
        .route("/agenda/catalogo", get(catalogo::tudo))
        .route("/agenda/salas/{id}", put(catalogo::sala))
        .route("/agenda/equipamentos/{id}", put(catalogo::equipamento))
        .route("/agenda/tipos/{id}", put(catalogo::tipo))
        .route("/agenda/motivos/{id}", put(catalogo::motivo))
        .route("/agenda/espera", get(espera::lista).post(espera::entra))
        .route("/agenda/espera/{id}", delete(espera::sai).patch(espera::muda))
        .route("/agenda/bloqueios", post(bloqueios::cria))
        .route("/agenda/bloqueios/{id}", delete(bloqueios::tira))
        .layer(Extension(Arc::new(grade::Memoria::default())))
}

/// Rotas que ficam abertas o dia inteiro e não ocupam vaga de pedido comum.
pub fn rotas_ao_vivo() -> Router<App> {
    Router::new().route("/ao-vivo", get(vivo::ao_vivo)).layer(Extension(Arc::new(vivo::Prontos::default())))
}
