//! A conversa do DOC-ICP-17.01, seção 6.4: OAuth 2.0 com PKCE, escopo `signature_session` e assinatura RAW.

use std::{collections::HashMap, time::Duration};

use axum::http::{HeaderMap, HeaderValue, header};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use nucleo::{
    App, Erro, Resposta,
    saida::{Falha, Method, Pedido, Url, Veio, manda},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::{Jeito, Ligado, Tropeco};

pub const JEITO: Jeito =
    Jeito { resumo: |r| STANDARD.encode(r), passe_em_json: false, solta: None, por_vez: 20 };

/// Deixa assinar várias vezes enquanto durar. O padrão do padrão é só dizer quem é, que não assina nada.
const ESCOPO: &str = "signature_session";
const SHA256: &str = "2.16.840.1.101.3.4.2.1";
const PRAZO: Duration = Duration::from_secs(12);
/// Nenhuma resposta do padrão chega perto disto.
const LE: usize = 256 * 1024;

/// O que vai na ida ao prestador.
pub struct Ida<'a> {
    pub volta: &'a str,
    pub estado: &'a str,
    pub verifica: &'a str,
    pub segundos: i64,
    pub cpf: &'a str,
}

/// O passe que a autorização deu.
pub struct Passe {
    pub texto: Zeroizing<String>,
    pub segundos: i64,
}

pub struct Achado {
    pub apelido: String,
    pub pem: String,
}

pub struct ParaAssinar {
    pub resumo: [u8; 32],
    /// O que a pessoa vê no histórico do aplicativo dela. Nunca nome, título nem nada do papel.
    pub rotulo: String,
}

/// Endereço do outro lado, com o caminho no fim.
fn em(l: &Ligado, caminho: &str) -> Result<Url, Tropeco> {
    format!("{}{caminho}", l.endereco).parse().map_err(|_| Tropeco::Fora)
}

fn falhou(f: Falha) -> Tropeco {
    if f == Falha::Demorou { Tropeco::Demorou } else { Tropeco::Fora }
}

fn cabecalhos(tipo: Option<&'static str>, passe: Option<&str>) -> Result<HeaderMap, Tropeco> {
    let mut h = HeaderMap::new();
    h.insert(header::ACCEPT, HeaderValue::from_static("application/json"));
    if let Some(t) = tipo {
        h.insert(header::CONTENT_TYPE, HeaderValue::from_static(t));
    }
    if let Some(p) = passe {
        let mut v = HeaderValue::from_str(&format!("Bearer {p}")).map_err(|_| Tropeco::Estranho)?;
        v.set_sensitive(true);
        h.insert(header::AUTHORIZATION, v);
    }
    Ok(h)
}

fn de_dentro<T: for<'a> Deserialize<'a>>(v: &Veio) -> Result<T, Tropeco> {
    serde_json::from_slice(&v.corpo).map_err(|_| Tropeco::Estranho)
}

/// O erro, pelo número e pelo nome que o padrão dá.
fn recusou(v: &Veio) -> Tropeco {
    let nome = serde_json::from_slice::<Value>(&v.corpo).ok();
    let nome = nome.as_ref().and_then(|j| j["error"].as_str()).unwrap_or_default();
    match (v.status, nome) {
        (_, "invalid_client" | "unauthorized_client") => Tropeco::Credencial,
        (500.., _) => Tropeco::Fora,
        (429, _) => Tropeco::Demorou,
        _ => Tropeco::Recusou,
    }
}

/// O número do CPF pode vir como número, e aí perde os zeros do começo.
fn so_numeros(v: &Value, casas: usize) -> String {
    let t = v.as_str().map_or_else(|| v.to_string(), str::to_owned);
    let t: String = t.chars().filter(char::is_ascii_digit).collect();
    format!("{t:0>casas$}")
}

#[derive(Deserialize)]
struct PasseVeio {
    access_token: String,
    #[serde(default)]
    token_type: Option<String>,
    expires_in: Value,
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    authorized_identification_type: Option<String>,
    #[serde(default)]
    authorized_identification: Value,
}

#[derive(Deserialize)]
struct Assinadas {
    signatures: Vec<Assinada>,
}
#[derive(Deserialize)]
struct Assinada {
    id: Value,
    raw_signature: String,
}

/// Para onde a pessoa volta: um endereço só para todas as clínicas, porque é ele que se cadastra no prestador.
#[must_use]
pub fn volta_em(app: &App, h: &HeaderMap) -> String {
    format!("{}/api/v1/nuvem/volta", da_casa(app, h, None))
}

