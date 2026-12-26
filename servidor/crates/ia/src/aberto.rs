//! O jeito de chamar que quase todo fornecedor de modelo aberto aceita: `POST {endereço}/chat/completions`. Serve para
//! DeepSeek, Qwen, Mistral e para um modelo em máquina nossa. Trocar de um para outro é trocar variável de ambiente.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use futures_util::future::BoxFuture;
use reqwest::{Client, StatusCode, Url};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::porta::{Cabeca, Falha, Pergunta, Respondeu};

/// O menor teto entre os que servem: a maior resposta daqui não chega à metade.
const TETO: u32 = 8000;

pub struct Aberto {
    cliente: Client,
    endereco: Url,
    chave: String,
    modelo: String,
    /// O que só este fornecedor entende, como desligar o raciocínio longo.
    mais: Map<String, Value>,
    /// Ele não aceita o formato fechado: o formato vai escrito no pedido.
    sem_formato: AtomicBool,
}

#[derive(Deserialize)]
struct Veio {
    choices: Vec<Escolha>,
    #[serde(default)]
    usage: Gasto,
}
#[derive(Deserialize)]
struct Escolha {
    message: Mensagem,
    finish_reason: Option<String>,
}
#[derive(Deserialize)]
struct Mensagem {
    content: Option<String>,
}
#[derive(Deserialize, Default)]
struct Gasto {
    #[serde(default)]
    prompt_tokens: i64,
    #[serde(default)]
    completion_tokens: i64,
}

impl Aberto {
    /// # Errors
    /// Quando o endereço não serve, ou `mais` não é um objeto JSON.
    pub fn novo(endereco: &str, chave: String, modelo: String, mais: Option<&str>) -> Result<Self, String> {
        let endereco = Url::parse(&format!("{}/chat/completions", endereco.trim_end_matches('/')))
            .map_err(|_| "SILVEA_IA_ENDERECO não é um endereço")?;
        // Sem cadeado, só dentro da própria máquina.
        let daqui = matches!(endereco.host_str(), Some("localhost" | "127.0.0.1"));
        if endereco.scheme() != "https" && !daqui {
            return Err("SILVEA_IA_ENDERECO precisa começar com https".into());
        }
        let mais = match mais {
            Some(t) => serde_json::from_str(t).map_err(|_| "SILVEA_IA_MAIS precisa ser um objeto JSON")?,
            None => Map::new(),
        };
        let cliente = Client::builder()
            .timeout(Duration::from_secs(90))
            .connect_timeout(Duration::from_secs(5))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { cliente, endereco, chave, modelo, mais, sem_formato: AtomicBool::new(false) })
    }

    async fn manda(&self, p: &Pergunta, escrito: bool) -> Result<reqwest::Response, Falha> {
        let (sistema, formato) = if escrito {
            (
                format!(
                    "{}\n\nResponda só com um objeto JSON, sem mais nada, neste JSON Schema:\n{}",
                    p.sistema, p.formato
                ),
                json!({ "type": "json_object" }),
            )
        } else {
            (
                p.sistema.to_owned(),
                json!({ "type": "json_schema", "json_schema": { "name": "resposta", "strict": true, "schema": p.formato } }),
            )
        };
        let mut corpo = self.mais.clone();
        corpo.insert("model".into(), json!(self.modelo));
        corpo.insert("max_tokens".into(), json!(TETO));
        corpo.insert("response_format".into(), formato);
        // O que não muda vem primeiro: o fornecedor guarda o começo e cobra menos por ele.
        corpo.insert(
            "messages".into(),
            json!([{ "role": "system", "content": sistema }, { "role": "user", "content": p.material }]),
        );
        self.cliente.post(self.endereco.clone()).bearer_auth(&self.chave).json(&corpo).send().await.map_err(
            |e| {
                if e.is_timeout() {
                    falhou("demorou", Falha::Ocupado)
                } else {
                    falhou("sem conexão", Falha::Fora)
                }
            },
        )
    }
}

/// O registro leva só o tipo do erro: a mensagem do fornecedor pode repetir o que foi mandado.
fn falhou(tipo: &str, f: Falha) -> Falha {
    tracing::error!(tipo, "a IA não respondeu");
    f
}

/// Modelo aberto às vezes embrulha o JSON em cerca de código.
fn abre(t: &str) -> Option<Value> {
    let t = t.trim();
    let t = t.strip_prefix("```json").or_else(|| t.strip_prefix("```")).unwrap_or(t);
    serde_json::from_str(t.strip_suffix("```").unwrap_or(t).trim()).ok().filter(Value::is_object)
}

impl Cabeca for Aberto {
    fn responde(&self, p: Pergunta) -> BoxFuture<'_, Result<Respondeu, Falha>> {
        Box::pin(async move {
            let escrito = self.sem_formato.load(Ordering::Relaxed);
            let mut r = self.manda(&p, escrito).await?;
            if !escrito && matches!(r.status(), StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY) {
                r = self.manda(&p, true).await?;
                // Só guarda quando o outro jeito serviu: um pedido torto não muda como todos os outros são feitos.
                if r.status().is_success() {
                    self.sem_formato.store(true, Ordering::Relaxed);
                }
            }
            let s = r.status();
            if !s.is_success() {
                let f = if s == StatusCode::TOO_MANY_REQUESTS || s.is_server_error() {
                    Falha::Ocupado
                } else {
                    Falha::Fora
                };
                return Err(falhou(s.as_str(), f));
            }
            let v: Veio = r.json().await.map_err(|_| falhou("resposta torta", Falha::Torto))?;
            let e = v.choices.into_iter().next().ok_or(Falha::Torto)?;
            match e.finish_reason.as_deref() {
                Some("content_filter") => return Err(Falha::Recusou),
                Some("length") => return Err(Falha::Torto),
                _ => {}
            }
            Ok(Respondeu {
                valor: e.message.content.as_deref().and_then(abre).ok_or(Falha::Torto)?,
                entrada: i32::try_from(v.usage.prompt_tokens).unwrap_or(i32::MAX),
                saida: i32::try_from(v.usage.completion_tokens).unwrap_or(i32::MAX),
            })
        })
    }
}

