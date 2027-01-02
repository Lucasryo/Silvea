//! Onde começa cada remédio no texto da consulta. Não escolhe palavra: do começo de um até o começo do próximo é tudo dele,
//! letra por letra, também depois do ponto e do ponto e vírgula. O que fala de remédio e não é para tomar sai com o motivo,
//! e o que tem duas leituras sai como pergunta. É a mesma conta da tela, `web/src/receita/corta.ts`, com as mesmas palavras
//! (`cobre.json`): quem muda uma muda a outra, e `cobre.exemplos.json` confere as duas.

use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

use crate::texto::limpa;

/* ---------- as palavras ---------- */
#[derive(Default)]
pub struct Lista {
    inteiras: HashSet<String>,
    comecos: Vec<String>,
}
impl Lista {
    pub fn tem(&self, w: &str) -> bool {
        self.inteiras.contains(w) || self.comecos.iter().any(|c| w.starts_with(c.as_str()))
    }
}
macro_rules! listas {
    ($($n:ident)*) => {
        pub struct Listas { $(pub $n: Lista,)* pub troca_palavra: HashMap<String, String> }
        static L: LazyLock<Listas> = LazyLock::new(|| {
            let j: serde_json::Value = serde_json::from_str(include_str!("../../../../web/src/receita/cobre.json")).unwrap_or_default();
            let lista = |n: &str| {
                let mut l = Lista::default();
                for w in j[n].as_array().into_iter().flatten().filter_map(|w| w.as_str()) {
                    match w.strip_suffix('*') {
                        Some(c) => l.comecos.push(c.to_owned()),
                        None => { l.inteiras.insert(w.to_owned()); }
                    }
                }
                l
            };
            let pares = j["troca_palavra"].as_object().into_iter().flatten();
            Listas { $($n: lista(stringify!($n)),)* troca_palavra: pares.filter_map(|(a, b)| Some((a.clone(), b.as_str()?.to_owned()))).collect() }
        });
    };
}
listas! {
    doses massas milhares tempos prazos momentos vias condicoes liga cola manda manda_fraco usa conta para troca por nega
    nega_verbo nao_deu alergia pensou exame parente parente_conta corrige corrige_dois segue segue_fraco acao outro corta_dentro
    cuidado sinais queixas laboratorio em_exame comida cronico sais marcas_de formas_de insulinas nomes abrevia nao_nome corpo
    forte liga_dose liga_tempo fora_daqui comeca junto_de alheio
}
/// Palavra de outro assunto: exame, sintoma, retorno, história.
fn alheia(w: &str) -> bool {
    let l = &L;
    let v = [
        &l.alheio,
        &l.sinais,
        &l.queixas,
        &l.outro,
        &l.corta_dentro,
        &l.cuidado,
        &l.exame,
        &l.parente,
        &l.cronico,
        &l.conta,
        &l.alergia,
        &l.pensou,
        &l.nega_verbo,
    ];
    v.iter().any(|x| x.tem(w))
}
/// A frase abre com outro assunto: "Retorno em 30 dias", "Sem febre". Palavra alheia no meio não esconde a frase.
pub fn de_outro(v: &[Palavra]) -> bool {
    let Some(i) = v.iter().position(|x| !L.cola.tem(&x.t) && !um(&x.t, "sem|com|em")) else { return false };
    let (w, l) = (&*v[i].t, &L);
    if l.cuidado.tem(w) {
        return !v[i + 1..].iter().any(|x| l.acao.tem(&x.t) || (l.segue.tem(&x.t) && !l.condicoes.tem(&x.t)));
    }
    let outros = [
        &l.alheio,
        &l.sinais,
        &l.queixas,
        &l.outro,
        &l.corta_dentro,
        &l.exame,
        &l.parente,
        &l.cronico,
        &l.conta,
        &l.alergia,
        &l.pensou,
    ];
    um(w, "nega|negou|negado") || (!w.starts_with("efeito") && outros.iter().any(|x| x.tem(w)))
}
/// Há uma linha em branco no meio.
fn em_branco(x: &str) -> bool {
    let l: Vec<&str> = x.split('\n').collect();
    l.len() > 2 && l[1..l.len() - 1].iter().any(|l| l.trim().is_empty())
}
pub fn listas() -> &'static Listas {
    &L
}
/// A palavra é uma destas, separadas por barra.
pub fn um(w: &str, de: &str) -> bool {
    de.split('|').any(|x| x == w)
}
fn comeca(w: &str, de: &str) -> bool {
    de.split('|').any(|x| w.starts_with(x))
}
fn acaba(w: &str, de: &str) -> bool {
    de.split('|').any(|x| w.ends_with(x))
}
fn troca(w: &str) -> &str {
    L.troca_palavra.get(w).map_or(w, String::as_str)
}

const NUMERO: &[(&str, f64)] = &[
    ("um", 1.),
    ("uma", 1.),
    ("dois", 2.),
    ("duas", 2.),
    ("tres", 3.),
    ("quatro", 4.),
    ("cinco", 5.),
    ("seis", 6.),
    ("sete", 7.),
    ("oito", 8.),
    ("nove", 9.),
    ("dez", 10.),
    ("doze", 12.),
    ("quinze", 15.),
    ("vinte", 20.),
    ("trinta", 30.),
    ("quarenta", 40.),
    ("cinquenta", 50.),
    ("sessenta", 60.),
    ("setenta", 70.),
    ("oitenta", 80.),
    ("noventa", 90.),
    ("cem", 100.),
    ("cento", 100.),
    ("duzentos", 200.),
    ("duzentas", 200.),
    ("trezentos", 300.),
    ("quatrocentos", 400.),
    ("quinhentos", 500.),
    ("quinhentas", 500.),
    ("seiscentos", 600.),
    ("setecentos", 700.),
    ("oitocentos", 800.),
    ("novecentos", 900.),
    ("mil", 1000.),
];
fn extenso(w: &str) -> Option<f64> {
    NUMERO.iter().find(|(n, _)| *n == w).map(|(_, v)| *v)
}

/// Uma palavra, um número ou um sinal que muda o sentido.
#[derive(Debug, Clone, Default)]
pub struct Palavra {
    pub t: String,
    pub num: bool,
    /// O que há entre a de antes e esta, sem os espaços.
    pub s: String,
    /// Começa frase, linha, bloco.
    pub fr: bool,
    li: bool,
    pub bl: bool,
    /// Rótulo ou marca de lista: não é de remédio nenhum.
    pub rot: bool,
    alta: bool,
    pub de: usize,
    pub ate: usize,
}

fn numero(t: &str) -> String {
    let (int, dec) = t.split_once(',').map_or((t, None), |(a, b)| (a, Some(b)));
    let partes: Vec<&str> = int.split('.').collect();
    let digitos = |x: &str| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit());
    let milhar = partes.len() > 1
        && partes[0].len() <= 3
        && digitos(partes[0])
        && partes[1..].iter().all(|p| p.len() == 3 && digitos(p))
        && dec.is_none_or(digitos);
    let x = if milhar { t.replace('.', "") } else { t.to_owned() }.replace(',', ".");
    let zeros = x.bytes().take_while(|c| *c == b'0').count();
    let tira =
        if x[zeros..].starts_with(|c: char| c.is_ascii_digit()) { zeros } else { zeros.saturating_sub(1) };
    let x = &x[tira..];
    if x.contains('.') {
        let x = x.trim_end_matches('0');
        x.strip_suffix('.').unwrap_or(x).to_owned()
    } else {
        x.to_owned()
    }
}

pub fn palavras(t: &str) -> Vec<Palavra> {
    let c: Vec<(usize, char)> = t.char_indices().collect();
    let pos = |i: usize| c.get(i).map_or(t.len(), |x| x.0);
    let ch = |i: usize| c.get(i).map(|x| x.1);
    let marca = |x: char| ('\u{300}'..='\u{36f}').contains(&x);
    let mut r: Vec<Palavra> = vec![];
    let (mut sep, mut i) = (String::new(), 0);
    while i < c.len() {
        let (x, de) = (c[i].1, i);
        let (w, num);
        if x.is_alphabetic() {
            while ch(i).is_some_and(|y| y.is_alphabetic() || marca(y)) {
                i += 1;
            }
            (w, num) = (limpa(&t[pos(de)..pos(i)]), false);
        } else if x.is_ascii_digit() {
            while ch(i).is_some_and(|y| {
                y.is_ascii_digit()
                    || (matches!(y, '.' | ',') && ch(i + 1).is_some_and(|z| z.is_ascii_digit()))
            }) {
                i += 1;
            }
            (w, num) = (numero(&t[pos(de)..pos(i)]), true);
        } else if "½¼¾%<>≤≥".contains(x) {
            i += 1;
            let f = match x {
                '½' => Some("0.5"),
                '¼' => Some("0.25"),
                '¾' => Some("0.75"),
                _ => None,
            };
            (w, num) = (f.map_or_else(|| x.to_string(), str::to_owned), f.is_some());
        } else {
            i += 1;
            let espaco = |y: Option<char>| y.is_none_or(char::is_whitespace);
            // O traço com espaço dos dois lados separa; o de "10-20" não.
            let traco = matches!(x, '-' | '\u{2013}' | '\u{2014}')
                && espaco(de.checked_sub(1).and_then(&ch))
                && espaco(ch(i));
            sep.push(if traco { '\u{2014}' } else { x });
            continue;
        }
        let alta = x.is_uppercase();
        nova(&mut r, w, num, &std::mem::take(&mut sep), alta, pos(de), pos(i));
    }
    r
}
fn nova(r: &mut Vec<Palavra>, w: String, num: bool, sep: &str, alta: bool, de: usize, ate: usize) {
    let sep = sep.replace("\r\n", "\n").replace(['\r', '\u{2028}', '\u{2029}'], "\n");
    let linhas = sep.matches('\n').count();
    let s: String = sep.chars().filter(|c| *c == '\n' || !c.is_whitespace()).collect();
    let sozinho = r.len() < 2;
    let v = |x: &Palavra| x.t.parse::<f64>().unwrap_or(f64::NAN);
    let marca = r.last().is_some_and(|a| {
        a.num
            && (a.li
                || sozinho
                || a.s.contains([':', ';', '.', '('])
                || (s.starts_with(['.', ')']) && r.iter().any(|x| x.rot && x.num && v(x) == v(a) - 1.)))
            && s.starts_with(['.', ')', 'º', '°', '-'])
            && v(a) < 31.
            && v(a).fract() == 0.
            && !num
            && !(a.t == "5" && s == "-" && cinco(&w))
    });
    if let (true, Some(a)) = (marca, r.last_mut()) {
        a.rot = true;
    }
    let a = r.last();
    let curta = |x: &str| {
        x.is_empty()
            || (x.chars().count() == 1
                && x.starts_with(|c: char| c.is_ascii_lowercase() && !"dgh".contains(c)))
    };
    let ponto = s.contains('.')
        && !(s == "." && a.is_some_and(|a| L.abrevia.tem(&a.t)) && !alta && linhas == 0)
        && !(s == "."
            && sep == "."
            && !alta
            && !L.condicoes.tem(&w)
            && (w.chars().count() < 3 || curta(a.map_or("", |a| a.t.as_str()))));
    let p = Palavra {
        num,
        fr: a.is_none() || linhas > 0 || s.contains([';', '!', '?']) || ponto || marca,
        li: a.is_none() || linhas > 0 || (marca && a.is_some_and(|a| a.li)),
        bl: linhas > 1,
        rot: false,
        alta,
        de,
        ate,
        t: w,
        s,
    };
    r.push(p);
}

/* ---------- os rótulos ---------- */
/// O que se vem dizendo, e o que cada remédio é.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum D {
    Solta,
    Conduta,
    Orienta,
    Usa,
    Conta,
    Alergia,
    Parou,
    Nega,
    Exame,
    Pensou,
    Outro,
    Manda,
    Fraco,
    Troca,
    Cita,
    Cuidado,
    Muda,
    Assunto,
    Item,
    Ref,
    Pergunta,
}
impl D {
    /// O nome da classe, como a tela o conhece.
    pub fn nome(self) -> &'static str {
        match self {
            D::Usa => "usa",
            D::Conta => "conta",
            D::Alergia => "alergia",
            D::Parou => "parou",
            D::Nega => "nega",
            D::Exame => "exame",
            D::Pensou => "pensou",
            D::Outro => "outro",
            D::Cuidado => "cuidado",
            D::Muda => "muda",
            D::Assunto => "assunto",
            _ => "cita",
        }
    }
}
const ROTULO: &[(D, &str)] = &[
    (
        D::Usa,
        "medicamentos em uso|medicacoes em uso|medicacao em uso|remedios em uso|remedio em uso|meds em uso|med em uso|muc|mua|em uso|em uso de|uso atual|uso previo|usos|em uso continuo|medicacao de uso continuo|medicacoes de uso continuo|medicamentos de uso continuo|remedios de uso continuo|uso cronico|faz uso|faz uso de|medicacao atual|medicacoes atuais|medicacao habitual|medicacao previa|medicacoes previas|remedios que toma|o que toma|ja usa|ja toma|toma|usa|manter|mantenho|mantidos|mantido|sem mudancas|sem mudanca|sem alteracoes|sem alteracao|mesma medicacao em uso",
    ),
    (
        D::Conta,
        "hma|hda|qp|qpd|hpp|hp|ap|am|hf|hfam|af|ef|exame fisico|exame|exames|lab|labs|laboratorio|s|o|a|subjetivo|objetivo|avaliacao|hd|id|impressao|hipotese|hipoteses|hipotese diagnostica|historia|antecedentes|antecedentes pessoais|ros|anamnese|evolucao|resultados|ja usou|usou|tratamento previo|tratamentos previos|queixa",
    ),
    (
        D::Outro,
        "medicacoes da familia|medicacao da familia|medicamentos da familia|remedios da familia|medicacoes da mae|medicacoes do pai",
    ),
    (
        D::Alergia,
        "alergia|alergias|ram|rams|alergico a|alergica a|alergias medicamentosas|reacoes adversas|reacao adversa",
    ),
    (
        D::Conduta,
        "cd|cds|conduta|condutas|plano|p|receita|receituario|rx|rp|prescricao|prescrevo|prescrito|uso oral|uso interno|uso externo|uso topico|uso ocular|uso nasal|uso inalatorio|uso injetavel|uso vaginal|mesma medicacao|mesmas medicacoes|mesma receita|repito receita|repito a receita|repito|renovo|renovo receita|renovo a receita|renovacao|renovacao de receita|iniciar|inicio|tratamento|orientacoes|conduta e orientacoes",
    ),
];
static ROTULOS: LazyLock<HashMap<&str, D>> =
    LazyLock::new(|| ROTULO.iter().flat_map(|(d, v)| v.split('|').map(|x| (x, *d))).collect());
