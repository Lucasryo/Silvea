//! O que o BirdID faz diferente, lido em docs.vaultid.com.br em 01/01/2027: o passe se pede em JSON, o resumo vai em
//! hexadecimal, e a autorização se devolve em `/revoke`.

use std::fmt::Write as _;

use nucleo::saida::Method;
use serde_json::json;

use crate::{Jeito, Solta};

fn hexa(r: &[u8; 32]) -> String {
    r.iter().fold(String::with_capacity(64), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

pub const JEITO: Jeito = Jeito {
    resumo: hexa,
    passe_em_json: true,
    solta: Some(|passe| Solta {
        metodo: Method::POST,
        caminho: "/revoke",
        corpo: Some(json!({ "token": passe })),
    }),
    por_vez: 20,
};
