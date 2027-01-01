//! A API aberta: outros programas falando com a clínica, com uma chave no lugar da pessoa. Uma tabela só diz caminho,
//! alcance, o que entra e o que sai; dela nascem as rotas, a conferência e o `openapi.json`.
//!
//! Dado clínico não sai: nenhuma consulta daqui lê prontuário, alergia, motivo, observação ou texto de opinião.

mod agenda;
pub(crate) mod campos;
mod outros;
pub(crate) mod pacientes;

use std::{
    pin::Pin,
    sync::{Arc, OnceLock},
};

use axum::{
    Json, Router,
    body::{Body, to_bytes},
    extract::{FromRequestParts as _, Path, Query, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method, Request, StatusCode, header, request::Parts},
    response::{IntoResponse as _, Response},
    routing::{MethodFilter, get, on},
};
use nucleo::{
    App, Erro, Resposta,
    banco::Tx,
    clinica::{Clinica, DoEndereco},
    diario::minuto_de_agora,
    novo_id,
    sessao::resume,
};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    chaves::PREFIXO,
    comum::{Hora, MODULO, ligado, recusa},
};
use campos::{Campo, Tipo, confere, objeto, parametro, pode, precisa};

/// Quantos pedidos cada chave faz por minuto.
const POR_MINUTO: u16 = 60;
const CORPO: usize = 64 * 1024;
const RESTAM: HeaderName = HeaderName::from_static("x-restam-hoje");
const REPETIDO: HeaderName = HeaderName::from_static("idempotency-replayed");

/// Horário livre, como quem sabe de agenda responde. As áreas não se conhecem: o programa entrega esta função.
#[derive(Debug, Clone, Copy)]
pub struct Procura {
    pub tipo_id: Uuid,
    pub profissional_id: Option<Uuid>,
    pub de: time::Date,
    pub dias: i32,
    pub maximo: usize,
}
#[derive(Debug, Clone, Copy)]
pub struct Livre {
    pub profissional_id: Uuid,
    pub sala_id: Option<Uuid>,
    pub inicio: OffsetDateTime,
    pub fim: OffsetDateTime,
}
pub type Futuro<'a, T> = Pin<Box<dyn Future<Output = Resposta<T>> + Send + 'a>>;
/// Só o que o paciente pode marcar sozinho, nos mesmos prazos do link.
pub type Vagas = for<'a> fn(&'a mut Tx, &'a str, Procura) -> Futuro<'a, Vec<Livre>>;

#[derive(Clone)]
pub struct Chave {
    pub id: Uuid,
    pub nome: String,
    pub criada_por: Uuid,
    pub alcance: Vec<String>,
    pub expira_em: OffsetDateTime,
    pub restam: Option<i32>,
    /// Só chave de IA tem: `le`, `pede` ou `faz`.
    pub modo: Option<String>,
}
impl Chave {
    pub fn pode(&self, a: &str) -> bool {
        self.alcance.iter().any(|x| x == a)
    }
    /// Quem foi, para o histórico.
    pub fn quem(&self) -> Value {
        json!({ "id": self.id, "nome": self.nome })
    }
}

pub struct Ped {
    pub app: App,
    pub clinica: Arc<Clinica>,
    pub chave: Chave,
    pub id: Option<Uuid>,
    pub busca: Map<String, Value>,
    pub corpo: Map<String, Value>,
    pub vagas: Vagas,
}
impl Ped {
    pub fn id(&self) -> Resposta<Uuid> {
        self.id.ok_or(Erro::NaoEncontrado)
    }
    /// Já foi conferido contra a tabela: não caber aqui é tabela e código discordando.
    pub fn le<T: DeserializeOwned>(m: &Map<String, Value>) -> Resposta<T> {
        serde_json::from_value(Value::Object(m.clone()))
            .map_err(|e| Erro::Interno(format!("campo da rota: {e}")))
    }
}

type Faz = for<'a> fn(&'a Ped, &'a mut Tx) -> Futuro<'a, (StatusCode, Value)>;

pub(crate) struct Rota {
    pub metodo: Method,
    pub caminho: &'static str,
    /// Nenhum é para qualquer chave que valha.
    pub alcance: Option<&'static str>,
    /// O que aconteceu, no registro da tela.
    pub nome: &'static str,
    pub texto: &'static str,
    pub busca: &'static [Campo],
    pub corpo: &'static [Campo],
    pub sai: &'static [Campo],
    /// Vem em `{itens, cursor}`.
    pub lista: bool,
    pub faz: Faz,
}
impl Rota {
    pub fn grava(&self) -> bool {
        self.metodo != Method::GET
    }
}

const DE: Campo = precisa("de", Tipo::Dia, "O primeiro dia.");
const ATE: Campo = precisa("ate", Tipo::Dia, "O último dia, contado junto. Até 31 dias.");
const CURSOR: Campo = pode("cursor", Tipo::Id, "O `cursor` da resposta anterior, para a página seguinte.");
const SITUACOES: Tipo =
    Tipo::Um(&["marcado", "confirmado", "chegou", "atendimento", "finalizado", "faltou", "cancelado"]);

