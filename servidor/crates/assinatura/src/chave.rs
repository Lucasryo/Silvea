//! Como a chave privada fica guardada. São duas voltas, e cada uma pede uma coisa que não está com a outra:
//!
//! 1. a chave privada é cifrada com uma chave de dados sorteada só para ela;
//! 2. a chave de dados é cifrada com uma chave tirada do PIN (Argon2id) e, por fora, com a do servidor
//!    (`nucleo::cofre`, de `SILVEA_COFRE`).
//!
//! Quem levar só o banco não abre. Quem levar o banco e a chave do servidor ainda precisa do PIN, e cada tentativa
//! custa caro. Trocar o PIN refaz só a volta 2. O certificado de empresa não tem PIN: fica só com a do servidor.

use std::sync::Arc;

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use argon2::{Algorithm, Argon2, Params, Version};
use nucleo::{App, Erro, Resposta, cofre::Cofre};
use tokio::sync::Semaphore;
use uuid::Uuid;
use zeroize::Zeroizing;

/// O que vai para o banco. Nada aqui abre sem o servidor e, se for de pessoa, sem o PIN.
#[derive(Clone)]
pub struct Guardada {
    pub sal: Vec<u8>,
    pub embrulho: Vec<u8>,
    pub cifrada: Vec<u8>,
}

/// Entra na conta da cifra: linha copiada para outra clínica, pessoa ou certificado não abre.
#[derive(Clone, Copy)]
pub struct Dona {
    pub clinica: Uuid,
    pub pessoa: Option<Uuid>,
    pub certificado: Uuid,
}

