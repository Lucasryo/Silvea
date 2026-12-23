use nucleo::{App, Erro, Permissao, Resposta, Sessao, banco::Tx};
use serde::{Deserialize, Deserializer, Serialize};
use time::{Date, OffsetDateTime};

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

/// Dia puro da clínica: `2026-12-21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Dia(#[serde(with = "dia")] pub Date);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Hora(#[serde(with = "time::serde::rfc3339")] pub OffsetDateTime);

/// Separa "não veio" (`None`) de "veio vazio" (`Some(None)`): o segundo limpa o campo.
///
/// # Errors
/// Quando o valor não é do tipo certo.
#[allow(clippy::option_option)]
pub fn veio<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(d).map(Some)
}

/// Tira espaço sobrando e letra que não se escreve, e confere o tamanho.
///
/// # Errors
/// `texto_invalido`, com o nome do campo.
pub fn texto(t: &str, campo: &str, de: usize, ate: usize) -> Resposta<String> {
    let t: String = t.chars().filter(|c| !c.is_control() || *c == '\n').collect();
    let t = t.trim().to_owned();
    let n = t.chars().count();
    if n < de {
        return Err(Erro::invalido("texto_invalido", format!("Escreva {campo}.")));
    }
    if n > ate {
        return Err(Erro::invalido("texto_invalido", format!("Encurte {campo}: cabem {ate} letras.")));
    }
    Ok(t)
}

/// O mesmo, numa linha só, para o que pode faltar. Vazio vira nada.
///
/// # Errors
/// `texto_invalido`, com o nome do campo.
pub fn talvez(t: Option<&str>, campo: &str, de: usize, ate: usize) -> Resposta<Option<String>> {
    let t = t.map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty());
    t.map(|t| texto(&t, campo, de, ate)).transpose()
}

/// Minúsculas e sem acento, para comparar o que uma pessoa escreveu com o que está guardado.
pub fn limpa(t: &str) -> String {
    t.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Como a pessoa buscou, em começos de palavra. Só número, com ponto ou traço, é telefone, CPF ou microchip.
pub fn da_busca(q: &str) -> Vec<String> {
    let numeros: String = q.chars().filter(char::is_ascii_digit).collect();
    if !numeros.is_empty() && q.chars().all(|c| c.is_ascii_digit() || " .-()+/".contains(c)) {
        return vec![numeros];
    }
    let mut l: Vec<String> = limpa(q)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .take(6)
        .map(str::to_owned)
        .collect();
    if l.len() > 1 {
        l.retain(|p| p.chars().count() > 1);
    }
    l
}

/// Permissão, módulo e a transação da clínica.
///
/// # Errors
/// `sem_permissao` e `modulo_desligado`.
pub async fn entra(app: &App, s: &Sessao, p: Permissao, modulo: &'static str) -> Resposta<Tx> {
    s.exige(p)?;
    app.exige_modulo(s, modulo).await?;
    app.tx(s).await
}
