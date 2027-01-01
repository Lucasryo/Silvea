//! Os números que a frase do jeito de tomar diz, para conferir com os campos ao lado dela: o papel leva os dois, e quem
//! toma segue o que ler primeiro. Só se lê o que é dito uma vez e sem condição: numa frase de etapas, cada número é de uma.

use crate::{
    dentro::{DOSE, Pedaco, pedacos},
    texto::limpa,
};

#[derive(Debug, Default, PartialEq)]
pub struct Dito {
    /// "de 03 em 01 horas", "de 5 em 5 horas": ninguém consegue seguir.
    pub impossivel: Option<String>,
    /// "4/6h": de quatro em seis não existe, e de quatro a seis é o que muita gente quer dizer.
    pub dubio: Option<String>,
    pub vezes: Option<i32>,
    pub dias: Option<i32>,
    pub dose: Option<f64>,
}

const POR_EXTENSO: [(&str, f64); 15] = [
    ("meio", 0.5),
    ("meia", 0.5),
    ("um", 1.0),
    ("uma", 1.0),
    ("dois", 2.0),
    ("duas", 2.0),
    ("tres", 3.0),
    ("quatro", 4.0),
    ("cinco", 5.0),
    ("seis", 6.0),
    ("sete", 7.0),
    ("oito", 8.0),
    ("dez", 10.0),
    ("doze", 12.0),
    ("quinze", 15.0),
];

fn valor(w: &str) -> Option<f64> {
    POR_EXTENSO
        .iter()
        .find(|(n, _)| *n == w)
        .map(|(_, v)| *v)
        .or_else(|| w.starts_with(|c: char| c.is_ascii_digit()).then(|| w.replace(',', ".").parse().ok())?)
}

fn inteiro(w: &str) -> Option<i32> {
    let v = valor(w).filter(|v| v.fract() == 0.0 && (1.0..1000.0).contains(v))?;
    #[expect(clippy::cast_possible_truncation, reason = "inteiro e menor que mil")]
    Some(v as i32)
}

fn hora(w: &str) -> bool {
    matches!(w, "h" | "hs" | "hr" | "hrs" | "hora" | "horas")
}

/// O único valor, se todos dizem o mesmo.
fn um_so<T: PartialEq + Copy>(l: &[T]) -> Option<T> {
    l.first().copied().filter(|a| l.iter().all(|b| b == a))
}

/// Há etapa, condição ou escolha: os números da frase não são da receita inteira.
fn em_etapas(p: &[Pedaco]) -> bool {
    (0..p.len()).any(|n| {
        let w = p[n].limpo.as_str();
        // "A cada 8 horas" é o ritmo. "Em cada narina" é onde.
        if w == "cada" {
            return p.get(n + 1).and_then(|x| inteiro(&x.limpo)).is_none();
        }
        matches!(
            w,
            "depois"
                | "entao"
                | "seguida"
                | "ou"
                | "se"
                | "caso"
                | "ate"
                | "maximo"
                | "maxima"
                | "mais"
                | "menos"
                | "intervalo"
                | "ciclo"
                | "ciclos"
        ) || ["aument", "reduz", "diminu", "pausa", "repet", "suspen", "inici", "comec", "manut", "ataque"]
            .iter()
            .any(|i| w.starts_with(i))
    })
}

/// Começo de frase que manda fazer outra coisa.
const CUIDADOS: [&str; 10] = ["med", "lav", "limp", "beb", "anot", "verific", "troc", "faz", "suspen", "nao"];

