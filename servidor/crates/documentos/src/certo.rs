//! O que se confere antes de um documento sair: hora do relógio, saída depois da chegada, dias de 1 em diante, dia do
//! calendário e CPF com os números certos. Vale pelo nome do campo, em todo modelo, o pronto e o da clínica.
//! Campo de texto livre não se confere, e palavra num campo de data ou de hora passa: "a combinar" é resposta.
//! A tela diz o mesmo enquanto a pessoa escreve, em `web/src/documentos/certo.ts`: mudou aqui, mude lá.

use time::{Date, Month};

use crate::{
    modelos::{Campos, Parte, chave, partes, valor},
    texto::limpa,
};

const MESES: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "marco",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];
const NUMEROS: &[&str] = &[
    "um",
    "uma",
    "dois",
    "duas",
    "tres",
    "quatro",
    "cinco",
    "seis",
    "sete",
    "oito",
    "nove",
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
    "vinte",
    "trinta",
    "quarenta",
    "sessenta",
    "noventa",
    "cento",
];
const AFASTA: &[&str] = &[
    "dias de afastamento",
    "dias de repouso",
    "dias de licenca",
    "dias de dispensa",
    "dias de atestado",
    "quantidade de dias",
    "numero de dias",
];

/// Lê números do começo do texto. Devolve quanto valem, quantos algarismos eram e o resto.
fn numero(t: &str) -> Option<(u32, usize, &str)> {
    let n = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
    (n > 0 && n < 10).then(|| (t[..n].parse().unwrap_or(0), n, &t[n..]))
}

/// "08:30", "8h30", "8h", "às 8": minutos desde a meia-noite.
fn hora(v: &str) -> Option<u32> {
    let v = limpa(v);
    let v = v.trim();
    let (h, n, resto) = numero(v.strip_prefix("as ").unwrap_or(v).trim_start())?;
    let r = resto.trim();
    let m = if matches!(r, "" | "h" | "hs" | "hora" | "horas") {
        0
    } else {
        let (m, n, fim) = numero(r.strip_prefix([':', 'h'])?.trim_start())?;
        if n != 2 || !matches!(fim.trim(), "" | "h" | "hs" | "m" | "min") {
            return None;
        }
        m
    };
    (n <= 2 && h < 24 && m < 60).then_some(h * 60 + m)
}

/// Acha no meio do texto o que tem cara de hora e não é, como "25:99". "Em 48h" não é hora marcada.
fn hora_impossivel(v: &str) -> bool {
    pedacos(v, |c| c.is_ascii_digit() || c == ':' || c == 'h').any(|p| {
        let Some((h, a, resto)) = numero(p) else { return false };
        let Some((m, b, "")) = resto.strip_prefix([':', 'h']).and_then(numero) else { return false };
        a <= 2 && b == 2 && (h > 23 || m > 59)
    })
}

fn pedacos(v: &str, de: impl Fn(char) -> bool) -> impl Iterator<Item = &str> {
    v.split(move |c| !de(c)).filter(|p| !p.is_empty())
}

fn existe(dia: u32, mes: u32, ano: Option<(u32, usize)>) -> bool {
    // Sem o ano, 29 de fevereiro pode ser.
    let ano = ano.map_or(2024, |(a, n)| if n == 2 { 2000 + a } else { a });
    (1900..=2100).contains(&ano)
        && u8::try_from(mes).ok().and_then(|m| Month::try_from(m).ok()).is_some_and(|m| {
            Date::from_calendar_date(i32::try_from(ano).unwrap_or(0), m, u8::try_from(dia).unwrap_or(0))
                .is_ok()
        })
}