/// Os títulos das notas antigas, sozinhos na linha.
fn titulo(w: &str) -> Option<D> {
    match w {
        "queixa" | "exame" => Some(D::Conta),
        "orientacoes" => Some(D::Orienta),
        _ => None,
    }
}

/// De que parte da consulta é cada palavra, e onde a conduta começa.
fn partes(t: &mut [Palavra]) -> (Vec<D>, Option<usize>) {
    let mut parte = vec![];
    let (mut base, mut agora, mut so_na_linha, mut conduta, mut cabeca) =
        (D::Solta, D::Solta, false, None, usize::MAX);
    let mut i = 0;
    while i < t.len() {
        if t[i].li && so_na_linha {
            (agora, so_na_linha) = (base, false);
        }
        // A linha em branco acaba com a lista, menos a que vem logo depois da cabeça.
        if t[i].bl && agora != base && i != cabeca {
            agora = base;
        }
        let x = &t[i];
        let uma = x.t.chars().count() == 1 && x.alta && t.get(i + 1).is_some_and(|d| d.s.starts_with(':'));
        let mut achou = None;
        if x.fr || uma || (i > 0 && t[i - 1].rot) {
            for k in (1..=5).rev() {
                let Some(v) = t.get(i..i + k) else { continue };
                if v[1..].iter().any(|y| y.fr || y.s.contains([',', ':', '('])) {
                    continue;
                }
                let d = t.get(i + k);
                let nome = v.iter().map(|y| y.t.as_str()).collect::<Vec<_>>().join(" ");
                let qual = ROTULOS.get(nome.as_str()).copied().filter(|_| nome.chars().count() > 1 || x.alta);
                let (so, dois) = (x.li && d.is_none_or(|d| d.li), d.is_some_and(|d| d.s.starts_with(':')));
                if let (false, true, Some(q)) = (dois, so, titulo(&nome)) {
                    achou = Some((q, k));
                    break;
                }
                let sem_dois = um(&nome, "cd|rx|rp|conduta|receita|muc|prescricao|receituario");
                if let Some(q) = qual.filter(|_| {
                    dois || (sem_dois && x.li && d.is_none_or(|d| !d.fr || d.li)) || (k > 1 && so)
                }) {
                    achou = Some((q, k));
                    break;
                }
            }
        }
        if let Some((qual, k)) = achou {
            for x in &mut t[i..i + k] {
                x.rot = true;
                parte.push(qual);
            }
            let na_linha = t.get(i + k).is_some_and(|d| !d.li);
            if let Some(d) = t.get_mut(i + k) {
                d.fr = true;
            }
            cabeca = i + k;
            if qual == D::Conduta {
                (base, agora, so_na_linha) = (D::Conduta, D::Conduta, false);
                conduta = conduta.or(Some(i));
            } else {
                (agora, so_na_linha) = (qual, na_linha);
            }
            i += k;
            continue;
        }
        parte.push(agora);
        // "Suspender:" e a lista embaixo.
        if t.get(i + 1).is_some_and(|d| d.li && d.s.starts_with(':')) {
            let desde = |f: fn(&Palavra) -> bool| (0..=i).rev().find(|h| *h == 0 || f(&t[*h])).unwrap_or(0);
            let mut st = anda(t, desde(|x| x.fr), i + 1, (D::Solta, -1, false)).0;
            // "Suspender hoje. Estes dois:": a cabeça é a linha inteira.
            if st == D::Solta {
                let l = anda(t, desde(|x| x.li), i + 1, (D::Solta, -1, false)).0;
                if matches!(l, D::Parou | D::Nega) {
                    st = l;
                }
            }
            if st != D::Solta {
                agora = if matches!(st, D::Manda | D::Fraco) { D::Conduta } else { st };
                (so_na_linha, cabeca) = (false, i + 1);
            }
        }
        i += 1;
    }
    (parte, conduta)
}

/* ---------- o que a frase vem dizendo ---------- */
type Fala = (D, isize, bool);
/// Anda da palavra `a` até antes de `b`. Devolve o que se vem dizendo, onde se disse, e se é de outra pessoa.
#[allow(clippy::too_many_lines, clippy::cognitive_complexity)] // Uma regra por linha, na ordem em que valem.
fn anda(t: &[Palavra], a: usize, b: usize, de: Fala) -> Fala {
    let (mut st, mut onde, mut parente) = de;
    let w_em = |i: usize| t.get(i).map_or("", |x| x.t.as_str());
    for j in a..b {
        let x = &t[j];
        if x.num || x.rot {
            continue;
        }
        let w = x.t.as_str();
        let (p, pp, n) = (w_em(j.wrapping_sub(1)), w_em(j.wrapping_sub(2)), w_em(j + 1));
        let livre = !x.fr;
        let meio = "foi|vou|quero|e|se|me|deve|devo|pode|precisa|necessario|ha|houve|iniciei|achei|faz|fez|esta|mais|quis|quer|aceita|aceitou|deseja|consegue|conseguiu";
        let nega =
            livre && (L.nega.tem(p) || (L.nega.tem(pp) && !t[j - 1].fr && !L.manda.tem(p) && um(p, meio)));
        let aqui = isize::try_from(j).unwrap_or(isize::MAX);
        macro_rules! poe {
            ($x:expr) => {
                (st, onde) = ($x, aqui)
            };
        }
        if L.parente.tem(w) && !L.parente_conta.tem(n) && !um(p, "para|pra|a|oriento|orientei") {
            parente = true;
        } else if nega && L.nao_deu.tem(w) {
            poe!(D::Parou);
        } else if (nega && (L.manda.tem(w) || L.usa.tem(w) || L.conta.tem(w) || um(w, "uso|necessario")))
            || L.nega_verbo.tem(w)
        {
            poe!(D::Nega);
        } else if L.alergia.tem(w)
            || (um(w, "reacao|reacoes")
                && um(
                    n,
                    "a|ao|aos|alergica|alergico|alergicas|alergicos|adversa|adverso|adversas|adversos|com",
                ))
        {
            poe!(D::Alergia);
        } else if L.troca.tem(w) {
            poe!(D::Troca);
        } else if st == D::Troca && L.por.tem(w) {
            poe!(D::Manda);
        } else if um(w, "lugar|vez") && um(p, "no|em") && um(n, "de|do|da|des|dos|das") {
            poe!(D::Parou);
        } else if L.para.tem(w) {
            // "Suspender se a pressão cair" é jeito de tomar, não é parar agora.
            let jeito = acaba(w, "er|ar|pare|am|a")
                && !acaba(w, "ada|ado|oda|odo")
                && ((um(p, "se|caso|depois|apos|ate|quando") && st != D::Solta)
                    || L.condicoes.tem(n)
                    || um(n, "em|apos|depois|ao|antes"));
            let agora = st;
            poe!(if jeito { agora } else { D::Parou });
        } else if w == "uso" {
            if um(p, "em|faz|fazendo|continua|segue|fazia|fez")
                || (n == "continuo" && w_em(j + 2) == "de" && livre == (p == "em"))
            {
                poe!(if um(p, "fazia|fez") { D::Conta } else { D::Usa });
            }
        } else if L.usa.tem(w) {
            let solto = t.get(j + 1).is_none_or(|d| d.fr || d.s.contains([',', ';', ')']));
            if !um(w, "continuo|continua") || (p != "uso" && !solto) {
                poe!(if p == "parar" || (p == "de" && pp.starts_with("par")) { D::Parou } else { D::Usa });
            }
        } else if um(w, "tomar|usar|uso") && (um(p, "apos|ao") || (p == "de" && um(pp, "depois|antes"))) {
            poe!(D::Conta);
        } else if L.manda.tem(w) && !(livre && um(w, "receita|receitas")) {
            // "Talvez iniciar", "não usar": quem decide é a palavra de antes. "Mantenho X e inicio Y": são duas decisões.
            let perto = |n: isize| onde >= aqui - n;
            if acaba(w, "ar|er|ir") && (st == D::Pensou || (st == D::Nega && perto(3))) {
                continue;
            }
            let feito = acaba(w, "ado|ada|ados|adas|ido|ida|idos|idas|ito|ita|itos|itas");
            if feito && st == D::Conta && perto(2) {
                continue;
            }
            (st, onde) = (if L.manda_fraco.tem(w) { D::Fraco } else { D::Manda }, aqui);
        } else if L.pensou.tem(w) {
            poe!(D::Pensou);
        } else if L.exame.tem(w) {
            poe!(D::Exame);
        } else if L.conta.tem(w) {
            if !(w == "apos" && matches!(st, D::Manda | D::Fraco | D::Solta | D::Usa)) {
                (st, onde) = (D::Conta, aqui);
            }
        } else if w == "sem" && livre {
            poe!(D::Nega);
        }
    }
    (st, onde, parente)
}

/* ---------- o que se mede ---------- */
/// Os nomes de remédio que se conhecem.
pub trait Nomes {
    fn tem(&self, nome: &str) -> bool;
    fn junto(&self, nomes: &[String]) -> bool;
    fn nunca_so(&self, nome: &str) -> bool;
}
static VAZIA: LazyLock<Palavra> =
    LazyLock::new(|| Palavra { s: "\n".into(), fr: true, li: true, bl: true, ..Palavra::default() });