const HORARIO: &[Campo] = &[
    precisa("id", Tipo::Id, "O id do horário."),
    pode("comeca_em", Tipo::Hora, "Quando começa."),
    pode("termina_em", Tipo::Hora, "Quando termina."),
    pode("situacao", SITUACOES, "Em que ponto está."),
    pode("profissional_id", Tipo::Id, "Quem atende."),
    pode("tipo_id", Tipo::Id, "O tipo de atendimento."),
    pode(
        "paciente",
        Tipo::Objeto(&[
            precisa("id", Tipo::Id, "O id do paciente."),
            pode("nome", Tipo::Texto(160), "Como é chamado. Só com a chave que também lê pacientes."),
            pode("telefone", Tipo::Texto(30), "Só com a chave que também lê pacientes."),
        ]),
        "De quem é.",
    ),
    pode("versao", Tipo::Inteiro, "Sobe a cada mudança."),
    pode(
        "tirado",
        Tipo::SimNao,
        "Só em `mudou_desde`: o horário deixou de existir, porque quem marcou desfez.",
    ),
];
const QUEM_VEM: &[Campo] = &[
    pode("id", Tipo::Id, "Quem já tem cadastro."),
    pode("nome", Tipo::Texto(160), "Para quem não tem: precisa vir junto do telefone."),
    pode("telefone", Tipo::Texto(30), "Com DDD."),
    pode("nascimento", Tipo::Dia, "O dia em que nasceu."),
    pode("cpf", Tipo::Texto(20), "Com ou sem pontos."),
    pode("email", Tipo::Texto(160), "O e-mail."),
];
const FICHA: &[Campo] = &[
    pode("id", Tipo::Id, "O id que você escolher, para repetir sem criar dois."),
    precisa("nome", Tipo::Texto(160), "O nome inteiro."),
    pode("nome_social", Tipo::Texto(160), "Como a pessoa quer ser chamada."),
    pode("nascimento", Tipo::Dia, "O dia em que nasceu."),
    pode("cpf", Tipo::Texto(20), "Com ou sem pontos."),
    pode("telefone", Tipo::Texto(30), "Com DDD."),
    pode("email", Tipo::Texto(160), "O e-mail."),
    pode("convenio", Tipo::Texto(80), "O nome do convênio."),
    pode("convenio_validade", Tipo::Dia, "Até quando a carteirinha vale."),
];
const MUDA_FICHA: &[Campo] = &[
    precisa("versao", Tipo::Inteiro, "A que você leu. Se alguém mudou antes, volta 409 `versao_antiga`."),
    pode("nome", Tipo::Texto(160), "O nome inteiro."),
    pode("nome_social", Tipo::Texto(160), "Nulo apaga."),
    pode("nascimento", Tipo::Dia, "Nulo apaga."),
    pode("cpf", Tipo::Texto(20), "Nulo apaga."),
    pode("telefone", Tipo::Texto(30), "Nulo apaga."),
    pode("email", Tipo::Texto(160), "Nulo apaga."),
    pode("convenio", Tipo::Texto(80), "Nulo apaga."),
    pode("convenio_validade", Tipo::Dia, "Nulo apaga."),
];
const PACIENTE: &[Campo] = &[
    precisa("id", Tipo::Id, "O id do paciente."),
    precisa("versao", Tipo::Inteiro, "Sobe a cada mudança."),
    pode("nome", Tipo::Texto(160), "O nome inteiro. Este e os de baixo só com a chave que lê pacientes."),
    pode("nome_social", Tipo::Texto(160), "Como a pessoa quer ser chamada."),
    pode("nascimento", Tipo::Dia, "O dia em que nasceu."),
    pode("cpf", Tipo::Texto(11), "Só números."),
    pode("telefone", Tipo::Texto(30), "Como está na ficha."),
    pode("email", Tipo::Texto(160), "O e-mail."),
    pode("convenio", Tipo::Texto(80), "O nome do convênio."),
    pode("convenio_validade", Tipo::Dia, "Até quando a carteirinha vale."),
];

