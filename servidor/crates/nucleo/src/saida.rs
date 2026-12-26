//! Falar com um endereço que uma pessoa digitou. O servidor não confia nele: só https, só rede pública, sem seguir
//! desvio, e fala com o mesmo número de rede que conferiu.
//!
//! Nada daqui roda com transação aberta: quem chama fecha antes.

use std::{
    net::{IpAddr, SocketAddr},
    time::{Duration, Instant},
};

use reqwest::header::HeaderMap;
pub use reqwest::{Method, Url, header};

use crate::{App, Erro, Resposta};

#[must_use]
pub fn publico(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_multicast()
                || v.is_documentation()
                || a == 0
                || a >= 240
                || (a == 100 && (64..128).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 198 && (b == 18 || b == 19)))
        }
        IpAddr::V6(v) => {
            if let Some(v4) = v.to_ipv4_mapped() {
                return publico(v4.into());
            }
            // Só o que é da internet aberta, e fora os que levam um número da rede de dentro embutido.
            let s = v.segments();
            s[0] & 0xe000 == 0x2000 && s[0] != 0x2002 && !(s[0] == 0x2001 && (s[1] < 0x200 || s[1] == 0xdb8))
        }
    }
}

/// Em máquina de quem desenvolve o outro lado pode ser o próprio computador. No ar, `cookie_seguro` está sempre ligado.
#[must_use]
pub fn solto(app: &App) -> bool {
    !app.config.cookie_seguro
}

pub fn le_endereco(t: &str, solto: bool) -> Resposta<Url> {
    let ruim = || Erro::invalido("endereco_invalido", "Cole o endereço inteiro, começando com https.");
    let u: Url = t.trim().parse().map_err(|_| ruim())?;
    let serve = (u.scheme() == "https" || (solto && u.scheme() == "http"))
        && u.host_str().is_some()
        && u.username().is_empty()
        && u.password().is_none()
        && t.len() <= 600;
    if serve { Ok(u) } else { Err(ruim()) }
}

/// Onde é, conferido. Quem conecta usa este número, e não pergunta de novo.
pub async fn acha(u: &Url, solto: bool, prazo: Duration) -> Result<SocketAddr, &'static str> {
    let host = u.host_str().unwrap_or_default().trim_matches(['[', ']']);
    let porta = u.port_or_known_default().unwrap_or(443);
    let mut l = tokio::time::timeout(prazo, tokio::net::lookup_host((host, porta)))
        .await
        .map_err(|_| "o endereço não foi encontrado")?
        .map_err(|_| "o endereço não foi encontrado")?;
    l.find(|s| solto || publico(s.ip())).ok_or("o endereço não é da internet aberta")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Falha {
    /// Não chegou a sair. Leva o porquê, em palavras.
    Endereco(&'static str),
    Montagem,
    Demorou,
    Caiu,
}

#[derive(Debug)]
pub struct Veio {
    pub status: u16,
    /// O começo da resposta, até o que quem chamou pediu para ler.
    pub corpo: Vec<u8>,
    pub ms: u32,
    /// Quanto o outro lado pediu para esperar, em segundos, quando pediu.
    pub espera_s: Option<u32>,
}
impl Veio {
    #[must_use]
    pub fn certo(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

pub struct Pedido {
    pub metodo: Method,
    pub cabecalhos: HeaderMap,
    pub corpo: Vec<u8>,
    pub prazo: Duration,
    /// Quanto da resposta interessa. Zero é só o número dela.
    pub le: usize,
}

/// Uma ida e uma volta. Resposta de erro do outro lado não é falha daqui: chega com o número dela.
pub async fn manda(app: &App, u: Url, p: Pedido) -> Result<Veio, Falha> {
    manda_como(app, u, p, None).await
}

/// O certificado e a chave, em PEM, servem para se apresentar? Não sai nada daqui.
#[must_use]
pub fn serve_para_se_apresentar(pem: &[u8]) -> bool {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Identity::from_pem(pem)
        .and_then(|i| reqwest::Client::builder().timeout(Duration::from_secs(1)).identity(i).build())
        .is_ok()
}

/// Como `manda`, mas se apresentando com um certificado, para quem só conversa com quem conhece.
pub async fn manda_como(app: &App, u: Url, p: Pedido, identidade: Option<&[u8]>) -> Result<Veio, Falha> {
    let onde = acha(&u, solto(app), p.prazo).await.map_err(Falha::Endereco)?;
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut casa = reqwest::Client::builder();
    if let Some(pem) = identidade {
        casa = casa.identity(reqwest::Identity::from_pem(pem).map_err(|_| Falha::Montagem)?);
    }
    let cliente = casa
        .timeout(p.prazo)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .resolve(u.host_str().unwrap_or_default(), onde)
        .build()
        .map_err(|_| Falha::Montagem)?;
    let que_foi = |e: &reqwest::Error| if e.is_timeout() { Falha::Demorou } else { Falha::Caiu };
    let comeco = Instant::now();
    let mut r = cliente
        .request(p.metodo, u)
        .headers(p.cabecalhos)
        .body(p.corpo)
        .send()
        .await
        .map_err(|e| que_foi(&e))?;
    let status = r.status().as_u16();
    let espera_s = r.headers().get(header::RETRY_AFTER).and_then(|v| v.to_str().ok()?.trim().parse().ok());
    let mut corpo = Vec::new();
    while corpo.len() < p.le {
        let Some(pedaco) = r.chunk().await.map_err(|e| que_foi(&e))? else { break };
        corpo.extend_from_slice(&pedaco[..pedaco.len().min(p.le - corpo.len())]);
    }
    Ok(Veio { status, corpo, ms: u32::try_from(comeco.elapsed().as_millis()).unwrap_or(u32::MAX), espera_s })
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn so_fala_com_a_internet_aberta() {
        for ip in [
            "127.0.0.1",
            "10.77.0.2",
            "172.17.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "::ffff:10.0.0.1",
            "fd00::1",
            "fe80::1",
            "64:ff9b::a00:1",
            "2002:a00:1::",
            "::",
        ] {
            assert!(!publico(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "2606:4700::1111", "::ffff:8.8.8.8"] {
            assert!(publico(ip.parse().unwrap()), "{ip}");
        }
        assert!(le_endereco("https://hooks.slack.com/services/T/B/x", false).is_ok());
        for u in ["http://hooks.slack.com/x", "ftp://x", "https://a:b@x.com/", "x"] {
            assert!(le_endereco(u, false).is_err(), "{u}");
        }
    }

    #[tokio::test]
    async fn no_ar_a_rede_de_dentro_nao_e_alcancada() {
        for u in
            ["https://127.0.0.1/", "https://[::1]/", "https://localhost/", "https://169.254.169.254/latest"]
        {
            let r = acha(&le_endereco(u, false).unwrap(), false, Duration::from_secs(3)).await;
            assert_eq!(r, Err("o endereço não é da internet aberta"), "{u}");
        }
    }
}
