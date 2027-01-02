//! Quem é o titular, até quando vale e se a cadeia chega na raiz da ICP-Brasil.

use std::sync::OnceLock;

use ring::signature::{KeyPair, RsaKeyPair};
use time::OffsetDateTime;
use x509_parser::{
    certificate::X509Certificate,
    extensions::{GeneralName, ParsedExtension},
    pem::Pem,
    prelude::FromDer,
    public_key::PublicKey,
    x509::X509Name,
};
use zeroize::Zeroizing;

use crate::{der, pfx};

#[derive(Debug, thiserror::Error)]
pub enum Erro {
    #[error(transparent)]
    Pfx(#[from] pfx::Erro),
    #[error("Não achamos no arquivo o certificado desta chave.")]
    SemPar,
    #[error("Este certificado não é da ICP-Brasil, ou é de uma autoridade que ainda não conhecemos.")]
    ForaDaCadeia,
    #[error("Este certificado venceu em {0}.")]
    Vencido(String),
    #[error("Este certificado só vale a partir de {0}.")]
    Cedo(String),
    #[error("Este certificado não serve para assinar documento.")]
    NaoAssina,
    #[error("Só aceitamos certificado com chave RSA de 2048 a 4096 bits.")]
    Chave,
}

const RAIZES: &str = include_str!("../cadeia/raizes.pem");
const INTERMEDIARIAS: &str = include_str!("../cadeia/intermediarias.pem");

/// Raiz inventada, só para teste. Quem liga é o programa, e em produção ele se recusa.
static DE_TESTE: OnceLock<Vec<Vec<u8>>> = OnceLock::new();

/// Passa a aceitar a cadeia deste PEM além da ICP-Brasil. Vale até o processo acabar.
pub fn aceita_raiz_de_teste(pem: &str) {
    let _ = DE_TESTE.set(abre_pem(pem));
}

/// `true` quando o processo aceita certificado inventado.
#[must_use]
pub fn em_teste() -> bool {
    DE_TESTE.get().is_some()
}

fn abre_pem(t: &str) -> Vec<Vec<u8>> {
    Pem::iter_from_buffer(t.as_bytes()).filter_map(Result::ok).map(|p| p.contents).collect()
}

/// Vários certificados em DER.
type Varios = Vec<Vec<u8>>;

/// Raízes e intermediárias.
fn icp() -> &'static (Varios, Varios) {
    static ICP: OnceLock<(Varios, Varios)> = OnceLock::new();
    ICP.get_or_init(|| (abre_pem(RAIZES), abre_pem(INTERMEDIARIAS)))
}

fn abre(der: &[u8]) -> Option<X509Certificate<'_>> {
    X509Certificate::from_der(der).ok().filter(|(resto, _)| resto.is_empty()).map(|(_, c)| c)
}

/// O que a tela mostra antes de a pessoa confirmar, e o que fica guardado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lido {
    /// Só o nome: a ICP-Brasil cola o CPF ou o CNPJ depois de dois pontos.
    pub titular: String,
    pub cpf: Option<String>,
    pub cnpj: Option<String>,
    pub emissor: String,
    pub serie: String,
    pub vale_de: OffsetDateTime,
    pub vale_ate: OffsetDateTime,
}

/// Do nome alternativo: `2.16.76.1.3.1` tem nascimento (8) e CPF (11); `2.16.76.1.3.3` tem o CNPJ (14).
fn do_nome_alternativo(c: &X509Certificate<'_>, oid: &str, pula: usize, tamanho: usize) -> Option<String> {
    let nomes = c.subject_alternative_name().ok().flatten()?;
    let achado = nomes.value.general_names.iter().find_map(|n| match n {
        GeneralName::OtherName(o, v) if o.to_id_string() == oid => Some(*v),
        _ => None,
    })?;
    // Pode vir como texto de bytes, texto simples ou UTF-8, dentro de uma ou duas caixas.
    let mut n = der::le(achado)?.0;
    while n.etiqueta & 0x20 != 0 {
        n = n.filhos()?.first().copied()?;
    }
    let t = std::str::from_utf8(n.miolo).ok()?;
    let v: String = t.chars().skip(pula).take(tamanho).collect();
    let certo = v.len() == tamanho
        && v.bytes().all(|b| b.is_ascii_digit() || (tamanho == 14 && b.is_ascii_uppercase()))
        && !v.bytes().all(|b| b == b'0');
    certo.then_some(v)
}

