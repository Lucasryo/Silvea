//! O que o servidor conta sobre si mesmo, para o painel da Silvea. Só contas: o desenho da rota, nunca o endereço
//! pedido, e de quem usou só o id. A cada minuto alguém leva tudo e a conta recomeça. O pedido que deu errado, demorou
//! ou foi recusado também deixa uma linha no diário.

use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex, OnceLock, PoisonError,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use axum::{
    extract::{MatchedPath, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::Response,
};
use uuid::Uuid;

use crate::{
    App,
    diario::{self, Codigo, Falha, Origem, Registro},
};

/// Fim de cada faixa de tempo, em milésimos. A última recebe o que passar.
pub const FAIXAS: [u32; 11] = [5, 10, 25, 50, 100, 200, 400, 800, 1600, 3200, 10_000];
/// Demorou isto, a pessoa sentiu.
const LENTO: Duration = Duration::from_secs(1);
/// De cada tantos pedidos sem nada de especial, um deixa linha no diário.
const AMOSTRA: u32 = 50;

/// `p` de cada 100 pedidos couberam neste tempo, em milésimos. Zero sem pedido nenhum.
#[must_use]
pub fn percentil(faixas: &[i64], p: i64) -> u32 {
    let alvo = (faixas.iter().sum::<i64>() * p + 99) / 100;
    let mut soma = 0;
    for (n, f) in faixas.iter().zip(FAIXAS) {
        soma += n;
        if soma >= alvo && soma > 0 {
            return f;
        }
    }
    0
}

/// De quem é o pedido. Quem acha a clínica e a sessão anota aqui, e quem conta lê na volta.
#[derive(Default)]
pub(crate) struct Marca {
    pub clinica: OnceLock<Uuid>,
    pub usuario: OnceLock<Uuid>,
}

#[derive(Debug, Default)]
pub struct Rota {
    pub pedidos: u32,
    pub falhas: u32,
    pub recusados: u32,
    pub soma_ms: u64,
    pub faixas: [i32; FAIXAS.len()],
}

/// Como terminou um pedido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fim {
    Bem,
    Recusado,
    Falhou,
}

#[derive(Debug, Default)]
pub struct Minuto {
    pub pedidos: u32,
    pub falhas: u32,
    pub lentos: u32,
    faixas: [u32; FAIXAS.len()],
    /// `GET /pacientes/{id}` e como foi.
    pub rotas: HashMap<String, Rota>,
    /// Pedidos e falhas de cada clínica.
    pub clinicas: HashMap<Uuid, (u32, u32)>,
    pub pessoas: HashSet<(Uuid, Uuid)>,
}

impl Minuto {
    fn conta(
        &mut self,
        demora: Duration,
        rota: String,
        fim: Fim,
        clinica: Option<Uuid>,
        usuario: Option<Uuid>,
    ) {
        self.pedidos += 1;
        self.lentos += u32::from(demora >= LENTO);
        let ms = demora.as_millis();
        let i = FAIXAS.iter().position(|f| ms <= u128::from(*f)).unwrap_or(FAIXAS.len() - 1);
        self.faixas[i] += 1;
        let errou = u32::from(fim == Fim::Falhou);
        self.falhas += errou;
        let r = self.rotas.entry(rota).or_default();
        r.pedidos += 1;
        r.falhas += errou;
        r.recusados += u32::from(fim == Fim::Recusado);
        r.soma_ms += u64::try_from(ms).unwrap_or(u64::MAX);
        r.faixas[i] += 1;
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
        percentil(&self.faixas.map(i64::from), 95)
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
    id: Option<HeaderValue>,
    agente: Option<HeaderValue>,
    ip: Option<HeaderValue>,
    st: Option<StatusCode>,
    codigo: Option<&'static str>,
    falha: Option<String>,
}

/// Método inventado não vira linha nova na conta.
fn nome_do_metodo(m: &Method) -> &'static str {
    match *m {
        Method::GET => "GET",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::PATCH => "PATCH",
        Method::DELETE => "DELETE",
        Method::HEAD => "HEAD",
        _ => "OUTRO",
    }
}

/// O navegador e o sistema de quem pediu, sem mais nada.
#[must_use]
pub fn aparelho(h: &HeaderMap) -> Option<String> {
    h.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).and_then(diario::aparelho)
}

impl Conta {
    /// A linha no diário, para o que alguém pode querer ver depois. `None` é pedido comum, fora da amostra.
    fn nivel(&self, demora: Duration, quebrou: bool) -> Option<&'static str> {
        static VEZ: AtomicU32 = AtomicU32::new(0);
        let Some(st) = self.st.filter(|_| !quebrou) else {
            return Some(if quebrou { "erro" } else { "aviso" });
        };
        if st == StatusCode::SERVICE_UNAVAILABLE {
            Some("lotado")
        } else if st.is_server_error() {
            Some("erro")
        } else if demora >= LENTO {
            Some("lento")
        } else if st.is_client_error() {
            // Quem abre a tela sem sessão pergunta e ouve não. Não é notícia.
            (self.codigo != Some("sem_sessao")).then_some("recusado")
        } else {
            VEZ.fetch_add(1, Relaxed).is_multiple_of(AMOSTRA).then_some("normal")
        }
    }
}

