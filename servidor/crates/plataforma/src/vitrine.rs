//! O que o site mostra e quem manda é o painel: os planos, os preços e os anúncios. Uma leitura serve a todos os
//! visitantes. Mudou no painel, a visita seguinte já espera o valor novo; o que muda sozinho, como um cupom que acaba, chega
//! em segundos. Se o banco não responde, vale o último que se soube.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};

use axum::{
    Json,
    extract::State,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use nucleo::{App, Erro, Resposta, modulos::com_quem_depende};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::Date;
use tokio::sync::{Mutex, RwLock};
use uuid::Uuid;

use crate::{
    Casa, abertura,
    assinatura::cupons,
    dados::{self, Dados},
    recursos::hoje,
};

/// Muitos visitantes ao mesmo tempo, uma leitura do banco.
const VALE: Duration = Duration::from_secs(20);
/// Quanto a visita espera pelo valor novo antes de seguir com o que há.
const ESPERA: Duration = Duration::from_millis(1500);
/// O banco não respondeu: por este tempo ninguém mais espera por ele.
const DESCANSA: Duration = Duration::from_secs(10);
/// Ninguém passou por aqui há muito: um cupom pode ter acabado no meio. Esta visita espera a leitura nova.
const VELHA: Duration = Duration::from_secs(60);

/// Um plano como o site conta.
#[derive(Debug, Clone, FromRow)]
pub struct Plano {
    pub id: String,
    pub nome: String,
    /// Quantas pessoas cabem. Nulo é sem limite.
    pub ate: Option<i32>,
    /// Centavos por mês. Zero é plano ainda sem preço.
    pub preco: i64,
    /// Centavos por mês de cada pessoa a mais. Nulo não vende.
    pub pessoa: Option<i64>,
    /// Os recursos que o plano não leva.
    pub fora: Vec<String>,
    pub para: Option<String>,
    pub resolve: Option<String>,
    pub destaque: bool,
}

/// Tudo o que o site diz e o painel manda, numa leitura só.
#[derive(Debug, Clone)]
pub struct DoSite {
    /// Na ordem em que aparecem.
    pub planos: Vec<Plano>,
    pub dados: Dados,
    /// O que `GET /oferta` responde.
    pub oferta: Value,
}

struct Lida {
    em: Instant,
    /// Quantas vezes o painel tinha mudado antes desta leitura.
    painel: u64,
    /// Nulo é o banco sem resposta, e nada lido antes.
    site: Option<Arc<DoSite>>,
    /// A leitura desta vez não chegou.
    falhou: bool,
}

struct Dentro {
    casa: Casa,
    lida: RwLock<Option<Lida>>,
    /// Uma leitura por vez.
    lendo: Mutex<()>,
    renovando: AtomicBool,
}

#[derive(Clone)]
pub struct Vitrine(Arc<Dentro>);

impl Vitrine {
    #[must_use]
    pub fn nova(app: &App) -> Self {
        Self(Arc::new(Dentro {
            casa: Casa::nova(app),
            lida: RwLock::default(),
            lendo: Mutex::default(),
            renovando: AtomicBool::new(false),
        }))
    }

    pub(crate) fn casa(&self) -> &Casa {
        &self.0.casa
    }

    /// O que o painel diz agora, ou o último que se soube. Nada é o banco fora do ar desde que o servidor subiu.
    pub async fn agora(&self) -> Option<Arc<DoSite>> {
        let painel = self.0.casa.app.painel_mudou();
        {
            let lida = self.0.lida.read().await;
            if let Some(l) = lida.as_ref() {
                let idade = l.em.elapsed();
                if l.falhou && l.painel == painel && idade < DESCANSA {
                    return l.site.clone();
                }
                if !l.falhou && l.painel == painel && idade < VELHA {
                    // Passou da hora, mas ninguém mexeu: quem chegou leva o que há, e a leitura nova corre por trás.
                    if idade >= VALE {
                        self.renova_por_tras();
                    }
                    return l.site.clone();
                }
            }
        }
        // A leitura segue sozinha se a visita desistir: o próximo já a encontra pronta.
        let eu = self.clone();
        let le = tokio::spawn(async move { eu.le(painel).await });
        match tokio::time::timeout(ESPERA, le).await {
            Ok(Ok(v)) => v,
            _ => self.0.lida.read().await.as_ref().and_then(|l| l.site.clone()),
        }
    }

    fn renova_por_tras(&self) {
        if self.0.renovando.swap(true, SeqCst) {
            return;
        }
        let eu = self.clone();
        tokio::spawn(async move {
            eu.le(eu.0.casa.app.painel_mudou()).await;
            eu.0.renovando.store(false, SeqCst);
        });
    }

    /// `viu`: quantas vezes o painel tinha mudado quando a visita chegou.
    async fn le(&self, viu: u64) -> Option<Arc<DoSite>> {
        let _um = self.0.lendo.lock().await;
        // Quem esperou a vez aproveita o que o da frente leu.
        if let Some(l) = self.0.lida.read().await.as_ref()
            && l.painel >= viu
            && l.em.elapsed() < if l.falhou { DESCANSA } else { VALE }
        {
            return l.site.clone();
        }
        // Antes de ir ao banco: o que mudar durante a leitura faz a próxima visita ler de novo.
        let painel = self.0.casa.app.painel_mudou();
        let novo = monta(&self.0.casa).await;
        let mut lida = self.0.lida.write().await;
        let (site, falhou) = match novo {
            Ok(s) => (Some(Arc::new(s)), false),
            Err(e) => {
                tracing::warn!(erro = ?e, "o site ficou com o último preço que leu");
                (lida.take().and_then(|l| l.site), true)
            }
        };
        *lida = Some(Lida { em: Instant::now(), painel, site: site.clone(), falhou });
        site
    }
}

/// `GET /oferta`: público, sem sessão. O que sai aqui qualquer visitante do site já vê.
pub async fn oferta(State(v): State<Vitrine>) -> Resposta<Response> {
    let site = v.agora().await.ok_or_else(|| Erro::Interno("o site ainda não leu os preços".into()))?;
    let mut r = Json(&site.oferta).into_response();
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=60"));
    Ok(r)
}

#[derive(FromRow)]
struct Banner {
    lugar: String,
    titulo: String,
    texto: Option<String>,
    botao: String,
    cupom_id: Option<Uuid>,
    ate: Option<Date>,
}

async fn monta(casa: &Casa) -> Resposta<DoSite> {
    let mut tx = casa.tx().await?;
    let mut planos: Vec<Plano> = sqlx::query_as(
        "select id, nome, usuarios_ate as ate, preco, case when usuarios_ate is not null then pessoa_a_mais end as pessoa, \
           fora, para, resolve, destaque from planos where no_site order by ordem, usuarios_ate nulls last, id",
    )
    .fetch_all(&mut *tx)
    .await?;
    for p in &mut planos {
        // O recurso que precisa de outro que o plano não leva também não vai: o site não o promete.
        p.fora = com_quem_depende(&p.fora);
    }
    let banners: Vec<Banner> = sqlx::query_as(
        "select lugar, titulo, texto, botao, cupom_id, ate from site_banners \
         where ligado and coalesce(de, $1) <= $1 and coalesce(ate, $1) >= $1",
    )
    .bind(hoje())
    .fetch_all(&mut *tx)
    .await?;
    let ids: Vec<Uuid> = banners.iter().filter_map(|b| b.cupom_id).collect();
    let valem = cupons::que_valem(&mut tx, &ids).await?;
    let porta = abertura::porta(&mut tx, false).await?;
    let dados = dados::le(&mut tx).await?;
    tx.commit().await?;
    let com_preco: Vec<&Plano> = planos.iter().filter(|p| p.preco > 0).collect();
    let mut oferta = json!({
        "planos": com_preco.iter().map(|p| json!({ "id": p.id, "nome": p.nome, "ate": p.ate, "preco": p.preco })).collect::<Vec<_>>(),
        // `aberta`: quem chega sem convite abre a conta sozinho, agora, se for de uma destas profissões.
        "aberta": porta.porta == "aberta", "areas": porta.areas, "faixa": null, "entrada": null,
    });
    for b in banners {
        let cupom = match b.cupom_id {
            None => None,
            // Anunciar desconto que não vale mais é pior que não anunciar nada.
            Some(id) => match valem.iter().find(|c| c.id == id) {
                Some(c) => Some(cupons::com_precos(c, com_preco.iter().map(|p| (p.id.as_str(), p.preco)))),
                None => continue,
            },
        };
        oferta[b.lugar] = json!({ "titulo": b.titulo, "texto": b.texto, "botao": b.botao, "cupom": cupom,
            "ate": b.ate.map(|d| d.to_string()) });
    }
    Ok(DoSite { planos, dados, oferta })
}
