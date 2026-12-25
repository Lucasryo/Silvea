//! Confere por regra o que a IA devolveu, antes de a pessoa ver. Número que ninguém disse, "não" que sumiu e
//! palavra que não estava na conversa vêm marcados, e o que está marcado não entra sozinho.

use serde::Serialize;

use crate::fora::limpa;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "tipo", content = "o_que", rename_all = "snake_case")]
pub enum Alerta {
    /// Não aponta para nenhuma frase.
    SemFonte,
    /// Está no rascunho e não nas frases de onde ele diz que veio.
    Numero(String),
    /// Só um dos dois lados nega.
    Negacao,
    /// Palavra de peso que ninguém disse.
    Palavra(String),
}

const NEGA: [&str; 9] = ["nao", "nega", "negou", "sem", "nunca", "nenhum", "nenhuma", "nem", "ausencia"];

/// Palavras do jeito de escrever prontuário. Ninguém diz isso na consulta, e não mudam o sentido.
const DO_OFICIO: [&str; 58] = [
    "paciente",
    "pessoa",
    "relata",
    "refere",
    "relato",
    "queixa",
    "apresenta",
    "apresentou",
    "exame",
    "conduta",
    "orientacao",
    "orientacoes",
    "orientado",
    "orientada",
    "orientar",
    "manter",
    "mantem",
    "mantido",
    "mantida",
    "solicitar",
    "solicitado",
    "solicitada",
    "solicito",
    "prescrito",
    "prescrita",
    "prescrevo",
    "retorno",
    "retornar",
    "episodio",
    "episodios",
    "quadro",
    "durante",
    "desde",
    "sobre",
    "apos",
    "antes",
    "quando",
    "ainda",
    "tambem",
    "entre",
    "conforme",
    "segundo",
    "consulta",
    "atual",
    "atualmente",
    "periodo",
    "intensidade",
    "melhora",
    "piora",
    "previa",
    "previo",
    "realizar",
    "iniciar",
    "suspender",
    "avaliar",
    "reavaliar",
    "acompanhamento",
    "necessidade",
];

/// Cada palavra sem acento, para comparar, e do jeito que foi escrita, para mostrar.
fn palavras(t: &str) -> Vec<(String, &str)> {
    t.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(|p| (limpa(p), p)).collect()
}

/// Fins que só verbo tem, e os que ele divide com outras palavras.
const DE_VERBO: [&str; 18] = [
    "ei", "ou", "ar", "ava", "ando", "am", "amos", "er", "eu", "ia", "endo", "emos", "em", "ir", "iu",
    "indo", "imos", "iam",
];
const DE_TODOS: [&str; 8] = ["o", "a", "e", "i", "ado", "ada", "ido", "ida"];

/// "Caminhada" e "caminhar", "subo" e "subir": o mesmo começo, com o fim diferente.
fn parentes(a: &str, b: &str) -> bool {
    let menor = a.chars().count().min(b.chars().count());
    let igual = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    if a == b || menor >= 4 && igual >= 5.min(menor - 1) {
        return true;
    }
    // "Tomei" e "tomou": verbo curto, só o tempo mudou. "Perna" e "perda" não são.
    let fim = |p: &str| p.chars().skip(igual).collect::<String>();
    let (x, y) = (fim(a), fim(b));
    let verbo = |f: &str| DE_VERBO.contains(&f);
    let serve = |f: &str| verbo(f) || DE_TODOS.contains(&f);
    igual >= 3 && serve(&x) && serve(&y) && (verbo(&x) || verbo(&y))
}

