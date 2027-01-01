//! Preços, orçamentos, caixa, produção, repasses e a visão da direção.
//! Contrato em `docs/API-GESTAO.md`.

mod autorizacoes;
mod balcao;
mod banco;
mod caixa;
mod chance;
mod conta;
mod convenios;
mod corrige;
mod credito;
mod custo;
mod desfazer;
mod devedores;
mod dinheiro;
mod direcao;
mod extrato;
pub mod fica;
mod fora_da_conta;
mod frente;
mod gaveta;
mod leitor;
mod mes;
mod ocupacao;
mod orcamentos;
mod pacotes;
mod papel;
mod pix;
mod precos;
mod producao;
mod reajuste;
mod recebe;
pub mod refaz;
mod regras;
mod repasses;
mod taxas;
mod tipos;

use std::time::Duration;

use axum::{
    Router,
    extract::Request,
    middleware::{Next, from_fn},
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
};
use nucleo::{App, Erro};

pub use banco::{olha_sempre as pergunta_ao_banco, uma_volta as pergunta_uma_vez};
pub use desfazer::area;
pub use pix::{completa as completa_o_pix, da_vez as pix_da_vez, da_visita as pix_da_visita, paga_a_visita};

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/procedimentos", get(precos::procedimentos))
        .route("/procedimentos/{id}", put(precos::grava_procedimento))
        .route("/precos/reajuste", post(reajuste::reajusta))
        .route("/convenios", get(precos::convenios))
        .route("/convenios/{id}", get(convenios::ficha::ve).put(precos::grava_convenio))
        .route("/convenios/caminho", get(convenios::caminho))
        .route("/convenios/linhas", get(convenios::linhas))
        .route("/convenios/aviso", get(convenios::aviso::ve))
        .route("/convenios/opcoes", get(convenios::vinculo::opcoes))
        .route("/convenios/a-vincular", get(convenios::vinculo::a_vincular))
        .route("/convenios/vincular", post(convenios::vinculo::vincula))
        .route("/convenios/{id}/extrato", get(convenios::conta::extrato))
        .route("/convenios/{id}/numeros", get(convenios::conta::numeros))
        .route("/convenios/cobrar", post(convenios::lote::cobra))
        .route("/convenios/{id}/ficha", put(convenios::ficha::grava))
        .route("/convenios/{id}/servicos", put(convenios::ficha::servicos))
        .route("/convenios/{id}/precos", post(convenios::ficha::precos))
        .route("/convenios/{id}/enviar", post(convenios::lote::envia))
        .route("/convenios/{id}/receber", post(convenios::lote::recebe))
        .route("/convenios/{id}/negar", post(convenios::lote::nega))
        .route("/guias", get(convenios::guias::lista))
        .route("/guias/papel", get(convenios::guias::papel))
        .route("/guias/quais", get(convenios::guias::quais))
        .route("/guias/{id}", put(convenios::guias::muda))
        .route("/guias/{id}/cadastro", put(convenios::guias::completa))
        .route("/guias/ocupacao/{profissional_id}", put(convenios::guias::ocupacao))
        .route("/glosas", get(convenios::glosas::lista))
        .route("/glosas/{id}", patch(convenios::glosas::muda))
        .route("/glosas/{id}/papel", get(convenios::glosas::carta))
        .route("/orcamentos", get(orcamentos::lista).post(orcamentos::cria))
        .route("/orcamentos/quadro", get(orcamentos::quadro))
        .route("/orcamentos/{id}", get(orcamentos::um).put(orcamentos::muda))
        .route("/orcamentos/{id}/papel", get(papel::orcamento))
        .route("/orcamentos/{id}/aprovar", post(orcamentos::aprova_desconto))
        .route("/orcamentos/{id}/enviar", post(orcamentos::envia))
        .route("/orcamentos/{id}/resposta", post(orcamentos::responde))
        .route("/autorizacoes", get(autorizacoes::lista).post(autorizacoes::pede))
        .route("/autorizacoes/{id}", patch(autorizacoes::muda))
        .route("/caixa", get(caixa::lista).post(caixa::lanca))
        .route("/caixa/maiores", get(caixa::maiores))
        .route("/caixa/gaveta", get(gaveta::ve).post(gaveta::confere))
        .route("/caixa/frente", get(frente::ve))
        .route("/caixa/taxas", get(taxas::ve))
        .route("/caixa/saldo", post(frente::diz_o_saldo))
        .route("/caixa/{id}/adiar", post(caixa::adia))
        .route("/caixa/{id}/confirmar", post(caixa::confirma))
        .route("/caixa/{id}/cancelar", post(caixa::cancela))
        .route("/caixa/{id}/devolver", get(fica::antes_de_devolver).post(corrige::devolve))
        .route("/caixa/{id}/forma", post(corrige::troca_forma))
        .route("/caixa/{id}/dividir", post(corrige::divide))
        .route("/caixa/{id}/desconto", post(corrige::desconta))
        .route("/caixa/{id}/pix", get(pix::cobra))
        .route("/caixa/{id}/caiu", get(credito::caiu))
        .route("/caixa/{id}/credito", post(credito::usa))
        .route("/balcao/{compromisso_id}", get(balcao::ve).post(recebe::na_visita))
        .route("/balcao/saida", get(balcao::saida))
        .route("/balcao/sem-conta", get(balcao::sem_conta))
        .route("/balcao/paciente/{paciente_id}", get(balcao::ve_da_pessoa).post(recebe::da_pessoa))
        .route("/extrato", get(extrato::ve))
        .route("/extrato/linhas", get(extrato::linhas))
        .route("/extrato/responder", post(extrato::responde))
        .route("/extrato/fechar", post(extrato::fecha))
        .route("/extrato/repete", post(extrato::repete))
        .route("/extrato/maquininha", get(extrato::maquininha::ve))
        .route("/extrato/maquininha/combinado", put(extrato::maquininha::combina))
        .route("/custo", get(custo::ve).put(custo::diz))
        .route("/pacotes-vendidos", get(pacotes::lista).post(pacotes::vende))
        .route("/pacotes-vendidos/{id}", get(pacotes::abre_um).put(pacotes::muda))
        .route("/pacotes-vendidos/{id}/usos", post(pacotes::usa))
        .route("/pacotes-vendidos/{id}/usos/{uso}/tirar", post(pacotes::tira))
        .route("/pacotes-vendidos/{id}/parar", post(pacotes::para))
        .route("/devedores", get(devedores::lista))
        .route("/devedores/{paciente_id}/conversas", post(devedores::anota))
        .route("/devedores/{paciente_id}/parcelar", post(devedores::parcela))
        .route("/pix", get(pix::ve).put(pix::troca))
        .route("/pix/banco", get(banco::ve).put(banco::liga))
        .route("/pix/banco/olhar", post(banco::olha_agora))
        .route("/pix/banco/desligar", post(banco::desliga))
        .route("/pix/ultimos", get(banco::ultimos).post(banco::e_desta))
        .route("/pix/conferir", get(banco::estranhos))
        .route("/pix/conferir/{id}", post(banco::confere))
        .route("/producao", post(producao::lanca))
        .route("/producao/{id}", patch(producao::muda))
        .route("/repasses", get(repasses::resumo))
        .route("/repasses/{profissional_id}/linhas", get(repasses::linhas))
        .route("/repasses/{profissional_id}/papel", get(papel::repasse))
        .route("/repasses/regras", get(regras::lista).post(regras::cria))
        .route("/repasses/regras/{id}/encerrar", post(regras::encerra))
        .route("/repasses/ajustes", post(regras::ajusta))
        .route("/repasses/contar", post(fora_da_conta::conta))
        .route("/repasses/fechar", post(repasses::fecha))
        .route("/repasses/reabrir", post(repasses::reabre))
        .route("/direcao", get(direcao::direcao))
        .route("/metas/{mes}", put(direcao::define_meta))
}

/// O extrato passa dos 512 KB dos pedidos comuns. Confere a permissão antes de ler um byte e tem o próprio teto.
pub fn rotas_de_arquivo() -> Router<App> {
    Router::new().route("/extrato/arquivos", post(extrato::recebe)).layer(from_fn(com_prazo))
}

async fn com_prazo(p: Request, segue: Next) -> Response {
    tokio::time::timeout(Duration::from_secs(60), segue.run(p))
        .await
        .unwrap_or_else(|_| Erro::Cheio.into_response())
}
