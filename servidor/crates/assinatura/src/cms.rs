//! A assinatura em si: CAdES dentro do PDF, na política AD-RB v1.3 da ICP-Brasil.
//!
//! Regras de DOC-ICP-15.03 v9.1 que mudam byte: o hash da política é o que está dentro do arquivo dela, não o da
//! lista (nota 2); o endereço da política vai junto (nota 1); algoritmo de resumo sem parâmetro (nota 3); SHA-256
//! não se escreve no `signing-certificate-v2`, porque é o padrão (nota 4). Hora de assinatura não entra aqui: no
//! PAdES ela fica no dicionário do PDF.

use ring::{
    rand::SystemRandom,
    signature::{RSA_PKCS1_2048_8192_SHA256, RSA_PKCS1_SHA256, RsaKeyPair, UnparsedPublicKey},
};
use sha2::{Digest, Sha256};
use x509_parser::prelude::{FromDer, X509Certificate};

use crate::der::{self, BYTES, No, conjunto, no, oid, sequencia};

struct Politica {
    oid: &'static str,
    /// O resumo que está escrito no fim do `.der` da política.
    resumo: [u8; 32],
    endereco: &'static str,
}

const AD_RB: Politica = Politica {
    oid: "2.16.76.1.7.1.11.1.3",
    resumo: [
        0x23, 0xE4, 0xBE, 0x4B, 0x9B, 0x36, 0x21, 0x72, 0xE4, 0xEB, 0xB0, 0xE7, 0x2B, 0x86, 0xA1, 0x33, 0xEC,
        0xE5, 0xAA, 0xD8, 0x43, 0xD8, 0x65, 0x1C, 0x6E, 0x38, 0xA0, 0xBA, 0x3F, 0x08, 0xFC, 0x60,
    ],
    endereco: "http://politicas.icpbrasil.gov.br/PA_PAdES_AD_RB_v1_3.der",
};

const AD_RT: Politica = Politica {
    oid: "2.16.76.1.7.1.12.1.3",
    resumo: [
        0x21, 0xD6, 0xE8, 0xD9, 0xF8, 0x5E, 0x56, 0x26, 0xDC, 0x71, 0x30, 0x73, 0x37, 0xA7, 0xCA, 0xBD, 0x6F,
        0xFE, 0xF8, 0xD0, 0x85, 0x03, 0x87, 0x46, 0x77, 0x5C, 0xF0, 0xCE, 0x6B, 0xA4, 0xD3, 0xB5,
    ],
    endereco: "http://politicas.icpbrasil.gov.br/PA_PAdES_AD_RT_v1_3.der",
};

/// Porta para o carimbo do tempo, que muda a política para AD-RT. Desligada: precisa de contrato com uma
/// autoridade de carimbo da ICP-Brasil. Quem ligar faz o pedido RFC 3161 e devolve o `TimeStampToken`.
pub trait Carimbo: Sync {
    /// # Errors
    /// Quando a autoridade não respondeu ou recusou.
    fn carimba(&self, resumo_da_assinatura: &[u8; 32]) -> Result<Vec<u8>, String>;
}

const DADOS: &str = "1.2.840.113549.1.7.1";
const ASSINADOS: &str = "1.2.840.113549.1.7.2";
const TIPO: &str = "1.2.840.113549.1.9.3";
const RESUMO: &str = "1.2.840.113549.1.9.4";
const CERTIFICADO: &str = "1.2.840.113549.1.9.16.2.47";
const POLITICA: &str = "1.2.840.113549.1.9.16.2.15";
const CARIMBO: &str = "1.2.840.113549.1.9.16.2.14";
const ENDERECO: &str = "1.2.840.113549.1.9.16.5.1";
const SHA256: &str = "2.16.840.1.101.3.4.2.1";
const RSA_SHA256: &str = "1.2.840.113549.1.1.11";

fn atributo(tipo: &str, valor: Vec<u8>) -> Vec<u8> {
    sequencia(&[&oid(tipo), &conjunto(vec![valor])])
}

fn sha256() -> Vec<u8> {
    sequencia(&[&oid(SHA256)])
}

/// Espaço que a assinatura vai ocupar, com folga.
pub fn tamanho(cadeia: &[Vec<u8>], carimbo: bool) -> usize {
    cadeia.iter().map(Vec::len).sum::<usize>() + 2048 + if carimbo { 12_000 } else { 0 }
}

/// O que se assina e o que espera a assinatura. É aqui que o papel se separa da chave: a dona dela pode estar longe, e
/// para lá vai só [`Aberta::resumo`].
pub struct Aberta<'a> {
    cadeia: &'a [Vec<u8>],
    /// O conjunto inteiro, em DER, com a etiqueta de SET.
    atributos: Vec<u8>,
    emissor: Vec<u8>,
    serie: Vec<u8>,
}

