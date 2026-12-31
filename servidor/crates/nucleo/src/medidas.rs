//! O que o servidor conta sobre si mesmo, para o painel da Silvea. Só contas: o desenho da rota, nunca o endereço
//! pedido, e de quem usou só o id. A cada minuto alguém leva tudo e a conta recomeça. O pedido que deu errado, demorou
//! ou foi recusado também deixa uma linha no diário. Separado das contas vai o registro de acesso que a lei pede:
//! conta, endereço de rede e hora, sem o que foi pedido.

use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    net::IpAddr,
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
use time::OffsetDateTime;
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

/// Quem usou, e de que endereço de rede. Sem pessoa é visita, ou paciente com o link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Acesso {
    pub clinica: Option<Uuid>,
    pub usuario: Option<Uuid>,
    pub rede: IpAddr,
}
#[derive(Debug, Clone, Copy)]
pub struct Vezes {
    pub primeira: OffsetDateTime,
    pub ultima: OffsetDateTime,
    pub vezes: u32,
}
pub type Acessos = HashMap<Acesso, Vezes>;
/// Endereços diferentes, sem ninguém dentro, que cabem até alguém levar. Passou disso é ataque, e a memória vale mais.
/// Quem entrou na conta nunca fica de fora.
const VISITAS: usize = 20_000;

fn soma_acesso(todos: &mut Acessos, q: Acesso, v: Vezes) {
    let cheio = q.usuario.is_none() && todos.len() >= VISITAS;
    match todos.entry(q) {
        Entry::Occupied(mut e) => {
            let e = e.get_mut();
            e.primeira = e.primeira.min(v.primeira);
            e.ultima = e.ultima.max(v.ultima);
            e.vezes = e.vezes.saturating_add(v.vezes);
        }
        Entry::Vacant(e) if !cheio => {
            e.insert(v);
        }
        Entry::Vacant(_) => {}
    }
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
    pub acessos: Acessos,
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

    /// O banco não quis agora: o registro de acesso volta para a conta, e vai na próxima.
    pub fn devolve(&self, acessos: Acessos) {
        let mut m = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for (q, v) in acessos {
            soma_acesso(&mut m.acessos, q, v);
        }
    }

    /// O banco não respondeu: o minuto se junta ao de agora. É na hora em que ele cai que mais se falha.
    pub fn volta(&self, v: Minuto) {
        let mut m = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        m.pedidos = m.pedidos.saturating_add(v.pedidos);
        m.falhas = m.falhas.saturating_add(v.falhas);
        m.lentos = m.lentos.saturating_add(v.lentos);
        for (a, b) in m.faixas.iter_mut().zip(v.faixas) {
            *a = a.saturating_add(b);
        }
        for (rota, v) in v.rotas {
            let r = m.rotas.entry(rota).or_default();
            r.pedidos = r.pedidos.saturating_add(v.pedidos);
            r.falhas = r.falhas.saturating_add(v.falhas);
            r.recusados = r.recusados.saturating_add(v.recusados);
            r.soma_ms = r.soma_ms.saturating_add(v.soma_ms);
            for (a, b) in r.faixas.iter_mut().zip(v.faixas) {
                *a = a.saturating_add(b);
            }
        }
        for (c, (pedidos, falhas)) in v.clinicas {
            let n = m.clinicas.entry(c).or_default();
            *n = (n.0.saturating_add(pedidos), n.1.saturating_add(falhas));
        }
        m.pessoas.extend(v.pessoas);
        for (q, v) in v.acessos {
            soma_acesso(&mut m.acessos, q, v);
        }
    }

    fn acesso(&self, q: Acesso, desde: OffsetDateTime) {
        // O relógio pode andar para trás no meio do pedido.
        let v = Vezes { primeira: desde, ultima: OffsetDateTime::now_utc().max(desde), vezes: 1 };
        soma_acesso(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner).acessos, q, v);
    }
}

