//! O lado do Silvea: quem cria e cuida das clínicas. Vive só em `painel.<base>`, com outra sessão e outro papel no
//! banco, que não enxerga paciente, prontuário nem agenda.

mod alertas;
mod auditoria;
mod canais;
mod chaves;
mod clinicas;
mod cobranca;
mod entrar;
mod erros;
mod fator;
mod gente;
mod medidas;
mod quem;
mod recursos;
mod registros;
mod seguranca;
mod sistema;
mod situacao;
mod tropecos;
mod uso;

pub use sistema::{bate_ja, bate_sempre, confere_ja};

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    extract::{FromRef, Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
};
use nucleo::{App, Erro, Resposta, banco::Tx};
use sqlx::{PgPool, postgres::PgPoolOptions};

pub use entrar::HORAS;
pub use quem::COOKIE;

/// O `App` das clínicas, para saber o endereço e avisar as mudanças, e o grupo de conexões daqui.
#[derive(Clone)]
pub(crate) struct Casa {
    app: App,
    banco: PgPool,
}

impl FromRef<Casa> for App {
    fn from_ref(c: &Casa) -> Self {
        c.app.clone()
    }
}

impl Casa {
    async fn tx(&self) -> Resposta<Tx> {
        Ok(self.banco.begin().await?)
    }
}

/// O mesmo banco com outro papel. Poucas conexões, abertas só quando alguém do Silvea entra.
fn banco(app: &App) -> PgPool {
    PgPoolOptions::new()
        .max_connections(3)
        .min_connections(0)
        .idle_timeout(Duration::from_secs(300))
        .acquire_timeout(Duration::from_secs(2))
        .after_connect(|con, _| {
            Box::pin(async move {
                sqlx::raw_sql(
                    "set role silvea_plataforma; set statement_timeout = '5s'; set lock_timeout = '2s'; \
                     set idle_in_transaction_session_timeout = '10s'",
                )
                .execute(con)
                .await?;
                Ok(())
            })
        })
        .connect_lazy_with((*app.banco.connect_options()).clone())
}

pub fn rotas(app: &App) -> Router<App> {
    Router::new()
        .route("/plataforma/entrar", post(entrar::entrar))
        .route("/plataforma/entrar/ligar", post(fator::liga))
        .route("/plataforma/entrar/codigo", post(fator::codigo))
        .route("/plataforma/sair", post(entrar::sair))
        .route("/plataforma/eu", get(entrar::eu))
        .route("/plataforma/planos", get(cobranca::planos))
        .route("/plataforma/planos/{id}", put(cobranca::muda_plano))
        .route("/plataforma/clinicas", get(clinicas::lista).post(clinicas::cria))
        .route("/plataforma/clinicas/{id}", patch(clinicas::muda))
        .route("/plataforma/clinicas/{id}/anotar", post(clinicas::anota))
        .route("/plataforma/clinicas/{id}/recursos", get(recursos::da_casa))
        .route("/plataforma/clinicas/{id}/recursos/{modulo}", put(recursos::da))
        .route("/plataforma/recursos", get(recursos::lista))
        .route("/plataforma/recursos/{id}", get(recursos::um).put(recursos::alcanca))
        .route("/plataforma/cobranca", get(cobranca::do_mes))
        .route("/plataforma/cobranca/{clinica}/{mes}", put(cobranca::marca))
        .route("/plataforma/equipe", get(gente::equipe).post(gente::poe))
        .route("/plataforma/equipe/{id}", patch(gente::corta))
        .route("/plataforma/comunicados", get(gente::recados).post(gente::avisa))
        .route("/plataforma/comunicados/{id}/recolher", post(gente::recolhe))
        .route("/plataforma/sistema", get(sistema::sistema))
        .route("/plataforma/resumo", get(medidas::resumo))
        .route("/plataforma/medidas", get(medidas::linha))
        .route("/plataforma/rotas", get(medidas::rotas))
        .route("/plataforma/rotas/uma", get(medidas::rota))
        .route("/plataforma/saude", get(medidas::saude))
        .route("/plataforma/uso", get(uso::uso))
        .route("/plataforma/erros", get(erros::lista))
        .route("/plataforma/erros/{id}", get(erros::um).patch(erros::muda))
        .route("/plataforma/registros", get(registros::lista))
        .route("/plataforma/incidentes", get(alertas::incidentes).post(alertas::abre))
        .route("/plataforma/incidentes/{id}", patch(alertas::muda))
        .route("/plataforma/incidentes/{id}/notas", post(alertas::anota))
        .route("/plataforma/regras/{id}", patch(alertas::muda_regra))
        .route("/plataforma/canais", get(canais::lista).post(canais::cria))
        .route("/plataforma/canais/{id}", patch(canais::muda).delete(canais::tira))
        .route("/plataforma/canais/{id}/provar", post(canais::prova))
        .route("/plataforma/historico", get(auditoria::lista))
        .route("/plataforma/historico/conferir", get(auditoria::confere))
        .route("/plataforma/exportar", post(auditoria::exporta))
        .route("/plataforma/seguranca", get(seguranca::seguranca))
        .route("/plataforma/sessoes/outras", delete(seguranca::encerra_outras))
        .route("/plataforma/sessoes/{id}", delete(seguranca::encerra))
        .route("/plataforma/chaves", get(chaves::lista).post(chaves::cria))
        .route("/plataforma/chaves/{id}", delete(chaves::corta))
        .route("/plataforma/leitura", get(chaves::eu))
        .route("/plataforma/leitura/metricas", get(chaves::metricas))
        .route("/plataforma/leitura/auditoria", get(chaves::auditoria))
        .route("/plataforma/leitura/erros", get(chaves::erros))
        .route("/plataforma/leitura/clinicas", get(chaves::clinicas))
        .route("/plataforma/tropeco", post(tropecos::do_painel))
        .with_state(Casa { app: app.clone(), banco: banco(app) })
}

/// Fica no endereço da clínica: a tela dela conta que quebrou.
pub fn rota_do_tropeco() -> Router<App> {
    Router::new().route("/tropeco", post(tropecos::da_clinica))
}

/// Fora da API e sem sessão: a página que diz se está tudo bem.
pub fn rota_publica(app: &App) -> Router<App> {
    let p = situacao::Pagina { casa: Casa { app: app.clone(), banco: banco(app) }, pronta: Arc::default() };
    Router::new().route("/situacao", get(situacao::pagina)).with_state(p)
}

/// Vai em volta de toda a API. No endereço `painel` só existe a plataforma; nos outros, ela não existe.
pub async fn separa(State(app): State<App>, p: Request, segue: Next) -> Response {
    let daqui = p.uri().path().starts_with("/plataforma/");
    if app.no_painel(p.headers()) == daqui { segue.run(p).await } else { Erro::NaoEncontrado.into_response() }
}