/// Monta os atributos para o resumo do que está coberto no PDF. `cadeia` do titular até a raiz.
///
/// # Errors
/// Certificado que não se lê.
pub fn prepara<'a>(
    resumo: &[u8; 32],
    cadeia: &'a [Vec<u8>],
    com_carimbo: bool,
) -> Result<Aberta<'a>, String> {
    let folha = cadeia.first().ok_or("cadeia vazia")?;
    let (_, c) = X509Certificate::from_der(folha).map_err(|e| format!("certificado: {e}"))?;
    let emissor = c.issuer().as_raw();
    let serie = no(der::INTEIRO, &[c.tbs_certificate.raw_serial()]);
    let p = if com_carimbo { AD_RT } else { AD_RB };

    let essa = sequencia(&[
        &no(BYTES, &[&Sha256::digest(folha)]),
        &sequencia(&[&sequencia(&[&no(0xa4, &[emissor])]), &serie]),
    ]);
    let politica = sequencia(&[
        &oid(p.oid),
        &sequencia(&[&sha256(), &no(BYTES, &[&p.resumo])]),
        &sequencia(&[&sequencia(&[&oid(ENDERECO), &no(0x16, &[p.endereco.as_bytes()])])]),
    ]);
    let atributos = conjunto(vec![
        atributo(TIPO, oid(DADOS)),
        atributo(RESUMO, no(BYTES, &[resumo])),
        atributo(CERTIFICADO, sequencia(&[&sequencia(&[&essa])])),
        atributo(POLITICA, politica),
    ]);

    Ok(Aberta { cadeia, atributos, emissor: emissor.to_vec(), serie })
}

/// Assina com a chave que está aqui, em PKCS#8.
///
/// # Errors
/// Chave que não assina.
pub fn com_a_chave(chave: &[u8], dados: &[u8]) -> Result<Vec<u8>, String> {
    let par = RsaKeyPair::from_pkcs8(chave).map_err(|e| format!("chave: {e}"))?;
    let mut assinatura = vec![0; par.public().modulus_len()];
    par.sign(&RSA_PKCS1_SHA256, &SystemRandom::new(), dados, &mut assinatura).map_err(|_| "assinar")?;
    Ok(assinatura)
}

impl Aberta<'_> {
    /// O que se assina, inteiro.
    #[must_use]
    pub fn dados(&self) -> &[u8] {
        &self.atributos
    }

    /// O SHA-256 do que se assina: nada do papel se tira dele.
    #[must_use]
    pub fn resumo(&self) -> [u8; 32] {
        Sha256::digest(&self.atributos).into()
    }

    /// Fecha a mensagem com a assinatura crua, PKCS#1 v1.5 sobre o [`Self::resumo`].
    ///
    /// # Errors
    /// Quando o carimbo não veio.
    pub fn fecha(self, assinatura: &[u8], carimbo: Option<&dyn Carimbo>) -> Result<Vec<u8>, String> {
        let Self { cadeia, atributos, emissor, serie } = self;
        // Assina-se o conjunto como SET; dentro da mensagem ele vai com a etiqueta [0].
        let mut com_etiqueta = atributos;
        if let Some(e) = com_etiqueta.first_mut() {
            *e = 0xa0;
        }
        let soltos = match carimbo {
            Some(c) => {
                let t = c.carimba(&Sha256::digest(assinatura).into())?;
                no(0xa1, &[&atributo(CARIMBO, t)])
            }
            None => vec![],
        };
        let quem = sequencia(&[
            &no(der::INTEIRO, &[&[1]]),
            &sequencia(&[&emissor, &serie]),
            &sha256(),
            &com_etiqueta,
            &sequencia(&[&oid(RSA_SHA256), &no(0x05, &[])]),
            &no(BYTES, &[assinatura]),
            &soltos,
        ]);
        // Os certificados também são um conjunto: a ordem é a do DER.
        let mut certificados = cadeia.to_vec();
        certificados.sort_unstable();
        let certificados = no(0xa0, &certificados.iter().map(Vec::as_slice).collect::<Vec<_>>());
        Ok(sequencia(&[
            &oid(ASSINADOS),
            &no(
                0xa0,
                &[&sequencia(&[
                    &no(der::INTEIRO, &[&[1]]),
                    &conjunto(vec![sha256()]),
                    &sequencia(&[&oid(DADOS)]),
                    &certificados,
                    &conjunto(vec![quem]),
                ])],
            ),
        ]))
    }
}

/// Confere uma assinatura feita aqui: o resumo bate, o certificado é o que ela diz e a conta fecha. Devolve o
/// certificado de quem assinou.
pub fn confere(cms: &[u8], resumo: &[u8; 32]) -> Option<Vec<u8>> {
    let s = der::le(cms)?.0.sequencia()?.get(1)?.filhos()?.first()?.sequencia()?;
    let certificados = s.iter().find(|n| n.etiqueta == 0xa0)?.filhos()?;
    let quem = s.last()?.filhos()?.first()?.sequencia()?;
    let atributos = quem.iter().find(|n| n.etiqueta == 0xa0)?;
    let valor = |tipo: &str| {
        let a = atributos.filhos()?.into_iter().find_map(|a| {
            let f = a.sequencia()?;
            (f.first()?.oid()? == tipo).then(|| f.get(1).copied()).flatten()
        })?;
        a.filhos()?.first().copied()
    };
    if valor(RESUMO)?.bytes()? != resumo {
        return None;
    }
    let essa = valor(CERTIFICADO)?.sequencia()?.first()?.sequencia()?.first()?.sequencia()?;
    let essa = essa.first()?.bytes()?;
    let folha = certificados.iter().find(|c| Sha256::digest(c.inteiro).as_slice() == essa)?.inteiro;
    let mut assinado = atributos.inteiro.to_vec();
    *assinado.first_mut()? = der::CONJUNTO;
    let assinatura = quem.iter().rev().find(|n| n.etiqueta == BYTES).copied().and_then(No::bytes)?;
    let (_, c) = X509Certificate::from_der(folha).ok()?;
    let publica = c.public_key().subject_public_key.data.as_ref();
    UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, publica).verify(&assinado, &assinatura).ok()?;
    Some(folha.to_vec())
}
