//! A entrada das IAs que não aceitam chave colada: OAuth 2.1, com a clínica como quem autoriza. O programa se apresenta
//! por um endereço dele, que a Silvea lê; a gerência vê quem é, escolhe o que alcança e confirma com o PIN. O que sai
//! daqui é uma chave como as outras, com modo, prazo e corte, e o programa só recebe passes curtos dela.
//!
//! Cadastro automático de programa não existe de propósito: a especificação de 2026-07-28 o deixou para trás, e aceitar
//! qualquer nome sem endereço que o prove é convite a imitação.

use std::time::Duration;

use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse as _, Response},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use nucleo::{
    App, Erro, Resposta,
    banco::Tx,
    clinica::DoEndereco,
    diario::minuto_de_agora,
    erro::{Busca, Corpo},
    novo_id,
    saida::{self, Method, Pedido, Url},
    sessao::{Quem, novo_token, resume},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use uuid::Uuid;

use super::{Escolha, entra, ligada, mcp::CAMINHO, pedidos::corta_sozinho};
use crate::{
    chaves::{self, ALCANCES},
    comum::{Hora, anota, endereco, recusa, texto},
};

pub const ACESSO: &str = "sla_";
const RENOVA: &str = "slr_";
const CODIGO: &str = "slo_";
/// A tela que a pessoa vê, em `web/src/ligacoes/Entrada.svelte`.
const TELA: &str = "/ligar-ia";
const HORA_S: i64 = 3600;
/// Quanto o passe de renovar espera parado. Usou, ganha outro com o prazo inteiro.
const PARADO_DIAS: i32 = 30;
/// Dois pedidos de renovar que se cruzam na rede não são roubo.
const CRUZOU_S: i64 = 10;
/// Passes que não valem, por minuto, de cada rede em cada clínica. Os que valem não contam: os servidores de uma IA
/// saem todos pelo mesmo lugar.
const ERRADOS: u16 = 30;
const APRESENTACAO: usize = 64 * 1024;

fn escopos() -> Vec<&'static str> {
    ALCANCES.iter().map(|a| a.0).collect()
}

/// O que diz a um programa sem passe onde entrar, ou a um com passe o que falta.
pub fn desafio(aqui: &str, falta: Option<&str>) -> HeaderValue {
    let onde = format!("resource_metadata=\"{aqui}/.well-known/oauth-protected-resource{CAMINHO}\"");
    let v = match falta {
        Some(a) => format!("Bearer error=\"insufficient_scope\", scope=\"{a}\", {onde}"),
        None => format!("Bearer {onde}, scope=\"{}\"", escopos().join(" ")),
    };
    HeaderValue::from_str(&v).unwrap_or_else(|_| HeaderValue::from_static("Bearer"))
}

fn sem_guardar(status: StatusCode, v: Value) -> Response {
    (status, [(header::CACHE_CONTROL, "no-store")], Json(v)).into_response()
}

pub async fn do_recurso(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
) -> Resposta<Response> {
    if !ligada(&app, c.id).await? {
        return Err(Erro::NaoEncontrado);
    }
    let aqui = endereco(&app, &h)?;
    Ok(sem_guardar(
        StatusCode::OK,
        json!({ "resource": format!("{aqui}{CAMINHO}"), "authorization_servers": [aqui], "scopes_supported": escopos(),
            "bearer_methods_supported": ["header"], "resource_name": format!("{}, pela Silvea", c.nome) }),
    ))
}

pub async fn do_servidor(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
) -> Resposta<Response> {
    if !ligada(&app, c.id).await? {
        return Err(Erro::NaoEncontrado);
    }
    let aqui = endereco(&app, &h)?;
    Ok(sem_guardar(
        StatusCode::OK,
        json!({ "issuer": aqui, "authorization_endpoint": format!("{aqui}{TELA}"), "token_endpoint": format!("{aqui}/oauth/passe"),
            "revocation_endpoint": format!("{aqui}/oauth/sair"), "revocation_endpoint_auth_methods_supported": ["none"],
            "response_types_supported": ["code"], "response_modes_supported": ["query"],
            "grant_types_supported": ["authorization_code", "refresh_token"], "code_challenge_methods_supported": ["S256"],
            "token_endpoint_auth_methods_supported": ["none"], "client_id_metadata_document_supported": true,
            "authorization_response_iss_parameter_supported": true, "scopes_supported": escopos() }),
    ))
}

