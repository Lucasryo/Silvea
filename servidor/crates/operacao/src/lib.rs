//! Painel do dia, estoque, recados, tarefas, passagem, mural, ajustes, horários, regras e mensagens.

mod ajustes;
mod desfazer;
mod dia;
mod estoque;
mod fim;
mod frases;
mod horarios;
mod mensagens;
mod mural;
mod painel;
mod passagem;
mod previsao;
mod recados;
mod regras;
mod rotinas;
mod tarefas;
mod tipos;

use axum::{
    Router,
    routing::{delete, get, patch, post, put},
};
use nucleo::App;

pub use desfazer::area;
pub use rotinas::relogio::{passa as passa_rotinas, roda_sempre as roda_rotinas};

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/painel", get(painel::painel))
        .route("/painel/fim", get(fim::falta))
        .route("/estoque", get(estoque::lista))
        .route("/estoque/itens", post(estoque::cria))
        .route("/estoque/itens/{id}", patch(estoque::muda))
        .route("/estoque/itens/{id}/movimentos", get(estoque::movimentos))
        .route("/estoque/movimentos", post(estoque::move_))
        .route("/recados", get(recados::canais))
        .route("/recados/canais", post(recados::cria_canal))
        .route("/recados/canais/{id}", patch(recados::muda_canal))
        .route("/recados/direta", post(recados::direta))
        // O mesmo pedaço do endereço é o canal ou o recado, conforme a rota.
        .route("/recados/{id}", get(recados::le).post(recados::envia))
        .route("/recados/{id}/lido", post(recados::lido))
        .route("/recados/{id}/resposta", put(recados::responde))
        .route("/tarefas", get(tarefas::lista).post(tarefas::cria))
        .route("/tarefas/{id}/feita", post(tarefas::feita))
        .route("/passagem", get(passagem::do_dia).post(passagem::passa))
        .route("/passagem/{id}/lida", post(passagem::recebe))
        .route("/mural", get(mural::lista).post(mural::publica))
        .route("/mural/{id}", delete(mural::tira))
        .route("/mural/{id}/lido", post(mural::lido))
        .route("/ajustes", get(ajustes::lista))
        .route("/ajustes/{chave}", put(ajustes::muda))
        .route("/horarios", get(horarios::le).put(horarios::grava))
        .route("/feriados/{dia}", put(horarios::feriado).delete(horarios::tira_feriado))
        .route("/regras", get(regras::lista).post(regras::cria))
        .route("/regras/ordem", put(regras::ordem))
        .route("/regras/testar", post(regras::testa))
        .route("/regras/entender", post(rotinas::entende::entende))
        .route("/regras/provar", post(rotinas::prova::prova))
        .route("/regras/feitos", get(rotinas::feitos::lista))
        .route("/regras/feitos/desfazer", post(rotinas::feitos::desfaz))
        .route("/regras/{id}", patch(regras::muda))
        .route("/mensagens", get(mensagens::lista).post(mensagens::cria))
        .route("/mensagens/{id}/aprovar", post(mensagens::aprova))
        .route("/mensagens/{id}/enviada", post(mensagens::enviada))
        .route("/mensagens/{id}/cancelar", post(mensagens::cancela))
}
