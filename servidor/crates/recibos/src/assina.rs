//! Assinatura do arquivo da nota: XMLDSig envolvida, RSA com SHA-256, com o certificado da empresa.
//!
//! Assina o texto como está. Por isso [`crate::dps`] já escreve na forma canônica (C14N): sem espaço entre etiquetas,
//! atributos em ordem, o espaço de nomes só na primeira etiqueta e nada de etiqueta que se fecha sozinha.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::{
    rand::SystemRandom,
    signature::{RSA_PKCS1_SHA256, RsaKeyPair},
};
use sha2::{Digest, Sha256};

const C14N: &str = "http://www.w3.org/TR/2001/REC-xml-c14n-20010315";

/// `corpo` é a etiqueta que leva o `Id`, já canônica e com o `xmlns`. Devolve a etiqueta `Signature`, que vai ao lado.
///
/// # Errors
/// Chave que não serve.
pub fn assina(corpo: &str, id: &str, chave: &[u8], folha: &[u8]) -> Result<String, String> {
    let resumo = STANDARD.encode(Sha256::digest(corpo));
    let dentro = format!(
        "<CanonicalizationMethod Algorithm=\"{C14N}\"></CanonicalizationMethod>\
         <SignatureMethod Algorithm=\"http://www.w3.org/2001/04/xmldsig-more#rsa-sha256\"></SignatureMethod>\
         <Reference URI=\"#{id}\"><Transforms>\
         <Transform Algorithm=\"http://www.w3.org/2000/09/xmldsig#enveloped-signature\"></Transform>\
         <Transform Algorithm=\"{C14N}\"></Transform></Transforms>\
         <DigestMethod Algorithm=\"http://www.w3.org/2001/04/xmlenc#sha256\"></DigestMethod>\
         <DigestValue>{resumo}</DigestValue></Reference></SignedInfo>"
    );
    // O que se assina é a etiqueta sozinha, e aí o espaço de nomes aparece nela.
    let info = format!("<SignedInfo xmlns=\"http://www.w3.org/2000/09/xmldsig#\">{dentro}");
    let par = RsaKeyPair::from_pkcs8(chave).map_err(|e| format!("chave: {e}"))?;
    let mut assinatura = vec![0; par.public().modulus_len()];
    par.sign(&RSA_PKCS1_SHA256, &SystemRandom::new(), info.as_bytes(), &mut assinatura)
        .map_err(|_| "assinar")?;
    Ok(format!(
        "<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\"><SignedInfo>{dentro}\
         <SignatureValue>{}</SignatureValue><KeyInfo><X509Data><X509Certificate>{}</X509Certificate></X509Data></KeyInfo>\
         </Signature>",
        STANDARD.encode(assinatura),
        STANDARD.encode(folha)
    ))
}
