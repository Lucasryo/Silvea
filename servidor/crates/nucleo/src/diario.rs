//! O que deu errado, para quem conserta. Junta na memória e alguém leva a cada poucos segundos.
//!
//! Nada aqui pode levar dado de paciente. O endereço é o desenho da rota, e todo texto passa por `limpa`: sai número,
//! sai o que está entre aspas e não é nome de campo, sai e-mail. É também o que faz dois tropeços iguais virarem um.

use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Mutex, Once, PoisonError},
};

use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Cabe isto entre uma leva e outra. Num incêndio o detalhe se repete: o que passa só entra na conta.
const CABEM: usize = 600;
/// Erros diferentes entre uma leva e outra.
const DIFERENTES: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origem {
    Servidor,
    Tela,
    Tarefa,
}
impl Origem {
    #[must_use]
    pub fn nome(self) -> &'static str {
        match self {
            Self::Servidor => "servidor",
            Self::Tela => "tela",
            Self::Tarefa => "tarefa",
        }
    }
}

/// Vai junto da resposta de falha, para quem mede saber o que foi.
#[derive(Debug, Clone)]
pub struct Falha(pub String);
/// O código estável de uma resposta de erro, como `versao_antiga`.
#[derive(Debug, Clone, Copy)]
pub struct Codigo(pub &'static str);

#[derive(Debug, Clone)]
pub struct Registro {
    pub id: Uuid,
    pub nivel: &'static str,
    pub metodo: String,
    pub rota: String,
    pub status: u16,
    pub ms: u32,
    pub codigo: Option<&'static str>,
    pub texto: Option<String>,
    pub clinica: Option<Uuid>,
    pub aparelho: Option<String>,
    pub origem: Option<String>,
    pub erro: Option<[u8; 32]>,
}

/// O mesmo defeito, quantas vezes for.
#[derive(Debug)]
pub struct Ocorrencia {
    pub origem: Origem,
    pub titulo: String,
    pub onde: String,
    pub pilha: Option<String>,
    pub vezes: u32,
    pub clinicas: HashMap<Uuid, u32>,
}

#[derive(Debug, Default)]
pub struct Leva {
    pub registros: Vec<Registro>,
    pub erros: HashMap<[u8; 32], Ocorrencia>,
}

/// Quantos detalhes de cada tipo um servidor guarda por minuto. A conta inteira continua nas medidas: isto é só o
/// exemplo, e um ataque ou um incêndio não pode encher o disco.
fn cabem_por_minuto(nivel: &str) -> u16 {
    match nivel {
        "erro" => 300,
        "normal" => 20,
        _ => 90,
    }
}

#[derive(Default)]
struct Dentro {
    leva: Leva,
    minuto: u64,
    vistos: HashMap<&'static str, u16>,
}

#[derive(Default)]
pub struct Diario(Mutex<Dentro>);

impl Diario {
    fn abre(&self) -> std::sync::MutexGuard<'_, Dentro> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn tira(&self) -> Leva {
        std::mem::take(&mut self.abre().leva)
    }
    /// O banco não respondeu: a leva volta, e o que chegou depois se junta a ela.
    pub fn devolve(&self, l: Leva) {
        let mut d = self.abre();
        let novo = std::mem::replace(&mut d.leva, l);
        let cabe = CABEM.saturating_sub(d.leva.registros.len());
        d.leva.registros.extend(novo.registros.into_iter().take(cabe));
        for (impressao, o) in novo.erros {
            if let Some(ja) = d.leva.erros.get_mut(&impressao) {
                ja.vezes = ja.vezes.saturating_add(o.vezes);
                for (c, n) in o.clinicas {
                    *ja.clinicas.entry(c).or_default() += n;
                }
            } else if d.leva.erros.len() < DIFERENTES {
                d.leva.erros.insert(impressao, o);
            }
        }
    }
    /// `minuto` é o do relógio, e só serve para recomeçar a conta do que cabe.
    pub fn anota(&self, r: Registro, minuto: u64) {
        let mut d = self.abre();
        if d.minuto != minuto {
            d.minuto = minuto;
            d.vistos.clear();
        }
        let n = d.vistos.entry(r.nivel).or_default();
        *n = n.saturating_add(1);
        if *n <= cabem_por_minuto(r.nivel) && d.leva.registros.len() < CABEM {
            d.leva.registros.push(r);
        }
    }
    /// Conta um tropeço e devolve a impressão dele. `titulo` e `pilha` já chegam limpos.
    pub fn tropeco(
        &self,
        origem: Origem,
        titulo: &str,
        onde: &str,
        pilha: Option<&str>,
        clinica: Option<Uuid>,
    ) -> [u8; 32] {
        // A pilha muda a cada versão: da tela só vale o primeiro pedaço, sem a linha.
        let peca = pilha.and_then(|p| p.split([':', '\n']).next()).unwrap_or("");
        let mut h = Sha256::new();
        for parte in [origem.nome(), titulo, onde, peca] {
            h.update(parte.as_bytes());
            h.update([0]);
        }
        let impressao: [u8; 32] = h.finalize().into();
        let l = &mut self.abre().leva;
        if l.erros.len() >= DIFERENTES && !l.erros.contains_key(&impressao) {
            return impressao;
        }
        let o = l.erros.entry(impressao).or_insert_with(|| Ocorrencia {
            origem,
            titulo: titulo.to_owned(),
            onde: onde.to_owned(),
            pilha: pilha.map(str::to_owned),
            vezes: 0,
            clinicas: HashMap::new(),
        });
        o.vezes += 1;
        if let Some(c) = clinica {
            *o.clinicas.entry(c).or_default() += 1;
        }
        impressao
    }
}