impl Dona {
    fn assunto(&self) -> String {
        match self.pessoa {
            Some(p) => format!("certificado/{}/{p}/{}", self.clinica, self.certificado),
            None => format!("certificado/{}/nota/{}", self.clinica, self.certificado),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct NaoAbriu;

fn sorteia<const N: usize>() -> Resposta<[u8; N]> {
    let mut b = [0; N];
    getrandom::fill(&mut b).map_err(|e| Erro::Interno(format!("sorteio: {e}")))?;
    Ok(b)
}

fn fecha(chave: &[u8], assunto: &str, claro: &[u8]) -> Resposta<Vec<u8>> {
    let ruim = |_| Erro::Interno("cifra do certificado".into());
    let sorte = sorteia::<12>()?;
    let c = Aes256Gcm::new_from_slice(chave).map_err(|_| Erro::Interno("cifra do certificado".into()))?;
    let mut sai = sorte.to_vec();
    sai.extend(
        c.encrypt(&Nonce::from(sorte), Payload { msg: claro, aad: assunto.as_bytes() }).map_err(ruim)?,
    );
    Ok(sai)
}

fn abre(chave: &[u8], assunto: &str, fechado: &[u8]) -> Result<Zeroizing<Vec<u8>>, NaoAbriu> {
    let (sorte, cifrado) = fechado.split_first_chunk::<12>().ok_or(NaoAbriu)?;
    let c = Aes256Gcm::new_from_slice(chave).map_err(|_| NaoAbriu)?;
    c.decrypt(&Nonce::from(*sorte), Payload { msg: cifrado, aad: assunto.as_bytes() })
        .map(Zeroizing::new)
        .map_err(|_| NaoAbriu)
}

/// Mais pesado que o da entrada: são poucos números, e aqui ninguém está na fila das 8h. 64 MiB, 3 voltas.
fn do_pin(pin: &str, sal: &[u8]) -> Resposta<Zeroizing<[u8; 32]>> {
    let ruim = |e: argon2::Error| Erro::Interno(format!("argon2: {e}"));
    let p = Params::new(64 * 1024, 3, 1, Some(32)).map_err(ruim)?;
    let mut sai = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, p)
        .hash_password_into(pin.as_bytes(), sal, &mut *sai)
        .map_err(ruim)?;
    Ok(sai)
}

fn embrulha(cofre: &Cofre, dona: Dona, pin: Option<&str>, sal: &[u8], dados: &[u8]) -> Resposta<Vec<u8>> {
    let assunto = dona.assunto();
    match pin {
        Some(p) => cofre.fecha(&assunto, &fecha(&*do_pin(p, sal)?, &assunto, dados)?),
        None => cofre.fecha(&assunto, dados),
    }
}

fn desembrulha(
    cofre: &Cofre,
    dona: Dona,
    pin: Option<&str>,
    sal: &[u8],
    embrulho: &[u8],
) -> Resposta<Result<Zeroizing<Vec<u8>>, NaoAbriu>> {
    let assunto = dona.assunto();
    let Ok(dentro) = cofre.abre(&assunto, embrulho).map(Zeroizing::new) else { return Ok(Err(NaoAbriu)) };
    match pin {
        Some(p) => Ok(abre(&*do_pin(p, sal)?, &assunto, &dentro)),
        None => Ok(Ok(dentro)),
    }
}

/// Cifra a chave privada. Demora de propósito: chame por [`na_vaga`].
///
/// # Errors
/// Quando o sistema não consegue sortear ou não há memória para o Argon2.
pub fn guarda(cofre: &Cofre, dona: Dona, pin: Option<&str>, privada: &[u8]) -> Resposta<Guardada> {
    let dados = Zeroizing::new(sorteia::<32>()?);
    let sal = sorteia::<16>()?;
    Ok(Guardada {
        cifrada: fecha(&*dados, &dona.assunto(), privada)?,
        embrulho: embrulha(cofre, dona, pin, &sal, &*dados)?,
        sal: sal.to_vec(),
    })
}

/// # Errors
/// [`NaoAbriu`] com PIN errado, chave do servidor trocada ou linha mexida. Não diz qual das três.
pub fn usa(
    cofre: &Cofre,
    dona: Dona,
    pin: Option<&str>,
    g: &Guardada,
) -> Resposta<Result<Zeroizing<Vec<u8>>, NaoAbriu>> {
    let dados = desembrulha(cofre, dona, pin, &g.sal, &g.embrulho)?;
    Ok(dados.and_then(|d| abre(&d, &dona.assunto(), &g.cifrada)))
}

/// Refaz a volta do PIN com outro. A chave privada não chega a ser aberta.
///
/// # Errors
/// [`NaoAbriu`] quando o PIN antigo não é o que fechou.
pub fn troca_pin(
    cofre: &Cofre,
    dona: Dona,
    antigo: &str,
    novo: &str,
    g: &Guardada,
) -> Resposta<Result<Guardada, NaoAbriu>> {
    let Ok(dados) = desembrulha(cofre, dona, Some(antigo), &g.sal, &g.embrulho)? else {
        return Ok(Err(NaoAbriu));
    };
    let sal = sorteia::<16>()?;
    Ok(Ok(Guardada {
        embrulho: embrulha(cofre, dona, Some(novo), &sal, &dados)?,
        sal: sal.to_vec(),
        cifrada: g.cifrada.clone(),
    }))
}

/// Roda a conta pesada fora das tarefas que atendem pedidos. Uma por vez: são 64 MiB cada.
pub async fn na_vaga<T: Send + 'static>(f: impl FnOnce() -> Resposta<T> + Send + 'static) -> Resposta<T> {
    static VAGA: std::sync::OnceLock<Arc<Semaphore>> = std::sync::OnceLock::new();
    let vaga = VAGA.get_or_init(|| Arc::new(Semaphore::new(1))).clone();
    let _vaga = vaga.acquire_owned().await.map_err(|e| Erro::Interno(e.to_string()))?;
    tokio::task::spawn_blocking(f).await.map_err(|e| Erro::Interno(e.to_string()))?
}

/// O cofre do servidor, ou a frase para quem tentou usar sem ele.
pub fn cofre(app: &App) -> Resposta<&Cofre> {
    app.config.cofre.as_ref().ok_or_else(|| {
        Erro::conflito(
            "assinatura_desligada",
            "A assinatura com certificado ainda não foi ligada neste servidor. Fale com quem cuida do sistema.",
        )
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn dona() -> Dona {
        Dona {
            clinica: Uuid::from_u128(1),
            pessoa: Some(Uuid::from_u128(2)),
            certificado: Uuid::from_u128(3),
        }
    }

    #[test]
    fn so_abre_com_as_duas_metades_e_na_linha_certa() {
        let c = Cofre::sorteado().unwrap();
        let g = guarda(&c, dona(), Some("2468"), b"segredo").unwrap();
        assert_eq!(&**usa(&c, dona(), Some("2468"), &g).unwrap().unwrap(), b"segredo");
        assert!(usa(&c, dona(), Some("2469"), &g).unwrap().is_err());
        assert!(usa(&c, dona(), None, &g).unwrap().is_err());
        assert!(usa(&Cofre::sorteado().unwrap(), dona(), Some("2468"), &g).unwrap().is_err());
        for outra in [
            Dona { clinica: Uuid::from_u128(9), ..dona() },
            Dona { pessoa: Some(Uuid::from_u128(9)), ..dona() },
            Dona { pessoa: None, ..dona() },
            Dona { certificado: Uuid::from_u128(9), ..dona() },
        ] {
            assert!(usa(&c, outra, Some("2468"), &g).unwrap().is_err());
        }
        assert!(
            !g.cifrada.windows(7).any(|j| j == b"segredo") && !g.embrulho.windows(7).any(|j| j == b"segredo")
        );
    }

    #[test]
    fn troca_de_pin_leva_a_chave() {
        let c = Cofre::sorteado().unwrap();
        let g = guarda(&c, dona(), Some("2468"), b"segredo").unwrap();
        assert!(troca_pin(&c, dona(), "0000", "1357", &g).unwrap().is_err());
        let n = troca_pin(&c, dona(), "2468", "1357", &g).unwrap().unwrap();
        assert!(usa(&c, dona(), Some("2468"), &n).unwrap().is_err());
        assert_eq!(&**usa(&c, dona(), Some("1357"), &n).unwrap().unwrap(), b"segredo");
    }

    #[test]
    fn empresa_abre_so_com_o_servidor() {
        let c = Cofre::sorteado().unwrap();
        let d = Dona { pessoa: None, ..dona() };
        let g = guarda(&c, d, None, b"segredo").unwrap();
        assert_eq!(&**usa(&c, d, None, &g).unwrap().unwrap(), b"segredo");
    }
}