#[derive(Debug, Clone, Copy, Default)]
#[allow(clippy::struct_excessive_bools)] // São sete perguntas independentes sobre o mesmo pedaço.
struct Tem {
    dose: bool,
    ritmo: bool,
    prazo: bool,
    quando: bool,
    cond: bool,
    algo: bool,
}
struct Regua<'a> {
    t: Vec<Palavra>,
    n: &'a dyn Nomes,
}
#[allow(clippy::cast_possible_truncation)]
impl Regua<'_> {
    fn x(&self, i: usize) -> &Palavra {
        self.t.get(i).unwrap_or(&VAZIA)
    }
    fn w(&self, i: usize) -> &str {
        self.t.get(i).map_or("", |x| x.t.as_str())
    }
    /// A palavra que vem `n` antes.
    fn antes(&self, i: usize, n: usize) -> &str {
        i.checked_sub(n).map_or("", |k| self.w(k))
    }
    /// O número que começa aqui, escrito em algarismo ou por extenso. Devolve onde acaba; zero se não há.
    fn valor(&self, i: usize) -> usize {
        if self.x(i).num {
            return i + 1;
        }
        let mut j = i;
        while let Some(v) = extenso(self.w(j)).filter(|_| j == i || !self.x(j).fr) {
            let junta = self.w(j + 1) == "e" && v >= 20. && extenso(self.w(j + 2)).is_some_and(|y| v > y);
            j += if junta { 2 } else { 1 };
        }
        if j > i { j } else { 0 }
    }
    fn quanto(&self, i: usize) -> f64 {
        if self.x(i).num { self.w(i).parse().unwrap_or(0.) } else { extenso(self.w(i)).unwrap_or(0.) }
    }
    /// "500 mg", "875/125 mg", "1,2 milhão UI", "250 mg/5 ml", "50": o tamanho. Zero se não há, ou se é por quilo ou por dia.
    #[allow(clippy::too_many_lines)]
    fn tamanho(&self, i: usize, insulina: bool) -> usize {
        let j = i + usize::from(self.w(i) == "de");
        let x = self.x(j);
        if x.fr && j > 0 && !self.x(j - 1).rot {
            return 0;
        }
        if x.s.contains([',', ';', '('])
            && !(x.s == "," && L.massas.tem(self.w(j + 1)) && !L.doses.tem(self.w(j + 1)))
        {
            return 0;
        }
        let v = self.valor(j);
        if v == 0 {
            return 0;
        }
        let por_extenso = !x.num;
        let (mut k, mut milhar) = (v, false);
        if L.milhares.tem(self.w(k)) && self.x(k).s.is_empty() {
            k += 1;
            milhar = true;
        }
        if self.w(k) == "de" && milhar {
            k += 1;
        }
        let volume = |w: &str| um(w, "ml|g|dose|gota|jato|l");
        if L.massas.tem(self.w(k))
            && !self.x(k).s.contains([',', ';', '/'])
            && !(por_extenso && self.w(k).chars().count() < 4)
        {
            if insulina && self.w(k) == "ui" {
                return 0;
            }
            let d = self.x(k + 1);
            if d.s == "/" && um(&d.t, "kg|m|dia|d|dl|sem|semana|h|hora") {
                return 0;
            }
            if d.s == "/" && d.num && volume(self.w(k + 2)) {
                return k + 3;
            }
            if d.s == "/" && volume(&d.t) {
                return k + 2;
            }
            if um(&d.s, "/|+") && d.num {
                let f = if L.massas.tem(self.w(k + 2)) { k + 3 } else { k + 2 };
                return if self.x(f).s == "/" && self.w(f + 1) == "ml" { f + 2 } else { f };
            }
            return k + 1;
        }
        if milhar {
            return k;
        }
        let (a, d) = (self.quanto(j), self.x(v));
        if !por_extenso && um(&d.s, "/|+") && d.num {
            let b: f64 = d.t.parse().unwrap_or(0.);
            let com_massa = L.massas.tem(self.w(v + 1)) && self.x(v + 1).s.is_empty();
            let fim = if com_massa { v + 2 } else { v + 1 };
            #[allow(clippy::float_cmp)] // Os dois são o que está escrito.
            let dois = a != b
                && (com_massa
                    || self.dose(v + 1) > 0
                    || a >= 32.
                    || b >= 32.
                    || d.t.contains('.')
                    || self.w(j).contains('.'))
                && !um(self.w(v + 1), "h|hs|x")
                && self.x(v + 1).s != "/";
            return if d.s == "+" || dois { fim } else { 0 };
        }
        let n: f64 = self.w(j).parse().unwrap_or(f64::NAN);
        if d.s == "/"
            || (d.s == "-" && d.num)
            || (L.doses.tem(&d.t) && !(d.t == "dose" && self.w(v + 1) == "unica"))
            || (L.tempos.tem(&d.t) && !(d.t == "noite" && n > 1.))
            || um(&d.t, "x|vez|vezes|cada|de|kg|cm|bpm|mmhg|ano|anos|litro|litros|l|pontos|aninhos")
            || (d.t == "em" && self.valor(v + 1) > 0)
            || (d.t == "a"
                && (self.w(v + 1) == "cada"
                    || self.w(v + 1).bytes().all(|c| c.is_ascii_digit()) && !self.w(v + 1).is_empty()))
        {
            return 0;
        }
        if por_extenso {
            return if a >= 25. && !d.fr && (extenso(&d.t).is_some() || d.num || um(&d.t, "a|ao|pela|de")) {
                v
            } else {
                0
            };
        }
        if a >= 10. || self.w(j).contains('.') { v } else { 0 }
    }
    /// De quanto em quanto tempo.
    fn ritmo(&self, i: usize) -> usize {
        let (a, b, c) = (self.x(i), self.x(i + 1), self.x(i + 2));
        let v_de = |x: &Palavra| x.t.parse::<f64>().unwrap_or(f64::NAN);
        if a.num
            && b.s == "/"
            && b.num
            && v_de(a) <= 24.
            && (a.t == b.t || (um(&c.t, "h|hs") && v_de(b) <= 24.))
        {
            return if um(&c.t, "h|hs|hr|hrs|horas") { i + 3 } else { i + 2 };
        }
        if a.num && um(&b.t, "h|hs|horas") && c.s == "/" && c.num {
            return if um(self.w(i + 3), "h|hs|horas") { i + 4 } else { i + 3 };
        }
        if a.num && b.num && b.s == "-" && c.num && c.s == "-" && [a, b, c].iter().all(|x| v_de(x) <= 4.) {
            return i + 3;
        }
        let v = self.valor(i);
        if v > 0 && self.w(v) == "em" && self.valor(v + 1) > 0 {
            let u = self.valor(v + 1);
            if L.tempos.tem(self.w(u)) {
                return u + 1;
            }
            if self.w(v + 1) == self.w(i) {
                return u;
            }
        }
        if v > 0
            && um(self.w(v), "x|vez|vezes")
            && !(self.w(v) == "x" && self.x(v + 1).num && self.x(v).ate == self.x(v + 1).de)
        {
            let mut k = v + 1;
            if um(self.w(k), "ao|por|na|no|a|p|cada") && !self.x(k).fr {
                k += 1;
            }
            return if L.tempos.tem(self.w(k)) && !self.x(k).fr { k + 1 } else { v + 1 };
        }
        if a.t == "cada" {
            let u = if self.valor(i + 1) > 0 { self.valor(i + 1) } else { i + 1 };
            if L.tempos.tem(self.w(u)) || L.momentos.tem(self.w(u)) {
                return u + 1;
            }
        }
        if um(&a.t, "por|ao|a") && um(&b.t, "dia|semana|mes") && !b.fr {
            return i + 2;
        }
        if a.s.ends_with('/') && um(&a.t, "dia|d|sem|semana|mes") {
            return i + 1;
        }
        0
    }
    /// "1 comprimido", "meio cp", "2 jatos", "dose única".
    fn dose(&self, i: usize) -> usize {
        let (a, b) = (self.x(i), self.x(i + 1));
        if a.t == "du" {
            return i + 1;
        }
        if a.t == "dose" && um(&b.t, "unic|unica") {
            return i + 2;
        }
        if um(&a.t, "meio|meia|metade") {
            return if L.doses.tem(&b.t) { i + 2 } else { 0 };
        }
        let v_de = |x: &Palavra| x.t.parse::<f64>().unwrap_or(f64::NAN);
        if a.num && b.s == "/" && b.num && v_de(b) <= 4. && v_de(a) < v_de(b) {
            return if L.doses.tem(self.w(i + 2)) { i + 3 } else { 0 };
        }
        let v = self.valor(i);
        if v > 0 && L.doses.tem(self.w(v)) && !self.x(v).fr && !self.x(v).s.contains([',', ';', ':']) {
            v + 1
        } else {
            0
        }
    }
    /// "por 7 dias", "14 dias", "uso contínuo".
    fn prazo(&self, i: usize) -> usize {
        if self.w(i) == "uso" && self.w(i + 1) == "continuo" {
            return i + 2;
        }
        let v = self.valor(i);
        if v == 0 || !L.prazos.tem(self.w(v)) || self.x(v).fr || !self.x(v).s.is_empty() {
            return 0;
        }
        let passado = "ha|a|faz|aos|ultimos|dos|cada|em|apos|daqui|dia|dias";
        if um(self.antes(i, 1), passado) || self.x(i).s == "/" { 0 } else { v + 1 }
    }
    fn tem(&self, a: usize, b: usize) -> Tem {
        let mut r = Tem::default();
        for i in a..b.min(self.t.len()) {
            let w = self.w(i);
            r.ritmo = r.ritmo || self.ritmo(i) > 0;
            r.dose = r.dose || self.dose(i) > 0;
            r.prazo = r.prazo || self.prazo(i) > 0;
            r.quando = r.quando
                || w == "conforme"
                || (!L.sais.tem(w) && L.momentos.tem(w) && !w.starts_with("contin"))
                || (um(w, "as|a") && self.x(i + 1).num && um(self.w(i + 2), "h|hs|horas"));
            r.cond = r.cond || L.condicoes.tem(w);
        }
        r.algo = r.dose || r.ritmo || r.prazo || r.quando || r.cond;
        r
    }
    /// O nome conhecido mais comprido que começa aqui. Zero se não há.
    fn sabido(&self, i: usize) -> usize {
        let a = self.x(i);
        let do_nome = a.t == "5" && self.x(i + 1).s == "-" && cinco(self.w(i + 1));
        if (a.num && !do_nome) || a.rot || a.t.is_empty() {
            return 0;
        }
        let (mut fim, mut um_, mut dois) = (0, String::new(), String::new());
        for k in i..i + 6 {
            let x = self.x(k);
            if k > i && (x.fr || x.rot || !um(&x.s, "|-|+|.")) {
                break;
            }
            let d = self.x(k + 1);
            let curto = x.t.chars().count() == 3 && x.t != "vit";
            let t = if k == i && !d.t.is_empty() && !d.fr && curto == d.num { troca(&x.t) } else { &x.t };
            if k == i || self.x(k - 1).ate == x.de {
                um_.push_str(t);
                dois.push_str(t);
            } else {
                um_.push_str(if x.s.contains(['-', '+']) { &x.s } else { " " });
                um_.push_str(t);
                dois.push(' ');
                dois.push_str(t);
            }
            let sabe = |n: &str| {
                n.chars().count() > 2
                    && (self.n.tem(n) || L.nomes.tem(n) || (L.insulinas.tem(n) && (n != "regular" || a.alta)))
            };
            if sabe(&um_) || sabe(&dois) {
                fim = k + 1;
            }
        }
        fim
    }
    fn algum(&self, a: usize, b: usize, f: impl Fn(&str) -> bool) -> bool {
        (a..b).any(|k| f(self.w(k)))
    }
}

