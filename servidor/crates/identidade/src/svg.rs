//! Limpa a logo em SVG. O desenho vem de fora e aparece para todo mundo, então nada passa por padrão: o texto é
//! lido peça por peça e escrito de novo só com o que está nas listas abaixo. Script, estilo com endereço,
//! imagem de fora, `foreignObject`, animação e link não têm como sobreviver, porque ninguém os escreve.

use std::{collections::BTreeSet, fmt::Write as _};

use nucleo::{Erro, Resposta};

/// O que entra, antes de limpar. Programa de desenho costuma mandar muita coisa que sai.
pub const ENTRA: usize = 200 * 1024;
const FUNDO: usize = 32;
const PECAS: usize = 3000;

const ELEMENTOS: &[&str] = &[
    "svg",
    "g",
    "defs",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "linearGradient",
    "radialGradient",
    "stop",
    "clipPath",
];
/// Os que põem tinta na tela. Sem nenhum, a logo sairia em branco.
const DESENHAM: &[&str] = &["path", "rect", "circle", "ellipse", "line", "polyline", "polygon"];

const ATRIBUTOS: &[&str] = &[
    "viewBox",
    "width",
    "height",
    "preserveAspectRatio",
    "d",
    "x",
    "y",
    "x1",
    "y1",
    "x2",
    "y2",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "fx",
    "fy",
    "points",
    "transform",
    "gradientTransform",
    "gradientUnits",
    "spreadMethod",
    "clipPathUnits",
    "offset",
    "id",
];
/// Valem como atributo e dentro de `style`.
const DE_PINTURA: &[&str] = &[
    "fill",
    "fill-opacity",
    "fill-rule",
    "clip-rule",
    "clip-path",
    "stroke",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-opacity",
    "opacity",
    "stop-color",
    "stop-opacity",
    "display",
    "visibility",
];

pub struct Limpo {
    pub svg: String,
    /// O que foi tirado, para a pessoa entender se a logo saiu diferente.
    pub tirado: Vec<String>,
}

fn torto() -> Erro {
    Erro::invalido("logo_invalida", "Este arquivo de logo não abre. Salve de novo como SVG simples.")
}

/// Só letras, números e a pontuação de cor, número e transformação. `url` só para uma peça do próprio desenho.
fn valor_serve(v: &str) -> bool {
    let limpo = |s: &str| {
        s.bytes().all(|b| b.is_ascii_alphanumeric() || b" \t\r\n.,-+%#()_".contains(&b))
            && !s.to_ascii_lowercase().contains("url")
    };
    let v = v.trim();
    match v.strip_prefix("url(#").and_then(|r| r.strip_suffix(')')) {
        Some(id) => nome_serve(id),
        None => limpo(v),
    }
}
fn nome_serve(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

struct Leitor<'a> {
    resto: &'a str,
}

impl<'a> Leitor<'a> {
    fn come(&mut self, p: &str) -> bool {
        self.resto.strip_prefix(p).map(|r| self.resto = r).is_some()
    }
    fn ate(&mut self, p: &str) -> Resposta<&'a str> {
        let (antes, depois) = self.resto.split_once(p).ok_or_else(torto)?;
        self.resto = depois;
        Ok(antes)
    }
    fn espaco(&mut self) -> bool {
        let r = self.resto.trim_start_matches([' ', '\t', '\r', '\n']);
        let andou = r.len() != self.resto.len();
        self.resto = r;
        andou
    }
    fn nome(&mut self) -> Resposta<&'a str> {
        let fim = self
            .resto
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.')))
            .unwrap_or(self.resto.len());
        let (n, r) = self.resto.split_at(fim);
        self.resto = r;
        if n.is_empty() { Err(torto()) } else { Ok(n) }
    }
    /// Pares nome e valor até fechar a marca. Diz se ela fecha em si mesma.
    fn atributos(&mut self) -> Resposta<(Vec<(&'a str, &'a str)>, bool)> {
        let mut l = vec![];
        loop {
            let andou = self.espaco();
            if self.come("/>") {
                return Ok((l, true));
            }
            if self.come(">") {
                return Ok((l, false));
            }
            if !andou || l.len() > 100 {
                return Err(torto());
            }
            let n = self.nome()?;
            self.espaco();
            if !self.come("=") {
                return Err(torto());
            }
            self.espaco();
            let aspas = if self.come("\"") {
                "\""
            } else if self.come("'") {
                "'"
            } else {
                return Err(torto());
            };
            let v = self.ate(aspas)?;
            if v.contains('<') || l.iter().any(|(o, _)| *o == n) {
                return Err(torto());
            }
            l.push((n, v));
        }
    }
}

