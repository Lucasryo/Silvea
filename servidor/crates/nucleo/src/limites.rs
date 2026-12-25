//! Quando passa do que o servidor aguenta, é melhor recusar um pouco e rápido do que atrasar todo mundo.

use std::{
    net::IpAddr,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::Duration,
};

use axum::{
    extract::{Request, State},
    http::HeaderMap,
    middleware::Next,
    response::{IntoResponse, Response},
};
use sha2::{Digest as _, Sha256};
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::{App, Erro, Resposta, diario::minuto_de_agora, senha::Filas};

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

/// A rede de quem pede, como o nosso balanceador escreveu por cima do que veio. Em IPv6 uma casa inteira tem o mesmo
/// começo, então conta o começo.
#[must_use]
pub fn rede(h: &HeaderMap) -> Option<String> {
    Some(match h.get("x-real-ip")?.to_str().ok()?.trim().parse().ok()? {
        IpAddr::V4(a) => a.to_string(),
        IpAddr::V6(a) => {
            a.to_ipv4_mapped().map_or_else(|| format!("{:x?}", &a.segments()[..4]), |v4| v4.to_string())
        }
    })
}

/// A vez de quem ainda não provou quem é. Acertou, a vez volta: só o erro gasta.
#[must_use]
pub struct DeFora<'a> {
    app: &'a App,
    quem: Uuid,
    minuto: u64,
}

impl DeFora<'_> {
    pub fn acertou(self) {
        self.app.freios.devolve(self.quem, self.minuto);
    }
}

impl App {
    /// Segura quem erra muito num minuto. A conta é de cada rede em cada clínica: o erro de um não gasta a vez dos
    /// outros. Conta antes, para pedidos juntos não passarem todos pela mesma folga.
    ///
    /// # Errors
    /// `MuitasTentativas`.
    pub fn de_fora(&self, clinica: Uuid, assunto: &str, h: &HeaderMap, cabem: u16) -> Resposta<DeFora<'_>> {
        let conta = Sha256::new()
            .chain_update(clinica)
            .chain_update(assunto)
            .chain_update("/")
            .chain_update(rede(h).unwrap_or_default())
            .finalize();
        let mut quem = [0; 16];
        quem.copy_from_slice(&conta[..16]);
        let (quem, minuto) = (Uuid::from_bytes(quem), minuto_de_agora());
        if self.freios.passa(quem, minuto, cabem) {
            Ok(DeFora { app: self, quem, minuto })
        } else {
            Err(Erro::MuitasTentativas { segundos: 60 })
        }
    }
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
