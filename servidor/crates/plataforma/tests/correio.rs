#![allow(clippy::unwrap_used)]
//! Do pedido na tela de entrar até a mensagem na caixa, com um servidor de e-mail de mentira do outro lado.
mod comum;

use std::sync::{Arc, Mutex};

use apoio::Banca;
use axum::http::{StatusCode as S, header};
use comum::{banca, codigo, entra};
use nucleo::{Cargo, senha::embaralha};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

const SENHA: &str = "lagoa clara 82";
const NOVA: &str = "ponte larga 41";

/// Fala o bastante de SMTP para uma mensagem passar. Quem escreve para `recusado@` leva um não.
#[derive(Clone, Default)]
struct Correio {
    porta: u16,
    caixa: Arc<Mutex<Vec<(String, String)>>>,
    senhas: Arc<Mutex<Vec<String>>>,
}

impl Correio {
    async fn abre() -> Self {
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
    fn tira(&self) -> Vec<(String, String)> {
        std::mem::take(&mut *self.caixa.lock().unwrap())
    }
}

/// Liga a conta pelo painel, como a pessoa faz.
async fn liga(b: &Banca, painel: &str, porta: u16) {
    let r = "/plataforma/provedores/email";
    let v = b.pede_cru("painel", Some(painel), "GET", r, None).await.2;
    let c = json!({ "versao": v["versao"], "ligado": true, "remetente": "avisos@silvea.exemplo", "servidor": "127.0.0.1",
        "porta": porta, "usuario": "avisos", "segredo": "segredo-de-mentira-9Z8Y" });
    let (st, _, v) = b.pede_cru("painel", Some(painel), "PUT", r, Some(c)).await;
    assert_eq!(st, S::OK, "{v}");
}

async fn poe_senha(b: &Banca) {
    let h = embaralha(SENHA.into()).await.unwrap();
    sqlx::query("update usuarios set senha_hash = $1").bind(h).execute(&b.dono).await.unwrap();
}
async fn confirmado(b: &Banca) {
    sqlx::query(
        "insert into emails_confirmados (clinica_id, usuario_id, email) select clinica_id, id, email from usuarios",
    )
    .execute(&b.dono)
    .await
    .unwrap();
}
async fn passa(b: &Banca, minutos: i32) {
    sqlx::query(
        "update correio set pedido_em = pedido_em - make_interval(mins => $1), desde = desde - make_interval(mins => $1), \
           proxima_em = proxima_em - make_interval(mins => $1), expira_em = expira_em - make_interval(mins => $1)",
    )
    .bind(minutos)
    .execute(&b.dono)
    .await
    .unwrap();
    sqlx::query("delete from entradas").execute(&b.dono).await.unwrap();
}
async fn esqueci(b: &Banca, slug: &str, email: &str) -> (S, Value) {
    b.pede_com(slug, None, "POST", "/entrar/esqueci", Some(json!({ "email": email }))).await
}
async fn troca(b: &Banca, slug: &str, token: &str, nova: &str) -> (S, Value) {
    b.pede_com(slug, None, "POST", "/entrar/nova-senha", Some(json!({ "token": token, "nova": nova }))).await
}
async fn situacao(b: &Banca) -> Vec<String> {
    sqlx::query_scalar("select situacao from correio order by tipo, email").fetch_all(&b.dono).await.unwrap()
}
/// Os 64 sinais depois de `#nova=`.
fn token(m: &str) -> String {
    m.split("#nova=").nth(1).unwrap().chars().take(64).collect()
}
fn seis(m: &str) -> String {
    m.split("código é ").nth(1).or_else(|| m.split("digo =C3=A9 ").nth(1)).map_or_else(
        || m.split("Subject: ").nth(1).unwrap().chars().filter(char::is_ascii_digit).take(6).collect(),
        |t| t.chars().take(6).collect(),
    )
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_esqueceu_volta_pelo_email(dono: PgPool) {
    let b = banca(dono).await;
    let painel = entra(&b).await;
    let correio = Correio::abre().await;
    liga(&b, &painel, correio.porta).await;
    poe_senha(&b).await;
    confirmado(&b).await;
    assert_eq!(b.pede_com("lumiar", None, "GET", "/clinica", None).await.1["recupera"], true);

    assert_eq!(esqueci(&b, "lumiar", " Gerencia@lumiar.exemplo ").await.0, S::NO_CONTENT);
    assert_eq!(plataforma::manda_ja(&b.app).await.unwrap(), 1);
    assert_eq!(plataforma::manda_ja(&b.app).await.unwrap(), 0, "sai uma vez");
    let caixa = correio.tira();
    assert_eq!(caixa.len(), 1);
    let (para, m) = &caixa[0];
    assert_eq!(para, "gerencia@lumiar.exemplo");
    assert!(m.contains("http://lumiar.localhost:8081/entrar#nova="), "{m}");
    assert!(m.contains("Auto-Submitted: auto-generated") && m.contains("avisos@silvea.exemplo"), "{m}");
    let t = token(m);
    // No banco, só o resumo.
    let guardado: Vec<u8> =
        sqlx::query_scalar("select resumo from correio").fetch_one(&b.dono).await.unwrap();
    assert_eq!(guardado, nucleo::sessao::resume(&t));

    // Não serve ao vizinho, e senha fraca não gasta o link.
    assert_eq!(codigo(&troca(&b, "aroeira", &t, NOVA).await.1), "link_vencido");
    assert_eq!(codigo(&troca(&b, "lumiar", &t, "123").await.1), "senha_fraca");
    let (st, v) = troca(&b, "lumiar", &t, NOVA).await;
    assert_eq!((st, v["email"].as_str()), (S::OK, Some("gerencia@lumiar.exemplo")), "{v}");
    assert_eq!(codigo(&troca(&b, "lumiar", &t, NOVA).await.1), "link_vencido", "serve uma vez");

    // Caiu de toda tela, e a senha de antes não entra.
    assert_eq!(b.pede(0, Cargo::Gerencia, "GET", "/eu", None).await.0, S::UNAUTHORIZED);
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.0, S::OK, "as outras pessoas ficam");
    let entrar = async |s: &str| {
        let c = json!({ "email": "gerencia@lumiar.exemplo", "senha": s });
        b.pede_cru("lumiar", None, "POST", "/entrar", Some(c)).await
    };
    assert_eq!(entrar(SENHA).await.0, S::UNPROCESSABLE_ENTITY);
    let (st, h, _) = entrar(NOVA).await;
    assert!(st == S::NO_CONTENT && h.contains_key(header::SET_COOKIE));
    let n: i64 = sqlx::query_scalar(
        "select count(*) from auditoria where acao = 'recuperou_senha' and usuario_id = $1",
    )
    .bind(b.casas[0].pessoas[&Cargo::Gerencia].id)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(n, 1);
    assert_eq!(correio.senhas.lock().unwrap().len(), 1, "entrou na conta com a senha do cofre");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_nao_existe_ou_nao_confirmou_recebe_a_mesma_resposta_e_nada_sai(dono: PgPool) {
    let b = banca(dono).await;
    let painel = entra(&b).await;
    // Desligado, a tela sabe, a resposta é a mesma e a fila nem começa.
    confirmado(&b).await;
    assert_eq!(b.pede_com("lumiar", None, "GET", "/clinica", None).await.1["recupera"], false);
    assert_eq!(esqueci(&b, "lumiar", "gerencia@lumiar.exemplo").await.0, S::NO_CONTENT);
    assert!(situacao(&b).await.is_empty());

    let correio = Correio::abre().await;
    liga(&b, &painel, correio.porta).await;
    sqlx::query("delete from emails_confirmados where email like 'recepcao%'")
        .execute(&b.dono)
        .await
        .unwrap();
    // Trocou o e-mail depois de confirmar: a prova era do outro.
    sqlx::query("update usuarios set email = 'outro@lumiar.exemplo' where email = 'gerencia@lumiar.exemplo'")
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("update usuarios set ativo = false where email = 'profissional@lumiar.exemplo'")
        .execute(&b.dono)
        .await
        .unwrap();
    passa(&b, 0).await;
    let mut l = vec![];
    for e in [
        "ninguem@x.exemplo",
        "recepcao@lumiar.exemplo",
        "outro@lumiar.exemplo",
        "gerencia@aroeira.exemplo",
        "profissional@lumiar.exemplo",
    ] {
        l.push(esqueci(&b, "lumiar", e).await);
    }
    assert!(l.iter().all(|r| *r == (S::NO_CONTENT, Value::Null)), "{l:?}");
    assert!(situacao(&b).await.is_empty());
    // A rede inteira espera, venha com o e-mail que vier.
    assert_eq!(esqueci(&b, "lumiar", "mais-um@x.exemplo").await.0, S::TOO_MANY_REQUESTS);
    assert_eq!(plataforma::manda_ja(&b.app).await.unwrap(), 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_caixa_de_ninguem_vira_alvo(dono: PgPool) {
    let b = banca(dono).await;
    let painel = entra(&b).await;
    let correio = Correio::abre().await;
    liga(&b, &painel, correio.porta).await;
    confirmado(&b).await;
    let mut primeiro = String::new();
    for i in 0..7 {
        esqueci(&b, "lumiar", "gerencia@lumiar.exemplo").await;
        // O segundo pedido no mesmo minuto não conta.
        esqueci(&b, "lumiar", "gerencia@lumiar.exemplo").await;
        plataforma::manda_ja(&b.app).await.unwrap();
        if i == 0 {
            primeiro = token(&correio.caixa.lock().unwrap()[0].1);
        }
        passa(&b, 2).await;
    }
    let caixa = correio.tira();
    assert_eq!(caixa.len(), 4, "quatro por hora, e basta");
    assert_eq!(codigo(&troca(&b, "lumiar", &primeiro, NOVA).await.1), "link_vencido", "vale só o último");
    let ultimo = token(&caixa[3].1);
    passa(&b, 60).await;
    assert_eq!(codigo(&troca(&b, "lumiar", &ultimo, NOVA).await.1), "link_vencido", "passou do tempo");
    esqueci(&b, "lumiar", "gerencia@lumiar.exemplo").await;
    assert_eq!(plataforma::manda_ja(&b.app).await.unwrap(), 1, "na hora seguinte, pode de novo");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn servico_fora_do_ar_a_mensagem_sai_depois(dono: PgPool) {
    let b = banca(dono).await;
    let painel = entra(&b).await;
    // Uma porta que já foi de alguém e hoje não atende.
    let morta = TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port();
    liga(&b, &painel, morta).await;
    confirmado(&b).await;
    esqueci(&b, "lumiar", "gerencia@lumiar.exemplo").await;
    assert_eq!(plataforma::manda_ja(&b.app).await.unwrap(), 1);
    assert_eq!(situacao(&b).await, ["espera"]);
    assert_eq!(plataforma::manda_ja(&b.app).await.unwrap(), 0, "não insiste na mesma hora");
    let conta =
        async || b.pede_cru("painel", Some(&painel), "GET", "/plataforma/provedores/email", None).await.2;
    let v = conta().await;
    assert_eq!(v["esperando"], 1);
    let e = v["ultimo_erro"].as_str().unwrap().to_owned();
    assert!(e.contains("serviço de e-mail") && !e.contains('@'), "{e}");

    let correio = Correio::abre().await;
    liga(&b, &painel, correio.porta).await;
    passa(&b, 5).await;
    assert_eq!(plataforma::manda_ja(&b.app).await.unwrap(), 1);
    let caixa = correio.tira();
    assert_eq!(caixa.len(), 1);
    assert_eq!(troca(&b, "lumiar", &token(&caixa[0].1), NOVA).await.0, S::OK);
    let v = conta().await;
    assert!(v["ultimo_erro"].is_null() && !v["usado_em"].is_null() && v["esperando"] == 0, "{v}");

    // O que ficou velho não sai mais, e o endereço recusado não é tentado de novo.
    esqueci(&b, "lumiar", "recepcao@lumiar.exemplo").await;
    passa(&b, 61).await;
    assert_eq!(plataforma::manda_ja(&b.app).await.unwrap(), 0);
    sqlx::query(
        "update usuarios set email = 'recusado@lumiar.exemplo' where email = 'profissional@lumiar.exemplo'",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    sqlx::query("update emails_confirmados set email = 'recusado@lumiar.exemplo' where email = 'profissional@lumiar.exemplo'")
        .execute(&b.dono)
        .await
        .unwrap();
    esqueci(&b, "lumiar", "recusado@lumiar.exemplo").await;
    assert_eq!(plataforma::manda_ja(&b.app).await.unwrap(), 1);
    let n: i64 = sqlx::query_scalar("select count(*) from correio where situacao = 'desistiu'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(n, 2);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_servidores_nao_mandam_duas_vezes(dono: PgPool) {
    let b = banca(dono).await;
    let painel = entra(&b).await;
    let correio = Correio::abre().await;
    liga(&b, &painel, correio.porta).await;
    confirmado(&b).await;
    for e in ["gerencia", "recepcao", "profissional"] {
        esqueci(&b, "lumiar", &format!("{e}@lumiar.exemplo")).await;
    }
    let (a, c) = tokio::join!(plataforma::manda_ja(&b.app), plataforma::manda_ja(&b.app));
    assert_eq!(a.unwrap() + c.unwrap(), 3);
    assert_eq!(correio.tira().len(), 3);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_codigo_confirma_o_email_com_a_senha_de_hoje(dono: PgPool) {
    let b = banca(dono).await;
    let painel = entra(&b).await;
    let g = Cargo::Gerencia;
    poe_senha(&b).await;
    let eu = async || b.pede(0, g, "GET", "/eu", None).await.1["usuario"]["email_confirmado"].clone();
    assert_eq!(eu().await, Value::Null, "sem correio, a tela não pede");
    assert_eq!(codigo(&b.pede(0, g, "POST", "/eu/email/codigo", None).await.1), "correio_desligado");

    let correio = Correio::abre().await;
    liga(&b, &painel, correio.porta).await;
    assert_eq!(eu().await, false);
    let manda = async || b.pede(0, g, "POST", "/eu/email/codigo", None).await.0;
    let confirma = async |c: &str, s: &str| {
        b.pede(0, g, "POST", "/eu/email/confirmar", Some(json!({ "codigo": c, "senha": s }))).await
    };
    assert_eq!(codigo(&confirma("123456", SENHA).await.1), "codigo_vencido", "nenhum saiu ainda");
    assert_eq!(manda().await, S::NO_CONTENT);
    assert_eq!(manda().await, S::TOO_MANY_REQUESTS);
    plataforma::manda_ja(&b.app).await.unwrap();
    let caixa = correio.tira();
    assert_eq!(caixa[0].0, "gerencia@lumiar.exemplo");
    let certo = seis(&caixa[0].1);
    assert_eq!(certo.len(), 6, "{}", caixa[0].1);
    let errado = if certo == "000000" { "111111" } else { "000000" };

    // Só o código não basta: a tela pode estar esquecida aberta.
    assert_eq!(codigo(&confirma(&certo, "outra").await.1), "senha_errada");
    for _ in 0..4 {
        assert_eq!(codigo(&confirma(errado, SENHA).await.1), "codigo_errado");
    }
    assert_eq!(codigo(&confirma(errado, SENHA).await.1), "codigo_vencido");
    assert_eq!(codigo(&confirma(&certo, SENHA).await.1), "codigo_vencido", "cinco erros matam o código");
    assert_eq!(eu().await, false);

    passa(&b, 2).await;
    assert_eq!(manda().await, S::NO_CONTENT);
    plataforma::manda_ja(&b.app).await.unwrap();
    let certo = seis(&correio.tira()[0].1);
    // O código de uma pessoa não serve a outra, nem na mesma clínica.
    let c = Some(json!({ "codigo": certo, "senha": SENHA }));
    assert_eq!(
        codigo(&b.pede(0, Cargo::Recepcao, "POST", "/eu/email/confirmar", c.clone()).await.1),
        "codigo_vencido"
    );
    assert_eq!(codigo(&b.pede(1, g, "POST", "/eu/email/confirmar", c).await.1), "codigo_vencido");
    let junto = format!("{} {}", &certo[..3], &certo[3..]);
    assert_eq!(confirma(&junto, SENHA).await.0, S::NO_CONTENT);
    assert_eq!(eu().await, true);
    assert_eq!(codigo(&confirma(&certo, SENHA).await.1), "codigo_vencido", "vale uma vez");
    sqlx::query("update usuarios set email = 'nova@lumiar.exemplo' where email = 'gerencia@lumiar.exemplo'")
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(eu().await, false, "mudou o e-mail, prova de novo");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_segundo_fator_continua_sendo_pedido(dono: PgPool) {
    let b = banca(dono).await;
    let painel = entra(&b).await;
    let correio = Correio::abre().await;
    liga(&b, &painel, correio.porta).await;
    poe_senha(&b).await;
    confirmado(&b).await;
    let r = Cargo::Recepcao;
    let (_, f) = b.pede(0, r, "POST", "/eu/fator", Some(json!({ "senha": SENHA }))).await;
    let c = json!({ "codigo": apoio::codigo_de(&f["segredo"], 0) });
    assert!(b.pede(0, r, "POST", "/eu/fator/confirmar", Some(c)).await.0.is_success());
    esqueci(&b, "lumiar", "recepcao@lumiar.exemplo").await;
    plataforma::manda_ja(&b.app).await.unwrap();
    let t = token(&correio.tira()[0].1);
    assert_eq!(troca(&b, "lumiar", &t, NOVA).await.0, S::OK);
    let c = json!({ "email": "recepcao@lumiar.exemplo", "senha": NOVA });
    let (st, h, v) = b.pede_cru("lumiar", None, "POST", "/entrar", Some(c)).await;
    assert_eq!((st, v["falta"].as_str()), (S::OK, Some("codigo")));
    assert!(!h.contains_key(header::SET_COOKIE));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn suspensa_ainda_troca_a_senha_e_o_painel_prova_o_correio(dono: PgPool) {
    let b = banca(dono).await;
    let painel = entra(&b).await;
    let provar = async || {
        b.pede_cru("painel", Some(&painel), "POST", "/plataforma/provedores/email/provar", Some(json!({})))
            .await
    };
    assert_eq!(codigo(&provar().await.2), "correio_desligado");
    let correio = Correio::abre().await;
    liga(&b, &painel, correio.porta).await;
    let (st, _, v) = provar().await;
    assert_eq!((st, v), (S::OK, json!({ "chegou": true, "erro": null })));
    let (para, m) = correio.tira().remove(0);
    assert_eq!(para, "sofia@silvea.exemplo", "só quem pediu recebe");
    assert!(m.contains("text/plain") && m.contains("text/html"), "{m}");
    assert!(
        m.contains("src=\"http://localhost:8081/correio/teste.jpg\""),
        "imagem do domínio principal: {m}"
    );

    confirmado(&b).await;
    sqlx::query("update clinicas set suspensa = true").execute(&b.dono).await.unwrap();
    b.app.esquece(b.casas[0].id).await;
    assert_eq!(esqueci(&b, "lumiar", "gerencia@lumiar.exemplo").await.0, S::NO_CONTENT);
    plataforma::manda_ja(&b.app).await.unwrap();
    assert_eq!(troca(&b, "lumiar", &token(&correio.tira()[0].1), NOVA).await.0, S::OK);
}
