//! Segredo que precisa voltar ao que era, como o do segundo fator, fica cifrado com uma chave que não está no
//! banco. Quem levar uma cópia do banco leva só o cifrado.
//!
//! A chave vem de `SILVEA_COFRE`: 64 letras em hexadecimal (`openssl rand -hex 32`). Para trocar, ponha a nova na
//! frente e a antiga depois, separadas por vírgula: a primeira fecha, e todas abrem.
//!
//! O que sai de `fecha`: versão (1 byte), que chave foi (4), número sorteado (12) e o texto cifrado com a marca do
//! AES-256-GCM. O `assunto` entra na conta: segredo de uma pessoa colado na linha de outra não abre.

use aes_gcm::{
    Aes256Gcm, KeyInit as _, Nonce,
    aead::{Aead as _, Payload},
};
use hmac::{Hmac, Mac as _};
use sha2::{Digest, Sha256};

use crate::{App, Erro, Resposta};

const VERSAO: u8 = 1;
const COMECO: usize = 1 + 4 + 12;

#[derive(Clone)]
struct Chave {
    id: [u8; 4],
    mestra: [u8; 32],
}

#[derive(Clone)]
pub struct Cofre(Vec<Chave>);

// Escrito à mão para a chave nunca sair num registro.
impl std::fmt::Debug for Cofre {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cofre({} chaves)", self.0.len())
    }
}

