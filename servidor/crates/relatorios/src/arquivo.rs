//! O mesmo relatório em planilha e em CSV.

use nucleo::{Erro, Resposta};
use rust_xlsxwriter::{Format, FormatAlign, FormatBorder, Workbook, XlsxError};
use serde_json::Value;

use crate::forma::{Coluna, Tabela, Tipo};

pub struct Capa {
    pub titulo: String,
    pub clinica: String,
    /// Período, filtro e quando saiu.
    pub linhas: Vec<String>,
    pub definicoes: &'static [&'static str],
}

fn inteiro_e_fracao(n: i64) -> String {
    let sinal = if n < 0 { "-" } else { "" };
    format!("{sinal}{},{:02}", n.unsigned_abs() / 100, n.unsigned_abs() % 100)
}

fn celula(c: &Coluna, v: &Value) -> String {
    match (c.tipo, v) {
        (_, Value::Null) => String::new(),
        (Tipo::Dinheiro | Tipo::Porcento, Value::Number(n)) => inteiro_e_fracao(n.as_i64().unwrap_or(0)),
        (Tipo::Dia, Value::String(s)) => dia_br(s),
        (_, Value::String(s)) => s.clone(),
        (_, outro) => outro.to_string(),
    }
}

fn dia_br(s: &str) -> String {
    let p: Vec<&str> = s.split('-').collect();
    if let [a, m, d] = p[..] { format!("{d}/{m}/{a}") } else { s.into() }
}

