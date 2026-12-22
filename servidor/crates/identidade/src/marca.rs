//! A cara da clínica: aparece na tela de todo mundo e nos documentos. Por isso a cor precisa dar para ler e a
//! logo só entra limpa.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, auditoria, erro::Corpo, eventos::publica, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;

use crate::svg;

/// Do jeito que vai no endereço de dados. A logo viaja em toda tela que abre.
const LOGO_MAX: usize = 48 * 1024;
const CONTRASTE: f64 = 4.5;
const COMECO_SVG: &str = "data:image/svg+xml,";
/// Base64 dos bytes que abrem todo PNG.
const COMECO_PNG: &str = "data:image/png;base64,iVBORw0KGgo";

#[derive(Serialize, FromRow)]
pub struct Marca {
    nome: String,
    subtitulo: Option<String>,
    cor: String,
    suave: String,
    logo: Option<String>,
    selo: bool,
    endereco: Option<String>,
    cnpj: Option<String>,
    cnes: Option<String>,
    versao: i32,
    /// O que a limpeza tirou da logo que acabou de chegar.
    #[sqlx(skip)]
    tirado: Vec<String>,
}

const COLUNAS: &str = "nome, subtitulo, cor, suave, logo, selo, endereco, cnpj, cnes, versao";

pub async fn le(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Marca>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let mut tx = app.tx(&s).await?;
    // Texto fixo, montado só com a lista de colunas acima.
    let sql = format!("select {COLUNAS} from clinicas where id = $1");
    let m = sqlx::query_as(sqlx::AssertSqlSafe(sql)).bind(s.clinica.id).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(m))
}

#[derive(Deserialize)]
pub struct Nova {
    versao: i32,
    nome: String,
    subtitulo: Option<String>,
    cor: String,
    suave: String,
    /// Texto do SVG, ou um endereço de dados de SVG ou PNG. Nulo tira a logo.
    logo: Option<String>,
    selo: bool,
    endereco: Option<String>,
    cnpj: Option<String>,
    cnes: Option<String>,
}

pub async fn grava(State(app): State<App>, Quem(s): Quem, Corpo(n): Corpo<Nova>) -> Resposta<Json<Marca>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let nome = opcional(Some(n.nome), 80, "O nome")?
        .filter(|n| n.chars().count() >= 2)
        .ok_or_else(|| Erro::invalido("nome_invalido", "Escreva o nome da clínica."))?;
    let (cor, suave) = (cor_limpa(&n.cor)?, cor_limpa(&n.suave)?);
    confere_contraste(&cor, &suave)?;
    let (logo, tirado) = match n.logo.filter(|l| !l.trim().is_empty()) {
        Some(l) => logo_limpa(&l).map(|(l, t)| (Some(l), t))?,
        None => (None, vec![]),
    };
    let subtitulo = opcional(n.subtitulo, 80, "O subtítulo")?;
    let endereco = opcional(n.endereco, 200, "O endereço")?;
    let cnpj = so_letras(n.cnpj);
    if cnpj.as_deref().is_some_and(|c| !cnpj_certo(c)) {
        return Err(Erro::invalido("cnpj_invalido", "Este CNPJ não confere."));
    }
    let cnes = so_letras(n.cnes);
    if cnes.as_deref().is_some_and(|c| c.len() != 7 || !c.bytes().all(|b| b.is_ascii_digit())) {
        return Err(Erro::invalido("cnes_invalido", "O CNES tem 7 números."));
    }

    let mut tx = app.tx(&s).await?;
    // Texto fixo, montado só com a lista de colunas acima.
    let sql = format!(
        "update clinicas set nome = $3, subtitulo = $4, cor = $5, suave = $6, logo = $7, selo = $8, endereco = $9, \
           cnpj = $10, cnes = $11, versao = versao + 1 where id = $1 and versao = $2 returning {COLUNAS}"
    );
    let mut m: Marca = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(s.clinica.id)
        .bind(n.versao)
        .bind(nome)
        .bind(subtitulo)
        .bind(cor)
        .bind(suave)
        .bind(logo)
        .bind(n.selo)
        .bind(endereco)
        .bind(cnpj)
        .bind(cnes)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::VersaoAntiga)?;
    // O desenho inteiro não cabe no histórico: vai o tamanho dele.
    let detalhe = json!({ "nome": m.nome, "cor": m.cor, "suave": m.suave, "selo": m.selo, "cnpj": m.cnpj,
        "logo": m.logo.as_ref().map(String::len) });
    auditoria::registra(&mut tx, &s, "mudou_marca", "clinica", Some(s.clinica.id), Some(detalhe)).await?;
    publica(&mut tx, s.clinica.id, "cache", s.clinica.id, m.versao).await?;
    tx.commit().await?;
    app.esquece(s.clinica.id).await;
    m.tirado = tirado;
    Ok(Json(m))
}