/// Lê a frase. `unidade` é a do item: "1 colher" não se compara com comprimido.
#[must_use]
pub fn le(texto: &str, unidade: &str) -> Dito {
    let p = pedacos(texto);
    let w = |n: usize| p.get(n).map_or("", |x| x.limpo.as_str());
    let corta = |n: usize| p.get(n).is_some_and(|x| x.corta);
    let trecho = |a: usize, b: usize| {
        let a = if a > 0 && w(a - 1) == "de" { a - 1 } else { a };
        texto[p[a].ini..p[b].fim].to_owned()
    };
    let (mut vezes, mut dias, mut doses) = (vec![], vec![], vec![]);
    let mut d = Dito::default();
    // De quantas em quantas horas: onde começa, os dois números, onde acaba, e se foi com barra.
    let ritmo = |n: usize| -> Option<(i32, i32, usize, bool)> {
        let a = if w(n) == "hora" { 1 } else { inteiro(w(n))? };
        let m = n + 1 + usize::from(w(n) != "hora" && hora(w(n + 1)));
        if w(m) == "em" && !corta(m) {
            let b = if w(m + 1) == "hora" { return Some((a, 1, m + 1, false)) } else { inteiro(w(m + 1))? };
            return hora(w(m + 2)).then_some((a, b, m + 2, false));
        }
        // "8/8h" e "8h/8h". "8h/20h" são dois horários.
        let b = inteiro(w(m))
            .filter(|b| corta(m) && texto[p[m - 1].fim..p[m].ini].contains('/') && (m == n + 1 || *b == a))?;
        hora(w(m + 1)).then_some((a, b, m + 1, true))
    };
    let (mut n, mut cuidado) = (0, false);
    while n < p.len() {
        // "Lavar o nariz com soro 3 vezes ao dia": o número é do cuidado, e não do remédio.
        if p[n].frase {
            cuidado = CUIDADOS.iter().any(|c| w(n).starts_with(c));
        }
        if let Some((a, b, fim, barra)) = ritmo(n) {
            let fecha = if b < 24 { 24 % b == 0 } else { b % 12 == 0 };
            let meia_hora = barra && (a, b) == (1, 2);
            if a != b && !meia_hora {
                let onde = if barra && a < b { &mut d.dubio } else { &mut d.impossivel };
                onde.get_or_insert_with(|| trecho(n, fim));
            } else if a == b && !fecha {
                d.impossivel.get_or_insert_with(|| trecho(n, fim));
            } else if a == b && b <= 24 && !cuidado {
                vezes.push(24 / b);
            }
            n = fim + 1;
            continue;
        }
        if cuidado {
            n += 1;
            continue;
        }
        // "a cada 8 horas", "2 vezes ao dia", "3x/dia", "2 vezes por dia".
        if w(n) == "cada"
            && let Some(b) = inteiro(w(n + 1)).filter(|b| hora(w(n + 2)) && *b <= 24 && 24 % b == 0)
        {
            vezes.push(24 / b);
        }
        if let Some(v) = inteiro(w(n))
            && matches!(w(n + 1), "x" | "vez" | "vezes")
            && (matches!(w(n + 2), "dia" | "diarias" | "diaria")
                || (matches!(w(n + 2), "ao" | "por" | "no") && w(n + 3) == "dia"))
        {
            vezes.push(v);
        }
        if matches!(w(n), "por" | "durante")
            && let Some(v) = inteiro(w(n + 1))
            && !matches!(w(n + 3), "antes" | "apos")
            // "Por 7 dias a 10 dias" são dois prazos possíveis, como "por 7 a 10 dias".
            && !(w(n + 3) == "a" && inteiro(w(n + 4)).is_some())
        {
            match w(n + 2) {
                "dia" | "dias" => dias.push(v),
                "semana" | "semanas" => dias.push(v * 7),
                _ => {}
            }
        }
        if DOSE.contains(&w(n + 1)) && mesma(w(n + 1), unidade) && valor(w(n)).is_some() {
            doses.push(dose(&p, n));
        }
        n += 1;
    }
    if !em_etapas(&p) {
        d.vezes = um_so(&vezes);
        d.dias = um_so(&dias);
        // "1 de manhã e 2 à noite" são duas.
        d.dose = if let [um] = doses[..] { um } else { None };
    }
    d.vezes = d.vezes.or_else(|| so_periodos(&p));
    d
}

/// "1/2 comprimido" é meio. O número depois de "1 e", "1 a" ou "1 ou" é parte de outro.
fn dose(p: &[Pedaco], n: usize) -> Option<f64> {
    let v = valor(&p[n].limpo)?;
    let antes = n.checked_sub(1).map(|k| p[k].limpo.as_str());
    if let Some(cima) = antes.and_then(valor) {
        // "1 1/2" é um e meio, e ninguém lê isso com certeza.
        let outro = n > 1 && valor(&p[n - 2].limpo).is_some();
        return (p[n].corta && v > 1.0 && !outro).then(|| cima / v);
    }
    (!matches!(antes, Some("e" | "a" | "ou" | "de"))).then_some(v)
}

