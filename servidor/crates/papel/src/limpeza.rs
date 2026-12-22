//! Arruma o texto antes de ele chegar no papel: tira o que não se vê, junta acento solto e confere se há fonte.

use std::{collections::HashSet, sync::OnceLock};

use serde_json::Value;
use unicode_normalization::{UnicodeNormalization, is_nfc};

use crate::{Erro, mundo};

/// Palavra mais comprida que isto ganha lugares para quebrar: um código colado sem espaço não pode sair da folha.
const PALAVRA: usize = 24;

fn letras() -> &'static HashSet<char> {
    static LETRAS: OnceLock<HashSet<char>> = OnceLock::new();
    LETRAS.get_or_init(|| {
        let mut l = HashSet::new();
        for dados in mundo::FONTES {
            let Ok(f) = ttf_parser::Face::parse(dados, 0) else { continue };
            for t in f
                .tables()
                .cmap
                .iter()
                .flat_map(|c| c.subtables)
                .filter(ttf_parser::cmap::Subtable::is_unicode)
            {
                t.codepoints(|c| {
                    if let Some(c) = char::from_u32(c).filter(|c| t.glyph_index(*c as u32).is_some()) {
                        l.insert(c);
                    }
                });
            }
        }
        l
    })
}

/// O que não se vê ou muda a ordem de leitura. Um controle de direção no nome faria o papel mostrar uma coisa e o
/// arquivo guardar outra.
fn invisivel(c: char) -> bool {
    (c.is_control() && c != '\n')
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e0fff}')
}

fn texto(t: &str) -> Result<String, Erro> {
    let mut sai = String::with_capacity(t.len());
    let limpo = t.replace("\r\n", "\n").replace(['\r', '\u{2028}', '\u{2029}'], "\n").replace('\t', " ");
    let limpo = if is_nfc(&limpo) { limpo } else { limpo.nfc().collect() };
    let mut palavra = vec![];
    let fecha = |palavra: &mut Vec<char>, sai: &mut String| {
        let longa = palavra.len() > PALAVRA;
        for (i, c) in palavra.drain(..).enumerate() {
            if longa && i > 0 {
                sai.push('\u{200b}');
            }
            sai.push(c);
        }
    };
    let mut letra = limpo.chars().filter(|c| !invisivel(*c)).peekable();
    while let Some(c) = letra.next() {
        if c == ' ' || c == '\n' {
            // Telefone não parte depois do DDD.
            let ddd =
                c == ' ' && palavra.last() == Some(&')') && letra.peek().is_some_and(char::is_ascii_digit);
            fecha(&mut palavra, &mut sai);
            sai.push(if ddd { '\u{a0}' } else { c });
        } else if letras().contains(&c) {
            palavra.push(c);
        } else if c.is_whitespace() {
            fecha(&mut palavra, &mut sai);
            sai.push(' ');
        } else {
            return Err(Erro::LetraSemDesenho(c));
        }
    }
    fecha(&mut palavra, &mut sai);
    Ok(sai)
}

/// Passa em todo texto dos dados, em qualquer lugar em que ele esteja.
pub fn arruma(v: &mut Value) -> Result<(), Erro> {
    match v {
        Value::String(t) => *t = texto(t)?,
        Value::Array(l) => l.iter_mut().try_for_each(arruma)?,
        Value::Object(o) => o.values_mut().try_for_each(arruma)?,
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn tira_o_invisivel_e_recusa_o_que_nao_tem_desenho() {
        assert_eq!(texto("Jos\u{65}\u{301}\r\nda\tSilva\u{202e}\u{200b}").unwrap(), "José\nda Silva");
        assert_eq!(texto("5 µg/kg, H₂O, ≥ 38 °C, α, ☐, ♀, ½").unwrap(), "5 µg/kg, H₂O, ≥ 38 °C, α, ☐, ♀, ½");
        assert!(matches!(texto("dor 😀"), Err(Erro::LetraSemDesenho('😀'))));
        assert_eq!(texto(&"a".repeat(30)).unwrap().matches('\u{200b}').count(), 29);
        assert_eq!(texto(&"a".repeat(24)).unwrap(), "a".repeat(24));
    }
}
