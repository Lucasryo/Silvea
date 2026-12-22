//! Aviso ao vivo. Quem muda chama `publica` dentro da transação; o Postgres só entrega se ela fechar, e
//! entrega a todos os servidores. Cada servidor tem uma conexão ouvindo e repassa a quem está na tela.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use sqlx::postgres::PgListener;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::{App, Resposta, banco::Tx};

const CANAL: &str = "silvea";
/// Quem atrasar mais que isto recebe `recarregue` em vez da fila inteira.
const FILA: usize = 256;

/// Vai só o endereço da mudança, nunca o conteúdo: nome de paciente não passa por aqui.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Evento {
    pub clinica: Uuid,
    /// `compromisso`, `espera`, `atendimento`, `modulos`, `cache`.
    pub tipo: String,
    pub id: Uuid,
    #[serde(default)]
    pub versao: i32,
}

#[derive(Debug, Clone)]
pub enum Aviso {
    Mudou(Arc<Evento>),
    /// Pode ter perdido algo: busque a tela de novo.
    Recarregue,
}

#[derive(Default)]
pub struct Eventos {
    salas: Mutex<HashMap<Uuid, broadcast::Sender<Aviso>>>,
}

impl Eventos {
    fn salas(&self) -> MutexGuard<'_, HashMap<Uuid, broadcast::Sender<Aviso>>> {
        self.salas.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[must_use]
    pub fn escuta(&self, clinica: Uuid) -> broadcast::Receiver<Aviso> {
        self.salas().entry(clinica).or_insert_with(|| broadcast::channel(FILA).0).subscribe()
    }

    /// Quantas telas estão abertas neste servidor.
    #[must_use]
    pub fn telas(&self) -> usize {
        self.salas().values().map(broadcast::Sender::receiver_count).sum()
    }

    fn entrega(&self, clinica: Uuid, a: Aviso) {
        let mut salas = self.salas();
        // Falha de envio é sala vazia: a última tela fechou.
        if salas.get(&clinica).is_some_and(|s| s.send(a).is_err()) {
            salas.remove(&clinica);
        }
    }

    fn todos(&self) {
        self.salas().retain(|_, s| s.send(Aviso::Recarregue).is_ok());
    }
}

/// # Errors
/// Quando o banco recusa.
pub async fn publica(tx: &mut Tx, clinica: Uuid, tipo: &str, id: Uuid, versao: i32) -> Resposta<()> {
    let e = serde_json::to_string(&Evento { clinica, tipo: tipo.into(), id, versao })
        .map_err(|e| crate::Erro::Interno(e.to_string()))?;
    sqlx::query("select pg_notify($1, $2)").bind(CANAL).bind(e).execute(&mut **tx).await?;
    Ok(())
}

/// Corre enquanto o servidor viver. Caiu a conexão, esquece a memória e manda as telas recarregarem.
pub async fn ouve(app: App) {
    loop {
        if let Err(e) = ouve_uma_vez(&app).await {
            tracing::warn!(erro = %e, "parou de ouvir o banco, tentando de novo");
        }
        app.esquece_tudo();
        app.eventos.todos();
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn ouve_uma_vez(app: &App) -> Result<(), sqlx::Error> {
    // Conexão própria: não gasta vaga do grupo que atende pedidos.
    let mut l = PgListener::connect(&app.config.banco_url).await?;
    l.listen(CANAL).await?;
    app.esquece_tudo();
    app.eventos.todos();
    while let Some(n) = l.try_recv().await? {
        match serde_json::from_str::<Evento>(n.payload()) {
            Ok(e) => {
                if matches!(e.tipo.as_str(), "cache" | "modulos") {
                    app.esquece(e.clinica).await;
                }
                if e.tipo != "cache" {
                    app.eventos.entrega(e.clinica, Aviso::Mudou(Arc::new(e)));
                }
            }
            Err(e) => tracing::warn!(erro = %e, "evento que não deu para ler"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[tokio::test]
    async fn evento_chega_so_na_clinica_dele() {
        let ev = Eventos::default();
        let (a, b) = (Uuid::now_v7(), Uuid::now_v7());
        let (mut ra, mut rb) = (ev.escuta(a), ev.escuta(b));
        let e = Arc::new(Evento { clinica: a, tipo: "compromisso".into(), id: a, versao: 1 });
        ev.entrega(a, Aviso::Mudou(e.clone()));
        assert!(matches!(ra.try_recv(), Ok(Aviso::Mudou(x)) if x == e));
        assert!(rb.try_recv().is_err());
        drop(ra);
        ev.entrega(a, Aviso::Recarregue);
        assert_eq!(ev.salas().len(), 1, "sala vazia some");
    }
}
