//! O animal é o paciente e o tutor é quem responde: cadastro, conta de dose, prevenção,
//! internação, cirurgia e óbito. O mapa do pé, da podologia, mora aqui também. Contrato em `docs/API-AREAS.md`.

use axum::{
    Router,
    routing::{delete, get, patch, post},
};
use nucleo::App;

mod anestesia;
mod animais;
mod cirurgia;
mod desfazer;
mod doses;
mod internacao;
mod obito;
mod pes;
mod prevencao;
mod racas;
mod tipos;
mod tutores;

pub use desfazer::area;

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/tutores", get(tutores::lista).post(tutores::cria))
        .route("/tutores/{id}", get(tutores::ve).patch(tutores::muda))
        .route("/animais", get(animais::lista).post(animais::cria))
        .route("/pacientes/{id}/animal", get(animais::ve).patch(animais::muda))
        .route("/pacientes/{id}/animal/tutor", post(animais::troca_tutor))
        .route("/racas", get(racas::lista))
        .route("/doses", post(doses::faz))
        .route("/internacao", get(internacao::painel).post(internacao::interna))
        .route("/internacao/{id}", get(internacao::ve).patch(internacao::muda))
        .route("/internacao/{id}/cuidados/{cuidado}/fiz", post(internacao::fiz))
        .route("/internacao/{id}/alta", post(internacao::alta))
        .route("/pacientes/{id}/internacoes", get(internacao::do_paciente))
        .route("/pacientes/{id}/obito", post(obito::registra))
        .route("/pacientes/{id}/obito/voltar", post(obito::volta))
        .route("/pacientes/{id}/prevencoes", get(prevencao::lista).post(prevencao::cria))
        .route("/prevencoes/vencendo", get(prevencao::vencendo))
        .route("/prevencoes/{id}", delete(prevencao::apaga))
        .route("/cirurgias", get(cirurgia::lista))
        .route("/pacientes/{id}/cirurgias", get(cirurgia::do_paciente).post(cirurgia::cria))
        .route("/cirurgias/usados", get(cirurgia::usados))
        .route("/cirurgias/{id}", get(cirurgia::ve).patch(cirurgia::muda))
        .route("/cirurgias/{id}/linha", post(cirurgia::anota))
        .route("/cirurgias/{id}/linha/{ponto}", delete(cirurgia::tira))
        .route("/cirurgias/{id}/encerrar", post(cirurgia::encerra))
        .route("/cirurgias/{id}/papel", get(cirurgia::papel))
        .route("/pacientes/{id}/pes", get(pes::lista).post(pes::cria))
        .route("/pes/{id}", patch(pes::muda))
}
