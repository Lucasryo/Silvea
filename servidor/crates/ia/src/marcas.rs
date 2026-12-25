//! Esconde nome, telefone, documento e e-mail antes de a frase sair, e desfaz a troca na volta. O mapa vive só na
//! memória deste pedido. Quem tem ficha se confere no banco. Quem ainda não tem aparece por exclusão: palavra que não
//! é da clínica, do pedido, de remédio nem de exame se esconde, porque pode ser um nome. Não custa nada errar para
//! esse lado: a volta repõe a palavra do jeito que a pessoa escreveu.

use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

use crate::{
    confere::valor,
    fora::{limpa, troca_numeros},
    nomes::{AGE, CHAMA_GENTE, COMUNS, FINS, LIGA, NOMES, TRATA},
};

static COMUM: LazyLock<HashSet<&str>> = LazyLock::new(|| COMUNS.split(' ').collect());
static NOME: LazyLock<HashSet<&str>> = LazyLock::new(|| NOMES.split(' ').collect());

const ARTIGO: [&str; 13] =
    ["o", "a", "os", "as", "um", "uma", "meu", "minha", "esse", "essa", "ela", "ele", "isso"];

/// Frase de remédio: ali uma palavra desconhecida ao lado do nome costuma ser a marca do remédio.
const DE_REMEDIO: [&str; 17] = [
    "receita",
    "receitar",
    "receite",
    "prescreve",
    "prescrever",
    "prescreva",
    "renova",
    "renovar",
    "mg",
    "ml",
    "mcg",
    "gotas",
    "comprimido",
    "comprimidos",
    "cp",
    "capsula",
    "capsulas",
];

/// O que o banco sabe das palavras da frase. Tudo sem acento e em minúscula.
#[derive(Default)]
pub struct Sabe {
    /// Está no nome de algum paciente ou tutor.
    pub ficha: HashSet<String>,
    /// Duas palavras vizinhas que são da mesma ficha: "marina" é da equipe, "marina coelho" é paciente.
    pub juntas: HashSet<(String, String)>,
    /// Nome de quem atende e da equipe, que vai de propósito.
    pub equipe: HashSet<String>,
    /// Destes, o primeiro nome: "nair marina" são duas pessoas, "joana falcão" é uma só.
    pub primeiros: HashSet<String>,
    /// Nome de tipo de atendimento e de especialidade.
    pub daqui: HashSet<String>,
    pub remedios: HashSet<String>,
}

#[derive(Default)]
pub struct Marcas {
    /// A marca e o que ela esconde.
    mapa: HashMap<String, String>,
    /// O que já tem marca, para a mesma pessoa ter sempre a mesma.
    feitas: HashMap<String, String>,
    /// Quantas de cada letra.
    quantas: HashMap<char, usize>,
}

impl Marcas {
    fn marca(&mut self, letra: char, original: &str) -> String {
        let chave = limpa(original);
        if let Some(m) = self.feitas.get(&chave) {
            return format!("[{m}]");
        }
        let n = self.quantas.entry(letra).or_default();
        *n += 1;
        let m = format!("{letra}{n}");
        self.mapa.insert(m.clone(), original.to_owned());
        self.feitas.insert(chave, m.clone());
        format!("[{m}]")
    }

    /// Repõe o que estava escondido. Marca que nunca existiu derruba o campo inteiro.
    pub fn volta(&self, t: &str) -> Option<String> {
        let mut o = String::with_capacity(t.len());
        let mut resto = t;
        while let Some(a) = resto.find('[') {
            let f = a + resto[a..].find(']')?;
            o.push_str(&resto[..a]);
            o.push_str(self.mapa.get(resto[a + 1..f].trim())?);
            resto = &resto[f + 1..];
        }
        if resto.contains(']') {
            return None;
        }
        o.push_str(resto);
        Some(o)
    }

    /// Só o nome: às vezes a marca volta sem os colchetes.
    pub fn volta_nome(&self, t: &str) -> Option<String> {
        self.mapa.get(t.trim()).cloned().or_else(|| self.volta(t))
    }
}