/* ---------- o remédio no texto ---------- */
#[derive(Debug, Clone)]
struct Nome {
    /// Com o que vem antes: "1 comprimido de", "pomada de".
    q: usize,
    i: usize,
    /// Fim do nome com o tamanho.
    f: usize,
    sabe: bool,
    tam: bool,
    /// "De 50 para 75": o que era.
    muda: Option<(usize, usize)>,
    comida: bool,
    nomes: Vec<String>,
}
#[derive(Clone, Copy)]
struct Tamanho {
    f: usize,
    tam: bool,
    muda: Option<(usize, usize)>,
}
fn entre(r: &Regua, i: usize, n: usize) -> String {
    let mut t = String::new();
    for k in i..n {
        if k > i && r.x(k - 1).ate != r.x(k).de {
            t.push(' ');
        }
        t.push_str(if k == i { troca(r.w(k)) } else { r.w(k) });
    }
    t
}
fn qualifica(r: &Regua, mut j: usize) -> usize {
    for _ in 0..9 {
        let (x, d) = (r.x(j), r.x(j + 1));
        // "Puran T4", "Vitamina D3": a letra e o número são do nome.
        if x.num
            && j > 0
            && r.x(j - 1).ate == x.de
            && r.w(j - 1).chars().count() < 3
            && !L.massas.tem(r.w(j - 1))
        {
            j += 1;
            continue;
        }
        let uma = x.t.chars().count() == 1;
        if uma
            && !x.fr
            && x.s.is_empty()
            && d.num
            && d.de == x.ate
            && !L.vias.tem(&x.t)
            && !um(&x.t, "x|a|e|o|h|d")
        {
            j += 2;
            continue;
        }
        if x.fr || x.num || !(x.s.is_empty() || x.s == "-") {
            break;
        }
        if x.t == "de" && L.sais.tem(&d.t) && d.s.is_empty() {
            j += 2;
            continue;
        }
        let marca = L.marcas_de.tem(&x.t)
            && (x.t.chars().count() > 2 || x.alta || d.num)
            && !(L.doses.tem(&x.t) && j > 0 && r.dose(j - 1) > 0);
        if !(L.sais.tem(&x.t) || marca) {
            break;
        }
        j += 1;
    }
    j
}
/// O tamanho depois do nome, também quando muda: "de 50 para 75 mcg".
fn com_tamanho(r: &Regua, j: usize, ins: bool) -> Tamanho {
    let para = |k: usize| {
        let sim = um(r.w(k), "para|pra") || (r.w(k) == "p" && r.x(k + 1).s == "/");
        if sim { r.tamanho(k + 1, ins) } else { 0 }
    };
    if r.w(j) == "de" && r.valor(j + 1) > 0 {
        let mut k = r.valor(j + 1);
        if L.massas.tem(r.w(k)) {
            k += 1;
        }
        if para(k) > 0 {
            return Tamanho { f: para(k), tam: true, muda: Some((j, k + 1)) };
        }
    }
    if para(j) > 0 {
        return Tamanho { f: para(j), tam: true, muda: Some((j, j + 1)) };
    }
    let t = r.tamanho(j, ins);
    Tamanho { f: if t > 0 { t } else { j }, tam: t > 0, muda: None }
}
#[allow(clippy::too_many_lines)]
fn acha(r: &Regua, i: usize) -> Option<Nome> {
    let mut p = i;
    let u = if r.w(i) == "metade" && r.w(i + 1) == "de" {
        r.valor(i + 2)
    } else if um(r.w(i), "meio|meia") {
        i + 1
    } else {
        r.valor(i)
    };
    if u > 0 && (L.doses.tem(r.w(u)) || L.massas.tem(r.w(u))) {
        let k = if r.w(u + 1) == "e" && um(r.w(u + 2), "meio|meia") { u + 3 } else { u + 1 };
        if um(r.w(k), "de|do") {
            p = k + 1;
        }
    }
    if p == i && r.x(i).num && r.sabido(i) == 0 {
        return None;
    }
    if L.sais.tem(r.w(p)) && um(r.w(p + 1), "de|do") && r.sabido(p + 2) > 0 && r.sabido(p) == 0 {
        p += 2;
    }
    let mut n = r.sabido(p);
    if n == 0 && L.formas_de.tem(r.w(p)) {
        let k = p + if um(r.w(p + 1), "de|do|da") { 2 } else { 1 };
        n = r.sabido(k);
        if n > 0 && !r.x(k).fr && r.x(k).s.is_empty() {
            p = k;
        } else {
            n = 0;
        }
    }
    // "Se vit D < 20": é o que se mediu.
    if n == 0 || um(r.w(n), "<|>|≤|≥") {
        return None;
    }
    let (so, ins) = (n - p == 1 && L.comida.tem(r.w(p)), L.insulinas.tem(r.w(p)));
    let mut j = qualifica(r, n);
    let mut nomes = vec![entre(r, p, n)];
    let mut m = com_tamanho(r, j, ins);
    loop {
        // Dois num remédio só: "losartana + hctz 50/12,5", "amoxicilina com clavulanato".
        let x = r.x(m.f);
        let colado = x.s == "-" && x.de == r.x(m.f - 1).ate + 1 && !r.x(m.f - 1).num;
        let sinal = um(&x.s, "+|/") || (colado && r.sabido(m.f) > 0);
        let cola = x.s.is_empty() && !x.num && !m.tam && m.f == j;
        let palavra = !sinal && x.s.is_empty() && um(&x.t, "com|e");
        // "Formoterol budesonida 12/400", "Diosmina hesperidina 450/50": dois nomes seguidos são um remédio só.
        if !x.fr && cola && !palavra {
            let o = r.sabido(m.f);
            let u = match o {
                0 if qualquer(&x.t) || x.t.chars().count() < 4 => break,
                0 => m.f + 1,
                o => o,
            };
            let t = com_tamanho(r, qualifica(r, u), false);
            if o == 0 && !t.tam && !(x.alta && (r.dose(u) > 0 || r.ritmo(u) > 0)) {
                break;
            }
            nomes.push(entre(r, m.f, u));
            (j, m) = (u, t);
            continue;
        }
        if x.fr || !(sinal || palavra) {
            break;
        }
        let mut k = m.f + usize::from(palavra);
        if L.sais.tem(r.w(k)) && um(r.w(k + 1), "de|do") {
            k += 2;
        }
        let o = r.sabido(k);
        if o > 0 {
            let mut todos = nomes.clone();
            todos.push(entre(r, k, o));
            let par = r.n.junto(&todos);
            let jj = qualifica(r, o);
            let t = com_tamanho(r, jj, false);
            let dual = t.tam
                && if r.x(t.f - 1).num {
                    r.x(t.f - 1).s.contains(['/', '+'])
                } else {
                    t.f > 1 && um(&r.x(t.f - 2).s, "/|+")
                };
            let junta = if palavra && x.t == "e" {
                par && !m.tam && (todos.iter().any(|y| r.n.nunca_so(y)) || dual)
            } else if palavra {
                par && (!m.tam || t.tam)
            } else {
                !m.tam || (par && t.tam)
            };
            if !junta {
                break;
            }
            nomes = todos;
            (j, m) = (jj, Tamanho { f: t.f, tam: t.tam || m.tam, muda: t.muda.or(m.muda) });
            continue;
        }
        let uma = x.t.chars().count() == 1 && x.t.starts_with(|c: char| c.is_ascii_lowercase());
        if !sinal || m.tam || x.num || (x.t.chars().count() < 3 && !uma) {
            break;
        }
        // "Amoxi+clav 875/125", "dimenidrinato+piridoxina 50/10": o segundo a lista não traz.
        let t = com_tamanho(r, qualifica(r, m.f + 1), false);
        if !t.tam && x.t.chars().count() > 1 {
            break;
        }
        nomes.push(x.t.clone());
        (j, m) = (m.f + 1, t);
    }
    // "Ureia 40" é exame. "Cálcio 500 mg" e "soro 200 ml" são para tomar.
    let comida = so && nomes.len() == 1;
    let par = r.x(m.f).s == "+" && r.sabido(m.f) > 0;
    let medida = m.tam
        && L.massas.tem(r.w(m.f - 1))
        && (r.w(m.f - 1) != "%" || L.formas_de.tem(r.w(m.f)) || r.tem(m.f, m.f + 3).ritmo);
    if comida && !par && !medida && r.dose(m.f) == 0 {
        return None;
    }
    let sal = p > i + 1 && um(r.w(p - 1), "de|do") && L.sais.tem(r.w(p - 2));
    Some(Nome {
        q: i,
        i: if sal { p - 2 } else { p },
        f: m.f,
        sabe: true,
        tam: m.tam,
        muda: m.muda,
        comida,
        nomes,
    })
}
/// Palavra da prescrição ou da conversa: não é nome de remédio.
fn qualquer(w: &str) -> bool {
    [
        &L.nao_nome,
        &L.cuidado,
        &L.sinais,
        &L.queixas,
        &L.outro,
        &L.manda,
        &L.usa,
        &L.conta,
        &L.para,
        &L.troca,
        &L.nega,
        &L.nega_verbo,
        &L.alergia,
        &L.pensou,
        &L.exame,
        &L.parente,
        &L.corrige,
        &L.cola,
        &L.doses,
        &L.massas,
        &L.vias,
        &L.momentos,
        &L.condicoes,
        &L.acao,
        &L.cronico,
        &L.tempos,
        &L.segue,
        &L.segue_fraco,
        &L.corpo,
        &L.comeca,
        &L.junto_de,
        &L.alheio,
    ]
    .iter()
    .any(|l| l.tem(w))
        || extenso(w).is_some()
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Forca {
    Nao,
    Fraco,
    Forte,
}
/// O nome que a lista não tem. Só no começo do pedaço, e com o tamanho ou o jeito de tomar logo depois.
#[allow(clippy::too_many_lines)]
fn novo(r: &Regua, i: usize, ate: usize, mandado: Forca) -> Option<Nome> {
    if L.formas_de.tem(r.w(i)) {
        let k = i + if um(r.w(i + 1), "de|do") { 2 } else { 1 };
        if !r.x(k).fr && r.x(k).s.is_empty() {
            return novo(r, k, ate, mandado).map(|m| Nome { q: i, ..m });
        }
    }
    let a = r.x(i);
    let tamanho = a.t.chars().count();
    if a.num
        || (tamanho < 4 && !(a.alta && tamanho > 2))
        || qualquer(&a.t)
        || L.formas_de.tem(&a.t)
        || (L.comida.tem(&a.t) && !r.tem(i + 1, ate).algo)
    {
        return None;
    }
    let feito = |f: usize, tam: bool, muda, nomes| {
        Some(Nome { q: i, i, f, sabe: false, tam, muda, comida: false, nomes })
    };
    for j in i + 1..=ate.min(i + 5) {
        let m = com_tamanho(r, qualifica(r, j), L.insulinas.tem(&a.t));
        let x = r.x(j);
        let o = r.sabido(j);
        if o > 0 {
            // "Sacubitril/valsartana 49/51": a lista só conhece o segundo.
            let c = com_tamanho(r, qualifica(r, o), false);
            let dois = (o + 1..c.f).any(|k| r.x(k).num && r.x(k - 1).num && r.x(k).s == "/");
            let junto = j == i + 1 && c.tam && (um(&x.s, "/|+") || (x.s.is_empty() && dois));
            return if junto { feito(c.f, true, None, vec![entre(r, i, j), entre(r, j, o)]) } else { None };
        }
        if m.tam {
            let t = m.f;
            let un = L.massas.tem(r.w(t - 1)) || t - j > 1;
            let q = r.tem(t, ate.min(t + 4));
            let sim = un || m.muda.is_some() || q.ritmo || q.quando || q.dose;
            return if sim { feito(t, true, m.muda, vec![entre(r, i, j)]) } else { None };
        }
        // "Vou passar Davi para a Dra. Marina": é gente.
        if j == i + 1 && mandado != Forca::Nao && um(&x.t, "para|pra|pro|a|ao") && !r.tem(j, ate).algo {
            return None;
        }
        let toma = |k: usize| r.dose(k) > 0 || r.ritmo(k) > 0;
        if (toma(j) || (x.t == "de" && toma(j + 1))) && j < ate {
            let p = r.tem(j, ate);
            let via = r.algum(j, ate, |w| L.vias.tem(w) || w == "unica");
            let sim = (p.dose && (p.ritmo || p.quando || p.prazo || p.cond || via))
                || (mandado != Forca::Nao && p.algo)
                || (L.marcas_de.tem(r.w(j - 1)) && p.ritmo);
            return if sim { feito(j, false, None, vec![entre(r, i, j)]) } else { None };
        }
        let estranha = x.t.chars().count() > 1 && qualquer(&x.t) && !L.marcas_de.tem(&x.t) && x.t != "de";
        if j >= ate || x.fr || x.num || !(x.s.is_empty() || um(&x.s, "-|+|/")) || estranha {
            let p = r.tem(j, ate);
            let pede = L.forte.tem(&x.t) && a.alta && p.ritmo && p.prazo;
            let fraco = mandado == Forca::Fraco && !a.alta && !(L.forte.tem(&x.t) || p.ritmo);
            if !pede && (mandado == Forca::Nao || fraco) {
                return None;
            }
            let so = if j - i == 1 || L.marcas_de.tem(r.w(i + 1)) { j.min(i + 2) } else { i + 1 };
            return feito(so, false, None, vec![entre(r, i, so)]);
        }
    }
    None
}

/* ---------- o que sai ---------- */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lugar {
    pub de: usize,
    pub ate: usize,
}
#[derive(Debug, Clone)]
pub struct Corte {
    pub de: usize,
    pub ate: usize,
    /// Onde o nome está.
    pub ini: usize,
    pub fim: usize,
    pub nome: String,
    /// O que o papel leva.
    pub como: String,
    /// O pedaço inteiro, como foi escrito.
    pub trecho: String,
    leva: Vec<Lugar>,
}
#[derive(Debug, Clone)]
pub struct Fora {
    pub de: usize,
    pub ate: usize,
    pub classe: D,
    pub trecho: String,
    pub itens: Vec<Corte>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Porque {
    NaoSei,
    Corrige,
    DeQuem,
    Todos,
    Ou,
}
impl Porque {
    pub fn nome(self) -> &'static str {
        match self {
            Porque::NaoSei => "nao_sei",
            Porque::Corrige => "corrige",
            Porque::DeQuem => "de_quem",
            Porque::Todos => "todos",
            Porque::Ou => "ou",
        }
    }
}
#[derive(Debug, Clone)]
pub struct Pergunta {
    pub de: usize,
    pub ate: usize,
    pub porque: Porque,
    pub trecho: String,
    pub itens: Vec<Corte>,
}
#[derive(Debug, Default)]
pub struct Cortado {
    pub itens: Vec<Corte>,
    pub fora: Vec<Fora>,
    pub perguntas: Vec<Pergunta>,
    /// Começos e fins de pedaço: a receita presa a um deles continua presa.
    pub cortes: Vec<usize>,
}

/* ---------- o corte ---------- */
#[derive(Debug, Clone)]
struct Dito {
    n: Nome,
    /// A frase dele.
    a: usize,
    b: usize,
    st: D,
    onde: isize,
    parente: bool,
    lista: bool,
    /// Colado no remédio de antes, e ninguém conhece.
    lado: bool,
    /// Onde o pedaço dele começa e acaba.
    de: usize,
    ate: usize,
    desde: usize,
    /// Onde começa o que vai para o papel antes do nome, ou o próprio nome.
    antes: usize,
    destino: D,
    /// A condição entre dois remédios: até onde ela vai.
    duvida: Option<usize>,
    rabo: Option<(usize, usize)>,
}
/// Começa outra coisa aqui: vírgula, parêntese, "e", "mais".
fn pedaco(x: &Palavra) -> bool {
    x.fr || x.s.contains([',', ';', ':', '(', '+', '•', '|', '\u{2014}']) || L.liga.tem(&x.t)
}
struct Mesa<'a> {
    t: &'a str,
    r: Regua<'a>,
    parte: Vec<D>,
    conduta: Option<usize>,
    frases: Vec<(usize, usize)>,
}
/// O que muda de um corte para outro na hora de escrever: começo, fim e o que se soma no fim.
#[derive(Clone, Copy, Default)]
struct Mais {
    antes: Option<usize>,
    ate: Option<usize>,
}