/// `None` quando nada do que veio serve. O valor já sai sem nada que precise de escape.
fn escolhe<'a>(atributos: &[(&'a str, &'a str)], tirado: &mut BTreeSet<String>) -> Vec<(&'a str, &'a str)> {
    let mut l: Vec<(&str, &str)> = vec![];
    let mut poe = |n: &'a str, v: &'a str| {
        l.retain(|(o, _)| *o != n);
        l.push((n, v.trim()));
    };
    for &(n, v) in atributos {
        let serve = if n == "id" { nome_serve(v) } else { valor_serve(v) };
        if serve && (ATRIBUTOS.contains(&n) || DE_PINTURA.contains(&n)) {
            poe(n, v);
        } else if !matches!(n, "style" | "version" | "class") && !n.starts_with("xml") && !n.contains(':') {
            tirado.insert(n.to_owned());
        }
    }
    // Em `style` a ordem do desenho manda: o que está nele vale mais que o atributo solto.
    for (_, v) in atributos.iter().filter(|(n, _)| *n == "style") {
        for (n, v) in v.split(';').filter_map(|d| d.split_once(':')) {
            if DE_PINTURA.contains(&n.trim()) && valor_serve(v) {
                poe(n.trim(), v);
            } else if v.to_ascii_lowercase().contains("url") {
                tirado.insert("style".into());
            }
        }
    }
    l
}

/// # Errors
/// `logo_invalida` quando não é um SVG inteiro, é grande demais ou não sobra desenho.
pub fn limpa(texto: &str) -> Resposta<Limpo> {
    if texto.len() > ENTRA {
        return Err(Erro::invalido("logo_grande", "Esta logo é grande demais. Simplifique o desenho."));
    }
    let mut l = Leitor { resto: texto.trim_start_matches('\u{feff}') };
    let (mut sai, mut tirado) = (String::with_capacity(texto.len()), BTreeSet::new());
    // Nome e se está sendo escrito. Dentro de uma peça tirada, nada se escreve.
    let mut abertos: Vec<(&str, bool)> = vec![];
    let (mut pecas, mut desenhos, mut comecou) = (0, 0, false);
    loop {
        let solto = l.resto.split_once('<').map_or(l.resto, |(a, _)| a);
        l.resto = &l.resto[solto.len()..];
        if abertos.is_empty() && !solto.trim().is_empty() {
            return Err(torto());
        }
        if l.resto.is_empty() {
            break;
        }
        if l.come("<!--") {
            l.ate("-->")?;
        } else if l.come("<![CDATA[") {
            l.ate("]]>")?;
        } else if l.come("<?") {
            l.ate("?>")?;
        } else if l.come("<!DOCTYPE") {
            // Declaração com peças dentro serve para trocar texto depois da conferência: não entra.
            if comecou || l.ate(">")?.contains('[') {
                return Err(torto());
            }
        } else if l.come("</") {
            let n = l.nome()?;
            l.espaco();
            let (aberto, escreve) = abertos.pop().ok_or_else(torto)?;
            if aberto != n || !l.come(">") {
                return Err(torto());
            }
            if escreve {
                let _ = write!(sai, "</{n}>");
            }
        } else if l.come("<") {
            let n = l.nome()?;
            let (atributos, fecha) = l.atributos()?;
            pecas += 1;
            // Um desenho só, e ele é o svg. Depois de fechar, não vem mais nada.
            if pecas > PECAS || abertos.len() >= FUNDO || (abertos.is_empty() && (comecou || n != "svg")) {
                return Err(torto());
            }
            let dentro = abertos.last().is_none_or(|(_, escreve)| *escreve);
            let escreve = dentro && ELEMENTOS.contains(&n) && (n != "svg" || !comecou);
            if escreve {
                let mut a = escolhe(&atributos, &mut tirado);
                let _ = write!(sai, "<{n}");
                if !comecou {
                    sai.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
                    exige_tamanho(&mut a, &mut sai)?;
                }
                for (k, v) in a {
                    let _ = write!(sai, " {k}=\"{v}\"");
                }
                sai.push_str(if fecha { "/>" } else { ">" });
                desenhos += usize::from(DESENHAM.contains(&n));
            } else if dentro && !n.contains(':') && !matches!(n, "title" | "desc" | "metadata") {
                tirado.insert(n.chars().take(40).collect());
            }
            comecou = true;
            if !fecha {
                abertos.push((n, escreve));
            }
        } else {
            return Err(torto());
        }
    }
    if !abertos.is_empty() || desenhos == 0 {
        return Err(torto());
    }
    Ok(Limpo { svg: sai, tirado: tirado.into_iter().take(20).collect() })
}

