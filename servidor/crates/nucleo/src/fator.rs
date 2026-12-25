//! Segundo fator: o código de 6 números que muda a cada 30 segundos (RFC 6238) e os códigos de reserva. Aqui mora
//! só a conta. Quem guarda, conta tentativas e barra código repetido é a área que usa.

use hmac::{Hmac, KeyInit as _, Mac as _};
use sha1::Sha1;

use crate::{Erro, Resposta};

const PASSO: i64 = 30;
const LETRAS: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
pub const RESERVAS: usize = 10;

/// # Errors
/// Quando o sistema não consegue sortear.
pub fn novo_segredo() -> Resposta<[u8; 20]> {
    let mut s = [0u8; 20];
    getrandom::fill(&mut s).map_err(|e| Erro::Interno(format!("sorteio: {e}")))?;
    Ok(s)
}

/// Como o aplicativo de códigos lê. Em blocos de 5 bytes, sem sobra.
#[must_use]
pub fn base32(b: &[u8]) -> String {
    let (mut sai, mut resto, mut n) = (String::new(), 0u32, 0);
    for x in b {
        resto = (resto << 8) | u32::from(*x);
        n += 8;
        while n >= 5 {
            n -= 5;
            sai.push(char::from(LETRAS[(resto >> n) as usize & 31]));
        }
        resto &= (1 << n) - 1;
    }
    if n > 0 {
        sai.push(char::from(LETRAS[(resto << (5 - n)) as usize & 31]));
    }
    sai
}

fn no_endereco(t: &str) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    for b in t.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            s.push(char::from(b));
        } else {
            let _ = write!(s, "%{b:02X}");
        }
    }
    s
}

/// O endereço que a tela desenha como QR.
#[must_use]
pub fn otpauth(casa: &str, conta: &str, segredo: &[u8]) -> String {
    let casa = no_endereco(&casa.replace(':', " "));
    format!(
        "otpauth://totp/{casa}:{}?secret={}&issuer={casa}&algorithm=SHA1&digits=6&period={PASSO}",
        no_endereco(conta),
        base32(segredo)
    )
}

fn codigo(segredo: &[u8], passo: i64) -> u32 {
    // HMAC aceita chave de qualquer tamanho: o desvio não acontece.
    let Ok(mut m) = Hmac::<Sha1>::new_from_slice(segredo) else { return u32::MAX };
    m.update(&passo.to_be_bytes());
    let h = m.finalize().into_bytes();
    let i = usize::from(h[19] & 15);
    (u32::from_be_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]) & 0x7fff_ffff) % 1_000_000
}

/// O passo do código, se ele vale agora: o de agora, o anterior ou o seguinte, para relógio torto. Passo já usado
/// não vale de novo: grave o que voltar e mande em `ultimo` na próxima.
#[must_use]
pub fn confere(segredo: &[u8], digitado: &str, agora: i64, ultimo: i64) -> Option<i64> {
    let n: u32 = digitado.parse().ok().filter(|_| digitado.len() == 6)?;
    let p = agora.div_euclid(PASSO);
    // Faz as três contas sempre: o tempo não diz qual delas quase bateu.
    let bateu = [p - 1, p, p + 1].map(|p| (p, codigo(segredo, p) ^ n));
    bateu.into_iter().find(|(p, dif)| *dif == 0 && *p > ultimo).map(|(p, _)| p)
}

/// Só para teste e para o primeiro acesso da plataforma em desenvolvimento.
#[must_use]
pub fn codigo_de(segredo: &[u8], agora: i64) -> String {
    format!("{:06}", codigo(segredo, agora.div_euclid(PASSO)))
}

/// Dez códigos de 10 letras, como `K7QMP-3XWRA`. São 50 bits cada: ninguém acha tentando na tela.
///
/// # Errors
/// Quando o sistema não consegue sortear.
pub fn reservas() -> Resposta<Vec<String>> {
    (0..RESERVAS)
        .map(|_| {
            let mut b = [0u8; 10];
            getrandom::fill(&mut b).map_err(|e| Erro::Interno(format!("sorteio: {e}")))?;
            let t: String = b.iter().map(|b| char::from(LETRAS[usize::from(b & 31)])).collect();
            Ok(format!("{}-{}", &t[..5], &t[5..]))
        })
        .collect()
}

/// O que a pessoa digitou no campo do código.
#[derive(Debug, PartialEq, Eq)]
pub enum Digitado {
    Codigo(String),
    Reserva(String),
}

/// Espaço e traço não contam, e letra minúscula vale. Zero e um não existem nas reservas: são O e I lidos errado.
///
/// # Errors
/// `codigo_errado` quando não tem forma de nenhum dos dois.
pub fn le(t: &str) -> Resposta<Digitado> {
    let t: String = t.chars().take(40).filter(|c| !c.is_whitespace() && *c != '-').collect();
    if t.len() == 6 && t.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(Digitado::Codigo(t));
    }
    let t = t.to_ascii_uppercase().replace('0', "O").replace('1', "I");
    if t.len() == 10 && t.bytes().all(|b| LETRAS.contains(&b)) {
        return Ok(Digitado::Reserva(t));
    }
    Err(errado())
}