pub(crate) const ROTAS: &[Rota] = &[
    Rota {
        metodo: Method::GET,
        caminho: "/aberta",
        alcance: None,
        nome: "Consulta à clínica",
        texto: "Quem é a clínica e o que esta chave pode.",
        busca: &[],
        corpo: &[],
        sai: &[
            precisa("clinica", Tipo::Texto(120), "O nome da clínica."),
            precisa("fuso", Tipo::Texto(60), "O fuso dela, como America/Sao_Paulo."),
            precisa("agora", Tipo::Hora, "O dia e a hora no relógio da clínica."),
            precisa("chave", Tipo::Texto(60), "O nome desta chave."),
            precisa("alcance", Tipo::Textos, "O que ela pode."),
            precisa("expira_em", Tipo::Hora, "Até quando vale."),
        ],
        lista: false,
        faz: |p, tx| Box::pin(outros::inicio(p, tx)),
    },
    Rota {
        metodo: Method::GET,
        caminho: "/aberta/agenda",
        alcance: Some("agenda.ler"),
        nome: "Leitura da agenda",
        texto: "Os horários de um período, ou os que mudaram desde uma hora. Mande `de` e `ate`, ou só `mudou_desde`.",
        busca: &[
            pode("de", Tipo::Dia, "O primeiro dia."),
            pode("ate", Tipo::Dia, "O último dia, contado junto. Até 31 dias."),
            pode("profissional_id", Tipo::Id, "Só a agenda desta pessoa."),
            pode("mudou_desde", Tipo::Hora, "Os que mudaram desde então, no máximo 7 dias atrás."),
            CURSOR,
        ],
        corpo: &[],
        sai: HORARIO,
        lista: true,
        faz: |p, tx| Box::pin(agenda::lista(p, tx)),
    },
    Rota {
        metodo: Method::POST,
        caminho: "/aberta/agenda",
        alcance: Some("agenda.marcar"),
        nome: "Horário marcado",
        texto: "Marca num horário livre, dos que `/aberta/horarios` devolve. Quem não tem cadastro ganha um.",
        busca: &[],
        corpo: &[
            precisa("paciente", Tipo::Objeto(QUEM_VEM), "Quem vem: só o `id`, ou nome e telefone."),
            precisa("tipo_id", Tipo::Id, "O tipo de atendimento."),
            precisa("profissional_id", Tipo::Id, "Quem atende."),
            precisa("comeca_em", Tipo::Hora, "O começo, igual ao que veio em `/aberta/horarios`."),
        ],
        sai: HORARIO,
        lista: false,
        faz: |p, tx| Box::pin(agenda::marca(p, tx)),
    },
    Rota {
        metodo: Method::POST,
        caminho: "/aberta/agenda/{id}/confirmar",
        alcance: Some("agenda.marcar"),
        nome: "Horário confirmado",
        texto: "A pessoa disse que vem. Repetir não muda nada.",
        busca: &[],
        corpo: &[],
        sai: HORARIO,
        lista: false,
        faz: |p, tx| Box::pin(agenda::confirma(p, tx)),
    },
    Rota {
        metodo: Method::POST,
        caminho: "/aberta/agenda/{id}/desmarcar",
        alcance: Some("agenda.marcar"),
        nome: "Horário desmarcado",
        texto: "Desmarca um horário que ainda não começou.",
        busca: &[],
        corpo: &[precisa("motivo", Tipo::Texto(200), "Fica na agenda, para a equipe.")],
        sai: HORARIO,
        lista: false,
        faz: |p, tx| Box::pin(agenda::desmarca(p, tx)),
    },
    Rota {
        metodo: Method::GET,
        caminho: "/aberta/horarios",
        alcance: Some("agenda.ler"),
        nome: "Leitura dos horários livres",
        texto: "Os horários livres que o paciente pode marcar sozinho: de daqui a 2 horas até 60 dias, no máximo 300.",
        busca: &[
            precisa("tipo_id", Tipo::Id, "O tipo de atendimento."),
            pode("profissional_id", Tipo::Id, "Só com esta pessoa."),
            DE,
            ATE,
        ],
        corpo: &[],
        sai: &[
            precisa("profissional_id", Tipo::Id, "Quem atende."),
            precisa("comeca_em", Tipo::Hora, "Quando começa."),
            precisa("termina_em", Tipo::Hora, "Quando termina."),
        ],
        lista: true,
        faz: |p, tx| Box::pin(agenda::livres(p, tx)),
    },
    Rota {
        metodo: Method::GET,
        caminho: "/aberta/profissionais",
        alcance: Some("agenda.ler"),
        nome: "Leitura dos profissionais",
        texto: "Quem atende.",
        busca: &[],
        corpo: &[],
        sai: &[
            precisa("id", Tipo::Id, "O id."),
            precisa("nome", Tipo::Texto(120), "O nome."),
            pode("conselho", Tipo::Texto(60), "O registro no conselho."),
            precisa("tipos", Tipo::Textos, "Os ids dos tipos que faz."),
        ],
        lista: true,
        faz: |p, tx| Box::pin(outros::profissionais(p, tx)),
    },
    Rota {
        metodo: Method::GET,
        caminho: "/aberta/tipos",
        alcance: Some("agenda.ler"),
        nome: "Leitura dos tipos",
        texto: "Os tipos de atendimento.",
        busca: &[],
        corpo: &[],
        sai: &[
            precisa("id", Tipo::Id, "O id."),
            precisa("nome", Tipo::Texto(80), "O nome."),
            precisa("duracao_min", Tipo::Inteiro, "Quantos minutos leva."),
            precisa("marca_por_fora", Tipo::SimNao, "Se dá para marcar por aqui."),
        ],
        lista: true,
        faz: |p, tx| Box::pin(outros::tipos(p, tx)),
    },
    Rota {
        metodo: Method::GET,
        caminho: "/aberta/pacientes",
        alcance: Some("pacientes.ler"),
        nome: "Leitura de pacientes",
        texto: "O cadastro, nunca o prontuário. Mande um destes: `telefone`, `cpf` ou `mudou_desde`.",
        busca: &[
            pode("telefone", Tipo::Texto(30), "Com DDD, escrito de qualquer jeito."),
            pode("cpf", Tipo::Texto(20), "Com ou sem pontos."),
            pode("mudou_desde", Tipo::Hora, "Os cadastros que mudaram desde então, no máximo 7 dias atrás."),
            CURSOR,
        ],
        corpo: &[],
        sai: PACIENTE,
        lista: true,
        faz: |p, tx| Box::pin(pacientes::lista(p, tx)),
    },
    Rota {
        metodo: Method::GET,
        caminho: "/aberta/pacientes/{id}",
        alcance: Some("pacientes.ler"),
        nome: "Leitura de um paciente",
        texto: "O cadastro de uma pessoa. Se duas fichas viraram uma, vem a que ficou.",
        busca: &[],
        corpo: &[],
        sai: PACIENTE,
        lista: false,
        faz: |p, tx| Box::pin(pacientes::um(p, tx)),
    },
    Rota {
        metodo: Method::POST,
        caminho: "/aberta/pacientes",
        alcance: Some("pacientes.gravar"),
        nome: "Paciente criado",
        texto: "Cria o cadastro. 409 `cpf_repetido` se a pessoa já tem um.",
        busca: &[],
        corpo: FICHA,
        sai: PACIENTE,
        lista: false,
        faz: |p, tx| Box::pin(pacientes::cria(p, tx)),
    },
    Rota {
        metodo: Method::PATCH,
        caminho: "/aberta/pacientes/{id}",
        alcance: Some("pacientes.gravar"),
        nome: "Paciente mudado",
        texto: "Muda só o que veio.",
        busca: &[],
        corpo: MUDA_FICHA,
        sai: PACIENTE,
        lista: false,
        faz: |p, tx| Box::pin(pacientes::muda(p, tx)),
    },
    Rota {
        metodo: Method::POST,
        caminho: "/aberta/contatos",
        alcance: Some("contatos.gravar"),
        nome: "Contato novo",
        texto: "Alguém interessado, do site ou de um anúncio. Cai na lista de novos contatos.",
        busca: &[],
        corpo: &[
            pode("id", Tipo::Id, "O id que você escolher, para repetir sem criar dois."),
            precisa("nome", Tipo::Texto(160), "O nome."),
            pode("telefone", Tipo::Texto(30), "Com DDD. Este ou o e-mail."),
            pode("email", Tipo::Texto(160), "Este ou o telefone."),
            precisa("origem", Tipo::Texto(60), "De onde veio, como Site ou Instagram."),
            pode("mensagem", Tipo::Texto(1000), "O que a pessoa escreveu. Só a equipe lê."),
        ],
        sai: &[precisa("id", Tipo::Id, "O id do contato.")],
        lista: false,
        faz: |p, tx| Box::pin(outros::contato(p, tx)),
    },
    Rota {
        metodo: Method::GET,
        caminho: "/aberta/recebimentos",
        alcance: Some("dinheiro.ler"),
        nome: "Leitura dos recebimentos",
        texto: "O que entrou e o que foi devolvido, por dia. O valor é em centavos.",
        busca: &[DE, ATE, CURSOR],
        corpo: &[],
        sai: &[
            precisa("id", Tipo::Id, "O id do lançamento."),
            precisa("dia", Tipo::Dia, "O dia em que entrou."),
            precisa("tipo", Tipo::Um(&["recebido", "devolvido"]), "O que foi."),
            precisa("valor", Tipo::Inteiro, "Em centavos, sempre positivo."),
            pode("forma", Tipo::Texto(40), "Pix, dinheiro, cartão."),
            pode("paciente_id", Tipo::Id, "De quem."),
            pode("horario_id", Tipo::Id, "De qual horário."),
            pode("devolve", Tipo::Id, "Na devolução, o lançamento que ela devolve."),
        ],
        lista: true,
        faz: |p, tx| Box::pin(outros::recebimentos(p, tx)),
    },
    Rota {
        metodo: Method::GET,
        caminho: "/aberta/opinioes",
        alcance: Some("opinioes.ler"),
        nome: "Leitura das opiniões",
        texto: "As notas de 0 a 10. O texto que a pessoa escreveu não sai: pode falar da saúde dela.",
        busca: &[DE, ATE, CURSOR],
        corpo: &[],
        sai: &[
            precisa("id", Tipo::Id, "O id da opinião."),
            precisa("quando", Tipo::Hora, "Quando respondeu."),
            precisa("nota", Tipo::Inteiro, "De 0 a 10."),
            precisa("profissional_id", Tipo::Id, "Quem atendeu."),
            precisa("horario_id", Tipo::Id, "O horário."),
        ],
        lista: true,
        faz: |p, tx| Box::pin(outros::opinioes(p, tx)),
    },
];

