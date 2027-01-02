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

const DDDS: &[u8] = &[
    11, 12, 13, 14, 15, 16, 17, 18, 19, 21, 22, 24, 27, 28, 31, 32, 33, 34, 35, 37, 38, 41, 42, 43, 44, 45,
    46, 47, 48, 49, 51, 53, 54, 55, 61, 62, 63, 64, 65, 66, 67, 68, 69, 71, 73, 74, 75, 77, 79, 81, 82, 83,
    84, 85, 86, 87, 88, 89, 91, 92, 93, 94, 95, 96, 97, 98, 99,
];

/// O que se diz a quem escreveu um telefone que não disca.
pub const TELEFONE_PEDE: &str = "use o DDD e 8 ou 9 números. De outro país, comece com +.";

/// Telefone que dá para discar: DDD do Brasil e 8 ou 9 números, com ou sem o 55 e o zero na frente. Começando com `+`,
/// é de outro país, e vale de 8 a 15 números. O que vem depois de uma letra, como o ramal, não conta.
#[must_use]
pub fn telefone_certo(t: &str) -> bool {
    telefone_lido(t).is_some()
}

/// Só os números que se guardam: o do Brasil com o DDD, sem o 55 e sem o zero, e o de outro país com o código dele. É a
/// leitura única, a mesma de `web/src/pacientes/telefone.ts`. Número a mais não some: aí não há leitura, e a tela pergunta.
#[must_use]
pub fn telefone_lido(t: &str) -> Option<String> {
    let t = t.trim();
    let n: String = t.chars().take_while(|c| !c.is_alphabetic()).filter(char::is_ascii_digit).collect();
    if t.starts_with('+') && !n.starts_with("55") {
        return (8..=15).contains(&n.len()).then_some(n);
    }
    // Com o `+`, o 55 é sempre o país. Sem ele, 55 também é DDD: um número a mais num celular de lá não vira outro telefone.
    let celular_do_55 = n.len() == 12 && n[2..].starts_with('9') && n.as_bytes()[4] >= b'6';
    let n = if t.starts_with('+') || (n.len() >= 12 && n.starts_with("55") && !celular_do_55) {
        &n[2..]
    } else {
        &n
    };
    let n = n.strip_prefix('0').unwrap_or(n);
    let b = n.as_bytes();
    let certo = matches!(b.len(), 10 | 11)
        && DDDS.contains(&((b[0] - b'0') * 10 + b[1] - b'0'))
        && if b.len() == 11 { b[2] == b'9' } else { b[2] >= b'2' };
    certo.then(|| n.to_owned())
}

/// O telefone como fica na ficha: o 55 e o zero da frente saem, e o resto fica do jeito que foi escrito. Com recado junto,
/// ou sem leitura, não se mexe em nada.
#[must_use]
pub fn telefone_guardado(t: String) -> String {
    let n: String = t.chars().filter(char::is_ascii_digit).collect();
    match telefone_lido(&t) {
        Some(lido) if lido.len() < n.len() && !t.contains(char::is_alphabetic) => lido,
        _ => t,
    }
}

/// Tira ponto, barra, traço, parêntese e espaço, e põe em maiúscula.
#[must_use]
pub fn so_letras(t: &str) -> String {
    t.chars()
        .filter(|c| !matches!(c, '.' | '/' | '-' | '(' | ')') && !c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase()
}

/// O registro no conselho tem forma de registro? Só a forma: quem confere se é dela é gente, no painel. O do CRM tem de um a
/// sete números, com o prefixo do estado onde há, e às vezes uma letra no fim (`52-12345-6`, `1234-P`). Só zeros não é
/// número de ninguém, e no Rio o 52 é o começo de todos: sozinho, é número cortado.
#[must_use]
pub fn registro_certo(conselho: &str, numero: &str, uf: &str) -> bool {
    let numeros = numero.bytes().filter(u8::is_ascii_digit).count();
    let letras = numero.bytes().filter(u8::is_ascii_alphabetic).count();
    let so_o_que_cabe = numero.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'/' | b'-'));
    // A sigla vem no próprio campo: escrita de novo no número, sairia duas vezes no papel.
    let forma = match conselho {
        // No Rio o 52 vem na frente, e o número novo tem sete algarismos e o dígito.
        "CRM" if uf == "RJ" => (4..=10).contains(&numeros) && letras <= 2,
        "CRM" | "CRMV" | "CRO" => (1..=8).contains(&numeros) && letras <= 2,
        _ => (1..=12).contains(&numeros) && letras <= 4,
    };
    uf_certa(uf)
        && so_o_que_cabe
        && !tem_letra_no_lugar(numero)
        && forma
        && numero.len() <= 20
        && numero.bytes().any(|b| matches!(b, b'1'..=b'9'))
}

