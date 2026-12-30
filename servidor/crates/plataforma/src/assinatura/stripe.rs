//! O Stripe. Só fala e traduz: não lê nem escreve o banco.

use nucleo::App;
use time::OffsetDateTime;

use super::{
    Conta,
    fornecedor::{Aviso, ComoFicou, Falha, Foto, NovoCliente, Pagina, Pedido, Volta},
};

fn ainda_nao<T>() -> Volta<T> {
    Err(Falha { porque: "a cobrança ainda não fala com o fornecedor".into(), de_vez: true })
}

/// A chave serve? Não muda nada lá.
pub async fn prova(_app: &App, _c: &Conta) -> Volta<()> {
    ainda_nao()
}

/// Repetir com a mesma clínica devolve o mesmo cliente.
pub async fn cria_cliente(_app: &App, _c: &Conta, _n: &NovoCliente) -> Volta<String> {
    ainda_nao()
}

pub async fn abre_pagina(_app: &App, _c: &Conta, _p: &Pedido) -> Volta<Pagina> {
    ainda_nao()
}

pub async fn pagina(_app: &App, _c: &Conta, _fora: &str) -> Volta<ComoFicou> {
    ainda_nao()
}

/// Fecha a página para ninguém mais pagar por ela. Já paga ou já vencida não é falha: devolve como ficou.
pub async fn fecha_pagina(_app: &App, _c: &Conta, _fora: &str) -> Volta<ComoFicou> {
    ainda_nao()
}

pub async fn assinatura(_app: &App, _c: &Conta, _fora: &str) -> Volta<Foto> {
    ainda_nao()
}

/// Onde a gerência troca o cartão, vê os recibos e cancela.
pub async fn portal(_app: &App, _c: &Conta, _cliente: &str, _volta: &str) -> Volta<String> {
    ainda_nao()
}

/// Passa a cobrar outro valor da próxima vez. Nada é cobrado agora.
pub async fn muda_valor(_app: &App, _c: &Conta, _fora: &str, _valor: i64) -> Volta<()> {
    ainda_nao()
}

/// Para de cobrar já. Não devolve o que entrou. Já cancelada não é falha.
pub async fn cancela(_app: &App, _c: &Conta, _fora: &str) -> Volta<()> {
    ainda_nao()
}

/// O aviso veio mesmo do Stripe, e agora? Confere o corpo como chegou, antes de ler qualquer coisa dele.
#[must_use]
pub fn confere_aviso(
    _segredo: &str,
    _corpo: &[u8],
    _cabecalho: &str,
    _agora: OffsetDateTime,
) -> Option<Aviso> {
    None
}
