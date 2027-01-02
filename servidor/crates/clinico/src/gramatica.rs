//! O jeito de tomar, lido por uma gramática fechada e curta. Serve para conferir e para o total da caixa, e nunca
//! escreve no papel: ali vai a frase da pessoa. Sobrou palavra ou número que ela não conhece, `inteira` é falso, e nada
//! do que se leu vira campo. O que foi achado no caminho ainda serve aos avisos.

use crate::{
    dentro::{Pedaco, pedacos},
    ritmo::tem_dias_certos,
    texto::limpa,
};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Lido {
    /// Leu a frase toda, e as contas dela fecham de um jeito só.
    pub inteira: bool,
    /// Quanto por vez, quando é sempre o mesmo.
    pub dose: Option<f64>,
    pub vezes: Option<i32>,
    pub dias: Option<i32>,
    /// A soma do dia quando as doses são diferentes: "1 de manhã e 2 à noite".
    pub por_dia: Option<f64>,
    pub se_precisar: bool,
    pub continuo: bool,
    /// Como se conta, no nome inteiro: "cp" é comprimido.
    pub unidade: Option<&'static str>,
    /// O que a frase manda comprar: "30 comprimidos" depois do prazo.
    pub total: Option<i32>,
    /// A frase diz quantas caixas ou frascos: o papel já leva a quantidade dela.
    pub embalagem: bool,
    /// Um número sem dizer de quê: "10 à noite".
    pub sem_unidade: bool,
    /// Uma vez por semana, em dias alternados: não é todo dia.
    pub certos_dias: bool,
    /// Uma dose, ou uma dose e o que fazer depois dela.
    pub unica: bool,
    /// "de 03 em 01 horas": ninguém consegue seguir.
    pub impossivel: Option<String>,
    /// "4/6h": de quatro em seis não existe, e de quatro a seis é o que muita gente quer dizer.
    pub dubio: Option<String>,
    /// Tudo o que se achou, mesmo sem ler a frase toda.
    pub doses: Vec<f64>,
    pub ritmos: Vec<i32>,
    pub prazos: Vec<i32>,
}

