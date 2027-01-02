//! Quando passa do que o servidor aguenta, é melhor recusar um pouco e rápido do que atrasar todo mundo.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use axum::{
    extract::{MatchedPath, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use sha2::{Digest as _, Sha256};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

use crate::{App, Erro, Resposta, diario::minuto_de_agora, senha::Filas};

const ESPERA: Duration = Duration::from_millis(500);
/// Nenhuma rota comum demora isto. Passou, solta a vaga e a transação.
const PRAZO: Duration = Duration::from_secs(10);
/// O pedido inteiro, contando o que esperou de outra empresa em [`la_fora`]. A tela desiste em 60 segundos.
const PRAZO_COM_FORA: Duration = Duration::from_secs(55);

/// Quantos pedidos de uma clínica só correm juntos em cada servidor: três de cada cinco conexões com o banco. Menos do que
/// todas, sempre, porque a que sobra é das vizinhas. Com vinte conexões são doze, e uma equipe inteira usando não chega lá.
fn da_clinica(conexoes: u32) -> usize {
    (conexoes as usize * 3 / 5).clamp(1, 32)
}
/// Desses, quantos podem ser dos que leem meses de dados. Os outros esperam a vez, e só os dela.
fn pesados(conexoes: u32) -> usize {
    (conexoes as usize / 5).clamp(1, 4)
}
/// Quanto um pedido espera a vez na própria clínica antes de a tela ouvir que tente depois.
const VEZ: Duration = Duration::from_secs(3);
/// O que lê um período inteiro ou monta arquivo. Rota nova que faça isso entra aqui, pelo começo do caminho, e quem cobra é
/// `quem_le_muito_espera_a_vez`, em `silvea/src/muros/peso.rs`, que pede cada rota a uma clínica de um ano e conta o que ela leu.
const LE_MUITO: [&str; 22] = [
    "/relatorios",
    "/repasses",
    "/retorno",
    "/balcao/sem-conta",
    "/direcao",
    "/contador",
    "/levar",
    "/pacientes/{id}/levar",
    "/auditoria",
    "/convenios/{id}/extrato",
    "/convenios/{id}/numeros",
    "/convenios/caminho",
    "/guias",
    "/extrato",
    "/caixa/mes",
    "/caixa/frente",
    "/custo",
    "/notas/por-fazer",
    "/receita-saude",
    "/pacientes/{id}/recibo-anual",
    "/repetidos",
    "/rdo",
];

/// As vagas de uma clínica, contadas pelo endereço por onde o pedido chegou: quem é a pessoa só se sabe depois.
struct DaClinica {
    todas: Arc<Semaphore>,
    pesadas: Arc<Semaphore>,
}

/// A vez de um pedido na clínica dele. Ao sair o último, a conta da clínica some da memória.
struct Vez<'a> {
    l: &'a Limites,
    onde: String,
    casa: Arc<DaClinica>,
}
impl Drop for Vez<'_> {
    fn drop(&mut self) {
        let mut m = self.l.clinicas.lock().unwrap_or_else(PoisonError::into_inner);
        // A do mapa e a desta vez: não sobrou mais ninguém.
        if Arc::strong_count(&self.casa) == 2 {
            m.remove(&self.onde);
        }
    }
}

/// Se o caminho, como está escrito na rota, é dos que leem muito.
#[must_use]
pub fn le_muito(caminho: &str) -> bool {
    let c = caminho.strip_prefix("/api/v1").unwrap_or(caminho);
    LE_MUITO.iter().any(|p| c.strip_prefix(p).is_some_and(|r| r.is_empty() || r.starts_with('/')))
}

pub struct Limites {
    vagas: Arc<Semaphore>,
    clinicas: Mutex<HashMap<String, Arc<DaClinica>>>,
    conexoes: u32,
    pub(crate) senha: Filas,
    recusas: AtomicU64,
}