#[cfg(test)]
mod testes {
    use std::sync::{Arc, Mutex};

    use axum::{
        Json, Router,
        extract::State,
        http::{HeaderMap, Uri},
        routing::post,
    };

    use super::*;

    type Ouviu = Arc<Mutex<Vec<(String, Value)>>>;
    type Diz = fn(&Value) -> (StatusCode, Value);

    /// Um fornecedor de mentira nesta máquina.
    async fn fornecedor(diz: Diz) -> (String, Ouviu) {
        let ouviu = Ouviu::default();
        let app = Router::new()
            // Sem `.route(`: quem confere as rotas do sistema lê este arquivo, e esta é só de teste.
            .fallback(post(
                move |State(o): State<Ouviu>, onde: Uri, h: HeaderMap, Json(c): Json<Value>| async move {
                    assert_eq!(onde.path(), "/v1/chat/completions");
                    let chave = h.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("").to_owned();
                    let r = diz(&c);
                    o.lock().unwrap().push((chave, c));
                    (r.0, Json(r.1))
                },
            ))
            .with_state(ouviu.clone());
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let onde = format!("http://{}/v1/", l.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(l, app).await });
        (onde, ouviu)
    }
    fn certo(texto: &str, fim: &str) -> (StatusCode, Value) {
        let v = json!({ "choices": [{ "message": { "content": texto }, "finish_reason": fim }], "usage": { "prompt_tokens": 900, "completion_tokens": 40 } });
        (StatusCode::OK, v)
    }
    fn pergunta() -> Pergunta {
        Pergunta { sistema: "Leia.", material: "Frase: oi".into(), formato: json!({ "type": "object" }) }
    }
    /// O mesmo passo de `do_ambiente`.
    #[allow(deprecated)]
    fn cofre() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    fn cabeca(onde: &str, mais: Option<&str>) -> Aberto {
        cofre();
        Aberto::novo(onde, "chave-de-mentira".into(), "um-modelo".into(), mais).unwrap()
    }

    #[tokio::test]
    async fn pede_com_formato_fechado_e_conta_o_gasto() {
        let (onde, ouviu) = fornecedor(|_| certo("{\"fala\":\"oi\"}", "stop")).await;
        let r =
            cabeca(&onde, Some(r#"{"thinking":{"type":"disabled"}}"#)).responde(pergunta()).await.unwrap();
        assert_eq!((r.valor, r.entrada, r.saida), (json!({ "fala": "oi" }), 900, 40));
        let o = ouviu.lock().unwrap();
        assert_eq!(o[0].0, "Bearer chave-de-mentira");
        assert_eq!(o[0].1["response_format"]["type"], "json_schema");
        assert_eq!(o[0].1["thinking"]["type"], "disabled");
        assert_eq!(o[0].1["messages"][1]["content"], "Frase: oi");
    }

    #[tokio::test]
    async fn quem_nao_aceita_formato_recebe_ele_escrito_e_so_erra_uma_vez() {
        let (onde, ouviu) = fornecedor(|c| {
            if c["response_format"]["type"] == "json_schema" {
                return (StatusCode::BAD_REQUEST, json!({}));
            }
            certo("```json\n{\"fala\":\"oi\"}\n```", "stop")
        })
        .await;
        let c = cabeca(&onde, None);
        for _ in 0..2 {
            assert_eq!(c.responde(pergunta()).await.unwrap().valor, json!({ "fala": "oi" }));
        }
        let o = ouviu.lock().unwrap();
        assert_eq!(o.len(), 3);
        assert!(o[2].1["messages"][0]["content"].as_str().unwrap().contains("JSON Schema"));
    }

    #[tokio::test]
    async fn cada_falha_tem_o_seu_nome() {
        let casos: [(Diz, Falha); 6] = [
            (|_| (StatusCode::TOO_MANY_REQUESTS, json!({})), Falha::Ocupado),
            (|_| (StatusCode::UNAUTHORIZED, json!({})), Falha::Fora),
            (|_| (StatusCode::BAD_REQUEST, json!({})), Falha::Fora),
            (|_| certo("{\"fala\":", "length"), Falha::Torto),
            (|_| certo("", "content_filter"), Falha::Recusou),
            // O fornecedor pode devolver só espaços quando não consegue.
            (|_| certo("   ", "stop"), Falha::Torto),
        ];
        for (diz, esperada) in casos {
            let (onde, _) = fornecedor(diz).await;
            assert_eq!(cabeca(&onde, None).responde(pergunta()).await.unwrap_err(), esperada);
        }
    }

    #[test]
    fn endereco_sem_cadeado_so_nesta_maquina() {
        cofre();
        let n = |u: &str, m: Option<&str>| Aberto::novo(u, "c".into(), "m".into(), m).is_ok();
        assert!(n("https://ia.exemplo/v1", None) && n("http://localhost:9000/v1", None));
        assert!(
            !n("http://ia.exemplo/v1", None) && !n("nada", None) && !n("https://ia.exemplo", Some("[1]"))
        );
    }
}
