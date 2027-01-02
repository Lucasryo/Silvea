//! O lado do Silvea: quem cria e cuida das clínicas. Vive só em `painel.<base>`, com outra sessão e outro papel no
//! banco, que não enxerga paciente, prontuário nem agenda.

mod abertura;
mod afazeres;
mod ajuda;
mod alertas;
mod areas;
mod assinatura;
mod auditoria;
mod avisos;
mod banners;
mod canais;
mod cartas;
mod chamados;
mod chaves;
mod chegada;
mod clinicas;
mod cobranca;
mod conselhos;
mod convites;
mod correio;
mod dados;
mod dev;
mod entrar;
mod erros;
mod estrutura;
mod fator;
mod financeiro;
mod gente;
mod ligacoes;
mod limites;
mod medidas;
mod nuvem;
mod pecas;
mod prazos;
mod provedores;
mod quem;
mod recursos;
mod registros;
mod saude;
mod seguranca;
mod senhas;
mod sistema;
mod situacao;
mod termos;
mod tropecos;
mod uso;
mod venda;
mod vitrine;

pub use assinatura::trabalha::cobra_ja;
pub use correio::manda_ja;
pub use sistema::{bate_ja, bate_sempre, confere_ja, feriados_ja, limpa_ja};

use std::{sync::Arc, time::Duration};

use axum::{
    Extension, Router,
    extract::{DefaultBodyLimit, FromRef, Request, State},
    http::Method,
    middleware::{Next, from_fn_with_state},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
};
use nucleo::{App, Erro, Resposta, banco::Tx};
use sqlx::{PgPool, postgres::PgPoolOptions};

use pecas::{Prontas, Tela};
use serde_json::Value;

pub use dados::Dados;
pub use vitrine::{DoSite, Plano as PlanoNoSite, Vitrine};

pub use entrar::HORAS;
pub use quem::COOKIE;

/// O `App` das clínicas, para saber o endereço e avisar as mudanças, e o grupo de conexões daqui.
#[derive(Clone)]
pub(crate) struct Casa {
    app: App,
    banco: PgPool,
    prontas: Prontas,
}

impl FromRef<Casa> for App {
    fn from_ref(c: &Casa) -> Self {
        c.app.clone()
    }
}

