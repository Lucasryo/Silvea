//! Para onde o alerta sai: um canal do Slack, do Discord ou qualquer endereço que receba JSON. O aviso diz o que foi e
//! aponta para o painel. Nunca leva nome de clínica.
//!
//! O endereço é escolha de uma pessoa, então o servidor não confia nele: só https, só rede pública, sem seguir desvio,
//! e fala com o mesmo número de rede que conferiu.

use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    erro::{Caminho, Corpo},
    novo_id,
};
use reqwest::Url;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::{historia, medido},
    quem::{Opera, Quem},
};

const PRAZO: Duration = Duration::from_secs(6);

#[derive(sqlx::FromRow)]
pub struct Aviso {
    pub id: Uuid,
    pub regra: String,
    pub nivel: String,
    pub titulo: String,
    pub texto: String,
    pub fechou: bool,
    pub minutos: i64,
}

#[derive(sqlx::FromRow)]
struct Canal {
    id: Uuid,
    tipo: String,
    nivel: String,
    segredo: Vec<u8>,
}

fn assunto(id: Uuid) -> String {
    format!("canal/{id}")
}

fn publico(ip: IpAddr) -> bool {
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

/// Em máquina de quem desenvolve o canal pode ser o próprio computador.
fn solto(casa: &Casa) -> bool {
    !casa.app.config.cookie_seguro
}

fn le_endereco(t: &str, solto: bool) -> Resposta<Url> {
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
async fn acha(u: &Url, solto: bool) -> Result<SocketAddr, &'static str> {
    let host = u.host_str().unwrap_or_default().trim_matches(['[', ']']);
    let porta = u.port_or_known_default().unwrap_or(443);
    let mut l = tokio::time::timeout(PRAZO, tokio::net::lookup_host((host, porta)))
        .await
        .map_err(|_| "o endereço não foi encontrado")?
        .map_err(|_| "o endereço não foi encontrado")?;
    l.find(|s| solto || publico(s.ip())).ok_or("o endereço não é da internet aberta")
}

fn corpo(tipo: &str, a: &Aviso, base: &str) -> Value {
    let painel = format!("https://painel.{base}/plataforma/#alertas/{}", a.id);
    let texto = if a.fechou {
        format!("Resolvido, depois de {} minutos: {}\n{painel}", a.minutos.max(1), a.titulo)
    } else {
        let grave = if a.nivel == "mal" { "Precisa de alguém agora" } else { "Para olhar hoje" };
        format!("{grave}: {}\n{}\n{painel}", a.titulo, a.texto)
    };
    match tipo {
        "slack" => json!({ "text": texto }),
        "discord" => json!({ "content": texto, "allowed_mentions": { "parse": [] } }),
        _ => json!({ "text": texto, "titulo": a.titulo, "texto": a.texto, "nivel": a.nivel, "regra": a.regra,
            "situacao": if a.fechou { "resolvido" } else { "aberto" }, "incidente": a.id, "painel": painel }),
    }
}

async fn fala(casa: &Casa, c: &Canal, corpo: &Value) -> Result<(), String> {
    let endereco = casa
        .app
        .cofre()
        .and_then(|k| k.abre(&assunto(c.id), &c.segredo))
        .map_err(|_| "o endereço não abriu")?;
    let endereco = String::from_utf8(endereco).map_err(|_| "o endereço não abriu")?;
    let u = le_endereco(&endereco, solto(casa)).map_err(|_| "o endereço não serve")?;
    let onde = acha(&u, solto(casa)).await?;
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let cliente = reqwest::Client::builder()
        .timeout(PRAZO)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .resolve(u.host_str().unwrap_or_default(), onde)
        .build()
        .map_err(|_| "o servidor não montou o pedido")?;
    match cliente.post(u).json(corpo).send().await {
        Ok(r) if r.status().is_success() => Ok(()),
        Ok(r) => Err(format!("o canal respondeu {}", r.status().as_u16())),
        Err(e) if e.is_timeout() => Err("o canal não respondeu a tempo".into()),
        Err(_) => Err("não deu para falar com o canal".into()),
    }
}

async fn anota(casa: &Casa, id: Uuid, r: &Result<(), String>) -> Resposta<()> {
    sqlx::query("update plataforma_canais set ultimo_em = now(), ultimo_erro = left($2, 200) where id = $1")
        .bind(id)
        .bind(r.as_ref().err())
        .execute(&casa.banco)
        .await?;
    Ok(())
}

/// Cada canal recebe o que pediu. Um que não responde não atrasa os outros nem derruba quem chamou.
pub async fn manda(casa: &Casa, avisos: &[Aviso]) -> Resposta<()> {
    let canais: Vec<Canal> =
        sqlx::query_as("select id, tipo, nivel, segredo from plataforma_canais where ativo order by id")
            .fetch_all(&casa.banco)
            .await?;
    let base = &casa.app.config.dominio_base;
    for c in &canais {
        // Muita coisa de uma vez vira ruído: as primeiras contam, e o painel tem todas.
        for a in avisos.iter().filter(|a| c.nivel == "olhar" || a.nivel == "mal").take(5) {
            let r = fala(casa, c, &corpo(&c.tipo, a, base)).await;
            anota(casa, c.id, &r).await?;
            if r.is_err() {
                break;
            }
        }
    }
    Ok(())
}

pub async fn lista(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let l: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select id, nome, tipo, dica, nivel, ativo, ultimo_em, ultimo_erro, versao \
           from plataforma_canais order by nome) x",
    )
    .fetch_one(&casa.banco)
    .await?;
    Ok(Json(json!({ "itens": l })))
}

