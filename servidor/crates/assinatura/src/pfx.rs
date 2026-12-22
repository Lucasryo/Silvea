//! Abre o `.pfx` (PKCS#12) que a pessoa enviou. Aceita as cifras de hoje e as antigas, com RC2 e 3DES, que muito
//! emissor brasileiro ainda usa. Nada daqui grava nem registra.

use aes::cipher::{BlockModeDecrypt, KeyIvInit, block_padding::Pkcs7};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Digest;
use zeroize::Zeroizing;

use crate::der::{self, No};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Erro {
    #[error("Este arquivo não é um certificado .pfx ou .p12.")]
    Formato,
    #[error("A senha do certificado não confere.")]
    Senha,
    #[error("Este arquivo usa uma proteção que não conhecemos. Exporte de novo, com a chave privada.")]
    Cifra,
    #[error("Este arquivo não tem a chave privada. Exporte de novo, marcando a opção de incluir a chave.")]
    SemChave,
}

/// Conta repetida acima disto é arquivo feito para travar o servidor.
const VOLTAS: u32 = 1_000_000;

pub struct Aberto {
    /// Chave privada no formato PKCS#8, como estava no arquivo.
    pub chaves: Vec<Zeroizing<Vec<u8>>>,
    pub certificados: Vec<Vec<u8>>,
}

const DADOS: &str = "1.2.840.113549.1.7.1";
const DADOS_CIFRADOS: &str = "1.2.840.113549.1.7.6";

