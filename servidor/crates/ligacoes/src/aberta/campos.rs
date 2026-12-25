//! O que cada rota recebe e devolve, escrito uma vez. Daqui saem a conferência do pedido e o contrato para máquina: um
//! não envelhece sem o outro.

use nucleo::{Erro, Resposta};
use serde_json::{Map, Value, json};
use time::{Date, OffsetDateTime, format_description::well_known::Rfc3339, macros::format_description};
use uuid::Uuid;

#[derive(Clone, Copy)]
pub enum Tipo {
    Texto(usize),
    Id,
    Dia,
    Hora,
    Inteiro,
    SimNao,
    Um(&'static [&'static str]),
    Objeto(&'static [Campo]),
    Textos,
}

#[derive(Clone, Copy)]
pub struct Campo {
    pub nome: &'static str,
    pub tipo: Tipo,
    /// No que entra, precisa vir. No que sai, nunca é nulo.
    pub certo: bool,
    pub texto: &'static str,
}

pub const fn precisa(nome: &'static str, tipo: Tipo, texto: &'static str) -> Campo {
    Campo { nome, tipo, certo: true, texto }
}
pub const fn pode(nome: &'static str, tipo: Tipo, texto: &'static str) -> Campo {
    Campo { nome, tipo, certo: false, texto }
}

fn que_e(t: Tipo) -> String {
    match t {
        Tipo::Texto(n) => format!("um texto de até {n} letras"),
        Tipo::Id => "um id".into(),
        Tipo::Dia => "um dia, como 2026-12-21".into(),
        Tipo::Hora => "uma hora com fuso, como 2026-12-21T10:15:00-03:00".into(),
        Tipo::Inteiro => "um número inteiro".into(),
        Tipo::SimNao => "true ou false".into(),
        Tipo::Um(l) => format!("um destes: {}", l.join(", ")),
        Tipo::Objeto(_) => "um grupo de campos".into(),
        Tipo::Textos => "uma lista de textos".into(),
    }
}

/// O leitor aceita mais do que o banco lê de volta: `+2026-12-21`, o ano zero.
pub fn le_dia(t: &str) -> Option<Date> {
    Date::parse(t, format_description!("[year]-[month]-[day]"))
        .ok()
        .filter(|d| t.len() == 10 && (1900..=2200).contains(&d.year()))
}

/// O id fica guardado como veio, e quem lê depois é o banco, que não conhece `urn:uuid:`.
fn e_id(t: &str) -> bool {
    matches!(t.len(), 32 | 36) && Uuid::try_parse(t).is_ok()
}

fn serve(t: Tipo, v: &Value) -> bool {
    match (t, v) {
        (Tipo::Texto(n), Value::String(s)) => s.chars().count() <= n && !s.contains('\0'),
        (Tipo::Id, Value::String(s)) => e_id(s),
        (Tipo::Dia, Value::String(s)) => le_dia(s).is_some(),
        (Tipo::Hora, Value::String(s)) => {
            OffsetDateTime::parse(s, &Rfc3339).is_ok_and(|h| (1900..=2200).contains(&h.year()))
        }
        (Tipo::Inteiro, Value::Number(n)) => n.is_i64(),
        (Tipo::SimNao, Value::Bool(_)) => true,
        (Tipo::Um(l), Value::String(s)) => l.contains(&s.as_str()),
        (Tipo::Textos, Value::Array(l)) => l.iter().all(Value::is_string),
        _ => false,
    }
}

/// Recusa o que não conhece: um campo com o nome errado, aceito calado, viraria um horário sem telefone. A recusa diz o
/// nome do campo quando ele é nosso, e nunca repete o que veio.
pub fn confere(campos: &[Campo], v: &Map<String, Value>) -> Resposta<()> {
    let ruim = |m: String| Err(Erro::invalido("campo_invalido", m));
    if v.keys().any(|k| !campos.iter().any(|c| c.nome == k)) {
        let nomes: Vec<_> = campos.iter().map(|c| c.nome).collect();
        return Err(Erro::invalido(
            "campo_desconhecido",
            if nomes.is_empty() {
                "Esta rota não recebe campo nenhum.".to_owned()
            } else {
                format!("Há um campo que esta rota não conhece. Os dela são: {}.", nomes.join(", "))
            },
        ));
    }
    for c in campos {
        match v.get(c.nome) {
            None | Some(Value::Null) if c.certo => {
                return ruim(format!("Falta o campo {}: {}.", c.nome, que_e(c.tipo)));
            }
            None | Some(Value::Null) => {}
            Some(Value::Object(o)) if matches!(c.tipo, Tipo::Objeto(_)) => {
                if let Tipo::Objeto(dentro) = c.tipo {
                    confere(dentro, o)?;
                }
            }
            Some(x) if serve(c.tipo, x) => {}
            Some(_) => return ruim(format!("O campo {} precisa ser {}.", c.nome, que_e(c.tipo))),
        }
    }
    Ok(())
}