/// As que gravam, para quem confere se toda escrita diz como volta.
#[must_use]
pub fn escritas() -> Vec<(String, String)> {
    ROTAS.iter().filter(|r| r.grava()).map(|r| (r.metodo.to_string(), r.caminho.to_owned())).collect()
}

pub fn rotas(vagas: Vagas) -> Router<App> {
    let mut rotas = Router::new().route("/aberta/openapi.json", get(contrato));
    for r in ROTAS {
        let Ok(metodo) = MethodFilter::try_from(r.metodo.clone()) else { continue };
        rotas = rotas.route(
            r.caminho,
            on(metodo, move |State(app): State<App>, pedido: Request<Body>| async move {
                atende(app, vagas, r, pedido).await
            }),
        );
    }
    rotas
}

/// O mesmo de `openapi.json`, em texto: o teste confere que toda resposta cabe nele.
#[must_use]
pub fn openapi() -> &'static Value {
    static PRONTO: OnceLock<Value> = OnceLock::new();
    PRONTO.get_or_init(|| {
        let mut caminhos: Map<String, Value> = Map::new();
        for r in ROTAS {
            let sai = if r.lista {
                json!({ "type": "object", "required": ["itens", "cursor"], "properties": {
                    "itens": { "type": "array", "items": objeto(r.sai) },
                    "cursor": { "type": ["string", "null"], "description": "Nulo é o fim da lista." } } })
            } else {
                objeto(r.sai)
            };
            let certo = if r.metodo == Method::POST && !r.caminho.contains("{id}") { "201" } else { "200" };
            let mut parametros: Vec<Value> = r.busca.iter().map(|c| parametro(c, "query")).collect();
            if r.caminho.contains("{id}") {
                parametros.push(parametro(&precisa("id", Tipo::Id, "O id."), "path"));
            }
            if r.grava() {
                parametros.push(json!({ "name": "Idempotency-Key", "in": "header", "required": false,
                    "schema": { "type": "string", "maxLength": 200 },
                    "description": "Uma marca sua para o pedido. Repetir com a mesma, em até um dia, devolve a mesma resposta sem fazer de novo." }));
            }
            let mut erros = vec![("401", "Chave que não vale."), ("403", "A chave não alcança esta rota."), ("422", "O pedido veio errado."), ("429", "Passou de 60 por minuto, ou do teto do dia. Espere o que disser `retry-after`.")];
            if r.grava() {
                erros.push(("409", "A clínica já não está como o pedido supõe, como horário ocupado."));
            }
            if r.caminho.contains("{id}") {
                erros.push(("404", "Não existe nesta clínica."));
            }
            let mut respostas: Map<String, Value> = erros
                .into_iter()
                .map(|(n, t)| (n.to_owned(), json!({ "description": t, "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Erro" } } } })))
                .collect();
            respostas.insert(certo.into(), json!({ "description": "Deu certo.", "content": { "application/json": { "schema": sai } } }));
            let mut op = json!({ "summary": r.nome, "description": r.alcance.map_or_else(|| r.texto.to_owned(), |a| format!("{} Alcance: `{a}`.", r.texto)),
                "operationId": format!("{}{}", r.metodo.as_str().to_lowercase(), r.caminho.replace("/aberta", "").replace(['/', '{', '}'], "_")).trim_end_matches('_'),
                "parameters": parametros, "responses": respostas });
            if !r.corpo.is_empty() {
                op["requestBody"] = json!({ "required": true, "content": { "application/json": { "schema": objeto(r.corpo) } } });
            }
            let c = caminhos.entry(r.caminho.to_owned()).or_insert_with(|| json!({}));
            c[r.metodo.as_str().to_lowercase()] = op;
        }
        json!({
            "openapi": "3.1.0",
            "info": { "title": "Silvea, API aberta", "version": "1",
                "description": "Agenda, cadastro, contatos e recebimentos de uma clínica. Dado de prontuário nunca sai por aqui. O guia está em docs/INTEGRAR.md." },
            "servers": [{ "url": "/api/v1", "description": "No endereço da própria clínica." }],
            "security": [{ "chave": [] }],
            "paths": caminhos,
            "components": {
                "securitySchemes": { "chave": { "type": "http", "scheme": "bearer", "description": "A chave slc_ que a clínica criou em Ligações." } },
                "schemas": { "Erro": { "type": "object", "required": ["erro"], "properties": { "erro": { "type": "object", "required": ["codigo", "mensagem"], "properties": {
                    "codigo": { "type": "string", "description": "Estável: decida por ele." },
                    "mensagem": { "type": "string", "description": "Para gente ler." } } } } } },
            },
        })
    })
}

