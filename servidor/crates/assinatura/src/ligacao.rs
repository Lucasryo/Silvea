//! O certificado com que a clínica se apresenta a outro sistema, como o banco dela. Não é o de assinar: quem emite é o
//! próprio banco, então não se confere a cadeia da ICP-Brasil, só se a chave é daquele certificado e se está valendo.
//!
//! Vem de dois jeitos: um `.pfx` com senha, ou um par de arquivos, o certificado e a chave.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use nucleo::{Erro, Resposta};
use time::OffsetDateTime;
use x509_parser::{certificate::X509Certificate, pem::Pem, prelude::FromDer};
use zeroize::Zeroizing;

use crate::{chave, pfx};

/// Certificado com a cadeia inteira cabe folgado.
const ARQUIVO: usize = 48 * 1024;

pub struct Apresenta {
    /// Certificado e chave no formato PEM, o do titular primeiro.
    pub pem: Zeroizing<String>,
    pub titular: String,
    pub vale_ate: OffsetDateTime,
}

fn ruim(diz: impl Into<String>) -> Erro {
    Erro::invalido("certificado_invalido", diz)
}

fn em_pem(nome: &str, der: &[u8]) -> Zeroizing<String> {
    let b64 = Zeroizing::new(STANDARD.encode(der));
    let mut sai = Zeroizing::new(String::with_capacity(b64.len() + b64.len() / 64 + 80));
    sai.push_str(&format!("-----BEGIN {nome}-----\n"));
    for i in (0..b64.len()).step_by(64) {
        sai.push_str(&b64[i..b64.len().min(i + 64)]);
        sai.push('\n');
    }
    sai.push_str(&format!("-----END {nome}-----\n"));
    sai
}

/// Nome do bloco e conteúdo: `PRIVATE KEY`, `RSA PRIVATE KEY` ou `EC PRIVATE KEY`.
type Chave = (String, Zeroizing<Vec<u8>>);

fn separa(arquivos: &[Zeroizing<Vec<u8>>], senha: &str) -> Resposta<(Option<Chave>, Vec<Vec<u8>>)> {
    let (mut dona, mut certificados) = (None, vec![]);
    for a in arquivos {
        let texto = a.windows(11).any(|j| j == b"-----BEGIN ");
        if texto {
            for p in Pem::iter_from_buffer(a) {
                let p = p.map_err(|_| ruim("Um dos arquivos está cortado. Baixe de novo no banco."))?;
                match p.label.as_str() {
                    "CERTIFICATE" => certificados.push(p.contents),
                    "ENCRYPTED PRIVATE KEY" => {
                        return Err(ruim(
                            "A chave está com senha. Peça ao banco o arquivo .pfx, ou a chave sem senha.",
                        ));
                    }
                    l if l.ends_with("PRIVATE KEY") => {
                        dona = Some((l.to_owned(), Zeroizing::new(p.contents)));
                    }
                    _ => {}
                }
            }
        } else if X509Certificate::from_der(a).is_ok() {
            certificados.push(a.to_vec());
        } else {
            let mut x = pfx::abre(a, senha).map_err(|e| {
                let codigo = if e == pfx::Erro::Senha { "senha_do_arquivo" } else { "certificado_invalido" };
                Erro::invalido(codigo, e.to_string())
            })?;
            dona = (!x.chaves.is_empty()).then(|| ("PRIVATE KEY".to_owned(), x.chaves.swap_remove(0)));
            certificados.append(&mut x.certificados);
        }
    }
    Ok((dona, certificados))
}

fn junta(arquivos: &[Zeroizing<Vec<u8>>], senha: &str, agora: OffsetDateTime) -> Resposta<Apresenta> {
    let (dona, mut certificados) = separa(arquivos, senha)?;
    let (rotulo, dona) =
        dona.ok_or_else(|| ruim("Falta a chave. Envie o .pfx, ou o certificado junto do arquivo da chave."))?;
    let autoridade = |der: &[u8]| {
        X509Certificate::from_der(der)
            .is_ok_and(|(_, c)| c.basic_constraints().ok().flatten().is_some_and(|b| b.value.ca))
    };
    // O do titular vai na frente. Se a chave não for dele, quem monta a conexão recusa.
    certificados.sort_by_key(|c| autoridade(c));
    let der = certificados.first().ok_or_else(|| ruim("Falta o certificado. Só veio a chave."))?;
    let (_, c) = X509Certificate::from_der(der).map_err(|_| ruim("Este arquivo não é um certificado."))?;
    let vale_ate = c.validity().not_after.to_datetime();
    if vale_ate < agora {
        return Err(Erro::invalido(
            "certificado_vencido",
            "Este certificado já venceu. Peça outro ao banco.",
        ));
    }
    let titular = c
        .subject()
        .iter_common_name()
        .next()
        .and_then(|n| n.as_str().ok())
        .unwrap_or_default()
        .chars()
        .take(80)
        .collect();
    let mut pem = em_pem(&rotulo, &dona);
    for c in &certificados {
        pem.push_str(&em_pem("CERTIFICATE", c));
    }
    Ok(Apresenta { pem, titular, vale_ate })
}

/// Cada arquivo em base64.
///
/// # Errors
/// Arquivo que não abre, senha errada, chave que falta ou certificado vencido, já com a frase para a pessoa.
pub async fn le(arquivos: &[String], senha: &str) -> Resposta<Apresenta> {
    if arquivos.is_empty()
        || arquivos.len() > 3
        || senha.len() > 200
        || arquivos.iter().any(|a| a.len() > ARQUIVO * 4 / 3 + 4)
    {
        return Err(ruim("Escolha o .pfx, ou o certificado e a chave que o banco deu."));
    }
    let bytes = arquivos
        .iter()
        .map(|a| STANDARD.decode(a).map(Zeroizing::new).map_err(|_| ruim("Escolha o arquivo de novo.")))
        .collect::<Resposta<Vec<_>>>()?;
    let senha = Zeroizing::new(senha.to_owned());
    // A senha do arquivo passa por milhares de voltas de propósito.
    chave::na_vaga(move || junta(&bytes, &senha, OffsetDateTime::now_utc())).await
}