fn opcional(t: Option<String>, maximo: usize, campo: &str) -> Resposta<Option<String>> {
    let t = t.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
    if t.as_ref().is_some_and(|t| t.chars().count() > maximo) {
        return Err(Erro::invalido("texto_longo", format!("{campo} tem até {maximo} letras.")));
    }
    Ok(t)
}

/// Sem ponto, barra nem espaço, em maiúscula.
fn so_letras(t: Option<String>) -> Option<String> {
    let t: String = t?.chars().filter(|c| !matches!(c, '.' | '/' | '-' | ' ')).collect();
    (!t.is_empty()).then(|| t.to_ascii_uppercase())
}

/// Os dois números do fim, pela conta da Receita. Desde 2026 os doze primeiros podem ter letra.
fn cnpj_certo(c: &str) -> bool {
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

fn cor_limpa(c: &str) -> Resposta<String> {
    let c = c.trim();
    if c.len() == 7 && c.starts_with('#') && c.bytes().skip(1).all(|b| b.is_ascii_hexdigit()) {
        Ok(c.to_ascii_uppercase())
    } else {
        Err(Erro::invalido("cor_invalida", "Escolha uma cor, como #0F6478."))
    }
}

/// Luz relativa da WCAG.
fn luz(cor: &str) -> f64 {
    let canal = |i: usize| {
        let c = cor.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0);
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * canal(1) + 0.7152 * canal(3) + 0.0722 * canal(5)
}

fn contraste(a: &str, b: &str) -> f64 {
    let (a, b) = (luz(a), luz(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// A cor escreve sobre o branco e sobre a suave. As duas precisam dar para ler.
fn confere_contraste(cor: &str, suave: &str) -> Resposta<()> {
    for (fundo, nome) in [("#FFFFFF", "o branco"), (suave, "a cor suave")] {
        let c = contraste(cor, fundo);
        if c < CONTRASTE {
            // Corta em vez de arredondar: 4,49 não pode aparecer como 4,5.
            let c = format!("{:.1}", (c * 10.0).floor() / 10.0).replace('.', ",");
            return Err(Erro::invalido(
                "contraste_baixo",
                format!(
                    "Esta cor fica difícil de ler sobre {nome}: {c} para 1. Escolha uma com pelo menos 4,5 para 1."
                ),
            ));
        }
    }
    Ok(())
}

fn logo_limpa(l: &str) -> Resposta<(String, Vec<String>)> {
    let l = l.trim();
    let grande =
        || Erro::invalido("logo_grande", "Esta logo é grande demais. Use até 48 KB, de preferência em SVG.");
    if let Some(dados) = l.strip_prefix("data:image/png;base64,") {
        // O navegador só desenha: PNG não roda nada. Basta ser mesmo um PNG e caber.
        let serve = l.starts_with(COMECO_PNG)
            && l.len() % 4 == "data:image/png;base64,".len() % 4
            && dados
                .trim_end_matches('=')
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'));
        if l.len() > LOGO_MAX {
            return Err(grande());
        }
        return if serve { Ok((l.to_owned(), vec![])) } else { Err(formato()) };
    }
    let aberto = l.strip_prefix(COMECO_SVG).map(desfaz_porcento).transpose()?;
    if aberto.is_none() && l.starts_with("data:") {
        return Err(formato());
    }
    let limpo = svg::limpa(aberto.as_deref().unwrap_or(l))?;
    let dados = format!("{COMECO_SVG}{}", poe_porcento(&limpo.svg));
    if dados.len() > LOGO_MAX { Err(grande()) } else { Ok((dados, limpo.tirado)) }
}

fn formato() -> Erro {
    Erro::invalido("logo_invalida", "Use uma logo em SVG ou PNG.")
}

fn desfaz_porcento(t: &str) -> Resposta<String> {
    let mut sai = Vec::with_capacity(t.len());
    let mut b = t.bytes();
    while let Some(c) = b.next() {
        if c == b'%' {
            let par = [b.next().unwrap_or(0), b.next().unwrap_or(0)];
            let n = std::str::from_utf8(&par).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
            sai.push(n.ok_or_else(formato)?);
        } else {
            sai.push(c);
        }
    }
    String::from_utf8(sai).map_err(|_| formato())
}

/// Só o que quebraria o endereço dentro de `src="…"` ou de `url("…")`.
fn poe_porcento(t: &str) -> String {
    let mut sai = String::with_capacity(t.len() + t.len() / 4);
    for c in t.chars() {
        match c {
            '\n' | '\r' | '\t' => sai.push_str("%20"),
            '%' | '#' | '"' | '<' | '>' | '\'' | '(' | ')' | ' ' => {
                use std::fmt::Write as _;
                let _ = write!(sai, "%{:02X}", c as u32);
            }
            c => sai.push(c),
        }
    }
    sai
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn contraste_de_verdade() {
        assert!((contraste("#000000", "#FFFFFF") - 21.0).abs() < 0.01);
        assert!((contraste("#777777", "#FFFFFF") - 4.48).abs() < 0.01);
        assert!(confere_contraste("#0F6478", "#E7F1F3").is_ok());
        assert!(confere_contraste("#566218", "#F0F2E4").is_ok());
        assert!(confere_contraste("#777777", "#FFFFFF").is_err(), "4,48 não chega");
        assert!(confere_contraste("#F9B52B", "#FFFFFF").is_err());
        // Passa no branco e falha na suave.
        assert!(confere_contraste("#0F6478", "#7FB0BD").is_err());
    }

    #[test]
    fn cnpj_com_numero_e_com_letra() {
        assert!(cnpj_certo("11222333000181"));
        assert!(cnpj_certo("12ABC34501DE35"), "exemplo da própria Receita");
        assert!(!cnpj_certo("11222333000182") && !cnpj_certo("00000000000000") && !cnpj_certo("1122"));
        assert_eq!(so_letras(Some("11.222.333/0001-81".into())).as_deref(), Some("11222333000181"));
    }

    #[test]
    fn logo_vai_e_volta() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><path d="M0 0h4" fill="#0F6478"/></svg>"##;
        let (um, _) = logo_limpa(svg).unwrap();
        assert!(um.starts_with(COMECO_SVG) && !um.contains(['"', '<', '#', ' ']));
        assert_eq!(logo_limpa(&um).unwrap().0, um, "guardar de novo não muda");
        assert_eq!(desfaz_porcento(&um[COMECO_SVG.len()..]).unwrap(), svg);
        for ruim in [
            "data:text/html,<script>alert(1)</script>",
            "data:image/svg+xml;base64,PHN2Zz4=",
            "data:image/svg+xml,%3Csvg%",
            "data:image/png;base64,PHN2Zz4=",
            "data:image/png;base64,iVBORw0KGgo\" onerror=\"alert(1)",
            "https://mal.exemplo/logo.svg",
            "javascript:alert(1)",
        ] {
            assert!(logo_limpa(ruim).is_err(), "{ruim}");
        }
        assert!(logo_limpa("data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAA").is_ok());
        let grande = format!("{COMECO_PNG}{}", "A".repeat(LOGO_MAX));
        assert!(logo_limpa(&grande).is_err());
    }
}
