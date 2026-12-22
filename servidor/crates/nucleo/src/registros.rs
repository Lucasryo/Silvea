//! Números de registro do Brasil: CPF, CNPJ, CEP, estado e município. Só a conta que diz se existem.

/// Estado e os dois números que abrem o código do IBGE dos municípios dele.
pub const ESTADOS: [(&str, &str); 27] = [
    ("RO", "11"),
    ("AC", "12"),
    ("AM", "13"),
    ("RR", "14"),
    ("PA", "15"),
    ("AP", "16"),
    ("TO", "17"),
    ("MA", "21"),
    ("PI", "22"),
    ("CE", "23"),
    ("RN", "24"),
    ("PB", "25"),
    ("PE", "26"),
    ("AL", "27"),
    ("SE", "28"),
    ("BA", "29"),
    ("MG", "31"),
    ("ES", "32"),
    ("RJ", "33"),
    ("SP", "35"),
    ("PR", "41"),
    ("SC", "42"),
    ("RS", "43"),
    ("MS", "50"),
    ("MT", "51"),
    ("GO", "52"),
    ("DF", "53"),
];

/// Confere os dois últimos números. Todos iguais passam na conta, mas não existem. Só números, sem ponto.
#[must_use]
pub fn cpf_certo(cpf: &str) -> bool {
    let n: Vec<u32> = cpf.chars().filter_map(|c| c.to_digit(10)).collect();
    if n.len() != 11 || cpf.len() != 11 || n.iter().all(|d| *d == n[0]) {
        return false;
    }
    [9usize, 10].into_iter().all(|k| {
        let soma: u32 = n[..k].iter().zip((2..=11).rev().skip(10 - k)).map(|(d, peso)| d * peso).sum();
        soma * 10 % 11 % 10 == n[k]
    })
}

/// Os dois números do fim, pela conta da Receita. Desde 2026 os doze primeiros podem ter letra. Sem ponto nem
/// barra, e em maiúscula.
#[must_use]
pub fn cnpj_certo(c: &str) -> bool {
    let b = c.as_bytes();
    if b.len() != 14
        || !b[..12].iter().all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
        || !b[12..].iter().all(u8::is_ascii_digit)
        || b.iter().all(|x| *x == b[0])
    {
        return false;
    }
    let digito = |n: usize| {
        let soma: u32 =
            b[..n].iter().rev().zip((2..=9u32).cycle()).map(|(b, peso)| u32::from(b - b'0') * peso).sum();
        match soma % 11 {
            0 | 1 => 0,
            r => 11 - r,
        }
    };
    u32::from(b[12] - b'0') == digito(12) && u32::from(b[13] - b'0') == digito(13)
}

/// Tira ponto, barra, traço, parêntese e espaço, e põe em maiúscula.
#[must_use]
pub fn so_letras(t: &str) -> String {
    t.chars()
        .filter(|c| !matches!(c, '.' | '/' | '-' | '(' | ')') && !c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase()
}

#[must_use]
pub fn uf_certa(uf: &str) -> bool {
    ESTADOS.iter().any(|(e, _)| *e == uf)
}

/// Sete números, e do estado que a pessoa disse.
#[must_use]
pub fn municipio_certo(ibge: &str, uf: Option<&str>) -> bool {
    ibge.len() == 7
        && ibge.bytes().all(|b| b.is_ascii_digit())
        && ESTADOS.iter().any(|(e, n)| ibge.starts_with(n) && uf.is_none_or(|uf| uf == *e))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cpf_e_cnpj() {
        for certo in ["52998224725", "11144477735", "00000000191"] {
            assert!(cpf_certo(certo), "{certo}");
        }
        for errado in ["52998224724", "11111111111", "5299822472", "529.982.247-25", ""] {
            assert!(!cpf_certo(errado), "{errado}");
        }
        assert!(cnpj_certo("11222333000181"));
        assert!(cnpj_certo("12ABC34501DE35"), "exemplo da própria Receita");
        assert!(!cnpj_certo("11222333000182") && !cnpj_certo("00000000000000") && !cnpj_certo("1122"));
        assert_eq!(so_letras(" 12.abc.345/01de-35 "), "12ABC34501DE35");
    }

    #[test]
    fn municipio_e_do_estado() {
        assert!(municipio_certo("3550308", Some("SP")) && municipio_certo("5300108", None));
        assert!(!municipio_certo("3550308", Some("RJ")) && !municipio_certo("355030", None));
        assert!(!municipio_certo("9950308", None) && uf_certa("DF") && !uf_certa("sp"));
    }
}
