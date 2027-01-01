use std::{
    hash::Hash,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::SeqCst},
    },
    time::Duration,
};

use axum::extract::FromRef;
use moka::future::Cache;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    clinica::Clinica,
    cofre::Cofre,
    diario::{Diario, Freio},
    eventos::{Corte, Eventos},
    limites::Limites,
    medidas::Medidas,
    modulos::Ajustes,
    sessao::Sessao,
};

#[derive(Clone)]
pub struct Config {
    pub banco_url: String,
    /// Fim do endereço das clínicas: `lumiar.silvea.app` tem base `silvea.app`.
    pub dominio_base: String,
    pub conexoes: u32,
    /// Pedidos atendidos ao mesmo tempo. Acima disso, espera curta e depois 503.
    pub simultaneos: usize,
    /// Cookie só em https. Desligue apenas no computador de quem desenvolve.
    pub cookie_seguro: bool,
    /// Chave dos segredos guardados, de `SILVEA_COFRE`. Sem ela, o que precisa de segredo não liga.
    pub cofre: Option<Cofre>,
    /// Por onde passa o vídeo quando os dois aparelhos não se alcançam. Sem ele, só o caminho direto.
    pub rele: Option<Rele>,
    /// A porta em que o servidor atende. Só entra em link no computador de quem desenvolve: no ar é sempre https.
    pub porta: u16,
    /// Onde o e-mail cai em vez de sair, só no computador de quem desenvolve. No ar é sempre vazia.
    pub correio_pasta: Option<PathBuf>,
    /// Quantos avisos por e-mail saem por dia, somando as clínicas. Senha, código e o que é da segurança da conta não
    /// contam nem esperam: o limite existe para que eles nunca fiquem sem vez no serviço de e-mail.
    pub correio_por_dia: u16,
}

/// O servidor que apresenta um aparelho ao outro e, se preciso, leva a imagem cifrada entre eles (coturn, `entrega/`).
#[derive(Clone)]
pub struct Rele {
    /// `turn:video.silvea.app:3478?transport=udp`, um por caminho.
    pub enderecos: Vec<String>,
    /// O mesmo `static-auth-secret` do coturn. Nunca sai daqui: a tela recebe uma senha que vence em horas.
    pub segredo: String,
}

impl Rele {
    /// Endereços separados por vírgula. Vazio é não ter.
    ///
    /// # Errors
    /// Quando falta uma das duas partes, ou o endereço não é de relé.
    pub fn le(enderecos: &str, segredo: &str) -> Result<Option<Self>, String> {
        let l: Vec<String> =
            enderecos.split(',').map(str::trim).filter(|e| !e.is_empty()).map(Into::into).collect();
        if l.is_empty() && segredo.is_empty() {
            return Ok(None);
        }
        if l.is_empty() || !l.iter().all(|e| e.starts_with("turn:") || e.starts_with("turns:")) {
            return Err("SILVEA_RELE precisa de endereços começados por turn: ou turns:".into());
        }
        if segredo.len() < 32 {
            return Err("SILVEA_RELE_SEGREDO precisa de pelo menos 32 letras".into());
        }
        Ok(Some(Self { enderecos: l, segredo: segredo.into() }))
    }
}

// Escrito à mão para a senha do banco nunca sair num registro.
impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("dominio_base", &self.dominio_base)
            .field("conexoes", &self.conexoes)
            .field("simultaneos", &self.simultaneos)
            .field("cookie_seguro", &self.cookie_seguro)
            .field("cofre", &self.cofre)
            .field("rele", &self.rele.as_ref().map(|r| &r.enderecos))
            .finish_non_exhaustive()
    }
}

impl Config {
    #[must_use]
    pub fn de_teste(banco_url: String) -> Self {
        Self {
            banco_url,
            dominio_base: "localhost".into(),
            conexoes: 5,
            simultaneos: 64,
            cookie_seguro: false,
            cofre: Cofre::sorteado().ok(),
            rele: None,
            porta: 8081,
            correio_pasta: None,
            correio_por_dia: 60,
        }
    }
}