/// O que se conta inteiro, e dá para dizer quantos comprar.
pub const CONTAVEIS: [&str; 11] = [
    "comprimido",
    "cápsula",
    "drágea",
    "sachê",
    "supositório",
    "óvulo",
    "adesivo",
    "ampola",
    "seringa",
    "caneta",
    "ml",
];
#[rustfmt::skip]
const UNIDADES: &[(&str, &[&str])] = &[
    ("comprimido", &["comprimido", "comprimidos", "cp", "cps", "cpr", "cprs", "comp", "comps"]),
    ("cápsula", &["capsula", "capsulas", "cap", "caps", "cs"]), ("drágea", &["dragea", "drageas"]),
    ("gota", &["gota", "gotas", "gt", "gts"]), ("jato", &["jato", "jatos", "puff", "puffs", "borrifada", "borrifadas"]),
    ("ampola", &["ampola", "ampolas", "amp"]), ("sachê", &["sache", "saches", "envelope", "envelopes"]),
    ("supositório", &["supositorio", "supositorios"]), ("óvulo", &["ovulo", "ovulos"]), ("adesivo", &["adesivo", "adesivos"]),
    ("seringa", &["seringa", "seringas"]), ("caneta", &["caneta", "canetas"]), ("ml", &["ml", "mls"]),
    ("aplicação", &["aplicacao", "aplicacoes"]), ("inalação", &["inalacao", "inalacoes"]), ("pump", &["pump", "pumps"]),
    ("colher", &["colher", "colheres"]), ("UI", &["ui", "unidade", "unidades"]),
    ("mg", &["mg"]), ("mcg", &["mcg", "ug"]), ("g", &["g"]),
];
const EMBALAGEM: &[&str] = &[
    "caixa", "caixas", "cx", "frasco", "frascos", "bisnaga", "bisnagas", "tubo", "tubos", "cartela",
    "cartelas",
];
#[rustfmt::skip]
const NUMEROS: [(&str, f64); 34] = [
    ("½", 0.5), ("¼", 0.25), ("meio", 0.5), ("meia", 0.5), ("um", 1.0), ("uma", 1.0), ("dois", 2.0), ("duas", 2.0), ("tres", 3.0),
    ("quatro", 4.0), ("cinco", 5.0), ("seis", 6.0), ("sete", 7.0), ("oito", 8.0), ("nove", 9.0), ("dez", 10.0), ("onze", 11.0),
    ("doze", 12.0), ("treze", 13.0), ("quatorze", 14.0), ("catorze", 14.0), ("quinze", 15.0), ("dezesseis", 16.0),
    ("dezessete", 17.0), ("dezoito", 18.0), ("dezenove", 19.0), ("vinte", 20.0), ("trinta", 30.0), ("quarenta", 40.0),
    ("cinquenta", 50.0), ("sessenta", 60.0), ("setenta", 70.0), ("oitenta", 80.0), ("noventa", 90.0),
];
/// Hora do dia ou da rotina: cada uma é uma tomada.
#[rustfmt::skip]
const MOMENTO: &[&str] = &[
    "manha", "tarde", "noite", "deitar", "dormir", "almoco", "jantar", "janta", "cafe", "acordar", "levantar", "lanche", "ceia",
    "madrugada", "cedo",
];
const PREPARA: &[&str] = &[
    "a", "o", "os", "ao", "as", "de", "da", "do", "pela", "na", "no", "antes", "apos", "depois", "com",
    "logo", "hora", "todo", "toda", "dia", "em", "tomar",
];
/// Queixa que se escreve depois de "se".
#[rustfmt::skip]
const QUEIXA: &[&str] = &[
    "dor", "dores", "febre", "nausea", "nauseas", "vomito", "vomitos", "enjoo", "enjoos", "colica", "colicas", "tosse", "coceira",
    "prurido", "insonia", "ansiedade", "necessario", "precisar", "precise", "azia", "gases", "tontura", "crise", "espirros",
    "chiado", "diarreia", "congestao", "queimacao", "ar", "cansaco", "ardor", "ardencia", "irritacao", "secura", "espasmo",
];
const DA_QUEIXA: &[&str] = &[
    "ou", "e", "de", "a", "houver", "tiver", "sentir", "muita", "muito", "forte", "intensa", "falta",
    "cabeca", "garganta", "barriga", "estomago", "for", "houve", "lombar", "muscular",
];
/// Palavra que não muda quanto, quando nem até quando.
#[rustfmt::skip]
const SOLTAS: &[&str] = &[
    "e", "tomar", "tome", "usar", "use", "ingerir", "aplicar", "aplique", "pingar", "pingue", "inalar", "dar", "passar", "via", "oral",
    "vo", "boca", "sl", "sublingual", "sc", "im", "ev", "subcutanea", "subcutaneo", "intramuscular", "endovenosa", "uso", "interno",
    "externo", "topico", "nasal", "inalada", "ponto", "sempre", "hoje", "so", "orodispersivel", "efervescente", "mastigavel",
];
/// O cuidado que acompanha, palavra por palavra. Fora desta lista, a frase não foi entendida.
#[rustfmt::skip]
const CUIDADOS: &[&str] = &[
    "com agua", "com bastante agua", "com muita agua", "com um copo de agua", "com um copo cheio de agua", "com 1 copo de agua",
    "com leite", "com suco de laranja", "com alimento", "com alimentos", "com comida", "com ou sem alimento", "com ou sem alimentos",
    "apos alimentacao", "apos comer", "apos alimentar", "depois de comer", "apos as refeicoes", "apos refeicoes", "com as refeicoes",
    "as refeicoes", "nas refeicoes", "durante as refeicoes", "junto com as refeicoes", "antes das refeicoes", "depois das refeicoes",
    "longe das refeicoes", "nao mastigar", "sem mastigar", "nao partir", "no olho direito", "no olho esquerdo", "na area afetada",
    "na regiao afetada", "nas areas afetadas", "na lesao", "nas lesoes", "na pele", "no local", "no local afetado", "camada fina",
    "em camada fina", "uma camada fina", "debaixo da lingua", "com espacador", "no mesmo horario", "no abdome", "na barriga",
    "nao beber alcool", "nao ingerir alcool", "sem pausa", "sem interrupcao",
];

fn hora(w: &str) -> bool {
    matches!(w, "h" | "hs" | "hr" | "hrs" | "hora" | "horas")
}

/// O nome inteiro da unidade escrita, e quantas palavras ela tem.
#[must_use]
pub fn unidade_de(w: &str) -> Option<&'static str> {
    UNIDADES.iter().find(|(_, l)| l.contains(&w)).map(|(u, _)| *u)
}

/// Uma dose e o que a frase diz de quando tomá-la.
#[derive(Default)]
struct Tomada {
    dose: Option<f64>,
    ritmo: Option<i32>,
    momentos: i32,
    jejum: bool,
}

