//! Data, dinheiro, documento e número por extenso, do jeito que se escreve no papel.

use serde::{Serialize, Serializer, ser::SerializeStruct};
use time::{Date, OffsetDateTime, Time};

const MESES: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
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
const DIAS: [&str; 7] =
    ["segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo"];

fn dia_da_semana(d: Date) -> &'static str {
    DIAS.get(usize::from(d.weekday().number_days_from_monday())).copied().unwrap_or_default()
}

/// segunda-feira, 21/12/2026
#[must_use]
pub fn com_semana(d: Date) -> String {
    format!("{}, {}", dia_da_semana(d), em_data(d))
}

/// dezembro de 2026
#[must_use]
pub fn em_mes(d: Date) -> String {
    let mes = MESES.get(usize::from(d.month() as u8 - 1)).copied().unwrap_or_default();
    format!("{mes} de {}", d.year())
}

/// 45 min, 2 h, 12 h 30
#[must_use]
pub fn em_minutos(m: i64) -> String {
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{} h", inteiro(h)),
        (h, m) => format!("{} h {:02}", inteiro(h), m.abs()),
    }
}

/// 21/12/2026
#[must_use]
pub fn em_data(d: Date) -> String {
    format!("{:02}/{:02}/{}", d.day(), d.month() as u8, d.year())
}

/// 21 de dezembro de 2026
#[must_use]
pub fn por_extenso(d: Date) -> String {
    let mes = MESES.get(usize::from(d.month() as u8 - 1)).copied().unwrap_or_default();
    let dia = if d.day() == 1 { "1º".to_owned() } else { d.day().to_string() };
    format!("{dia} de {mes} de {}", d.year())
}

/// 10:20
#[must_use]
pub fn em_hora(h: Time) -> String {
    format!("{:02}:{:02}", h.hour(), h.minute())
}

fn milhar(n: u64) -> String {
    let t = n.to_string();
    let mut s = String::with_capacity(t.len() + t.len() / 3);
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i).is_multiple_of(3) {
            s.push('.');
        }
        s.push(c);
    }
    s
}

/// 1.234
#[must_use]
pub fn inteiro(n: i64) -> String {
    format!("{}{}", if n < 0 { "\u{2212}" } else { "" }, milhar(n.unsigned_abs()))
}

/// R$ 1.234,56, com espaço que não quebra a linha.
#[must_use]
pub fn em_reais(centavos: i64) -> String {
    let c = centavos.unsigned_abs();
    format!("{}R$\u{a0}{},{:02}", if centavos < 0 { "\u{2212}" } else { "" }, milhar(c / 100), c % 100)
}

/// 12,5%
#[must_use]
pub fn por_cento(decimos: i64) -> String {
    let d = decimos.unsigned_abs();
    let menos = if decimos < 0 { "\u{2212}" } else { "" };
    if d.is_multiple_of(10) {
        format!("{menos}{}%", d / 10)
    } else {
        format!("{menos}{},{}%", d / 10, d % 10)
    }
}

const ATE_VINTE: [&str; 20] = [
    "zero",
    "um",
    "dois",
    "três",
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
    "quinze",
    "dezesseis",
    "dezessete",
    "dezoito",
    "dezenove",
];
const DEZENAS: [&str; 10] =
    ["", "", "vinte", "trinta", "quarenta", "cinquenta", "sessenta", "setenta", "oitenta", "noventa"];
const CENTENAS: [&str; 10] = [
    "",
    "cento",
    "duzentos",
    "trezentos",
    "quatrocentos",
    "quinhentos",
    "seiscentos",
    "setecentos",
    "oitocentos",
    "novecentos",
];

