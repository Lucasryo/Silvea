//! O que é de saúde numa planilha de gente, pelo jeito de dizer. Nenhuma lista de nomes de coluna chega ao fim: por isso a
//! palavra vale na coluna e na célula, a proibição vence o remédio, e o que não se reconhece fica escrito para quem atende.
//!
//! As palavras são do dia a dia de recepção e consultório, e não de norma. Pedem leitura de profissional de saúde.

use super::{entende::limpo, mudanca::linha::vazio};

fn comeca(p: &str, l: &[&str]) -> bool {
    l.iter().any(|x| p.starts_with(x))
}

/// "Alergista" e "alergologista" são gente, e não alergia.
fn e_alergia(p: &str) -> bool {
    comeca(p, &["alerg", "allerg"]) && !comeca(p, &["alergist", "alergologi"])
}

/// A frase fala de não dar, não tomar, não usar. "Não pode vir de manhã" não é disso.
fn proibe(l: &str) -> bool {
    const DO_BALCAO: &[&str] = &[
        "vir", "falt", "ser", "ir", "pag", "atend", "agend", "marc", "esper", "fal", "lig", "sub", "desc",
        "and", "de", "na", "no", "pela", "pelo", "segund", "terc", "quart", "quint", "sext", "sabad", "manh",
        "tard", "recib", "retorn", "nota", "atestad", "encaix", "atras", "remarc", "telefon", "mensag",
        "whats", "ate", "antes", "depois", "hoje", "chegar", "sair", "ficar", "entrar", "dirig", "ela",
        "ele", "em",
    ];
    let p: Vec<&str> = l.split(' ').collect();
    (0..p.len()).any(|i| {
        let depois = match p[i..] {
            ["nao" | "n", "pode" | "podem", ref r @ ..] => r,
            [
                "nao" | "n",
                "tomar" | "usar" | "dar" | "tolera" | "administrar" | "prescrever" | "receitar",
                ref r @ ..,
            ]
            | ["evitar" | "evite" | "evita" | "proibir", ref r @ ..] => r,
            _ => return false,
        };
        depois.first().is_none_or(|d| !comeca(d, DO_BALCAO))
    })
}

/// A coluna diz que o que vem nela faz mal. O segundo diz se é certo ou só um aviso, como "Atenção".
pub fn coluna_que_faz_mal(nome: &str) -> Option<bool> {
    if e_da_familia(nome) {
        return None;
    }
    let l = limpo(nome);
    let tem = |f: &str| format!(" {l} ").contains(&format!(" {f} "));
    let certo = l.split(' ').any(|p| {
        e_alergia(p)
            || comeca(
                p,
                &[
                    "anafil",
                    "intoler",
                    "hipersens",
                    "sensibil",
                    "contraindic",
                    "reaca",
                    "reaco",
                    "reage",
                    "proib",
                    "evit",
                ],
            )
            || matches!(p, "ram" | "alg")
    }) || proibe(&l)
        || ["contra indic", "efeito colat", "efeitos colat", "efeito adv", "efeitos adv"]
            .iter()
            .any(|f| l.contains(f))
        || ["passa mal", "passou mal", "passam mal", "faz mal", "fez mal", "deu mal"].iter().any(|f| tem(f));
    if certo {
        return Some(true);
    }
    l.split(' ')
        .any(|p| {
            matches!(p, "cuidado" | "cuidados")
                || comeca(p, &["atenc", "alerta", "restric", "risco", "perigo"])
        })
        .then_some(false)
}

/// A coluna é a de alergias, com qualquer coisa ao redor: "Alergia?", "ALÉRGICO(A)", "Tem alergia a algum remédio?".
pub fn e_a_coluna_de_alergia(nome: &str) -> bool {
    !e_da_familia(nome) && limpo(nome).split(' ').any(e_alergia)
}

/// "Mãe alérgica?" e "Alguém na família tem alergia?" falam de outra pessoa. O filho não entra: na ficha de criança, é ele.
fn e_da_familia(nome: &str) -> bool {
    const QUEM: &[&str] = &[
        "mae",
        "pai",
        "pais",
        "irma",
        "irmao",
        "irmaos",
        "irmas",
        "avo",
        "avos",
        "tio",
        "tia",
        "primo",
        "prima",
        "familia",
        "familiar",
        "familiares",
        "parente",
        "parentes",
        "conjuge",
        "marido",
        "esposa",
    ];
    let l = limpo(nome);
    let p: Vec<&str> = l.split(' ').collect();
    let onde = |f: &dyn Fn(&str) -> bool| p.iter().position(|p| f(p));
    onde(&|p| QUEM.contains(&p)).is_some_and(|i| onde(&e_alergia).is_none_or(|a| i < a))
}

