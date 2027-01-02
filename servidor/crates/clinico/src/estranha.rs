//! A reação dita com palavra que a Silvea não conhece: "ficou toda ___ depois de dipirona", "___ com cefalexina",
//! "amoxicilina deu ___". A regra é ao contrário das outras listas: conhecido é o que não é reação, e o resto pergunta.

use crate::relido::{NEGA, Texto, com_ordem, comeca, desfaz, hipotese, nao_e_dela, numero};

/// O que se diz de um remédio sem ser reação: ajudou, foi usado, ou fez o que a bula conta e não é alergia. Com menos de
/// quatro letras vale inteira, e com quatro ou mais vale pelo começo. Pede leitura de profissional.
#[rustfmt::skip]
const CALMO: &[&str] = &[
    "melhor", "alivi", "passou", "usou", "usav", "usan", "tomou", "tomav", "toman", "inici", "comec", "volt", "retorn", "veio", "vem",
    "vinh", "segu", "mant", "control", "compens", "trat", "medic", "orient", "prescr", "receit", "renov", "troc", "substit", "suspen",
    "parou", "parar", "parei", "interromp", "aument", "reduz", "diminu", "ajust", "dorm", "acord", "engord", "emagrec", "ganh", "perd",
    "acompanh", "persist", "recorr", "respond", "toler", "adapt", "combin", "associ", "compr", "receb", "aplic", "fuma", "fumo", "bebe",
    "comeu", "aliment", "cheg", "procur", "pedi", "pede", "quer", "relat", "refer", "conta", "contou", "diz", "disse", "inform",
    "compare", "aceit", "concord", "complet", "termin", "acab", "esquec", "curou", "cicatriz", "regul", "estabil", "normaliz", "baix",
    "subiu", "caiu", "cede", "resolv", "desapar", "sumi", "ameniz", "atenu", "cess", "reavali", "pior", "encaminh", "solicit", "realiz",
    "ajud", "funcion", "surti", "certo", "bom", "boa", "bem", "otim", "tranquil", "normal", "igual", "assintom", "satisf", "parcial",
    "total", "alta", "efeito", "benefici", "sucesso", "resultad", "conseg", "deixou", "parec", "ficaram", "nasceu", "mudou",
    "dor", "dores", "doi", "febr", "cefal", "enxaquec", "nause", "enjo", "vomit", "diarr", "azia", "epigastr", "estomag", "gastr",
    "reflux", "queimac", "tont", "sonol", "sono", "insoni", "toss", "seca", "seco", "tremor", "ansie", "depress", "humor", "peso",
    "apetit", "libid", "cansa", "fadig", "fraquez", "constip", "intestin", "sangr", "hipoglic", "glicem", "glicos", "press", "pulso",
    "pa", "fc", "itu", "has", "dm", "ubs", "upa", "sus", "dia", "mes", "ano", "vez", "hemoglob", "exam", "labor", "consult", "dose",
    "dias", "seman", "meses", "anos", "hora", "noit", "manha", "tard", "vezes", "hoje", "ontem", "sintom", "quadro", "queix", "crise",
    "gripe", "infecc", "pneumon", "amigdal", "sinusit", "otit", "cistit", "gesta", "gravid", "cirurg", "procedim", "diabet", "hipert",
    "hipot", "colest", "triglic", "convuls", "epilep", "asma", "dpoc", "rinit", "trabalh", "viaj", "casa", "particular", "farmac",
    "vacin", "plano", "nada", "nenhum", "esquema", "ciclo", "terapi", "conduta", "espasm", "contratur", "colic", "edema", "perna",
    "tornoz", "membro", "menstru", "lombalg", "artral", "mialg", "inflam", "congest", "coriza", "fisioter", "sessao", "sessoes",
];
/// Liga, aponta ou repete: não diz nada do que houve.
#[rustfmt::skip]
const NEUTRA: &[&str] = &[
    "a", "o", "as", "os", "e", "de", "da", "do", "das", "dos", "na", "no", "nas", "nos", "em", "um", "uma", "uns", "umas", "que", "se", "ao",
    "aos", "ela", "ele", "dela", "dele", "eu", "me", "lhe", "nela", "nele", "paciente", "pac", "pct", "menor", "crianca", "ja", "la", "ai",
    "so", "mais", "todo", "toda", "todos", "todas", "tudo", "muito", "muita", "meio", "super", "entao", "depois", "apos", "quando", "logo",
    "com", "por", "causa", "foi", "era", "esta", "estava", "ser", "sendo", "tem", "tinha", "ter", "antes", "durante", "tambem", "sempre",
    "outra", "outro", "foram", "ha", "uso", "remedio", "medicamento", "comprimido", "comprimidos", "infancia", "usar", "tomar", "fazer",
];
const APOIO: &[&str] =
    &["fico", "fica", "deu", "dava", "teve", "apresent", "sentiu", "fez", "virou", "deix", "evolui"];

