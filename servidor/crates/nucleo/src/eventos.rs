//! Aviso ao vivo. Quem muda chama `publica` dentro da transação; o Postgres só entrega se ela fechar, e
//! entrega a todos os servidores. Cada servidor tem uma conexão ouvindo e repassa a quem está na tela.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use sqlx::postgres::PgListener;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::{App, Resposta, banco::Tx};

const CANAL: &str = "silvea";
/// Quem atrasar mais que isto recebe `recarregue` em vez da fila inteira.
const FILA: usize = 256;
/// Sem novidade por este tempo, confere se a conexão que ouve ainda está viva.
const SILENCIO: Duration = Duration::from_secs(20);
/// Quanto o banco tem para aceitar a escuta. Rede que emudece no meio do pedido o deixaria esperando para sempre, calado.
const LIGAR: Duration = Duration::from_secs(10);
/// Sem conseguir ouvir por este tempo, as telas buscam assim mesmo: o banco pode estar atendendo os pedidos, e a tela
/// que diz Ao vivo ficaria parada no que tinha, sem prazo. Só se confere entre duas tentativas: no pior caso, perto de 40.
const SURDO: Duration = Duration::from_secs(30);

/// Vai só o endereço da mudança, nunca o conteúdo: nome de paciente não passa por aqui.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Evento {
    pub clinica: Uuid,
    /// `compromisso`, `espera`, `atendimento`, `modulos` e `comunicado` chegam às telas. `cache` limpa a memória da clínica
    /// inteira e `sessao` a de uma pessoa, com o id dela: esses dois não saem do servidor.
    pub tipo: String,
    pub id: Uuid,
    #[serde(default)]
    pub versao: i32,
}

#[derive(Debug, Clone)]
pub enum Aviso {
    Mudou(Arc<Evento>),
    /// O servidor parou de ouvir o banco: o que ele guarda não vale mais. As telas esperam ele voltar.
    Esqueca,
    /// Pode ter perdido algo: busque a tela de novo. Vai a todas juntas, e cada uma sorteia a sua hora em tantos milésimos.
    Recarregue(usize),
}

/// Motivo para uma tela aberta conferir se ainda pode ficar.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Corte {
    Pessoa(Uuid, Uuid),
    /// O servidor vai parar: a tela volta sozinha em outro.
    Parando,
}

pub struct Eventos {
    salas: Mutex<HashMap<Uuid, broadcast::Sender<Aviso>>>,
    cortes: broadcast::Sender<Corte>,
    pub(crate) por_pessoa: Mutex<HashMap<Uuid, u32>>,
}

impl Default for Eventos {
    fn default() -> Self {
        Self { salas: Mutex::default(), cortes: broadcast::channel(FILA).0, por_pessoa: Mutex::default() }
    }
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

    pub(crate) fn corta(&self, c: Corte) {
        // Sem tela aberta não há quem ouça, e tudo bem.
        let _ = self.cortes.send(c);
    }
    pub(crate) fn ouve_cortes(&self) -> broadcast::Receiver<Corte> {
        self.cortes.subscribe()
    }
    /// Fecha todas as telas ao vivo. Use ao desligar, para não esperar o prazo inteiro.
    pub fn fecha_telas(&self) {
        self.corta(Corte::Parando);
    }

    fn entrega(&self, clinica: Uuid, a: Aviso) {
        let mut salas = self.salas();
        // Falha de envio é sala vazia: a última tela fechou.
        if salas.get(&clinica).is_some_and(|s| s.send(a).is_err()) {
            salas.remove(&clinica);
        }
    }

    /// Entrega aqui o que o banco ainda vai contar a todos: quem pede de novo logo em seguida já vê o novo.
    pub fn adianta(&self, e: Evento) {
        self.entrega(e.clinica, Aviso::Mudou(Arc::new(e)));
    }

    /// A mesma novidade para toda clínica com tela aberta aqui, cada uma com o próprio id.
    fn a_todas(&self, e: &Evento) {
        self.salas()
            .retain(|c, s| s.send(Aviso::Mudou(Arc::new(Evento { clinica: *c, ..e.clone() }))).is_ok());
    }

    /// Quanto mais telas, mais espalhado. Medido: 300 passam limpas em 1,8 segundo, e 1200 em 5.
    fn recarregam(&self) {
        self.todos(&Aviso::Recarregue((self.telas() * 6).clamp(1, 5000)));
    }