async fn contrato(_: DoEndereco) -> Json<&'static Value> {
    Json(openapi())
}

#[derive(sqlx::FromRow)]
struct Entrou {
    id: Uuid,
    nome: String,
    criada_por: Uuid,
    alcance: Vec<String>,
    expira_em: OffsetDateTime,
    restam: Option<i32>,
    passou: bool,
    parada: Option<String>,
    volta_em_s: i32,
    modo: Option<String>,
}

fn da_chave(h: &HeaderMap) -> Option<&str> {
    let v = h.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (tipo, chave) = v.split_once(' ')?;
    let chave = chave.trim();
    let serve = tipo.eq_ignore_ascii_case("bearer")
        && chave
            .strip_prefix(PREFIXO)
            .is_some_and(|r| r.len() == 64 && r.bytes().all(|b| b.is_ascii_hexdigit()));
    serve.then_some(chave)
}

async fn atende(app: App, vagas: Vagas, r: &'static Rota, pedido: Request<Body>) -> Response {
    let mut restam = None;
    let mut resposta = match passa(&app, vagas, r, pedido, &mut restam).await {
        Ok(r) => r,
        Err(e) => e.into_response(),
    };
    if let Some(n) = restam {
        let v = n.map_or(HeaderValue::from_static("sem-limite"), HeaderValue::from);
        resposta.headers_mut().insert(RESTAM, v);
    }
    resposta
}