/// Texto que começa como fórmula rodaria no computador de quem abre a planilha. Aspas simples desarmam.
fn protege(tipo: Tipo, s: &str) -> String {
    let perigo = tipo == Tipo::Texto && s.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let s = if perigo { format!("'{s}") } else { s.into() };
    if s.contains([';', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

/// Com ponto e vírgula, vírgula decimal e a marca no começo, abre certo no Excel em português.
pub fn csv(t: &Tabela) -> Vec<u8> {
    let mut s = String::from("\u{feff}");
    let nomes: Vec<String> = t.colunas.iter().map(|c| protege(Tipo::Texto, c.nome)).collect();
    s.push_str(&nomes.join(";"));
    s.push_str("\r\n");
    for l in &t.linhas {
        let l: Vec<String> = t.colunas.iter().zip(l).map(|(c, v)| protege(c.tipo, &celula(c, v))).collect();
        s.push_str(&l.join(";"));
        s.push_str("\r\n");
    }
    s.into_bytes()
}

fn erro(e: &XlsxError) -> Erro {
    Erro::Interno(format!("planilha: {e}"))
}

pub fn xlsx(capa: &Capa, t: &Tabela) -> Resposta<Vec<u8>> {
    monta(capa, t).map_err(|e| erro(&e))
}

/// Centavo inteiro até 100 milhões de reais cabe exato na conta da planilha.
#[allow(clippy::cast_precision_loss)]
fn monta(capa: &Capa, t: &Tabela) -> Result<Vec<u8>, XlsxError> {
    let mut livro = Workbook::new();
    let f = livro.add_worksheet();
    f.set_name("Relatório")?;
    let forte = Format::new().set_bold();
    f.write_with_format(0, 0, &capa.titulo, &Format::new().set_bold().set_font_size(15))?;
    f.write(1, 0, &capa.clinica)?;
    let mut y = 2;
    for l in &capa.linhas {
        f.write(y, 0, l)?;
        y += 1;
    }
    y += 1;
    let topo = Format::new().set_bold().set_border_bottom(FormatBorder::Thin).set_align(FormatAlign::Bottom);
    let mascara = |t: Tipo| match t {
        Tipo::Dinheiro => "R$ #,##0.00;[Red]-R$ #,##0.00",
        Tipo::Porcento => "0.0%",
        Tipo::Numero | Tipo::Minutos => "#,##0",
        _ => "@",
    };
    let normal: Vec<Format> =
        t.colunas.iter().map(|c| Format::new().set_num_format(mascara(c.tipo))).collect();
    let mut larguras: Vec<usize> = t.colunas.iter().map(|c| c.nome.chars().count()).collect();
    let cabecalho = y;
    for (x, c) in (0u16..).zip(t.colunas.iter()) {
        f.write_with_format(y, x, c.nome, &topo)?;
    }
    f.set_freeze_panes(y + 1, 0)?;
    y += 1;
    let total = t.total.iter().map(|l| (l, true));
    for (l, e_total) in t.linhas.iter().map(|l| (l, false)).chain(total) {
        for (i, (c, v)) in t.colunas.iter().zip(l).enumerate() {
            let x = u16::try_from(i).unwrap_or(u16::MAX);
            let de_total;
            let modo = if e_total {
                de_total = normal[i].clone().set_bold().set_border_top(FormatBorder::Thin);
                &de_total
            } else {
                &normal[i]
            };
            match (c.tipo, v) {
                (_, Value::Null) => {
                    f.write_blank(y, x, modo)?;
                }
                (tipo, Value::Number(n)) => {
                    let n = n.as_i64().unwrap_or(0) as f64;
                    let n = match tipo {
                        Tipo::Dinheiro => n / 100.0,
                        Tipo::Porcento => n / 10_000.0,
                        _ => n,
                    };
                    f.write_number_with_format(y, x, n, modo)?;
                }
                // Sempre como texto: nada do que uma pessoa escreveu vira fórmula.
                _ => {
                    f.write_string_with_format(y, x, celula(c, v), modo)?;
                }
            }
            larguras[i] = larguras[i].max(celula(c, v).chars().count() + 3);
        }
        y += 1;
    }
    if !t.linhas.is_empty() {
        let ultima = u16::try_from(t.colunas.len().saturating_sub(1)).unwrap_or(u16::MAX);
        let fim = cabecalho + u32::try_from(t.linhas.len()).unwrap_or(0);
        f.autofilter(cabecalho, 0, fim, ultima)?;
    }
    for (x, l) in (0u16..).zip(larguras) {
        f.set_column_width(x, l.clamp(9, 48) as f64)?;
    }
    if t.cortada {
        y += 1;
        f.write_with_format(y, 0, "Há mais linhas do que cabem aqui. Escolha um período menor.", &forte)?;
        y += 1;
    }
    if !capa.definicoes.is_empty() {
        y += 1;
        f.write_with_format(y, 0, "O que cada número quer dizer", &forte)?;
        for d in capa.definicoes {
            y += 1;
            f.write(y, 0, *d)?;
        }
    }
    livro.save_to_buffer()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use serde_json::json;

    use super::*;
    use crate::forma::Total;

    const COLUNAS: &[Coluna] = &[
        Coluna { nome: "Paciente", tipo: Tipo::Texto, total: Total::Nada },
        Coluna { nome: "Dia", tipo: Tipo::Dia, total: Total::Nada },
        Coluna { nome: "Valor", tipo: Tipo::Dinheiro, total: Total::Soma },
    ];
    fn tabela() -> Tabela {
        Tabela {
            colunas: COLUNAS.into(),
            linhas: vec![
                vec![json!("=HYPERLINK(\"http://x\")"), json!("2026-12-21"), json!(-16050)],
                vec![json!("Nair; Coelho"), Value::Null, json!(5)],
            ],
            total: None,
            cortada: false,
        }
    }

    #[test]
    fn csv_abre_certo_e_nao_roda_formula() {
        let s = String::from_utf8(csv(&tabela())).unwrap();
        assert_eq!(
            s,
            "\u{feff}Paciente;Dia;Valor\r\n\"'=HYPERLINK(\"\"http://x\"\")\";21/12/2026;-160,50\r\n\"Nair; Coelho\";;0,05\r\n"
        );
    }

    #[test]
    fn planilha_sai_inteira() {
        let capa = Capa {
            titulo: "T".into(),
            clinica: "Lumiar".into(),
            linhas: vec!["x".into()],
            definicoes: &["d"],
        };
        let b = xlsx(&capa, &tabela()).unwrap();
        assert!(b.starts_with(b"PK") && b.len() > 2000);
    }
}
