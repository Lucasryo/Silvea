//! Em que dias tomar, quando não é todo dia.

use crate::texto::{limpa, palavras};

fn numero(x: &str) -> bool {
    matches!(
        x,
        "um" | "uma"
            | "dois"
            | "duas"
            | "tres"
            | "quatro"
            | "cinco"
            | "seis"
            | "sete"
            | "oito"
            | "nove"
            | "dez"
            | "quinze"
            | "vinte"
            | "trinta"
    ) || (!x.is_empty() && x.bytes().all(|c| c.is_ascii_digit()))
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

fn da_semana(x: &str) -> bool {
    matches!(x, "segunda" | "terca" | "quarta" | "quinta" | "sexta" | "sabado" | "domingo")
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
    let k = p.iter().take_while(|x| numero(x)).count();
    if tempo(em(k)) {
        return !dia(em(k)) || (k > 0 && !matches!(em(0), "1" | "um" | "uma"));
    }
    let resto = em(0).trim_start_matches(|c: char| c.is_ascii_digit());
    let horas = em(0)[..em(0).len() - resto.len()].parse::<u32>().unwrap_or(0);
    let unidade = if resto.is_empty() { em(k) } else { resto };
    horas > 24 && matches!(unidade, "h" | "hs" | "hora" | "horas")
}

/// A frase dá os dias certos de tomar, e não todo dia: "1 dia sim, 1 dia não", "a cada 3 dias", "5 dias por semana",
/// "às segundas", "pausa de 7 dias". A tela lê igual, em `web/src/receita/ritmo.ts`, e as frases de prova são as mesmas,
/// em `tests/ritmo.json`: mudou um, muda o outro.
pub(crate) fn tem_dias_certos(frase: &str) -> bool {
    let p: Vec<String> = limpa(frase)
        .split(['.', ',', ';', '\n'])
        .map(palavras)
        .filter(|x| !x.iter().any(|x| outra(x)))
        .flatten()
        .collect();
    let em = |n: usize| p.get(n).map_or("", String::as_str);
    let antes = |n: usize, k: usize| n.checked_sub(k).map_or("", em);
    (0..p.len()).any(|n| {
        let (x, a, d) = (em(n), antes(n, 1), em(n + 1));
        let sete = matches!(antes(n, 2), "7" | "sete");
        match x {
            "sim" => return tempo(a),
            "pares" | "impares" => return a == "dias",
            "cada" if espaca(&p[n + 1..]) => return true,
            "em" if a == d && numero(a) => return espaca(&p[n + 1..]),
            "intervalo" => return d == "de" && espaca(p.get(n + 2..).unwrap_or_default()),
            "ciclo" | "ciclos" => return true,
            "por" | "na" | "no" | "ao" | "a" | "todo" | "toda" | "todos" | "todas" => {
                let k = if matches!(d, "as" | "os") { n + 2 } else { n + 1 };
                if semana_ou_mes(em(k)) {
                    let vezes = matches!(a, "vez" | "vezes" | "dia" | "dias")
                        || a.strip_suffix('x').is_some_and(|q| q.bytes().all(|c| c.is_ascii_digit()));
                    return if x == "por" || x.starts_with("tod") {
                        !(a == "dias" && sete)
                    } else {
                        vezes && !sete
                    };
                }
            }
            _ => {}
        }
        if ["alterna", "intercala"].iter().any(|c| x.starts_with(c)) {
            return tempo(a) || tempo(d) || tempo(em(n + 2));
        }
        if ["semanal", "mensal", "quinzenal", "pausa", "descanso"].iter().any(|c| x.starts_with(c)) {
            return true;
        }
        if x.strip_suffix('s').is_some_and(da_semana) {
            return true;
        }
        if !da_semana(x) {
            return false;
        }
        if matches!(a, "todo" | "toda" | "cada" | "so" | "somente" | "apenas" | "exceto" | "menos") {
            return true;
        }
        let outro = p[n + 1..]
            .iter()
            .map(String::as_str)
            .find(|x| !matches!(*x, "feira" | "e" | "a" | "as" | "na" | "no" | "ou"))
            .unwrap_or("");
        da_semana(outro) && !(x == "segunda" && outro == "domingo")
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