/// "Alergia a penicilina", "Alergia: látex?": a coluna é de uma alergia só, e diz qual. "Alergia a algum remédio?" não diz.
/// Na coluna que alguém apontou como de alergia, o nome inteiro é o que ela diz: "Penicilina?".
pub fn de_que_e_a_coluna(nome: &str) -> Option<String> {
    let nome = super::cabecalho::partes(nome).1;
    const SEM_NOME: &[&str] = &[
        "a",
        "ao",
        "aos",
        "as",
        "o",
        "os",
        "de",
        "da",
        "do",
        "das",
        "dos",
        "e",
        "ou",
        "com",
        "por",
        "para",
        "s",
        "n",
        "sim",
        "nao",
        "x",
        "tem",
        "possui",
        "ha",
        "qual",
        "quais",
        "que",
        "algo",
        "tipo",
        "tipos",
        "lista",
        "descricao",
        "obs",
        "historico",
        "paciente",
    ];
    let generica = |p: &str| {
        comeca(
            p,
            &[
                "medicament",
                "remedi",
                "aliment",
                "substanc",
                "produt",
                "algum",
                "outr",
                "conhecid",
                "relatad",
                "informad",
                "respirat",
                "grave",
                "droga",
                "intoler",
                "reaca",
                "reaco",
                "restric",
            ],
        )
    };
    let fica: Vec<&str> = nome
        .split(|c: char| !(c.is_alphanumeric() || c == '-'))
        .filter(|p| {
            let l = limpo(p);
            !l.is_empty()
                && !e_alergia(&l)
                && !SEM_NOME.contains(&l.as_str())
                && !generica(&l)
                && !l.bytes().all(|b| b.is_ascii_digit())
        })
        .collect();
    (!fica.is_empty()).then(|| fica.join(" "))
}

/// "Alergia a penicilina", "Alergia: látex?": depois da palavra vem o "a" ou os dois pontos, e então a substância.
pub fn e_de_uma_alergia_so(nome: &str) -> bool {
    let nome = super::cabecalho::partes(nome).1;
    let mut p = nome.split_whitespace().skip_while(|p| !e_alergia(&limpo(p)));
    let Some(alergia) = p.next() else { return false };
    (alergia.ends_with(':')
        || p.next().is_some_and(|p| matches!(limpo(p).as_str(), "a" | "ao" | "aos" | "as")))
        && de_que_e_a_coluna(nome).is_some()
}

/// A coluna diz que a pessoa usa aquele remédio hoje. O que é proibido, passou ou foi só receitado não é remédio em uso.
pub fn coluna_de_remedio_em_uso(nome: &str) -> bool {
    let l = limpo(nome);
    let p: Vec<&str> = l.split(' ').collect();
    let ha = |f: &dyn Fn(&str) -> bool| p.iter().any(|x| f(x));
    let remedio = ha(&|x| comeca(x, &["remedi", "medicament", "medicac"]) || matches!(x, "med" | "meds"));
    let usa = ha(&|x| {
        matches!(
            x,
            "uso"
                | "usa"
                | "usando"
                | "toma"
                | "tomando"
                | "atual"
                | "atuais"
                | "hoje"
                | "diario"
                | "diarios"
                | "fixo"
                | "fixos"
                | "continuo"
                | "continua"
        )
    });
    let passou = ha(&|x| {
        comeca(
            x,
            &[
                "ja", "antig", "anterior", "suspens", "parou", "preter", "prescrit", "receitad", "tentou",
                "tentad", "nao", "indicad", "sugerid", "estoque",
            ],
        )
    });
    let so_uso = ["uso continuo", "em uso", "faz uso", "uso diario"].iter().any(|f| l.contains(f));
    (remedio && usa || so_uso) && !passou && coluna_que_faz_mal(nome).is_none()
}

/// A pessoa escreveu para dizer que não há.
pub fn nega(t: &str) -> bool {
    let l = limpo(t);
    if proibe(&l) {
        return false;
    }
    matches!(
        l.as_str(),
        "" | "nada"
            | "nao"
            | "n"
            | "nenhum"
            | "nenhuma"
            | "nda"
            | "ndn"
            | "nkda"
            | "negativo"
            | "nega"
            | "desconhece"
            | "nao informado"
            | "0"
            | "ok"
            | "normal"
            | "nunca"
    ) || [
        "nega ",
        "nada ",
        "nao ",
        "n tem",
        "n ha",
        "n possui",
        "sem ",
        "nenhum ",
        "nenhuma ",
        "desconhece ",
        "nunca ",
    ]
    .iter()
    .any(|p| l.starts_with(p))
}

