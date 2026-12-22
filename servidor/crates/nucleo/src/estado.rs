use std::{sync::Arc, time::Duration};

use axum::extract::FromRef;
use moka::future::Cache;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{clinica::Clinica, eventos::Eventos, limites::Limites, modulos::Ajustes, sessao::Sessao};

#[derive(Clone, Debug)]
pub struct Config {
    pub banco_url: String,
    /// Fim do endereço das clínicas: `lumiar.silvea.app` tem base `silvea.app`.
    pub dominio_base: String,
    pub conexoes: u32,
    /// Pedidos atendidos ao mesmo tempo. Acima disso, espera curta e depois 503.
    pub simultaneos: usize,
    /// Cookie só em https. Desligue apenas no computador de quem desenvolve.
    pub cookie_seguro: bool,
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
    pub(crate) clinicas: Cache<String, Option<Arc<Clinica>>>,
    pub(crate) sessoes: Cache<(Uuid, [u8; 32]), Arc<Sessao>>,
    pub(crate) ajustes: Cache<Uuid, Arc<Ajustes>>,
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
            limites: Limites::novo(config.simultaneos),
            eventos: Eventos::default(),
            clinicas: Cache::builder().max_capacity(10_000).time_to_live(validade).build(),
            sessoes: Cache::builder()
                .max_capacity(50_000)
                .time_to_live(validade)
                .support_invalidation_closures()
                .build(),
            ajustes: Cache::builder().max_capacity(10_000).time_to_live(validade).build(),
            config,
            banco,
        }))
    }

    /// Tira uma sessão da memória deste servidor na hora. Os outros recebem pelo evento `cache`.
    pub async fn esquece_sessao(&self, s: &Sessao) {
        self.sessoes.invalidate(&(s.clinica.id, s.resumo_token)).await;
    }

    /// Esquece tudo o que está em memória de uma clínica.
    pub(crate) async fn esquece(&self, clinica: Uuid) {
        self.ajustes.invalidate(&clinica).await;
        if self.sessoes.invalidate_entries_if(move |(c, _), _| *c == clinica).is_err() {
            self.sessoes.invalidate_all();
        }
        self.clinicas.invalidate_all();
    }
    pub(crate) fn esquece_tudo(&self) {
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