struct Palavra<'a> {
    ini: usize,
    fim: usize,
    escrita: &'a str,
    limpa: String,
}

/// Só letra faz palavra. Marca já posta não conta.
fn palavras(t: &str) -> Vec<Palavra<'_>> {
    let mut v = vec![];
    let (mut ini, mut marca) = (None, false);
    for (i, c) in t.char_indices().chain([(t.len(), ' ')]) {
        marca = marca && c != ']' || c == '[';
        let letra = !marca && (c.is_alphabetic() || matches!(c, '\u{300}'..='\u{36f}'));
        match (ini, letra) {
            (None, true) => ini = Some(i),
            (Some(a), false) => {
                let escrita = &t[a..i];
                v.push(Palavra { ini: a, fim: i, escrita, limpa: limpa(escrita) });
                ini = None;
            }
            _ => {}
        }
    }
    v
}

/// As palavras que podem ser de alguém, para perguntar ao banco.
pub fn a_conferir(textos: &[String]) -> Vec<String> {
    let v: HashSet<String> =
        textos.iter().flat_map(|t| palavras(t)).map(|p| p.limpa).filter(|p| p.chars().count() > 1).collect();
    v.into_iter().collect()
}

/// Colchete é só nosso: quem escreve um não consegue fingir uma marca. Linha nova vira espaço.
pub fn prepara(t: &str) -> String {
    t.trim()
        .chars()
        .map(|c| match c {
            '[' => '(',
            ']' => ')',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect()
}

fn particula(p: &str) -> bool {
    matches!(p, "de" | "da" | "do" | "das" | "dos")
}

/// Palavra nossa com um dedo trocado: "atestdo", "recieta", "segnda". Curta demais não vale: "Marçal" não é "marcar".
fn trocada(p: &str) -> bool {
    let a = p.as_bytes();
    a.len() >= 6 && COMUM.iter().any(|c| c.as_bytes().first() == a.first() && um_dedo(a, c.as_bytes()))
}
/// Uma letra a menos, duas invertidas ou, da sétima em diante, uma a mais ou trocada.
fn um_dedo(a: &[u8], b: &[u8]) -> bool {
    let n = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (ra, rb) = (&a[n..], &b[n..]);
    let invertida =
        ra.len() == rb.len() && ra.len() > 1 && ra[0] == rb[1] && ra[1] == rb[0] && ra[2..] == rb[2..];
    let falta = rb.len() == ra.len() + 1 && ra == &rb[1..];
    let sobra = ra.len() == rb.len() + 1 && &ra[1..] == rb;
    let outra = ra.len() == rb.len() && !ra.is_empty() && ra[1..] == rb[1..];
    b.len() >= 6 && (invertida || falta || a.len() > 6 && (sobra || outra))
}

struct Frase<'a> {
    t: &'a str,
    p: Vec<Palavra<'a>>,
    sabe: &'a Sabe,
    remedio: bool,
    /// Tudo em maiúscula: ali a maiúscula não diz nada.
    gritada: bool,
}

impl Frase<'_> {
    fn entre(&self, i: usize) -> &str {
        &self.t[self.p[i].fim..self.p[i + 1].ini]
    }
    fn colada(&self, i: usize) -> bool {
        i + 1 < self.p.len() && matches!(self.entre(i), " " | "-" | "'" | "\u{2019}")
    }
    /// A próxima palavra do mesmo nome, pulando "da" e "dos".
    fn seguinte(&self, i: usize) -> Option<usize> {
        if !self.colada(i) {
            return None;
        }
        let pula = particula(&self.p[i + 1].limpa);
        if !pula { Some(i + 1) } else { self.colada(i + 1).then_some(i + 2) }
    }
    fn comum(&self, i: usize) -> bool {
        let p = self.p[i].limpa.as_str();
        // "Marco" é nome, "março" é mês, e a recepção escreve os dois sem cedilha.
        if p == "marco" {
            let antes = i.checked_sub(1).map(|a| self.p[a].limpa.as_str());
            let numero = self.t[..self.p[i].ini].trim_end().trim_end_matches("de").trim_end();
            return self.p[i].escrita.contains(['ç', 'Ç'])
                || matches!(antes, Some("em" | "ate" | "mes"))
                || numero.ends_with(|c: char| c.is_ascii_digit());
        }
        COMUM.contains(p) || valor(p).is_some() || self.sabe.daqui.contains(p)
    }
    fn da_equipe(&self, i: usize) -> bool {
        self.sabe.equipe.contains(&self.p[i].limpa)
    }
    fn da_ficha(&self, i: usize) -> bool {
        self.sabe.ficha.contains(&self.p[i].limpa)
    }
    fn juntas(&self, a: usize, b: usize) -> bool {
        self.sabe.juntas.contains(&(self.p[a].limpa.clone(), self.p[b].limpa.clone()))
    }
    fn certa(&self, i: usize) -> bool {
        !self.comum(i) && !self.da_equipe(i) && (self.da_ficha(i) || NOME.contains(self.p[i].limpa.as_str()))
    }
    fn desconhecida(&self, i: usize) -> bool {
        let p = &self.p[i].limpa;
        !self.comum(i)
            && !self.da_equipe(i)
            && !self.certa(i)
            && !self.sabe.remedios.contains(p)
            && !FINS.iter().any(|f| p.ends_with(f))
    }
    /// Tem cara de verbo conjugado, e verbo a IA precisa ler.
    fn acao(&self, i: usize) -> bool {
        ["ou", "ando", "endo", "indo", "aram", "eram", "iram"].iter().any(|f| self.p[i].limpa.ends_with(f))
    }
    /// Verbo inteiro só com artigo depois, "empurrar a Nair": sozinho, "Schneider" e "Elenir" são nome.
    fn verbo(&self, i: usize) -> bool {
        let inteiro = ["ar", "er", "ir"].iter().any(|f| self.p[i].limpa.ends_with(f));
        self.acao(i) || inteiro && self.colada(i) && ARTIGO.contains(&self.p[i + 1].limpa.as_str())
    }
    /// O lugar onde se fala de gente: "dona fulana", "marca o fulano", "para a fulana".
    fn no_lugar_de_nome(&self, i: usize) -> bool {
        let atras = |n: usize| i.checked_sub(n).filter(|a| self.colada(*a)).map(|a| self.p[a].limpa.as_str());
        let (a, b) = (atras(1), atras(2));
        let dito = if matches!(a, Some("o" | "a")) { b } else { a };
        let e = |l: &[&str], p: Option<&str>| p.is_some_and(|p| l.contains(&p));
        e(&TRATA, a)
            || e(&CHAMA_GENTE, dito)
            || e(&LIGA, dito) && (dito != a || !self.verbo(i))
            || i == 0 && self.colada(0) && AGE.contains(&self.p[1].limpa.as_str())
            || i > 0 && self.colada(i - 1) && self.alta(i)
    }
    fn com_numero(&self, i: usize) -> bool {
        self.t[self.p[i].fim..].trim_start().starts_with(|c: char| c.is_ascii_digit())
    }
    /// Ninguém conhece, então pode ser um nome.
    fn talvez(&self, i: usize) -> bool {
        self.desconhecida(i)
            && self.p[i].limpa.chars().count() > 2
            && (self.no_lugar_de_nome(i)
                || !self.verbo(i) && !trocada(&self.p[i].limpa) && !(self.remedio && self.com_numero(i)))
    }
    fn alta(&self, i: usize) -> bool {
        !self.gritada && self.p[i].escrita.starts_with(char::is_uppercase)
    }
    fn comeca(&self, i: usize) -> bool {
        if self.certa(i) || self.talvez(i) {
            return true;
        }
        let Some(j) = self.seguinte(i) else { return false };
        // "Marina Zanforlin" e "Marina Luz" não são a Marina que atende aqui.
        self.juntas(i, j) && !(self.comum(i) && self.comum(j))
            || self.da_equipe(i) && (self.certa(j) || self.talvez(j))
    }
    fn segue(&self, i: usize, j: usize) -> bool {
        let p = &self.p[j].limpa;
        self.certa(j)
            || self.juntas(i, j)
            || self.da_equipe(j) && !self.sabe.primeiros.contains(p) && !self.comum(j)
            || self.desconhecida(j) && !self.acao(j) && !(self.remedio && self.com_numero(j))
            || self.sabe.remedios.contains(p) && !self.remedio && !self.comum(j)
    }
}

