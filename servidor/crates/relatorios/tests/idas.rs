//! Quantas vezes o RDO vai ao banco. Fica sozinho no arquivo: com outro teste ao lado, o aviso do sqlx se perde.
#![allow(clippy::unwrap_used)]
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use apoio::Banca;
use nucleo::Cargo;
use sqlx::PgPool;

/// A gerência abrindo um dia comum. Eram 35.
const NO_MAXIMO: usize = 26;

/// Conta as consultas que saem para o banco, pelo aviso que o próprio sqlx dá de cada uma.
#[derive(Clone, Default)]
struct Idas(Arc<AtomicUsize>);

impl tracing::Subscriber for Idas {
    fn enabled(&self, m: &tracing::Metadata<'_>) -> bool {
        m.target() == "sqlx::query"
    }
    fn event(&self, e: &tracing::Event<'_>) {
        // Conexão que nasce no meio da conta traz o preparo dela: não é ida do pedido.
        let mut preparo = false;
        e.record(&mut |c: &tracing::field::Field, v: &dyn std::fmt::Debug| {
            preparo |= c.name() == "summary" && format!("{v:?}").contains("set role");
        });
        if !preparo {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_rdo_vai_ao_banco_so_o_que_precisa(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    let abre = async || b.pede(0, Cargo::Gerencia, "GET", "/rdo?dia=2026-12-07", None).await.0;
    // A primeira vez também busca a sessão e os módulos, que depois ficam na memória.
    assert_eq!(abre().await, 200);
    let idas = Idas::default();
    let conta = tracing::subscriber::set_default(idas.clone());
    assert_eq!(abre().await, 200);
    drop(conta);
    let n = idas.0.load(Ordering::Relaxed);
    assert!((1..=NO_MAXIMO).contains(&n), "o RDO fez {n} consultas");
}
