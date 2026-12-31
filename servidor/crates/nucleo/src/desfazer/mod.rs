//! Desfazer. O banco anota o que cada pedido mudou, linha por linha, e sabe aplicar o contrário (migração 0030).
//! Aqui fica o resto: o nome e o peso de cada ação, quem pode voltar o quê, o que vai junto e as frases.
//!
//! Área não depende de área: cada uma entrega a sua `Area`, e o programa junta todas em um `Motor`. Como a volta
//! é uma só transação sobre as linhas anotadas, um passo que mexeu em duas áreas volta inteiro ou não volta.
//!
//! A prévia não é um palpite: o banco desfaz de verdade, conta o que aconteceu, e a transação é devolvida.

mod feito;
mod frases;
mod plano;
mod rotas;

use std::{
    collections::HashMap,
    fmt::Write as _,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
};

use axum::{
    Router,
    extract::{MatchedPath, Request, State},
    http::{HeaderValue, Method},
    middleware::Next,
    response::Response,
};
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

pub use feito::{cargo, mudancas};
pub use frases::{Nomes, Tipo, brl};
pub use plano::{Barra, Linha, NoLugar, Olhar, Opcao, Plano, Recusa, UmPasso};

use crate::{App, Permissao, Resposta, Sessao, banco::Tx, novo_id};

/// O nome do cabeçalho que leva o passo recém-feito. O valor é um JSON com os caracteres especiais em `%XX`.
pub const CABECALHO: &str = "x-passo";

/// Quanto custa voltar atrás. A maior exigência do que vai junto vale para o conjunto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Peso {
    /// Um toque.
    Leve,
    /// Pede o motivo.
    Motivo,
    /// Pede PIN e motivo.
    Forte,
}

/// O que não volta por aqui, com a saída certa no mesmo lugar do botão.
#[derive(Debug, Clone, Copy)]
pub struct Nao {
    pub porque: &'static str,
    pub no_lugar: &'static str,
    /// O que a tela abre: `adendo`, `cancelar_receita`.
    pub acao: &'static str,
}

/// Uma ação do sistema, com o mesmo nome que vai ao histórico.
#[derive(Debug, Clone, Copy)]
pub struct Acao {
    pub alvo: &'static str,
    pub acao: &'static str,
    /// Como a pessoa chama o que fez: "Chegada", "Pagamento recebido".
    pub titulo: &'static str,
    pub peso: Peso,
    /// Quem não pode fazer também não pode desfazer. Basta uma destas.
    pub exige: &'static [Permissao],
    /// O que fica como está, dito antes.
    pub fica: &'static [&'static str],
    /// Passos de outras áreas sobre a mesma coisa, que a tela oferece para voltar junto.
    pub junto: &'static [&'static str],
    pub nao: Option<Nao>,
}

impl Acao {
    #[must_use]
    pub const fn nova(
        alvo: &'static str,
        acao: &'static str,
        titulo: &'static str,
        peso: Peso,
        exige: &'static [Permissao],
    ) -> Self {
        Self { alvo, acao, titulo, peso, exige, fica: &[], junto: &[], nao: None }
    }
    #[must_use]
    pub const fn fica(mut self, f: &'static [&'static str]) -> Self {
        self.fica = f;
        self
    }
    #[must_use]
    pub const fn junto(mut self, j: &'static [&'static str]) -> Self {
        self.junto = j;
        self
    }
    #[must_use]
    pub const fn nao(mut self, porque: &'static str, no_lugar: &'static str, acao: &'static str) -> Self {
        self.nao = Some(Nao { porque, no_lugar, acao });
        self
    }
    #[must_use]
    pub fn nome(&self) -> String {
        format!("{}.{}", self.alvo, self.acao)
    }
}

/// Como falar das linhas de uma tabela.
#[derive(Debug, Clone, Copy)]
pub struct Tabela {
    pub nome: &'static str,
    /// Com artigo: "o horário", "a tarefa".
    pub coisa: &'static str,
    pub colunas: &'static [(&'static str, &'static str, Tipo)],
    /// Frase própria. Sem ela, ou quando devolve nada, vale a geral, feita com `colunas`.
    pub frase: Option<fn(&Linha, &Nomes) -> Option<String>>,
    /// O que mudou, contado para a frente, quando a coluna sozinha não se explica.
    pub feito: Option<fn(&Linha, &Nomes) -> Option<String>>,
    /// Colunas que a pessoa pode trocar na volta, quando o lugar de antes está ocupado. As outras não se tocam.
    pub lugar: &'static [&'static str],
}

