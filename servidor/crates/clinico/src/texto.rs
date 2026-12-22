//! Leitura de texto por regra: sem acento, partes da evolução e o que não pode ir para o banco.

use nucleo::{Erro, Resposta};
use serde_json::Value;

/// Minúsculas e sem acento, para comparar o que uma pessoa escreveu com o que está guardado.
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
                // Acento solto, de quem manda a letra e o acento separados.
                '\u{300}'..='\u{36f}' => return None,
                c => c,
            })
        })
        .collect()
}

/// Palavras limpas, na ordem em que aparecem.
pub fn palavras(t: &str) -> Vec<String> {
    limpa(t).split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(str::to_owned).collect()
}

const TITULOS: [&str; 4] = ["queixa", "exame", "conduta", "orientacoes"];

/// Título sozinho na linha, com ou sem dois pontos no fim.
fn titulo(linha: &str) -> Option<&'static str> {
    let l = linha.trim().trim_end_matches(':').trim_end();
    // O maior título tem 12 bytes com acento: linha comprida nem precisa ser limpa.
    if l.len() > 16 {
        return None;
    }
    let l = limpa(l);
    TITULOS.into_iter().find(|t| *t == l)
}

/// Tem algo escrito, sem contar espaço, pontuação e lacuna `___`.
fn escrito(linha: &str) -> bool {
    linha.chars().any(char::is_alphanumeric)
}

/// A evolução é um texto só, com Queixa, Exame, Conduta e Orientações como títulos.
pub fn tem_conduta(texto: &str) -> bool {
    let mut dentro = false;
    texto.lines().any(|l| match titulo(l) {
        Some(t) => {
            dentro = t == "conduta";
            false
        }
        None => dentro && escrito(l),
    })
}

/// O que vem antes do primeiro título, e cada título como a pessoa escreveu com o texto dele. Nada fica de fora.
pub fn em_partes(texto: &str) -> (String, Vec<(String, String)>) {
    let mut antes = String::new();
    let mut partes: Vec<(String, String)> = vec![];
    for l in texto.lines() {
        if titulo(l).is_some() {
            partes.push((l.trim().trim_end_matches(':').trim_end().to_owned(), String::new()));
            continue;
        }
        let onde = partes.last_mut().map_or(&mut antes, |p| &mut p.1);
        onde.push_str(l);
        onde.push('\n');
    }
    let limpo = |t: &str| t.trim_matches('\n').trim_end().to_owned();
    (limpo(&antes), partes.into_iter().map(|(t, c)| (t, limpo(&c))).collect())
}

/// Primeira linha com conteúdo, para a linha do tempo. Até 140 letras.
pub fn primeira_linha(texto: &str) -> String {
    let l = texto.lines().find(|l| titulo(l).is_none() && escrito(l)).unwrap_or("").trim();
    match l.char_indices().nth(140) {
        Some((i, _)) => format!("{}...", l[..i].trim_end()),
        None => l.to_owned(),
    }
}

/// Texto da pessoa pronto para o banco: sem o caractere nulo, que o Postgres recusa, e dentro do limite.
///
/// # Errors
/// `texto_longo` quando passa de `max` letras.
pub fn aceita(t: String, max: usize) -> Resposta<String> {
    let t = if t.contains('\0') { t.replace('\0', "") } else { t };
    // Contar letra é caro só quando há chance de passar.
    if t.len() > max && t.chars().count() > max {
        return Err(Erro::invalido("texto_longo", format!("O texto passou de {max} letras.")));
    }
    Ok(t)
}

/// Campo opcional: vazio vira nulo.
///
/// # Errors
/// `texto_longo` quando passa de `max` letras.
pub fn aceita_opcional(t: Option<String>, max: usize) -> Resposta<Option<String>> {
    Ok(match t {
        Some(t) => Some(aceita(t, max)?.trim().to_owned()).filter(|t| !t.is_empty()),
        None => None,
    })
}

/// Desenho do corpo e do exame: a tela manda, o servidor confere tamanho e guarda como veio.
///
/// # Errors
/// `desenho_invalido` quando é grande demais ou tem o caractere nulo.
pub fn aceita_json(v: &Value) -> Resposta<()> {
    let t = v.to_string();
    if t.len() > 100 * 1024 || t.contains("\\u0000") {
        return Err(Erro::invalido(
            "desenho_invalido",
            "As marcas não couberam. Tire algumas e tente de novo.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn partes_guardam_tudo_o_que_foi_escrito() {
        let (antes, p) = em_partes("Veio com a filha.\n\nQueixa:\nDor.\n\nPior à noite.\n\nConduta\n\n");
        assert_eq!(antes, "Veio com a filha.");
        let p: Vec<_> = p.iter().map(|(t, c)| (t.as_str(), c.as_str())).collect();
        assert_eq!(p, [("Queixa", "Dor.\n\nPior à noite."), ("Conduta", "")]);
        assert_eq!(em_partes("Só texto, sem título."), ("Só texto, sem título.".into(), vec![]));
    }

    #[test]
    fn limpa_acento_junto_e_solto() {
        assert_eq!(limpa("Penicilina É AÇÃO"), "penicilina e acao");
        assert_eq!(limpa("ac\u{327}a\u{303}o"), "acao");
        assert_eq!(palavras("Anti-inflamatório, 400 mg"), ["anti", "inflamatorio", "400", "mg"]);
    }

    #[test]
    fn conduta_precisa_ter_algo_escrito() {
        assert!(tem_conduta("Queixa\nDor\n\nConduta\nRepouso.\n\nOrientações\n"));
        assert!(tem_conduta("conduta:\r\n- alta"));
        assert!(!tem_conduta("Queixa\nDor\n\nConduta\n\nOrientações\nRepouso"));
        assert!(!tem_conduta("Conduta\n___\n"), "lacuna não é conduta");
        assert!(!tem_conduta("A conduta foi repouso"), "sem título não vale");
        assert!(!tem_conduta(""));
    }

    #[test]
    fn resumo_pula_titulo_e_corta() {
        assert_eq!(primeira_linha("Queixa\n\nDor lombar.\nMais"), "Dor lombar.");
        assert_eq!(primeira_linha(&"é".repeat(300)).chars().count(), 143);
        assert_eq!(primeira_linha("Queixa\n"), "");
    }

    #[test]
    fn nulo_sai_e_limite_conta_letra() {
        assert_eq!(aceita("a\0b".into(), 5).unwrap(), "ab");
        assert!(aceita("é".repeat(5), 5).is_ok());
        assert!(aceita("é".repeat(6), 5).is_err());
        assert!(aceita_json(&serde_json::json!({"a": "\0"})).is_err());
    }
}