impl Mesa<'_> {
    fn corrige(&self, i: usize) -> usize {
        if L.corrige.tem(self.r.w(i)) {
            i + 1
        } else if L.corrige_dois.tem(&format!("{} {}", self.r.w(i), self.r.w(i + 1))) && !self.r.x(i + 1).fr {
            i + 2
        } else {
            0
        }
    }
    fn sem_cola(&self, mut c: usize, e: usize) -> usize {
        let r = &self.r;
        while c < e && {
            let w = r.w(c);
            r.x(c).rot
                || [&L.cola, &L.liga, &L.manda, &L.troca, &L.por].iter().any(|l| l.tem(w))
                || (L.liga_dose.tem(w) && L.cola.tem(r.w(c + 1)))
        } {
            c += 1;
        }
        c
    }
    fn outro_assunto(&self, c: usize, e: usize, dentro: bool) -> Option<D> {
        let r = &self.r;
        let h = self.sem_cola(c, e);
        if h >= e {
            return None;
        }
        let w = r.w(h);
        let resto = |l: &Lista| r.algum(h, e, |w| l.tem(w));
        if L.acao.tem(w) && !L.condicoes.tem(w) && L.outro.tem(r.w(h + 1)) {
            return Some(D::Outro);
        }
        if dentro && !L.cuidado.tem(w) {
            return (L.corta_dentro.tem(w) || L.corta_dentro.tem(r.w(c))).then_some(D::Outro);
        }
        if L.condicoes.tem(w) {
            return if resto(&L.acao) || r.tem(h + 1, e).dose {
                None
            } else if resto(&L.cuidado) && !dentro {
                Some(D::Cuidado)
            } else {
                resto(&L.outro).then_some(D::Outro)
            };
        }
        if r.w(c).starts_with("orient")
            && um(r.w(c + 1), "tomar|usar|aplicar|passar|nao|sobre")
            && resto(&L.momentos)
        {
            return None;
        }
        let n = r.w(h + 1);
        if w.starts_with("repet") && (L.sinais.tem(n) || L.exame.tem(n) || L.outro.tem(n)) {
            return Some(D::Outro);
        }
        if L.cuidado.tem(w)
            && !(dentro && !r.tem(h, e).algo && !comeca(w, "lavag|gelo|compress|diet|fisio|exerc|hidrat"))
        {
            return Some(D::Cuidado);
        }
        if L.outro.tem(w) || L.exame.tem(w) || (L.sinais.tem(w) && (h + 1..e).any(|k| r.x(k).num)) {
            return Some(D::Outro);
        }
        (!dentro && L.queixas.tem(w)).then_some(D::Outro)
    }
    /// "Início amanhã", "De estômago vazio", "Guardar na geladeira": é o modo de tomar, sem dose nem horário.
    fn modo(&self, a: usize, b: usize) -> bool {
        let r = &self.r;
        if r.x(a).bl
            || r.x(a).rot
            || !(2..=14).contains(&(b - a))
            || r.algum(a + usize::from(L.comeca.tem(r.w(a))), b, |w| {
                alheia(w) && !L.junto_de.tem(w) && w != "apos"
            })
        {
            return false;
        }
        // "Inicio se insônia, naproxeno": aí é o verbo do próximo.
        (L.comeca.tem(r.w(a)) && !L.condicoes.tem(r.w(a + 1)))
            || (um(r.w(a), "com|de|em|na|no|ao|sem|sempre|longe|junto")
                && r.algum(a, b, |w| L.junto_de.tem(w)))
    }
    /// A frase seguinte ainda fala do mesmo remédio.
    fn continua(&self, a: usize, b: usize) -> bool {
        let r = &self.r;
        if self.modo(a, b) {
            return true;
        }
        if r.x(a).bl || r.x(a).rot || b - a > 40 || self.outro_assunto(a, b, false).is_some() {
            return false;
        }
        if self.corrige(a) > 0 {
            return true;
        }
        let (w, p) = (r.w(a), r.tem(a, b));
        let algum = |l: &Lista| r.algum(a, b, |w| l.tem(w));
        if r.dose(a) > 0 || r.ritmo(a) > 0 || r.prazo(a) > 0 || L.vias.tem(w) {
            return true;
        }
        // "…; ter, qui, sáb, dom meio comprimido": são os outros dias do mesmo remédio.
        let dias = "seg|ter|qua|qui|sex|sab|dom|segunda|terca|quarta|quinta|sexta|sabado|domingo";
        if um(w.strip_suffix('s').unwrap_or(w), dias) && (p.dose || (a + 1 < b && r.x(a + 1).s == ",")) {
            return true;
        }
        let diz = p.dose || p.ritmo || p.quando || p.prazo;
        if L.segue.tem(w) {
            return if L.condicoes.tem(w) {
                algum(&L.acao) || diz || (b - a < 7 && !algum(&L.outro))
            } else {
                let com = "alimento|agua|leite|comida|estomago|sol|alcool|dirigir|rosto|olho|intervalo";
                p.algo || algum(&L.acao) || r.algum(a, b, |w| comeca(w, com)) || b - a < 5
            };
        }
        L.segue_fraco.tem(w) && diz && !algum(&L.sinais) && !algum(&L.queixas) && !algum(&L.conta)
    }
    /// "Não tomar com álcool e azitromicina…": o começo da frase ainda é do remédio de antes.
    fn cauda(&self, a: usize, c: usize) -> bool {
        let r = &self.r;
        let (w, p, age) = (r.w(a), r.tem(a, c), r.algum(a, c, |w| L.acao.tem(w)));
        if r.x(a).bl || r.x(a).rot || self.outro_assunto(a, c, false).is_some() {
            return false;
        }
        if self.modo(a, c) {
            return true;
        }
        if !L.segue.tem(w) {
            return L.segue_fraco.tem(w) && p.dose && (p.ritmo || p.quando || p.prazo);
        }
        if L.condicoes.tem(w) {
            age || p.dose
        } else {
            p.algo || (c - a > 1 && (age || w.starts_with("max")))
        }
    }
    /// Os começos de pedaço entre `a` e `b`.
    fn pedacos(&self, a: usize, b: usize) -> Vec<usize> {
        let r = &self.r;
        (a..=b.min(r.t.len().wrapping_sub(1)))
            .filter(|k| *k < r.t.len())
            .filter(|k| {
                pedaco(r.x(*k))
                    && !(*k > a && L.liga.tem(r.w(*k - 1)) && !r.x(*k).s.contains([',', ';', '(']))
            })
            .collect()
    }
    fn comeco_do_pedaco(&self, mut i: usize, a: usize) -> usize {
        while i > a && !pedaco(self.r.x(i)) {
            i -= 1;
        }
        i
    }
    fn fim_do_pedaco(&self, mut i: usize, b: usize) -> usize {
        while i < b && !(pedaco(self.r.x(i)) && !L.liga.tem(self.r.w(i))) {
            i += 1;
        }
        i
    }
    fn nega_diz(&self, a: usize, b: usize, de: Fala) -> Fala {
        anda(&self.r.t, a, b, de)
    }

    /// Quem está em cada frase, e o que ela vem dizendo.
    fn acha_todos(&mut self) -> Vec<Dito> {
        let mut ditos: Vec<Dito> = vec![];
        let mut mandava = false;
        for (a, b) in self.frases.clone() {
            let r = &self.r;
            let n = r.t.len();
            let pergunta = if b < n { r.x(b).s.starts_with('?') } else { self.t.trim_end().ends_with('?') };
            let parte_a = self.parte[a];
            let solta = (D::Solta, -1, false);
            let mut f: Fala =
                if matches!(parte_a, D::Conduta | D::Orienta) { solta } else { (parte_a, -1, false) };
            let herda = r.x(a).s.contains(';') && mandava;
            let (mut no_nome, mut ultimo, mut achou) = ((f.0, f.1), None::<usize>, 0);
            let mut i = a;
            while i < b {
                let x = r.x(i);
                if x.rot {
                    i += 1;
                    continue;
                }
                let aqui = isize::try_from(i).unwrap_or(isize::MAX);
                // "…, não tomar com álcool, e prednisolona": o aviso de um não governa o próximo.
                if ultimo.is_none() && i > a && !ditos.is_empty() && pedaco(x) && self.cauda(a, i) {
                    (f, no_nome) = (solta, (D::Solta, -1));
                }
                let depois = ultimo.is_some_and(|u| f.1 >= isize::try_from(u).unwrap_or(isize::MAX));
                if depois && aqui > f.1 + 1 && pedaco(x) && matches!(f.0, D::Nega | D::Parou) {
                    (f.0, f.1) = no_nome;
                }
                let (st, onde) = (f.0, usize::try_from(f.1).ok());
                let limpo = i == self.sem_cola(self.comeco_do_pedaco(i, a), b);
                let forca = onde.filter(|o| *o < i && !(achou > 0 && L.forte.tem(r.w(*o)))).filter(|o| {
                    (matches!(st, D::Manda | D::Fraco)
                        || (st == D::Parou && *o == i - 1)
                        || (matches!(st, D::Usa | D::Conta | D::Alergia) && x.alta))
                        && self.sem_cola(o + 1, i) == i
                });
                let forca = match forca {
                    Some(o) if matches!(st, D::Manda | D::Parou) && !comeca(r.w(o), "trat|inici") => {
                        Forca::Forte
                    }
                    Some(_) => Forca::Fraco,
                    None => Forca::Nao,
                };
                // "AAS e fulanol por 12 meses": o nome que ninguém conhece, colado no que se conhece, não entra na frase dele.
                let lado = ultimo.is_some_and(|u| {
                    if i == u { x.s.contains([',', '+']) } else { i == u + 1 && L.liga.tem(r.w(u)) }
                }) && matches!(st, D::Solta | D::Manda | D::Fraco)
                    && !acaba(r.w(i), "ar|er|ir|au|eu|iu|ou|ndo")
                    && !x.fr;
                let m = acha(r, i)
                    .or_else(|| if lado { novo(r, i, b, Forca::Forte) } else { None })
                    .or_else(|| {
                        let lista = (self.parte[i] == D::Conduta || herda) && forca == Forca::Nao;
                        if limpo || forca != Forca::Nao {
                            novo(r, i, b, if lista { Forca::Fraco } else { forca })
                        } else {
                            None
                        }
                    })
                    .filter(|m| m.f <= b);
                if let Some(m) = m {
                    (no_nome, ultimo, i) = ((f.0, f.1), Some(m.f), m.f);
                    ditos.push(Dito {
                        a,
                        b,
                        st: if pergunta { D::Pensou } else { st },
                        onde: f.1,
                        parente: f.2,
                        lista: achou > 0,
                        lado: lado && !m.sabe,
                        de: 0,
                        ate: 0,
                        desde: 0,
                        antes: m.q,
                        destino: D::Item,
                        duvida: None,
                        rabo: None,
                        n: m,
                    });
                    achou += 1;
                } else {
                    f = self.nega_diz(i, i + 1, f);
                    i += 1;
                }
            }
            // "MUC: losartana. Prescrevo amoxicilina…": mandou, a lista do que já toma acabou.
            let verbo = usize::try_from(f.1).map_or("", |o| r.w(o));
            if achou > 0 && L.manda.tem(verbo) && !L.manda_fraco.tem(verbo) {
                for x in b..n {
                    if r.x(x).bl || r.x(x).rot || !matches!(self.parte[x], D::Usa | D::Conta) {
                        break;
                    }
                    self.parte[x] = D::Conduta;
                }
            }
            mandava = herda || matches!(f.0, D::Manda | D::Fraco);
        }
        ditos
    }

    /// Onde `n` começa, sabendo que `de` é o primeiro lugar possível.
    fn comeco(&self, n: &mut Dito, de: usize, depois_de_outro: bool) {
        let r = &self.r;
        let q = n.n.q;
        let ps: Vec<usize> = self.pedacos(de, q);
        let c = ps.last().copied().unwrap_or(q);
        let (mut corte, mut papel) = (c, self.sem_cola(c, q));
        let onde = usize::try_from(n.onde).ok();
        let verbo = onde.is_some_and(|o| {
            o >= c
                && o < q
                && self.sem_cola(o, q) >= q
                && !r.algum(c, o, |w| L.condicoes.tem(w))
                && !r.tem(c, q).algo
        });
        if papel >= q || verbo {
            papel = q;
            // "…, se dor, dipirona": a condição está entre dois remédios.
            if let Some(y) = ps.iter().rev().find(|k| **k < q && self.sem_cola(**k, q) < q).copied() {
                let h = self.sem_cola(y, q);
                let cond = L.condicoes.tem(r.w(h))
                    || (um(r.w(y), "para|em") && um(r.w(y + 1), "dor|febre|caso|crise|crises"));
                if cond
                    && !r.tem(h + 1, q).dose
                    && !r.tem(h, q).ritmo
                    && !r.algum(h, q, |w| L.acao.tem(w) && !L.manda.tem(w))
                {
                    let e = L.liga.tem(r.w(y)) || L.liga.tem(r.antes(y, 1));
                    let manda = (h + 1..q).any(|k| r.x(k).s.contains([',', ':']) && L.manda.tem(r.w(k)));
                    corte = if L.liga.tem(r.antes(y, 1)) && y > de { y - 1 } else { y };
                    papel = if L.condicoes.tem(r.w(h)) { h } else { y };
                    if depois_de_outro && !r.x(y).fr && !e && !manda {
                        n.duvida = Some(q);
                    }
                }
            }
        }
        // "Tomar às oito e às vinte horas enalapril": o jeito de tomar veio antes do nome.
        if let Some(o) = onde.filter(|o| !depois_de_outro && *o >= de && L.forte.tem(r.w(*o)))
            && self.sem_cola(o + 1, q) < papel
            && (r.tem(o + 1, q).algo || (o..q).any(|k| r.valor(k) > 0))
            && !r.algum(de, o, |w| L.condicoes.tem(w))
        {
            papel = o + 1;
        }
        n.de = de.max(corte.min(papel));
        n.desde = if depois_de_outro { n.de } else { de };
        n.antes = papel;
    }

    fn tem_nome(ditos: &[Dito], a: usize, b: usize) -> bool {
        ditos.iter().any(|d| d.n.i >= a && d.n.i < b && d.destino != D::Ref)
    }
    /// Nada separa o remédio da frase que começa em `a`.
    fn ligado(&self, ditos: &[Dito], b: usize, a: usize) -> bool {
        let mut e = b;
        for (x, y) in &self.frases {
            if *x == e && e < a {
                if Self::tem_nome(ditos, *x, *y) || !self.continua(*x, *y) {
                    return false;
                }
                e = *y;
            }
        }
        e == a
    }

    /// O nome é aviso do remédio de antes, e não um remédio a mais.
    fn so_aviso(&self, ant: &Dito, d: &Dito) -> bool {
        let r = &self.r;
        let com = |w: &str| um(w, "com|junto|misturar|associar|combinar|enquanto");
        ant.a != d.a
            && ant.b <= d.a
            && !r.x(d.a).bl
            && !d.n.tam
            && um(r.antes(d.n.q, 1), "com|junto|misturar|associar|enquanto|o|a")
            && (d.a..d.n.q).all(|k| {
                let w = r.w(k);
                L.nega.tem(w) || L.acao.tem(w) || com(w) || um(w, "ao|mesmo|tempo|usar|o|a")
            })
            && r.algum(d.a, d.n.q, com)
    }

    /// Até onde vai cada um. Devolve a ordem dos que têm pedaço próprio.
    fn separa(&self, ditos: &mut [Dito]) -> Vec<usize> {
        let r = &self.r;
        let mut fila: Vec<usize> = vec![];
        for n in 0..ditos.len() {
            let mut d = ditos[n].clone();
            let Some(ant) = fila.last().copied() else {
                self.comeco(&mut d, ditos[n].a, false);
                d.ate = d.b;
                ditos[n] = d;
                fila.push(n);
                continue;
            };
            let (af, aa, ab) = (ditos[ant].n.f, ditos[ant].a, ditos[ant].b);
            if self.so_aviso(&ditos[ant], &d) {
                ditos[n].destino = D::Ref;
                continue;
            }
            let q = d.n.q;
            if aa == d.a {
                let c = self.pedacos(af, q).into_iter().rfind(|k| *k > af || pedaco(r.x(*k)));
                let tem = d.n.tam || r.tem(d.n.f, self.fim_do_pedaco(d.n.f, d.b)).algo;
                let h = c.map_or(af, |c| self.sem_cola(c, q));
                let perto = r.antes(q, if um(r.antes(q, 1), "de|do|da|o|a|e|ao|com") { 2 } else { 1 });
                let dependente = L.condicoes.tem(r.w(h))
                    || um(
                        r.w(h),
                        "enquanto|antes|depois|apos|durante|junto|longe|intervalo|dia|dias|hora|horas|nao",
                    )
                    || um(perto, "antes|depois|apos|longe|junto");
                let parte_do_outro = match c {
                    None => self.sem_cola(af, q) < q,
                    Some(_) => h < q && dependente && !matches!(d.st, D::Nega | D::Parou | D::Alergia),
                };
                // "Enquanto usar o naproxeno", "2 dias após parar varfarina": o nome é parte do jeito de tomar do outro.
                if !tem && parte_do_outro {
                    ditos[n].destino = D::Ref;
                    continue;
                }
                self.comeco(&mut d, if c.is_none() { q } else { af }, true);
                if c.is_none() {
                    // Sem nada que separe, a ligação é do segundo: "intercalar com cetoprofeno".
                    let mut k = q;
                    while k > af && {
                        let w = r.w(k - 1);
                        L.cola.tem(w)
                            || governa(w)
                            || comeca(w, "junto|associad|intercal|altern|lugar")
                            || um(w, "vez|em|no|sem")
                    } {
                        k -= 1;
                    }
                    d.de = k;
                    d.antes = k.max(self.sem_cola(k, q).min(q));
                }
                d.de = d.de.max(af);
                ditos[ant].ate = d.de;
            } else {
                // O começo desta frase ainda é do remédio de antes?
                let c = if self.ligado(ditos, ab, d.a) {
                    self.pedacos(d.a + 1, q).into_iter().find(|k| self.cauda(d.a, *k))
                } else {
                    None
                };
                let (a, outro) = c.map_or((d.a, false), |c| (c, true));
                self.comeco(&mut d, a, outro);
                if outro {
                    (ditos[ant].ate, ditos[ant].b) = (d.de, d.de);
                }
            }
            d.ate = d.b;
            ditos[n] = d;
            fila.push(n);
        }
        self.estica(ditos, &fila);
        fila
    }
    /// As frases que continuam, e o assunto que muda dentro da frase.
    fn estica(&self, ditos: &mut [Dito], fila: &[usize]) {
        let r = &self.r;
        for (k, n) in fila.iter().enumerate() {
            let prox = fila.get(k + 1).map(|p| ditos[*p].a);
            let (a, b, f, mut ate) = (ditos[*n].a, ditos[*n].b, ditos[*n].n.f, ditos[*n].ate);
            let limite = match prox {
                Some(p) if p == a => ate,
                Some(p) => p,
                None => r.t.len(),
            };
            // "Dipirona 500 mg e repouso": o cuidado não é jeito de tomar.
            if f < ate
                && pedaco(r.x(f))
                && self.outro_assunto(f, self.fim_do_pedaco(f + 1, ate), false) == Some(D::Cuidado)
            {
                ate = f;
            } else {
                let corta = |c: &usize| {
                    *c > f && self.outro_assunto(*c, self.fim_do_pedaco(c + 1, ate), true).is_some()
                };
                if let Some(c) = self.pedacos(f, ate - 1).into_iter().find(corta) {
                    ate = c;
                }
            }
            if ate >= b && prox != Some(a) {
                for (x, y) in &self.frases {
                    if *x < b || *x >= limite || *x != ate {
                        continue;
                    }
                    if Self::tem_nome(ditos, *x, *y) || !self.continua(*x, *y) {
                        break;
                    }
                    ate = *y;
                }
            }
            ditos[*n].ate = ate;
        }
    }

    /// O que cada um é.
    #[allow(clippy::too_many_lines, clippy::cognitive_complexity)] // Uma regra por bloco, na ordem em que valem.
    fn decide(&self, d: &Dito) -> D {
        let r = &self.r;
        let (q, f, i) = (d.n.q, d.n.f, d.n.i);
        let fim_f = d.ate.min(d.b);
        let (p, pq) = (r.tem(f, d.ate), r.tem(d.de, q));
        let onde = usize::try_from(d.onde).ok();
        let rabo = |l: &dyn Fn(&str) -> bool| (f..fim_f).find(|k| l(r.w(*k)));
        let narra = {
            let h = self.sem_cola(self.comeco_do_pedaco(q, d.de), q);
            h < q
                && ![&L.condicoes, &L.liga_dose, &L.liga_tempo].iter().any(|l| l.tem(r.w(h)))
                && d.antes < q
                && !um(r.w(d.antes), "para|em")
        };
        let preso = p.prazo && !p.cond;
        let parte = self.parte[i];
        let mut st = d.st;
        if d.lado && !(d.n.tam && p.algo) {
            return D::Pergunta;
        }
        // "Xarelto 20 com o jantar": parece remédio, e a lista não conhece.
        let medido = d.n.muda.is_some() || L.massas.tem(r.antes(f, 1));
        if !d.n.sabe && !medido && !p.dose && !p.ritmo && !p.prazo && d.n.tam && parte != D::Conduta {
            return D::Pergunta;
        }
        let separado = onde.is_some_and(|o| d.lista || (o + 1..q).any(|k| r.x(k).s.contains([',', ':'])));
        if d.parente && matches!(st, D::Usa | D::Conta | D::Solta) && !(st == D::Solta && p.prazo) {
            return D::Outro;
        }
        // "Receitado amoxicilina… pela UPA": não é de hoje.
        let feito = onde.is_some_and(|o| acaba(r.w(o), "ado|ada|ados|adas|ito|ita|itos|itas"));
        let fora = rabo(&|w| L.fora_daqui.tem(w));
        if feito && fora.is_some_and(|k| um(r.antes(k, 1), "pelo|pela|no|na|do|da")) {
            return D::Conta;
        }
        // "…1 comprimido à noite, suspender", "…não usar mais": a última palavra manda.
        let mut ult = fim_f.saturating_sub(1);
        while ult > f && (!pedaco(r.x(ult)) || (r.w(ult) == "mais" && r.x(ult).s.is_empty())) {
            ult -= 1;
        }
        if ult > f && matches!(st, D::Solta | D::Usa | D::Fraco | D::Manda) {
            let u = if L.nega.tem(r.w(ult)) { ult } else { self.sem_cola(ult, fim_f) };
            // "…20 mg por 3 dias e parar" é o fim do esquema.
            if u + 1 == fim_f && L.para.tem(r.w(u)) && !L.liga.tem(r.w(ult)) && !r.tem(f, ult).prazo {
                return D::Parou;
            }
            if L.nega.tem(r.w(u))
                && fim_f - u < 4
                && um(r.w(u + 1), "usar|tomar|iniciar")
                && (u + 2 == fim_f || um(r.w(u + 2), "mais|hoje|ainda|agora"))
            {
                return D::Nega;
            }
        }
        if let Some(e) = rabo(&|w| L.nega.tem(w)) {
            let k = e + 1 + usize::from(um(r.w(e + 1), "e|esta|foi|ha"));
            if comeca(r.w(k), "indicad|recomendad|necessari") && !r.tem(f, e).cond {
                return D::Nega;
            }
        }
        let k = rabo(&|w| L.para.tem(w) || L.nega.tem(w) || L.conta.tem(w) || w == "sem" || L.usa.tem(w));
        if let Some(k) = k.filter(|_| matches!(st, D::Solta | D::Usa | D::Fraco)) {
            let (w, n, a) = (r.w(k), r.w(k + 1), r.antes(k, 1));
            let antes = r.tem(f, k);
            let cond = r.algum(f, k, |w| L.condicoes.tem(w))
                || L.condicoes.tem(n)
                || um(a, "em|e|ate|depois")
                || (r.x(k + 1).num && L.para.tem(w));
            let jeito = "tomar|usar|passar|ultrapass|exced|mastig|part|abr|dirig|beb|misturar|suspend|interromp|parar|repet|engol|deitar|pular";
            if L.para.tem(w) && !cond && !antes.algo {
                st = D::Parou;
            } else if L.nega.tem(w) && !antes.algo && !cond && !comeca(n, jeito) {
                st = D::Nega;
            } else if (w == "sem" && um(n, "melhora|resposta|sucesso|efeito|resultado|alivio|controle"))
                || (L.conta.tem(w)
                    && !comeca(w, "apos|risco|melhora|ultim|historia|efeito|dado|feit|upa")
                    && !(antes.ritmo && antes.prazo && w == "piora"))
            {
                st = D::Conta;
            } else if (!um(w, "continuo|continua") && L.usa.tem(w) && !antes.algo)
                || (a == "em" && w == "uso")
            {
                st = D::Usa;
            }
        }
        if rabo(&|w| w == "uso").is_some_and(|k| r.antes(k, 1) == "em") {
            st = D::Usa;
        }
        if rabo(&|w| um(w, "ontem|passada|passado")).is_some() && matches!(st, D::Solta | D::Usa) {
            st = D::Conta;
        }
        let condicao = L.condicoes.tem(r.w(d.antes));
        // "Se não melhorar, trocar por azitromicina": é plano para depois, quem diz se entra é a pessoa.
        let caso = (d.antes..q.min(d.antes + 2)).any(|k| L.condicoes.tem(r.w(k)));
        if st == D::Manda && onde.is_some_and(|o| o > d.de && L.por.tem(r.w(o))) && caso {
            return D::Pergunta;
        }
        let sim = |c: bool, a: D, b: D| if c { a } else { b };
        match st {
            D::Usa => sim(preso, D::Pergunta, D::Usa),
            D::Parou | D::Troca => sim(separado && preso, D::Pergunta, D::Parou),
            D::Nega | D::Alergia | D::Exame | D::Conta | D::Pensou => {
                let duvida =
                    (separado && (preso || (p.ritmo && st != D::Conta))) || (onde.is_none() && preso);
                sim(duvida, D::Pergunta, st)
            }
            D::Outro => D::Outro,
            D::Manda | D::Fraco => {
                let medida = condicao && r.algum(d.antes, q, |w| L.laboratorio.tem(w));
                if st == D::Fraco || medida {
                    if medida && d.antes < q && !(p.ritmo && (p.dose || p.prazo)) {
                        return D::Pergunta;
                    }
                    return sim(d.n.tam || p.algo || pq.dose, D::Item, D::Pergunta);
                }
                sim(d.n.sabe || d.n.tam || p.algo || !narra, D::Item, D::Pergunta)
            }
            _ => {
                let toma = p.dose || p.ritmo || p.quando || p.prazo || pq.dose || (p.cond && d.n.tam);
                let usa = sim(toma || d.n.tam, D::Usa, D::Cita);
                let de_exame = L.em_exame.tem(troca(r.w(i)));
                if d.n.comida && !toma {
                    return D::Exame;
                }
                if parte != D::Conduta && self.conduta.is_some_and(|c| c > i) && !p.prazo {
                    return usa;
                }
                if narra {
                    return if toma { D::Pergunta } else { sim(d.n.tam, D::Usa, D::Cita) };
                }
                if parte == D::Orienta {
                    return D::Pergunta;
                }
                if parte == D::Conduta {
                    return D::Item;
                }
                if r.algum(d.a, q, |w| L.cronico.tem(w)) && !p.prazo && !p.cond {
                    return usa;
                }
                if !toma && !d.n.tam && !(p.cond && d.n.sabe) {
                    if de_exame && r.x(f).num {
                        return D::Exame;
                    }
                    return sim(d.antes == q && f >= d.b && q == d.a && r.x(d.a).li, D::Pergunta, D::Cita);
                }
                sim(d.n.tam && !toma && de_exame && !L.massas.tem(r.antes(f, 1)), D::Exame, D::Item)
            }
        }
    }

    /* as palavras viram pedaços do texto */
    fn pedaco_de(&self, a: usize, mut b: usize) -> Option<Lugar> {
        let r = &self.r;
        while b > a && {
            let w = r.w(b - 1);
            r.x(b - 1).rot || (L.liga.tem(w) && !(w == "mais" && L.forte.tem(r.antes(b, 2))))
        } {
            b -= 1;
        }
        (b > a).then(|| Lugar { de: r.x(a).de, ate: r.x(b - 1).ate })
    }
    /// Fecha o parêntese que abriu dentro do pedaço.
    fn fecha(&self, l: Lugar) -> Lugar {
        let (s, resto) = (&self.t[l.de..l.ate], &self.t[l.ate..]);
        let n = resto.len() - resto.trim_start_matches([' ', '\t']).len();
        if resto[n..].starts_with(')') && s.matches('(').count() > s.matches(')').count() {
            return Lugar { de: l.de, ate: l.ate + n + 1 };
        }
        l
    }
    /// O pedaço numa linha só. A quebra de linha vira ponto quando o que vem começa coisa nova.
    fn numa_linha(&self, l: Lugar) -> String {
        let c: Vec<char> = self.t[l.de..l.ate].chars().collect();
        let (mut r, mut i) = (String::new(), 0);
        while i < c.len() {
            if !c[i].is_whitespace() {
                r.push(c[i]);
                i += 1;
                continue;
            }
            let ini = i;
            while i < c.len() && c[i].is_whitespace() {
                i += 1;
            }
            let quebra = c[ini..i].contains(&'\n')
                && ini > 0
                && (c[ini - 1].is_alphabetic() || c[ini - 1].is_ascii_digit() || c[ini - 1] == ')')
                && c.get(i).is_some_and(|x| x.is_uppercase() || x.is_ascii_digit());
            r.push_str(if quebra { ". " } else { " " });
        }
        r.trim().to_owned()
    }
    fn junta(&self, v: &[Lugar]) -> String {
        let mut r = String::new();
        for (k, l) in v.iter().enumerate() {
            if k > 0 {
                if !r.ends_with(['.', ';']) {
                    r.push(if self.t[..l.de].trim_end().ends_with(',') { ',' } else { '.' });
                }
                r.push(' ');
            }
            r.push_str(&self.numa_linha(*l));
        }
        r
    }
    /// "…com placas e febre vou prescrever amoxicilina": o que se contou antes do verbo não é do remédio, e fica para a
    /// conta do fim.
    fn inicio(&self, d: &Dito, antes: usize) -> usize {
        let (r, mut c) = (&self.r, antes);
        let so_liga = |w: &str| L.cola.tem(w) || L.liga.tem(w) || L.nega.tem(w) || governa(w);
        while c > d.de && so_liga(r.w(c - 1)) {
            c -= 1;
        }
        if c <= d.de {
            return d.de.min(antes);
        }
        let (p, v) = (r.tem(d.de, c), &r.t[d.de..c]);
        let alheio = v.iter().any(|x| L.queixas.tem(&x.t) || L.sinais.tem(&x.t) || L.exame.tem(&x.t));
        let conta = !p.dose && !p.ritmo && !p.quando && !p.cond && (alheio || !v.iter().any(|x| x.num));
        if conta { c } else { d.de }
    }
    fn faz(&self, d: &Dito, mais: Mais) -> Corte {
        let r = &self.r;
        let (q, i, nf) = (d.n.q, d.n.i, d.n.f);
        let (antes, ate) = (mais.antes.unwrap_or(d.antes), mais.ate.unwrap_or(d.ate));
        let forma = antes == q && q < i && L.formas_de.tem(r.w(q));
        let a0 = if forma { q } else { i };
        // "Clonazepam 2 mg para meio comprimido": o papel diz quanto tomar.
        let f = if um(r.w(nf), "para|pra") && r.dose(nf + 1) > 0 { nf + 1 } else { nf };
        let inteiro = antes < i && !forma;
        let corpo = self.pedaco_de(if inteiro { antes } else { f }, ate);
        let antigo = d.n.muda.filter(|_| corpo.is_some() && inteiro).and_then(|m| self.pedaco_de(antes, m.0));
        let novo = antigo.and(d.n.muda).and_then(|m| self.pedaco_de(m.1, ate));
        let rabo = d.rabo.and_then(|(a, b)| self.pedaco_de(a, b));
        let corpo = novo.or_else(|| corpo.map(|c| self.fecha(c)));
        let leva: Vec<Lugar> = [antigo, corpo, rabo].into_iter().flatten().collect();
        let como = match antigo {
            Some(a) if novo.is_some() => format!("{} {}", self.junta(&[a]), self.junta(&leva[1..])),
            _ => self.junta(&leva),
        };
        let nome = match d.n.muda {
            Some((de, para)) => {
                format!("{} {}", &self.t[r.x(a0).de..r.x(de - 1).ate], &self.t[r.x(para).de..r.x(nf - 1).ate])
            }
            None => self.t[r.x(a0).de..r.x(nf - 1).ate].to_owned(),
        };
        let fim = d.ate.max(ate).max(d.rabo.map_or(0, |x| x.1));
        let de = if d.destino == D::Item { self.inicio(d, antes) } else { d.de.min(antes) };
        let l = self.fecha(Lugar { de: r.x(de).de, ate: r.x(fim - 1).ate });
        Corte {
            de: l.de,
            ate: l.ate,
            ini: r.x(a0).de,
            fim: r.x(nf - 1).ate,
            nome: nome.split_whitespace().collect::<Vec<_>>().join(" "),
            como,
            trecho: self.t[l.de..l.ate].to_owned(),
            leva,
        }
    }
}

