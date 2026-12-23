//! O que a pessoa diz no celular para abrir um link. Quem decide qual das duas vale é o banco, em `chave_do_paciente`.

use serde::{Deserialize, Serialize};
use time::{Date, macros::format_description};

use crate::{Erro, Resposta};

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Chave {
    Nascimento,
    /// Os 4 últimos números do telefone do tutor, quando o paciente é um animal.
    Telefone,
}

impl Chave {
    #[must_use]
    pub fn nome(self) -> &'static str {
        match self {
            Self::Nascimento => "nascimento",
            Self::Telefone => "telefone",
        }
    }
}

/// Um dos dois campos, como vem da tela.
#[derive(Deserialize)]
pub struct Dita {
    #[serde(default, with = "dia::option")]
    nascimento: Option<Date>,
    #[serde(default)]
    telefone_final: Option<String>,
}

impl Dita {
    /// A chave e o valor, escrito como o banco escreve. Nada quando a tela não mandou nenhuma.
    ///
    /// # Errors
    /// `telefone_invalido` quando não são 4 números; `pedido_invalido` quando vêm as duas.
    pub fn le(self) -> Resposta<Option<(Chave, String)>> {
        match (self.nascimento, self.telefone_final) {
            (None, None) => Ok(None),
            (Some(d), None) => {
                let d = d
                    .format(format_description!("[year]-[month]-[day]"))
                    .map_err(|_| Erro::Interno("data".into()))?;
                Ok(Some((Chave::Nascimento, d)))
            }
            (None, Some(t)) if t.len() == 4 && t.bytes().all(|b| b.is_ascii_digit()) => {
                Ok(Some((Chave::Telefone, t)))
            }
            (None, Some(_)) => {
                Err(Erro::invalido("telefone_invalido", "Escreva os 4 últimos números do telefone."))
            }
            (Some(_), Some(_)) => Err(Erro::invalido("pedido_invalido", "O pedido veio incompleto.")),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    #[test]
    fn uma_chave_por_vez_e_quatro_numeros() {
        let le = |v| serde_json::from_value::<Dita>(v).unwrap().le();
        assert_eq!(le(serde_json::json!({})).unwrap(), None);
        assert_eq!(
            le(serde_json::json!({ "nascimento": "1968-03-14" })).unwrap(),
            Some((Chave::Nascimento, "1968-03-14".into()))
        );
        assert_eq!(
            le(serde_json::json!({ "telefone_final": "0007" })).unwrap(),
            Some((Chave::Telefone, "0007".into()))
        );
        for t in ["", "123", "12345", "12a4", "١٢"] {
            assert!(le(serde_json::json!({ "telefone_final": t })).is_err(), "{t}");
        }
        assert!(le(serde_json::json!({ "nascimento": "1968-03-14", "telefone_final": "0007" })).is_err());
    }
}
