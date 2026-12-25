//! Os caminhos que a tela pode tentar para achar o outro aparelho.
//!
//! Sem relé próprio a lista sai vazia: não usamos servidor de terceiro nem para descobrir endereço. Quem o cuidasse
//! saberia o endereço de rede do paciente e a hora em que ele fala com a clínica, e isso já diz de saúde. O preço é
//! honesto: sem relé, só se acham aparelhos na mesma rede ou com IPv6, e a tela avisa quando não deu.

use hmac::{Hmac, KeyInit as _, Mac as _};
use nucleo::{App, Erro, Resposta};
use serde_json::{Value, json};
use sha1::Sha1;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Uma consulta longa, com folga. Vencida, o relé não aceita sala nova com ela.
const VALE: Duration = Duration::hours(4);
const LETRAS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(b: &[u8]) -> String {
    b.chunks(3)
        .flat_map(|c| {
            let n = c.iter().fold(0u32, |n, x| (n << 8) | u32::from(*x)) << (8 * (3 - c.len()));
            (0..4).map(
                move |i| {
                    if i > c.len() { '=' } else { char::from(LETRAS[(n >> (18 - 6 * i)) as usize & 63]) }
                },
            )
        })
        .collect()
}

/// A senha do coturn com `use-auth-secret`: o nome é a hora em que vence, e a senha é a conta dele com o segredo.
fn senha(segredo: &str, nome: &str) -> Resposta<String> {
    let mut m = Hmac::<Sha1>::new_from_slice(segredo.as_bytes())
        .map_err(|_| Erro::Interno("segredo do relé".into()))?;
    m.update(nome.as_bytes());
    Ok(base64(&m.finalize().into_bytes()))
}

/// O mesmo lugar também responde qual é o endereço de fora, sem senha.
fn apresenta(e: &str) -> Option<String> {
    let resto = e.strip_prefix("turn:")?;
    Some(format!("stun:{}", resto.split('?').next()?))
}

/// `iceServers` do navegador. O nome não diz quem é: é o número da sala, que não abre nada sozinho.
pub fn caminhos(app: &App, sala: Uuid) -> Resposta<Value> {
    let Some(r) = &app.config.rele else { return Ok(json!([])) };
    let nome = format!("{}:{}", (OffsetDateTime::now_utc() + VALE).unix_timestamp(), sala.simple());
    let mut l = vec![];
    let mut stun: Vec<String> = r.enderecos.iter().filter_map(|e| apresenta(e)).collect();
    stun.dedup();
    if !stun.is_empty() {
        l.push(json!({ "urls": stun }));
    }
    l.push(json!({ "urls": r.enderecos, "username": nome, "credential": senha(&r.segredo, &nome)? }));
    Ok(json!(l))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn base64_como_todo_mundo_le() {
        for (de, para) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
        ] {
            assert_eq!(base64(de.as_bytes()), para);
        }
    }

    /// Conferido com `printf %s 1700000000:sala | openssl dgst -sha1 -hmac 'segredo' -binary | base64`.
    #[test]
    fn senha_igual_a_que_o_coturn_calcula() {
        assert_eq!(senha("segredo", "1700000000:sala").unwrap(), "Mhr9CXvlHmXYoLoUfXa7UBMuH/8=");
    }

    #[test]
    fn o_rele_tambem_apresenta() {
        assert_eq!(apresenta("turn:v.b:3478?transport=udp").as_deref(), Some("stun:v.b:3478"));
        assert_eq!(apresenta("turns:v.b:5349"), None);
    }
}