/// "5-FU", "5-ASA": o número é do nome, não da lista.
fn cinco(w: &str) -> bool {
    um(w, "fu|asa")
}
/// O verbo que diz o que se faz com o nome que vem depois.
fn governa(w: &str) -> bool {
    [
        &L.manda,
        &L.usa,
        &L.conta,
        &L.para,
        &L.troca,
        &L.nega_verbo,
        &L.alergia,
        &L.pensou,
        &L.exame,
        &L.parente,
    ]
    .iter()
    .any(|l| l.tem(w))
}

/// O texto cortado: o que é para tomar, o que ficou fora com o motivo, e o que precisa de resposta.
pub fn corta(texto: &str, n: &dyn Nomes) -> Cortado {
    let mut t = palavras(texto);
    let (parte, conduta) = partes(&mut t);
    let comecos: Vec<usize> = (0..t.len()).filter(|i| *i == 0 || t[*i].fr).collect();
    let frases = comecos
        .iter()
        .enumerate()
        .map(|(k, a)| (*a, comecos.get(k + 1).copied().unwrap_or(t.len())))
        .collect();
    let mut m = Mesa { t: texto, r: Regua { t, n }, parte, conduta, frases };
    let mut ditos = m.acha_todos();
    let fila = m.separa(&mut ditos);
    for k in &fila {
        ditos[*k].destino = m.decide(&ditos[*k]);
        // O que não vai ao papel aparece com a palavra que diz por quê: "não tomar mais omeprazol".
        if ditos[*k].destino != D::Item {
            ditos[*k].de = ditos[*k].de.min(ditos[*k].desde);
        }
    }
    let mut fila: Vec<Dito> = fila.into_iter().map(|k| ditos[k].clone()).collect();
    m.junta_citados(&mut fila);
    let perguntas = m.pergunta(&mut fila);
    m.fecha_conta(&fila, perguntas)
}

