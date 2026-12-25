//! O que pode sair daqui. Nome, documento, telefone e e-mail ficam: o fornecedor recebe só o que precisa para
//! organizar o texto.

/// Sem acento e em minúscula, letra por letra.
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

pub const PESSOA: &str = "[pessoa]";
const NUMERO: &str = "[número]";
const EMAIL: &str = "[e-mail]";

/// As palavras de um nome que identificam alguém. Partícula e inicial ficam de fora.
pub fn partes_do_nome<'a>(nomes: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut v: Vec<String> = nomes
        .into_iter()
        .flat_map(str::split_whitespace)
        .map(limpa)
        .filter(|p| p.chars().count() > 2 && !matches!(p.as_str(), "dos" | "das" | "dra" | "enf"))
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Troca nome, e-mail e número comprido. O nome só sai quando está com letra maiúscula: "mancha rosa" continua na
/// ficha de quem se chama Rosa.
pub fn mascara(t: &str, nomes: &[String]) -> String {
    let mut o = String::with_capacity(t.len());
    for (i, linha) in t.split('\n').enumerate() {
        if i > 0 {
            o.push('\n');
        }
        let semmail: Vec<&str> = linha.split(' ').map(|p| if p.contains('@') { EMAIL } else { p }).collect();
        palavras(&troca_numeros(&semmail.join(" "), |_| NUMERO.into()), nomes, &mut o);
    }
    o
}

fn palavras(t: &str, nomes: &[String], o: &mut String) {
    let mut ini = None;
    // Um espaço no fim faz a última palavra fechar como as outras.
    for (i, c) in t.char_indices().chain([(t.len(), ' ')]) {
        match (ini, c.is_alphabetic()) {
            (None, true) => ini = Some(i),
            (Some(a), false) => {
                let p = &t[a..i];
                let nome = p.starts_with(char::is_uppercase) && nomes.contains(&limpa(p));
                // Nome e sobrenome viram uma marca só.
                if !nome {
                    o.push_str(p);
                } else if !o.trim_end().ends_with(PESSOA) {
                    o.push_str(PESSOA);
                } else {
                    o.truncate(o.trim_end().len());
                }
                ini = None;
            }
            _ => {}
        }
        if ini.is_none() && i < t.len() {
            o.push(c);
        }
    }
}

/// CPF, telefone, cartão do convênio: oito algarismos ou mais, mesmo separados por ponto, traço ou parêntese.
pub fn troca_numeros(t: &str, mut por: impl FnMut(&str) -> String) -> String {
    let c: Vec<char> = t.chars().collect();
    let mut o = String::with_capacity(t.len());
    let mut i = 0;
    while i < c.len() {
        if c[i].is_ascii_digit() || (c[i] == '(' && c.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let (mut j, mut quantos, mut fim) = (i, 0, i);
            while j < c.len() && (c[j].is_ascii_digit() || matches!(c[j], '.' | '-' | '(' | ')' | ' ')) {
                if c[j].is_ascii_digit() {
                    quantos += 1;
                    fim = j + 1;
                }
                j += 1;
            }
            // "120 80 130 85" é lista de medidas: separado por espaço, só conta quando um grupo tem quatro juntos.
            let trecho: String = c[i..fim].iter().collect();
            let comprido = trecho.split(|x: char| !x.is_ascii_digit()).any(|g| g.len() >= 4);
            if quantos >= 8 && (comprido || !trecho.contains(' ')) {
                o.push_str(&por(&trecho));
                i = fim;
                continue;
            }
        }
        o.push(c[i]);
        i += 1;
    }
    o
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nome_documento_e_contato_ficam_aqui() {
        let n = partes_do_nome(["Nair Coelho da Silva", "Dra. Marina Falcão"]);
        assert_eq!(n, ["coelho", "dra.", "falcao", "marina", "nair", "silva"]);
        assert_eq!(
            mascara("Nair Coelho, CPF 123.456.789-09, dói o joelho. Fale com a Nair", &n),
            "[pessoa], CPF [número], dói o joelho. Fale com a [pessoa]"
        );
        assert_eq!(mascara("ligar (11) 90000-0001 ou nair@casa.exemplo", &n), "ligar [número] ou [e-mail]");
        assert_eq!(mascara("CARTÃO 12345678901", &n), "CARTÃO [número]");
    }

    #[test]
    fn medida_e_palavra_comum_passam() {
        let n = partes_do_nome(["Rosa Lima"]);
        assert_eq!(
            mascara("Mancha rosa, PA 120 80, FC 98, T 36,5", &n),
            "Mancha rosa, PA 120 80, FC 98, T 36,5"
        );
        assert_eq!(mascara("Pressão 120 80 130 85 140 90", &n), "Pressão 120 80 130 85 140 90");
        assert_eq!(
            mascara("Losartana 50 mg, 12/12 h, 30 comprimidos", &n),
            "Losartana 50 mg, 12/12 h, 30 comprimidos"
        );
        assert_eq!(mascara("Água, sol e maçã", &n), "Água, sol e maçã");
    }
}