fn nomes(t: &str, sabe: &Sabe, m: &mut Marcas) -> String {
    let p = palavras(t);
    let (altas, letras) = t
        .chars()
        .filter(|c| c.is_alphabetic())
        .fold((0, 0), |(a, l), c| (a + usize::from(c.is_uppercase()), l + 1));
    let remedio = p.iter().any(|x| DE_REMEDIO.contains(&x.limpa.as_str()));
    let f = Frase { t, p, sabe, remedio, gritada: altas * 2 > letras };
    let mut o = String::with_capacity(t.len());
    let (mut i, mut feito) = (0, 0);
    while i < f.p.len() {
        if !f.comeca(i) {
            i += 1;
            continue;
        }
        // [p] é gente, com certeza ou quase. [x] é palavra que ninguém conhece.
        let mut certeza = !f.desconhecida(i) || f.no_lugar_de_nome(i);
        let mut fim = i;
        while let Some(j) = f.seguinte(fim).filter(|j| f.segue(fim, *j)) {
            fim = j;
            certeza |= f.certa(j);
        }
        o.push_str(&t[feito..f.p[i].ini]);
        o.push_str(&m.marca(if certeza { 'p' } else { 'x' }, &t[f.p[i].ini..f.p[fim].fim]));
        feito = f.p[fim].fim;
        i = fim + 1;
    }
    o.push_str(&t[feito..]);
    o
}

