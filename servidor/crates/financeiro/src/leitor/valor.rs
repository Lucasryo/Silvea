//! Dinheiro e dia do jeito que cada arquivo escreve.

use time::{Date, Month};

/// `1.234,56`, `1234.56`, `-35,5`, `35,50-`, `(35,50)`, `R$ 35,50 D` no mesmo inteiro de centavos.
pub fn centavos(t: &str) -> Option<i64> {
    let mut v: String =
        t.trim().to_uppercase().replace(['\u{2212}', '\u{2013}'], "-").replace("R$", "").replace("BRL", "");
    v.retain(|c| !c.is_whitespace() && c != '\u{a0}' && c != '\'');
    let mut menos = false;
    if let Some(d) = v.strip_prefix('(').and_then(|d| d.strip_suffix(')')) {
        (menos, v) = (true, d.to_owned());
    }
    if v.len() > 1
        && let Some(d) = v.strip_suffix(['D', 'C', '-', '+'])
    {
        menos |= v.ends_with(['D', '-']);
        v = d.to_owned();
    }
    if let Some(d) = v.strip_prefix(['-', '+']) {
        menos |= v.starts_with('-');
        v = d.to_owned();
    }
    if v.is_empty() || !v.starts_with(|c: char| c.is_ascii_digit() || c == ',' || c == '.') {
        return None;
    }
    if v.len() > 24 || !v.bytes().all(|b| b.is_ascii_digit() || b == b',' || b == b'.') {
        return None;
    }
    let (inteiro, resto) = match v.rfind([',', '.']) {
        // Um ou dois depois do último sinal são centavos. Três são milhar, a menos que seja conta quebrada de planilha.
        Some(i) => {
            let depois = v.len() - i - 1;
            let so_um = v.matches([',', '.']).count() == 1;
            if depois <= 2 || (so_um && depois > 3) { (&v[..i], &v[i + 1..]) } else { (&v[..], "") }
        }
        None => (&v[..], ""),
    };
    let n: String = inteiro.chars().filter(char::is_ascii_digit).collect();
    let inteiro: i64 = if n.is_empty() { 0 } else { n.parse().ok()? };
    let digito = |i: usize| resto.as_bytes().get(i).map_or(0, |b| i64::from(b - b'0'));
    let mut c = digito(0) * 10 + digito(1);
    if digito(2) >= 5 {
        c += 1;
    }
    let total = inteiro.checked_mul(100)?.checked_add(c)?;
    (total <= crate::dinheiro::TETO).then_some(if menos { -total } else { total })
}

const MESES: [&str; 12] =
    ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];

/// O dia na ordem do Brasil, ou com o ano na frente. Sem ano, é o mais recente que já chegou.
pub fn dia(t: &str, hoje: Date) -> Option<Date> {
    let t = t.trim();
    if t.len() > 40 {
        return None;
    }
    // Só o pedaço da data: a hora vem depois de um espaço ou de um T.
    let baixo = t.to_lowercase();
    if baixo.len() >= 8 && baixo.bytes().take(8).all(|b| b.is_ascii_digit()) {
        let n = |a: usize, b: usize| baixo.get(a..b).and_then(|x| x.parse::<u16>().ok());
        return monta(n(0, 4)?, n(4, 6)?, n(6, 8)?);
    }
    let partes: Vec<&str> =
        baixo.split(['/', '-', '.', ' ', 't', ',']).filter(|p| !p.is_empty() && *p != "de").take(4).collect();
    let mes = |p: &str| {
        p.parse::<u16>().ok().or_else(|| {
            let i = MESES.iter().position(|m| p.starts_with(m))?;
            u16::try_from(i + 1).ok()
        })
    };
    // O "t" de "set" e "outubro" também corta: tenta o nome do mês no texto inteiro.
    let por_nome = MESES.iter().position(|m| baixo.contains(m)).and_then(|i| u16::try_from(i + 1).ok());
    if let Some(m) = por_nome {
        let n: Vec<u16> = baixo
            .split(|c: char| !c.is_ascii_digit())
            .filter(|p| !p.is_empty())
            .filter_map(|p| p.parse().ok())
            .collect();
        let ano = n.get(1).copied().filter(|a| *a >= 20);
        return com_ano(ano, m, *n.first()?, hoje);
    }
    let a = *partes.first()?;
    if a.len() == 4 {
        return monta(a.parse().ok()?, mes(partes.get(1)?)?, partes.get(2)?.parse().ok()?);
    }
    if a.len() > 2 {
        return None;
    }
    let ano = partes.get(2).filter(|p| matches!(p.len(), 2 | 4)).and_then(|p| p.parse().ok());
    // Com barra e só dois pedaços é dia e mês. Um número sozinho não é data.
    if partes.len() < 2 || (ano.is_none() && !t.contains('/')) {
        return None;
    }
    com_ano(ano, mes(partes[1])?, a.parse().ok()?, hoje)
}