pub fn valor(p: &str) -> Option<(u32, u8)> {
    // O segundo número é a ordem: unidade, dezena, centena, mil.
    Some(match p {
        "um" | "uma" => (1, 0),
        "dois" | "duas" => (2, 0),
        "tres" => (3, 0),
        "quatro" => (4, 0),
        "cinco" => (5, 0),
        "seis" | "meia" => (6, 0),
        "sete" => (7, 0),
        "oito" => (8, 0),
        "nove" => (9, 0),
        "dez" => (10, 0),
        "onze" => (11, 0),
        "doze" => (12, 0),
        "treze" => (13, 0),
        "catorze" | "quatorze" => (14, 0),
        "quinze" => (15, 0),
        "dezesseis" => (16, 0),
        "dezessete" => (17, 0),
        "dezoito" => (18, 0),
        "dezenove" => (19, 0),
        "vinte" => (20, 1),
        "trinta" => (30, 1),
        "quarenta" => (40, 1),
        "cinquenta" => (50, 1),
        "sessenta" => (60, 1),
        "setenta" => (70, 1),
        "oitenta" => (80, 1),
        "noventa" => (90, 1),
        "cem" | "cento" => (100, 2),
        "duzentos" | "duzentas" => (200, 2),
        "trezentos" | "trezentas" => (300, 2),
        "quatrocentos" | "quatrocentas" => (400, 2),
        "quinhentos" | "quinhentas" => (500, 2),
        "seiscentos" | "seiscentas" => (600, 2),
        "setecentos" | "setecentas" => (700, 2),
        "oitocentos" | "oitocentas" => (800, 2),
        "novecentos" | "novecentas" => (900, 2),
        "mil" => (1000, 3),
        _ => return None,
    })
}

/// Os números de um texto, em algarismo ou por extenso: "quinhentos", "cento e vinte", "36,5" e "500".
pub fn numeros(t: &str) -> Vec<String> {
    let mut v = vec![];
    // Algarismos, com vírgula de decimal. Zero à direita não muda o número.
    let t = limpa(t);
    let mut n = String::new();
    let mut anterior = ' ';
    for c in t.chars().chain([' ']) {
        if c.is_ascii_digit() {
            if anterior == ',' && !n.is_empty() {
                n.push(',');
            }
            n.push(c);
        } else if !(c == ',' && anterior.is_ascii_digit()) {
            // Ponto de milhar: "1.500" é 1500.
            if !(c == '.' && anterior.is_ascii_digit()) && !n.is_empty() {
                v.push(std::mem::take(&mut n));
            }
        }
        if c == ' ' || !matches!(c, ',' | '.') && !c.is_ascii_digit() {
            n.clear();
        }
        anterior = c;
    }
    // Por extenso: soma enquanto a ordem desce e tem "e" no meio, ou depois de mil. "Quinhentos, duas" são dois.
    let (mut soma, mut ordem, mut liga) = (0u32, 9u8, false);
    for p in t.split_inclusive(|c: char| !c.is_alphanumeric()).chain([""]) {
        let p = p.trim_end_matches(' ');
        let (p, para) = match p.strip_suffix(|c: char| !c.is_alphanumeric()) {
            Some(resto) => (resto, true),
            None => (p, false),
        };
        if p.is_empty() && !para && soma == 0 {
            continue;
        }
        let ligado = std::mem::replace(&mut liga, p == "e");
        match valor(p) {
            Some((1000, _)) if ordem != 3 => (soma, ordem) = (soma.max(1) * 1000, 3),
            Some((x, o)) if soma == 0 || o < ordem && (ligado || ordem == 3) => (soma, ordem) = (soma + x, o),
            Some((x, o)) => {
                v.push(soma.to_string());
                (soma, ordem) = (x, o);
            }
            None if p == "e" => {}
            None => {
                if soma > 0 {
                    v.push(soma.to_string());
                }
                (soma, ordem) = (0, 9);
            }
        }
        if para && soma > 0 {
            v.push(soma.to_string());
            (soma, ordem) = (0, 9);
        }
    }
    v
}