// ---------------------------------------------------------------------------------------------------------
// O consentimento
// ---------------------------------------------------------------------------------------------------------

/// O que o programa mandou no endereço, igual ao que chegou à tela.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Pedida {
    client_id: String,
    redirect_uri: String,
    response_type: String,
    code_challenge: String,
    code_challenge_method: String,
    state: Option<String>,
    scope: Option<String>,
    resource: Option<String>,
}

struct Programa {
    nome: String,
    /// Quem garante o nome é este endereço, e não o que o programa diz de si.
    casa: String,
    volta: Url,
    so_aqui: bool,
}

/// O próprio computador de quem está ligando. A porta muda a cada vez, e a norma manda ignorar.
fn do_computador(u: &Url) -> bool {
    u.scheme() == "http" && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

fn le_volta(t: &str) -> Option<Url> {
    let u: Url = t.parse().ok()?;
    let serve = (u.scheme() == "https" && u.host_str().is_some()) || do_computador(&u);
    (serve && t.len() <= 600 && u.fragment().is_none() && u.username().is_empty() && u.password().is_none())
        .then_some(u)
}

/// Letra por letra. Só o endereço do próprio computador aceita outra porta.
fn mesma_volta(dita: &str, pedida: &str) -> bool {
    if dita == pedida {
        return le_volta(pedida).is_some();
    }
    let (Some(mut a), Some(mut b)) = (le_volta(dita), le_volta(pedida)) else { return false };
    do_computador(&a) && do_computador(&b) && a.set_port(None).is_ok() && b.set_port(None).is_ok() && a == b
}

fn ruim(m: &'static str) -> Erro {
    Erro::invalido("programa_invalido", m)
}

/// Lê quem é o programa no endereço que ele deu. Pela `saida`: só https, só rede pública, sem desvio.
async fn apresenta(app: &App, p: &Pedida) -> Resposta<Programa> {
    let u = saida::le_endereco(&p.client_id, saida::solto(app))
        .map_err(|_| ruim("Este programa não disse quem é. Sem isso, ele não entra."))?;
    // Escrito de outro jeito, como com `..` no meio, o endereço conferido não seria o que a pessoa leu.
    if u.as_str() != p.client_id || u.path().len() < 2 || u.fragment().is_some() || u.query().is_some() {
        return Err(ruim("O endereço deste programa não serve para dizer quem ele é."));
    }
    let casa = u.host_str().unwrap_or_default().to_owned();
    let veio = saida::manda(
        app,
        u,
        Pedido {
            metodo: Method::GET,
            cabecalhos: std::iter::once((header::ACCEPT, HeaderValue::from_static("application/json")))
                .collect(),
            corpo: vec![],
            prazo: Duration::from_secs(5),
            le: APRESENTACAO,
        },
    )
    .await
    .map_err(|_| ruim("Não deu para conferir quem é este programa. Tente de novo em um minuto."))?;
    let v: Value = Some(&veio)
        .filter(|v| v.status == 200)
        .and_then(|v| serde_json::from_slice(&v.corpo).ok())
        .ok_or_else(|| ruim("O endereço deste programa não diz quem ele é."))?;
    if v["client_id"].as_str() != Some(p.client_id.as_str()) {
        return Err(ruim("Este programa se apresentou com o endereço de outro."));
    }
    let volta = v["redirect_uris"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(|d| mesma_volta(d, &p.redirect_uri));
    let volta = le_volta(&p.redirect_uri).filter(|_| volta).ok_or_else(|| {
        ruim("O pedido quer levar a resposta para um lugar que este programa não declarou. Pode ser golpe: não continue.")
    })?;
    let nome: String =
        v["client_name"].as_str().unwrap_or_default().chars().filter(|c| !c.is_control()).take(60).collect();
    let nome = texto(Some(nome), 60, "Nome")?
        .filter(|n| n.chars().count() >= 2)
        .unwrap_or_else(|| casa.chars().take(60).collect());
    Ok(Programa { nome, casa, so_aqui: do_computador(&volta), volta })
}

/// O endereço de volta, com o que o programa espera e com quem somos: assim ele não troca a nossa resposta por outra.
fn leva(aqui: &str, volta: &Url, state: Option<&str>, com: &[(&str, &str)]) -> String {
    let mut u = volta.clone();
    {
        let mut q = u.query_pairs_mut();
        q.extend_pairs(com);
        if let Some(s) = state {
            q.append_pair("state", s);
        }
        q.append_pair("iss", aqui);
    }
    u.into()
}

/// O que veio torto e já dá para contar ao programa, porque o endereço de volta é mesmo dele.
fn torto(aqui: &str, p: &Pedida) -> Option<(&'static str, &'static str)> {
    let desafio_certo = p.code_challenge.len() == 43
        && p.code_challenge.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    if p.response_type != "code" {
        Some(("unsupported_response_type", "Este programa pede a entrada de um jeito que não atendemos."))
    } else if p.code_challenge_method != "S256" || !desafio_certo {
        Some(("invalid_request", "Este programa não protege a entrada como deveria, e por isso não entra."))
    } else if p.resource.as_ref().is_some_and(|r| *r != format!("{aqui}{CAMINHO}")) {
        Some(("invalid_target", "Este pedido é para outro endereço, e não para esta clínica."))
    } else {
        None
    }
}

/// O que o programa pediu, dos nossos. Sem dizer, a pessoa escolhe entre todos.
fn pediu(p: &Pedida) -> Vec<&'static str> {
    let quer: Vec<&str> = p.scope.as_deref().unwrap_or_default().split(' ').collect();
    let l: Vec<&str> = escopos().into_iter().filter(|a| quer.contains(a)).collect();
    if l.is_empty() { escopos() } else { l }
}

fn freia(app: &App, quem: Uuid) -> Resposta<()> {
    if app.freios.passa(quem, minuto_de_agora(), 20) {
        Ok(())
    } else {
        Err(recusa(429, "muitas_por_minuto", "Muitas tentativas. Espere um minuto.", Some(60)))
    }
}

pub async fn mostra(
    State(app): State<App>,
    Quem(s): Quem,
    h: HeaderMap,
    Busca(p): Busca<Pedida>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    freia(&app, s.usuario)?;
    let aqui = endereco(&app, &h)?;
    let q = apresenta(&app, &p).await?;
    let volta = |erro: &str| leva(&aqui, &q.volta, p.state.as_deref(), &[("error", erro)]);
    let torto = torto(&aqui, &p);
    Ok(Json(json!({
        "programa": { "nome": q.nome, "casa": q.casa, "volta": q.volta.host_str(), "so_aqui": q.so_aqui },
        "alcances": pediu(&p),
        "nao": volta(torto.map_or("access_denied", |t| t.0)),
        "torto": torto.map(|t| t.1),
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aceite {
    pedida: Pedida,
    alcance: Vec<String>,
    modo: String,
    dias: i32,
    pin: String,
}

pub async fn aceita(
    State(app): State<App>,
    Quem(s): Quem,
    h: HeaderMap,
    Corpo(a): Corpo<Aceite>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let e = Escolha::nova(a.alcance, &a.modo, a.dias)?;
    let pediu = pediu(&a.pedida);
    if !e.alcance.iter().all(|x| pediu.contains(&x.as_str())) {
        return Err(Erro::invalido(
            "alcance_invalido",
            "O programa não pediu isto. Escolha entre o que ele pediu.",
        ));
    }
    freia(&app, s.usuario)?;
    app.exige_pin(&s, &a.pin).await?;
    let aqui = endereco(&app, &h)?;
    // De novo, agora que vai valer: entre ver e aceitar o programa pode ter mudado.
    let q = apresenta(&app, &a.pedida).await?;
    if let Some((_, m)) = torto(&aqui, &a.pedida) {
        return Err(ruim(m));
    }
    let id = novo_id();
    let codigo = format!("{CODIGO}{}", novo_token()?.0);
    let mut tx = app.tx(&s).await?;
    // Esta chave ninguém vê, nem quem criou: o programa só anda com os passes dela.
    let nunca = resume(&novo_token()?.0);
    let nova = chaves::Pronta {
        id,
        nome: &q.nome,
        resumo: &nunca,
        comeco: "conectada",
        modo: Some(&e.modo),
        cliente: Some(&a.pedida.client_id),
    };
    chaves::grava(&mut tx, &s, nova, &e.alcance, e.dias).await?;
    let detalhe =
        json!({ "nome": q.nome, "de": q.casa, "alcance": e.alcance, "modo": e.modo, "dias": e.dias });
    anota(&mut tx, &s, "ligou_ia", "chave", Some(id), detalhe).await?;
    sqlx::query("insert into ligacoes_ia_codigos (clinica_id, resumo, chave_id, volta, desafio, recurso) values ($1, $2, $3, $4, $5, $6)")
        .bind(s.clinica.id)
        .bind(resume(&codigo).as_slice())
        .bind(id)
        .bind(&a.pedida.redirect_uri)
        .bind(&a.pedida.code_challenge)
        .bind(format!("{aqui}{CAMINHO}"))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "vai": leva(&aqui, &q.volta, a.pedida.state.as_deref(), &[("code", &codigo)]) })))
}

// ---------------------------------------------------------------------------------------------------------
// Os passes
// ---------------------------------------------------------------------------------------------------------

/// As palavras são da norma: quem lê é programa.
struct Falha(&'static str, &'static str);
type Troca = Resposta<Result<Value, Falha>>;
const NAO_VALE: Falha = Falha("invalid_grant", "Este código ou passe não vale mais. Entre de novo.");

#[derive(Default)]
struct Formulario(Vec<(String, String)>);
impl Formulario {
    /// Formulário vem escrito como o que segue o `?` de um endereço. Campo repetido é erro na norma.
    fn le(corpo: &str) -> Option<Self> {
        if corpo.len() > 8192 {
            return None;
        }
        let u: Uri = format!("/?{corpo}").parse().ok()?;
        let Query(q) = Query::<Vec<(String, String)>>::try_from_uri(&u).ok()?;
        let mut nomes: Vec<_> = q.iter().map(|x| &x.0).collect();
        nomes.sort_unstable();
        let n = nomes.len();
        nomes.dedup();
        (nomes.len() == n).then_some(Self(q))
    }
    fn tem(&self, nome: &str) -> Option<&str> {
        self.0.iter().find(|x| x.0 == nome).map(|x| x.1.as_str())
    }
}

pub async fn passe(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
    corpo: String,
) -> Resposta<Response> {
    if !ligada(&app, c.id).await? {
        return Err(Erro::NaoEncontrado);
    }
    let aqui = endereco(&app, &h)?;
    let certo = format!("{aqui}{CAMINHO}");
    let vez = app.de_fora(c.id, "passe", &h, ERRADOS)?;
    let feito = match Formulario::le(&corpo) {
        None => Err(Falha("invalid_request", "O pedido veio incompleto.")),
        Some(f) if f.tem("resource").is_some_and(|r| r != certo) => {
            Err(Falha("invalid_target", "Este pedido é para outro endereço."))
        }
        Some(f) => match f.tem("grant_type") {
            Some("authorization_code") => do_codigo(&app, c.id, &certo, &f).await?,
            Some("refresh_token") => da_renovacao(&app, c.id, &f).await?,
            _ => Err(Falha("unsupported_grant_type", "Só código de entrada ou passe de renovar.")),
        },
    };
    Ok(match feito {
        Ok(v) => {
            vez.acertou();
            sem_guardar(StatusCode::OK, v)
        }
        Err(Falha(erro, m)) => {
            sem_guardar(StatusCode::BAD_REQUEST, json!({ "error": erro, "error_description": m }))
        }
    })
}

#[derive(sqlx::FromRow)]
struct Codigo {
    chave_id: Uuid,
    volta: String,
    desafio: String,
    recurso: String,
    venceu: bool,
    usado: bool,
    cliente: Option<String>,
}

fn prova(verificador: &str, desafio: &str) -> bool {
    (43..=128).contains(&verificador.len())
        && verificador.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
        && URL_SAFE_NO_PAD.encode(Sha256::digest(verificador.as_bytes())) == desafio
}

/// Uma tentativa só. Errou a prova, o endereço de volta ou o nome, o código morre e a chave vai junto.
async fn do_codigo(app: &App, clinica: Uuid, aqui: &str, f: &Formulario) -> Troca {
    let campos = (f.tem("code"), f.tem("redirect_uri"), f.tem("client_id"), f.tem("code_verifier"));
    let (Some(codigo), volta, cliente, Some(verificador)) = campos else {
        return Ok(Err(Falha("invalid_request", "Faltam o código ou a prova de quem começou.")));
    };
    let resumo = resume(codigo);
    let mut tx = app.tx_da_clinica(clinica).await?;
    let c: Option<Codigo> = sqlx::query_as(
        "select c.chave_id, c.volta, c.desafio, c.recurso, c.expira_em <= now() as venceu, c.usado_em is not null as usado, k.cliente \
         from ligacoes_ia_codigos c join ligacoes_chaves k on k.clinica_id = c.clinica_id and k.id = c.chave_id where c.resumo = $1 for update of c",
    )
    .bind(resumo.as_slice())
    .fetch_optional(&mut *tx)
    .await?;
    let Some(c) = c else { return Ok(Err(NAO_VALE)) };
    let porque = if c.usado {
        Some("O código de entrada foi usado duas vezes. Pode ser cópia.")
    } else if c.venceu {
        Some("O código de entrada venceu antes de ser usado.")
    } else if volta != Some(c.volta.as_str())
        || cliente != c.cliente.as_deref()
        || c.recurso != aqui
        || !prova(verificador, &c.desafio)
    {
        Some("Quem trouxe o código de entrada não é quem começou.")
    } else {
        None
    };
    sqlx::query("update ligacoes_ia_codigos set usado_em = now() where resumo = $1 and usado_em is null")
        .bind(resumo.as_slice())
        .execute(&mut *tx)
        .await?;
    if let Some(porque) = porque {
        corta_sozinho(&mut tx, clinica, c.chave_id, porque).await?;
        tx.commit().await?;
        return Ok(Err(NAO_VALE));
    }
    let v = da_passes(&mut tx, clinica, c.chave_id).await?;
    tx.commit().await?;
    Ok(v.ok_or(NAO_VALE))
}

async fn da_renovacao(app: &App, clinica: Uuid, f: &Formulario) -> Troca {
    let Some(passe) = f.tem("refresh_token") else {
        return Ok(Err(Falha("invalid_request", "Falta o passe de renovar.")));
    };
    let resumo = resume(passe);
    let mut tx = app.tx_da_clinica(clinica).await?;
    let p: Option<(Uuid, bool, Option<i64>, Option<String>)> = sqlx::query_as(
        "select p.chave_id, p.expira_em <= now(), extract(epoch from now() - p.trocado_em)::int8, k.cliente \
         from ligacoes_ia_passes p join ligacoes_chaves k on k.clinica_id = p.clinica_id and k.id = p.chave_id \
         where p.resumo = $1 and p.tipo = 'renova' for update of p",
    )
    .bind(resumo.as_slice())
    .fetch_optional(&mut *tx)
    .await?;
    let Some((chave, venceu, trocado, cliente)) = p else { return Ok(Err(NAO_VALE)) };
    let porque = match trocado {
        Some(s) if s > CRUZOU_S => Some("Um passe já trocado foi usado de novo. Pode ser cópia roubada."),
        Some(_) => return Ok(Err(NAO_VALE)),
        None if f.tem("client_id") != cliente.as_deref() => Some("Outro programa tentou usar o passe deste."),
        None if venceu => return Ok(Err(NAO_VALE)),
        None => None,
    };
    if let Some(porque) = porque {
        corta_sozinho(&mut tx, clinica, chave, porque).await?;
        tx.commit().await?;
        return Ok(Err(NAO_VALE));
    }
    sqlx::query("update ligacoes_ia_passes set trocado_em = now() where resumo = $1")
        .bind(resumo.as_slice())
        .execute(&mut *tx)
        .await?;
    let v = da_passes(&mut tx, clinica, chave).await?;
    tx.commit().await?;
    Ok(v.ok_or(NAO_VALE))
}

/// Um par novo. Nenhum passe passa do prazo da chave. `None` quando a chave já saiu.
async fn da_passes(tx: &mut Tx, clinica: Uuid, chave: Uuid) -> Resposta<Option<Value>> {
    let acesso = format!("{ACESSO}{}", novo_token()?.0);
    let renova = format!("{RENOVA}{}", novo_token()?.0);
    let v: Option<(Vec<String>, i64)> = sqlx::query_as(
        "with k as (select alcance, expira_em from ligacoes_chaves where id = $2 and cortada_em is null and expira_em > now()), \
              n as (insert into ligacoes_ia_passes (clinica_id, resumo, chave_id, tipo, expira_em) \
                    select $1, x.resumo, $2, x.tipo, least(k.expira_em, now() + x.vale) from k, \
                      (values ($3::bytea, 'acesso', make_interval(secs => $5)), ($4::bytea, 'renova', make_interval(days => $6))) x(resumo, tipo, vale)) \
         select alcance, least($5::float8, extract(epoch from expira_em - now()))::int8 from k",
    )
    .bind(clinica)
    .bind(chave)
    .bind(resume(&acesso).as_slice())
    .bind(resume(&renova).as_slice())
    .bind(HORA_S as f64)
    .bind(PARADO_DIAS)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(v.map(|(alcance, dura)| {
        json!({ "access_token": acesso, "token_type": "Bearer", "expires_in": dura, "refresh_token": renova, "scope": alcance.join(" ") })
    }))
}

/// O programa saiu por conta própria. A resposta é sempre a mesma, para não contar a ninguém o que existe.
pub async fn sai(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
    corpo: String,
) -> Resposta<Response> {
    if !ligada(&app, c.id).await? {
        return Err(Erro::NaoEncontrado);
    }
    if let Some(passe) = Formulario::le(&corpo).as_ref().and_then(|f| f.tem("token")) {
        let vez = app.de_fora(c.id, "passe", &h, ERRADOS)?;
        let mut tx = app.tx_da_clinica(c.id).await?;
        let chave: Option<Uuid> = sqlx::query_scalar(
            "select chave_id from ligacoes_ia_passes where resumo = $1 and expira_em > now() and trocado_em is null",
        )
        .bind(resume(passe).as_slice())
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(k) = chave {
            corta_sozinho(&mut tx, c.id, k, "O próprio programa se desligou.").await?;
            vez.acertou();
        }
        tx.commit().await?;
    }
    Ok(sem_guardar(StatusCode::OK, json!({})))
}

/// Até quando dá para renovar sem ninguém entrar de novo. Nulo é entrada que não terminou, ou que ficou parada demais.
pub async fn ainda_renova(tx: &mut Tx) -> Resposta<Vec<(Uuid, Hora)>> {
    Ok(sqlx::query_as(
        "select chave_id, max(expira_em) from ligacoes_ia_passes where tipo = 'renova' and trocado_em is null and expira_em > now() group by chave_id",
    )
    .fetch_all(&mut **tx)
    .await?)
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_volta_e_letra_por_letra_e_so_o_computador_muda_a_porta() {
        let c = "https://claude.ai/api/mcp/auth_callback";
        assert!(mesma_volta(c, c));
        for outra in [
            "https://claude.ai/api/mcp/auth_callback/",
            "https://claude.ai/api/mcp/auth_callback?x=1",
            "https://claude.ai:8443/api/mcp/auth_callback",
            "https://claude.ai.golpe.example/api/mcp/auth_callback",
            "http://claude.ai/api/mcp/auth_callback",
            "https://claude.ai/api/mcp/x/../auth_callback",
            "https://eu@claude.ai/api/mcp/auth_callback",
            "javascript:alert(1)",
        ] {
            assert!(!mesma_volta(c, outra), "{outra}");
        }
        assert!(mesma_volta("http://localhost/callback", "http://localhost:51234/callback"));
        assert!(mesma_volta("http://127.0.0.1/callback", "http://127.0.0.1:9/callback"));
        for outra in [
            "http://127.0.0.1:51234/callback",
            "http://localhost:51234/outro",
            "https://localhost:51234/callback",
            "http://localhost.golpe.example:80/callback",
            "http://localhost:1/callback#x",
        ] {
            assert!(!mesma_volta("http://localhost/callback", outra), "{outra}");
        }
        // Declarado pelo próprio programa, e nem assim: não é https nem deste computador.
        assert!(!mesma_volta("http://golpe.example/x", "http://golpe.example/x"));
        assert!(!mesma_volta("silvea://x", "silvea://x"));
    }

    /// O exemplo do RFC 7636, apêndice B.
    #[test]
    fn a_prova_e_a_da_norma() {
        let (v, d) =
            ("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk", "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert!(prova(v, d));
        assert!(!prova(d, d), "mandar o próprio desafio não prova nada");
        assert!(!prova("curto", d) && !prova(&v.replace('d', "e"), d));
    }

    #[test]
    fn campo_repetido_nao_passa() {
        let f = Formulario::le("grant_type=authorization_code&redirect_uri=http%3A%2F%2Flocalhost%3A1%2Fc")
            .unwrap();
        assert_eq!(f.tem("redirect_uri"), Some("http://localhost:1/c"));
        assert!(Formulario::le("code=a&code=b").is_none());
    }

    #[test]
    fn a_resposta_diz_quem_somos_e_guarda_o_que_ja_havia() {
        let u: Url = "https://x.example/volta?a=1".parse().unwrap();
        assert_eq!(
            leva("https://lumiar.silvea.app", &u, Some("e 1"), &[("code", "c")]),
            "https://x.example/volta?a=1&code=c&state=e+1&iss=https%3A%2F%2Flumiar.silvea.app"
        );
    }
}