impl Casa {
    fn nova(app: &App) -> Self {
        Self { app: app.clone(), banco: banco(app), prontas: Prontas::default() }
    }
    /// Uma resposta cara, guardada por alguns segundos. Em máquina de quem desenvolve sai sempre a de agora.
    async fn guarda(
        &self,
        t: Tela,
        vale_s: u64,
        faz: impl Future<Output = Resposta<Value>>,
    ) -> Resposta<Value> {
        let vale = if self.app.config.cookie_seguro { vale_s } else { 0 };
        self.prontas.da(t, Duration::from_secs(vale), faz).await
    }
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

/// Quem muda alguma coisa vê a mudança na tela seguinte, mesmo nas respostas guardadas, e na próxima visita ao site.
async fn renova(State(casa): State<Casa>, p: Request, segue: Next) -> Response {
    let muda = p.method() != Method::GET;
    let r = segue.run(p).await;
    if muda && r.status().is_success() {
        casa.prontas.esquece();
        casa.app.mexeu_no_painel();
    }
    r
}

pub fn rotas(app: &App) -> Router<App> {
    let casa = Casa::nova(app);
    Router::new()
        .route("/plataforma/entrar", post(entrar::entrar))
        .route("/plataforma/entrar/ligar", post(fator::liga))
        .route("/plataforma/entrar/codigo", post(fator::codigo))
        .route("/plataforma/sair", post(entrar::sair))
        .route("/plataforma/eu", get(entrar::eu))
        .route("/plataforma/planos", get(cobranca::planos))
        .route("/plataforma/planos/{id}", put(cobranca::muda_plano))
        .route("/plataforma/site/planos", put(cobranca::poe_no_site))
        .route("/plataforma/clinicas", get(clinicas::lista).post(clinicas::cria))
        .route("/plataforma/clinicas/{id}", patch(clinicas::muda))
        .route("/plataforma/areas", get(areas::lista))
        .route("/plataforma/clinicas/{id}/areas", put(areas::muda))
        .route("/plataforma/clinicas/{id}/anotar", post(clinicas::anota))
        .route("/plataforma/clinicas/{id}/recursos", get(recursos::da_casa))
        .route("/plataforma/clinicas/{id}/recursos/{modulo}", put(recursos::da))
        .route(
            "/plataforma/clinicas/{id}/desconto",
            post(financeiro::da_desconto).delete(financeiro::tira_desconto),
        )
        .route("/plataforma/clinicas/{id}/limites", get(limites::da_clinica).put(limites::muda_da_clinica))
        .route("/plataforma/planos/{id}/limites", get(limites::do_plano).put(limites::muda_do_plano))
        .route("/plataforma/limites/perto", get(limites::perto))
        .route("/plataforma/financeiro", get(financeiro::financeiro))
        .route("/plataforma/financeiro/movimentos", get(financeiro::movimentos))
        .route("/plataforma/gastos", get(financeiro::gastos).post(financeiro::poe_gasto))
        .route("/plataforma/gastos/{id}", patch(financeiro::muda_gasto).delete(financeiro::tira_gasto))
        .route("/plataforma/abertura", get(convites::tudo))
        .route("/plataforma/abertura/interesses", get(convites::interesses))
        .route("/plataforma/abertura/interesses/{id}", delete(convites::esquece_interesse))
        .route("/plataforma/abertura/porta", put(convites::muda_porta))
        .route("/plataforma/abertura/convites", post(convites::cria))
        .route("/plataforma/abertura/convites/{id}", delete(convites::corta))
        .route("/plataforma/abertura/pedidos/{id}/aprovar", post(convites::aprova))
        .route("/plataforma/abertura/pedidos/{id}/recusar", post(convites::recusa))
        .route("/plataforma/clinicas/{id}/teste", post(prazos::muda))
        .route("/plataforma/implantacao", get(chegada::implantacao))
        .route("/plataforma/implantacao/{clinica}", patch(chegada::muda))
        .route("/plataforma/chamados", get(chamados::lista))
        .route("/plataforma/chamados/{id}", get(chamados::um).patch(chamados::muda))
        .route("/plataforma/chamados/{id}/mensagens", post(chamados::responde))
        .route("/plataforma/saude-das-clinicas", get(saude::saude))
        .route("/plataforma/tarefas-da-equipe", get(afazeres::lista).post(afazeres::poe))
        .route("/plataforma/tarefas-da-equipe/{id}", patch(afazeres::muda).delete(afazeres::tira))
        .route("/plataforma/provedores/cobranca", get(assinatura::conta::ve).put(assinatura::conta::muda))
        .route("/plataforma/provedores/cobranca/provar", post(assinatura::conta::prova))
        .route("/plataforma/provedores/nuvem", get(nuvem::ve))
        .route("/plataforma/provedores/nuvem/{id}", put(nuvem::muda))
        .route("/plataforma/provedores/nuvem/{id}/provar", post(nuvem::prova))
        .route("/plataforma/assinaturas", get(assinatura::painel::lista))
        .route("/plataforma/clinicas/{id}/assinatura", post(assinatura::painel::mexe))
        .route("/plataforma/clinicas/{id}/email", put(assinatura::email::troca))
        .route("/plataforma/notas", get(assinatura::nota::do_mes))
        .route("/plataforma/notas/{clinica}/{mes}", put(assinatura::nota::escreve))
        .route("/plataforma/venda", get(venda::ve))
        .route("/plataforma/cupons", get(assinatura::cupons::lista).post(assinatura::cupons::cria))
        .route("/plataforma/cupons/{id}", put(assinatura::cupons::muda))
        .route("/plataforma/dados", get(dados::mostra).put(dados::muda))
        .route("/plataforma/banners", get(banners::lista))
        .route("/plataforma/banners/{lugar}", put(banners::muda))
        .route("/plataforma/provedores/{id}", get(provedores::um).put(provedores::muda))
        .route("/plataforma/provedores/{id}/provar", post(correio::prova))
        .route("/plataforma/ligacoes", get(ligacoes::lista))
        .route("/plataforma/ligacoes/{id}/parar", post(ligacoes::para))
        .route("/plataforma/ligacoes/{id}/voltar", post(ligacoes::volta))
        .route("/plataforma/dev", get(dev::dev))
        .route("/plataforma/dev/entregas", get(ligacoes::entregas))
        .route("/plataforma/estrutura", get(estrutura::estrutura))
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
        .route("/plataforma/senhas-divididas", get(senhas::lista))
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
        .route("/plataforma/registros-de-conselho", get(conselhos::lista))
        .route("/plataforma/registros-de-conselho/{clinica}/{id}", post(conselhos::confere))
        .route("/plataforma/esperas", get(conselhos::esperas))
        .route("/plataforma/esperas/{clinica}/{id}/cancelar", post(conselhos::cancela_espera))
        .route("/plataforma/chaves", get(chaves::lista).post(chaves::cria))
        .route("/plataforma/chaves/{id}", delete(chaves::corta))
        .route("/plataforma/leitura", get(chaves::eu))
        .route("/plataforma/leitura/metricas", get(chaves::metricas))
        .route("/plataforma/leitura/auditoria", get(chaves::auditoria))
        .route("/plataforma/leitura/erros", get(chaves::erros))
        .route("/plataforma/leitura/clinicas", get(chaves::clinicas))
        .route("/plataforma/tropeco", post(tropecos::do_painel))
        .layer(from_fn_with_state(casa.clone(), renova))
        .with_state(casa)
}

/// O que responde em `abrir.<base>`, sem sessão. Grupo de conexões próprio: gente de fora não ocupa o do painel.
pub fn rotas_da_abertura(app: &App) -> Router<App> {
    Router::new()
        .route("/abertura/comeco", post(abertura::comeco))
        .route("/abertura/termos", get(abertura::le_termos))
        .route("/abertura/passo", post(abertura::passo))
        .route("/abertura/endereco", post(abertura::endereco))
        .route("/abertura/cupom", post(abertura::cupom))
        .route("/abertura/criar", post(abertura::criar))
        .route("/abertura/pedido", post(abertura::pede))
        .route("/abertura/achar", post(abertura::achar))
        .with_state(Casa::nova(app))
}

/// Os preços e os anúncios que o site mostra, e o e-mail de quem espera a vez da profissão dele. Em qualquer endereço.
pub fn rota_da_oferta(v: Vitrine) -> Router<App> {
    Router::new()
        .route("/oferta", get(vitrine::oferta))
        .route("/interesse", post(abertura::interesse))
        .with_state(v)
}

/// O que fica no endereço da clínica: a tela dela conta que quebrou, e a equipe dela pede ajuda.
pub fn rota_do_tropeco() -> Router<App> {
    Router::new()
        .route("/tropeco", post(tropecos::da_clinica))
        .route("/ajuda", get(ajuda::lista).post(ajuda::abre))
        .route("/ajuda/{id}", get(ajuda::um))
        .route("/ajuda/{id}/mensagens", post(ajuda::escreve))
        .route("/ajuda/{id}/resolvido", post(ajuda::resolve))
}

/// A assinatura vista por dentro da clínica, com a sessão dela. Quem lê e escreve é o papel da Silvea, sempre com o
/// número da clínica da sessão, e num grupo de conexões só.
pub fn rotas_da_assinatura(app: &App) -> Router<App> {
    Router::new()
        .route("/assinatura", get(assinatura::rotas::le))
        .route("/assinatura/pagar", post(assinatura::rotas::paga))
        .route("/assinatura/nota", put(assinatura::nota::guarda))
        .route("/assinatura/email", put(assinatura::email::corrige))
        .route("/assinatura/conferir", post(assinatura::rotas::confere))
        .route("/assinatura/portal", post(assinatura::rotas::portal))
        .route("/assinatura/mudar", post(assinatura::mudanca::muda).delete(assinatura::mudanca::desiste))
        .route("/assinatura/mudar/conta", post(assinatura::mudanca::ve_a_conta))
        .route("/termos", get(termos::novos))
        .route("/termos/aceitar", post(termos::aceita))
        .route("/assinatura/cupom", post(assinatura::rotas::poe_cupom).delete(assinatura::rotas::tira_cupom))
        .layer(Extension(Casa::nova(app)))
}

/// Fora da API e sem sessão: a página que diz se está tudo bem, e o aviso de quem cobra, que só vale em `abrir`.
pub fn rota_publica(app: &App) -> Router<App> {
    let casa = Casa::nova(app);
    let aviso = Router::new()
        .route("/chega/cobranca/stripe", post(assinatura::chega::chega))
        .layer(DefaultBodyLimit::max(assinatura::chega::CORPO))
        .with_state(casa.clone());
    let p = situacao::Pagina { casa, pronta: Arc::default() };
    Router::new().route("/situacao", get(situacao::pagina)).with_state(p).merge(aviso)
}

/// Vai em volta de toda a API. No endereço `painel` só existe a plataforma, em `abrir` só a abertura, e nos outros
/// nenhuma das duas existe.
pub async fn separa(State(app): State<App>, p: Request, segue: Next) -> Response {
    let da_plataforma = p.uri().path().starts_with("/plataforma/");
    let da_abertura = p.uri().path().starts_with("/abertura/");
    // Quem espera a profissão dele deixa o e-mail no site e também na abertura.
    let dos_dois = p.uri().path() == "/interesse" && !app.no_painel(p.headers());
    if dos_dois || app.no_painel(p.headers()) == da_plataforma && app.na_abertura(p.headers()) == da_abertura
    {
        segue.run(p).await
    } else {
        Erro::NaoEncontrado.into_response()
    }
}