/// Até 999.
fn grupo(n: u64) -> String {
    let nome =
        |t: &[&'static str], i: u64| t.get(usize::try_from(i).unwrap_or(0)).copied().unwrap_or_default();
    if n == 100 {
        return "cem".into();
    }
    let mut p = vec![];
    if n >= 100 {
        p.push(nome(&CENTENAS, n / 100));
    }
    let r = n % 100;
    if r >= 20 {
        p.push(nome(&DEZENAS, r / 10));
        if !r.is_multiple_of(10) {
            p.push(nome(&ATE_VINTE, r % 10));
        }
    } else if r > 0 || n == 0 {
        p.push(nome(&ATE_VINTE, r));
    }
    p.join(" e ")
}

/// Até 999 bilhões, que é mais do que qualquer papel daqui escreve.
#[must_use]
pub fn extenso(n: u64) -> String {
    if n < 1000 {
        return grupo(n);
    }
    let mut partes = vec![];
    for (casa, um, muitos) in [(1_000_000_000, "bilhão", "bilhões"), (1_000_000, "milhão", "milhões")] {
        let q = n / casa % 1000;
        if q > 0 {
            partes.push((q, format!("{} {}", grupo(q), if q == 1 { um } else { muitos })));
        }
    }
    let mil = n / 1000 % 1000;
    if mil > 0 {
        partes.push((mil, if mil == 1 { "mil".into() } else { format!("{} mil", grupo(mil)) }));
    }
    let resto = n % 1000;
    if resto > 0 {
        partes.push((resto, grupo(resto)));
    }
    let ultimo = partes.len() - 1;
    let mut s = String::new();
    for (i, (valor, texto)) in partes.iter().enumerate() {
        if i > 0 {
            // "mil e duzentos", "mil duzentos e dez": o "e" só entra antes de centena cheia ou de menos de cem.
            let e = i == ultimo && (*valor < 100 || valor.is_multiple_of(100));
            s.push_str(if e { " e " } else { " " });
        }
        s.push_str(texto);
    }
    s
}

/// "cento e vinte reais e cinquenta centavos"
#[must_use]
pub fn reais_por_extenso(centavos: i64) -> String {
    let c = centavos.unsigned_abs();
    let (inteiros, resto) = (c / 100, c % 100);
    let mut p = vec![];
    if inteiros > 0 || resto == 0 {
        let de = if inteiros >= 1_000_000 && inteiros.is_multiple_of(1_000_000) { " de" } else { "" };
        p.push(format!("{}{de} {}", extenso(inteiros), if inteiros == 1 { "real" } else { "reais" }));
    }
    if resto > 0 {
        p.push(format!("{} {}", extenso(resto), if resto == 1 { "centavo" } else { "centavos" }));
    }
    p.join(" e ")
}

pub(crate) fn data<S: Serializer>(d: &Date, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&em_data(*d))
}

pub(crate) fn data_talvez<S: Serializer>(d: &Option<Date>, s: S) -> Result<S::Ok, S::Error> {
    d.map(em_data).serialize(s)
}

/// segunda-feira, 21 de dezembro de 2026
pub(crate) fn data_longa<S: Serializer>(d: &Date, s: S) -> Result<S::Ok, S::Error> {
    let mut t = s.serialize_struct("dia", 3)?;
    t.serialize_field("semana", dia_da_semana(*d))?;
    t.serialize_field("extenso", &por_extenso(*d))?;
    t.serialize_field("data", &em_data(*d))?;
    t.end()
}

/// "seg", "21/12"
pub(crate) fn data_curta<S: Serializer>(d: &Date, s: S) -> Result<S::Ok, S::Error> {
    let mut t = s.serialize_struct("dia", 2)?;
    t.serialize_field("semana", dia_da_semana(*d).trim_end_matches("-feira"))?;
    t.serialize_field("data", &format!("{:02}/{:02}", d.day(), d.month() as u8))?;
    t.end()
}

pub(crate) fn hora<S: Serializer>(h: &Time, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&em_hora(*h))
}

pub(crate) fn hora_talvez<S: Serializer>(h: &Option<Time>, s: S) -> Result<S::Ok, S::Error> {
    h.map(em_hora).serialize(s)
}

/// 21/12/2026 às 10:20
#[must_use]
pub fn em_momento(m: OffsetDateTime) -> String {
    format!("{} às {}", em_data(m.date()), em_hora(m.time()))
}

pub(crate) fn momento<S: Serializer>(m: &OffsetDateTime, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&em_momento(*m))
}

pub(crate) fn dias<S: Serializer>(d: &u16, s: S) -> Result<S::Ok, S::Error> {
    let nome = if *d == 1 { "dia" } else { "dias" };
    s.serialize_str(&format!("{d} ({}) {nome}", extenso(u64::from(*d))))
}