fn com_ano(ano: Option<u16>, mes: u16, dia: u16, hoje: Date) -> Option<Date> {
    if let Some(a) = ano {
        return monta(if a < 100 { 2000 + a } else { a }, mes, dia);
    }
    let agora = u16::try_from(hoje.year()).ok()?;
    monta(agora, mes, dia).filter(|d| *d <= hoje).or_else(|| monta(agora - 1, mes, dia))
}

fn monta(ano: u16, mes: u16, dia: u16) -> Option<Date> {
    if !(1990..2100).contains(&ano) {
        return None;
    }
    let mes = Month::try_from(u8::try_from(mes).ok()?).ok()?;
    Date::from_calendar_date(ano.into(), mes, u8::try_from(dia).ok()?).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;

    #[test]
    fn todo_jeito_de_escrever_valor() {
        for (t, v) in [
            ("1234.56", Some(123_456)),
            ("1.234,56", Some(123_456)),
            ("1,234.56", Some(123_456)),
            ("-35,5", Some(-3_550)),
            ("35,50-", Some(-3_550)),
            ("(35,50)", Some(-3_550)),
            ("R$ 1.234", Some(123_400)),
            ("- R$ 12,00", Some(-1_200)),
            ("R$ 35,50 D", Some(-3_550)),
            ("35,50 C", Some(3_550)),
            ("\u{2212}10", Some(-1_000)),
            ("12", Some(1_200)),
            (",50", Some(50)),
            ("1234,5600000000001", Some(123_456)),
            ("1.234.567,89", Some(123_456_789)),
            ("x", None),
            ("", None),
            ("-", None),
            ("21/12", None),
            ("999999999999999", None),
        ] {
            assert_eq!(centavos(t), v, "{t}");
        }
    }

    #[test]
    fn todo_jeito_de_escrever_dia() {
        let hoje = date!(2026 - 12 - 21);
        for (t, d) in [
            ("05/12/2026", Some(date!(2026 - 12 - 05))),
            ("5/9/26", Some(date!(2026 - 09 - 05))),
            ("2026-12-05", Some(date!(2026 - 12 - 05))),
            ("2026-12-05T10:20:00Z", Some(date!(2026 - 12 - 05))),
            ("05-12-2026 10:20", Some(date!(2026 - 12 - 05))),
            ("05.12.2026", Some(date!(2026 - 12 - 05))),
            ("20261205120000[-3:BRT]", Some(date!(2026 - 12 - 05))),
            ("5 de setembro de 2026", Some(date!(2026 - 09 - 05))),
            ("05 set 2026", Some(date!(2026 - 09 - 05))),
            ("05/OUT", Some(date!(2026 - 10 - 05))),
            ("05/12", Some(date!(2026 - 12 - 05))),
            ("28/12", Some(date!(2025 - 12 - 28))),
            ("31/02/2026", None),
            ("12", None),
            ("1.234", None),
            ("Saldo", None),
        ] {
            assert_eq!(dia(t, hoje), d, "{t}");
        }
    }
}
