//! O certificado ainda vale para quem o emitiu? E o de quem o emitiu, para quem está acima? Sobe a cadeia até a raiz, que
//! é a única que não tem quem a cancele: lê a lista de revogados (LCR) no endereço escrito em cada certificado, confere
//! que ela é da autoridade certa e está em dia, e procura a série. Sem lista em dia, não assina: dizer que vale sem saber
//! seria pior que esperar.

use std::{sync::LazyLock, time::Duration};

use axum::http::HeaderMap;
use futures_util::future::join_all;
use moka::future::Cache;
use nucleo::{
    App, Erro, Resposta,
    limites::la_fora,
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
/// De um endereço. Cada certificado traz mais de um, e o segundo tem de ter a vez dele.
const PRAZO: Duration = Duration::from_secs(6);
/// Da cadeia inteira.
const PRAZO_DE_TODAS: Duration = Duration::from_secs(12);

/// O que já se conferiu e deu certo.
#[derive(Clone, Copy)]
struct Certo {
    em: OffsetDateTime,
    /// Até quando a lista que disse isso está em dia.
    ate: OffsetDateTime,
}
static CERTOS: LazyLock<Cache<[u8; 32], Certo>> = LazyLock::new(|| {
    Cache::builder().max_capacity(10_000).time_to_live(Duration::from_secs(24 * 3600)).build()
});

#[derive(Clone, Copy, PartialEq, Eq)]
enum De {
    Pessoa,
    Autoridade,
}
impl De {
    /// Cancelaram o da pessoa, para de assinar em até uma hora. O de uma autoridade quase nunca se cancela, e a lista
    /// dela sai poucas vezes por ano.
    fn vale_por(self) -> time::Duration {
        time::Duration::hours(if self == Self::Pessoa { 1 } else { 6 })
    }
}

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

/// Se a lista serve para responder: se o certificado está nela, e até quando ela está em dia.
fn procura(
    lista: &[u8],
    certificado: &[u8],
    autoridade: &[u8],
    agora: OffsetDateTime,
) -> Option<(bool, OffsetDateTime)> {
    let (_, l) = CertificateRevocationList::from_der(lista).ok()?;
    let (_, c) = X509Certificate::from_der(certificado).ok()?;
    let (_, a) = X509Certificate::from_der(autoridade).ok()?;
    let ate = l.next_update()?.to_datetime();
    let em_dia = l.last_update().to_datetime() <= agora + time::Duration::minutes(5) && ate > agora;
    if !em_dia || !mesmo_nome(l.issuer(), c.issuer()) {
        return None;
    }
    l.verify_signature(a.public_key()).ok()?;
    Some((l.iter_revoked_certificates().any(|r| r.raw_serial() == c.raw_serial()), ate))
}

/// # Errors
/// `certificado_revogado`, ou `revogacao_nao_conferida` quando nenhuma lista em dia respondeu a tempo.
pub async fn confere(app: &App, cadeia: &[Vec<u8>]) -> Resposta<()> {
    if cadeia.len() < 2 {
        return Err(nao_deu());
    }
    let cada = cadeia
        .windows(2)
        .enumerate()
        .map(|(n, par)| um(app, &par[0], &par[1], if n == 0 { De::Pessoa } else { De::Autoridade }));
    let todas = la_fora(tokio::time::timeout(PRAZO_DE_TODAS, join_all(cada))).await.map_err(|_| {
        tracing::warn!("a lista de certificados cancelados não respondeu a tempo");
        nao_deu()
    })?;
    // Cancelado é certeza, e não saber é dúvida: a certeza se diz primeiro.
    let duvida = |e: &Erro| matches!(e, Erro::Conflito { codigo: "revogacao_nao_conferida", .. });
    let (duvidas, certezas): (Vec<Erro>, Vec<Erro>) =
        todas.into_iter().filter_map(Result::err).partition(duvida);
    certezas.into_iter().chain(duvidas).next().map_or(Ok(()), Err)
}

async fn um(app: &App, certificado: &[u8], autoridade: &[u8], de: De) -> Resposta<()> {
    let chave: [u8; 32] = Sha256::digest(certificado).into();
    let agora = OffsetDateTime::now_utc();
    let antes = CERTOS.get(&chave).await;
    if antes.is_some_and(|c| c.em + de.vale_por() > agora && c.ate > agora) {
        return Ok(());
    }
    for u in enderecos(certificado) {
        let onde = u.host_str().unwrap_or_default().to_owned();
        let p =
            Pedido { metodo: Method::GET, cabecalhos: HeaderMap::new(), corpo: vec![], prazo: PRAZO, le: LE };
        let v = match manda(app, u, p).await {
            Ok(v) if v.certo() => v,
            _ => {
                tracing::warn!(onde, "a lista de certificados cancelados não respondeu");
                continue;
            }
        };
        let (c, a) = (certificado.to_vec(), autoridade.to_vec());
        let achou = tokio::task::spawn_blocking(move || procura(&v.corpo, &c, &a, OffsetDateTime::now_utc()));
        match achou.await.map_err(|e| Erro::Interno(e.to_string()))? {
            Some((false, ate)) => {
                CERTOS.insert(chave, Certo { em: agora, ate }).await;
                return Ok(());
            }
            Some((true, _)) => {
                CERTOS.invalidate(&chave).await;
                return Err(Erro::conflito(
                    "certificado_revogado",
                    if de == De::Pessoa {
                        "Este certificado foi cancelado por quem o emitiu. Nada foi assinado. Peça outro, ou assine no papel."
                    } else {
                        "Quem emitiu este certificado perdeu a autorização da ICP-Brasil. Nada foi assinado. Peça um certificado de outra emissora, ou assine no papel."
                    },
                ));
            }
            None => {
                tracing::warn!(onde, "a lista de certificados cancelados veio vencida ou de outra autoridade")
            }
        }
    }
    // A última lista da autoridade ainda está no prazo que ela mesma deu: o site da raiz fora do ar não para ninguém.
    if de == De::Autoridade && antes.is_some_and(|c| c.ate > agora) {
        return Ok(());
    }
    Err(nao_deu())
}
