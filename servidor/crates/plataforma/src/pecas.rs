//! Peças pequenas que várias telas do painel usam.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use nucleo::Resposta;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use tokio::sync::Mutex;

/// Separa "não mandou" de "mandou nulo", que limpa.
pub fn veio<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

/// As respostas que somam todas as clínicas. A mesma serve a toda a equipe por alguns segundos, e quem chega enquanto
/// uma está sendo feita espera por ela em vez de pedir outra ao banco que atende as clínicas.
#[derive(Clone, Copy)]
pub enum Tela {
    Financeiro,
    Saude,
    Dev,
    Estrutura,
    Limites,
    Ligacoes,
}

/// `u64` é a rodada em que a resposta nasceu.
type Guardada = Mutex<Option<(u64, Instant, Value)>>;
#[derive(Clone, Default)]
pub struct Prontas(Arc<([Guardada; 6], AtomicU64)>);

impl Prontas {
    pub async fn da(
        &self,
        t: Tela,
        vale: Duration,
        faz: impl Future<Output = Resposta<Value>>,
    ) -> Resposta<Value> {
        let mut g = self.0.0[t as usize].lock().await;
        // Lida antes da conta: uma mudança no meio dela deixa a resposta velha.
        let rodada = self.0.1.load(Relaxed);
        if let Some((de, em, v)) = g.as_ref()
            && *de == rodada
            && em.elapsed() < vale
        {
            return Ok(v.clone());
        }
        let v = faz.await?;
        *g = Some((rodada, Instant::now(), v.clone()));
        Ok(v)
    }
    /// Alguém mudou alguma coisa: quem mudou precisa ver, e ninguém espera por isso.
    pub fn esquece(&self) {
        self.0.1.fetch_add(1, Relaxed);
    }
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn a_mesma_resposta_serve_por_uns_segundos() {
        let p = Prontas::default();
        let um = Duration::from_secs(60);
        assert_eq!(p.da(Tela::Dev, um, async { Ok(json!(1)) }).await.unwrap(), 1);
        assert_eq!(p.da(Tela::Dev, um, async { Ok(json!(2)) }).await.unwrap(), 1);
        assert_eq!(p.da(Tela::Saude, um, async { Ok(json!(3)) }).await.unwrap(), 3, "cada tela tem a sua");
        assert_eq!(p.da(Tela::Dev, Duration::ZERO, async { Ok(json!(4)) }).await.unwrap(), 4);
        let e = p.da(Tela::Limites, um, async { Err(nucleo::Erro::NaoEncontrado) }).await;
        assert!(e.is_err());
        assert_eq!(
            p.da(Tela::Limites, um, async { Ok(json!(5)) }).await.unwrap(),
            5,
            "erro não fica guardado"
        );
    }
}