/// O título na frente do nome, com ou sem o ponto: `dr`, `Dra.`, `enf.`. Em branco quando não há.
#[must_use]
pub fn titulo(nome: &str) -> &str {
    let (t, resto) = nome.trim().split_once(' ').unwrap_or_default();
    let puro = t.strip_suffix('.').unwrap_or(t).to_lowercase();
    let e_titulo = ["dr", "dra", "doutor", "doutora", "enf", "prof", "profa"].contains(&puro.as_str());
    if e_titulo && !resto.trim().is_empty() { t } else { "" }
}

/// `Dra. Marina Falcão` vira `Dra. Marina`, e `dr otavio lins` vira `dr otavio`.
#[must_use]
pub fn nome_curto(nome: &str) -> String {
    let n = if titulo(nome).is_empty() { 1 } else { 2 };
    nome.split_whitespace().take(n).collect::<Vec<_>>().join(" ")
}

/// O que se diz a quem escreveu letra no lugar de número no registro.
pub const LETRA_NO_LUGAR: &str = "Há uma letra no meio do número do registro. Se for zero, escreva 0.";

/// Letra no lugar de número: a letra O sozinha, que é quase sempre um zero, e letra colada entre dois números. A letra de
/// verdade vem no fim ou separada, como `1234-P` e `112233-ENF`.
#[must_use]
pub fn tem_letra_no_lugar(numero: &str) -> bool {
    let b = numero.as_bytes();
    let numero_em = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    let mut i = 0;
    while i < b.len() {
        let de = i;
        while b.get(i).is_some_and(u8::is_ascii_alphabetic) {
            i += 1;
        }
        if i > de {
            let meio = de > 0 && numero_em(de - 1) && numero_em(i);
            if meio || b[de..i].iter().all(|l| l.eq_ignore_ascii_case(&b'O')) {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// A sigla, o número e o estado de um registro escrito numa linha só: `CRM 52-98765-4 RJ`, `CRM/SP 123456`, `CRM 1234-P SP`.
/// O número sai inteiro, com o traço, o ponto e a letra dele. O que não está escrito volta vazio, nunca adivinhado.
#[must_use]
pub fn registro_do_texto(t: &str) -> (String, String, String) {
    const SEPARA: [char; 4] = [' ', '/', '-', '.'];
    let t = t.trim();
    let (sigla, resto) = t.split_at(t.find(|c: char| !c.is_alphabetic()).unwrap_or(t.len()));
    let estado = |p: &str| Some(p.to_uppercase()).filter(|p| uf_certa(p));
    let resto = resto.trim_matches(SEPARA);
    // O estado vem colado na sigla, ou no fim. Uma letra só no fim é do número.
    let (numero, uf) = resto
        .split_once(SEPARA)
        .and_then(|(a, b)| Some((b, estado(a)?)))
        .or_else(|| resto.rsplit_once(SEPARA).and_then(|(a, b)| Some((a, estado(b)?))))
        .unwrap_or((resto, String::new()));
    (sigla.to_owned(), numero.trim_matches(SEPARA).to_owned(), uf)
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
    fn telefone_que_da_para_discar() {
        for certo in [
            "(11) 90000-0101",
            "11 4000-0000",
            "011 90000 0101",
            "+55 11 90000-0101",
            "5511900000101",
            "(11) 4000-0000 ramal 22",
            "+351 912 345 678",
            "+1 (212) 555-0100",
        ] {
            assert!(telefone_certo(certo), "{certo}");
        }
        for errado in [
            "",
            "123",
            "90000-0101",
            "4000-0000",
            "(10) 90000-0101",
            "(11) 80000-01012",
            "119000001010",
            "+55 90000-0101",
            "+123",
        ] {
            assert!(!telefone_certo(errado), "{errado}");
        }
    }

    /// O zero e o 55 da frente não são do número, e nenhum outro algarismo some.
    #[test]
    fn telefone_se_le_de_um_jeito_so() {
        for t in [
            "(21) 98877-6655",
            "021 98877-6655",
            "0 21 98877 6655",
            "+55 21 98877-6655",
            "+55 (021) 98877-6655",
            "5521988776655",
            "55 021 98877-6655",
            "21 98877-6655 recado 3322-1100",
        ] {
            assert_eq!(telefone_lido(t).as_deref(), Some("21988776655"), "{t}");
        }
        for (t, n) in [
            ("(55) 99999-1234", "55999991234"),
            ("055 3222-1234", "5532221234"),
            ("55 99 3521-1234", "9935211234"),
            ("+351 912 345 678", "351912345678"),
        ] {
            assert_eq!(telefone_lido(t).as_deref(), Some(n), "{t}");
        }
        for (t, fica) in [
            ("021 98877-6655", "21988776655"),
            ("(21) 98877-6655", "(21) 98877-6655"),
            ("021 98877-6655 recado 3322-1100", "021 98877-6655 recado 3322-1100"),
            ("021 98877-665512", "021 98877-665512"),
        ] {
            assert_eq!(telefone_guardado(t.to_owned()), fica);
        }
        for t in ["(21) 98877-66551", "(55) 99999-12345", "(21) 98877-6655 / 3322-1100", "21 8877-66"] {
            assert_eq!(telefone_lido(t), None, "{t}");
        }
    }

    #[test]
    fn titulo_sem_ponto_nao_e_nome() {
        for (n, t, c) in [
            ("Dra. Marina Falcão", "Dra.", "Dra. Marina"),
            ("dr otavio lins", "dr", "dr otavio"),
            ("DRA SÔNIA", "DRA", "DRA SÔNIA"),
            ("Drauzio Lins", "", "Drauzio"),
            ("Enfiel Rocha", "", "Enfiel"),
            ("Dr", "", "Dr"),
            ("Lia Prado", "", "Lia"),
        ] {
            assert_eq!((titulo(n), nome_curto(n).as_str()), (t, c), "{n}");
        }
    }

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

    #[test]
    fn registro_escrito_numa_linha_nao_perde_pedaco() {
        for (t, c, n, uf) in [
            ("CRM 123456 SP", "CRM", "123456", "SP"),
            ("CRM 52-98765-4 RJ", "CRM", "52-98765-4", "RJ"),
            ("CRM-RJ 52.98765-4", "CRM", "52.98765-4", "RJ"),
            ("CRM/SP 123456", "CRM", "123456", "SP"),
            ("CRM 123456/SP", "CRM", "123456", "SP"),
            ("CRM 123456-sp", "CRM", "123456", "SP"),
            ("CRM 1234-P SP", "CRM", "1234-P", "SP"),
            ("CRM 1234-P", "CRM", "1234-P", ""),
            ("CRP 06/12345 SP", "CRP", "06/12345", "SP"),
            ("CREFITO 3/12345-F SP", "CREFITO", "3/12345-F", "SP"),
            ("CRM", "CRM", "", ""),
            ("", "", "", ""),
        ] {
            assert_eq!(registro_do_texto(t), (c.to_owned(), n.to_owned(), uf.to_owned()), "{t}");
        }
    }

    #[test]
    fn registro_do_conselho() {
        for (c, n, uf) in [
            ("CRM", "123456", "SP"),
            ("CRM", "12", "AC"),
            ("CRM", "52-12345-6", "RJ"),
            ("CRM", "52.12345-6", "RJ"),
            ("CRM", "52-0107732-5", "RJ"),
            ("CRM", "9876-D", "DF"),
            ("CRM", "1234-P", "MG"),
            ("CRP", "06/12345", "SP"),
            ("COREN", "112233-ENF", "SP"),
            ("COREN", "112233-OBST", "SP"),
            ("CREFITO", "3/12345-F", "SP"),
            ("CRO", "CD-12345", "RJ"),
        ] {
            assert!(super::registro_certo(c, n, uf), "{c} {n} {uf}");
        }
        for (c, n, uf) in [
            ("CRM", "0000", "SP"),
            ("CRM", "52", "RJ"),
            ("CRM", "123456789", "SP"),
            ("CRM", "CRM123", "SP"),
            ("CRM", "123456", "XX"),
            ("CRM", "", "SP"),
            ("CRM", "12 34", "SP"),
            ("CRP", "ABC", "SP"),
            // A letra O no lugar do zero, e letra no meio do número.
            ("CRM", "12O456", "SP"),
            ("CRM", "12345O", "SP"),
            ("CRM", "O12345", "SP"),
            ("CRM", "52-1O345-6", "RJ"),
            ("CRM", "12L456", "SP"),
            ("COREN", "1122O3-ENF", "SP"),
        ] {
            assert!(!super::registro_certo(c, n, uf), "{c} {n} {uf}");
        }
    }
}