/// Nome de campo, de função ou código do banco. Fora isso, o que está entre aspas pode ser de alguém.
fn e_do_codigo(t: &str) -> bool {
    let b = t.as_bytes();
    let codigo_do_banco = b.len() == 5
        && b.iter().all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
        && b[0].is_ascii_digit();
    codigo_do_banco
        || (!b.is_empty()
            && b.len() <= 40
            && (b[0].is_ascii_lowercase() || matches!(b[0], b'_' | b'$'))
            && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$' | b'.')))
}

/// Tira do texto o que pode ser de alguém, e o que muda de uma vez para outra.
#[must_use]
pub fn limpa(t: &str) -> String {
    let mut sai = String::with_capacity(t.len().min(300));
    let mut resto = t.trim();
    while let Some(c) = resto.chars().next() {
        if sai.len() >= 280 {
            sai.push('…');
            break;
        }
        if matches!(c, '"' | '\'' | '`' | '“' | '‘') {
            let fim = match c {
                '“' => '”',
                '‘' => '’',
                c => c,
            };
            let dentro = &resto[c.len_utf8()..];
            // Sem o fecho, o que vem depois pode ser tudo o que não podia sair.
            // Aspas escapadas são texto de dentro: fechar nelas deixaria o nome do lado de fora.
            let fecho = dentro.match_indices(fim).map(|(i, _)| i).find(|&i| !dentro[..i].ends_with('\\'));
            let Some(ate) = fecho else {
                sai.push('…');
                break;
            };
            let miolo = &dentro[..ate];
            sai.push('"');
            sai.push_str(if e_do_codigo(miolo) { miolo } else { "…" });
            sai.push('"');
            resto = &dentro[ate + fim.len_utf8()..];
            continue;
        }
        if c.is_whitespace() {
            if !sai.ends_with(' ') {
                sai.push(' ');
            }
            resto = &resto[c.len_utf8()..];
            continue;
        }
        let palavra = resto
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '“' | '‘'))
            .unwrap_or(resto.len());
        let p = &resto[..palavra];
        if p.contains('@') {
            sai.push_str("{e-mail}");
        } else if p.contains("://") {
            sai.push_str("{endereço}");
        } else if p.trim_matches(|c: char| !c.is_ascii_alphanumeric()).parse::<Uuid>().is_ok() {
            sai.push_str("{id}");
        } else {
            let mut em_numero = false;
            for c in p.chars() {
                if c.is_ascii_digit() {
                    if !em_numero {
                        sai.push('#');
                    }
                    em_numero = true;
                } else {
                    em_numero = false;
                    // O banco não guarda o caractere nulo, e um só derrubava a leva inteira.
                    if !c.is_control() {
                        sai.push(c);
                    }
                }
            }
        }
        resto = &resto[palavra..];
    }
    sai
}

/// `Agenda:1:2345`, uma por linha. Só o que tem a forma de um lugar no nosso código.
#[must_use]
pub fn limpa_pilha(p: &str) -> Option<String> {
    let l: Vec<&str> = p
        .lines()
        .map(str::trim)
        .filter(|l| {
            let mut v = l.split(':');
            let nome = v.next().unwrap_or("");
            (1..=60).contains(&nome.len())
                && nome.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-' | b'/'))
                && v.clone().count() == 2
                && v.all(|n| (1..=8).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_digit()))
        })
        .take(8)
        .collect();
    (!l.is_empty()).then(|| l.join("\n"))
}