fn hexa(t: &str) -> Option<[u8; 32]> {
    let mut sai = [0u8; 32];
    if t.len() != 64 || !t.is_ascii() {
        return None;
    }
    for (i, b) in sai.iter_mut().enumerate() {
        *b = u8::from_str_radix(t.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(sai)
}

fn mac(chave: &[u8], partes: &[&[u8]]) -> [u8; 32] {
    let mut m = match Hmac::<Sha256>::new_from_slice(chave) {
        Ok(m) => m,
        // HMAC aceita chave de qualquer tamanho: não acontece.
        Err(_) => return [0; 32],
    };
    for p in partes {
        m.update(&(p.len() as u64).to_be_bytes());
        m.update(p);
    }
    m.finalize().into_bytes().into()
}

impl Cofre {
    /// # Errors
    /// Quando alguma chave não tem 64 letras em hexadecimal, ou é uma letra só repetida.
    pub fn novo(texto: &str) -> Result<Self, String> {
        let chaves = texto
            .split(',')
            .map(|t| {
                let mestra = hexa(t.trim())
                    .filter(|m| m.iter().any(|b| *b != m[0]))
                    .ok_or("SILVEA_COFRE precisa de 64 letras em hexadecimal: openssl rand -hex 32")?;
                let r = Sha256::digest(mestra);
                Ok(Chave { id: [r[0], r[1], r[2], r[3]], mestra })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self(chaves))
    }

    /// Uma chave que só existe neste processo.
    ///
    /// # Errors
    /// Quando o sistema não consegue sortear.
    pub fn sorteado() -> Resposta<Self> {
        let mut m = [0u8; 32];
        getrandom::fill(&mut m).map_err(|e| Erro::Interno(format!("sorteio: {e}")))?;
        Ok(Self(vec![Chave { id: [0; 4], mestra: m }]))
    }

    fn cifra(chave: &Chave) -> Resposta<Aes256Gcm> {
        Aes256Gcm::new_from_slice(&mac(&chave.mestra, &[b"cifra"]))
            .map_err(|_| Erro::Interno("chave do cofre".into()))
    }

    /// `assunto` diz o que é e de quem, como `fator/<clínica>/<pessoa>`. Só abre com o mesmo.
    ///
    /// # Errors
    /// Quando o sistema não consegue sortear.
    pub fn fecha(&self, assunto: &str, claro: &[u8]) -> Resposta<Vec<u8>> {
        let chave = self.0.first().ok_or_else(|| Erro::Interno("cofre sem chave".into()))?;
        let mut sorte = [0u8; 12];
        getrandom::fill(&mut sorte).map_err(|e| Erro::Interno(format!("sorteio: {e}")))?;
        let cifrado = Self::cifra(chave)?
            .encrypt(&Nonce::from(sorte), Payload { msg: claro, aad: assunto.as_bytes() })
            .map_err(|_| Erro::Interno("cofre não fechou".into()))?;
        let mut sai = Vec::with_capacity(COMECO + cifrado.len());
        sai.push(VERSAO);
        sai.extend_from_slice(&chave.id);
        sai.extend_from_slice(&sorte);
        sai.extend_from_slice(&cifrado);
        Ok(sai)
    }

    /// # Errors
    /// Quando a chave é outra, o assunto é outro ou alguém mexeu no que estava guardado.
    pub fn abre(&self, assunto: &str, fechado: &[u8]) -> Resposta<Vec<u8>> {
        let nada = || Erro::Interno("cofre não abriu".into());
        if fechado.len() < COMECO || fechado[0] != VERSAO {
            return Err(nada());
        }
        let chave = self.0.iter().find(|c| c.id == fechado[1..5]).ok_or_else(nada)?;
        let sorte: [u8; 12] = fechado[5..COMECO].try_into().map_err(|_| nada())?;
        Self::cifra(chave)?
            .decrypt(&Nonce::from(sorte), Payload { msg: &fechado[COMECO..], aad: assunto.as_bytes() })
            .map_err(|_| nada())
    }

    /// Resumo de texto curto, como código de reserva. Sem a chave não dá para achar o texto tentando todos.
    /// Um por chave, a de agora primeiro: guarde o primeiro e procure por qualquer um.
    #[must_use]
    pub fn resumos(&self, assunto: &str, texto: &str) -> Vec<Vec<u8>> {
        let faz = |c: &Chave| mac(&c.mestra, &[b"resumo", assunto.as_bytes(), texto.as_bytes()]).to_vec();
        self.0.iter().map(faz).collect()
    }
}

impl App {
    /// # Errors
    /// `sem_cofre` quando o servidor subiu sem `SILVEA_COFRE`.
    pub fn cofre(&self) -> Resposta<&Cofre> {
        self.config.cofre.as_ref().ok_or_else(|| {
            Erro::conflito(
                "sem_cofre",
                "O servidor ainda não está preparado para guardar segredos. Fale com o suporte.",
            )
        })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const A: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    const B: &str = "ff0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    #[test]
    fn fecha_e_abre_so_com_a_mesma_chave_e_assunto() {
        let c = Cofre::novo(A).unwrap();
        let f = c.fecha("fator/1", b"segredo").unwrap();
        assert!(!f.windows(7).any(|j| j == b"segredo"));
        assert_ne!(f, c.fecha("fator/1", b"segredo").unwrap(), "cada vez sai diferente");
        assert_eq!(c.abre("fator/1", &f).unwrap(), b"segredo");
        assert!(c.abre("fator/2", &f).is_err(), "segredo de outra pessoa");
        assert!(Cofre::novo(B).unwrap().abre("fator/1", &f).is_err());
        for i in 0..f.len() {
            let mut g = f.clone();
            g[i] ^= 1;
            assert!(c.abre("fator/1", &g).is_err(), "mexeram no byte {i}");
        }
        assert!(c.abre("fator/1", &f[..10]).is_err());
    }

    #[test]
    fn troca_de_chave_ainda_abre_o_antigo() {
        let velho = Cofre::novo(A).unwrap();
        let novo = Cofre::novo(&format!("{B}, {A}")).unwrap();
        assert_eq!(novo.abre("x", &velho.fecha("x", b"oi").unwrap()).unwrap(), b"oi");
        assert!(velho.abre("x", &novo.fecha("x", b"oi").unwrap()).is_err());
        assert!(novo.resumos("r", "1").contains(&velho.resumos("r", "1")[0]));
        assert_ne!(velho.resumos("r", "1"), velho.resumos("s", "1"));
    }

    #[test]
    fn chave_fraca_ou_torta_nao_passa() {
        for ruim in ["", "abc", &"0".repeat(64), &"g".repeat(64), &format!("{A},")] {
            assert!(Cofre::novo(ruim).is_err(), "{ruim}");
        }
        assert!(!format!("{:?}", Cofre::novo(A).unwrap()).contains("0001"));
    }
}