pub(crate) fn reais<S: Serializer>(c: &i64, s: S) -> Result<S::Ok, S::Error> {
    let mut t = s.serialize_struct("dinheiro", 3)?;
    t.serialize_field("centavos", c)?;
    t.serialize_field("texto", &em_reais(*c))?;
    t.serialize_field("extenso", &reais_por_extenso(*c))?;
    t.end()
}

pub(crate) fn talvez_reais<S: Serializer>(c: &Option<i64>, s: S) -> Result<S::Ok, S::Error> {
    c.map(em_reais).serialize(s)
}

/// Põe ponto e barra se o tamanho bater. Se não bater, sai como veio: esconder o erro seria pior.
fn com_mascara(t: &str, mascara: &str) -> String {
    let limpo: Vec<char> = t.chars().filter(char::is_ascii_alphanumeric).collect();
    if limpo.len() != mascara.chars().filter(|c| *c == '0').count() {
        return t.to_owned();
    }
    let mut letras = limpo.into_iter();
    mascara.chars().map(|c| if c == '0' { letras.next().unwrap_or(c) } else { c }).collect()
}

#[must_use]
pub fn em_cpf(t: &str) -> String {
    com_mascara(t, "000.000.000-00")
}

pub(crate) fn cpf<S: Serializer>(t: &Option<String>, s: S) -> Result<S::Ok, S::Error> {
    t.as_deref().map(em_cpf).serialize(s)
}

pub(crate) fn cnpj<S: Serializer>(t: &Option<String>, s: S) -> Result<S::Ok, S::Error> {
    t.as_deref().map(|t| com_mascara(t, "00.000.000/0000-00")).serialize(s)
}

#[cfg(test)]
mod testes {
    use super::*;
    use time::macros::date;

    #[test]
    fn dia_mes_e_tempo_como_se_fala() {
        let d = date!(2026 - 12 - 21);
        assert_eq!(
            (com_semana(d).as_str(), em_mes(d).as_str()),
            ("segunda-feira, 21/12/2026", "dezembro de 2026")
        );
        let m = [5, 60, 65, 750, 60_030].map(em_minutos);
        assert_eq!(m.each_ref().map(String::as_str), ["5 min", "1 h", "1 h 05", "12 h 30", "1.000 h 30"]);
    }

    #[test]
    fn escreve_por_extenso() {
        for (n, t) in [
            (0, "zero"),
            (21, "vinte e um"),
            (100, "cem"),
            (101, "cento e um"),
            (999, "novecentos e noventa e nove"),
            (1000, "mil"),
            (1001, "mil e um"),
            (1200, "mil e duzentos"),
            (1210, "mil duzentos e dez"),
            (2026, "dois mil e vinte e seis"),
            (100_000, "cem mil"),
            (1_000_000, "um milhão"),
            (1_234_567, "um milhão duzentos e trinta e quatro mil quinhentos e sessenta e sete"),
        ] {
            assert_eq!(extenso(n), t);
        }
        for (c, t) in [
            (0, "zero reais"),
            (1, "um centavo"),
            (100, "um real"),
            (35_050, "trezentos e cinquenta reais e cinquenta centavos"),
            (200_000_000, "dois milhões de reais"),
        ] {
            assert_eq!(reais_por_extenso(c), t);
        }
    }

    #[test]
    fn escreve_numeros_datas_e_documentos() {
        assert_eq!(em_reais(-123_456_789), "\u{2212}R$\u{a0}1.234.567,89");
        assert_eq!(em_reais(5), "R$\u{a0}0,05");
        assert_eq!(inteiro(1000), "1.000");
        assert_eq!(por_cento(125), "12,5%");
        assert_eq!(por_cento(1000), "100%");
        assert_eq!(por_extenso(date!(2026 - 12 - 21)), "21 de dezembro de 2026");
        assert_eq!(por_extenso(date!(2026 - 3 - 1)), "1º de março de 2026");
        assert_eq!(dia_da_semana(date!(2026 - 12 - 21)), "segunda-feira");
        assert_eq!(em_cpf("11144477735"), "111.444.777-35");
        assert_eq!(em_cpf("123"), "123");
        assert_eq!(com_mascara("12ABC34501DE35", "00.000.000/0000-00"), "12.ABC.345/01DE-35");
    }
}
