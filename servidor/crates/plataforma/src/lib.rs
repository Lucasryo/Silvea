//! O lado do Silvea: quem cria e cuida das clínicas. Vive só em `painel.<base>`, com outra sessão e outro papel no
//! banco, que não enxerga paciente, prontuário nem agenda.

mod clinicas;
mod cobranca;
mod entrar;
mod fator;
mod gente;
mod quem;
mod recursos;
mod sistema;

pub use sistema::{bate_ja, bate_sempre};

use std::time::Duration;

use axum::{
    Router,
    extract::{FromRef, Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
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
        .route("/plataforma/historico", get(clinicas::historico))
        .with_state(Casa { app: app.clone(), banco: banco(app) })
}

/// Vai em volta de toda a API. No endereço `painel` só existe a plataforma; nos outros, ela não existe.
pub async fn separa(State(app): State<App>, p: Request, segue: Next) -> Response {
    let daqui = p.uri().path().starts_with("/plataforma/");
    if app.no_painel(p.headers()) == daqui { segue.run(p).await } else { Erro::NaoEncontrado.into_response() }
}