impl Drop for Conta {
    fn drop(&mut self) {
        let demora = self.antes.elapsed();
        let quebrou = self.st.is_none() && std::thread::panicking();
        let nivel = self.nivel(demora, quebrou);
        let caminho = self.rota.as_ref().map_or("fora das rotas", |r| r.as_str());
        let caminho = caminho.strip_prefix("/api/v1").unwrap_or(caminho);
        let metodo = nome_do_metodo(&self.metodo);
        let rota = format!("{metodo} {caminho}");
        let clinica = self.marca.clinica.get().copied();
        if let Some(nivel) = nivel {
            let texto = (nivel == "erro").then(|| {
                let t = if quebrou {
                    Some(diario::quebra())
                } else {
                    self.falha.take().map(|t| diario::limpa(&t))
                };
                t.filter(|t| !t.is_empty()).unwrap_or_else(|| "falhou sem dizer por quê".into())
            });
            let erro =
                texto.as_ref().map(|t| self.app.diario.tropeco(Origem::Servidor, t, &rota, None, clinica));
            let em_texto =
                |h: &Option<HeaderValue>| h.as_ref().and_then(|v| v.to_str().ok()).map(str::to_owned);
            let st = self.st.map_or(if quebrou { 500 } else { 499 }, |s| s.as_u16());
            // Só a rede, e só quando alguém tentou entrar e não entrou: é o que mostra um ataque.
            let origem = ((400..500).contains(&st) && caminho.contains("/entrar"))
                .then(|| em_texto(&self.ip).and_then(|ip| diario::rede(&ip)))
                .flatten();
            self.app.diario.anota(
                Registro {
                    id: em_texto(&self.id).and_then(|v| v.parse().ok()).unwrap_or_else(crate::novo_id),
                    nivel,
                    metodo: metodo.into(),
                    rota: caminho.chars().take(200).collect(),
                    status: st,
                    ms: demora.as_millis().try_into().unwrap_or(u32::MAX),
                    codigo: if self.st.is_none() && !quebrou { Some("fechou_antes") } else { self.codigo },
                    texto,
                    clinica,
                    aparelho: em_texto(&self.agente).and_then(|a| diario::aparelho(&a)),
                    origem,
                    erro,
                },
                diario::minuto_de_agora(),
            );
        }
        // Recusa por lotação não é falha: tem conta própria em `limites`.
        let fim = match nivel {
            Some("erro") => Fim::Falhou,
            _ if self.st.is_some_and(|s| s.is_client_error()) => Fim::Recusado,
            _ => Fim::Bem,
        };
        self.app.medidas.0.lock().unwrap_or_else(PoisonError::into_inner).conta(
            demora,
            rota,
            fim,
            clinica,
            self.marca.usuario.get().copied(),
        );
    }
}

/// Camada de toda a API.
pub async fn mede(State(app): State<App>, mut p: Request, segue: Next) -> Response {
    diario::ouve_quebras();
    let marca = Arc::new(Marca::default());
    p.extensions_mut().insert(marca.clone());
    let h = p.headers();
    let mut c = Conta {
        app,
        antes: Instant::now(),
        marca,
        metodo: p.method().clone(),
        rota: p.extensions().get::<MatchedPath>().cloned(),
        id: h.get("x-request-id").cloned(),
        agente: h.get(header::USER_AGENT).cloned(),
        ip: h.get("x-real-ip").cloned(),
        st: None,
        codigo: None,
        falha: None,
    };
    let mut r = segue.run(p).await;
    c.st = Some(r.status());
    c.codigo = r.extensions().get::<Codigo>().map(|c| c.0);
    c.falha = r.extensions_mut().remove::<Falha>().map(|f| f.0);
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
        let r = || "GET /a/{id}".to_owned();
        for _ in 0..95 {
            m.conta(Duration::from_millis(8), r(), Fim::Bem, Some(c), Some(u));
        }
        for _ in 0..5 {
            m.conta(Duration::from_secs(20), r(), Fim::Falhou, Some(c), None);
        }
        assert_eq!((m.p95(), m.pedidos, m.falhas, m.lentos), (10, 100, 5, 5));
        assert_eq!((m.clinicas[&c], m.pessoas.len()), ((100, 5), 1));
        let rota = &m.rotas["GET /a/{id}"];
        assert_eq!(
            (rota.pedidos, rota.falhas, rota.recusados, rota.soma_ms),
            (100, 5, 0, 95 * 8 + 5 * 20_000)
        );
        let faixas = rota.faixas.map(i64::from);
        assert_eq!([50, 95, 96].map(|p| percentil(&faixas, p)), [10, 10, 10_000]);
        m.conta(Duration::from_secs(20), r(), Fim::Recusado, None, None);
        assert_eq!(m.p95(), 10_000);
    }
}