/// O primeiro dia escrito que não está no calendário: "31/02/2026", "45/13", "30 de fevereiro".
fn dia_impossivel(v: &str) -> Option<String> {
    let v = limpa(v);
    for p in pedacos(&v, |c| c.is_ascii_digit() || matches!(c, '/' | '-' | '.')) {
        let p = p.trim_matches(['/', '-', '.']);
        let Some(sep) = p.chars().find(|c| !c.is_ascii_digit()) else { continue };
        let n: Vec<_> = p.split(sep).map(numero).collect();
        let certo = match n[..] {
            [Some((a, 4, "")), Some((m, 1..=2, "")), Some((d, 1..=2, ""))] => existe(d, m, Some((a, 4))),
            [Some((d, 1..=2, "")), Some((m, 1..=2, "")), Some((a, n @ (2 | 4), ""))] => {
                existe(d, m, Some((a, n)))
            }
            // Validade de frasco vem só com o mês: "12/2027".
            [Some((m, 1..=2, "")), Some((a, 4, ""))] if sep == '/' => existe(1, m, Some((a, 4))),
            [Some((d, 1..=2, "")), Some((m, 1..=2, ""))] if sep == '/' => existe(d, m, None),
            _ => true,
        };
        if !certo {
            return Some(p.to_owned());
        }
    }
    let w: Vec<&str> = v.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).collect();
    w.windows(3).enumerate().find_map(|(i, x)| {
        let (Some((d, _, "")), "de", Some(m)) = (numero(x[0]), x[1], MESES.iter().position(|y| *y == x[2]))
        else {
            return None;
        };
        let ano = (w.get(i + 3) == Some(&"de")).then(|| w.get(i + 4).and_then(|a| numero(a))).flatten();
        let mes = u32::try_from(m).unwrap_or(0) + 1;
        (!existe(d, mes, ano.map(|a| (a.0, a.1)))).then(|| x.join(" "))
    })
}

/// Os dois últimos números do CPF saem dos outros nove. Todos iguais passam na conta, mas não existem.
fn cpf(v: &str) -> bool {
    let n: Vec<u32> = v.chars().filter_map(|c| c.to_digit(10)).collect();
    n.len() == 11
        && n.iter().any(|d| *d != n[0])
        && [9usize, 10].into_iter().all(|k| {
            let soma: u32 = n[..k].iter().zip((2..=11).rev().skip(10 - k)).map(|(d, peso)| d * peso).sum();
            soma * 10 % 11 % 10 == n[k]
        })
}

/// O que há de errado na resposta de um campo, numa frase.
fn um(c: &str, v: &str) -> Option<String> {
    let v = v.trim();
    if v.is_empty() {
        return None;
    }
    let liso = limpa(v);
    let palavra = |x: &str| c.split(' ').any(|p| p == x);
    if matches!(c, "hora de chegada" | "hora de saida") {
        return hora(v).is_none().then(|| format!("“{v}” não é uma hora. Escreva como 08:30."));
    }
    if (palavra("hora") || palavra("horario")) && hora_impossivel(&liso) {
        return Some(format!("“{v}” não é uma hora. Escreva como 08:30."));
    }
    if AFASTA.contains(&c) {
        let certo = numero(&liso).map_or_else(
            || liso.split(' ').next().is_some_and(|p| NUMEROS.contains(&p)),
            |(n, _, r)| {
                (1..=365).contains(&n) && !r.strip_prefix([',', '.']).is_some_and(|x| numero(x).is_some())
            },
        );
        return (!certo).then(|| "Escreva quantos dias, de 1 em diante.".to_owned());
    }
    let conta = c.starts_with("dias ") || c.starts_with("quantidade de ") || c.starts_with("numero de ");
    if conta
        && (liso.starts_with('-') && numero(liso[1..].trim_start()).is_some()
            || matches!(numero(&liso), Some((0, _, r)) if r.is_empty() || r.starts_with(' ')))
    {
        return Some("Escreva de 1 em diante.".to_owned());
    }
    if ["data", "datas", "dia", "nascimento", "validade", "vencimento"].into_iter().any(palavra)
        && let Some(d) = dia_impossivel(v)
    {
        return Some(format!("O dia {d} não existe."));
    }
    // Quem não tem CPF escreve isso: "não tem", "sem CPF".
    if c == "cpf" || c.starts_with("cpf ") {
        let sem = !liso.contains(|x: char| x.is_ascii_digit())
            && (liso.starts_with("nao") || liso.starts_with("sem"));
        return (!sem && !cpf(v)).then(|| "Confira os números do CPF.".to_owned());
    }
    None
}

/// Tudo o que não pode ir para o papel, na ordem em que aparece: o campo e o porquê.
pub fn errados(base: &str, sozinhos: &Campos, respostas: &Campos) -> Vec<(String, String)> {
    let mut l: Vec<(String, String)> = Vec::new();
    let mut vistos = Vec::new();
    for p in partes(base) {
        let Parte::Campo(nome) = p else { continue };
        let c = chave(nome);
        if vistos.contains(&c) {
            continue;
        }
        if let Some(m) = valor(&c, sozinhos, respostas).and_then(|v| um(&c, v)) {
            l.push((nome.to_owned(), m));
        }
        vistos.push(c);
    }
    let h = |c: &str| {
        vistos.iter().any(|v| v == c).then(|| valor(c, sozinhos, respostas).and_then(hora)).flatten()
    };
    if let (Some(a), Some(b)) = (h("hora de chegada"), h("hora de saida"))
        && b <= a
    {
        l.push(("hora de saída".into(), "A saída precisa ser depois da chegada.".into()));
    }
    l
}

