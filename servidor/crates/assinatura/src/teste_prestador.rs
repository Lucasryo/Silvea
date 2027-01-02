//! Um prestador de confiança de mentira, que segue o DOC-ICP-17.01 à risca: confere cada campo do pedido, usa o código uma
//! vez só, cobra o PKCE e assina o resumo com a chave da cadeia inventada. Anota tudo o que recebeu, para o teste provar
//! o que não saiu. Só para teste: nunca entra no programa.
#![allow(clippy::unwrap_used, clippy::panic, missing_docs)]

use std::{
    collections::HashMap,
    fmt::Write as _,
    fs,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{Request, State},
    http::{HeaderMap, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::teste::{CPF, cadeia};

pub const CLIENTE: &str = "silvea-de-teste";
pub const SEGREDO: &str = "segredo-da-aplicacao-9Z8Y";
const SHA256: &str = "2.16.840.1.101.3.4.2.1";

/// Como ele se comporta. O normal é fazer tudo certo.
pub struct Jeito {
    /// O certificado que ele entrega, pelo nome em [`crate::teste::DaNuvem`].
    pub certificado: &'static str,
    pub cpf: Value,
    /// Resposta de erro no lugar da certa, por caminho: `/token`, `/signature`.
    pub quebra: HashMap<&'static str, (u16, &'static str)>,
    /// Aceita a conexão e não responde neste caminho.
    pub preso: Option<&'static str>,
    /// Quanto leva para responder a cada pedido de assinatura.
    pub demora: Duration,
    /// Mexe na resposta da assinatura antes de ela sair.
    pub adultera: Option<fn(&mut Value)>,
    pub escopo: Option<&'static str>,
    pub expira: i64,
    /// Fala como o BirdID: passe em JSON e resumo em hexadecimal.
    pub como_birdid: bool,
}

impl Default for Jeito {
    fn default() -> Self {
        Self {
            certificado: "certo",
            cpf: json!(CPF),
            quebra: HashMap::new(),
            preso: None,
            demora: Duration::ZERO,
            adultera: None,
            escopo: None,
            expira: 7 * 24 * 3600,
            como_birdid: false,
        }
    }
}

struct Codigo {
    desafio: String,
    volta: String,
    segundos: i64,
}

#[derive(Default)]
pub struct Dentro {
    pub jeito: Jeito,
    /// Os endereços de volta cadastrados.
    pub voltas: Vec<String>,
    /// `método caminho corpo`, na ordem.
    pub pedidos: Vec<String>,
    codigos: HashMap<String, Codigo>,
    passes: Vec<String>,
}

#[derive(Clone)]
pub struct Prestador {
    /// Até `/v0/oauth`, como se cola no painel.
    pub base: String,
    pub d: Arc<Mutex<Dentro>>,
}

fn dos_campos(t: &str) -> HashMap<String, String> {
    let u: nucleo::saida::Url = format!("http://x/?{t}").parse().unwrap();
    u.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect()
}

fn erro(st: u16, nome: &str) -> Response {
    (StatusCode::from_u16(st).unwrap(), Json(json!({ "error": nome }))).into_response()
}

/// RAW: PKCS#1 v1.5 sobre o resumo que veio, sem ver o que foi resumido.
fn assina(resumo: &[u8]) -> Vec<u8> {
    let f = std::env::temp_dir().join(format!("silvea-psc-{}.key", nucleo::novo_id()));
    fs::write(&f, &cadeia().nuvem.chave_pem).unwrap();
    let mut c = Command::new("openssl")
        .args([
            "pkeyutl",
            "-sign",
            "-pkeyopt",
            "rsa_padding_mode:pkcs1",
            "-pkeyopt",
            "digest:sha256",
            "-inkey",
        ])
        .arg(&f)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut c.stdin.take().unwrap(), resumo).unwrap();
    let s = c.wait_with_output().unwrap();
    fs::remove_file(&f).unwrap();
    assert!(s.status.success());
    s.stdout
}