fn nome_comum(n: &X509Name<'_>) -> String {
    n.iter_common_name().last().and_then(|c| c.as_str().ok()).unwrap_or_default().to_owned()
}

fn dia(d: OffsetDateTime) -> String {
    papel::escrita::em_data(d.date())
}

/// # Errors
/// Quando os bytes não são um certificado.
pub fn le(der: &[u8]) -> Result<Lido, Erro> {
    let c = abre(der).ok_or(Erro::SemPar)?;
    let nome = nome_comum(c.subject());
    Ok(Lido {
        titular: nome.split(':').next().unwrap_or_default().trim().to_owned(),
        cpf: do_nome_alternativo(&c, "2.16.76.1.3.1", 8, 11),
        cnpj: do_nome_alternativo(&c, "2.16.76.1.3.3", 0, 14),
        emissor: nome_comum(c.issuer()),
        serie: c.tbs_certificate.raw_serial().iter().map(|b| format!("{b:02X}")).collect(),
        vale_de: c.validity().not_before.to_datetime(),
        vale_ate: c.validity().not_after.to_datetime(),
    })
}

/// A chave do certificado é do tipo que assinamos? Serve para quem não traz a chave, como o de nuvem.
///
/// # Errors
/// [`Erro::Chave`].
pub fn serve_a_chave(der: &[u8]) -> Result<(), Erro> {
    let c = abre(der).ok_or(Erro::SemPar)?;
    match c.public_key().parsed() {
        Ok(PublicKey::RSA(k)) if (2048..=4096).contains(&k.key_size()) => Ok(()),
        _ => Err(Erro::Chave),
    }
}

/// Emissor e autoridade às vezes escrevem o mesmo nome em alfabetos diferentes do ASN.1, ou mudam a caixa. Vale o
/// texto (RFC 5280, 7.1). Quem garante mesmo é a assinatura, conferida logo depois.
pub(crate) fn mesmo_nome(a: &X509Name<'_>, b: &X509Name<'_>) -> bool {
    let limpo = |n: &X509Name<'_>| -> Option<Vec<(String, String)>> {
        n.iter_attributes()
            .map(|a| {
                let t = a.as_str().ok()?.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
                Some((a.attr_type().to_id_string(), t))
            })
            .collect()
    };
    a.as_raw() == b.as_raw() || limpo(a).is_some_and(|l| Some(l) == limpo(b))
}

/// Autoridade que pode assinar certificado, com o quanto ainda pode haver abaixo dela.
fn e_autoridade(c: &X509Certificate<'_>, abaixo: u32) -> bool {
    let ca = c
        .basic_constraints()
        .ok()
        .flatten()
        .is_some_and(|b| b.value.ca && b.value.path_len_constraint.is_none_or(|n| abaixo <= n));
    ca && c.key_usage().ok().flatten().is_none_or(|u| u.value.key_cert_sign())
}

/// Do certificado até a raiz, os dois incluídos. `extras` são os que vieram no `.pfx`: ajudam no caminho, mas só a
/// raiz que o programa traz vale como fim.
///
/// # Errors
/// Fora da validade, sem uso de assinatura ou cadeia que não chega na raiz.
pub fn cadeia(folha: &[u8], extras: &[Vec<u8>], agora: OffsetDateTime) -> Result<Vec<Vec<u8>>, Erro> {
    let c = abre(folha).ok_or(Erro::SemPar)?;
    let v = c.validity();
    if v.not_after.to_datetime() < agora {
        return Err(Erro::Vencido(dia(v.not_after.to_datetime())));
    }
    if v.not_before.to_datetime() > agora {
        return Err(Erro::Cedo(dia(v.not_before.to_datetime())));
    }
    let assina =
        c.key_usage().ok().flatten().is_none_or(|u| u.value.digital_signature() || u.value.non_repudiation());
    let autoridade = c.basic_constraints().ok().flatten().is_some_and(|b| b.value.ca);
    // Extensão obrigatória que não conhecemos muda o sentido do certificado: a regra é recusar.
    let estranha = c
        .extensions()
        .iter()
        .any(|e| e.critical && matches!(e.parsed_extension(), ParsedExtension::UnsupportedExtension { .. }));
    if !assina || autoridade || estranha {
        return Err(Erro::NaoAssina);
    }

    let (raizes, meio) = icp();
    let teste = DE_TESTE.get().map(Vec::as_slice).unwrap_or_default();
    let raizes: Vec<&Vec<u8>> = raizes.iter().chain(teste).collect();
    let meio: Vec<&Vec<u8>> = meio.iter().chain(extras).collect();
    let quando = x509_parser::time::ASN1Time::from(agora);
    let mut sai = vec![folha.to_vec()];
    if sobe(folha, 0, &raizes, &meio, quando, &mut sai) { Ok(sai) } else { Err(Erro::ForaDaCadeia) }
}