struct Frase<'a> {
    t: &'a str,
    p: Vec<Pedaco>,
}

impl Frase<'_> {
    fn w(&self, n: usize) -> &str {
        self.p.get(n).map_or("", |x| x.limpo.as_str())
    }
    fn barra(&self, n: usize) -> bool {
        n > 0 && self.p.get(n).is_some_and(|x| self.t[self.p[n - 1].fim..x.ini].trim() == "/")
    }
    fn valor(&self, n: usize) -> Option<f64> {
        let w = self.w(n);
        NUMEROS.iter().find(|(x, _)| *x == w).map(|(_, v)| *v).or_else(|| {
            if !w.starts_with(|c: char| c.is_ascii_digit()) {
                return None;
            }
            // "1.000" é mil.
            let t = match w.rsplit_once('.') {
                Some((_, d)) if d.len() == 3 => w.replace('.', ""),
                _ => w.replace(',', "."),
            };
            t.parse().ok()
        })
    }
    /// Um número como se escreve: "2", "vinte e um", "1/2", "1 e 1/2", "1 e meio", "1½". Quantas palavras ele tem.
    fn numero(&self, n: usize) -> Option<(f64, usize)> {
        let v = self.valor(n)?;
        let fracao = |k: usize| {
            let (a, b) = (self.valor(k)?, self.valor(k + 1)?);
            (self.barra(k + 1) && a < b && b <= 4.0 && a >= 1.0 && !hora(self.w(k + 2))).then(|| a / b)
        };
        if let Some(f) = fracao(n) {
            return Some((f, 2));
        }
        if self.w(n + 1) == "e" {
            if let Some(f) = fracao(n + 2) {
                return Some((v + f, 4));
            }
            if let Some(f) = self.valor(n + 2).filter(|f| *f == 0.5 || (v >= 20.0 && *f < 10.0 && *f >= 1.0))
                && (f == 0.5 || !self.w(n).starts_with(|c: char| c.is_ascii_digit()))
            {
                return Some((v + f, 3));
            }
        }
        if v.fract() == 0.0 && self.w(n + 1) == "½" {
            return Some((v + 0.5, 2));
        }
        // "7 (sete) dias": o mesmo número, por extenso.
        let extenso = self.valor(n + 1) == Some(v) && self.t[self.p[n].fim..self.p[n + 1].ini].contains('(');
        Some((v, 1 + usize::from(extenso)))
    }
    fn inteiro(&self, n: usize) -> Option<(i32, usize)> {
        let (v, k) = self.numero(n).filter(|(v, _)| v.fract() == 0.0 && (1.0..1000.0).contains(v))?;
        #[expect(clippy::cast_possible_truncation, reason = "inteiro e menor que mil")]
        Some((v as i32, k))
    }
    /// De quantas em quantas horas: os dois números, onde acaba, e se foi com barra.
    fn de_em(&self, n: usize) -> Option<(i32, i32, usize, bool)> {
        let (a, k) = if self.w(n) == "hora" { (1, 1) } else { self.inteiro(n)? };
        let m = n + k + usize::from(self.w(n) != "hora" && hora(self.w(n + k)));
        if self.w(m) == "em" {
            if self.w(m + 1) == "hora" {
                return Some((a, 1, m + 2, false));
            }
            let (b, k) = self.inteiro(m + 1)?;
            let fim = m + 1 + k;
            // "12 em 12", sem dizer de quê, só pode ser hora.
            return if hora(self.w(fim)) {
                Some((a, b, fim + 1, false))
            } else {
                (a == b && matches!(a, 4 | 6 | 8 | 12) && !tempo(self.w(fim))).then_some((a, b, fim, false))
            };
        }
        let (b, k) = self.inteiro(m).filter(|_| self.barra(m))?;
        let fim = m + k;
        if hora(self.w(fim)) {
            // "8h/20h" são dois horários.
            return (m == n + 1 || a == b).then_some((a, b, fim + 1, true));
        }
        // "08/08" é dia, e "em 12/12" também.
        let data =
            self.w(n).starts_with('0') || (n > 0 && matches!(self.w(n - 1), "em" | "dia" | "ate" | "desde"));
        (a == b && matches!(a, 4 | 6 | 8 | 12 | 24) && !data && !self.barra(fim)).then_some((a, b, fim, true))
    }
    fn momento(&self, n: usize) -> Option<usize> {
        let k = (n..n + 4).find(|k| !PREPARA.contains(&self.w(*k))).unwrap_or(n + 4);
        if (n + 1..=k).any(|x| self.p.get(x).is_some_and(|p| p.frase)) || !MOMENTO.contains(&self.w(k)) {
            return None;
        }
        let mut fim = k + 1;
        // "Café da manhã" é um momento só.
        if self.w(k) == "cafe" && self.w(k + 1) == "da" && self.w(k + 2) == "manha" {
            fim = k + 3;
        }
        Some(fim)
    }
    /// "às 8h", "às 8 e 20h", "às 7h, 13h e 21h": quantas horas são, e onde acabam.
    fn relogio(&self, n: usize) -> Option<(i32, usize)> {
        let as_ = usize::from(self.w(n) == "as");
        let (mut k, mut q) = (n + as_, 0);
        loop {
            let (h, c) = self.inteiro(k).or_else(|| (self.w(k) == "0").then_some((0, 1)))?;
            let mut fim = k + c;
            let marcada = hora(self.w(fim));
            fim += usize::from(marcada);
            if marcada
                && self.w(fim).len() == 2
                && self.valor(fim).is_some_and(|m| m < 60.0)
                && self.p[fim].ini == self.p[fim - 1].fim
            {
                fim += 1;
            }
            let outra = match self.w(fim) {
                "e" => fim + 1 + usize::from(self.w(fim + 1) == "as"),
                _ if self.p.get(fim).is_some_and(|p| p.corta && !p.frase) => {
                    fim + usize::from(self.w(fim) == "as")
                }
                _ => fim,
            };
            let segue = outra != fim || self.p.get(fim).is_some_and(|p| p.corta && !p.frase);
            if h > 24 || (as_ == 0 && !marcada && q == 0) {
                return None;
            }
            q += 1;
            if !segue || self.relogio_em(outra).is_none() {
                return (marcada || as_ == 1).then_some((q, fim));
            }
            k = outra;
        }
    }
    /// Outra hora começa aqui? "8 e 20h": o número vem com a hora dele.
    fn relogio_em(&self, n: usize) -> Option<()> {
        let (_, c) = self.inteiro(n)?;
        hora(self.w(n + c)).then_some(())
    }
}

