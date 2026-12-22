use std::sync::Arc;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use nucleo::{
    App, Erro, Resposta, Sessao, auditoria,
    clinica::{Clinica, DoEndereco},
    erro::Corpo,
    eventos::publica,
    modulos::{self, MODULOS},
    sessao::{COOKIE, HORAS, Quem, exige_marca, novo_token, resume},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::acessos::aparelho;
use crate::senha::{Achar, SENHA_MAX, tenta};

pub async fn clinica(DoEndereco(c): DoEndereco) -> Json<Arc<Clinica>> {
    Json(c)
}

#[derive(Deserialize)]
pub struct Entrada {
    email: String,
    senha: String,
}

pub async fn entrar(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
    Corpo(e): Corpo<Entrada>,
) -> Resposta<impl IntoResponse> {
    exige_marca(&axum::http::Method::POST, &h)?;
    if e.senha.len() > SENHA_MAX || e.email.len() > 200 {
        return Err(Erro::invalido("pedido_invalido", "E-mail ou senha longos demais."));
    }
    // Quem espera aqui não segura conexão do banco nem vaga de quem já está dentro.
    let lugar = app.lugar_para_entrar().await?;
    let chave = resume(&e.email.trim().to_lowercase());
    let p = tenta(&app, c.id, &chave, &Achar::Email(e.email.trim().to_lowercase())).await?;
    let guardado = p.as_ref().map(|p| p.senha_hash.clone());
    let certa = app.confere_entrada(&lugar, e.senha, guardado).await?;
    let errada = || Erro::invalido("entrada_errada", "E-mail ou senha não conferem.");
    let p = p.filter(|_| certa).ok_or_else(errada)?;

    let (token, resumo) = novo_token()?;
    let agente: Option<String> =
        h.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).map(|v| v.chars().take(200).collect());
    let (_, nome_do_aparelho) = aparelho(agente.as_deref().unwrap_or(""));
    let mut tx = app.tx_da_clinica(c.id).await?;
    // Confere a pessoa de novo na hora de gravar: a conta da senha demora, e o acesso pode ter sido cortado
    // ou a senha trocada nesse meio-tempo.
    let entrou = sqlx::query(
        "with zera as (delete from entradas where chave = $6), \
              limpa as (delete from sessoes where usuario_id = $3 and expira_em < now()) \
         insert into sessoes (clinica_id, token_hash, usuario_id, agente, expira_em) \
         select $1, $2, id, $4, now() + make_interval(hours => $5) \
         from usuarios where id = $3 and ativo and senha_hash = $7",
    )
    .bind(c.id)
    .bind(resumo.as_slice())
    .bind(p.id)
    .bind(agente)
    .bind(i32::try_from(HORAS).unwrap_or(12))
    .bind(chave.as_slice())
    .bind(&p.senha_hash)
    .execute(&mut *tx)
    .await?;
    if entrou.rows_affected() == 0 {
        return Err(errada());
    }
    // É com isto que `/acessos` reconhece aparelho que a pessoa nunca usou.
    let detalhe = Some(json!({ "aparelho": nome_do_aparelho }));
    auditoria::registra_de(&mut tx, c.id, Some(p.id), "entrou", "usuario", Some(p.id), detalhe).await?;
    tx.commit().await?;
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie(&app, &token, HORAS * 3600)?)]))
}

fn cookie(app: &App, valor: &str, segundos: i64) -> Resposta<HeaderValue> {
    let seguro = if app.config.cookie_seguro { "; Secure" } else { "" };
    format!("{COOKIE}={valor}; Path=/; HttpOnly; SameSite=Lax; Max-Age={segundos}{seguro}")
        .parse()
        .map_err(|_| Erro::Interno("cookie".into()))
}

pub async fn sair(State(app): State<App>, Quem(s): Quem) -> Resposta<impl IntoResponse> {
    let mut tx = app.tx(&s).await?;
    sqlx::query("delete from sessoes where token_hash = $1")
        .bind(s.resumo_token.as_slice())
        .execute(&mut *tx)
        .await?;
    auditoria::registra(&mut tx, &s, "saiu", "usuario", Some(s.usuario), None).await?;
    publica(&mut tx, s.clinica.id, "sessao", s.usuario, 0).await?;
    tx.commit().await?;
    app.esquece_sessao(&s).await;
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie(&app, "", 0)?)]))
}

#[derive(Serialize)]
struct Eu<'a> {
    id: Uuid,
    nome: &'a str,
    email: &'a str,
    cargo: nucleo::Cargo,
    profissional_id: Option<Uuid>,
}

pub async fn eu(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let a = app.ajustes(s.clinica.id).await?;
    let ligados: Vec<&str> = MODULOS
        .iter()
        .filter(|m| modulos::ligado(&a, m.id, s.clinica.id, s.usuario, s.cargo))
        .map(|m| m.id)
        .collect();
    Ok(Json(json!({
        "usuario": quem(&s),
        "clinica": &*s.clinica,
        "permissoes": s.permissoes.nomes(),
        "modulos": ligados,
    })))
}

fn quem(s: &Sessao) -> Eu<'_> {
    Eu { id: s.usuario, nome: &s.nome, email: &s.email, cargo: s.cargo, profissional_id: s.profissional }
}
