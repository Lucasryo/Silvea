//! O carteiro: manda o link da senha nova e o código que confirma o e-mail. Mora aqui porque só este papel do banco
//! alcança a conta de e-mail da Silvea; da clínica ele sabe o endereço da casa e o de quem pediu, e mais nada.
//!
//! O segredo nasce na hora de mandar. No banco fica o resumo, gravado antes de a mensagem sair e com a transação já
//! fechada: rede lenta não segura conexão, e o que chegou na caixa da pessoa sempre vale. Tentou de novo, o segredo é
//! outro, e o de antes para de valer.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use axum::{Json, extract::State};
use lettre::{
    Address, Message,
    message::{
        Mailbox, MultiPart,
        header::{HeaderName, HeaderValue},
    },
    transport::smtp::{
        authentication::{Credentials, Mechanism},
        client::{AsyncSmtpConnection, TlsParameters},
        extension::ClientId,
    },
};
use nucleo::{
    App, Erro, Resposta,
    correio::{CODIGO_MIN, LINK_MIN, resume_codigo},
    erro::Caminho,
    novo_id,
    saida::{self, solto},
    sessao::novo_token,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use time::{
    OffsetDateTime,
    macros::{format_description, offset},
};
use uuid::Uuid;

use crate::{
    Casa, avisos,
    cartas::{Carta, Silvea},
    provedores::{SEGREDO, so_email},
    quem::Manda,
};

const PAUSA: Duration = Duration::from_secs(3);
/// Cada resposta do outro lado, e a conversa inteira. Quatro conversas cabem no tempo que a fila dá a quem pegou.
const PRAZO: Duration = Duration::from_secs(10);
const CONVERSA: Duration = Duration::from_secs(40);
pub(crate) const JUNTOS: i32 = 4;
/// De quanto em quanto se olha o que o dia trouxe: a mensalidade perto e o horário de amanhã.
const PREPARA: Duration = Duration::from_secs(600);

#[derive(Deserialize)]
struct Campos {
    remetente: String,
    servidor: String,
    porta: u16,
    usuario: String,
}

pub(crate) struct Conta {
    campos: Campos,
    segredo: String,
}

/// Não saiu. `de_vez` é o que esperar não conserta: o outro lado recusou esta mensagem.
pub(crate) struct NaoFoi {
    pub(crate) porque: String,
    pub(crate) de_vez: bool,
}
impl NaoFoi {
    fn agora(porque: impl Into<String>) -> Self {
        Self { porque: porque.into(), de_vez: false }
    }
}

type Smtp = lettre::transport::smtp::Error;

/// O texto do outro lado fica de fora: ele costuma repetir o endereço da pessoa.
fn do_servico(e: &Smtp, o_que: &str) -> String {
    match e.status() {
        Some(c) => format!("{o_que}, resposta {c}"),
        None if e.is_timeout() => "o serviço de e-mail não respondeu a tempo".into(),
        None if e.is_tls() => "a conexão segura com o serviço de e-mail não abriu".into(),
        None => "não deu para falar com o serviço de e-mail".into(),
    }
}

async fn leva(app: &App, c: &Conta, para: &str, carta: Carta) -> Result<(), NaoFoi> {
    let de: Address =
        c.campos.remetente.parse().map_err(|_| NaoFoi::agora("o endereço de saída não serve"))?;
    let para: Address = para
        .parse()
        .map_err(|_| NaoFoi { porque: "o endereço de quem recebe não serve".into(), de_vez: true })?;
    let montou = |_| NaoFoi::agora("a mensagem não montou");
    let nome = HeaderName::new_from_ascii("Auto-Submitted".into()).map_err(|_| NaoFoi::agora("cabeçalho"))?;
    let mut m = Message::builder()
        .message_id(Some(format!("<{}@{}>", novo_id(), de.domain())))
        .from(Mailbox::new(Some("Silvea".into()), de))
        .to(Mailbox::new(None, para))
        .subject(carta.assunto)
        .multipart(MultiPart::alternative_plain_html(carta.texto, carta.html))
        .map_err(montou)?;
    m.headers_mut().insert_raw(HeaderValue::new(nome, "auto-generated".into()));

    // O endereço foi digitado por gente: vale o mesmo cuidado dos avisos, e fala-se com o número que foi conferido.
    let url = format!("smtp://{}:{}", c.campos.servidor, c.campos.porta);
    let url: saida::Url = url.parse().map_err(|_| NaoFoi::agora("o servidor de e-mail não serve"))?;
    let onde = saida::acha(&url, solto(app), PRAZO).await.map_err(NaoFoi::agora)?;
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let falha = |o_que: &'static str| move |e: Smtp| NaoFoi::agora(do_servico(&e, o_que));
    let abrir = falha("o serviço de e-mail não atendeu");
    let tls = TlsParameters::new_rustls(c.campos.servidor.clone()).map_err(abrir)?;
    let eu = ClientId::Domain(app.config.dominio_base.clone());
    // 465 já começa fechada. Nas outras, a conversa se fecha antes de qualquer senha passar.
    let direto = (c.campos.porta == 465).then(|| tls.clone());
    let mut con = AsyncSmtpConnection::connect_tokio1(onde, Some(PRAZO), &eu, direto, None)
        .await
        .map_err(falha("o serviço de e-mail não atendeu"))?;
    if !con.is_encrypted() && (con.can_starttls() || !(solto(app) && onde.ip().is_loopback())) {
        con.starttls(tls, &eu).await.map_err(falha("a conexão segura não abriu"))?;
    }
    con.auth(
        &[Mechanism::Plain, Mechanism::Login],
        &Credentials::new(c.campos.usuario.clone(), c.segredo.clone()),
    )
    .await
    .map_err(falha("o serviço recusou o usuário ou a senha"))?;
    let foi = con.send(m.envelope(), &m.formatted()).await;
    let _ = con.quit().await;
    foi.map(|_| ()).map_err(|e| NaoFoi {
        de_vez: e.is_permanent(),
        porque: do_servico(&e, "o serviço recusou a mensagem"),
    })
}

/// No computador de quem desenvolve, a mensagem cai numa pasta em vez de sair.
fn deixa_na_pasta(pasta: &Path, para: &str, carta: &Carta) -> Result<(), NaoFoi> {
    let grava = |fim: &str, t: &str| std::fs::write(pasta.join(format!("{}.{fim}", novo_id())), t);
    std::fs::create_dir_all(pasta)
        .and_then(|()| grava("txt", &format!("Para: {para}\nAssunto: {}\n\n{}", carta.assunto, carta.texto)))
        .and_then(|()| grava("html", &carta.html))
        .map_err(|_| NaoFoi::agora("a pasta do correio não aceitou a mensagem"))
}

pub(crate) async fn conta(casa: &Casa) -> Resposta<Option<Conta>> {
    let l: Option<(J<Campos>, Vec<u8>)> =
        sqlx::query_as("select campos, segredo from plataforma_provedores where id = 'email' and ligado")
            .fetch_optional(&casa.banco)
            .await?;
    let Some((J(campos), fechado)) = l else { return Ok(None) };
    let segredo = String::from_utf8(casa.app.cofre()?.abre(SEGREDO, &fechado)?)
        .map_err(|_| Erro::Interno("a senha do correio não abriu".into()))?;
    Ok(Some(Conta { campos, segredo }))
}

/// Por onde sai: a pasta, quando existe, ou a conta do painel. Nenhuma das duas, a fila fica parada.
pub(crate) async fn despacha(casa: &Casa, c: Option<&Conta>, para: &str, carta: Carta) -> Result<(), NaoFoi> {
    if let Some(p) = &casa.app.config.correio_pasta {
        return deixa_na_pasta(p, para, &carta);
    }
    let c = c.ok_or_else(|| NaoFoi::agora("o correio está desligado"))?;
    let r = tokio::time::timeout(CONVERSA, leva(&casa.app, c, para, carta)).await;
    r.unwrap_or_else(|_| Err(NaoFoi::agora("o serviço de e-mail não respondeu a tempo")))
}

/// O que o painel mostra: quando foi a última, e o que o serviço respondeu quando não saiu.
pub(crate) async fn anota(casa: &Casa, erro: Option<&str>) -> Resposta<()> {
    sqlx::query(
        "update plataforma_provedores set usado_em = now(), ultimo_erro = left($1, 200) where id = 'email'",
    )
    .bind(erro)
    .execute(&casa.banco)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Vez {
    clinica: Uuid,
    usuario: Uuid,
    tipo: String,
    para: String,
    casa: String,
    dominio: Option<String>,
}

/// O endereço que a clínica usa todo dia, e ele como link. A porta só aparece no computador de quem desenvolve.
pub(crate) fn endereco(app: &App, slug: &str, dominio: Option<&str>) -> (String, String) {
    let c = &app.config;
    let casa = dominio.map_or_else(|| format!("{slug}.{}", c.dominio_base), str::to_owned);
    let url = if c.cookie_seguro { format!("https://{casa}") } else { format!("http://{casa}:{}", c.porta) };
    (casa, url)
}

async fn manda(casa: &Casa, c: Option<&Conta>, v: &Vez) -> Resposta<()> {
    let (onde, url) = endereco(&casa.app, &v.casa, v.dominio.as_deref());
    let (segredo, sorte) = novo_token()?;
    let silvea = Silvea::de(&casa.app);
    let (carta, resumo, minutos) = if v.tipo == "senha" {
        // Depois do `#` o endereço não vai para o servidor nem para o registro de ninguém no caminho.
        (silvea.da_senha(&onde, &format!("{url}/entrar#nova={segredo}")), sorte, LINK_MIN)
    } else {
        let [a, b, c, d, ..] = sorte;
        let codigo = format!("{:06}", u32::from_be_bytes([a, b, c, d]) % 1_000_000);
        let resumo = resume_codigo(v.usuario, &codigo);
        (silvea.do_codigo(&onde, &codigo), resumo, CODIGO_MIN)
    };
    let vale: bool = sqlx::query_scalar("select correio_sela($1, $2, $3, $4, $5)")
        .bind(v.clinica)
        .bind(v.usuario)
        .bind(&v.tipo)
        .bind(resumo.as_slice())
        .bind(minutos)
        .fetch_one(&casa.banco)
        .await?;
    if !vale {
        return Ok(());
    }
    let r = despacha(casa, c, &v.para, carta).await;
    let q = match &r {
        Ok(()) => sqlx::query("select correio_saiu($1, $2, $3, $4)"),
        Err(_) => sqlx::query("select correio_falhou($1, $2, $3, $4, $5)"),
    };
    let q = q.bind(v.clinica).bind(v.usuario).bind(&v.tipo).bind(resumo.as_slice());
    let q = if let Err(e) = &r { q.bind(e.de_vez) } else { q };
    q.execute(&casa.banco).await?;
    if let Err(e) = &r {
        tracing::warn!(clinica = %v.clinica, usuario = %v.usuario, tipo = %v.tipo, porque = %e.porque, "o e-mail não saiu");
    }
    anota(casa, r.err().map(|e| e.porque).as_deref()).await
}

/// Uma volta: o que está na hora, uma mensagem de cada vez. Quem espera um código na tela vai na frente dos avisos.
/// Devolve quantas pegou.
async fn volta(casa: &Casa) -> Resposta<usize> {
    let c = if casa.app.config.correio_pasta.is_some() { None } else { conta(casa).await? };
    if c.is_none() && casa.app.config.correio_pasta.is_none() {
        return Ok(0);
    }
    let vez: Vec<Vez> =
        sqlx::query_as("select * from correio_na_vez($1)").bind(JUNTOS).fetch_all(&casa.banco).await?;
    for v in &vez {
        manda(casa, c.as_ref(), v).await?;
    }
    Ok(vez.len() + avisos::volta(casa, c.as_ref()).await?)
}

/// Corre enquanto o servidor viver. O que for cortado no meio volta para a fila quando o tempo de quem pegou vence.
pub async fn manda_sempre(casa: &Casa) {
    let mut preparou: Option<Instant> = None;
    loop {
        let t = Instant::now();
        if preparou.is_none_or(|p| p.elapsed() >= PREPARA) {
            preparou = Some(t);
            if let Err(e) = prepara(casa).await {
                tracing::warn!(erro = %e, "os avisos do dia não se prepararam");
            }
        }
        let r = volta(casa).await;
        nucleo::diario::rodou("Mandar os e-mails", 30, r.is_ok(), t.elapsed());
        match r {
            // Pegou o que cabia: pode haver mais.
            Ok(n) if n >= usize::try_from(JUNTOS).unwrap_or(0) => continue,
            Ok(_) => {}
            Err(e) => tracing::warn!(erro = %e, "o correio não andou"),
        }
        tokio::time::sleep(PAUSA).await;
    }
}

async fn prepara(casa: &Casa) -> Resposta<()> {
    let ligado = casa.app.config.correio_pasta.is_some() || conta(casa).await?.is_some();
    avisos::prepara(casa, ligado).await
}

/// Uma volta, já. Para os testes não esperarem o relógio.
#[doc(hidden)]
pub async fn manda_ja(app: &App) -> Resposta<usize> {
    volta(&Casa::nova(app)).await
}

/// `POST /plataforma/provedores/{id}/provar`: manda uma mensagem de teste a quem pediu, e só a quem pediu.
pub async fn prova(
    State(casa): State<Casa>,
    Manda(q): Manda,
    Caminho(id): Caminho<String>,
) -> Resposta<Json<Value>> {
    so_email(&id)?;
    let c = conta(&casa).await?;
    if c.is_none() && casa.app.config.correio_pasta.is_none() {
        return Err(Erro::conflito("correio_desligado", "Ligue o correio antes de provar."));
    }
    let quando = OffsetDateTime::now_utc()
        .to_offset(offset!(-3))
        .format(format_description!("[day]/[month]/[year], [hour]:[minute]"))
        .map_err(|_| Erro::Interno("a hora não se escreveu".into()))?;
    let carta = Silvea::de(&casa.app).do_teste(&quando, c.as_ref().map(|c| c.campos.remetente.as_str()));
    let erro = despacha(&casa, c.as_ref(), &q.email, carta).await.err().map(|e| e.porque);
    anota(&casa, erro.as_deref()).await?;
    Ok(Json(json!({ "chegou": erro.is_none(), "erro": erro })))
}
