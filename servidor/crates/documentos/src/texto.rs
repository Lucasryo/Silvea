//! O que uma pessoa escreveu, pronto para o banco. Igual ao do clínico: área não depende de área.

use nucleo::{Erro, Resposta};
use time::{OffsetDateTime, macros::datetime};
use uuid::Uuid;

// Dia como a tela manda: `1968-03-14`. Usa-se com `#[serde(with = "dia::option")]`.
time::serde::format_description!(pub dia, Date, "[year]-[month]-[day]");

/// Minúsculas e sem acento, para comparar.
#[must_use]
pub fn limpa(t: &str) -> String {
    t.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| {
            Some(match c {
                'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'í' | 'ì' | 'î' | 'ï' => 'i',
                'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
                'ú' | 'ù' | 'û' | 'ü' => 'u',
                'ç' => 'c',
                'ñ' => 'n',
                '\u{300}'..='\u{36f}' => return None,
                c => c,
            })
        })
        .collect()
}

/// Sem o caractere nulo, que o Postgres recusa, sem espaço sobrando nas pontas e dentro do limite.
///
/// # Errors
/// `texto_longo` quando passa de `max` letras.
pub fn aceita(t: &str, max: usize) -> Resposta<String> {
    let t = t.replace('\0', "").trim().to_owned();
    if t.len() > max && t.chars().count() > max {
        return Err(Erro::invalido("texto_longo", format!("O texto passou de {max} letras.")));
    }
    Ok(t)
}

/// Campo opcional: vazio vira nulo.
///
/// # Errors
/// `texto_longo` quando passa de `max` letras.
pub fn aceita_opcional(t: Option<&str>, max: usize) -> Resposta<Option<String>> {
    Ok(t.map(|t| aceita(t, max)).transpose()?.filter(|t| !t.is_empty()))
}

/// # Errors
/// `falta_motivo` quando não diz nada, `texto_longo` quando passa de 500 letras.
pub fn motivo(t: &str) -> Resposta<String> {
    let t = aceita(t, 500)?;
    if t.chars().count() < 3 {
        return Err(Erro::invalido("falta_motivo", "Diga o motivo."));
    }
    Ok(t)
}

/// Assinatura com o dedo: só o caminho de um desenho, para nunca virar outra coisa na tela de quem abre.
///
/// # Errors
/// `falta_assinar` quando é curto demais para ser um traço, `desenho_invalido` quando não é um desenho.
pub fn traco(t: &str) -> Resposta<String> {
    let t = t.trim();
    if t.len() < 20 {
        return Err(Erro::invalido("falta_assinar", "Falta sua assinatura."));
    }
    let serve = |b: u8| b.is_ascii_digit() || b"MmLlHhVvCcSsQqTtZz .,-".contains(&b);
    if t.len() > 60_000 || !t.starts_with('M') || !t.bytes().all(serve) {
        return Err(Erro::invalido("desenho_invalido", "A assinatura não deu certo. Limpe e tente de novo."));
    }
    Ok(t.to_owned())
}

/// Nome e sobrenome.
///
/// # Errors
/// `falta_nome` quando não tem as duas partes.
pub fn nome_inteiro(t: &str) -> Resposta<String> {
    let t = aceita(t, 160)?;
    if t.split_whitespace().filter(|p| p.chars().any(char::is_alphabetic)).count() < 2 {
        return Err(Erro::invalido("falta_nome", "Escreva nome e sobrenome."));
    }
    Ok(t)
}

/// Cursor das listas: microssegundos e id do último que apareceu.
///
/// # Errors
/// `pedido_invalido` quando não é um cursor nosso.
pub fn le_cursor(c: Option<&str>) -> Resposta<Option<(OffsetDateTime, Uuid)>> {
    let Some(c) = c.filter(|c| !c.is_empty()) else { return Ok(None) };
    c.split_once('_')
        .and_then(|(q, id)| {
            let q = OffsetDateTime::from_unix_timestamp_nanos(q.parse::<i64>().ok()? as i128 * 1000).ok()?;
            Some(Some((q, id.parse().ok()?)))
        })
        .ok_or_else(|| Erro::invalido("pedido_invalido", "O endereço veio incompleto."))
}

#[must_use]
pub fn cursor(quando: OffsetDateTime, id: Uuid) -> String {
    format!("{}_{}", quando.unix_timestamp_nanos() / 1000, id.simple())
}

/// Depois de tudo: começo de uma lista que vai do mais novo para o mais antigo.
pub const FIM: OffsetDateTime = datetime!(9999-12-31 0:00 UTC);

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn traco_so_aceita_desenho() {
        assert!(traco("M10.5 20 L30 40.25 L-1 2,3").is_ok());
        for t in ["", "M1 1", "L10 10 L20 20 L30 30", "M1 1 L2 2 L3 3\"><script>alert(1)</script>"] {
            assert!(traco(t).is_err(), "{t}");
        }
        assert!(traco(&format!("M{}", "1 ".repeat(40_000))).is_err());
    }

    #[test]
    fn nome_pede_duas_partes() {
        assert_eq!(nome_inteiro("  Bruno Lacerda ").unwrap(), "Bruno Lacerda");
        for t in ["Bruno", "Bruno .", "", "1 2"] {
            assert!(nome_inteiro(t).is_err(), "{t}");
        }
    }

    #[test]
    fn cursor_vai_e_volta() {
        let (q, id) = (OffsetDateTime::from_unix_timestamp(1_797_852_000).unwrap(), Uuid::from_u128(7));
        assert_eq!(le_cursor(Some(&cursor(q, id))).unwrap(), Some((q, id)));
        assert_eq!(le_cursor(None).unwrap(), None);
        assert!(le_cursor(Some("x_y")).is_err());
    }
}