/// Conta ao sair, seja como for: com resposta, com quebra no meio, ou porque a pessoa fechou a tela.
struct Conta {
    app: App,
    antes: Instant,
    hora: OffsetDateTime,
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
    /// Não coube, e mais máquina resolveria. Serviço de fora que não respondeu e gravação que esbarrou em outra também
    /// saem com 503, e não são isto.
    fn lotou(&self) -> bool {
        self.st == Some(StatusCode::SERVICE_UNAVAILABLE)
            && self.codigo == Some("cheio")
            && self.falha.is_none()
    }
    /// A linha no diário, para o que alguém pode querer ver depois. `None` é pedido comum, fora da amostra.
    fn nivel(&self, demora: Duration, quebrou: bool) -> Option<&'static str> {
        static VEZ: AtomicU32 = AtomicU32::new(0);
        let Some(st) = self.st.filter(|_| !quebrou) else {
            return Some(if quebrou { "erro" } else { "aviso" });
        };
        if self.lotou() {
            Some("lotado")
        } else if st == StatusCode::SERVICE_UNAVAILABLE {
            Some("aviso")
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
        if self.lotou() {
            self.app.limites.conta_recusa();
        }
        let caminho = self.rota.as_ref().map_or("fora das rotas", |r| r.as_str());
        let caminho = caminho.strip_prefix("/api/v1").unwrap_or(caminho);
        let metodo = nome_do_metodo(&self.metodo);
        let rota = format!("{metodo} {caminho}");
        let clinica = self.marca.clinica.get().copied();
        if let Some(nivel) = nivel {
            // Quem esbarrou noutra gravação tenta de novo e segue, mas o motivo continua na lista de erros.
            let texto = (nivel == "erro" || self.falha.is_some()).then(|| {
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
        let usuario = self.marca.usuario.get().copied();
        let medidas = &self.app.medidas;
        medidas.0.lock().unwrap_or_else(PoisonError::into_inner).conta(demora, rota, fim, clinica, usuario);
        if let Some(rede) = self.ip.as_ref().and_then(endereco) {
            medidas.acesso(Acesso { clinica, usuario, rede }, self.hora);
        }
    }
}

/// O endereço de quem pediu, inteiro, como o balanceador escreveu.
fn endereco(v: &HeaderValue) -> Option<IpAddr> {
    v.to_str().ok()?.trim().parse::<IpAddr>().ok().map(|r| r.to_canonical())
}

/// Camada do resto do endereço: as páginas do site e das telas. A API tem o registro dela, que sabe quem é a pessoa.
/// Peça, imagem e e-mail aberto não são acesso de ninguém ao sistema.
pub async fn visita(State(app): State<App>, p: Request, segue: Next) -> Response {
    let r = p.uri().path();
    if !["/api/", "/pecas/", "/correio/"].iter().any(|de| r.starts_with(de))
        && let Some(rede) = p.headers().get("x-real-ip").and_then(endereco)
    {
        app.medidas.acesso(Acesso { clinica: None, usuario: None, rede }, OffsetDateTime::now_utc());
    }
    segue.run(p).await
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
        hora: OffsetDateTime::now_utc(),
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

    #[test]
    fn o_acesso_junta_a_mesma_conta_e_endereco_e_nao_enche_a_memoria() {
        let mut t = Acessos::default();
        let (cedo, tarde) = (OffsetDateTime::UNIX_EPOCH, OffsetDateTime::UNIX_EPOCH + Duration::from_secs(9));
        let v = |q| Vezes { primeira: q, ultima: q, vezes: 1 };
        let de = |n: u32, usuario| Acesso { clinica: None, usuario, rede: IpAddr::from(n.to_be_bytes()) };
        soma_acesso(&mut t, de(1, None), v(tarde));
        soma_acesso(&mut t, de(1, None), v(cedo));
        let x = t[&de(1, None)];
        assert_eq!((x.primeira, x.ultima, x.vezes), (cedo, tarde, 2));
        for n in 0..u32::try_from(VISITAS).unwrap() + 50 {
            soma_acesso(&mut t, de(n, None), v(cedo));
        }
        assert_eq!(t.len(), VISITAS);
        // Quem está dentro entra sempre, e quem já estava na conta continua somando.
        soma_acesso(&mut t, de(1, Some(Uuid::now_v7())), v(cedo));
        soma_acesso(&mut t, de(1, None), v(cedo));
        assert_eq!((t.len(), t[&de(1, None)].vezes), (VISITAS + 1, 4));
    }
}