#[derive(Clone, Copy)]
enum Resumo {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

fn resumo(oid: &str) -> Result<Resumo, Erro> {
    Ok(match oid {
        "1.3.14.3.2.26" | "1.2.840.113549.2.7" => Resumo::Sha1,
        "2.16.840.1.101.3.4.2.1" | "1.2.840.113549.2.9" => Resumo::Sha256,
        "2.16.840.1.101.3.4.2.2" | "1.2.840.113549.2.10" => Resumo::Sha384,
        "2.16.840.1.101.3.4.2.3" | "1.2.840.113549.2.11" => Resumo::Sha512,
        _ => return Err(Erro::Cifra),
    })
}

/// Derivação própria do PKCS#12 (RFC 7292, apêndice B). `para` é 1 chave, 2 vetor, 3 conferência.
fn deriva_com<D: Digest>(
    senha: &[u8],
    sal: &[u8],
    voltas: u32,
    para: u8,
    tamanho: usize,
    bloco: usize,
) -> Zeroizing<Vec<u8>> {
    let enche = |t: &[u8]| -> Zeroizing<Vec<u8>> {
        let n = t.len().div_ceil(bloco) * bloco;
        Zeroizing::new(t.iter().copied().cycle().take(if t.is_empty() { 0 } else { n }).collect())
    };
    let mut i = enche(sal);
    i.extend_from_slice(&enche(senha));
    let mut sai = Zeroizing::new(Vec::with_capacity(tamanho + 64));
    while sai.len() < tamanho {
        let mut a = D::new().chain_update(vec![para; bloco]).chain_update(&*i).finalize();
        for _ in 1..voltas {
            a = D::digest(&a);
        }
        sai.extend_from_slice(&a);
        let b: Zeroizing<Vec<u8>> = Zeroizing::new(a.iter().copied().cycle().take(bloco).collect());
        for parte in i.chunks_mut(bloco) {
            let mut vai = 1u16;
            for (x, y) in parte.iter_mut().rev().zip(b.iter().rev()) {
                vai += u16::from(*x) + u16::from(*y);
                *x = vai.to_le_bytes()[0];
                vai >>= 8;
            }
        }
    }
    sai.truncate(tamanho);
    sai
}

fn deriva(r: Resumo, senha: &[u8], sal: &[u8], voltas: u32, para: u8, tamanho: usize) -> Zeroizing<Vec<u8>> {
    match r {
        Resumo::Sha1 => deriva_com::<sha1::Sha1>(senha, sal, voltas, para, tamanho, 64),
        Resumo::Sha256 => deriva_com::<sha2::Sha256>(senha, sal, voltas, para, tamanho, 64),
        Resumo::Sha384 => deriva_com::<sha2::Sha384>(senha, sal, voltas, para, tamanho, 128),
        Resumo::Sha512 => deriva_com::<sha2::Sha512>(senha, sal, voltas, para, tamanho, 128),
    }
}

/// A senha do PKCS#12 vai em UTF-16 com zero no fim.
fn senha_larga(s: &str) -> Zeroizing<Vec<u8>> {
    Zeroizing::new(s.encode_utf16().chain([0]).flat_map(u16::to_be_bytes).collect())
}

fn voltas(n: Option<&No<'_>>) -> Result<u32, Erro> {
    let v = n.copied().and_then(No::inteiro_pequeno).ok_or(Erro::Formato)?;
    if v == 0 || v > VOLTAS { Err(Erro::Cifra) } else { Ok(v) }
}

fn abre_cbc<C>(chave: &[u8], vetor: &[u8], cifrado: &[u8]) -> Result<Zeroizing<Vec<u8>>, Erro>
where
    C: KeyIvInit + BlockModeDecrypt,
{
    C::new_from_slices(chave, vetor)
        .map_err(|_| Erro::Cifra)?
        .decrypt_padded_vec::<Pkcs7>(cifrado)
        .map(Zeroizing::new)
        // Com a conferência já feita, enchimento errado quer dizer senha errada para esta parte.
        .map_err(|_| Erro::Senha)
}

fn abre_rc2(chave: &[u8], bits: usize, vetor: &[u8], cifrado: &[u8]) -> Result<Zeroizing<Vec<u8>>, Erro> {
    use aes::cipher::InnerIvInit;
    cbc::Decryptor::inner_iv_slice_init(rc2::Rc2::new_with_eff_key_len(chave, bits), vetor)
        .map_err(|_| Erro::Cifra)?
        .decrypt_padded_vec::<Pkcs7>(cifrado)
        .map(Zeroizing::new)
        .map_err(|_| Erro::Senha)
}

fn decifra(alg: No<'_>, cifrado: &[u8], senha: &str) -> Result<Zeroizing<Vec<u8>>, Erro> {
    let a = alg.sequencia().ok_or(Erro::Formato)?;
    let nome = a.first().and_then(|o| o.oid()).ok_or(Erro::Formato)?;
    let p = a.get(1).copied().and_then(No::sequencia).ok_or(Erro::Cifra)?;
    if nome == "1.2.840.113549.1.5.13" {
        return decifra_pbes2(&p, cifrado, senha);
    }
    let sal = p.first().and_then(|s| s.bytes()).ok_or(Erro::Formato)?;
    let n = voltas(p.get(1))?;
    let larga = senha_larga(senha);
    let d = |para, tamanho| deriva(Resumo::Sha1, &larga, &sal, n, para, tamanho);
    let vetor = d(2, 8);
    match nome.strip_prefix("1.2.840.113549.1.12.1.") {
        Some("3") => abre_cbc::<cbc::Decryptor<des::TdesEde3>>(&d(1, 24), &vetor, cifrado),
        Some("4") => abre_cbc::<cbc::Decryptor<des::TdesEde2>>(&d(1, 16), &vetor, cifrado),
        Some("5") => abre_rc2(&d(1, 16), 128, &vetor, cifrado),
        Some("6") => abre_rc2(&d(1, 5), 40, &vetor, cifrado),
        _ => Err(Erro::Cifra),
    }
}

fn decifra_pbes2(p: &[No<'_>], cifrado: &[u8], senha: &str) -> Result<Zeroizing<Vec<u8>>, Erro> {
    fn par<'a>(n: Option<&No<'a>>) -> Result<Vec<No<'a>>, Erro> {
        n.copied().and_then(No::sequencia).ok_or(Erro::Formato)
    }
    let (kdf, cifra) = (par(p.first())?, par(p.get(1))?);
    if kdf.first().and_then(|o| o.oid()).as_deref() != Some("1.2.840.113549.1.5.12") {
        return Err(Erro::Cifra);
    }
    let k = par(kdf.get(1))?;
    let sal = k.first().and_then(|s| s.bytes()).ok_or(Erro::Formato)?;
    let n = voltas(k.get(1))?;
    // O resumo é a única sequência depois da contagem; sem ela vale SHA-1.
    let qual = match k.iter().skip(2).find(|x| x.etiqueta == der::SEQUENCIA) {
        Some(s) => resumo(&s.filhos().and_then(|f| f.first()?.oid()).ok_or(Erro::Formato)?)?,
        None => Resumo::Sha1,
    };
    let nome = cifra.first().and_then(|o| o.oid()).ok_or(Erro::Formato)?;
    let tamanho = match nome.as_str() {
        "2.16.840.1.101.3.4.1.2" => 16,
        "2.16.840.1.101.3.4.1.22" | "1.2.840.113549.3.7" => 24,
        "2.16.840.1.101.3.4.1.42" => 32,
        _ => return Err(Erro::Cifra),
    };
    let vetor = cifra.get(1).and_then(|v| v.bytes()).ok_or(Erro::Formato)?;
    let mut chave = Zeroizing::new(vec![0u8; tamanho]);
    let s = senha.as_bytes();
    match qual {
        Resumo::Sha1 => pbkdf2::pbkdf2_hmac::<sha1::Sha1>(s, &sal, n, &mut chave),
        Resumo::Sha256 => pbkdf2::pbkdf2_hmac::<sha2::Sha256>(s, &sal, n, &mut chave),
        Resumo::Sha384 => pbkdf2::pbkdf2_hmac::<sha2::Sha384>(s, &sal, n, &mut chave),
        Resumo::Sha512 => pbkdf2::pbkdf2_hmac::<sha2::Sha512>(s, &sal, n, &mut chave),
    }
    match (nome.as_str(), tamanho) {
        ("1.2.840.113549.3.7", _) => abre_cbc::<cbc::Decryptor<des::TdesEde3>>(&chave, &vetor, cifrado),
        (_, 16) => abre_cbc::<cbc::Decryptor<aes::Aes128>>(&chave, &vetor, cifrado),
        (_, 24) => abre_cbc::<cbc::Decryptor<aes::Aes192>>(&chave, &vetor, cifrado),
        _ => abre_cbc::<cbc::Decryptor<aes::Aes256>>(&chave, &vetor, cifrado),
    }
}