/// A alergia que se conta é de alguém da família: "mãe alérgica a dipirona". "Mãe relata alergia" é da pessoa mesmo.
pub fn de_parente(t: &str) -> bool {
    // "Neto: leite" diz de quem é antes dos dois-pontos.
    let antes = t.split_once(':').map(|x| limpo(x.0));
    let l = antes.clone().unwrap_or_else(|| limpo(t));
    let mut p = l.split(' ').skip_while(|p| matches!(*p, "a" | "o" | "sua" | "seu"));
    let quem = p.next().unwrap_or("").trim_end_matches('s');
    matches!(
        quem,
        "mae"
            | "pai"
            | "filho"
            | "filha"
            | "irma"
            | "irmao"
            | "avo"
            | "tio"
            | "tia"
            | "primo"
            | "prima"
            | "neto"
            | "neta"
            | "marido"
            | "esposa"
            | "esposo"
            | "mulher"
            | "familia"
            | "familiar"
            | "parente"
    ) && p.next().map_or(antes.is_some(), |p| {
        comeca(p, &["alerg"]) || matches!(p, "tem" | "teve" | "e" | "com" | "sao")
    })
}

/// Disse só que tem, sem dizer a quê.
pub fn so_sim(t: &str) -> bool {
    matches!(limpo(t).as_str(), "sim" | "s" | "tem" | "possui" | "positivo" | "x" | "yes")
}

