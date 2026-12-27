//! Documentos, links do paciente, pré-consulta, chegada pelo celular e consentimentos.
//! Contrato em `docs/API-GESTAO.md`.
//!
//! Dois lados que não se misturam: a equipe entra com sessão e permissão; o paciente entra só por
//! `porta`, com o segredo do link e a chave de quem abre, e enxerga um assunto só.

mod avisos;
mod certo;
mod chegada;
mod consentimentos;
mod de_que_area;
mod desfazer;
mod documentos;
pub mod links;
mod lote;
mod modelos;
mod opiniao;
mod paciente;
mod para_casa;
mod perguntas;
pub mod porta;
mod preconsulta;
mod presenca;
mod prontos;
pub mod resumo;
mod texto;

use axum::{
    Router,
    http::{HeaderValue, header},
    middleware::map_response,
    response::Response,
    routing::{get, post, put},
};
pub use desfazer::area;
use nucleo::App;

pub fn rotas() -> Router<App> {
    let paciente = Router::new()
        .route("/p/abrir", post(paciente::abre))
        .route("/p/preconsulta", put(preconsulta::grava))
        .route("/p/preconsulta/enviar", post(preconsulta::envia))
        .route("/p/chegada", post(chegada::chega))
        .route("/p/pagar", post(chegada::paga))
        .route("/p/atraso", post(chegada::atrasa))
        .route("/p/presenca", post(presenca::responde))
        .route("/p/papel", get(paciente::papel))
        .route("/p/documento/assinar", post(paciente::assina))
        .route("/p/opiniao", post(opiniao::responde))
        .route("/p/orcamento/resposta", post(paciente::responde))
        .route("/p/para-casa/marcar", post(para_casa::marca))
        .route("/p/para-casa/desmarcar", post(para_casa::desmarca))
        .layer(map_response(nao_guarda));
    Router::new()
        .route("/documentos", get(documentos::lista).post(documentos::cria))
        .route("/documentos/modelos", get(modelos::lista))
        .route("/documentos/modelos/{id}", put(modelos::grava))
        .route("/documentos/{id}", get(documentos::le).put(documentos::grava).delete(documentos::apaga))
        .route("/documentos/{id}/papel", get(documentos::papel))
        .route("/para-assinar", get(lote::fila))
        .route("/assinar-lote", post(lote::assina))
        .route("/documentos/{id}/emitir", post(documentos::emite))
        .route("/documentos/{id}/cancelar", post(documentos::cancela))
        .route("/links", post(links::cria))
        .route("/pacientes/{id}/consentimentos", get(consentimentos::lista).post(consentimentos::registra))
        .route("/preconsultas/{compromisso}", get(preconsulta::le))
        .route("/preconsultas/{compromisso}/conferir", post(preconsulta::confere))
        .route("/avisos", get(avisos::lista))
        .route("/avisos/{id}/conferir", post(avisos::confere))
        .merge(paciente)
}

/// O celular pode ser emprestado: nada do lado do paciente fica guardado, nem no erro.
pub async fn nao_guarda(mut r: Response) -> Response {
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}