    fn todos(&self, a: &Aviso) {
        self.salas().retain(|_, s| s.send(a.clone()).is_ok());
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

/// Corre enquanto o servidor viver. Caiu a conexão, esquece a memória e espera voltar para mandar as telas recarregarem:
/// mandar já na queda faria todas buscarem duas vezes, e a primeira ainda perderia o que mudasse logo depois.
pub async fn ouve(app: App) {
    let mut surdo_desde = Instant::now();
    loop {
        let parou = match liga(&app, LIGAR).await {
            Ok(l) => {
                let parou = escuta(&app, l).await;
                surdo_desde = Instant::now();
                parou
            }
            Err(e) => Err(e),
        };
        if let Err(e) = parou {
            tracing::warn!(erro = %crate::Erro::from(e), "parou de ouvir o banco, tentando de novo");
            ouviu(false);
        }
        app.esquece_tudo();
        if surdo_desde.elapsed() < SURDO {
            app.eventos.todos(&Aviso::Esqueca);
        } else {
            surdo_desde = Instant::now();
            app.eventos.recarregam();
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

fn ouviu(certo: bool) {
    crate::diario::rodou("Avisar as telas ao vivo", 60, certo, Duration::ZERO);
}

async fn liga(app: &App, prazo: Duration) -> Result<PgListener, sqlx::Error> {
    let l = tokio::time::timeout(prazo, async {
        // Conexão própria: não gasta vaga do grupo que atende pedidos.
        let mut l = PgListener::connect(&app.config.banco_url).await?;
        // Caiu, volta na hora com a notícia. Sozinha, ela tentaria religar por 30 segundos com a memória velha valendo.
        l.eager_reconnect(false);
        l.listen(CANAL).await?;
        Ok::<_, sqlx::Error>(l)
    })
    .await
    .map_err(|_| sqlx::Error::PoolTimedOut)??;
    ouviu(true);
    app.esquece_tudo();
    app.eventos.recarregam();
    Ok(l)
}

async fn escuta(app: &App, mut l: PgListener) -> Result<(), sqlx::Error> {
    loop {
        let n = match tokio::time::timeout(SILENCIO, l.try_recv()).await {
            Ok(Ok(Some(n))) => n,
            Ok(Ok(None)) => break,
            Ok(Err(e)) => return Err(e),
            Err(_) => {
                // Rede que caiu sem avisar deixa a conexão muda, com cara de tranquila. Pergunta se está viva.
                tokio::time::timeout(Duration::from_secs(5), sqlx::query("select 1").execute(&mut l))
                    .await
                    .map_err(|_| sqlx::Error::PoolTimedOut)??;
                ouviu(true);
                continue;
            }
        };
        ouviu(true);
        match serde_json::from_str::<Evento>(n.payload()) {
            // Clínica zerada é a Silvea falando com todas: módulo parado ou liberado, recado no alto da tela.
            Ok(e) if e.clinica.is_nil() => {
                if e.tipo == "modulos" {
                    app.esquece_modulos_de_todas();
                }
                app.eventos.a_todas(&e);
            }
            Ok(e) => {
                match e.tipo.as_str() {
                    "cache" => app.esquece(e.clinica).await,
                    "sessao" => app.esquece_pessoa(e.clinica, e.id).await,
                    "modulos" => app.esquece_modulos(e.clinica).await,
                    _ => {}
                }
                if !matches!(e.tipo.as_str(), "cache" | "sessao") {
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
        ev.a_todas(&Evento { clinica: Uuid::nil(), tipo: "comunicado".into(), id: a, versao: 1 });
        for (r, c) in [(&mut ra, a), (&mut rb, b)] {
            assert!(matches!(r.try_recv(), Ok(Aviso::Mudou(x)) if x.clinica == c && x.tipo == "comunicado"));
        }
        ev.todos(&Aviso::Esqueca);
        assert!(matches!(ra.try_recv(), Ok(Aviso::Esqueca)));
        drop(ra);
        ev.entrega(a, Aviso::Recarregue(1));
        assert_eq!(ev.salas().len(), 1, "sala vazia some");
    }

    /// Aceita a conexão como o Postgres e emudece no `listen`, que nunca tem resposta.
    fn banco_que_emudece() -> (String, std::sync::mpsc::Receiver<()>) {
        use std::io::{Read, Write};
        let porta = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("postgres://a:b@{}/c?sslmode=disable", porta.local_addr().unwrap());
        let (conta, chegou) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut fio, _) = porta.accept().unwrap();
            let mut b = [0; 4096];
            // Entra sem senha.
            assert!(fio.read(&mut b).unwrap() > 0);
            fio.write_all(b"R\0\0\0\x08\0\0\0\0").unwrap();
            loop {
                fio.write_all(b"Z\0\0\0\x05I").unwrap();
                let n = fio.read(&mut b).unwrap();
                if b[..n].windows(6).any(|p| p == b"LISTEN") {
                    conta.send(()).unwrap();
                    // Segura a conexão aberta até o outro lado desistir.
                    while matches!(fio.read(&mut b), Ok(1..)) {}
                    return;
                }
            }
        });
        (url, chegou)
    }

    #[tokio::test]
    async fn escuta_que_o_banco_nao_responde_desiste_no_prazo() {
        let (url, chegou) = banco_que_emudece();
        let grupo = sqlx::PgPool::connect_lazy(&url).unwrap();
        let app = App::novo(crate::Config::de_teste(url), grupo);
        let ligou =
            tokio::time::timeout(Duration::from_secs(5), liga(&app, Duration::from_millis(300))).await;
        assert!(matches!(ligou.expect("ficou esperando para sempre"), Err(sqlx::Error::PoolTimedOut)));
        chegou.recv_timeout(Duration::from_secs(5)).expect("parou antes da escuta");
    }
}