fn tipo_json(t: Tipo) -> Value {
    match t {
        Tipo::Texto(n) => json!({ "type": "string", "maxLength": n }),
        Tipo::Id => json!({ "type": "string", "format": "uuid" }),
        Tipo::Dia => json!({ "type": "string", "format": "date" }),
        Tipo::Hora => json!({ "type": "string", "format": "date-time" }),
        Tipo::Inteiro => json!({ "type": "integer", "format": "int64" }),
        Tipo::SimNao => json!({ "type": "boolean" }),
        Tipo::Um(l) => json!({ "type": "string", "enum": l }),
        Tipo::Objeto(c) => objeto(c),
        Tipo::Textos => json!({ "type": "array", "items": { "type": "string" } }),
    }
}

pub fn objeto(campos: &[Campo]) -> Value {
    let props: Map<String, Value> = campos
        .iter()
        .map(|c| {
            let mut t = tipo_json(c.tipo);
            t["description"] = c.texto.into();
            if !c.certo
                && let Some(nome) = t["type"].as_str().map(str::to_owned)
            {
                t["type"] = json!([nome, "null"]);
                if let Some(l) = t.get_mut("enum").and_then(Value::as_array_mut) {
                    l.push(Value::Null);
                }
            }
            (c.nome.to_owned(), t)
        })
        .collect();
    let certos: Vec<_> = campos.iter().filter(|c| c.certo).map(|c| c.nome).collect();
    let mut o = json!({ "type": "object", "properties": props, "additionalProperties": false });
    if !certos.is_empty() {
        o["required"] = json!(certos);
    }
    o
}

pub fn parametro(c: &Campo, onde: &str) -> Value {
    json!({ "name": c.nome, "in": onde, "required": c.certo, "description": c.texto, "schema": tipo_json(c.tipo) })
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    const C: &[Campo] = &[
        precisa("nome", Tipo::Texto(5), ""),
        pode("quando", Tipo::Hora, ""),
        pode("dentro", Tipo::Objeto(&[precisa("id", Tipo::Id, "")]), ""),
    ];

    #[test]
    fn confere_nome_tipo_e_o_que_esta_dentro() {
        let v = |v: Value| confere(C, v.as_object().unwrap());
        assert!(v(json!({ "nome": "Nair" })).is_ok());
        assert!(v(json!({ "nome": "Nair", "quando": "2026-12-21T10:15:00-03:00", "dentro": { "id": Uuid::nil() } })).is_ok());
        for ruim in [
            json!({}),
            json!({ "nome": null }),
            json!({ "nome": "Nair Coelho" }),
            json!({ "nome": 1 }),
            json!({ "nome": "Nair", "quando": "2026-12-21" }),
            json!({ "nome": "Nair", "quando": "9999-12-31T23:59:59-03:00" }),
            json!({ "nome": "Nair", "dentro": {} }),
            json!({ "nome": "Nair", "dentro": { "id": Uuid::nil().urn().to_string() } }),
            json!({ "nome": "Nair", "dentro": { "id": Uuid::nil(), "x": 1 } }),
        ] {
            assert!(v(ruim.clone()).is_err(), "{ruim}");
        }
        for ruim in ["+2026-12-21", "0000-01-01", "2026-2-1", "9999-12-31"] {
            assert!(le_dia(ruim).is_none(), "{ruim}");
        }
        let e = v(json!({ "nome": "Nair", "penicilina": 1 })).unwrap_err().to_string();
        assert!(!e.contains("penicilina"), "o que veio de fora não volta no erro nem no registro: {e}");
    }
}
