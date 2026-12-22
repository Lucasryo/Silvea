//! JSON que sai sempre igual. Quem calcula resumo de documento ou de fechamento usa este texto: a ordem das
//! chaves de `serde_json` muda se qualquer biblioteca do programa ligar `preserve_order`.

use serde_json::Value;

/// Sem espaço e com as chaves em ordem, qualquer que seja a ordem em que chegaram.
#[must_use]
pub fn ordenado(v: &Value) -> String {
    let mut s = String::new();
    escreve(v, &mut s);
    s
}

fn escreve(v: &Value, s: &mut String) {
    match v {
        Value::Object(o) => {
            let mut chaves: Vec<_> = o.iter().collect();
            chaves.sort_unstable_by_key(|(k, _)| k.as_str());
            s.push('{');
            for (i, (k, v)) in chaves.into_iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&Value::from(k.as_str()).to_string());
                s.push(':');
                escreve(v, s);
            }
            s.push('}');
        }
        Value::Array(l) => {
            s.push('[');
            for (i, v) in l.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                escreve(v, s);
            }
            s.push(']');
        }
        // Conta redonda sai igual venha 6 ou 6.0: o banco guarda dos dois jeitos.
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 1e15 => s.push_str(&format!("{f:.0}")),
            _ => s.push_str(&n.to_string()),
        },
        outro => s.push_str(&outro.to_string()),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_ordem_de_chegada_nao_importa() {
        let le = |t: &str| ordenado(&serde_json::from_str(t).unwrap_or_default());
        let a = le(r#"{"b":[1.0,{"z":1,"y":2}],"a":"é"}"#);
        assert_eq!(a, r#"{"a":"é","b":[1,{"y":2,"z":1}]}"#);
        assert_eq!(a, le(r#"{"a":"é","b":[1,{"y":2,"z":1}]}"#));
    }
}