/// Diabetes, pressão, cirurgia, uso de remédio: o que a recepção não lê.
pub fn fala_de_saude(l: &str) -> bool {
    let p: Vec<&str> = l.split(' ').collect();
    p.iter().enumerate().any(|(i, x)| {
        comeca(
            x,
            &[
                "asma",
                "bronqu",
                "hiperten",
                "hipotir",
                "hipertir",
                "diabet",
                "cirurg",
                "operad",
                "operou",
                "cancer",
                "tumor",
                "hiv",
                "aids",
                "depress",
                "ansied",
                "epilep",
                "convuls",
                "gravid",
                "gestant",
                "gestac",
                "cardia",
                "cardio",
                "infart",
                "avc",
                "derram",
                "tireo",
                "renal",
                "hepat",
                "tubercul",
                "remedio",
                "medicament",
                "medicac",
                "surd",
                "cego",
                "cega",
                "cadeirant",
                "autis",
                "tdah",
                "alcool",
                "fuma",
                "tabag",
                "droga",
                "psiqui",
                "psicol",
                "doenc",
                "diagnos",
                "sintom",
                "insulin",
                "colesterol",
                "marcapass",
                "anticoag",
                "hemofil",
                "transplant",
                "quimio",
                "radioter",
                "enxaquec",
                "artros",
                "artrit",
                "fibromi",
                "obesid",
                "alzheimer",
                "parkinson",
            ],
        ) || matches!(
            *x,
            "has" | "dm" | "dm1" | "dm2" | "ist" | "dst" | "dor" | "dores" | "febre" | "pressao"
        ) || (x.ends_with("mg") && x.len() > 2 && x.as_bytes()[0].is_ascii_digit())
            || (matches!(*x, "mg" | "mcg" | "ml") && i > 0 && p[i - 1].bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Este pedaço fala de alergia ou de reação?
fn pedaco_de_reacao(t: &str) -> bool {
    let l = limpo(t);
    let p: Vec<&str> = l.split(' ').collect();
    let n = p.len();
    if [
        "nega",
        "sem alerg",
        "sem reac",
        "nao tem alerg",
        "nao possui alerg",
        "nao e alerg",
        "nao alerg",
        "nunca teve",
        "nenhuma alerg",
        "nenhuma reac",
        "desconhece",
    ]
    .iter()
    .any(|f| format!(" {l}").contains(&format!(" {f}")))
    {
        return false;
    }
    p.iter().any(|x| {
        e_alergia(x)
            || comeca(
                x,
                &["anafil", "hipersens", "intoler", "urticar", "empol", "empip", "broncoes", "contraindic", "proibid", "angioed", "inchou", "inchac", "incha", "coceir", "cocou", "reaca", "reaco", "reage", "reagiu", "glote"],
            )
            || matches!(*x, "rash" | "choque")
            // "AAS piora" é do remédio; "dor que piora à noite" é da queixa.
            || (comeca(x, &["pior"]) && n <= 3)
    }) || ["passa mal", "passou mal", "faz mal", "fez mal", "contra indic", "efeito colat"].iter().any(|f| l.contains(f))
        || proibe(&l)
}

/// Só a substância: sem "alérgica a", "não pode tomar", "sim". Não sobrando nada, fica o pedaço inteiro.
pub fn substancia(t: &str) -> String {
    let t = t.trim_matches(|c: char| !c.is_alphanumeric() && c != ')');
    let primeira = limpo(t.split_whitespace().next().unwrap_or(""));
    let sai = |p: &str| {
        e_alergia(p)
            || matches!(
                p,
                "" | "sim"
                    | "s"
                    | "paciente"
                    | "pcte"
                    | "tem"
                    | "possui"
                    | "a"
                    | "ao"
                    | "aos"
                    | "as"
                    | "o"
                    | "os"
                    | "de"
                    | "da"
                    | "do"
                    | "para"
                    | "com"
                    | "nao"
                    | "n"
                    | "pode"
                    | "tomar"
                    | "toma"
                    | "usar"
                    | "dar"
                    | "receber"
                    | "evitar"
                    | "evite"
                    | "e"
                    | "medicamentosa"
                    | "grave"
                    | "severa"
                    | "tolera"
                    | "historico"
                    | "remedio"
                    | "remedios"
            )
    };
    let solta = e_alergia(&primeira)
        || matches!(
            primeira.as_str(),
            "sim"
                | "s"
                | "paciente"
                | "pcte"
                | "tem"
                | "possui"
                | "nao"
                | "n"
                | "evitar"
                | "evite"
                | "historico"
        );
    if !solta {
        return t.to_owned();
    }
    let mut resto = t;
    while let Some(p) = resto.split_whitespace().next().filter(|p| sai(&limpo(p))) {
        resto = resto.trim_start()[p.len()..].trim_start_matches(|c: char| !c.is_alphanumeric());
    }
    if resto.chars().filter(|c| c.is_alphabetic()).count() < 2 {
        t.to_owned()
    } else {
        resto.trim().to_owned()
    }
}

/// O que nesta célula pode ser alergia, uma por pedaço. Vale pela palavra da célula e, na coluna que avisa de algo que faz
/// mal, por qualquer coisa escrita. `coluna` vazia é a de um campo conhecido, em que só a célula fala.
pub fn talvez_alergia(coluna: &str, v: &str) -> Vec<String> {
    if vazio(v) || !v.chars().any(char::is_alphanumeric) {
        return vec![];
    }
    let coluna = if coluna.is_empty() { None } else { coluna_que_faz_mal(coluna) };
    let do_balcao = || {
        let l = limpo(v);
        l.split(' ').count() > 5
            || l.split(' ').any(|p| {
                comeca(
                    p,
                    &[
                        "paga", "pago", "deb", "inadimp", "atras", "falt", "lig", "manh", "tard", "noite",
                        "horar", "recib", "nota", "prefer", "filh", "mae", "avis", "cham", "remarc",
                        "encaix", "whats", "vip", "prior",
                    ],
                )
            })
    };
    let pela_coluna = coluna == Some(true) || (coluna == Some(false) && !do_balcao());
    if so_sim(v) {
        return if coluna == Some(true) { vec!["Disse que sim, sem dizer a quê".into()] } else { vec![] };
    }
    let mut sai: Vec<String> = vec![];
    let mut poe = |t: &str| {
        let s: String = substancia(t).chars().take(120).collect();
        let s = s.trim().to_owned();
        if s.chars().count() >= 2 && !sai.iter().any(|x| limpo(x) == limpo(&s)) {
            sai.push(s);
        }
    };
    for frase in v.split([';', '\n', '.']).filter(|f| f.chars().any(char::is_alphabetic)) {
        // "Alérgica a dipirona, iodo e sulfa": o que vem depois da vírgula ainda é alergia, até virar outro assunto.
        let mut vale = false;
        for p in frase.split([',', '/']) {
            let l = limpo(p);
            if l.is_empty() || so_sim(p) {
                continue;
            }
            let fala = pedaco_de_reacao(p);
            vale = fala || (vale && !nega(p) && !fala_de_saude(&l) && l.split(' ').count() <= 3);
            if vale || (pela_coluna && !nega(p)) {
                poe(p);
            }
        }
    }
    sai
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn de_quem_e_a_alergia() {
        for t in ["mãe alérgica a dipirona", "Neto: leite", "a irmã tem alergia a iodo", "pai é alérgico"]
        {
            assert!(de_parente(t), "{t}");
        }
        for t in
            ["mãe relata alergia a dipirona", "dipirona", "Alergia: leite", "filho", "leite (mãe contou)"]
        {
            assert!(!de_parente(t), "{t}");
        }
        for c in ["Mãe alérgica?", "Alguém na família tem alergia?", "Cuidadora", "Cuidador"] {
            assert!(!e_a_coluna_de_alergia(c) && coluna_que_faz_mal(c).is_none(), "{c}");
        }
        assert!(e_a_coluna_de_alergia("Alergia (mãe informou)") && coluna_que_faz_mal("CUIDADO!!").is_some());
        assert!(nega("ñ tem") && nega("Nunca") && !nega("naproxeno"));
    }
}
