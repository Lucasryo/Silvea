//! Em que dias tomar, quando não é todo dia.

use crate::texto::{limpa, palavras};

const UNIDADES: [&str; 11] =
    ["um", "uma", "dois", "duas", "tres", "quatro", "cinco", "seis", "sete", "oito", "nove"];
const DEZ_A_DEZENOVE: [&str; 11] = [
    "dez",
    "onze",
    "doze",
    "treze",
    "quatorze",
    "catorze",
    "quinze",
    "dezesseis",
    "dezessete",
    "dezoito",
    "dezenove",
];
const DEZENAS: [&str; 8] =
    ["vinte", "trinta", "quarenta", "cinquenta", "sessenta", "setenta", "oitenta", "noventa"];
const CENTENAS: [&str; 4] = ["cem", "cento", "duzentos", "trezentos"];

/// Número de dias como se escreve em receita, em algarismo ou por extenso. "Meio dia" é hora.
fn numero(x: &str) -> bool {
    [&UNIDADES[..], &DEZ_A_DEZENOVE, &DEZENAS, &CENTENAS].iter().any(|l| l.contains(&x))
        || (!x.is_empty() && x.bytes().all(|c| c.is_ascii_digit()))
}

fn dia(x: &str) -> bool {
    matches!(x, "dia" | "dias")
}

fn semana_ou_mes(x: &str) -> bool {
    matches!(x, "semana" | "semanas" | "mes" | "meses")
}

pub(crate) fn tempo(x: &str) -> bool {
    dia(x) || semana_ou_mes(x)
}

const DIAS: [&str; 7] = ["domingo", "segunda", "terca", "quarta", "quinta", "sexta", "sabado"];

/// `sexta`, `sextas`, `sex`, `6a` e `6as`: 5.
fn da_semana(x: &str) -> Option<usize> {
    if let [n @ b'2'..=b'6', b'a'] | [n @ b'2'..=b'6', b'a', b's'] = x.as_bytes() {
        return Some(usize::from(n - b'1'));
    }
    DIAS.iter().position(|d| x == *d || x.strip_suffix('s') == Some(d) || x == &d[..3])
}

/// Em "na segunda semana", segunda é ordem, e não dia.
fn ordem(x: &str) -> bool {
    matches!(
        x,
        "semana"
            | "quinzena"
            | "mes"
            | "dose"
            | "doses"
            | "vez"
            | "fase"
            | "etapa"
            | "metade"
            | "caixa"
            | "cartela"
            | "hora"
            | "noite"
    )
}

/// `3x`, `vez`, `vezes`.
fn vezes(x: &str) -> bool {
    matches!(x, "vez" | "vezes") || x.strip_suffix('x').is_some_and(|q| q.bytes().all(|c| c.is_ascii_digit()))
}

fn sem_unidade(x: &str) -> &str {
    x.trim_end_matches(|c: char| c.is_ascii_lowercase())
}

/// A barra de receita, por extenso: `3x/sem` é por semana, `48/48h` é 48 em 48h. Recebe o texto já limpo.
fn barra(limpo: &str) -> String {
    let fora = |c: char| !c.is_ascii_alphanumeric();
    let limpo = limpo.replace('ª', "a");
    let mut partes = limpo.split('/');
    let mut saida = partes.next().unwrap_or("").to_owned();
    for x in partes {
        let antes = saida.trim_end().rsplit(fora).next().unwrap_or("").to_owned();
        let depois = x.trim_start().split(fora).next().unwrap_or("");
        if matches!(depois, "semana" | "semanas" | "mes") {
            saida.push_str(" por ");
            saida.push_str(x);
        } else if depois == "sem" && !matches!(&*antes, "c" | "com") {
            saida.push_str(" por semana");
            saida.push_str(&x.trim_start()[3..]);
        } else {
            let igual = !antes.is_empty()
                && antes.bytes().all(|c| c.is_ascii_digit())
                && sem_unidade(depois) == antes;
            saida.push_str(if igual { " em " } else { " " });
            saida.push_str(x);
        }
    }
    saida
}

/// O pedaço que fala de outra coisa: "medir a pressão 2 vezes por semana" não diz quando tomar.
fn outra(x: &str) -> bool {
    matches!(
        x,
        "medir"
            | "meca"
            | "medida"
            | "medidas"
            | "pressao"
            | "glicemia"
            | "pesar"
            | "exercicio"
            | "exercicios"
            | "exame"
            | "exames"
            | "consulta"
            | "consultas"
    ) || ["caminh", "retorn", "volt"].iter().any(|c| x.starts_with(c))
}

/// Depois de "a cada" ou "de 3 em": passa de um dia?
fn espaca(p: &[String]) -> bool {
    let em = |n: usize| p.get(n).map_or("", String::as_str);
    // "Vinte e um" é um número só.
    let mut k = 0;
    while numero(em(k)) || (k > 0 && em(k) == "e" && numero(em(k + 1))) {
        k += 1;
    }
    if tempo(em(k)) {
        return !dia(em(k)) || (k > 0 && !matches!(em(0), "1" | "um" | "uma"));
    }
    let hora = |x: &str| matches!(x, "h" | "hs" | "hora" | "horas");
    // Trinta horas ou mais, por extenso.
    if hora(em(k)) && (DEZENAS[1..].contains(&em(0)) || CENTENAS.contains(&em(0))) {
        return true;
    }
    let resto = em(0).trim_start_matches(|c: char| c.is_ascii_digit());
    let horas = em(0)[..em(0).len() - resto.len()].parse::<u32>().unwrap_or(0);
    let unidade = if resto.is_empty() { em(k) } else { resto };
    horas > 24 && hora(unidade)
}