/// `Chrome 142, Windows`. Nada que separe uma pessoa da outra.
#[must_use]
pub fn aparelho(agente: &str) -> Option<String> {
    let versao = |marca: &str| {
        let n: String =
            agente.split_once(marca)?.1.chars().take_while(char::is_ascii_digit).take(4).collect();
        (!n.is_empty()).then_some(n)
    };
    let (nome, v) = [
        ("Edge", "Edg/"),
        ("Opera", "OPR/"),
        ("Samsung", "SamsungBrowser/"),
        ("Firefox", "Firefox/"),
        ("Chrome", "CriOS/"),
        ("Chrome", "Chrome/"),
        ("Safari", "Version/"),
    ]
    .into_iter()
    .find_map(|(n, m)| Some((n, versao(m)?)))?;
    let onde = [
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android"),
        ("Windows", "Windows"),
        ("Mac OS", "Mac"),
        ("CrOS", "Chromebook"),
        ("Linux", "Linux"),
    ]
    .into_iter()
    .find(|(m, _)| agente.contains(m))
    .map_or("outro sistema", |(_, n)| n);
    Some(format!("{nome} {v}, {onde}"))
}

/// A rede de onde veio, sem o pedaço que aponta a casa da pessoa.
#[must_use]
pub fn rede(ip: &str) -> Option<String> {
    match ip.trim().parse().ok()? {
        std::net::IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            Some(format!("{a}.{b}.{c}.*"))
        }
        std::net::IpAddr::V6(v) => {
            let s = v.segments();
            Some(format!("{:x}:{:x}:{:x}:*", s[0], s[1], s[2]))
        }
    }
}

thread_local! {
    static QUEBROU: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Guarda onde o código quebrou, sem calar quem já escrevia no registro.
pub fn ouve_quebras() {
    static UMA: Once = Once::new();
    UMA.call_once(|| {
        let antes = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |i| {
            let lugar = i.location().map_or_else(String::new, |l| {
                let f = l.file();
                format!("{}:{}", f.rsplit_once("crates/").map_or(f, |(_, f)| f), l.line())
            });
            let texto = i.payload_as_str().map(limpa).unwrap_or_default();
            QUEBROU.with_borrow_mut(|q| *q = Some(format!("quebrou em {lugar} {texto}").trim().to_owned()));
            antes(i);
        }));
    });
}
/// A última quebra desta linha de trabalho. Quem lê, leva.
pub(crate) fn quebra() -> String {
    QUEBROU.with_borrow_mut(Option::take).unwrap_or_else(|| "quebrou no meio".into())
}

/// O que aconteceu fora de um pedido, como a fila das notas que não andou. Não tem `App` por perto.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Solto {
    pub grave: bool,
    pub alvo: String,
    pub texto: String,
    /// De que clínica era, quando quem avisou disse.
    pub clinica: Option<Uuid>,
}
static SOLTOS: Mutex<Vec<Solto>> = Mutex::new(Vec::new());

/// O minuto do relógio, para os tetos que recomeçam.
#[must_use]
pub fn minuto_de_agora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 60)
}

pub fn solta(grave: bool, alvo: &str, texto: &str, clinica: Option<Uuid>) {
    let mut l = SOLTOS.lock().unwrap_or_else(PoisonError::into_inner);
    if l.len() < CABEM {
        l.push(Solto { grave, alvo: alvo.chars().take(100).collect(), texto: limpa(texto), clinica });
    }
}
pub fn tira_soltos() -> Vec<Solto> {
    std::mem::take(&mut *SOLTOS.lock().unwrap_or_else(PoisonError::into_inner))
}

/// O que roda sozinho conta como foi.
#[derive(Debug, Clone, Copy)]
pub struct Rodada {
    pub certo: bool,
    pub ms: u32,
    pub cada_s: u32,
}
static TAREFAS: Mutex<Option<HashMap<&'static str, Rodada>>> = Mutex::new(None);

pub fn rodou(nome: &'static str, cada_s: u32, certo: bool, demora: std::time::Duration) {
    let ms = demora.as_millis().try_into().unwrap_or(u32::MAX);
    TAREFAS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_default()
        .insert(nome, Rodada { certo, ms, cada_s });
}
pub fn tira_tarefas() -> HashMap<&'static str, Rodada> {
    TAREFAS.lock().unwrap_or_else(PoisonError::into_inner).take().unwrap_or_default()
}