fn tempo(w: &str) -> bool {
    matches!(w, "d" | "dia" | "dias" | "noite" | "noites" | "semana" | "semanas" | "sem" | "mes" | "meses")
}
fn em_dias(v: i32, w: &str) -> i32 {
    match w {
        "semana" | "semanas" | "sem" => v * 7,
        "mes" | "meses" => v * 30,
        _ => v,
    }
}

#[must_use]
#[expect(clippy::too_many_lines, reason = "a gramática inteira cabe numa página, e partida não se confere")]
pub fn le(texto: &str) -> Lido {
    let f = Frase { t: texto, p: pedacos(texto) };
    let mut l = Lido { certos_dias: tem_dias_certos(texto), ..Lido::default() };
    let mut tomadas: Vec<Tomada> = vec![Tomada::default()];
    let (mut n, mut sobrou, mut com_prazo, mut por_lado) = (0, l.certos_dias, false, false);
    let trecho = |a: usize, b: usize| {
        let a = if a > 0 && f.w(a - 1) == "de" { a - 1 } else { a };
        texto[f.p[a].ini..f.p[b].fim].to_owned()
    };
    while n < f.p.len() {
        let w = f.w(n);
        let atual = tomadas.len() - 1;
        // Cuidado que acompanha.
        if let Some(k) = (1..=6).rev().find(|k| {
            n + k <= f.p.len()
                && CUIDADOS.contains(
                    &f.p[n..n + k].iter().map(|x| x.limpo.as_str()).collect::<Vec<_>>().join(" ").as_str(),
                )
        }) {
            n += k;
            continue;
        }
        if matches!((w, f.w(n + 1)), ("em", "cada" | "ambos" | "ambas") | ("nos", "dois"))
            && (matches!(f.w(n + 2), "olho" | "olhos" | "narina" | "narinas" | "ouvido" | "ouvidos")
                || f.w(n + 3) == "olhos")
        {
            por_lado = true;
            n += 3 + usize::from(f.w(n + 3) == "olhos");
            continue;
        }
        // "Não beber álcool", "não dirigir": o cuidado vai até a vírgula. Com número ou com o dia, já é quando tomar.
        if matches!(w, "nao" | "evitar") && f.p[n].corta {
            let fim = (n + 1..f.p.len()).find(|k| f.p[*k].corta).unwrap_or(f.p.len());
            let toma = matches!(f.w(n + 1), "tomar" | "usar" | "aplicar");
            let muda = |k: usize| {
                f.valor(k).is_some_and(|_| f.w(k).starts_with(|c: char| c.is_ascii_digit()))
                    || matches!(
                        f.w(k),
                        "depois" | "ate" | "antes" | "dia" | "dias" | "domingo" | "domingos" | "sabado"
                    )
                    || (toma && MOMENTO.contains(&f.w(k)))
            };
            if fim > n + 1 && !(n + 1..fim).any(muda) {
                n = fim;
                continue;
            }
        }
        // "Máximo 8 por dia", "do dia 15 ao dia 26": o número não é de uma tomada.
        if matches!(w, "maximo" | "maxima" | "dia" | "pausa")
            && f.numero(n + 1 + usize::from(f.w(n + 1) == "de")).is_some()
        {
            let k = n + 1 + usize::from(f.w(n + 1) == "de");
            n = k + f.numero(k).map_or(1, |(_, c)| c);
            n += usize::from(unidade_de(f.w(n)).is_some());
            sobrou = true;
            continue;
        }
        // "Iniciar 08/08", "começar amanhã", "reavaliar em 12/01": é a data, e não quanto.
        if w.starts_with("inici") || w.starts_with("comec") || w.starts_with("reavali") {
            let mut k = n + 1;
            while matches!(f.w(k), "em" | "hoje" | "amanha" | "dia" | "no") {
                k += 1;
            }
            if f.inteiro(k).is_some() && f.barra(k + 1) {
                k += 2 + usize::from(f.barra(k + 2));
            }
            if k > n + 1 && f.p.get(k).is_none_or(|x| x.corta) {
                n = k;
                continue;
            }
        }
        if w == "em" && f.w(n + 1) == "dose" {
            n += 1;
            continue;
        }
        // De quanto em quanto tempo.
        if let Some((a, b, fim, barra)) = f.de_em(n) {
            let fecha = if b < 24 { 24 % b == 0 } else { b % 12 == 0 };
            if a != b && !(barra && (a, b) == (1, 2)) {
                let onde = if barra && a < b { &mut l.dubio } else { &mut l.impossivel };
                onde.get_or_insert_with(|| trecho(n, fim - 1));
                sobrou = true;
            } else if a == b && !fecha {
                l.impossivel.get_or_insert_with(|| trecho(n, fim - 1));
                sobrou = true;
            } else if b <= 24 && a == b {
                l.ritmos.push(24 / b);
                sobrou |= tomadas[atual].ritmo.replace(24 / b).is_some_and(|x| x != 24 / b);
            } else {
                sobrou = true;
            }
            n = fim;
            continue;
        }
        if w == "de" && f.de_em(n + 1).is_some() {
            n += 1;
            continue;
        }
        if w == "cada" || (w == "a" && f.w(n + 1) == "cada") {
            let k = n + 1 + usize::from(w == "a");
            if let Some((b, c)) = f.inteiro(k).filter(|(b, c)| hora(f.w(k + c)) && *b <= 24 && 24 % b == 0) {
                l.ritmos.push(24 / b);
                sobrou |= tomadas[atual].ritmo.replace(24 / b).is_some_and(|x| x != 24 / b);
                n = k + c + 1;
                continue;
            }
        }
        // "2 vezes ao dia", "3x/dia", "1x/d", "2x dia".
        if let Some((v, c)) = f.inteiro(n)
            && matches!(f.w(n + c), "x" | "vez" | "vezes")
        {
            let k = n + c + 1;
            let k = k + usize::from(matches!(f.w(k), "ao" | "por" | "no" | "a"));
            if matches!(f.w(k), "dia" | "d" | "diaria" | "diarias" | "noite") {
                l.ritmos.push(v);
                sobrou |= tomadas[atual].ritmo.replace(v).is_some_and(|x| x != v);
                tomadas[atual].momentos += i32::from(f.w(k) == "noite" && v != 1);
                n = k + 1;
                continue;
            }
        }
        // Até quando.
        if w == "dose" && f.w(n + 1) == "unica" {
            l.unica = true;
            sobrou |= tomadas[atual].ritmo.replace(1).is_some_and(|x| x != 1);
            l.prazos.push(1);
            n += 2;
            continue;
        }
        if w.starts_with("continu") || (w == "uso" && f.w(n + 1).starts_with("cont")) {
            l.continuo = true;
            n += 1 + usize::from(w == "uso");
            continue;
        }
        let liga = usize::from(matches!(w, "por" | "p" | "durante"));
        let liga = liga + usize::from(liga == 1 && f.w(n + 1) == "mais");
        if let Some((v, c)) = f.inteiro(n + liga)
            && tempo(f.w(n + liga + c))
            && (f.p.get(n + liga + c + 1).is_none_or(|x| x.corta)
                || !matches!(f.w(n + liga + c + 1), "antes" | "apos" | "sim" | "nao" | "sem"))
            && !(f.w(n + liga + c + 1) == "a" && f.inteiro(n + liga + c + 2).is_some())
            && !(n > 0 && matches!(f.w(n - 1), "em" | "ha" | "apos" | "cada" | "de" | "para" | "a" | "ate"))
        {
            let d = em_dias(v, f.w(n + liga + c));
            l.prazos.push(d);
            com_prazo = true;
            n += liga + c + 1;
            continue;
        }
        // Em que caso.
        if matches!(w, "se" | "caso" | "quando")
            || (w == "em" && f.w(n + 1) == "caso")
            || w == "sn"
            || (w == "s" && f.w(n + 1) == "n")
        {
            let mut k = n + 1 + usize::from(w == "em" || w == "s");
            let mut queixa = matches!(w, "sn" | "s");
            while !queixa || QUEIXA.contains(&f.w(k - 1)) || DA_QUEIXA.contains(&f.w(k - 1)) {
                let Some(x) = f.p.get(k).filter(|x| !x.frase && !x.corta && !matches!(w, "sn" | "s")) else {
                    break;
                };
                if !QUEIXA.contains(&x.limpo.as_str())
                    && (!DA_QUEIXA.contains(&x.limpo.as_str()) || (x.limpo == "a" && queixa))
                {
                    break;
                }
                queixa |= QUEIXA.contains(&x.limpo.as_str());
                k += 1;
            }
            if queixa {
                l.se_precisar = true;
                n = k;
                continue;
            }
        }
        if matches!(w, "ao" | "por") && f.w(n + 1) == "dia"
            || f.barra(n) && matches!(w, "dia" | "d")
            || matches!(w, "diariamente" | "diario" | "diaria")
            || matches!(w, "todo" | "todos") && matches!(f.w(n + 1), "dia" | "os") && f.momento(n).is_none()
        {
            let fim = n + match w {
                "ao" | "por" | "todo" => 2,
                "todos" => 3,
                _ => 1,
            };
            let t = &mut tomadas[atual];
            t.ritmo = t.ritmo.or(Some(1));
            l.ritmos.push(1);
            n = fim;
            continue;
        }
        // "30 minutos antes do café": o número é do momento.
        if let Some((_, c)) = f.numero(n)
            && matches!(f.w(n + c), "min" | "minuto" | "minutos" | "h" | "hora" | "horas")
            && matches!(f.w(n + c + 1), "antes" | "apos" | "depois")
            && f.momento(n + c + 1).is_some()
        {
            n += c + 1;
            continue;
        }
        if let Some((q, fim)) = f.relogio(n) {
            tomadas[atual].momentos += q;
            n = fim;
            continue;
        }
        if w == "jejum" || (w == "em" && f.w(n + 1) == "jejum") {
            tomadas[atual].jejum = true;
            n += 1 + usize::from(w == "em");
            continue;
        }
        if let Some(fim) = f.momento(n) {
            tomadas[atual].momentos += 1;
            n = fim;
            continue;
        }
        // Quanto: por vez, ou o que comprar.
        let junta = usize::from(matches!(w, "total" | "quantidade" | "dispensar" | "qtd"));
        let junta = junta + usize::from(junta == 1 && f.w(n + 1) == "de");
        if let Some((v, c)) = f.numero(n + junta) {
            let k = n + junta + c;
            let k = k + usize::from(f.w(k) == "de" && unidade_de(f.w(k + 1)).is_some());
            if EMBALAGEM.contains(&f.w(k)) {
                l.embalagem = true;
                n = k + 1;
                continue;
            }
            // "1 a 2 comprimidos", "1-2 comprimidos": quem escolhe é a pessoa.
            let faixa = k + usize::from(matches!(f.w(k), "a" | "ou"));
            if let Some((v2, c2)) = f.numero(faixa).filter(|_| !f.p[k].corta)
                && (unidade_de(f.w(faixa + c2)).is_some() || EMBALAGEM.contains(&f.w(faixa + c2)))
            {
                l.doses.push(v2.max(v));
                sobrou = true;
                n = faixa + c2 + 1;
                continue;
            }
            let un = unidade_de(f.w(k));
            let mut fim = k + usize::from(un.is_some());
            let mut v = v;
            if un.is_some()
                && f.w(fim) == "e"
                && matches!(f.w(fim + 1), "meio" | "meia")
                && unidade_de(f.w(fim + 2)).is_none()
            {
                v += 0.5;
                fim += 2;
            }
            let acabou = f.p.get(fim).is_none_or(|x| x.frase)
                || f.w(fim) == "uso"
                || f.w(fim).starts_with("continu")
                || (f.w(fim) == "ponto" && fim + 1 == f.p.len());
            let ja = tomadas[atual].dose.is_some()
                && (com_prazo
                    || l.certos_dias
                    || l.unica
                    || l.continuo
                    || tomadas[atual].ritmo.is_some()
                    || tomadas[atual].momentos > 0)
                || com_prazo;
            let comprar = junta > 0
                || (acabou
                    && ja
                    && un.is_some()
                    && n > 0
                    && !matches!(f.w(n - 1), "e" | "mais" | "depois" | "tomar"));
            if comprar && v.fract() == 0.0 && v <= 2000.0 {
                #[expect(clippy::cast_possible_truncation, reason = "inteiro e até dois mil")]
                let v = v as i32;
                sobrou |= l.total.replace(v).is_some();
                l.unidade = l.unidade.or(un);
                n = fim;
                continue;
            }
            // Número solto só é dose quando o que vem depois diz quando.
            let quando = un.is_some()
                || f.momento(fim).is_some()
                || f.de_em(fim).is_some()
                || f.de_em(fim + 1).is_some()
                || matches!((f.w(fim), f.w(fim + 1)), ("por" | "ao", "dia"))
                || (f.barra(fim) && matches!(f.w(fim), "dia" | "d"));
            if quando {
                let repetida = un.is_some() && l.unidade.is_some() && un != l.unidade;
                // "1 cápsula por 7 dias, depois 75 mg": a segunda medida é de outra coisa, e não se compara.
                if repetida {
                    sobrou = true;
                    n = fim;
                    continue;
                }
                l.unidade = l.unidade.or(un);
                l.sem_unidade |= un.is_none() && l.unidade.is_none();
                // Uma dúzia de comprimidos de uma vez é a caixa no lugar da dose.
                let solido = matches!(un, Some("comprimido" | "cápsula" | "drágea"));
                sobrou |= solido && v > 12.0;
                l.doses.push(v);
                if tomadas[atual].dose.is_none() {
                    tomadas[atual].dose = Some(v);
                } else {
                    tomadas.push(Tomada { dose: Some(v), ..Tomada::default() });
                }
                n = fim;
                continue;
            }
        }
        sobrou |= !SOLTAS.contains(&w) && !matches!(w, "de" | "a" | "por" | "vez");
        n += 1;
    }
    fecha(&mut l, &tomadas, sobrou, por_lado);
    l
}