impl Tabela {
    #[must_use]
    pub const fn nova(
        nome: &'static str,
        coisa: &'static str,
        colunas: &'static [(&'static str, &'static str, Tipo)],
    ) -> Self {
        Self { nome, coisa, colunas, frase: None, feito: None, lugar: &[] }
    }
    #[must_use]
    pub const fn frase(mut self, f: fn(&Linha, &Nomes) -> Option<String>) -> Self {
        self.frase = Some(f);
        self
    }
    #[must_use]
    pub const fn feito(mut self, f: fn(&Linha, &Nomes) -> Option<String>) -> Self {
        self.feito = Some(f);
        self
    }
    #[must_use]
    pub const fn lugar(mut self, colunas: &'static [&'static str]) -> Self {
        self.lugar = colunas;
        self
    }
}

/// O que cada rota de escrita faz com o desfazer. Um teste do programa confere que nenhuma ficou sem resposta.
#[derive(Debug, Clone, Copy)]
pub enum Rota {
    /// Vira passo. As ações que ela grava, como `alvo.acao`.
    Passo(&'static [&'static str]),
    /// Não vira passo, e este é o porquê.
    Sem(&'static str),
    /// Como `Sem`, e pedida a cada pausa de quem escreve. O diário fica aberto, e só não se pergunta ao banco o que
    /// ele anotou: a resposta é sempre nada.
    Calada(&'static str),
    /// Não vira passo e é pedida o tempo todo: nem abre o diário.
    Rapida(&'static str),
}

pub type Futuro<'a, T> = Pin<Box<dyn Future<Output = Resposta<T>> + Send + 'a>>;
pub type Olha = for<'a> fn(&'a mut Tx, &'a Sessao, &'a Plano) -> Futuro<'a, Olhar>;
pub type Socorre = for<'a> fn(&'a mut Tx, &'a Sessao, &'a Plano, &'a Recusa) -> Futuro<'a, Option<Barra>>;

/// O que uma área entrega ao motor.
#[derive(Clone, Copy)]
pub struct Area {
    pub nome: &'static str,
    pub acoes: &'static [Acao],
    pub tabelas: &'static [Tabela],
    pub rotas: &'static [(&'static str, &'static str, Rota)],
    /// Olha o plano antes de tentar: barra com a explicação da área, ou acrescenta frases.
    pub olha: Option<Olha>,
    /// O banco recusou por uma regra da área: explica e oferece o caminho.
    pub socorre: Option<Socorre>,
}

impl Area {
    #[must_use]
    pub const fn nova(
        nome: &'static str,
        acoes: &'static [Acao],
        tabelas: &'static [Tabela],
        rotas: &'static [(&'static str, &'static str, Rota)],
    ) -> Self {
        Self { nome, acoes, tabelas, rotas, olha: None, socorre: None }
    }
    #[must_use]
    pub const fn olha(mut self, f: Olha) -> Self {
        self.olha = Some(f);
        self
    }
    #[must_use]
    pub const fn socorre(mut self, f: Socorre) -> Self {
        self.socorre = Some(f);
        self
    }
}

pub struct Motor {
    pub areas: Vec<Area>,
    acoes: HashMap<String, Acao>,
    tabelas: HashMap<&'static str, Tabela>,
    rapidas: Vec<(&'static str, &'static str)>,
    caladas: Vec<(&'static str, &'static str)>,
}

impl Motor {
    #[must_use]
    pub fn novo(areas: Vec<Area>) -> Arc<Self> {
        let acoes = areas.iter().flat_map(|a| a.acoes).map(|a| (a.nome(), *a)).collect();
        let tabelas = areas.iter().flat_map(|a| a.tabelas).map(|t| (t.nome, *t)).collect();
        let so = |e: fn(&Rota) -> bool| {
            areas.iter().flat_map(|a| a.rotas).filter(|r| e(&r.2)).map(|r| (r.0, r.1)).collect()
        };
        let rapidas = so(|r| matches!(r, Rota::Rapida(_)));
        let caladas = so(|r| matches!(r, Rota::Calada(_)));
        Arc::new(Self { areas, acoes, tabelas, rapidas, caladas })
    }

    #[must_use]
    pub fn acao(&self, alvo: &str, acao: &str) -> Option<&Acao> {
        self.acoes.get(&format!("{alvo}.{acao}"))
    }

    #[must_use]
    pub fn tabela(&self, nome: &str) -> Option<&Tabela> {
        self.tabelas.get(nome)
    }

    /// As ações que esta pessoa poderia fazer, e portanto ver na lista.
    fn das_permissoes(&self, s: &Sessao) -> Vec<String> {
        self.acoes.iter().filter(|(_, a)| pode_fazer(a, s)).map(|(n, _)| n.clone()).collect()
    }
}

/// O pedido é de uma destas rotas. O caminho chega com o prefixo da API na frente.
fn e_uma(rotas: &[(&str, &str)], pedido: &Request) -> bool {
    pedido
        .extensions()
        .get::<MatchedPath>()
        .is_some_and(|p| rotas.iter().any(|(m, c)| *m == pedido.method().as_str() && p.as_str().ends_with(c)))
}

pub(crate) fn pode_fazer(a: &Acao, s: &Sessao) -> bool {
    a.exige.is_empty() || a.exige.iter().any(|p| s.permissoes.tem(*p))
}

pub fn rotas(motor: Arc<Motor>) -> Router<App> {
    rotas::rotas(motor)
}

#[derive(Default)]
struct Pedido {
    leitura: bool,
    passos: Mutex<Vec<(Uuid, Uuid)>>,
}

tokio::task_local! {
    static PEDIDO: Pedido;
}

/// O id do passo desta transação, ou nada quando o pedido é só leitura. Fora de um pedido anota sempre: melhor
/// uma linha a mais do que uma mudança sem volta.
pub(crate) fn abre_passo(clinica: Uuid) -> Option<Uuid> {
    let id = novo_id();
    PEDIDO
        .try_with(|p| {
            if p.leitura {
                return None;
            }
            p.passos.lock().unwrap_or_else(PoisonError::into_inner).push((clinica, id));
            Some(id)
        })
        .unwrap_or(Some(id))
}

/// Por fora das rotas: diz se o pedido anota ou só lê, e devolve em `x-passo` o passo que ele gravou. No
/// cabeçalho serve a toda resposta, com corpo ou sem, e a tela lê num lugar só.
pub async fn camada(
    State((app, motor)): State<(App, Arc<Motor>)>,
    mut pedido: Request,
    segue: Next,
) -> Response {
    let leitura = pedido.method() == Method::GET || e_uma(&motor.rapidas, &pedido);
    let calada = e_uma(&motor.caladas, &pedido);
    // O histórico também conta o que cada passo mudou.
    pedido.extensions_mut().insert(Arc::clone(&motor));
    let (mut r, passos) = PEDIDO
        .scope(Pedido { leitura, ..Pedido::default() }, async {
            let r = segue.run(pedido).await;
            let passos = PEDIDO
                .with(|p| std::mem::take(&mut *p.passos.lock().unwrap_or_else(PoisonError::into_inner)));
            (r, passos)
        })
        .await;
    if !calada
        && r.status().is_success()
        && let Some((clinica, _)) = passos.first()
    {
        let ids: Vec<Uuid> = passos.iter().map(|p| p.1).collect();
        // A mudança já valeu. Falhar aqui só tira o botão da hora: o passo continua na história.
        match cabecalho(&app, &motor, *clinica, ids).await {
            Ok(Some(v)) => {
                r.headers_mut().insert(CABECALHO, v);
            }
            Ok(None) => {}
            Err(e) => tracing::warn!(erro = %e, "passo sem cabeçalho"),
        }
    }
    r
}

async fn cabecalho(app: &App, motor: &Motor, clinica: Uuid, ids: Vec<Uuid>) -> Resposta<Option<HeaderValue>> {
    type Feito = (Uuid, String, String, Option<Uuid>, Option<Uuid>);
    let feito: Option<Feito> =
        sqlx::query_as("select id, alvo, acao, desfaz, refaz from passo_feito($1, $2)")
            .bind(clinica)
            .bind(ids)
            .fetch_optional(&app.banco)
            .await?;
    let Some((id, alvo, acao, desfaz, refaz)) = feito else { return Ok(None) };
    let v = if let Some(original) = desfaz.or(refaz) {
        json!({ "id": id, "titulo": if desfaz.is_some() { "Desfeito" } else { "Refeito" }, "peso": "leve",
            "pode": true, "desfaz": desfaz, "refaz": refaz, "original": original })
    } else {
        let a = motor.acao(&alvo, &acao);
        json!({ "id": id, "titulo": a.map_or("Feito", |a| a.titulo), "peso": a.map(|a| a.peso),
            "pode": a.is_some_and(|a| a.nao.is_none()) })
    };
    Ok(HeaderValue::from_str(&poe_porcento(&v.to_string())).ok())
}

/// O mesmo que `encodeURIComponent` faz na tela, para `decodeURIComponent` abrir.
fn poe_porcento(t: &str) -> String {
    let mut sai = String::with_capacity(t.len() * 2);
    for b in t.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            sai.push(b as char);
        } else {
            let _ = write!(sai, "%{b:02X}");
        }
    }
    sai
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cabecalho_abre_igual_na_tela() {
        assert_eq!(poe_porcento("{\"a\":\"Chegada às 9\"}"), "%7B%22a%22%3A%22Chegada%20%C3%A0s%209%22%7D");
    }

    #[test]
    fn peso_maior_ganha() {
        assert!(Peso::Forte > Peso::Motivo && Peso::Motivo > Peso::Leve);
    }
}