/// A unidade escrita na frase é a do item?
fn mesma(dita: &str, unidade: &str) -> bool {
    let raiz = |u: &str| match u.trim_end_matches('s') {
        "cp" | "cpr" | "comp" | "comprimido" => "comprimido".to_owned(),
        "cap" | "capsula" => "capsula".to_owned(),
        "gt" | "gota" => "gota".to_owned(),
        u => u.to_owned(),
    };
    raiz(dita) == raiz(&limpa(unidade))
}

/// A frase é só os períodos do dia: "De manhã e à noite" são duas vezes.
fn so_periodos(p: &[Pedaco]) -> Option<i32> {
    let mut n = 0;
    for x in p {
        match x.limpo.as_str() {
            "manha" | "tarde" | "noite" => n += 1,
            "de" | "a" | "e" | "pela" | "as" => {}
            _ => return None,
        }
    }
    (n > 0).then_some(n)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ritmo_que_ninguem_segue() {
        for (t, dito) in [
            ("A partir de 03 em 01 horas", "de 03 em 01 horas"),
            ("De 1 em 2 horas", "De 1 em 2 horas"),
            ("1 comprimido de 5 em 5 horas por 3 dias", "de 5 em 5 horas"),
            ("tomar 13/8h", "13/8h"),
            ("de 7/7 h", "de 7/7 h"),
            ("de oito em seis horas", "de oito em seis horas"),
        ] {
            assert_eq!(le(t, "comprimido").impossivel.as_deref(), Some(dito), "{t}");
        }
        assert_eq!(le("1 cp 4/6h se dor", "comprimido").dubio.as_deref(), Some("4/6h"));
        for t in [
            "de 8 em 8 horas",
            "8/8h",
            "8h/8h",
            "às 8h/20h",
            "de 72 em 72 horas",
            "de 36/36h",
            "de hora em hora",
            "13/8",
            "1/2 cp",
            "1/2 h antes do almoço",
            "retorno em 12/08 às 9 horas",
            "de 15 em 15 dias",
            "tomar 2 comprimidos em 1 hora",
            "aumentar de 10 em 10 gotas",
            "de 4 a 6 horas",
        ] {
            let d = le(t, "comprimido");
            assert_eq!((d.impossivel, d.dubio), (None, None), "{t}");
        }
    }

    #[test]
    fn numeros_ditos_uma_vez_e_sem_condicao() {
        let d = |t: &str| {
            let d = le(t, "comprimido");
            (d.dose, d.vezes, d.dias)
        };
        assert_eq!(d("2 comprimidos de 12 em 12 horas por 7 dias"), (Some(2.0), Some(2), Some(7)));
        assert_eq!(d("Tomar 1/2 cp a cada 8 horas durante 2 semanas"), (Some(0.5), Some(3), Some(14)));
        assert_eq!(d("meio comprimido 2x/dia"), (Some(0.5), Some(2), None));
        assert_eq!(d("De manhã e à noite"), (None, Some(2), None));
        assert_eq!(d("20 gotas 3 vezes ao dia"), (None, Some(3), None), "gota não é comprimido");
        for t in [
            "1 comprimido de 8/8h por 3 dias, depois 1 comprimido de 12/12h por 4 dias",
            "1 a 2 comprimidos, até 4 vezes ao dia",
            "1 comprimido de manhã e 2 comprimidos à noite",
            "De manhã ou à noite",
            "Se febre por 3 dias, voltar",
            "1 vez por semana",
            "Medir a glicemia 2 vezes ao dia",
            "Beber água de 2 em 2 horas",
            "Lavar o nariz com soro 3 vezes ao dia. Não beber por 10 dias",
            "por 4 a 8 semanas",
            "por 7 dias a 10 dias",
            "durante 7-10 dias",
            "por 2 semanas ou 3 semanas",
        ] {
            assert_eq!(d(t), (None, None, None), "{t}");
        }
    }
}