/// Estado do servidor. Clonar é barato: tudo lá dentro é compartilhado.
#[derive(Clone)]
pub struct App(Arc<Dentro>);

pub struct Dentro {
    pub config: Config,
    pub banco: PgPool,
    pub eventos: Eventos,
    pub limites: Limites,
    pub medidas: Medidas,
    pub diario: Diario,
    /// Quanto cada um já mandou neste minuto: tropeço de tela, por clínica, e leitura de fora, por chave.
    pub freios: Freio,
    pub(crate) clinicas: Cache<String, Option<Arc<Clinica>>>,
    pub(crate) sessoes: Cache<(Uuid, [u8; 32]), Arc<Sessao>>,
    pub(crate) ajustes: Cache<Uuid, Arc<Ajustes>>,
    /// Sobe a cada limpeza da memória. Ver `App::guarda`.
    epoca: AtomicU64,
    /// Sobe a cada mudança feita no painel da Silvea. O site lê para saber se o que ele mostra ainda vale.
    painel: AtomicU64,
}

impl std::ops::Deref for App {
    type Target = Dentro;
    fn deref(&self) -> &Dentro {
        &self.0
    }
}

impl App {
    #[must_use]
    pub fn novo(config: Config, banco: PgPool) -> Self {
        // A validade curta é a rede de segurança. Quem limpa na hora é o evento `cache`.
        let validade = Duration::from_secs(60);
        Self(Arc::new(Dentro {
            limites: Limites::novo(config.simultaneos, config.conexoes),
            eventos: Eventos::default(),
            medidas: Medidas::default(),
            diario: Diario::default(),
            freios: Freio::default(),
            clinicas: Cache::builder().max_capacity(10_000).time_to_live(validade).build(),
            sessoes: Cache::builder().max_capacity(50_000).time_to_live(validade).build(),
            ajustes: Cache::builder().max_capacity(10_000).time_to_live(validade).build(),
            epoca: AtomicU64::new(0),
            painel: AtomicU64::new(1),
            config,
            banco,
        }))
    }

    pub fn painel_mudou(&self) -> u64 {
        self.painel.load(SeqCst)
    }

    pub fn mexeu_no_painel(&self) {
        self.painel.fetch_add(1, SeqCst);
    }

    pub(crate) fn epoca(&self) -> u64 {
        self.epoca.load(SeqCst)
    }

    /// Guarda o que veio do banco, mas só se nada foi limpo desde a leitura. Sem isto, quem leu antes de um
    /// acesso ser cortado devolveria o acesso antigo à memória logo depois do corte.
    /// `antes` é a `epoca` lida antes de ir ao banco.
    pub(crate) async fn guarda<K, V>(&self, onde: &Cache<K, V>, chave: K, valor: V, antes: u64)
    where
        K: Hash + Eq + Clone + Send + Sync + 'static,
        V: Clone + Send + Sync + 'static,
    {
        onde.insert(chave.clone(), valor).await;
        if self.epoca() != antes {
            onde.invalidate(&chave).await;
        }
    }

    /// Tira uma sessão da memória deste servidor na hora. Os outros recebem pelo evento `sessao`.
    pub async fn esquece_sessao(&self, s: &Sessao) {
        self.epoca.fetch_add(1, SeqCst);
        self.sessoes.invalidate(&(s.clinica.id, s.resumo_token)).await;
        self.eventos.corta(Corte::Pessoa(s.clinica.id, s.usuario));
    }