/// Quem é, quanto ainda pode e o que alcança, nesta ordem e antes de ler o corpo.
async fn passa(
    app: &App,
    vagas: Vagas,
    r: &'static Rota,
    pedido: Request<Body>,
    restam: &mut Option<Option<i32>>,
) -> Resposta<Response> {
    let (mut partes, corpo) = pedido.into_parts();
    let DoEndereco(clinica) = DoEndereco::from_request_parts(&mut partes, app).await?;
    let nao_vale = || {
        recusa(
            401,
            "chave_invalida",
            "Esta chave não vale. Ela pode ter vencido, ter sido cortada ou ser de outra clínica.",
            None,
        )
    };
    let resumo = resume(da_chave(&partes.headers).ok_or_else(nao_vale)?);
    if !ligado(app, clinica.id, MODULO).await? {
        return Err(Erro::ModuloDesligado);
    }
    let chave = entra(app, &clinica, &resumo, restam).await?.ok_or_else(nao_vale)?;
    // Aqui ela faria na hora o que combinou pedir antes.
    if chave.modo.is_some() {
        return Err(recusa(
            403,
            "chave_de_ia",
            "Esta chave é de uma IA. Ela fala com o endereço /mcp, e não com este.",
            None,
        ));
    }
    let inicio = std::time::Instant::now();
    let feito = faz(app, vagas, r, &clinica, chave, &mut partes, corpo).await;
    if let Err(e) = &feito {
        // Não achar e chegar tarde ao horário são respostas de um dia comum, e não problema na ligação.
        let (status, texto, problema) = resumo_do_erro(e);
        let ms = i32::try_from(inicio.elapsed().as_millis()).unwrap_or(i32::MAX);
        if let Err(e) = anota_erro(app, clinica.id, r, status, &texto, problema, ms).await {
            tracing::warn!(erro = %e, "o erro da API aberta ficou sem registro");
        }
    }
    feito
}

/// Quem é e quanto ainda pode, numa ida só ao banco. `None` é chave que não vale nesta clínica.
pub(crate) async fn entra(
    app: &App,
    clinica: &Clinica,
    resumo: &[u8; 32],
    restam: &mut Option<Option<i32>>,
) -> Resposta<Option<Chave>> {
    let mut marca = [0u8; 16];
    marca.copy_from_slice(&resumo[..16]);
    if !app.freios.passa(Uuid::from_bytes(marca), minuto_de_agora(), POR_MINUTO) {
        let falta = 60 - OffsetDateTime::now_utc().unix_timestamp().rem_euclid(60);
        return Err(recusa(
            429,
            "muitas_por_minuto",
            format!("São {POR_MINUTO} pedidos por minuto. Espere {falta} segundos."),
            Some(falta),
        ));
    }
    let e: Option<Entrou> = sqlx::query_as("select * from chave_ou_passe($1, $2)")
        .bind(clinica.id)
        .bind(resumo.as_slice())
        .fetch_optional(&app.banco)
        .await?;
    let Some(e) = e else { return Ok(None) };
    if let Some(motivo) = e.parada {
        return Err(recusa(
            503,
            "ligacao_parada",
            format!("Esta ligação está parada por agora: {motivo}"),
            Some(300),
        ));
    }
    *restam = Some(e.restam);
    if e.passou {
        return Err(recusa(
            429,
            "teto_do_dia",
            "Acabaram os pedidos de hoje. A conta zera à meia-noite da clínica.",
            Some(e.volta_em_s.into()),
        ));
    }
    Ok(Some(Chave {
        id: e.id,
        nome: e.nome,
        criada_por: e.criada_por,
        alcance: e.alcance,
        expira_em: e.expira_em,
        restam: e.restam,
        modo: e.modo,
    }))
}

pub(crate) fn resumo_do_erro(e: &Erro) -> (u16, String, bool) {
    match e {
        Erro::Conflito { mensagem, .. } => (409, mensagem.clone(), false),
        Erro::VersaoAntiga => (409, "Outra pessoa mudou antes.".into(), false),
        Erro::NaoEncontrado => (404, "Não existe nesta clínica.".into(), false),
        Erro::Invalido { mensagem, .. } => (422, mensagem.clone(), true),
        Erro::Recusa { status, mensagem, .. } => (status.as_u16(), mensagem.clone(), true),
        Erro::ModuloDesligado => (403, "A clínica não usa este recurso.".into(), true),
        _ => (500, "Falhou aqui dentro.".into(), true),
    }
}

async fn anota_erro(
    app: &App,
    clinica: Uuid,
    r: &Rota,
    status: u16,
    texto: &str,
    problema: bool,
    ms: i32,
) -> Resposta<()> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    sqlx::query(
        "with c as (select chave_errou($5) where $6), n as (select count(*) from c) \
         insert into ligacoes_registro (clinica_id, id, ligacao, sentido, o_que, situacao, status, ms, erro) \
         select $1, $2, 'chaves', 'entrou', $3, 'errada', $4, $7, left($5, 200) from n",
    )
    .bind(clinica)
    .bind(novo_id())
    .bind(r.nome)
    .bind(i16::try_from(status).unwrap_or(500))
    .bind(texto)
    .bind(problema)
    .bind(ms)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