fn de_hexa(t: &str) -> Option<Vec<u8>> {
    (0..t.len()).step_by(2).map(|i| u8::from_str_radix(t.get(i..i + 2)?, 16).ok()).collect()
}

async fn responde(State(p): State<Prestador>, r: Request) -> Response {
    let (c, corpo) = r.into_parts();
    let corpo: Bytes = axum::body::to_bytes(corpo, 1 << 20).await.unwrap();
    let corpo = String::from_utf8(corpo.to_vec()).unwrap();
    let onde = c.uri.path().strip_prefix("/v0/oauth").unwrap_or("fora").to_owned();
    p.d.lock().unwrap().pedidos.push(format!("{} {} {corpo}", c.method, c.uri));
    if p.d.lock().unwrap().jeito.preso == Some(onde.as_str()) {
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
    if onde == "/signature" {
        let demora = p.d.lock().unwrap().jeito.demora;
        tokio::time::sleep(demora).await;
    }
    let mut d = p.d.lock().unwrap();
    if let Some((st, t)) = d.jeito.quebra.get(onde.as_str()) {
        return (StatusCode::from_u16(*st).unwrap(), *t).into_response();
    }
    match (&c.method, onde.as_str()) {
        (&Method::POST, "/token") => token(&mut d, &c.headers, &corpo),
        (&Method::GET, "/certificate-discovery") => certificados(&d, &c.headers),
        (&Method::POST, "/signature") => assinatura(&d, &c.headers, &corpo),
        (&Method::POST, "/revoke") | (&Method::DELETE, "/signature-session-authorization") => {
            d.passes.clear();
            Json(json!({ "revoked": true })).into_response()
        }
        _ => erro(404, "not_found"),
    }
}

fn token(d: &mut Dentro, h: &HeaderMap, corpo: &str) -> Response {
    let tipo = h.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let q: HashMap<String, String> = if d.jeito.como_birdid {
        if tipo != "application/json" {
            return erro(400, "invalid_request");
        }
        serde_json::from_str(corpo).unwrap()
    } else {
        if tipo != "application/x-www-form-urlencoded" {
            return erro(400, "invalid_request");
        }
        dos_campos(corpo)
    };
    let tem = |n: &str| q.get(n).map_or("", String::as_str).to_owned();
    if tem("client_id") != CLIENTE || tem("client_secret") != SEGREDO {
        return erro(401, "invalid_client");
    }
    if tem("grant_type") != "authorization_code" {
        return erro(400, "unsupported_grant_type");
    }
    // Usou, acabou, mesmo que o resto esteja errado.
    let Some(c) = d.codigos.remove(&tem("code")) else { return erro(400, "invalid_grant") };
    let desafio = URL_SAFE_NO_PAD.encode(Sha256::digest(tem("code_verifier")));
    if desafio != c.desafio || tem("redirect_uri") != c.volta {
        return erro(400, "invalid_grant");
    }
    let passe = format!("passe-{}", nucleo::novo_id());
    d.passes.push(passe.clone());
    let mut r = json!({ "access_token": passe, "token_type": "Bearer", "expires_in": c.segundos.min(d.jeito.expira),
        "authorized_identification_type": "CPF", "authorized_identification": d.jeito.cpf });
    if let Some(e) = d.jeito.escopo {
        r["scope"] = json!(e);
    }
    Json(r).into_response()
}

fn entra(d: &Dentro, h: &HeaderMap) -> bool {
    let passe = h.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()?.strip_prefix("Bearer "));
    passe.is_some_and(|p| d.passes.iter().any(|x| x == p))
}

fn certificados(d: &Dentro, h: &HeaderMap) -> Response {
    if !entra(d, h) {
        return erro(401, "invalid_token");
    }
    let pem = &cadeia().nuvem.certificados[d.jeito.certificado];
    Json(json!({ "status": "S", "certificates": [{ "alias": "e-CPF de teste", "certificate": pem }] }))
        .into_response()
}

