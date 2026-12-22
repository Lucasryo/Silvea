use std::sync::Arc;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use nucleo::{
    App, Erro, Resposta, Sessao, auditoria,
    banco::Tx,
    clinica::{Clinica, DoEndereco},
    erro::Corpo,
    eventos::publica,
    modulos::{self, MODULOS},
    senha,
    sessao::{COOKIE, HORAS, Quem, exige_marca, novo_token},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

/// Erros seguidos até prender, e por quanto tempo.
const ERROS: i16 = 5;
const PRESA_SEG: i64 = 60;

pub async fn clinica(DoEndereco(c): DoEndereco) -> Json<Arc<Clinica>> {
    Json(c)
}

#[derive(Deserialize)]
pub struct Entrada {
    email: String,
    senha: String,
}

#[derive(sqlx::FromRow)]
struct Pessoa {
    id: Uuid,
    senha_hash: String,
    presa_ate: Option<OffsetDateTime>,
}

pub async fn entrar(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
    Corpo(e): Corpo<Entrada>,
) -> Resposta<impl IntoResponse> {
    exige_marca(&axum::http::Method::POST, &h)?;
    if e.senha.len() > 200 || e.email.len() > 200 {
        return Err(Erro::invalido("pedido_invalido", "E-mail ou senha longos demais."));
    }
    let email = e.email.trim().to_lowercase();
    let mut tx = app.tx_da_clinica(c.id).await?;
    let p = sqlx::query_as::<_, Pessoa>(
        "select id, senha_hash, senha_presa_ate as presa_ate from usuarios where email = $1 and ativo",
    )
    .bind(&email)
    .fetch_optional(&mut *tx)
    .await?;
    // Devolve a conexão antes da conta pesada da senha: na fila das 8h ela faria falta.
    tx.commit().await?;

    if let Some(ate) = p.as_ref().and_then(|p| p.presa_ate) {
        let falta = (ate - OffsetDateTime::now_utc()).whole_seconds();
        if falta > 0 {
            return Err(Erro::MuitasTentativas { segundos: falta });
        }
    }
    let certa = senha::confere(e.senha, p.as_ref().map(|p| p.senha_hash.clone())).await?;
    let mut tx = app.tx_da_clinica(c.id).await?;
    let Some(p) = p.filter(|_| certa) else {
        conta_erro(&mut tx, &email).await?;
        tx.commit().await?;
        return Err(Erro::invalido("entrada_errada", "E-mail ou senha não conferem."));
    };

    let (token, resumo) = novo_token()?;
    let agente: Option<String> =
        h.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).map(|v| v.chars().take(200).collect());
    sqlx::query(
        "with zera as (update usuarios set senha_erros = 0, senha_presa_ate = null \
                       where id = $3 and (senha_erros > 0 or senha_presa_ate is not null)), \
              limpa as (delete from sessoes where usuario_id = $3 and expira_em < now()) \
         insert into sessoes (clinica_id, token_hash, usuario_id, agente, expira_em) \
         values ($1, $2, $3, $4, now() + make_interval(hours => $5))",
    )
    .bind(c.id)
    .bind(resumo.as_slice())
    .bind(p.id)
    .bind(agente)
    .bind(i32::try_from(HORAS).unwrap_or(12))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie(&app, &token, HORAS * 3600)?)]))
}

async fn conta_erro(tx: &mut Tx, email: &str) -> Resposta<()> {
    sqlx::query(
        "update usuarios set \
           senha_presa_ate = case when senha_erros + 1 >= $2 then now() + make_interval(secs => $3) end, \
           senha_erros = case when senha_erros + 1 >= $2 then 0 else senha_erros + 1 end \
         where email = $1",
    )
    .bind(email)
    .bind(ERROS)
    .bind(PRESA_SEG as f64)
    .execute(&mut **tx)
    .await?;
    Ok(())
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
    publica(&mut tx, s.clinica.id, "cache", s.usuario, 0).await?;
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