/// Vizinhas que podem ser da mesma ficha, quando uma delas também é da equipe ou palavra comum.
pub fn vizinhas(textos: &[String], sabe: &Sabe) -> Vec<(String, String)> {
    let mut v = HashSet::new();
    for t in textos {
        let f = Frase { t, p: palavras(t), sabe, remedio: false, gritada: false };
        for i in 0..f.p.len() {
            let Some(j) = f.seguinte(i) else { continue };
            let misto = [i, j].into_iter().any(|x| f.comum(x) || f.da_equipe(x));
            if misto && f.da_ficha(i) && f.da_ficha(j) && f.p[i].limpa != f.p[j].limpa {
                v.insert((f.p[i].limpa.clone(), f.p[j].limpa.clone()));
            }
        }
    }
    v.into_iter().collect()
}

/// Na ordem recebida. A mesma pessoa, escrita do mesmo jeito, leva a mesma marca em todos.
pub fn esconde(textos: &[String], sabe: &Sabe) -> (Vec<String>, Marcas) {
    let mut m = Marcas::default();
    let saem = textos
        .iter()
        .map(|t| {
            let sem_mail: Vec<String> =
                t.split(' ').map(|p| if p.contains('@') { m.marca('e', p) } else { p.to_owned() }).collect();
            let sem_numero = troca_numeros(&sem_mail.join(" "), |n| m.marca('t', n));
            nomes(&sem_numero, sabe, &mut m)
        })
        .collect();
    (saem, m)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn sabe() -> Sabe {
        let s = |t: &str| t.split(' ').map(str::to_owned).collect::<HashSet<_>>();
        Sabe {
            ficha: s("nair coelho marina luz xisto dias zoraide"),
            juntas: [("marina", "coelho"), ("marina", "luz")]
                .map(|(a, b)| (a.to_owned(), b.to_owned()))
                .into(),
            equipe: s("marina falcao davi arantes"),
            primeiros: s("marina davi"),
            daqui: s("consulta retorno cardiologista"),
            remedios: s("dipirona losartana amoxicilina"),
        }
    }
    fn um(t: &str) -> String {
        let (v, m) = esconde(&[prepara(t)], &sabe());
        assert_eq!(m.volta(&v[0]).as_deref(), Some(prepara(t).as_str()), "a volta tem de ser exata");
        v[0].clone()
    }

    #[test]
    fn nome_de_ficha_sai_da_frase() {
        assert_eq!(um("marca a nair coelho dia 18"), "marca a [p1] dia 18");
        assert_eq!(um("Marca a NAÍR sexta com a Marina"), "Marca a [p1] sexta com a Marina");
        assert_eq!(um("marca a marina coelho com a marina falcão"), "marca a [p1] com a marina falcão");
        assert_eq!(um("marca a marina luz com a marina"), "marca a [p1] com a marina");
        assert_eq!(um("receita dipirona 500 mg pra nair"), "receita dipirona 500 mg pra [p1]");
        assert_eq!(um("a zoraide quer retorno"), "a [p1] quer retorno");
    }

    #[test]
    fn quem_ainda_nao_e_paciente_tambem() {
        assert_eq!(
            um("marca o lucas prado dia 18/10 com o cardiologista"),
            "marca o [p1] dia 18/10 com o cardiologista"
        );
        assert_eq!(um("marca o lucas zanforlin amanhã"), "marca o [p1] amanhã");
        assert_eq!(um("encaixa a xandrinha hoje às 10"), "encaixa a [p1] hoje às 10");
        assert_eq!(um("Zanforlin quer remarcar"), "[p1] quer remarcar");
        assert_eq!(um("maria da conceição dos santos, atestado de 2 dias"), "[p1], atestado de 2 dias");
        assert_eq!(um("marca a joana falcão e a Marina Zanforlin"), "marca a [p1] e a [p2]");
        assert_eq!(um("rudnei schneider amanhã às 10"), "[x1] amanhã às 10");
        assert_eq!(um("tira a Ildegard da agenda"), "tira a [p1] da agenda");
        assert_eq!(
            um("a ildegard desmaiou, empurrar ela para sexta"),
            "a [x1] desmaiou, empurrar ela para sexta"
        );
        assert_eq!(
            um("vê se dá pra empurrar a elenir, atestado elenir 2 dias"),
            "vê se dá pra empurrar a [x1], atestado [x1] 2 dias"
        );
        assert_eq!(um("marca o Kwame Osei para sexta"), "marca o [p1] para sexta");
    }

    #[test]
    fn pedido_remedio_exame_e_mes_continuam_legiveis() {
        for t in [
            "encaminha para o cardiologista",
            "receita losartana 50 mg uma vez por dia",
            "pede hemograma e TSH",
            "fecha a agenda na sexta à tarde",
            "despesa de 150 reais de luz",
            "marca retorno em março",
            "consulta dia 5 de marco com o davi",
            "avisa a recepção que cheguei",
            "atestdo de 3 dias",
            "recieta de dipirona, retorno na segnda",
        ] {
            assert_eq!(um(t), t);
        }
        assert_eq!(um("marca o marco dia 5"), "marca o [p1] dia 5");
        assert_eq!(um("receita novalgina 500 mg pra nair"), "receita novalgina 500 mg pra [p1]");
        assert_eq!(um("receita nair novalgina 500 mg"), "receita [p1] novalgina 500 mg");
    }

    #[test]
    fn contato_e_documento_tem_marca_e_volta() {
        assert_eq!(
            um("marca a nair, 11 90000-0001, cpf 123.456.789-09, nair@casa.exemplo"),
            "marca a [p1], [t1], cpf [t2], [e1]"
        );
    }

    #[test]
    fn a_mesma_pessoa_leva_a_mesma_marca() {
        let (v, _) = esconde(&["marca a Nair".into(), "e a nair às 11, e o rui às 12".into()], &sabe());
        assert_eq!(v, ["marca a [p1]", "e a [p1] às 11, e o [p2] às 12"]);
    }

    #[test]
    fn marca_inventada_nao_volta() {
        let (_, m) = esconde(&[prepara("[p9] marca a nair")], &sabe());
        assert_eq!(m.volta("fala com [p1]").as_deref(), Some("fala com nair"));
        assert_eq!(m.volta("[p9]"), None);
        assert_eq!(m.volta("a [p1"), None);
        assert_eq!(m.volta_nome("p1").as_deref(), Some("nair"));
    }
}
