//! Preços, orçamentos, caixa, produção, repasses e a visão da direção.
//! Contrato em `docs/API-GESTAO.md`.

mod autorizacoes;
mod caixa;
mod chance;
mod conta;
mod dinheiro;
mod direcao;
mod ocupacao;
mod orcamentos;
mod papel;
mod precos;
mod producao;
mod regras;
mod repasses;
mod tipos;

use axum::{
    Router,
    routing::{get, patch, post, put},
};
use nucleo::App;

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/procedimentos", get(precos::procedimentos))
        .route("/procedimentos/{id}", put(precos::grava_procedimento))
        .route("/convenios", get(precos::convenios))
        .route("/convenios/{id}", put(precos::grava_convenio))
        .route("/orcamentos", get(orcamentos::lista).post(orcamentos::cria))
        .route("/orcamentos/quadro", get(orcamentos::quadro))
        .route("/orcamentos/{id}", get(orcamentos::um).put(orcamentos::muda))
        .route("/orcamentos/{id}/papel", get(papel::orcamento))
        .route("/orcamentos/{id}/enviar", post(orcamentos::envia))
        .route("/orcamentos/{id}/resposta", post(orcamentos::responde))
        .route("/autorizacoes", get(autorizacoes::lista).post(autorizacoes::pede))
        .route("/autorizacoes/{id}", patch(autorizacoes::muda))
        .route("/caixa", get(caixa::lista).post(caixa::lanca))
        .route("/caixa/{id}/confirmar", post(caixa::confirma))
        .route("/caixa/{id}/cancelar", post(caixa::cancela))
        .route("/producao", post(producao::lanca))
        .route("/producao/{id}", patch(producao::muda))
        .route("/repasses", get(repasses::resumo))
        .route("/repasses/{profissional_id}/linhas", get(repasses::linhas))
        .route("/repasses/{profissional_id}/papel", get(papel::repasse))
        .route("/repasses/regras", get(regras::lista).post(regras::cria))
        .route("/repasses/regras/{id}/encerrar", post(regras::encerra))
        .route("/repasses/ajustes", post(regras::ajusta))
        .route("/repasses/fechar", post(repasses::fecha))
        .route("/direcao", get(direcao::direcao))
        .route("/metas/{mes}", put(direcao::define_meta))
}