fn assinatura(d: &Dentro, h: &HeaderMap, corpo: &str) -> Response {
    if !entra(d, h) {
        return erro(401, "invalid_token");
    }
    let v: Value = serde_json::from_str(corpo).unwrap();
    let mut sai = vec![];
    for p in v["hashes"].as_array().unwrap() {
        let t = p["hash"].as_str().unwrap();
        let resumo = if d.jeito.como_birdid { de_hexa(t) } else { STANDARD.decode(t).ok() };
        let Some(resumo) = resumo.filter(|r| r.len() == 32) else { return erro(400, "invalid_request") };
        if p["hash_algorithm"] != SHA256
            || p["signature_format"] != "RAW"
            || p["id"].as_str().is_none_or(str::is_empty)
        {
            return erro(400, "invalid_request");
        }
        sai.push(json!({ "id": p["id"], "raw_signature": STANDARD.encode(assina(&resumo)) }));
    }
    let mut r = json!({ "certificate_alias": v["certificate_alias"], "signatures": sai });
    if let Some(f) = d.jeito.adultera {
        f(&mut r);
    }
    Json(r).into_response()
}

/// Sobe num endereço deste computador. `volta` é o que a Silvea cadastrou nele.
pub async fn sobe(volta: &str) -> Prestador {
    let porta = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let p = Prestador {
        base: format!("http://{}/v0/oauth", porta.local_addr().unwrap()),
        d: Arc::new(Mutex::new(Dentro { voltas: vec![volta.to_owned()], ..Dentro::default() })),
    };
    let rotas = Router::new().fallback(responde).with_state(p.clone());
    tokio::spawn(async move { axum::serve(porta, rotas).await.unwrap() });
    p
}

impl Prestador {
    /// A pessoa no celular: abre a página e diz sim ou não. Devolve para onde o navegador vai, ou o erro que a página
    /// mostra sem mandar ninguém a lugar nenhum.
    pub fn no_celular(&self, vai: &str, sim: bool) -> Result<String, &'static str> {
        let u: Uri = vai.parse().unwrap();
        assert!(vai.starts_with(&format!("{}/authorize?", self.base)), "{vai}");
        let q = dos_campos(u.query().unwrap());
        let tem = |n: &str| q.get(n).map_or("", String::as_str);
        let mut d = self.d.lock().unwrap();
        if tem("client_id") != CLIENTE {
            return Err("invalid_client");
        }
        if !d.voltas.iter().any(|v| v == tem("redirect_uri")) {
            return Err("redirect_uri fora do cadastro");
        }
        assert_eq!((tem("response_type"), tem("scope")), ("code", "signature_session"));
        assert_eq!(tem("code_challenge_method"), "S256");
        assert_eq!((tem("code_challenge").len(), tem("login_hint").len()), (43, 11));
        let segundos = tem("lifetime").parse().unwrap();
        let mut para = format!("{}?state={}", tem("redirect_uri"), tem("state"));
        if sim {
            let codigo = format!("codigo-{}", nucleo::novo_id());
            let _ = write!(para, "&code={codigo}");
            d.codigos.insert(
                codigo,
                Codigo {
                    desafio: tem("code_challenge").to_owned(),
                    volta: tem("redirect_uri").to_owned(),
                    segundos,
                },
            );
        } else {
            para.push_str("&error=user_denied");
        }
        Ok(para)
    }

    pub fn jeito(&self, f: impl FnOnce(&mut Jeito)) {
        f(&mut self.d.lock().unwrap().jeito);
    }

    /// O que chegou num caminho, e quantas vezes.
    pub fn chegou(&self, caminho: &str) -> Vec<String> {
        self.d.lock().unwrap().pedidos.iter().filter(|p| p.contains(caminho)).cloned().collect()
    }

    /// Esquece as autorizações, como quando a pessoa cancela no aplicativo.
    pub fn cancela(&self) {
        self.d.lock().unwrap().passes.clear();
    }
}