/// As contas da frase lida até o fim.
fn fecha(l: &mut Lido, tomadas: &[Tomada], sobrou: bool, por_lado: bool) {
    let mut dia = vec![];
    for t in tomadas {
        let vezes = match (t.ritmo, t.momentos) {
            (Some(r), 0 | 1) => Some(r),
            (Some(r), m) => (r == m).then_some(r),
            (None, 0) => t.jejum.then_some(1),
            (None, m) => Some(m),
        };
        dia.push((t.dose, vezes));
    }
    l.prazos.dedup();
    let desencontro = tomadas.iter().any(|t| t.ritmo.is_some_and(|r| t.momentos > 1 && t.momentos != r));
    let sem_ritmo = dia.len() > 1 && dia.iter().any(|(_, v)| v.is_none());
    l.inteira = !sobrou
        && !desencontro
        && !sem_ritmo
        && l.prazos.len() <= 1
        && l.impossivel.is_none()
        && l.dubio.is_none();
    if !l.inteira {
        return;
    }
    l.dias = l.prazos.first().copied().filter(|_| !l.continuo);
    let dose = dia[0].0;
    if dia.iter().all(|(d, _)| *d == dose) {
        l.dose = dose;
        let soma: i32 = dia.iter().filter_map(|(_, v)| *v).sum();
        l.vezes = Some(soma).filter(|v| *v > 0 && *v <= 24);
    }
    l.por_dia =
        dia.iter().map(|(d, v)| Some((*d)? * f64::from((*v)?))).sum::<Option<f64>>().filter(|v| *v > 0.0);
    // Em cada olho, a conta dobra, e ninguém compra colírio por gota.
    if por_lado {
        l.por_dia = None;
    }
}