impl Mesa<'_> {
    fn junta_citados(&self, fila: &mut [Dito]) {
        let r = &self.r;
        // "AAS e clopidogrel por 12 meses": o primeiro não é só citado, e quem diz se o jeito vale para os dois é a pessoa.
        for k in (1..fila.len()).rev() {
            let (a, d) = (&fila[k - 1], &fila[k]);
            if a.destino == D::Cita
                && d.destino == D::Item
                && a.a == d.a
                && a.ate == d.de
                && d.antes == d.n.q
                && self.sem_cola(d.de, d.n.q) == d.n.q
                && self.parte[a.n.i] == self.parte[d.n.i]
            {
                fila[k - 1].destino = D::Item;
            }
        }
        // "Trocar por venlafaxina. Venlafaxina 75 mg cedo": o primeiro só anuncia o segundo.
        for k in 0..fila.len() {
            let d = &fila[k];
            let anuncia = d.destino == D::Item
                && !r.tem(d.de, d.ate).algo
                && fila.iter().any(|o| {
                    o.n.i > d.n.i
                        && o.destino == D::Item
                        && o.n.nomes[0] == d.n.nomes[0]
                        && r.tem(o.n.f, o.ate).algo
                });
            if anuncia {
                fila[k].destino = D::Cita;
            }
        }
    }

    /// O que vale para mais de um, a correção e a escolha.
    #[allow(clippy::too_many_lines)]
    fn pergunta(&self, fila: &mut [Dito]) -> Vec<Pergunta> {
        let r = &self.r;
        let mut perguntas: Vec<Pergunta> = vec![];
        let mut presos: HashSet<usize> = HashSet::new();
        let poe = |fila: &[Dito], porque: Porque, l: &[usize], perguntas: &mut Vec<Pergunta>| {
            let (Some(a), Some(z)) = (l.first(), l.last()) else { return };
            let p = self.fecha(Lugar { de: r.x(fila[*a].de).de, ate: r.x(fila[*z].ate - 1).ate });
            perguntas.push(Pergunta {
                de: p.de,
                ate: p.ate,
                porque,
                trecho: self.t[p.de..p.ate].to_owned(),
                itens: l.iter().map(|k| self.faz(&fila[*k], Mais::default())).collect(),
            });
        };
        let item = |fila: &[Dito], k: usize| fila[k].destino == D::Item;
        for k in (0..fila.len()).filter(|k| item(fila, *k)) {
            let d = &fila[k];
            let antes = k.checked_sub(1);
            // "Ampicilina, digo, amoxicilina": o que vale é um dos dois.
            let c = (d.desde..d.n.q).find(|x| self.corrige(*x) > 0).or_else(|| {
                let a = &fila[antes?];
                let perto = (1..=3).filter_map(|x| d.n.q.checked_sub(x));
                if a.ate == d.de {
                    perto.filter(|x| *x >= a.n.f).find(|x| self.corrige(*x) > 0)
                } else {
                    None
                }
            });
            if let (Some(_), Some(a)) = (c, antes.filter(|a| item(fila, *a) && !presos.contains(a))) {
                poe(fila, Porque::Corrige, &[a, k], &mut perguntas);
                presos.extend([a, k]);
                continue;
            }
            if (d.n.f..d.ate).any(|x| self.corrige(x) > 0) {
                poe(fila, Porque::Corrige, &[k], &mut perguntas);
                presos.insert(k);
            }
        }
        // "Losartana 50 mg 1x/dia. Aumento para 100 mg": são duas doses, e quem diz qual vai é a pessoa.
        for k in 0..fila.len() {
            let limite = fila.get(k + 1).map_or(r.t.len(), |p| p.de);
            let d = &mut fila[k];
            if presos.contains(&k) || !(d.destino == D::Item || d.destino == D::Usa) || d.n.muda.is_some() {
                continue;
            }
            if let Some(ate) = self.muda_dose(d, limite) {
                if d.destino == D::Usa {
                    d.antes = d.n.q;
                }
                d.destino = D::Item;
                d.ate = d.ate.max(ate);
                poe(fila, Porque::Corrige, &[k], &mut perguntas);
                presos.insert(k);
            }
        }
        // Um remédio ou outro: quem escolhe é a pessoa.
        for k in 1..fila.len() {
            let (a, d) = (&fila[k - 1], &fila[k]);
            let livres =
                item(fila, k) && item(fila, k - 1) && !presos.contains(&k) && !presos.contains(&(k - 1));
            if livres && a.ate == d.de && (r.w(d.de) == "ou" || r.antes(d.n.q, 1) == "ou") {
                poe(fila, Porque::Ou, &[k - 1, k], &mut perguntas);
                presos.extend([k - 1, k]);
            }
        }
        // "Uso contínuo." no fim da lista, "1 cp cada": vale para todos. Quando pode ser só do último, pergunta.
        let vivos: Vec<usize> = (0..fila.len()).filter(|k| item(fila, *k) && !presos.contains(k)).collect();
        for k in (1..vivos.len()).rev() {
            let u = vivos[k];
            if presos.contains(&u) {
                continue;
            }
            let d = fila[u].clone();
            let cont = self.pedacos(d.n.f, d.ate - 1).into_iter().filter(|c| *c > d.n.f).find(|c| {
                let prazo = r.x(*c).s.starts_with(['.', ',', ';'])
                    && r.prazo(if r.w(*c) == "por" { c + 1 } else { *c }) > 0;
                (um(r.w(*c), "uso|continuo|todos|tudo|todas|ambos") || prazo) && self.so_geral(*c, d.ate)
            });
            let cada = (d.n.f..d.ate).any(|x| {
                let n = r.x(x + 1);
                r.w(x) == "cada" && (n.fr || n.s.contains([',', ';']) || n.t == "um")
            });
            let mut grupo = vec![u];
            for o in vivos[..k].iter().rev() {
                let d0 = &fila[grupo[0]];
                if presos.contains(o) || grupo[0] - o != 1 || self.parte[fila[*o].n.i] != self.parte[d.n.i] {
                    break;
                }
                let lista = cont.is_some_and(|c| r.x(c).li) && r.x(d0.a).li && !r.x(d0.a).bl;
                if fila[*o].a != d0.a && !lista {
                    break;
                }
                grupo.insert(0, *o);
            }
            if grupo.len() < 2 {
                continue;
            }
            let outros = &grupo[..grupo.len() - 1];
            let vazio = |o: &Dito| !r.tem(o.n.f, o.ate).algo && !r.tem(o.de, o.n.q).algo;
            if let Some(c) = cont.filter(|_| !outros.iter().any(|o| vazio(&fila[*o]))) {
                let mudos: Vec<usize> =
                    outros.iter().copied().filter(|o| !r.tem(fila[*o].n.f, fila[*o].ate).prazo).collect();
                let dito = comeca(r.w(c), "tod|tudo|ambos");
                let frase = r.x(c).fr && r.w(c) == "uso";
                // "Dipirona se dor e losartana 1 cp por dia, uso contínuo": quem é só se precisar não é contínuo.
                if !dito && mudos.iter().any(|o| r.tem(fila[*o].n.f, fila[*o].ate).cond) && !r.x(c).fr {
                    continue;
                }
                if !dito && (mudos.is_empty() || (mudos.len() < outros.len() && !frase)) {
                    continue;
                }
                if mudos.len() == outros.len() && !r.tem(d.n.f, c).prazo && (dito || frase) {
                    for o in mudos {
                        fila[o].rabo = Some((c, d.ate));
                    }
                } else {
                    poe(fila, Porque::Todos, &grupo, &mut perguntas);
                }
                presos.extend(grupo);
                continue;
            }
            let Some(desde) = outros.iter().position(|o| vazio(&fila[*o])) else { continue };
            let v = &grupo[desde..];
            if !r.tem(d.n.f, d.ate).algo || v[..v.len() - 1].iter().any(|o| !vazio(&fila[*o])) {
                continue;
            }
            let todos = (d.n.f..d.ate).any(|x| {
                um(r.w(x), "todos|todas|ambos|ambas")
                    && !L.momentos.tem(r.w(x + 1))
                    && !um(r.w(x + 1), "os|as")
            });
            if cada || todos {
                for o in &v[..v.len() - 1] {
                    fila[*o].rabo = Some((d.n.f, d.ate));
                }
            } else {
                poe(fila, Porque::Todos, v, &mut perguntas);
            }
            presos.extend(v.iter().copied());
        }
        for k in 1..fila.len() {
            if item(fila, k) && fila[k].duvida.is_some() && item(fila, k - 1) {
                poe(fila, Porque::DeQuem, &[k - 1, k], &mut perguntas);
            }
        }
        perguntas
    }
    /// Onde acaba a frase da dose nova, quando se muda agora. Com prazo, condição ou "depois", é etapa do mesmo esquema.
    fn muda_dose(&self, d: &Dito, limite: usize) -> Option<usize> {
        let r = &self.r;
        (d.n.f..limite).take_while(|k| !r.x(*k).bl).find_map(|k| {
            if !comeca(r.w(k), "aument|reduz|diminu|subo|subi|sobe|passo|passar|ajust|baix|elev") {
                return None;
            }
            let barra = r.w(k + 1) == "p" && r.x(k + 2).s == "/";
            let para = if barra || um(r.w(k + 1), "para|pra") { k + 2 } else { return None };
            let v = r.valor(para);
            let dose = L.massas.tem(r.w(v)) || L.doses.tem(r.w(v)) || r.tamanho(para, false) > 0;
            if v == 0 || !dose {
                return None;
            }
            let frase = self.frases.iter().find(|(a, b)| *a <= k && k < *b)?;
            let (ate, c) = (limite.min(frase.1), self.comeco_do_pedaco(k, d.n.f));
            let espera = |w: &str| {
                L.condicoes.tem(w)
                    || L.liga_tempo.tem(w)
                    || um(w, "partir|cada|semana")
                    || comeca(w, "progressiv|gradual")
            };
            (!r.tem(d.n.f, k).prazo
                && !(c..ate).any(|x| espera(r.w(x)) || (um(r.w(x), "em|ate") && r.valor(x + 1) > 0)))
            .then_some(ate)
        })
    }
    fn so_geral(&self, c: usize, e: usize) -> bool {
        let geral = "uso|continuo|por|para|todos|todas|tudo|ambos|os|as|e|dia|dias|mes|meses|d|ate|o|retorno|manter|sem|interromper|parar";
        (c..e).all(|k| self.r.x(k).num || um(self.r.w(k), geral))
    }

    /// O que não é para tomar, o que não se sabe, e a conta do que sobrou.
    fn fecha_conta(&self, fila: &[Dito], perguntas: Vec<Pergunta>) -> Cortado {
        let r = &self.r;
        let mut c = Cortado { perguntas, ..Cortado::default() };
        let mut junto = None::<usize>;
        for (k, d) in fila.iter().enumerate().filter(|(_, d)| d.destino != D::Item) {
            let x = self.faz(d, Mais::default());
            if d.destino == D::Pergunta {
                let (de, ate, trecho) = (x.de, x.ate, x.trecho.clone());
                c.perguntas.push(Pergunta { de, ate, porque: Porque::NaoSei, trecho, itens: vec![x] });
                continue;
            }
            let a = k.checked_sub(1).map(|a| &fila[a]);
            let cola = a.is_some_and(|a| a.destino == d.destino && a.a == d.a && a.ate == d.de);
            if let (true, Some(u)) = (cola, junto.and_then(|u| c.fora.get_mut(u))) {
                u.ate = x.ate;
                self.t[u.de..u.ate].clone_into(&mut u.trecho);
                u.itens.push(x);
                continue;
            }
            junto = Some(c.fora.len());
            c.fora.push(Fora {
                de: x.de,
                ate: x.ate,
                classe: d.destino,
                trecho: x.trecho.clone(),
                itens: vec![x],
            });
        }
        for d in fila.iter().filter(|d| d.destino == D::Item) {
            if let Some((de, para)) = d.n.muda.filter(|m| m.1 - m.0 > 1) {
                let (de, ate) = (r.x(de).de, r.x(para - 1).ate);
                let trecho = self.t[de..ate].to_owned();
                c.fora.push(Fora { de, ate, classe: D::Muda, trecho, itens: vec![] });
            }
            c.itens.push(self.faz(d, Mais::default()));
        }
        self.sobras(&mut c);
        let mut fins = vec![0, self.t.len()];
        let lugar = |a: usize, b: usize| [r.x(a).de, r.x(b - 1).ate];
        fins.extend(self.frases.iter().flat_map(|(a, b)| lugar(*a, *b)));
        fins.extend(fila.iter().flat_map(|d| lugar(d.de, d.ate)));
        fins.extend(
            c.itens.iter().chain(c.perguntas.iter().flat_map(|p| &p.itens)).flat_map(|x| [x.de, x.ate]),
        );
        fins.sort_unstable();
        fins.dedup();
        c.cortes = fins;
        c.fora.sort_by_key(|x| x.de);
        c.perguntas.sort_by_key(|x| x.de);
        c
    }

    /// A conta do fim, que não confia no corte: palavra por palavra, o que fala de quanto, de quando ou de um nome de
    /// remédio e não ficou em lugar nenhum vira pergunta.
    fn sobras(&self, c: &mut Cortado) {
        let r = &self.r;
        let mut v: Vec<Lugar> = vec![];
        for y in &c.itens {
            v.push(Lugar { de: y.ini, ate: y.fim });
            v.extend(&y.leva);
        }
        v.extend(c.fora.iter().map(|x| Lugar { de: x.de, ate: x.ate }));
        v.extend(c.perguntas.iter().map(|x| Lugar { de: x.de, ate: x.ate }));
        let coberta: Vec<bool> =
            r.t.iter().map(|x| x.rot || v.iter().any(|l| x.de >= l.de && x.ate <= l.ate)).collect();
        for (a, b) in &self.frases {
            let mut i = *a;
            while i < *b {
                if coberta[i] {
                    i += 1;
                    continue;
                }
                let e = (i..*b).find(|k| coberta[*k]).unwrap_or(*b);
                // Cada pedaço responde por si: "lavagem nasal com soro, retorno em 7 dias".
                while i < e {
                    let f = (i + 1..e).find(|k| pedaco(r.x(*k)) && !L.liga.tem(r.w(*k))).unwrap_or(e);
                    self.olha(c, *a, (i, f), *b);
                    i = f;
                }
            }
        }
    }
    /// A frase inteira, colada a um remédio, sem palavra de outro assunto.
    fn colada(&self, c: &Cortado, a: usize, e: usize) -> bool {
        let r = &self.r;
        let (de, ate, v) = (r.x(a).de, r.x(e - 1).ate, &r.t[a..e]);
        let perto = |x: usize| x <= de && de - x < 4 && !em_branco(&self.t[x..de]);
        if !c.itens.iter().any(|x| perto(x.ate))
            && !c.fora.iter().any(|x| x.classe == D::Assunto && perto(x.ate))
        {
            return false;
        }
        let cruza = |x: usize, y: usize| x < ate && y > de;
        v.iter().any(|x| x.t.chars().count() > 3 && !x.num && !L.cola.tem(&x.t) && !L.manda.tem(&x.t))
            && !de_outro(v)
            && !c.itens.iter().any(|x| cruza(x.de, x.ate))
            && !c.perguntas.iter().any(|x| cruza(x.de, x.ate))
    }
    #[allow(clippy::too_many_lines)]
    fn olha(&self, c: &mut Cortado, a: usize, (p, f): (usize, usize), e: usize) {
        let r = &self.r;
        let q = r.tem(p, f);
        let nome = (p..f).any(|k| r.sabido(k) > 0 && !L.comida.tem(r.w(k)) && !L.sinais.tem(r.w(k)));
        let algum = |l: &Lista| r.algum(p, f, |w| l.tem(w));
        let (de, ate) = (r.x(p).de, r.x(f - 1).ate);
        let trecho = || self.t[de..ate].to_owned();
        let assunto = self
            .outro_assunto(p, f, false)
            .or_else(|| if L.condicoes.tem(r.w(p)) { self.outro_assunto(p, e, false) } else { None });
        let depois_de_item =
            c.itens.iter().any(|x| x.ate <= de && de - x.ate < 4 && !em_branco(&self.t[x.ate..de]));
        let nao_tomar =
            (p..f).any(|k| L.nega.tem(r.w(k)) && um(r.w(k + 1), "usar|tomar|associar") && k + 2 < f);
        let peso = (p..f).any(|k| {
            r.x(k).num && um(r.w(k + 1), "mg|mcg|ug|ui|g") && r.x(k + 2).s != "/" && r.x(k + 1).s.is_empty()
        });
        let frase_conta = r.algum(a, e, |w| L.queixas.tem(w) || L.sinais.tem(w));
        let sinal = nome
            || nao_tomar
            || (peso && !algum(&L.sinais) && !algum(&L.exame))
            || q.dose
            || (q.ritmo && !frase_conta)
            || (depois_de_item && (q.algo || algum(&L.acao)) && assunto.is_none());
        // "(reavaliar em 12/01)" no meio da frase do remédio: não vai ao papel, e aparece.
        let data = (p..f - 1).any(|k| r.x(k).num && r.x(k + 1).num && r.x(k + 1).s == "/");
        let inicio = r.x(a).de;
        if assunto == Some(D::Outro)
            && !nome
            && !q.dose
            && data
            && c.itens.iter().any(|x| x.ini >= inicio && x.ate <= de)
        {
            c.fora.push(Fora { de, ate, classe: D::Assunto, trecho: trecho(), itens: vec![] });
            return;
        }
        let so_cola = r.t[p..f].iter().all(|x| L.cola.tem(&x.t) || L.segue_fraco.tem(&x.t) || x.t == "uso");
        // A frase colada ao remédio que ninguém reconhece não vai ao papel sozinha, e aparece.
        if !sinal
            && p == a
            && matches!(self.parte[a], D::Solta | D::Conduta | D::Orienta)
            && !r.x(a).rot
            && self.colada(c, a, e)
        {
            let (de, ate) = (r.x(a).de, r.x(e - 1).ate);
            let trecho = self.t[de..ate].to_owned();
            c.fora.push(Fora { de, ate, classe: D::Assunto, trecho, itens: vec![] });
            return;
        }
        if !sinal || (!q.algo && !nome && so_cola) || (assunto == Some(D::Outro) && !nome && !q.dose) {
            return;
        }
        let mut poe = |classe: D| c.fora.push(Fora { de, ate, classe, trecho: trecho(), itens: vec![] });
        if assunto == Some(D::Cuidado) {
            return poe(D::Cuidado);
        }
        if !nome && (algum(&L.queixas) || algum(&L.sinais)) && !algum(&L.acao) {
            return;
        }
        if !nome && algum(&L.parente) {
            return poe(D::Outro);
        }
        if matches!(self.parte[p], D::Usa | D::Conta) {
            return poe(self.parte[p]);
        }
        let diz = anda(&r.t, a, f, (D::Solta, -1, false)).0;
        if matches!(diz, D::Usa | D::Conta | D::Parou | D::Nega) {
            return poe(diz);
        }
        c.perguntas.push(Pergunta { de, ate, porque: Porque::NaoSei, trecho: trecho(), itens: vec![] });
    }
}
