//! Frases que a pessoa abre com `/` no texto. As dela ganham das da clínica.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::texto::aceita;

#[derive(Serialize, sqlx::FromRow)]
struct Frase {
    atalho: String,
    texto: String,
    minha: bool,
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as::<_, Frase>(
        "select distinct on (atalho) atalho, texto, usuario_id is not null as minha from frases \
         where usuario_id is null or usuario_id = $1 order by atalho, usuario_id nulls last limit 500",
    )
    .bind(s.usuario)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

fn confere(atalho: &str) -> Resposta<()> {
    let certo = (2..=30).contains(&atalho.len())
        && atalho.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
    if certo {
        Ok(())
    } else {
        Err(Erro::invalido(
            "atalho_invalido",
            "Use de 2 a 30 letras minúsculas sem acento, números ou hífen.",
        ))
    }
}

#[derive(Deserialize)]
pub struct NovaFrase {
    texto: String,
}

/// Texto pessoal de trabalho, sem paciente: não entra no histórico.
pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(atalho): Caminho<String>,
    Corpo(e): Corpo<NovaFrase>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::EditarProntuario)?;
    confere(&atalho)?;
    let texto = aceita(e.texto, 4000)?;
    if texto.trim().is_empty() {
        return Err(Erro::invalido("pedido_invalido", "Escreva a frase."));
    }
    let mut tx = app.tx(&s).await?;
    sqlx::query(
        "with f as (insert into frases (clinica_id, id, usuario_id, atalho, texto) values ($1, $2, $3, $4, $5) \
             on conflict (clinica_id, usuario_id, atalho) do update set texto = excluded.texto returning id) \
         select nomeia_passo('gravou', 'frase', id) from f",
    )
    .bind(s.clinica.id)
    .bind(novo_id())
    .bind(s.usuario)
    .bind(atalho)
    .bind(texto)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(atalho): Caminho<String>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::EditarProntuario)?;
    let mut tx = app.tx(&s).await?;
    let n = sqlx::query(
        "with f as (delete from frases where usuario_id = $1 and atalho = $2 returning id) \
                          select nomeia_passo('apagou', 'frase', id) from f",
    )
    .bind(s.usuario)
    .bind(atalho)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    if n == 0 { Err(Erro::NaoEncontrado) } else { Ok(StatusCode::NO_CONTENT) }
}
