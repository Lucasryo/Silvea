use nucleo::{Erro, Resposta, Sessao, banco::Tx, registros};
use serde::{Deserialize, Deserializer, Serialize};
use time::{Date, OffsetDateTime};

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

/// Dia puro da clínica: `2026-12-21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Dia(#[serde(with = "dia")] pub Date);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Hora(#[serde(with = "nucleo::hora")] pub OffsetDateTime);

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

/// O mesmo, para o que pode faltar. Vazio vira nada.
///
/// # Errors
/// `texto_invalido`, com o nome do campo.
pub fn talvez(t: Option<&str>, campo: &str, ate: usize) -> Resposta<Option<String>> {
    Ok(t.map(|t| texto(t, campo, 0, ate)).transpose()?.filter(|t| !t.is_empty()))
}

/// Em branco limpa; escrito, tem de dar para discar, como no cadastro do paciente.
pub fn telefone(t: Option<&str>) -> Resposta<Option<String>> {
    let t = talvez(t, "o telefone", 30)?;
    if t.as_deref().is_some_and(|t| !registros::telefone_certo(t)) {
        return Err(Erro::invalido("telefone_invalido", format!("Telefone: {}", registros::TELEFONE_PEDE)));
    }
    Ok(t.map(registros::telefone_guardado))
}

/// Minúsculas e sem acento, para comparar o que uma pessoa escreveu com o que está guardado.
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

/// Palavras limpas, na ordem em que aparecem.
pub fn palavras(t: &str) -> Vec<String> {
    limpa(t).split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(str::to_owned).collect()
}

/// Hoje, no fuso da clínica.
///
/// # Errors
/// Quando o banco não responde.
pub async fn hoje(tx: &mut Tx, s: &Sessao) -> Resposta<Dia> {
    Ok(sqlx::query_scalar("select (now() at time zone $1)::date")
        .bind(&s.clinica.fuso)
        .fetch_one(&mut **tx)
        .await?)
}