fn da_busca(campos: &[Campo], partes: &Parts) -> Resposta<Map<String, Value>> {
    let Ok(Query(q)) = Query::<Vec<(String, String)>>::try_from_uri(&partes.uri) else {
        return Err(Erro::invalido("pedido_invalido", "O endereço veio incompleto."));
    };
    let mut m = Map::new();
    for (k, v) in q {
        // No endereço o `+` do fuso vira espaço, e é o engano mais comum de quem integra.
        let v = match campos.iter().find(|c| c.nome == k).map(|c| c.tipo) {
            Some(Tipo::Hora) => v.replace(' ', "+"),
            _ => v,
        };
        m.insert(k, v.into());
    }
    confere(campos, &m)?;
    Ok(m)
}

async fn faz(
    app: &App,
    vagas: Vagas,
    r: &'static Rota,
    clinica: &Arc<Clinica>,
    chave: Chave,
    partes: &mut Parts,
    corpo: Body,
) -> Resposta<Response> {
    if let Some(a) = r.alcance.filter(|a| !chave.pode(a)) {
        return Err(recusa(
            403,
            "fora_do_alcance",
            format!("Esta chave não faz isto. Falta o alcance {a}."),
            None,
        ));
    }
    let id = if r.caminho.contains("{id}") {
        let Path(id) =
            Path::<Uuid>::from_request_parts(partes, app).await.map_err(|_| Erro::NaoEncontrado)?;
        Some(id)
    } else {
        None
    };
    let busca = da_busca(r.busca, partes)?;
    let bytes = to_bytes(corpo, CORPO)
        .await
        .map_err(|_| recusa(413, "pedido_grande", "O pedido passa de 64 KB.", None))?;
    let corpo = if bytes.is_empty() {
        Map::new()
    } else {
        serde_json::from_slice(&bytes)
            .map_err(|_| Erro::invalido("pedido_invalido", "O corpo precisa ser JSON, com chaves."))?
    };
    confere(r.corpo, &corpo)?;
    let marca = match partes.headers.get("idempotency-key") {
        Some(v) if r.grava() => {
            let v = v.to_str().ok().map(str::trim).filter(|v| (1..=200).contains(&v.len()));
            Some(
                v.ok_or_else(|| {
                    Erro::invalido("marca_invalida", "A Idempotency-Key tem de 1 a 200 letras simples.")
                })?
                .to_owned(),
            )
        }
        _ => None,
    };
    let p = Ped { app: app.clone(), clinica: clinica.clone(), chave, id, busca, corpo, vagas };
    let inicio = std::time::Instant::now();
    // Quem age é a chave, não uma pessoa: o passo fica sem autor, e o histórico diz o nome da chave.
    let mut tx = app.tx_do_paciente(clinica.id).await?;
    if let Some(m) = &marca {
        let resumo =
            resume(&format!("{} {} {}", r.metodo, partes.uri.path(), String::from_utf8_lossy(&bytes)));
        if let Some(r) = ja_fez(&mut tx, &p, m, &resumo).await? {
            return Ok(r);
        }
    }
    let (status, sai) = (r.faz)(&p, &mut tx).await?;
    if r.grava() {
        sqlx::query(
            "with i as (update ligacoes_pedidos set status = $5, resposta = $6 where chave_id = $3 and marca = $4 returning 1), n as (select count(*) from i) \
             insert into ligacoes_registro (clinica_id, id, ligacao, sentido, o_que, situacao, status, ms) \
             select $1, $2, 'chaves', 'entrou', $7, 'certa', $5, $8 from n",
        )
        .bind(clinica.id)
        .bind(novo_id())
        .bind(p.chave.id)
        .bind(marca)
        .bind(i16::try_from(status.as_u16()).unwrap_or(200))
        .bind(&sai)
        .bind(r.nome)
        .bind(i32::try_from(inicio.elapsed().as_millis()).unwrap_or(i32::MAX))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok((status, Json(sai)).into_response())
}

/// A marca entra antes de qualquer mudança e na mesma transação: dois pedidos iguais ao mesmo tempo, o segundo espera o
/// primeiro acabar e leva a resposta dele. O primeiro falhou, a marca sai junto e dá para tentar de novo.
async fn ja_fez(tx: &mut Tx, p: &Ped, marca: &str, resumo: &[u8; 32]) -> Resposta<Option<Response>> {
    let nova = sqlx::query("insert into ligacoes_pedidos (clinica_id, chave_id, marca, resumo) values ($1, $2, $3, $4) on conflict do nothing")
        .bind(p.clinica.id)
        .bind(p.chave.id)
        .bind(marca)
        .bind(resumo.as_slice())
        .execute(&mut **tx)
        .await?
        .rows_affected();
    if nova > 0 {
        return Ok(None);
    }
    let (guardado, status, resposta): (Vec<u8>, Option<i16>, Option<Value>) = sqlx::query_as(
        "select resumo, status, resposta from ligacoes_pedidos where chave_id = $1 and marca = $2",
    )
    .bind(p.chave.id)
    .bind(marca)
    .fetch_one(&mut **tx)
    .await?;
    if guardado != resumo.as_slice() {
        return Err(Erro::invalido(
            "marca_repetida",
            "Esta Idempotency-Key já foi usada em outro pedido. Use uma nova.",
        ));
    }
    let status = status.and_then(|s| StatusCode::from_u16(s.unsigned_abs()).ok()).unwrap_or(StatusCode::OK);
    let mut r = (status, Json(resposta.unwrap_or(Value::Null))).into_response();
    r.headers_mut().insert(REPETIDO, HeaderValue::from_static("true"));
    Ok(Some(r))
}

/// De `de` a `ate`, contando os dois.
fn periodo(m: &Map<String, Value>) -> Resposta<(time::Date, time::Date)> {
    let dia = |n: &str| m.get(n).and_then(Value::as_str).and_then(campos::le_dia);
    let (Some(de), Some(ate)) = (dia("de"), dia("ate")) else {
        return Err(Erro::invalido("falta_periodo", "Mande de e ate."));
    };
    if ate < de || (ate - de).whole_days() > 30 {
        return Err(Erro::invalido("periodo_longo", "O período vai de 1 a 31 dias."));
    }
    Ok((de, ate))
}

/// O menor id que um passo gravado nessa hora teria: os ids são em ordem de tempo, e o diário já anda por eles.
fn desde(h: Hora) -> Resposta<Uuid> {
    let agora = OffsetDateTime::now_utc();
    if h.0 < agora - time::Duration::days(7) || h.0 > agora + time::Duration::minutes(5) {
        return Err(Erro::invalido(
            "desde_longe",
            "Só dá para perguntar o que mudou nos últimos 7 dias. Antes disso, peça por dia.",
        ));
    }
    let ms = u128::try_from(h.0.unix_timestamp_nanos() / 1_000_000).unwrap_or(0);
    Ok(Uuid::from_u128(ms << 80))
}

/// Página de `n`: quem busca pede um a mais.
fn pagina(mut itens: Vec<Value>, n: usize) -> Value {
    let cursor = (itens.len() > n).then(|| itens[n - 1]["id"].clone());
    itens.truncate(n);
    json!({ "itens": itens, "cursor": cursor })
}

/// Cada paciente que a chave leu fica no histórico dele, com o nome dela. Uma linha por dia basta: sistema que pergunta
/// a cada minuto encheria a história da pessoa com a mesma frase.
async fn anota_leitura(p: &Ped, tx: &mut Tx, ids: &[Uuid]) -> Resposta<()> {
    if ids.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "insert into auditoria (clinica_id, id, acao, alvo, alvo_id, detalhe) \
         select $1, id_em_ordem(), 'leu_pela_ligacao', 'paciente', i, $3 from unnest($2::uuid[]) i \
         where not exists (select 1 from auditoria a where a.alvo_id = i and a.acao = 'leu_pela_ligacao' \
                             and a.detalhe #>> '{chave,id}' = $4 and a.quando > (date_trunc('day', now() at time zone $5) at time zone $5))",
    )
    .bind(p.clinica.id)
    .bind(ids)
    .bind(json!({ "chave": p.chave.quem() }))
    .bind(p.chave.id.to_string())
    .bind(&p.clinica.fuso)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_chave_vem_so_no_cabecalho_certo() {
        let com = |v: &str| {
            let mut h = HeaderMap::new();
            h.insert(header::AUTHORIZATION, v.parse().unwrap());
            da_chave(&h).map(str::to_owned)
        };
        let k = format!("slc_{}", "a1".repeat(32));
        assert_eq!(com(&format!("Bearer {k}")), Some(k.clone()));
        assert_eq!(com(&format!("bearer  {k}")), Some(k.clone()));
        for ruim in
            [k.clone(), format!("Basic {k}"), "Bearer slc_abc".into(), format!("Bearer {}", "a1".repeat(34))]
        {
            assert_eq!(com(&ruim), None, "{ruim}");
        }
    }

    #[test]
    fn o_contrato_tem_toda_rota_uma_vez() {
        let v = openapi();
        let n: usize = v["paths"].as_object().unwrap().values().map(|p| p.as_object().unwrap().len()).sum();
        assert_eq!(n, ROTAS.len());
        for r in ROTAS {
            assert!(r.nome.chars().count() <= 120);
            assert!(
                r.alcance.is_none_or(|a| crate::chaves::ALCANCES.iter().any(|x| x.0 == a)),
                "{}",
                r.caminho
            );
        }
    }

    #[test]
    fn mudou_desde_e_um_id_no_tempo() {
        let agora = OffsetDateTime::now_utc();
        let antes = desde(Hora(agora - time::Duration::seconds(2))).unwrap();
        assert!(antes < novo_id() && desde(Hora(agora + time::Duration::seconds(2))).unwrap() > novo_id());
        assert!(desde(Hora(agora - time::Duration::days(8))).is_err());
    }
}
