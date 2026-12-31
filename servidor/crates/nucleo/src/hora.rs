//! Instante com fuso, como `2026-12-21T10:15:00Z`, para o `serde(with)` de cada área.
//!
//! Ano que não é de agenda não entra. O calendário do banco vai mais longe que o nosso: uma data guardada fora dele
//! não volta escrita, e a lista em que ela está deixa de abrir para a clínica inteira.

use serde::{Deserializer, Serializer, de::Error};
use time::{OffsetDateTime, serde::rfc3339};

/// # Errors
/// Quando o ano não cabe em quatro números.
pub fn serialize<S: Serializer>(h: &OffsetDateTime, s: S) -> Result<S::Ok, S::Error> {
    rfc3339::serialize(h, s)
}

/// # Errors
/// Quando não é um instante, ou o ano está fora de 1900 a 2200.
pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<OffsetDateTime, D::Error> {
    let h = rfc3339::deserialize(d)?;
    if (1900..=2200).contains(&h.year()) { Ok(h) } else { Err(D::Error::custom("ano fora da agenda")) }
}
