//! O que o servidor conta sobre si mesmo, para o painel da Silvea. Só contas: o desenho da rota, nunca o endereço
//! pedido, e de quem usou só o id. A cada minuto alguém leva tudo e a conta recomeça.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, OnceLock, PoisonError},
    time::{Duration, Instant},
};

use axum::{
    extract::{MatchedPath, Request, State},
    http::{Method, StatusCode},
    middleware::Next,
    response::Response,
};
use uuid::Uuid;

use crate::App;

/// Fim de cada faixa de tempo, em milésimos. A última recebe o que passar.
const FAIXAS: [u32; 11] = [5, 10, 25, 50, 100, 200, 400, 800, 1600, 3200, 10_000];
/// Demorou isto, a pessoa sentiu.
const LENTO: Duration = Duration::from_secs(1);

/// De quem é o pedido. Quem acha a clínica e a sessão anota aqui, e quem conta lê na volta.
#[derive(Default)]
pub(crate) struct Marca {
    pub clinica: OnceLock<Uuid>,
    pub usuario: OnceLock<Uuid>,
}

#[derive(Debug, Default)]
pub struct Minuto {
    pub pedidos: u32,
    pub falhas: u32,
    pub lentos: u32,
    faixas: [u32; FAIXAS.len()],
    /// `GET /pacientes/{id}` e quantas vezes falhou.
    pub rotas: HashMap<String, u32>,
    /// Pedidos e falhas de cada clínica.
    pub clinicas: HashMap<Uuid, (u32, u32)>,
    pub pessoas: HashSet<(Uuid, Uuid)>,
}

impl Minuto {
    fn conta(
        &mut self,
        demora: Duration,
        falhou: Option<String>,
        clinica: Option<Uuid>,
        usuario: Option<Uuid>,
    ) {
        self.pedidos += 1;
        self.lentos += u32::from(demora >= LENTO);
        let ms = demora.as_millis();
        let i = FAIXAS.iter().position(|f| ms <= u128::from(*f)).unwrap_or(FAIXAS.len() - 1);
        self.faixas[i] += 1;
        let errou = u32::from(falhou.is_some());
        self.falhas += errou;
        if let Some(r) = falhou {
            *self.rotas.entry(r).or_default() += 1;
        }
        if let Some(c) = clinica {
            let n = self.clinicas.entry(c).or_default();
            n.0 += 1;
            n.1 += errou;
            if let Some(u) = usuario {
                self.pessoas.insert((c, u));
            }
        }
    }

    /// 95 de cada 100 pedidos couberam neste tempo, em milésimos. Zero sem pedido nenhum.
    #[must_use]
    pub fn p95(&self) -> u32 {
        let alvo = (u64::from(self.pedidos) * 95).div_ceil(100);
        let mut soma = 0;
        for (n, f) in self.faixas.iter().zip(FAIXAS) {
            soma += u64::from(*n);
            if soma >= alvo && soma > 0 {
                return f;
            }
        }
        0
    }
}

#[derive(Default)]
pub struct Medidas(Mutex<Minuto>);

impl Medidas {
    /// Leva o que foi contado até aqui e recomeça do zero.
    pub fn tira(&self) -> Minuto {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Conta ao sair, seja como for: com resposta, com quebra no meio, ou porque a pessoa fechou a tela.
struct Conta {
    app: App,
    antes: Instant,
    marca: Arc<Marca>,
    metodo: Method,
    rota: Option<MatchedPath>,
    st: Option<StatusCode>,
}

impl Drop for Conta {
    fn drop(&mut self) {
        // Recusa por lotação não é falha: tem conta própria em `limites`.
        let falhou = self.st.map_or_else(std::thread::panicking, |st| {
            st.is_server_error() && st != StatusCode::SERVICE_UNAVAILABLE
        });
        let falhou = falhou.then(|| {
            let rota = self.rota.as_ref().map_or("fora das rotas", |r| r.as_str());
            format!("{} {}", self.metodo, rota.strip_prefix("/api/v1").unwrap_or(rota))
        });
        self.app.medidas.0.lock().unwrap_or_else(PoisonError::into_inner).conta(
            self.antes.elapsed(),
            falhou,
            self.marca.clinica.get().copied(),
            self.marca.usuario.get().copied(),
        );
    }
}

/// Camada de toda a API.
pub async fn mede(State(app): State<App>, mut p: Request, segue: Next) -> Response {
    let marca = Arc::new(Marca::default());
    p.extensions_mut().insert(marca.clone());
    let mut c = Conta {
        app,
        antes: Instant::now(),
        marca,
        metodo: p.method().clone(),
        rota: p.extensions().get::<MatchedPath>().cloned(),
        st: None,
    };
    let r = segue.run(p).await;
    c.st = Some(r.status());
    r
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn conta_quem_usou_uma_vez_e_acha_o_tempo_da_maioria() {
        let mut m = Minuto::default();
        assert_eq!(m.p95(), 0);
        let (c, u) = (Uuid::now_v7(), Uuid::now_v7());
        for _ in 0..95 {
            m.conta(Duration::from_millis(8), None, Some(c), Some(u));
        }
        for _ in 0..5 {
            m.conta(Duration::from_secs(20), Some("GET /a/{id}".into()), Some(c), None);
        }
        assert_eq!((m.p95(), m.pedidos, m.falhas, m.lentos), (10, 100, 5, 5));
        assert_eq!((m.clinicas[&c], m.pessoas.len(), m.rotas["GET /a/{id}"]), ((100, 5), 1, 5));
        m.conta(Duration::from_secs(20), None, None, None);
        assert_eq!(m.p95(), 10_000);
    }
}