/// A marca do arquivo inteiro: é ela que diz se a senha está certa.
fn confere_marca(mac: No<'_>, conteudo: &[u8], senha: &str) -> Result<(), Erro> {
    fn bate<M: Mac + KeyInit>(chave: &[u8], dados: &[u8], marca: &[u8]) -> bool {
        <M as KeyInit>::new_from_slice(chave).is_ok_and(|m| m.chain_update(dados).verify_slice(marca).is_ok())
    }
    let m = mac.sequencia().ok_or(Erro::Formato)?;
    let info = m.first().copied().and_then(No::sequencia).ok_or(Erro::Formato)?;
    let qual =
        info.first().copied().and_then(No::sequencia).and_then(|a| a.first()?.oid()).ok_or(Erro::Formato)?;
    let qual = resumo(&qual)?;
    let marca = info.get(1).and_then(|b| b.bytes()).ok_or(Erro::Formato)?;
    let sal = m.get(1).and_then(|b| b.bytes()).ok_or(Erro::Formato)?;
    let n = if m.len() > 2 { voltas(m.get(2))? } else { 1 };
    let larga = senha_larga(senha);
    let certo = match qual {
        Resumo::Sha1 => bate::<Hmac<sha1::Sha1>>(&deriva(qual, &larga, &sal, n, 3, 20), conteudo, &marca),
        Resumo::Sha256 => bate::<Hmac<sha2::Sha256>>(&deriva(qual, &larga, &sal, n, 3, 32), conteudo, &marca),
        Resumo::Sha384 => bate::<Hmac<sha2::Sha384>>(&deriva(qual, &larga, &sal, n, 3, 48), conteudo, &marca),
        Resumo::Sha512 => bate::<Hmac<sha2::Sha512>>(&deriva(qual, &larga, &sal, n, 3, 64), conteudo, &marca),
    };
    if certo { Ok(()) } else { Err(Erro::Senha) }
}