impl Limites {
    pub(crate) fn novo(simultaneos: usize, conexoes: u32) -> Self {
        Self {
            vagas: Arc::new(Semaphore::new(simultaneos)),
            clinicas: Mutex::default(),
            conexoes,
            senha: Filas::default(),
            recusas: AtomicU64::new(0),
        }
    }
    fn vez(&self, onde: &str) -> Vez<'_> {
        let mut m = self.clinicas.lock().unwrap_or_else(PoisonError::into_inner);
        let nova = || {
            Arc::new(DaClinica {
                todas: Arc::new(Semaphore::new(da_clinica(self.conexoes))),
                pesadas: Arc::new(Semaphore::new(pesados(self.conexoes))),
            })
        };
        let casa = Arc::clone(m.entry(onde.to_owned()).or_insert_with(nova));
        Vez { l: self, onde: onde.to_owned(), casa }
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
///
/// Antes da vaga de todos vem a vez na própria clínica: quem pede demais espera na fila dela, e não na das vizinhas.
pub async fn admite(
    State(app): State<App>,
    rota: Option<MatchedPath>,
    pedido: Request,
    segue: Next,
) -> Response {
    let h = pedido.headers();
    // O site, a página de abrir e o painel são de todo mundo: ali não há uma clínica para segurar.
    let de_todos = app.na_raiz(h) || app.na_abertura(h) || app.no_painel(h);
    let onde = if de_todos { None } else { crate::clinica::endereco(h) };
    let vez = onde.map(|o| app.limites.vez(&o));
    let pesado = rota.is_some_and(|r| le_muito(r.as_str()));
    let na_casa = async {
        let Some(v) = &vez else { return Some(None) };
        // A pesada primeiro: quem espera por ela não pode segurar a vaga de quem só abre a agenda.
        let p = if pesado { Some(Arc::clone(&v.casa.pesadas).acquire_owned().await.ok()?) } else { None };
        Some(Some((p, Arc::clone(&v.casa.todas).acquire_owned().await.ok()?)))
    };
    let Ok(Some(dela)) = tokio::time::timeout(VEZ, na_casa).await else {
        return muito_junto(pesado).into_response();
    };
    let Ok(Ok(vaga)) = tokio::time::timeout(ESPERA, Arc::clone(&app.limites.vagas).acquire_owned()).await
    else {
        return Erro::Cheio.into_response();
    };
    let (_pesada, da_casa) = dela.unzip();
    let lugar = Arc::new(Lugar {
        casa: vez.as_ref().map(|v| Arc::clone(&v.casa.todas)),
        geral: Arc::clone(&app.limites.vagas),
        comeco: Instant::now(),
        agora: Mutex::new(Agora { vagas: (da_casa, Some(vaga)), fora: Duration::ZERO, saiu: None }),
    });
    tokio::select! {
        r = LUGAR.scope(Arc::clone(&lugar), segue.run(pedido)) => r,
        () = lugar.acaba() => Erro::Cheio.into_response(),
    }
}

/// O lugar de um pedido que está correndo, e quanto dele ainda é tempo nosso.
struct Lugar {
    casa: Option<Arc<Semaphore>>,
    geral: Arc<Semaphore>,
    comeco: Instant,
    agora: Mutex<Agora>,
}
type Vagas = (Option<OwnedSemaphorePermit>, Option<OwnedSemaphorePermit>);
struct Agora {
    vagas: Vagas,
    /// O que já esperou de fora, sem contar a espera de agora.
    fora: Duration,
    saiu: Option<Instant>,
}

tokio::task_local! {
    static LUGAR: Arc<Lugar>;
}

impl Lugar {
    fn agora(&self) -> std::sync::MutexGuard<'_, Agora> {
        self.agora.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Espera o prazo acabar. O tempo de fora não conta nele, só no do pedido inteiro.
    async fn acaba(&self) {
        loop {
            let (usou, fora) = {
                let a = self.agora();
                let fora = a.fora + a.saiu.map_or(Duration::ZERO, |s| s.elapsed());
                (self.comeco.elapsed().saturating_sub(fora), a.saiu.is_some())
            };
            let falta = PRAZO.saturating_sub(usou).min(PRAZO_COM_FORA.saturating_sub(self.comeco.elapsed()));
            if falta.is_zero() {
                return;
            }
            // Com o relógio parado, a mesma conta daria a mesma sobra: olha de novo daqui a pouco.
            tokio::time::sleep(if fora { falta.max(Duration::from_millis(100)) } else { falta }).await;
        }
    }
    async fn volta(&self) {
        let vagas = async {
            let casa = match &self.casa {
                Some(c) => Arc::clone(c).acquire_owned().await.ok(),
                None => None,
            };
            (casa, Arc::clone(&self.geral).acquire_owned().await.ok())
        };
        // O outro lado já fez a parte dele: sem vaga a tempo, termina assim mesmo, em vez de jogar fora o que veio.
        if let Ok(v) = tokio::time::timeout(VEZ, vagas).await {
            self.agora().vagas = v;
        }
    }
}

/// Enquanto vive, o pedido está lá fora. Solto antes da hora, o relógio também volta a andar.
struct Fora(Arc<Lugar>);
impl Fora {
    fn sai(l: Arc<Lugar>) -> Self {
        let vagas = {
            let mut a = l.agora();
            a.saiu = Some(Instant::now());
            std::mem::take(&mut a.vagas)
        };
        drop(vagas);
        Self(l)
    }
}
impl Drop for Fora {
    fn drop(&mut self) {
        let mut a = self.0.agora();
        let foi = a.saiu.take().map_or(Duration::ZERO, |s| s.elapsed());
        a.fora += foi;
    }
}

/// Espera outra empresa sem ocupar o lugar de ninguém: devolve a vez da clínica e a do servidor, e o relógio do pedido
/// para. Chame sem transação aberta, e com prazo próprio, menor que [`PRAZO_COM_FORA`]: é ele que dá a frase certa.
pub async fn la_fora<T>(espera: impl Future<Output = T>) -> T {
    // Fora de um pedido, ou já do lado de fora, não há o que devolver.
    let Some(l) = LUGAR.try_with(Arc::clone).ok().filter(|l| l.agora().saiu.is_none()) else {
        return espera.await;
    };
    let fora = Fora::sai(Arc::clone(&l));
    let r = espera.await;
    drop(fora);
    l.volta().await;
    r
}

/// A mesma recusa de sistema cheio, que a tela já sabe esperar e repetir, com outra frase e sem contar como lotação: o
/// servidor tem folga, e quem passou da conta foi uma clínica só.
fn muito_junto(pesado: bool) -> Erro {
    Erro::Recusa {
        status: StatusCode::SERVICE_UNAVAILABLE,
        codigo: "espere_a_vez",
        mensagem: if pesado {
            "Há muitos relatórios da clínica saindo ao mesmo tempo. Tente de novo em instantes.".into()
        } else {
            "A clínica mandou pedidos demais ao mesmo tempo. Tente de novo em instantes.".into()
        },
        espera: Some(2),
    }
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

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn so_o_que_le_um_periodo_inteiro_e_pesado() {
        for c in [
            "/api/v1/relatorios/{id}",
            "/relatorios",
            "/repasses/{profissional_id}/linhas",
            "/pacientes/{id}/levar",
            "/receita-saude/aviso",
            "/convenios/caminho",
        ] {
            assert!(le_muito(c), "{c}");
        }
        for c in
            ["/agenda", "/pacientes/{id}", "/retornos", "/auditorias", "/painel", "/convenios/{id}", "/caixa"]
        {
            assert!(!le_muito(c), "{c}");
        }
    }

    /// O endereço vem de quem pede, e pode ser qualquer um: a conta não pode crescer para sempre.
    #[test]
    fn a_clinica_sem_ninguem_sai_da_memoria() {
        let l = Limites::novo(8, 20);
        let (a, b) = (l.vez("a.exemplo"), l.vez("a.exemplo"));
        let c = l.vez("b.exemplo");
        assert_eq!(l.clinicas.lock().unwrap().len(), 2);
        drop(a);
        assert_eq!(l.clinicas.lock().unwrap().len(), 2, "ainda há um pedido desta");
        drop(b);
        drop(c);
        assert!(l.clinicas.lock().unwrap().is_empty());
    }

    /// Por mais que uma clínica peça, sobra conexão para a vizinha, e dentro dela sobra vaga para quem só abre a agenda.
    #[test]
    fn uma_clinica_nunca_ocupa_todas_as_conexoes() {
        for conexoes in [2, 3, 5, 10, 20, 40, 200] {
            let (todas, pesadas) = (da_clinica(conexoes), pesados(conexoes));
            assert!(todas < conexoes as usize, "{conexoes} conexões e {todas} vagas");
            assert!(
                pesadas <= todas && (conexoes < 5 || pesadas < todas),
                "{conexoes}: {pesadas} de {todas}"
            );
        }
        assert_eq!((da_clinica(20), pesados(20)), (12, 4));
        let l = Limites::novo(256, 20);
        let v = l.vez("lumiar");
        assert_eq!((v.casa.todas.available_permits(), v.casa.pesadas.available_permits()), (12, 4));
    }

    fn app_de_teste() -> App {
        let url = "postgres://ninguem@127.0.0.1:1/nada";
        let banco = sqlx::postgres::PgPoolOptions::new().connect_lazy(url).unwrap();
        App::novo(crate::Config { conexoes: 5, ..crate::Config::de_teste(url.into()) }, banco)
    }

    /// Quem espera outra empresa passa do prazo comum sem ser cortado, e não ocupa a vez de ninguém enquanto isso.
    #[tokio::test]
    async fn esperar_de_fora_nao_gasta_prazo_nem_vaga() {
        use axum::{Router, body::Body, routing::get};
        use tower::ServiceExt as _;
        let app = app_de_teste();
        let cheias = app.limites.livres();
        let rotas = Router::new()
            .route("/fora", get(|| la_fora(tokio::time::sleep(PRAZO + Duration::from_secs(1)))))
            .route("/preso", get(|| tokio::time::sleep(PRAZO * 2)))
            .route("/agenda", get(|| async {}))
            .layer(axum::middleware::from_fn_with_state(app.clone(), admite));
        let pede = |rota: &str| {
            let p = Request::builder().uri(rota).header("host", "lumiar.localhost").body(Body::empty());
            let r = rotas.clone().oneshot(p.unwrap());
            async move { r.await.unwrap().status() }
        };
        // Mais do que cabe de uma clínica: se segurassem a vez, a agenda não abria.
        let fora: Vec<_> = (0..da_clinica(5) + 3).map(|_| tokio::spawn(pede("/fora"))).collect();
        let preso = tokio::spawn(pede("/preso"));
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(app.limites.livres(), cheias - 1, "só o que trabalha aqui ocupa vaga");
        assert_eq!(pede("/agenda").await, StatusCode::OK);
        for f in fora {
            assert_eq!(f.await.unwrap(), StatusCode::OK);
        }
        assert_eq!(preso.await.unwrap(), StatusCode::SERVICE_UNAVAILABLE, "o que é nosso continua com prazo");
        assert_eq!(app.limites.livres(), cheias, "toda vaga voltou");
    }

    /// Uma clínica que pede relatório demais espera por si mesma. A agenda dela e os relatórios da vizinha andam.
    #[tokio::test]
    async fn quem_pede_demais_espera_na_propria_fila() {
        use axum::{Router, body::Body, routing::get};
        use tower::ServiceExt as _;
        let url = "postgres://ninguem@127.0.0.1:1/nada";
        let banco = sqlx::postgres::PgPoolOptions::new().connect_lazy(url).unwrap();
        let config = crate::Config { conexoes: 20, ..crate::Config::de_teste(url.into()) };
        let app = App::novo(config, banco);
        let pesados = pesados(20);
        let solta = Arc::new(Semaphore::new(0));
        let s = Arc::clone(&solta);
        let rotas = Router::new()
            .route(
                "/relatorios/{id}",
                get(move || {
                    let s = Arc::clone(&s);
                    async move { s.acquire().await.unwrap().forget() }
                }),
            )
            .route("/agenda", get(|| async {}))
            .layer(axum::middleware::from_fn_with_state(app.clone(), admite));
        let pede = |casa: &str, rota: &str| {
            let p =
                Request::builder().uri(rota).header("host", format!("{casa}.localhost")).body(Body::empty());
            let r = rotas.clone().oneshot(p.unwrap());
            async move { r.await.unwrap() }
        };
        let presos: Vec<_> =
            (0..pesados).map(|_| tokio::spawn(pede("lumiar", "/relatorios/caixa"))).collect();
        let da_vizinha = tokio::spawn(pede("aroeira", "/relatorios/caixa"));
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(pede("lumiar", "/agenda").await.status(), StatusCode::OK);

        // Com a porta escrita, com ponto no fim ou em maiúscula, é a mesma clínica.
        let r = pede("LUMIAR.localhost.:8081", "/relatorios/caixa").await;
        assert_eq!(
            (r.status(), &r.headers()["retry-after"]),
            (StatusCode::SERVICE_UNAVAILABLE, &"2".parse().unwrap())
        );
        let corpo = axum::body::to_bytes(r.into_body(), 1000).await.unwrap();
        assert!(String::from_utf8_lossy(&corpo).contains("espere_a_vez"));

        // Um acaba, e quem estava na fila entra.
        let espera = tokio::spawn(pede("lumiar", "/relatorios/caixa"));
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(!espera.is_finished() && !da_vizinha.is_finished());
        solta.add_permits(pesados + 2);
        for p in presos.into_iter().chain([espera, da_vizinha]) {
            assert_eq!(p.await.unwrap().status(), StatusCode::OK);
        }
    }
}