/// A frase dá os dias certos de tomar, e não todo dia: "1 dia sim, 1 dia não", "a cada 3 dias", "3x/semana",
/// "seg, qua e sex", "2ª a 6ª", "no fim de semana", "pausa de 7 dias". A tela lê igual, em `web/src/receita/ritmo.ts`,
/// e as frases de prova são as mesmas, em `tests/ritmo.json`: mudou um, muda o outro.
pub(crate) fn tem_dias_certos(frase: &str) -> bool {
    let p: Vec<String> = barra(&limpa(frase))
        .split(['.', ',', ';', '\n'])
        .map(palavras)
        .filter(|x| !x.iter().any(|x| outra(x)))
        .flatten()
        .collect();
    let em = |n: usize| p.get(n).map_or("", String::as_str);
    let antes = |n: usize, k: usize| n.checked_sub(k).map_or("", em);
    // As sete vezes da semana são todo dia: `k` palavras antes de `n`.
    let sete = |n: usize, k: usize| {
        antes(n, k) == "7x"
            || matches!(antes(n, k), "dias" | "vez" | "vezes") && matches!(antes(n, k + 1), "7" | "sete")
    };
    // "Até sexta" é prazo, e "inclusive aos domingos" é todo dia.
    let solto = |n: usize| {
        p[..n]
            .iter()
            .rev()
            .map(String::as_str)
            .find(|x| {
                !matches!(*x, "a" | "o" | "as" | "os" | "ao" | "aos" | "na" | "no" | "nas" | "nos" | "de")
            })
            .is_some_and(|x| matches!(x, "ate" | "inclusive" | "tambem" | "mesmo"))
    };
    (0..p.len()).any(|n| {
        let (x, a, d) = (em(n), antes(n, 1), em(n + 1));
        match x {
            "sim" => return tempo(a),
            "pares" | "impares" | "uteis" => return a == "dias",
            "cada" if espaca(&p[n + 1..]) => return true,
            "em" if numero(a) && (a == d || a == sem_unidade(d)) => return espaca(&p[n + 1..]),
            "intervalo" => return d == "de" && espaca(p.get(n + 2..).unwrap_or_default()),
            "ciclo" | "ciclos" => return true,
            "quinzena" => return matches!(a, "cada" | "por" | "toda"),
            "fim" | "fins" | "final" | "finais" => return d == "de" && em(n + 2) == "semana" && !solto(n),
            _ if vezes(x) && matches!(d, "semana" | "semanas") => return !sete(n, 0),
            "por" | "na" | "no" | "ao" | "a" | "todo" | "toda" | "todos" | "todas" => {
                let k = if matches!(d, "as" | "os") { n + 2 } else { n + 1 };
                if semana_ou_mes(em(k)) {
                    return !sete(n, 1) && (x == "por" || x.starts_with("tod") || vezes(a) || dia(a));
                }
            }
            _ => {}
        }
        if ["alterna", "intercala"].iter().any(|c| x.starts_with(c)) {
            return tempo(a) || tempo(d) || tempo(em(n + 2));
        }
        if ["semanal", "semanais", "mensal", "mensais", "quinzenal", "quinzenais", "pausa", "descanso"]
            .iter()
            .any(|c| x.starts_with(c))
        {
            return true;
        }
        let Some(este) = da_semana(x) else { return false };
        if solto(n) {
            return false;
        }
        if x.ends_with('s') {
            return true;
        }
        if matches!(a, "todo" | "toda" | "cada" | "so" | "somente" | "apenas" | "exceto" | "menos") {
            return x != "ter";
        }
        let liga = |x: &&String| {
            matches!(
                x.as_str(),
                "feira" | "e" | "a" | "as" | "ao" | "aos" | "na" | "no" | "nas" | "nos" | "ou" | "ate"
            )
        };
        let vao: Vec<&String> = p[n + 1..].iter().take_while(liga).collect();
        if let Some(outro) = da_semana(em(n + 1 + vao.len())) {
            // "De segunda a domingo" são os sete.
            let corre =
                vao.iter().any(|v| matches!(v.as_str(), "a" | "ate")) && !vao.iter().any(|v| *v == "e");
            return !(corre && (outro + 1) % 7 == este);
        }
        matches!(a, "na" | "no" | "ao")
            && !ordem(d)
            && !["comec", "inici", "termin"].iter().any(|c| antes(n, 2).starts_with(c))
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Frases {
        certos_dias: Vec<String>,
        todo_dia: Vec<String>,
    }

    /// As mesmas frases da tela: o papel e a folha da pessoa não podem discordar.
    #[test]
    fn a_tela_e_o_papel_leem_os_mesmos_dias() {
        let f: Frases = serde_json::from_str(include_str!("../tests/ritmo.json")).unwrap();
        for t in &f.certos_dias {
            assert!(tem_dias_certos(t), "{t}");
        }
        for t in &f.todo_dia {
            assert!(!tem_dias_certos(t), "{t}");
        }
    }
}