/// `fontes` são as frases de onde o item diz que veio.
pub fn confere(item: &str, fontes: &[&str]) -> Vec<Alerta> {
    if fontes.is_empty() {
        return vec![Alerta::SemFonte];
    }
    let mut v = vec![];
    let junto = fontes.join("\n");
    let ditos = numeros(&junto);
    // "Um" e "uma" são artigo quase sempre: de um a nada não há o que conferir.
    for n in numeros(item) {
        if n != "1" && !ditos.contains(&n) && !v.contains(&Alerta::Numero(n.clone())) {
            v.push(Alerta::Numero(n));
        }
    }
    let (no_item, na_fala) = (palavras(item), palavras(&junto));
    let nega = |l: &[(String, &str)]| l.iter().any(|(p, _)| NEGA.contains(&p.as_str()));
    if nega(&no_item) != nega(&na_fala) {
        v.push(Alerta::Negacao);
    }
    for (p, escrita) in &no_item {
        let pesa = p.chars().count() >= 5
            && !p.starts_with(|c: char| c.is_ascii_digit())
            && valor(p).is_none()
            && !NEGA.contains(&p.as_str())
            && !DO_OFICIO.contains(&p.as_str());
        let alerta = Alerta::Palavra(escrita.to_lowercase());
        if pesa && !na_fala.iter().any(|(f, _)| parentes(f, p)) && !v.contains(&alerta) {
            v.push(alerta);
        }
    }
    v
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn numero_por_extenso_e_em_algarismo_sao_o_mesmo() {
        assert_eq!(numeros("tomei quinhentos miligramas"), ["500"]);
        assert_eq!(numeros("cento e vinte por oitenta"), ["120", "80"]);
        assert_eq!(numeros("mil e quinhentos passos"), ["1500"]);
        assert_eq!(numeros("36,5 graus, 1.500 ml e 12/8."), ["36,5", "1500", "12", "8"]);
        assert_eq!(numeros("losartana 50 mg"), ["50"]);
        assert_eq!(numeros("trinta quarenta"), ["30", "40"]);
        assert_eq!(numeros("dipirona de quinhentos, duas vezes."), ["500", "2"]);
        assert_eq!(numeros("quinhentos duas vezes"), ["500", "2"]);
        assert_eq!(numeros("mil duzentos e trinta e cinco"), ["1235"]);
        assert_eq!(numeros("dois mil. Tomei vinte"), ["2000", "20"]);
    }

    #[test]
    fn copia_fiel_passa_limpa() {
        assert!(
            confere(
                "Dor no joelho direito ao subir escada há 3 semanas.",
                &["Faz três semanas que dói o joelho direito.", "Dói quando eu subo a escada."]
            )
            .is_empty()
        );
        assert!(
            confere("Tomou dipirona, 2 vezes.", &["Tomei dipirona de quinhentos, duas vezes."]).is_empty()
        );
        assert!(confere("Nega febre.", &["Não tive febre não."]).is_empty());
        assert!(
            confere("Manter losartana 50 mg.", &["Pode continuar com a losartana de cinquenta."]).is_empty()
        );
    }

    #[test]
    fn o_que_ninguem_disse_vem_marcado() {
        assert_eq!(
            confere("Losartana 100 mg.", &["A losartana de cinquenta."]),
            [Alerta::Numero("100".into())]
        );
        assert_eq!(confere("Teve febre.", &["Não tive febre."]), [Alerta::Negacao]);
        assert_eq!(
            confere("Gonartrose no joelho.", &["Dói o joelho."]),
            [Alerta::Palavra("gonartrose".into())]
        );
        assert_eq!(
            confere("Sente aflição.", &["Eu sinto algo."])[..],
            [Alerta::Palavra("sente".into()), Alerta::Palavra("aflição".into())]
        );
        assert_eq!(confere("Repouso.", &[]), [Alerta::SemFonte]);
        assert_eq!(confere("Dor na perna.", &["Teve uma perda, dor."]), [Alerta::Palavra("perna".into())]);
    }
}
