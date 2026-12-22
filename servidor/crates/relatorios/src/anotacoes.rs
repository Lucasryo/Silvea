//! As ocorrências do dia, escritas por quem estava lá. Entram no RDO junto dos números.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::forma::{Dia, Hora};

const POR_DIA: i64 = 50;

#[derive(Serialize, FromRow)]
pub struct Anotacao {
    id: Uuid,
    pub texto: String,
    pub de: String,
    pub criado_em: Hora,
    minha: bool,
}

pub fn pode(s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::VerIndicadores).or_else(|_| s.exige(Permissao::VerFinanceiro))
}

pub async fn do_dia(tx: &mut Tx, s: &Sessao, dia: Dia) -> Resposta<Vec<Anotacao>> {
    Ok(sqlx::query_as(
        "select a.id, a.texto, u.nome as de, a.criado_em, a.de = $2 as minha from rdo_anotacoes a \
         join usuarios u on u.id = a.de where a.dia = $1 and a.tirada_em is null order by a.criado_em, a.id",
    )
    .bind(dia)
    .bind(s.usuario)
    .fetch_all(&mut **tx)
    .await?)
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    dia: Dia,
    texto: String,
}

/// O dia já fechado também recebe: a foto guarda os números, e a anotação diz a hora em que foi escrita.
pub async fn anota(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Vec<Anotacao>>)> {
    pode(&s)?;
    let texto = e.texto.trim();
    if !(3..=1000).contains(&texto.chars().count()) {
        return Err(Erro::invalido("falta_texto", "Conte em uma frase o que aconteceu."));
    }
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let (futuro, quantas): (bool, i64) = sqlx::query_as(
        "select $1 > (now() at time zone $2)::date, (select count(*) from rdo_anotacoes where dia = $1 and tirada_em is null)",
    )
    .bind(e.dia)
    .bind(&s.clinica.fuso)
    .fetch_one(&mut *tx)
    .await?;
    if futuro {
        return Err(Erro::invalido("dia_futuro", "Este dia ainda não aconteceu."));
    }
    if quantas >= POR_DIA {
        return Err(Erro::invalido("anotacoes_demais", "Este dia já tem 50 anotações."));
    }
    let gravou = sqlx::query(
        "insert into rdo_anotacoes (clinica_id, id, dia, texto, de) values ($1, $2, $3, $4, $5) on conflict do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(e.dia)
    .bind(texto)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    if gravou.rows_affected() > 0 {
        auditoria::registra(&mut tx, &s, "anotou", "rdo", Some(id), None).await?;
    }
    let todas = do_dia(&mut tx, &s, e.dia).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(todas)))
}

#[derive(Deserialize)]
pub struct Muda {
    tirada: bool,
}

/// Tira e devolve. Cada pessoa mexe no que escreveu, e a gerência em tudo.
pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Muda>,
) -> Resposta<Json<Vec<Anotacao>>> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let dia: Option<Dia> = sqlx::query_scalar(
        "update rdo_anotacoes set tirada_em = case when $2 then coalesce(tirada_em, now()) end \
         where id = $1 and (de = $3 or $4) returning dia",
    )
    .bind(id)
    .bind(e.tirada)
    .bind(s.usuario)
    .bind(s.permissoes.tem(Permissao::VerIndicadores))
    .fetch_optional(&mut *tx)
    .await?;
    let dia = dia.ok_or(Erro::NaoEncontrado)?;
    let acao = if e.tirada { "tirou" } else { "devolveu" };
    auditoria::registra(&mut tx, &s, acao, "rdo", Some(id), None).await?;
    let todas = do_dia(&mut tx, &s, dia).await?;
    tx.commit().await?;
    Ok(Json(todas))
}
