//! O certificado ainda vale para quem o emitiu? Lê a lista de revogados (LCR) no endereço escrito no próprio certificado,
//! confere que ela é da autoridade certa e está em dia, e procura a série. Sem lista em dia, não assina: dizer que vale
//! sem saber seria pior que esperar.

use std::{sync::LazyLock, time::Duration};

use axum::http::HeaderMap;
use moka::future::Cache;
use nucleo::{
    App, Erro, Resposta,
    saida::{Method, Pedido, Url, manda},
};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use x509_parser::{
    extensions::{DistributionPointName, GeneralName, ParsedExtension},
    prelude::{FromDer, X509Certificate},
    revocation_list::CertificateRevocationList,
};

use crate::certificado::mesmo_nome;

/// A das maiores emissoras passa de 1 MB.
const LE: usize = 32 * 1024 * 1024;
const PRAZO: Duration = Duration::from_secs(20);
/// Revogou agora, para de assinar em até uma hora.
static CERTOS: LazyLock<Cache<[u8; 32], ()>> =
    LazyLock::new(|| Cache::builder().max_capacity(10_000).time_to_live(Duration::from_secs(3600)).build());

fn nao_deu() -> Erro {
    Erro::conflito(
        "revogacao_nao_conferida",
        "Não deu para conferir agora se o seu certificado continua valendo. Nada foi assinado. Tente de novo em alguns \
         minutos, ou escolha assinar no papel.",
    )
}

fn enderecos(folha: &[u8]) -> Vec<Url> {
    let Ok((_, c)) = X509Certificate::from_der(folha) else { return vec![] };
    let mut l = vec![];
    for e in c.extensions() {
        let ParsedExtension::CRLDistributionPoints(pontos) = e.parsed_extension() else { continue };
        for p in pontos.iter() {
            let Some(DistributionPointName::FullName(nomes)) = &p.distribution_point else { continue };
            for n in nomes {
                // A lista é assinada: pode vir por http, que é como as emissoras publicam.
                if let GeneralName::URI(u) = n
                    && let Ok(u) = u.parse::<Url>()
                    && matches!(u.scheme(), "http" | "https")
                {
                    l.push(u);
                }
            }
        }
    }
    l.truncate(4);
    l
}

/// `Some(true)` revogado, `Some(false)` não. `None` quando a lista não serve para responder.
fn procura(lista: &[u8], folha: &[u8], autoridade: &[u8], agora: OffsetDateTime) -> Option<bool> {
    let (_, l) = CertificateRevocationList::from_der(lista).ok()?;
    let (_, f) = X509Certificate::from_der(folha).ok()?;
    let (_, a) = X509Certificate::from_der(autoridade).ok()?;
    let em_dia = l.last_update().to_datetime() <= agora + time::Duration::minutes(5)
        && l.next_update().is_some_and(|d| d.to_datetime() > agora);
    if !em_dia || !mesmo_nome(l.issuer(), f.issuer()) {
        return None;
    }
    l.verify_signature(a.public_key()).ok()?;
    Some(l.iter_revoked_certificates().any(|r| r.raw_serial() == f.raw_serial()))
}

/// # Errors
/// `certificado_revogado`, ou `revogacao_nao_conferida` quando nenhuma lista em dia respondeu.
pub async fn confere(app: &App, cadeia: &[Vec<u8>]) -> Resposta<()> {
    let [folha, autoridade, ..] = cadeia else { return Err(nao_deu()) };
    let chave: [u8; 32] = Sha256::digest(folha).into();
    if CERTOS.contains_key(&chave) {
        return Ok(());
    }
    for u in enderecos(folha) {
        let p =
            Pedido { metodo: Method::GET, cabecalhos: HeaderMap::new(), corpo: vec![], prazo: PRAZO, le: LE };
        let Ok(v) = manda(app, u, p).await else { continue };
        if !v.certo() {
            continue;
        }
        let (folha, autoridade) = (folha.clone(), autoridade.clone());
        let achou = tokio::task::spawn_blocking(move || {
            procura(&v.corpo, &folha, &autoridade, OffsetDateTime::now_utc())
        });
        match achou.await.map_err(|e| Erro::Interno(e.to_string()))? {
            Some(false) => {
                CERTOS.insert(chave, ()).await;
                return Ok(());
            }
            Some(true) => {
                return Err(Erro::conflito(
                    "certificado_revogado",
                    "Este certificado foi cancelado por quem o emitiu. Nada foi assinado. Peça outro, ou assine no papel.",
                ));
            }
            None => {}
        }
    }
    Err(nao_deu())
}
