//! A caixa de e-mail de mentira, do outro lado do carteiro.
use std::sync::{Arc, Mutex};

use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::senha::embaralha;
use serde_json::json;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

pub const SENHA: &str = "lagoa clara 82";

/// Fala o bastante de SMTP para uma mensagem passar. Quem escreve para `recusado@` leva um não.
#[derive(Clone, Default)]
pub struct Correio {
    pub porta: u16,
    pub caixa: Arc<Mutex<Vec<(String, String)>>>,
    pub senhas: Arc<Mutex<Vec<String>>>,
}

impl Correio {
    pub async fn abre() -> Self {
        let porta = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let c = Self { porta: porta.local_addr().unwrap().port(), ..Self::default() };
        let eu = c.clone();
        tokio::spawn(async move {
            while let Ok((s, _)) = porta.accept().await {
                let eu = eu.clone();
                tokio::spawn(async move { eu.conversa(s).await });
            }
        });
        c
    }
    async fn conversa(&self, s: tokio::net::TcpStream) {
        let (le, mut fala) = s.into_split();
        let mut l = BufReader::new(le).lines();
        let mut para = String::new();
        fala.write_all(b"220 mentira\r\n").await.unwrap();
        while let Ok(Some(t)) = l.next_line().await {
            let r: &[u8] = match t.split([' ', ':']).next().unwrap_or("") {
                "EHLO" => b"250-mentira\r\n250-8BITMIME\r\n250 AUTH PLAIN\r\n",
                "AUTH" => {
                    self.senhas.lock().unwrap().push(t.clone());
                    b"235 entrou\r\n"
                }
                "RCPT" if t.contains("recusado@") => b"550 nao existe\r\n",
                "RCPT" => {
                    para = t.split(['<', '>']).nth(1).unwrap().to_owned();
                    b"250 certo\r\n"
                }
                "DATA" => {
                    fala.write_all(b"354 manda\r\n").await.unwrap();
                    let mut m = String::new();
                    while let Ok(Some(t)) = l.next_line().await {
                        if t == "." {
                            break;
                        }
                        m.push_str(&t);
                        m.push('\n');
                    }
                    // Desfaz a quebra e o `=3D` de quem manda acento por e-mail.
                    let m = m.replace("=\n", "").replace("=3D", "=");
                    self.caixa.lock().unwrap().push((para.clone(), m));
                    b"250 recebida\r\n"
                }
                "QUIT" => b"221 ate\r\n",
                _ => b"250 certo\r\n",
            };
            fala.write_all(r).await.unwrap();
        }
    }
    pub fn tira(&self) -> Vec<(String, String)> {
        std::mem::take(&mut *self.caixa.lock().unwrap())
    }
}

/// Liga a conta pelo painel, como a pessoa faz.
pub async fn liga(b: &Banca, painel: &str, porta: u16) {
    let r = "/plataforma/provedores/email";
    let v = b.pede_cru("painel", Some(painel), "GET", r, None).await.2;
    let c = json!({ "versao": v["versao"], "ligado": true, "remetente": "avisos@silvea.exemplo", "servidor": "127.0.0.1",
        "porta": porta, "usuario": "avisos", "segredo": "segredo-de-mentira-9Z8Y" });
    let (st, _, v) = b.pede_cru("painel", Some(painel), "PUT", r, Some(c)).await;
    assert_eq!(st, S::OK, "{v}");
}

pub async fn poe_senha(b: &Banca) {
    let h = embaralha(SENHA.into()).await.unwrap();
    sqlx::query("update usuarios set senha_hash = $1").bind(h).execute(&b.dono).await.unwrap();
}
pub async fn confirmado(b: &Banca) {
    sqlx::query(
        "insert into emails_confirmados (clinica_id, usuario_id, email) select clinica_id, id, email from usuarios",
    )
    .execute(&b.dono)
    .await
    .unwrap();
}

/// Qual das dezenove é: a imagem do alto é uma só para cada.
pub fn qual(m: &str) -> String {
    let nome = |t: &str| t.split(['.', '"']).next().unwrap_or("").to_owned();
    m.split("/correio/").skip(1).map(nome).find(|n| n != "gota").unwrap_or_default()
}

/// O texto como a pessoa lê, com os acentos no lugar.
pub fn lido(m: &str) -> String {
    let (b, mut r, mut i) = (m.as_bytes(), vec![], 0);
    while i < b.len() {
        let par = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).filter(|_| b[i] == b'=');
        if let Some(n) = par.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            r.push(n);
            i += 3;
        } else {
            r.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&r).into_owned()
}
