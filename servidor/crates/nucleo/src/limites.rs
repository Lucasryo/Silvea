//! Quando passa do que o servidor aguenta, é melhor recusar um pouco e rápido do que atrasar todo mundo.

use std::{sync::Arc, time::Duration};

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
};
use tokio::sync::Semaphore;

use crate::{App, Erro};

const ESPERA: Duration = Duration::from_millis(500);

pub struct Limites {
    vagas: Arc<Semaphore>,
}

impl Limites {
    pub(crate) fn novo(simultaneos: usize) -> Self {
        Self { vagas: Arc::new(Semaphore::new(simultaneos)) }
    }
    #[must_use]
    pub fn livres(&self) -> usize {
        self.vagas.available_permits()
    }
}

/// Camada das rotas comuns. A rota de eventos fica de fora: ela vive aberta e não ocupa vaga.
pub async fn admite(State(app): State<App>, pedido: Request, segue: Next) -> Response {
    match tokio::time::timeout(ESPERA, app.limites.vagas.acquire()).await {
        Ok(Ok(_vaga)) => segue.run(pedido).await,
        _ => Erro::Cheio.into_response(),
    }
}