    /// Esquece as sessões de uma pessoa e confere de novo as telas dela. Chame depois de fechar a transação
    /// que mudou o acesso; aos outros servidores, publique o evento `sessao` com o id da pessoa.
    pub async fn esquece_pessoa(&self, clinica: Uuid, usuario: Uuid) {
        self.epoca.fetch_add(1, SeqCst);
        let dela: Vec<_> = self
            .sessoes
            .iter()
            .filter(|(k, s)| k.0 == clinica && s.usuario == usuario)
            .map(|(k, _)| *k)
            .collect();
        for k in dela {
            self.sessoes.invalidate(&k).await;
        }
        self.eventos.corta(Corte::Pessoa(clinica, usuario));
    }

    /// Esquece os módulos de uma clínica, e as sessões dela, que guardam a área de cada um. Aos outros servidores,
    /// publique o evento `modulos`.
    pub async fn esquece_modulos(&self, clinica: Uuid) {
        self.epoca.fetch_add(1, SeqCst);
        self.ajustes.invalidate(&clinica).await;
        let sessoes: Vec<_> = self.sessoes.iter().filter(|(k, _)| k.0 == clinica).map(|(k, _)| *k).collect();
        for k in sessoes {
            self.sessoes.invalidate(&k).await;
        }
    }

    /// Esquece os módulos de todas as clínicas. Aos outros servidores, publique `modulos` com a clínica zerada.
    pub fn esquece_modulos_de_todas(&self) {
        self.epoca.fetch_add(1, SeqCst);
        self.ajustes.invalidate_all();
    }

    /// Esquece tudo o que está em memória de uma clínica. Só dela: as outras seguem sem ir ao banco. Aos outros
    /// servidores, publique o evento `cache`.
    pub async fn esquece(&self, clinica: Uuid) {
        self.esquece_modulos(clinica).await;
        // `None` também sai: a clínica pode ter acabado de nascer nesse endereço.
        let enderecos: Vec<_> = self
            .clinicas
            .iter()
            .filter(|(_, c)| c.as_ref().is_none_or(|c| c.id == clinica))
            .map(|(k, _)| k)
            .collect();
        for k in enderecos {
            self.clinicas.invalidate(&*k).await;
        }
    }

    pub(crate) fn esquece_tudo(&self) {
        self.epoca.fetch_add(1, SeqCst);
        self.ajustes.invalidate_all();
        self.sessoes.invalidate_all();
        self.clinicas.invalidate_all();
    }
}

impl FromRef<App> for PgPool {
    fn from_ref(a: &App) -> Self {
        a.banco.clone()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Quem leu o banco antes de um corte não pode devolver o acesso antigo à memória depois dele.
    #[tokio::test]
    async fn leitura_velha_nao_volta_para_a_memoria() {
        let banco = PgPool::connect_lazy("postgres://ninguem@localhost/nada").unwrap();
        let app = App::novo(Config::de_teste(String::new()), banco);
        let c = crate::novo_id();
        let antes = app.epoca();
        app.guarda(&app.ajustes, c, Arc::default(), antes).await;
        assert!(app.ajustes.get(&c).await.is_some());

        let antes = app.epoca();
        app.esquece_modulos(c).await;
        app.guarda(&app.ajustes, c, Arc::default(), antes).await;
        assert!(app.ajustes.get(&c).await.is_none());
    }

    #[test]
    fn senha_do_banco_nao_sai_no_registro() {
        let c = Config::de_teste("postgres://a:segredo@b/c".into());
        assert!(!format!("{c:?}").contains("segredo"));
        let rele = Rele::le("turn:a.b:3478, turns:a.b:5349", &"segredo-".repeat(4)).unwrap();
        let c = Config { rele, ..c };
        assert!(format!("{c:?}").contains("turns:a.b:5349") && !format!("{c:?}").contains("segredo"));
    }

    #[test]
    fn rele_pela_metade_nao_sobe() {
        assert!(Rele::le("", "").unwrap().is_none());
        for (e, s) in
            [("turn:a.b:3478", ""), ("", "x"), ("stun:a.b", &*"s".repeat(40)), ("turn:a.b", "curto")]
        {
            assert!(Rele::le(e, s).is_err(), "{e} {s}");
        }
    }
}