fn sobe(
    filho: &[u8],
    altura: u32,
    raizes: &[&Vec<u8>],
    meio: &[&Vec<u8>],
    quando: x509_parser::time::ASN1Time,
    sai: &mut Vec<Vec<u8>>,
) -> bool {
    let Some(f) = abre(filho) else { return false };
    let assinou = |pai: &[u8]| {
        abre(pai).is_some_and(|p| {
            mesmo_nome(p.subject(), f.issuer())
                && p.validity().is_valid_at(quando)
                && e_autoridade(&p, altura)
                && f.verify_signature(Some(p.public_key())).is_ok()
        })
    };
    if let Some(r) = raizes.iter().find(|r| assinou(r)) {
        sai.push((*r).clone());
        return true;
    }
    // A ICP-Brasil tem no máximo três níveis; cinco já é folga.
    if altura >= 4 {
        return false;
    }
    for p in meio.iter().filter(|p| assinou(p)) {
        if sai.contains(*p) {
            continue;
        }
        sai.push((*p).clone());
        if sobe(p, altura + 1, raizes, meio, quando, sai) {
            return true;
        }
        sai.pop();
    }
    false
}

/// Tudo que precisa para assinar, já conferido.
pub struct Chaveiro {
    /// Chave RSA em PKCS#8. Só sai da memória cifrada.
    pub chave: Zeroizing<Vec<u8>>,
    /// Do titular até a raiz.
    pub cadeia: Vec<Vec<u8>>,
    pub lido: Lido,
}

/// # Errors
/// Tudo que pode estar errado num arquivo enviado, já com a frase para a pessoa.
pub fn abre_pfx(arquivo: &[u8], senha: &str, agora: OffsetDateTime) -> Result<Chaveiro, Erro> {
    let aberto = pfx::abre(arquivo, senha)?;
    let mut rsa = false;
    for chave in &aberto.chaves {
        let Ok(par) = RsaKeyPair::from_pkcs8(chave) else { continue };
        rsa = true;
        let dono = aberto.certificados.iter().find(|c| {
            abre(c)
                .is_some_and(|c| c.public_key().subject_public_key.data.as_ref() == par.public_key().as_ref())
        });
        if let Some(c) = dono {
            return Ok(Chaveiro {
                chave: chave.clone(),
                cadeia: cadeia(c, &aberto.certificados, agora)?,
                lido: le(c)?,
            });
        }
    }
    Err(if rsa { Erro::SemPar } else { Erro::Chave })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_cadeia_que_vai_no_programa_abre_e_se_confirma() {
        let (raizes, meio) = icp();
        assert_eq!(raizes.len(), 2);
        assert!(meio.len() > 150);
        let quando = x509_parser::time::ASN1Time::from(time::macros::datetime!(2026-12-22 12:00 UTC));
        let r: Vec<&Vec<u8>> = raizes.iter().collect();
        let m: Vec<&Vec<u8>> = meio.iter().collect();
        for c in meio {
            assert!(sobe(c, 1, &r, &m, quando, &mut vec![c.clone()]), "{}", le(c).unwrap().titular);
        }
    }

    #[test]
    fn autoridade_nao_serve_para_assinar_documento() {
        let agora = time::macros::datetime!(2026-12-22 12:00 UTC);
        assert!(matches!(cadeia(&icp().1[0], &[], agora), Err(Erro::NaoAssina)));
    }
}
