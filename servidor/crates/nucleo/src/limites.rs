//! Quando passa do que o servidor aguenta, é melhor recusar um pouco e rápido do que atrasar todo mundo.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::Duration,
};

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
};
use tokio::sync::Semaphore;

use crate::{App, Erro, senha::Filas};

const ESPERA: Duration = Duration::from_millis(500);
/// Nenhuma rota comum demora isto. Passou, solta a vaga e a transação.
const PRAZO: Duration = Duration::from_secs(10);

pub struct Limites {
    vagas: Arc<Semaphore>,
    pub(crate) senha: Filas,
    recusas: AtomicU64,
}

impl Limites {
    pub(crate) fn novo(simultaneos: usize) -> Self {
        Self {
            vagas: Arc::new(Semaphore::new(simultaneos)),
            senha: Filas::default(),
            recusas: AtomicU64::new(0),
        }
    }
    #[must_use]
    pub fn livres(&self) -> usize {
        self.vagas.available_permits()
    }
    /// Quantas pessoas estão na fila para entrar.
    #[must_use]
    pub fn entrando(&self) -> usize {
        self.senha.entrando()
    }
    /// Conta uma recusa por lotação. Uma linha de registro por recusa pesaria justo na hora do aperto.
    pub fn conta_recusa(&self) {
        self.recusas.fetch_add(1, Relaxed);
    }
    #[must_use]
    pub fn recusas(&self) -> u64 {
        self.recusas.load(Relaxed)
    }
}

/// Camada das rotas comuns. Ficam de fora a rota de eventos, que vive aberta, e a de entrar, que tem fila
/// própria: quem espera a conta da senha não pode tomar o lugar de quem já está trabalhando.
pub async fn admite(State(app): State<App>, pedido: Request, segue: Next) -> Response {
    let Ok(Ok(_vaga)) = tokio::time::timeout(ESPERA, app.limites.vagas.acquire()).await else {
        return Erro::Cheio.into_response();
    };
    tokio::time::timeout(PRAZO, segue.run(pedido)).await.unwrap_or_else(|_| Erro::Cheio.into_response())
}

/// Corre enquanto o servidor viver: junta as recusas de cada 10 segundos num aviso só.
pub async fn avisa_recusas(app: App) {
    let mut antes = 0;
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let agora = app.limites.recusas();
        if agora > antes {
            tracing::warn!(
                recusas = agora - antes,
                entrando = app.limites.entrando(),
                vagas_livres = app.limites.livres(),
                "recusei pedidos por lotação nos últimos 10 segundos"
            );
        }
        antes = agora;
    }
}
