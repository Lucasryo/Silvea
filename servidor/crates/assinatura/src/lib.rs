//! Assinatura com certificado A1 da ICP-Brasil, do `.pfx` até o papel assinado e a página que confere.
//!
//! - [`certificado`] abre o arquivo e confere quem é; [`chave`] cifra; [`certificados`] guarda e entrega a [`Caneta`];
//! - [`cms`] e [`pdf`] assinam;
//! - [`dados`] lê a clínica, o paciente e o profissional para o papel;
//! - [`papeis`] desenha, assina, guarda e entrega; [`conferir`] é a página pública do QR.
//!
//! Não consulta lista de revogados: certificado cancelado na emissora ainda assina aqui, e é o validador do ITI que
//! aponta.

pub mod certificado;
pub mod certificados;
pub mod chave;
pub mod cms;
pub mod conferir;
pub mod dados;
mod der;
pub mod ligacao;
pub mod papeis;
pub mod pdf;
pub mod pfx;
pub mod saude;
#[cfg(feature = "teste")]
pub mod teste;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{get, post},
};
use nucleo::App;

pub use certificado::{aceita_raiz_de_teste, em_teste};
pub use certificados::Caneta;
pub use dados::Casa;

/// Dentro de `/api/v1`.
pub fn rotas() -> Router<App> {
    Router::new()
        .route(
            "/eu/certificado",
            get(certificados::ve_da_pessoa)
                .post(certificados::previa_da_pessoa)
                .delete(certificados::tira_da_pessoa),
        )
        .route("/eu/certificado/confirmar", post(certificados::confirma_da_pessoa))
        .route(
            "/clinica/certificado",
            get(certificados::ve_da_nota)
                .post(certificados::previa_da_nota)
                .delete(certificados::tira_da_nota),
        )
        .route("/clinica/certificado/confirmar", post(certificados::confirma_da_nota))
        .route("/papeis/{id}", get(papeis::le))
        .route("/c/{codigo}", get(conferir::ve).post(conferir::abre))
        // 64 KB de arquivo em base64, com a senha e o PIN.
        .layer(DefaultBodyLimit::max(96 * 1024))
}

/// Na raiz do endereço da clínica: é o que o QR abre, e quem abre não tem sessão.
pub fn rotas_publicas() -> Router<App> {
    Router::new()
        .route("/c/{codigo}", get(conferir::pagina).post(conferir::pagina_aberta))
        .route("/c/{codigo}/arquivo", get(conferir::arquivo))
        .layer(DefaultBodyLimit::max(4 * 1024))
}