#[must_use]
pub fn errado() -> Erro {
    Erro::invalido("codigo_errado", "O código não confere. Espere aparecer o próximo e tente de novo.")
}

/// Quantos erros seguidos prendem, e por quantos segundos de cada vez que prende sem um acerto no meio: 5 minutos,
/// depois 20, 80 e 320, e daí em diante a última. O PIN usa os mesmos números.
const ERROS: i16 = 5;
const TRANCAS: i16 = 3;
pub const PRESAS: [i64; 4] = [300, 1_200, 4_800, 19_200];

/// O que está guardado de uma pessoa, lido com a linha presa: cada tentativa espera a anterior ser contada.
#[derive(sqlx::FromRow)]
pub struct Guardado {
    pub segredo: Vec<u8>,
    pub ligado: bool,
    pub ultimo_passo: i64,
    pub erros: i16,
    pub trancas: i16,
    /// Segundos até soltar.
    pub preso: Option<i64>,
}

impl Guardado {
    /// # Errors
    /// `MuitasTentativas` enquanto está preso.
    pub fn solto(&self) -> Resposta<()> {
        match self.preso {
            Some(segundos) if segundos > 0 => Err(Erro::MuitasTentativas { segundos }),
            _ => Ok(()),
        }
    }

    /// Os números depois de mais um erro: erros, trancas e, se prendeu, por quantos segundos. Com seis algarismos e
    /// três passos valendo, tentar tudo levaria anos.
    #[must_use]
    pub fn errou(&self) -> (i16, i16, Option<i64>) {
        if self.erros + 1 < ERROS {
            return (self.erros + 1, self.trancas, None);
        }
        let t = usize::try_from(self.trancas).unwrap_or(0).min(PRESAS.len() - 1);
        (0, (self.trancas + 1).min(TRANCAS), Some(PRESAS[t]))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Os números da própria RFC 6238, com os 6 últimos algarismos.
    #[test]
    fn bate_com_a_norma() {
        let s = b"12345678901234567890";
        for (t, c) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_111_111_111, "050471"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
        ] {
            assert_eq!(codigo_de(s, t), c);
        }
        assert_eq!(base32(s), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(base32(b"f"), "MY");
    }

    #[test]
    fn um_passo_de_folga_e_nunca_duas_vezes() {
        let s = novo_segredo().unwrap();
        let t = 1_800_000_015;
        let c = codigo_de(&s, t);
        assert_eq!(confere(&s, &c, t, 0), Some(60_000_000));
        assert_eq!(confere(&s, &c, t + 30, 0), Some(60_000_000));
        assert_eq!(confere(&s, &c, t - 30, 0), Some(60_000_000));
        assert_eq!(confere(&s, &c, t + 60, 0), None);
        assert_eq!(confere(&s, &c, t - 60, 0), None);
        assert_eq!(confere(&s, &c, t, 60_000_000), None, "o mesmo código de novo");
        for ruim in ["", "12345", "1234567", "+12345", "abcdef"] {
            assert_eq!(confere(&s, ruim, t, 0), None, "{ruim}");
        }
    }

    #[test]
    fn le_do_jeito_que_a_pessoa_digita() {
        assert_eq!(le(" 123 456 ").unwrap(), Digitado::Codigo("123456".into()));
        assert_eq!(le("k7qmp-3xwra").unwrap(), Digitado::Reserva("K7QMP3XWRA".into()));
        assert!(le("k7qmp").is_err() && le("").is_err() && le("123456789").is_err());
        let r = reservas().unwrap();
        assert_eq!(r.len(), RESERVAS);
        assert!(r.iter().all(|r| matches!(le(r), Ok(Digitado::Reserva(_)))));
        assert!(r.iter().enumerate().all(|(i, a)| !r[..i].contains(a)));
    }

    #[test]
    fn cada_tranca_demora_mais() {
        let g = |erros, trancas| Guardado {
            segredo: vec![],
            ligado: true,
            ultimo_passo: 0,
            erros,
            trancas,
            preso: None,
        };
        assert_eq!(g(0, 0).errou(), (1, 0, None));
        assert_eq!(g(4, 0).errou(), (0, 1, Some(300)));
        assert_eq!(g(4, 1).errou(), (0, 2, Some(1200)));
        assert_eq!(g(4, 3).errou(), (0, 3, Some(19_200)));
    }

    #[test]
    fn endereco_do_qr() {
        assert_eq!(
            otpauth("Lumiar: Saúde", "ana@lumiar.exemplo", b"12345678901234567890"),
            "otpauth://totp/Lumiar%20%20Sa%C3%BAde:ana%40lumiar.exemplo?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ\
             &issuer=Lumiar%20%20Sa%C3%BAde&algorithm=SHA1&digits=6&period=30"
        );
    }
}