fn calma(w: &str) -> bool {
    CALMO.iter().any(|c| if c.len() < 4 { w == *c } else { w.starts_with(c) })
}
fn apoia(w: &str) -> bool {
    APOIO.iter().any(|a| w.starts_with(a))
}
/// "Pipocou", "abriu": conta o que aconteceu, com verbo de todo dia ou com um que ninguém conhece.
fn aconteceu(w: &str) -> bool {
    w.len() >= 4 && ["ou", "eu", "iu"].iter().any(|f| w.ends_with(f)) && !apoia(w)
}

/// Alguma coisa aconteceu com a pessoa por causa do nome em `i..f`, dentro de `a..b`, e não é nada do que se conhece?
pub(crate) fn estranha(t: &Texto, (a, b): (usize, usize), (i, f): (usize, usize)) -> bool {
    if com_ordem(t, f) {
        return false;
    }
    let parte = |k: usize| t.p[k].corta || matches!(t.w(k), "mas" | "porem");
    let acaba = |k: usize| (k + 1..b).find(|x| parte(*x)).unwrap_or(b);
    // `apoiada`: precisa de um verbo que conte o que houve. "Losartana com anlodipino" não conta nada.
    let houve = |x: usize, y: usize, apoiada: bool| {
        let l: Vec<&str> = (x..y).map(|k| t.w(k)).filter(|w| w.len() > 1 && !numero(w)).collect();
        if l.iter().any(|w| NEGA.contains(w) || (calma(w) && !apoia(w)))
            || l.iter().take(2).any(|w| *w == "para")
        {
            return false;
        }
        l.iter().any(|w| !NEUTRA.contains(w) && !apoia(w))
            && (!apoiada || l.iter().any(|w| apoia(w) || aconteceu(w)))
    };
    let dela = |k: usize| !nao_e_dela(t, k) && !hipotese(t, k) && !desfaz(t, f);
    let ini = (a..=i).rev().find(|k| parte(*k)).unwrap_or(a);
    // De trás para a frente, até o que liga o nome ao que houve.
    #[rustfmt::skip]
    let miudo = [
        "a", "o", "as", "os", "ao", "de", "da", "do", "que", "ela", "ele", "uma", "um", "injecao", "comprimido", "uso", "remedio", "tomar", "tomou",
        "toma", "tomava", "usar", "usou", "usa", "usava", "recebeu", "receber", "aplicou",
    ];
    if let Some(k) = (ini..i).rev().find(|k| !miudo.contains(&t.w(*k))) {
        let w = t.w(k);
        let tempo = matches!(w, "apos" | "depois" | "quando" | "causa" | "sempre");
        if (tempo || w == "com") && dela(k) {
            // "Após dipirona, pipocou o corpo todo": o que houve vem depois.
            if tempo && (ini..k).all(|x| NEUTRA.contains(&t.w(x))) {
                let de = acaba(f - 1);
                if (f < de && houve(f, de, true)) || (de < b && houve(de, acaba(de), true)) {
                    return true;
                }
            } else if houve(ini, k, !tempo) {
                return true;
            }
        }
    }
    let fim = acaba(f - 1);
    if f >= fim || !dela(i) {
        return false;
    }
    // "Tomou nimesulida e a cara ficou um balão".
    if t.w(f) == "e" {
        let tomou = (ini..i).any(|k| matches!(t.w(k), "tomou" | "usou" | "recebeu" | "aplicou"));
        return tomou && houve(f + 1, fim, true);
    }
    // Quem está em uso conta outra coisa depois do nome: "em uso de losartana fez ecocardiograma".
    if (ini..i).any(|k| matches!(t.w(k), "uso" | "usa" | "toma" | "tomando" | "usando" | "segue" | "mantem"))
    {
        return false;
    }
    // "Amoxicilina deixou ela marcada", "cefalexina estufou o rosto", "dipirona jamais".
    let v = t.w(f);
    let fez = matches!(v, "da" | "deu" | "dava" | "deram" | "fez" | "faz" | "trouxe")
        || comeca(v, &["caus", "provoc", "deix", "desencad"]);
    (fez && houve(f + 1, fim, false))
        || (aconteceu(v) && houve(f, fim, true))
        || (v == "jamais" && f + 1 >= fim)
}