/// `https://<casa>.<domínio>`, ou só o domínio. A porta de quem pediu só vale em desenvolvimento.
#[must_use]
pub fn da_casa(app: &App, h: &HeaderMap, casa: Option<&str>) -> String {
    let seguro = app.config.cookie_seguro;
    let porta = h
        .get(header::HOST)
        .filter(|_| !seguro)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit_once(':'))
        .map(|(_, p)| p)
        .filter(|p| (1..6).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
        .map(|p| format!(":{p}"))
        .unwrap_or_default();
    let letra = if seguro { "s" } else { "" };
    let antes = casa.map(|c| format!("{c}.")).unwrap_or_default();
    format!("http{letra}://{antes}{}{porta}", app.config.dominio_base)
}

impl Ligado {
    /// A página do prestador em que a pessoa autoriza.
    ///
    /// # Errors
    /// Endereço que não se monta.
    pub fn ida(&self, i: &Ida<'_>) -> Resposta<String> {
        let mut u = em(self, "/authorize").map_err(|_| Erro::Interno("endereço do prestador".into()))?;
        u.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &self.cliente)
            .append_pair("redirect_uri", i.volta)
            .append_pair("state", i.estado)
            .append_pair("lifetime", &i.segundos.to_string())
            .append_pair("scope", ESCOPO)
            .append_pair("code_challenge", &URL_SAFE_NO_PAD.encode(Sha256::digest(i.verifica)))
            .append_pair("code_challenge_method", "S256")
            .append_pair("login_hint", i.cpf);
        Ok(u.into())
    }

    async fn pede_passe(
        &self,
        app: &App,
        codigo: &str,
        verifica: &str,
        volta: &str,
    ) -> Result<Veio, Tropeco> {
        let campos: HashMap<&str, &str> = HashMap::from([
            ("grant_type", "authorization_code"),
            ("client_id", self.cliente.as_str()),
            ("client_secret", self.segredo.as_str()),
            ("code", codigo),
            ("redirect_uri", volta),
            ("code_verifier", verifica),
        ]);
        let (tipo, corpo) = if self.qual.jeito.passe_em_json {
            ("application/json", serde_json::to_vec(&campos).map_err(|_| Tropeco::Estranho)?)
        } else {
            // O mesmo jeito de escrever da pergunta de um endereço.
            let mut u = em(self, "/token")?;
            u.query_pairs_mut().extend_pairs(campos.iter());
            ("application/x-www-form-urlencoded", u.query().unwrap_or_default().as_bytes().to_vec())
        };
        let p = Pedido {
            metodo: Method::POST,
            cabecalhos: cabecalhos(Some(tipo), None)?,
            corpo,
            prazo: PRAZO,
            le: LE,
        };
        manda(app, em(self, "/token")?, p).await.map_err(falhou)
    }

    /// Troca o código da volta pelo passe. Confere que ele assina, e que é da pessoa deste CPF.
    ///
    /// # Errors
    /// O que o prestador disse, ou resposta que não é a do padrão.
    pub async fn troca(
        &self,
        app: &App,
        codigo: &str,
        verifica: &str,
        volta: &str,
        cpf: &str,
    ) -> Result<Result<Passe, OutroDono>, Tropeco> {
        let v = self.pede_passe(app, codigo, verifica, volta).await?;
        if !v.certo() {
            return Err(recusou(&v));
        }
        let p: PasseVeio = de_dentro(&v)?;
        let segundos = p.expires_in.as_i64().or_else(|| p.expires_in.as_str()?.parse().ok()).unwrap_or(0);
        let serve = (1..=4096).contains(&p.access_token.len())
            && p.token_type.is_none_or(|t| t.eq_ignore_ascii_case("bearer"))
            // Só vem quando é diferente do que se pediu. Passe que só diz quem é não assina.
            && p.scope.is_none_or(|e| e.split_whitespace().any(|e| e == ESCOPO))
            && segundos > 0;
        if !serve {
            return Err(Tropeco::Estranho);
        }
        let de_pessoa = p.authorized_identification_type.is_none_or(|t| t.eq_ignore_ascii_case("cpf"));
        let mesmo =
            p.authorized_identification.is_null() || so_numeros(&p.authorized_identification, 11) == cpf;
        if !de_pessoa || !mesmo {
            return Ok(Err(OutroDono));
        }
        Ok(Ok(Passe { texto: Zeroizing::new(p.access_token), segundos }))
    }

    /// A credencial serve? Troca um código que não existe: quem reconhece a Silvea recusa o código, e não a Silvea.
    ///
    /// # Errors
    /// O motivo.
    pub async fn prova(&self, app: &App, volta: &str) -> Result<(), Tropeco> {
        let v = self.pede_passe(app, "prova-da-silvea", &"0".repeat(64), volta).await?;
        match recusou(&v) {
            _ if v.certo() => Err(Tropeco::Estranho),
            Tropeco::Recusou if v.status != 401 && v.status != 403 && v.status != 404 => Ok(()),
            Tropeco::Recusou if v.status == 404 => Err(Tropeco::Estranho),
            Tropeco::Recusou => Err(Tropeco::Credencial),
            t => Err(t),
        }
    }

    /// Os certificados que esta autorização alcança.
    ///
    /// # Errors
    /// O que o prestador disse.
    pub async fn certificados(&self, app: &App, passe: &str) -> Result<Vec<Achado>, Tropeco> {
        #[derive(Deserialize)]
        struct Um {
            #[serde(default)]
            alias: String,
            certificate: String,
        }
        #[derive(Deserialize)]
        struct Todos {
            #[serde(default)]
            certificates: Vec<Um>,
        }
        let p = Pedido {
            metodo: Method::GET,
            cabecalhos: cabecalhos(None, Some(passe))?,
            corpo: vec![],
            prazo: PRAZO,
            le: LE,
        };
        let v = manda(app, em(self, "/certificate-discovery")?, p).await.map_err(falhou)?;
        match v.status {
            200..300 => {}
            401 | 403 => return Err(Tropeco::Acabou),
            _ => return Err(recusou(&v)),
        }
        let t: Todos = de_dentro(&v)?;
        Ok(t.certificates.into_iter().map(|u| Achado { apelido: u.alias, pem: u.certificate }).collect())
    }

    /// Assina os resumos, na ordem. Ou vêm todas as assinaturas, ou nenhuma. Quem recebe ainda confere cada uma contra o
    /// certificado: o que o prestador diz não basta.
    ///
    /// # Errors
    /// O que o prestador disse. Nada é tentado de novo sozinho.
    pub async fn assina(
        &self,
        app: &App,
        passe: &str,
        apelido: &str,
        l: &[ParaAssinar],
    ) -> Result<Vec<Vec<u8>>, Tropeco> {
        let mut sai = Vec::with_capacity(l.len());
        for parte in l.chunks(self.qual.jeito.por_vez) {
            let resumos: Vec<Value> = parte
                .iter()
                .enumerate()
                .map(|(n, p)| {
                    json!({ "id": (n + 1).to_string(), "alias": p.rotulo, "hash": (self.qual.jeito.resumo)(&p.resumo),
                        "hash_algorithm": SHA256, "signature_format": "RAW" })
                })
                .collect();
            let mut corpo = json!({ "hashes": resumos });
            if !apelido.is_empty() {
                corpo["certificate_alias"] = json!(apelido);
            }
            let p = Pedido {
                metodo: Method::POST,
                cabecalhos: cabecalhos(Some("application/json"), Some(passe))?,
                corpo: corpo.to_string().into_bytes(),
                prazo: PRAZO,
                le: LE,
            };
            let v = manda(app, em(self, "/signature")?, p).await.map_err(falhou)?;
            match v.status {
                200..300 => {}
                401 | 403 => return Err(Tropeco::Acabou),
                _ => return Err(recusou(&v)),
            }
            let a: Assinadas = de_dentro(&v)?;
            if a.signatures.len() != parte.len() {
                return Err(Tropeco::Estranho);
            }
            for n in 1..=parte.len() {
                let id = n.to_string();
                let a = a.signatures.iter().find(|a| so_numeros(&a.id, 1) == id).ok_or(Tropeco::Estranho)?;
                // Há quem quebre a linha do base64.
                let t: String = a.raw_signature.split_whitespace().collect();
                sai.push(STANDARD.decode(t).map_err(|_| Tropeco::Estranho)?);
            }
        }
        Ok(sai)
    }

    /// Devolve a autorização antes da hora, se ele diz como. Daqui o passe já saiu: isto só apressa o outro lado.
    pub async fn solta(&self, app: &App, passe: &str) {
        let Some(s) = self.qual.jeito.solta.map(|f| f(passe)) else { return };
        let (Ok(u), Ok(cabecalhos)) =
            (em(self, s.caminho), cabecalhos(s.corpo.as_ref().map(|_| "application/json"), Some(passe)))
        else {
            return;
        };
        let corpo = s.corpo.map(|c| c.to_string().into_bytes()).unwrap_or_default();
        let _ = manda(app, u, Pedido { metodo: s.metodo, cabecalhos, corpo, prazo: PRAZO, le: 0 }).await;
    }
}

/// A autorização é de outra pessoa, ou de empresa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OutroDono;

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cpf_que_veio_sem_os_zeros() {
        assert_eq!(so_numeros(&json!(1_144_477_735_i64), 11), "01144477735");
        assert_eq!(so_numeros(&json!("011.444.777-35"), 11), "01144477735");
    }

    #[test]
    fn o_desafio_e_o_do_exemplo_da_rfc_7636() {
        let v = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(URL_SAFE_NO_PAD.encode(Sha256::digest(v)), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }
}