/// Como se conta o que tem este nome, quando nem o catálogo nem a frase dizem: "cetoconazol creme", "dipirona gotas".
#[must_use]
pub fn unidade_do_nome(nome: &str) -> &'static str {
    let n = limpa(nome);
    let tem = |l: &[&str]| n.split(|c: char| !c.is_alphanumeric()).any(|w| l.contains(&w));
    if tem(&["creme", "pomada", "gel", "locao", "xampu", "shampoo", "sabonete", "esmalte"]) {
        "aplicação"
    } else if tem(&["gotas", "colirio"]) {
        "gota"
    } else if tem(&["xarope", "suspensao"]) || n.contains("/ml") || n.contains("/5") {
        "ml"
    } else if tem(&["spray", "aerossol"]) {
        "jato"
    } else if tem(&["comprimido", "comprimidos"]) {
        "comprimido"
    } else if tem(&["capsula", "capsulas"]) {
        "cápsula"
    } else {
        ""
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ritmo_que_ninguem_segue_e_ritmo_que_parece_outro() {
        for t in ["de 03 em 01 horas", "de 5 em 5 horas", "13/8h", "7/7 h", "de oito em seis horas"] {
            assert!(le(&format!("1 comprimido {t}")).impossivel.is_some(), "{t}");
        }
        assert_eq!(le("1 comprimido 4/6h se dor").dubio.as_deref(), Some("4/6h"));
        for t in [
            "1 comprimido 8h/8h",
            "1 comprimido 8h/20h",
            "1 adesivo de 72 em 72 horas",
            "1 comprimido de 36/36h",
            "1 gota de hora em hora",
            "aferir pressão 13/8",
            "1/2 cp à noite",
            "1 comprimido, retorno 12/08 às 9 horas",
            "1 ampola de 15 em 15 dias",
            "1 comprimido a cada 4 a 6 horas",
            "1 comprimido, começar em 12/12",
        ] {
            let l = le(t);
            assert!(l.impossivel.is_none() && l.dubio.is_none(), "{t}: {l:?}");
        }
    }

    #[test]
    fn so_preenche_o_que_entendeu_inteiro() {
        let conta = |t: &str| {
            let l = le(t);
            (l.inteira, l.dose, l.vezes, l.dias, l.total)
        };
        assert_eq!(conta("1 comprimido de 8/8h por 7 dias"), (true, Some(1.0), Some(3), Some(7), None));
        assert_eq!(conta("1x ao dia por 10 dias, 10 comprimidos"), (true, None, Some(1), Some(10), Some(10)));
        assert_eq!(
            conta("1 cápsula de 6/6h por 7 dias, iniciar 08/08"),
            (true, Some(1.0), Some(4), Some(7), None)
        );
        assert_eq!(
            conta("1 cp 12/12h por 7 dias (reavaliar em 12/01)"),
            (true, Some(1.0), Some(2), Some(7), None)
        );
        assert!(!conta("1 cp 12/12h por 7 dias, iniciar com 2").0);
        assert_eq!(
            conta("1 (um) comprimido 12/12 horas por 7 (sete) dias"),
            (true, Some(1.0), Some(2), Some(7), None)
        );
        assert_eq!(conta("1cp de 12/12hs p/ 7 dias"), (true, Some(1.0), Some(2), Some(7), None));
        let l = le("1 comprimido de 12/12h se a pressão passar de 14/9, 60 comprimidos");
        assert_eq!((l.inteira, l.doses, l.total), (false, vec![1.0], Some(60)));
        assert_eq!(conta("2 cp 12/12h 14 dias"), (true, Some(2.0), Some(2), Some(14), None));
        assert!(conta("dose única").0);
        for t in [
            "1 comprimido 8/8h por 7 dias, depois 1 por dia",
            "1 a 2 comprimidos de 6/6h",
            "1 comprimido à noite até melhorar",
            "1 comprimido pela manhã por 5 dias, reduzir à metade",
            "1 comprimido de 12/12h, não tomar aos domingos",
        ] {
            let l = le(t);
            assert!(!l.inteira && l.dose.is_none() && l.vezes.is_none() && l.dias.is_none(), "{t}: {l:?}");
        }
        assert_eq!(le("1 comprimido de manhã e 2 à noite por 10 dias").por_dia, Some(3.0));
        assert!(le("6 comprimidos uma vez por semana").certos_dias);
    }
}