/// Uma tela quebrada em laço não pode encher o diário: cada servidor aceita poucos por minuto de cada clínica.
#[derive(Default)]
pub struct Freio(Mutex<(u64, HashMap<Uuid, u16>)>);
impl Freio {
    pub fn passa(&self, quem: Uuid, minuto: u64, cabem: u16) -> bool {
        let mut f = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if f.0 != minuto {
            *f = (minuto, HashMap::new());
        }
        let n = f.1.entry(quem).or_default();
        *n = n.saturating_add(1);
        *n <= cabem
    }
    /// Devolve a vez. O minuto pode ter virado, e aí não há o que devolver.
    pub fn devolve(&self, quem: Uuid, minuto: u64) {
        let mut f = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if f.0 == minuto
            && let Some(n) = f.1.get_mut(&quem)
        {
            *n = n.saturating_sub(1);
        }
    }
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn nada_de_ninguem_passa() {
        for (de, para) in [
            (
                "Banco: registro repetido, código \"23505\", tabela pacientes",
                "Banco: registro repetido, código \"23505\", tabela pacientes",
            ),
            ("\"nome \\\"Nair Coelho\\\" repetido\" no banco", "\"…\" no banco"),
            (
                "Cannot read properties of undefined (reading 'nome')",
                "Cannot read properties of undefined (reading \"nome\")",
            ),
            (
                "Unexpected token 'N', \"Nair Coelho\" is not valid JSON",
                "Unexpected token \"…\", \"…\" is not valid JSON",
            ),
            ("CPF 123.456.789-09 repetido", "CPF #.#.#-# repetido"),
            ("falta \"Nair", "falta …"),
            ("nair@exemplo.com não abriu", "{e-mail} não abriu"),
            ("a clínica 0198f3aa-1111-7abc-8def-0123456789ab parou", "a clínica {id} parou"),
            ("foi para https://x.exemplo/p/segredo e voltou", "foi para {endereço} e voltou"),
            ("  muito   espaço\nno meio ", "muito espaço no meio"),
            ("caiu\0 \u{1b}[31maqui\u{7f}", "caiu [#maqui"),
        ] {
            assert_eq!(limpa(de), para);
        }
        assert!(limpa(&"palavra ".repeat(200)).chars().count() < 300);
        assert_eq!(limpa(&"é".repeat(400)).chars().last(), Some('é'), "não corta no meio da letra");
        assert_eq!(
            limpa_pilha("Agenda:1:2345\nhttps://x/p/abc:1:2\nMeu Nome:1:2\nindex:10:3").unwrap(),
            "Agenda:1:2345\nindex:10:3"
        );
        assert_eq!(limpa_pilha("nada"), None);
    }

    #[test]
    fn aparelho_e_rede_sem_apontar_ninguem() {
        let c = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";
        assert_eq!(aparelho(c).unwrap(), "Chrome 142, Windows");
        assert_eq!(aparelho(&format!("{c} Edg/142.0.1")).unwrap(), "Edge 142, Windows");
        assert_eq!(aparelho("Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) Version/19.0 Mobile/15E148 Safari/604.1").unwrap(), "Safari 19, iPhone");
        assert_eq!(aparelho("curl/8"), None);
        assert_eq!(rede("187.10.20.30").unwrap(), "187.10.20.*");
        assert_eq!(rede("2804:14c:5bb1:9::1").unwrap(), "2804:14c:5bb1:*");
        assert_eq!(rede("qualquer coisa"), None);
    }

    #[test]
    fn o_mesmo_tropeco_conta_uma_vez_so() {
        let d = Diario::default();
        let c = Uuid::now_v7();
        let a =
            d.tropeco(Origem::Tela, "x is not a function", "agenda", Some("Agenda:1:20\nindex:2:3"), Some(c));
        let b = d.tropeco(Origem::Tela, "x is not a function", "agenda", Some("Agenda:9:99"), Some(c));
        let outro = d.tropeco(Origem::Servidor, "x is not a function", "agenda", None, None);
        assert!(a == b && a != outro);
        let l = d.tira();
        assert_eq!((l.erros.len(), l.erros[&a].vezes, l.erros[&a].clinicas[&c]), (2, 2, 2));
        assert!(d.tira().erros.is_empty());
        let r = |nivel| Registro {
            id: Uuid::now_v7(),
            nivel,
            metodo: "GET".into(),
            rota: "/x".into(),
            status: 200,
            ms: 1,
            codigo: None,
            texto: None,
            clinica: None,
            aparelho: None,
            origem: None,
            erro: None,
        };
        (0..500).for_each(|_| d.anota(r("normal"), 7));
        (0..500).for_each(|_| d.anota(r("erro"), 7));
        assert_eq!(d.tira().registros.len(), 20 + 300, "o detalhe tem teto, para não encher o disco");
        d.anota(r("normal"), 8);
        assert_eq!(d.tira().registros.len(), 1);
        let f = Freio::default();
        assert!((0..5).all(|_| f.passa(c, 1, 5)) && !f.passa(c, 1, 5) && f.passa(c, 2, 5));
    }
}