#[derive(Deserialize)]
pub struct Novo {
    nome: String,
    tipo: String,
    endereco: String,
    nivel: String,
}

fn confere_nivel(n: &str) -> Resposta<()> {
    if matches!(n, "mal" | "olhar") {
        Ok(())
    } else {
        Err(Erro::invalido("nivel_desconhecido", "Escolha o que o canal recebe."))
    }
}

pub async fn cria(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let nome = medido(&n.nome, 2, 60, "Nome")?;
    confere_nivel(&n.nivel)?;
    if !matches!(n.tipo.as_str(), "slack" | "discord" | "outro") {
        return Err(Erro::invalido("tipo_desconhecido", "Escolha o tipo do canal."));
    }
    let u = le_endereco(&n.endereco, solto(&casa))?;
    acha(&u, solto(&casa))
        .await
        .map_err(|e| Erro::invalido("endereco_invalido", format!("Não serve: {e}.")))?;
    let texto = u.as_str();
    let fim: String = texto.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    let dica: String =
        format!("{}, termina em {fim}", u.host_str().unwrap_or_default()).chars().take(120).collect();
    let id = novo_id();
    let mut tx = casa.tx().await?;
    sqlx::query("insert into plataforma_canais (id, nome, tipo, segredo, dica, nivel) values ($1, $2, $3, $4, $5, $6)")
        .bind(id)
        .bind(&nome)
        .bind(&n.tipo)
        .bind(casa.app.cofre()?.fecha(&assunto(id), texto.as_bytes())?)
        .bind(&dica)
        .bind(&n.nivel)
        .execute(&mut *tx)
        .await?;
    historia(&mut tx, &q, "pos_canal", None, json!({ "nome": nome })).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

#[derive(Deserialize)]
pub struct Muda {
    versao: i32,
    ativo: Option<bool>,
    nivel: Option<String>,
}

pub async fn muda(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Muda>,
) -> Resposta<StatusCode> {
    if let Some(n) = &m.nivel {
        confere_nivel(n)?;
    }
    let mut tx = casa.tx().await?;
    let nome: Option<String> = sqlx::query_scalar(
        "update plataforma_canais set ativo = coalesce($3, ativo), nivel = coalesce($4, nivel), versao = versao + 1 \
         where id = $1 and versao = $2 returning nome",
    )
    .bind(id)
    .bind(m.versao)
    .bind(m.ativo)
    .bind(&m.nivel)
    .fetch_optional(&mut *tx)
    .await?;
    let nome = nome.ok_or(Erro::VersaoAntiga)?;
    historia(&mut tx, &q, "mudou_canal", None, json!({ "nome": nome, "ativo": m.ativo, "nivel": m.nivel }))
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn tira(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    let mut tx = casa.tx().await?;
    let nome: Option<String> =
        sqlx::query_scalar("delete from plataforma_canais where id = $1 returning nome")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    historia(&mut tx, &q, "tirou_canal", None, json!({ "nome": nome.ok_or(Erro::NaoEncontrado)? })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Manda um aviso de mentira, para saber se chega antes de precisar.
pub async fn prova(
    State(casa): State<Casa>,
    Opera(_q): Opera,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    let c: Canal = sqlx::query_as("select id, tipo, nivel, segredo from plataforma_canais where id = $1")
        .bind(id)
        .fetch_optional(&casa.banco)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let texto = "Este é um teste do painel da Silvea. Se você está lendo, os alertas chegam aqui.";
    let v = match c.tipo.as_str() {
        "discord" => json!({ "content": texto }),
        _ => json!({ "text": texto }),
    };
    let r = fala(&casa, &c, &v).await;
    anota(&casa, id, &r).await?;
    Ok(Json(json!({ "chegou": r.is_ok(), "erro": r.err() })))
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

    #[test]
    fn o_aviso_diz_o_que_foi_e_aponta_o_painel() {
        let a = Aviso {
            id: novo_id(),
            regra: "falhas".into(),
            nivel: "mal".into(),
            titulo: "Muitos pedidos falhando".into(),
            texto: "9 de 100.".into(),
            fechou: false,
            minutos: 0,
        };
        let v = corpo("slack", &a, "silvea.exemplo");
        let t = v["text"].as_str().unwrap();
        assert!(
            t.starts_with("Precisa de alguém agora: Muitos")
                && t.contains("https://painel.silvea.exemplo/plataforma/#alertas/"),
            "{t}"
        );
        assert_eq!(corpo("outro", &Aviso { fechou: true, minutos: 12, ..a }, "x")["situacao"], "resolvido");
    }
}
