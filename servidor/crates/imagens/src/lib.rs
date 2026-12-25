//! Exames de imagem: do aparelho ao prontuário certo, e do prontuário ao visor. A Ponte entrega, aqui se guarda, se lê
//! o que o arquivo diz e se acha de quem é. O contrato está em `docs/API-IMAGENS.md`.

mod aparelhos;
mod casar;
mod chega;
mod comum;
mod desfazer;
mod dicom;
mod estudos;
mod marcas;
mod pedidos;
mod ponte;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{get, patch, post, put},
};
pub use desfazer::area;
use nucleo::App;

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/ponte/parear", post(ponte::pareia))
        .route("/ponte/batida", post(ponte::batida))
        .route("/ponte/lista", get(ponte::lista))
        .route("/ponte/pedidos/{id}", post(ponte::responde))
        .route("/pacientes/{id}/imagens", get(estudos::do_paciente))
        .route("/pacientes/{id}/imagens/medidas", get(marcas::no_tempo))
        .route("/pacientes/{id}/imagens/pedidos", post(pedidos::cria))
        .route("/imagens/pedidos/{id}/cancelar", post(pedidos::cancela))
        .route("/imagens/sem-dono", get(estudos::sem_dono))
        .route("/imagens/estudos/{id}", get(estudos::um))
        .route("/imagens/estudos/{id}/ligar", post(estudos::liga))
        .route("/imagens/estudos/{id}/soltar", post(estudos::solta))
        .route("/imagens/estudos/{id}/tirar", post(estudos::tira))
        .route("/imagens/estudos/{id}/marcas", post(marcas::cria))
        .route("/imagens/marcas/{id}", patch(marcas::muda).delete(marcas::apaga))
        .route("/imagens/aparelhos", get(aparelhos::lista).post(aparelhos::cria_aparelho))
        .route("/imagens/aparelhos/{id}", patch(aparelhos::muda_aparelho).delete(aparelhos::tira_aparelho))
        .route("/imagens/pacs/{id}", put(aparelhos::guarda_pacs).delete(aparelhos::tira_pacs))
        .route("/imagens/pastas/{id}", put(aparelhos::guarda_pasta).delete(aparelhos::tira_pasta))
        .route("/imagens/ajustes", patch(aparelhos::ajusta))
        .route("/imagens/testar", post(aparelhos::testa))
        .route("/imagens/pontes/codigo", post(aparelhos::codigo))
        .route("/imagens/pontes/{id}/cortar", post(aparelhos::corta))
}

/// Fora do teto de tamanho e da fila comum: imagem é grande e demora. Cada uma tem o próprio teto e a própria fila.
pub fn rotas_de_arquivo() -> Router<App> {
    Router::new()
        .route("/ponte/instancias/{sha256}", put(chega::recebe).layer(DefaultBodyLimit::disable()))
        .route("/imagens/instancias/{id}/arquivo", get(estudos::arquivo))
}