#[cfg(test)]
mod testes {
    use super::*;

    fn com(campos: &[(&str, &str)]) -> Vec<String> {
        let base: String = campos.iter().map(|(c, _)| format!("[{c}] ")).collect();
        let r = campos.iter().map(|(c, v)| (chave(c), (*v).to_owned())).collect();
        errados(&base, &Campos::new(), &r).into_iter().map(|(_, m)| m).collect()
    }

    /// As mesmas respostas de `web/src/documentos/certo.test.ts`.
    #[test]
    fn o_que_nao_existe_nao_sai() {
        for (c, v) in [
            ("hora de chegada", "25:99"),
            ("Hora de saída", "24:00"),
            ("hora de saída", "depois do almoço"),
            ("hora de chegada", "8:5"),
            ("hora do óbito", "25:10"),
            ("horário do exame", "às 10:75"),
            ("dias de afastamento", "-3 dias"),
            ("dias de afastamento", "0"),
            ("dias de afastamento", "0 dias"),
            ("dias de afastamento", "2,5 dias"),
            ("dias de afastamento", "9999"),
            ("dias de afastamento", "alguns"),
            ("dias de repouso", "-1"),
            ("quantidade de atendimentos", "0"),
            ("dias de tratamento", "-2"),
            ("data da vacinação", "31/02/2026"),
            ("data de validade", "13/2027"),
            ("data da reavaliação", "45/13"),
            ("data do exame", "2026-02-30"),
            ("data do exame", "dia 30 de fevereiro"),
            ("data do exame", "29 de fevereiro de 2027"),
            ("nascimento", "31/04/1980"),
            ("nascimento", "01/01/0001"),
            ("CPF", "123"),
            ("CPF do tutor", "529.982.247-26"),
            ("CPF do responsável", "111.111.111-11"),
        ] {
            assert_eq!(com(&[(c, v)]).len(), 1, "{c}: {v}");
        }
    }

    #[test]
    fn o_que_existe_e_o_que_e_livre_passam() {
        for (c, v) in [
            ("hora de chegada", "08:00"),
            ("hora de chegada", "8h"),
            ("hora de saída", "8h30"),
            ("hora de saída", "às 23:59"),
            ("hora do óbito", "por volta das 3h"),
            ("hora da reavaliação", "em 48h"),
            ("horário", "a combinar"),
            ("dias de afastamento", "1 dia"),
            ("dias de afastamento", "3 (três) dias"),
            ("dias de afastamento", "três dias"),
            ("dias de afastamento", "365"),
            ("dias, horários e duração", "segundas às 10:00, 50 minutos"),
            ("dias seguintes", "sem sol e muita água"),
            ("data da vacinação", "28/02/2026"),
            ("data de nascimento", "29/02/2024"),
            ("data de validade", "12/2027"),
            ("data da reavaliação", "em 30 dias"),
            ("data da reavaliação", "a combinar"),
            ("data do exame", "dia 3 de março de 2027"),
            ("instrumentos e datas", "escala, em 10/12"),
            ("motivo", "queda em 31/02/2026, às 25:99"),
            ("dose", "0,5 ml"),
            ("CPF", "529.982.247-25"),
            ("CPF do tutor", "52998224725"),
            ("CPF do responsável", "não tem"),
        ] {
            assert_eq!(com(&[(c, v)]), Vec::<String>::new(), "{c}: {v}");
        }
    }

    #[test]
    fn a_saida_vem_depois_da_chegada() {
        let par = |a, b| com(&[("hora de chegada", a), ("Hora de saída", b)]).len();
        assert_eq!([par("10:00", "09:00"), par("10:00", "10:00"), par("9h", "10:00")], [1, 1, 0]);
        // A chegada que o sistema pôs conta junto com a saída que a pessoa escreveu.
        let s: Campos = [("hora de chegada".to_owned(), "14:00".to_owned())].into();
        let r: Campos = [("hora de saida".to_owned(), "13:00".to_owned())].into();
        assert_eq!(errados("[hora de chegada] [hora de saída]", &s, &r).len(), 1);
        assert_eq!(errados("[hora de saída]", &s, &r).len(), 0);
    }
}