fn guarda(sacos: &[u8], senha: &str, sai: &mut Aberto) -> Result<(), Erro> {
    let lista = der::le(sacos).and_then(|(n, _)| n.sequencia()).ok_or(Erro::Formato)?;
    for s in lista {
        let s = s.sequencia().ok_or(Erro::Formato)?;
        let tipo = s.first().and_then(|o| o.oid()).ok_or(Erro::Formato)?;
        let valor =
            s.get(1).copied().and_then(No::filhos).and_then(|f| f.first().copied()).ok_or(Erro::Formato)?;
        match tipo.strip_prefix("1.2.840.113549.1.12.10.1.") {
            Some("1") => sai.chaves.push(Zeroizing::new(valor.inteiro.to_vec())),
            Some("2") => {
                let e = valor.sequencia().ok_or(Erro::Formato)?;
                let cifrado = e.get(1).and_then(|b| b.bytes()).ok_or(Erro::Formato)?;
                sai.chaves.push(decifra(*e.first().ok_or(Erro::Formato)?, &cifrado, senha)?);
            }
            Some("3") => {
                let c = valor.sequencia().ok_or(Erro::Formato)?;
                if c.first().and_then(|o| o.oid()).as_deref() == Some("1.2.840.113549.1.9.22.1") {
                    let b = c.get(1).copied().and_then(No::filhos).and_then(|f| f.first()?.bytes());
                    sai.certificados.push(b.ok_or(Erro::Formato)?);
                }
            }
            // Lista de revogados, segredo e saco dentro de saco: não servem para nada aqui.
            _ => {}
        }
    }
    Ok(())
}

/// # Errors
/// Arquivo que não é PKCS#12, senha errada, cifra desconhecida ou arquivo sem a chave.
pub fn abre(arquivo: &[u8], senha: &str) -> Result<Aberto, Erro> {
    let p = der::le(arquivo).and_then(|(n, _)| n.sequencia()).ok_or(Erro::Formato)?;
    if p.first().copied().and_then(No::inteiro_pequeno) != Some(3) {
        return Err(Erro::Formato);
    }
    // ContentInfo: o tipo e, dentro de [0], o conteúdo.
    let dentro = |n: No<'_>| -> Option<(String, Vec<u8>)> {
        let c = n.sequencia()?;
        let tipo = c.first()?.oid()?;
        let v = c.get(1)?.filhos()?.first().copied()?;
        Some((tipo.clone(), if tipo == DADOS { v.bytes()? } else { v.inteiro.to_vec() }))
    };
    let (tipo, cofre) = p.get(1).copied().and_then(dentro).ok_or(Erro::Formato)?;
    if tipo != DADOS {
        return Err(Erro::Cifra);
    }
    // Sem a marca não dá para saber se alguém mexeu: todo emissor põe.
    confere_marca(*p.get(2).ok_or(Erro::Cifra)?, &cofre, senha)?;

    let mut sai = Aberto { chaves: vec![], certificados: vec![] };
    let partes = der::le(&cofre).and_then(|(n, _)| n.sequencia()).ok_or(Erro::Formato)?;
    for parte in partes {
        let (tipo, dados) = dentro(parte).ok_or(Erro::Formato)?;
        if tipo == DADOS {
            guarda(&dados, senha, &mut sai)?;
        } else if tipo == DADOS_CIFRADOS {
            let e = der::le(&dados)
                .and_then(|(n, _)| n.sequencia()?.get(1).copied()?.sequencia())
                .ok_or(Erro::Formato)?;
            let cifrado = e.get(2).and_then(|b| b.bytes()).ok_or(Erro::Formato)?;
            let claro = decifra(*e.get(1).ok_or(Erro::Formato)?, &cifrado, senha)?;
            guarda(&claro, senha, &mut sai)?;
        }
    }
    if sai.chaves.is_empty() { Err(Erro::SemChave) } else { Ok(sai) }
}