#[cfg(test)]
mod testes {
    use crate::{avisos::testes::de_verdade, escrita::le};

    /// Números que parecem sorteados e são sempre os mesmos.
    struct Sorte(u64);
    impl Sorte {
        fn ate(&mut self, n: usize) -> usize {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            usize::try_from((self.0 >> 33) % u64::try_from(n).unwrap()).unwrap()
        }
        fn de<'a>(&mut self, l: &[&'a str]) -> &'a str {
            l[self.ate(l.len())]
        }
        /// Raiz que não existe: "zumbr", "plaf".
        fn raiz(&mut self) -> String {
            let (a, b) = (
                ["br", "cr", "fl", "gr", "pl", "tr", "zl", "x", "j", "ch", "nh", "v"],
                ["a", "e", "i", "o", "u"],
            );
            format!(
                "{}{}{}{}{}",
                self.de(&a),
                self.de(&b),
                self.de(&["mb", "rg", "sc", "lh", "ng", "x", "z"]),
                self.de(&b),
                self.de(&["f", "g", "j", "v", "z", "x"])
            )
        }
    }

    /// Verbo, adjetivo e coisa inventados, no lugar da reação. Nenhuma lista pode conhecer estas palavras, e todas têm de
    /// segurar o remédio.
    #[test]
    fn a_reacao_de_palavra_inventada_pergunta() {
        let (c, mut s) = (de_verdade(), Sorte(20_270_102));
        let remedios = [
            "dipirona",
            "novalgina",
            "amoxicilina",
            "cefalexina",
            "AAS",
            "ibuprofeno",
            "Bactrim",
            "nimesulida",
            "diclofenaco",
            "penicilina",
        ];
        let mut fora = vec![];
        for _ in 0..600 {
            let (r, x) = (s.de(&remedios), s.raiz());
            let quem = s.de(&["", "Ela ", "Paciente ", "A paciente "]);
            let frase = match s.ate(12) {
                0 => format!("{quem}{x}ou com {r}."),
                1 => format!("{quem}ficou toda {x}ada depois de {r}."),
                2 => format!("{quem}ficou {x}ida quando tomou {r}."),
                3 => format!("{} deu {x}o no corpo.", r),
                4 => format!("{} deixou ela {x}ada.", r),
                5 => format!("Edema {x}al após {r}, {x}ite após {r}."),
                6 => format!("Após {r}, {x}ou a pele."),
                7 => format!("{quem}tomou {r} e {x}ou inteira."),
                8 => format!("{quem}teve {x}ose com {r}."),
                9 => format!("RAM: {r} ({x}ite)."),
                10 => format!("{} {x}ou o rosto dela.", r),
                _ => format!("Nega alergias, só à {r}, que {x}ou."),
            };
            if le(&frase, false, &c).achadas.is_empty() {
                fora.push(frase);
            }
        }
        assert!(fora.is_empty(), "{} de 600: {:#?}", fora.len(), &fora[..fora.len().min(30)]);
    }

    /// As evoluções comuns não viram alarme: uma em vinte é o teto.
    #[test]
    fn a_evolucao_comum_fica_quieta() {
        let c = de_verdade();
        let todas = [
            include_str!("../tests/evolucoes/primeira.txt"),
            include_str!("../tests/evolucoes/segunda.txt"),
            include_str!("../tests/evolucoes/terceira.txt"),
            include_str!("../tests/evolucoes/quarta.txt"),
            include_str!("../tests/evolucoes/quinta.txt"),
            include_str!("../tests/evolucoes/sexta.txt"),
        ]
        .join("\n");
        let (mut quantas, mut alarmes) = (0, vec![]);
        for bloco in todas.split("\n== ").skip(1) {
            let (titulo, texto) = bloco.split_once('\n').unwrap();
            quantas += 1;
            let l = le(texto, false, &c).achadas;
            if !titulo.contains("alergia") && !l.is_empty() {
                alarmes.push(format!(
                    "{titulo}: {:?}",
                    l.iter().map(|a| (&a.nome, &a.trecho)).collect::<Vec<_>>()
                ));
            }
        }
        assert!(quantas > 100 && alarmes.len() * 20 <= quantas, "{quantas}: {alarmes:#?}");
    }
}