/// Sem `viewBox` a logo não encolhe: corta. Se veio só a largura e a altura, ele sai delas.
fn exige_tamanho(a: &mut Vec<(&str, &str)>, sai: &mut String) -> Resposta<()> {
    if a.iter().any(|(n, _)| *n == "viewBox") {
        // Quem diz o tamanho é a tela.
        a.retain(|(n, _)| !matches!(*n, "width" | "height"));
        return Ok(());
    }
    let mede = |k: &str| {
        a.iter()
            .find(|(n, _)| *n == k)
            .and_then(|(_, v)| v.trim_end_matches("px").parse::<f32>().ok())
            .filter(|n| n.is_finite() && *n > 0.0)
    };
    let (Some(w), Some(h)) = (mede("width"), mede("height")) else { return Err(torto()) };
    let _ = write!(sai, " viewBox=\"0 0 {w} {h}\"");
    a.retain(|(n, _)| !matches!(*n, "width" | "height"));
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    const BOM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><circle cx="20" cy="20" r="20" fill="#0F6478"/></svg>"##;

    fn dentro(s: &str) -> Limpo {
        limpa(&format!(r#"<svg viewBox="0 0 9 9">{s}<path d="M0 0h9"/></svg>"#)).unwrap()
    }

    #[test]
    fn desenho_simples_passa_igual_e_limpar_de_novo_nao_muda() {
        assert_eq!(limpa(BOM).unwrap().svg, BOM);
        let sujo = r##"<?xml version="1.0"?><!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/x.dtd">
          <!-- feito em algum lugar --><svg width="40px" height="20" xmlns:i="http://x"><metadata>oi <b/></metadata>
          <defs><linearGradient id="a"><stop offset="0" style="stop-color:#fff"/></linearGradient></defs>
          <g style="fill:url(#a);font-family:x" i:nome="Camada 1"><path d='M0 0
             L3 3'/></g></svg>"##;
        let um = limpa(sujo).unwrap();
        assert!(
            um.svg.contains(r#"viewBox="0 0 40 20""#) && um.svg.contains(r#"fill="url(#a)""#),
            "{}",
            um.svg
        );
        assert!(um.svg.contains(r##"stop-color="#fff""##) && um.tirado.is_empty(), "{:?}", um.tirado);
        assert_eq!(limpa(&um.svg).unwrap().svg, um.svg);
    }

    #[test]
    fn ataque_nao_sobrevive() {
        let ruins = [
            "<script>alert(1)</script>",
            "<script><![CDATA[ if (a < b) alert(1) ]]></script>",
            r#"<script href="https://mal.exemplo/x.js"/>"#,
            "<foreignObject><div onclick='x()'>oi</div></foreignObject>",
            r#"<image href="https://mal.exemplo/x.png"/>"#,
            r##"<use xlink:href="https://mal.exemplo/x.svg#a"/>"##,
            r##"<use href="#a"/>"##,
            r#"<a href="javascript:alert(1)"><path d="M0 0"/></a>"#,
            "<style>@import url(https://mal.exemplo/x.css); path{fill:url(https://mal.exemplo)}</style>",
            r#"<animate attributeName="href" values="javascript:alert(1)"/>"#,
            r##"<set attributeName="onload" to="alert(1)"/>"##,
            r#"<g onload="alert(1)" onclick='alert(1)'/>"#,
            r#"<g style="fill:url(https://mal.exemplo/a)"/>"#,
            r#"<g style="background:URL('javascript:alert(1)')"/>"#,
            r#"<g fill="url(//mal.exemplo/a#b)"/>"#,
            r#"<g fill="url( #a) , url(https://mal.exemplo)"/>"#,
            r#"<g fill="&#117;rl(https://mal.exemplo)"/>"#,
            r#"<g fill="u\72l(https://mal.exemplo)"/>"#,
            r#"<g filter="url(https://mal.exemplo#a)"/>"#,
            r#"<svg onload="alert(1)"><script>alert(1)</script></svg>"#,
            r#"<svg:script xmlns:svg="http://www.w3.org/2000/svg">alert(1)</svg:script>"#,
            r#"<SCRIPT>alert(1)</SCRIPT>"#,
            "<text>alert(1)</text>",
            "<iframe src='https://mal.exemplo'/>",
        ];
        for r in ruins {
            let s = dentro(r).svg.to_lowercase();
            for proibido in [
                "script",
                "alert",
                "mal.exemplo",
                "http://x",
                "onload",
                "onclick",
                "href",
                "style",
                "import",
                "foreign",
                "image",
                "&",
                "text",
            ] {
                assert!(!s.contains(proibido), "{r} deixou {proibido}: {s}");
            }
        }
        assert_eq!(dentro("<script>alert(1)</script><g onload='x'/>").tirado, ["onload", "script"]);
    }

    #[test]
    fn arquivo_torto_e_recusado() {
        let funda =
            format!("<svg viewBox='0 0 1 1'>{}<path d='M0 0'/>{}</svg>", "<g>".repeat(60), "</g>".repeat(60));
        let muita = format!("<svg viewBox='0 0 1 1'>{}</svg>", "<path d='M0 0'/>".repeat(PECAS + 1));
        let ruins = [
            "",
            "oi",
            "<html><body/></html>",
            "<svg viewBox='0 0 1 1'>",
            "<svg viewBox='0 0 1 1'></svg>",
            "<svg viewBox='0 0 1 1'><path d='M0 0'></svg>",
            "<svg><path d='M0 0'/></svg>",
            "<svg viewBox='0 0 1 1'><path d=M0/></svg>",
            "<svg viewBox='0 0 1 1'><path d='M0 0'/></svg><script>alert(1)</script>",
            "<svg viewBox='0 0 1 1'><path d='M0 0'/></svg>texto",
            "<!DOCTYPE svg [<!ENTITY a \"<script>alert(1)</script>\">]><svg viewBox='0 0 1 1'>&a;<path d='M0 0'/></svg>",
            "<svg viewBox='0 0 1 1'><path d='M0 0' d='M1 1'/></svg>",
            "<svg viewBox='0 0 1 1'><path d='<script>'/></svg>",
            &funda,
            &muita,
        ];
        for r in ruins {
            assert!(limpa(r).is_err(), "{}", r.chars().take(80).collect::<String>());
        }
        assert!(limpa(&" ".repeat(ENTRA + 1)).is_err());
    }

    /// Corta e troca pedaços de um arquivo de ataque: nada pode derrubar a leitura nem sair com script.
    #[test]
    fn pedaco_qualquer_nao_derruba() {
        let base = r##"<svg viewBox="0 0 9 9"><script>alert(1)</script><g onload="x" fill="url(#a)"><path d="M0 0é"/></g></svg>"##;
        let trocas = ["<", ">", "\"", "'", "/", "&", "é", "<script>", "]]>", "<!--"];
        for (i, _) in base.char_indices() {
            let _ = limpa(&base[i..]);
            let _ = limpa(&base[..i]);
            for t in trocas {
                if let Ok(l) = limpa(&format!("{}{t}{}", &base[..i], &base[i..])) {
                    assert!(!l.svg.contains("script") && !l.svg.contains("onload"), "{}", l.svg);
                }
            }
        }
    }
}
