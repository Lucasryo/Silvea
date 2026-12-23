//! Recordatório de 24 horas: o que a pessoa comeu num dia, na mesma mesa do plano. É prontuário: quem escreveu
//! corrige no primeiro dia, e o banco segura o resto.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos, novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::{
    despensa::{Alimento, Despensa},
    planos::{Refeicao, Somas, caloria, citados, confere, ensina, entra, nomeia, somas},
    tipos::{Dia, hoje, talvez},
};

const PAGINA: usize = 30;

#[derive(sqlx::FromRow)]
struct Linha {
    id: Uuid,
    paciente_id: Uuid,
    dia: Dia,
    refeicoes: Jsonb<Vec<Refeicao>>,
    nota: Option<String>,
    alimentos: Jsonb<Despensa>,
    por: String,
    pode_mudar: bool,
    versao: i32,
}

#[derive(Serialize)]
pub struct Recordatorio {
    id: Uuid,
    paciente_id: Uuid,
    dia: Dia,
    refeicoes: Vec<Refeicao>,
    nota: Option<String>,
    somas: Somas,
    alimentos: Vec<Alimento>,
    por: String,
    pode_mudar: bool,
    versao: i32,
}

/// Mostra e anota quem leu.
async fn mostra(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Json<Recordatorio>> {
    let l: Linha = sqlx::query_as(
        "select r.id, r.paciente_id, r.dia, r.refeicoes, r.nota, r.alimentos, u.nome as por, r.versao, \
             r.criado_por = $3 and r.criado_em > now() - interval '24 hours' as pode_mudar, \
             anota_leitura($3, r.paciente_id) as leu \
         from recordatorios r join usuarios u on u.clinica_id = r.clinica_id and u.id = r.criado_por \
         where r.clinica_id = $1 and r.id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let (refeicoes, d) = (l.refeicoes.0, l.alimentos.0);
    Ok(Json(Recordatorio {
        somas: somas(&refeicoes, &d),
        alimentos: citados(&refeicoes)
            .iter()
            .filter_map(|i| d.0.get(i))
            .cloned()
            .map(Alimento::na_tela)
            .collect(),
        id: l.id,
        paciente_id: l.paciente_id,
        dia: l.dia,
        refeicoes,
        nota: l.nota,
        por: l.por,
        pode_mudar: l.pode_mudar,
        versao: l.versao,
    }))
}

/// A comida, para começar um plano. A nota de cada refeição é o que a pessoa contou, e fica no recordatório: a do
/// plano vai para o celular dela.
///
/// # Errors
/// `NaoEncontrado` quando não é deste paciente.
pub async fn comida(tx: &mut Tx, s: &Sessao, id: Uuid, paciente: Uuid) -> Resposta<Vec<Refeicao>> {
    let l: Jsonb<Vec<Refeicao>> = sqlx::query_scalar(
        "select refeicoes from recordatorios where clinica_id = $1 and id = $2 and paciente_id = $3",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    Ok(l.0.into_iter().map(|r| Refeicao { nota: None, ..r }).collect())
}

pub async fn ve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Recordatorio>> {
    let mut tx = entra(&app, &s, Permissao::VerProntuario).await?;
    let r = mostra(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(r)
}

#[derive(Serialize, sqlx::FromRow)]
struct Curto {
    id: Uuid,
    dia: Dia,
    kcal: Option<i32>,
    refeicoes: i32,
    por: String,
    pode_mudar: bool,
    versao: i32,
}

#[derive(Deserialize)]
pub struct Pagina {
    cursor: Option<Uuid>,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(q): Busca<Pagina>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, Permissao::VerProntuario).await?;
    sqlx::query("select anota_leitura($3, p.id) from pacientes p where p.clinica_id = $1 and p.id = $2")
        .bind(s.clinica.id)
        .bind(paciente)
        .bind(s.usuario)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let mut l: Vec<Curto> = sqlx::query_as(
        "select r.id, r.dia, r.kcal, jsonb_array_length(r.refeicoes) as refeicoes, u.nome as por, r.versao, \
             r.criado_por = $4 and r.criado_em > now() - interval '24 hours' as pode_mudar \
         from recordatorios r join usuarios u on u.clinica_id = r.clinica_id and u.id = r.criado_por \
         where r.clinica_id = $1 and r.paciente_id = $2 and ($3::uuid is null or (r.dia, r.id) < \
             (select c.dia, c.id from recordatorios c where c.clinica_id = $1 and c.id = $3)) \
         order by r.dia desc, r.id desc limit 31",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .bind(q.cursor)
    .bind(s.usuario)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let cursor = l.last().filter(|_| mais).map(|r| r.id);
    Ok(Json(json!({ "itens": l, "cursor": cursor })))
}

fn passou(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some("passou_um_dia") => {
            Erro::conflito("passou_um_dia", "Passou um dia desde o registro. Faça outro recordatório.")
        }
        Some(r) if r.ends_with("_fkey") => Erro::NaoEncontrado,
        _ => e,
    }
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    dia: Option<Dia>,
    #[serde(default)]
    refeicoes: Vec<Refeicao>,
    nota: Option<String>,
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    dia: Dia,
    refeicoes: Vec<Refeicao>,
    nota: Option<String>,
}

/// O que a pessoa escreveu, conferido, com o nome e os números de cada alimento.
async fn pronto(
    tx: &mut Tx,
    s: &Sessao,
    dia: Option<Dia>,
    refeicoes: Vec<Refeicao>,
    antes: &[Refeicao],
) -> Resposta<(Dia, Vec<Refeicao>, Despensa)> {
    let mut refeicoes = confere(refeicoes)?;
    let agora = hoje(tx, s).await?;
    let dia = dia.unwrap_or(Dia(agora.0.previous_day().unwrap_or(agora.0)));
    if dia > agora {
        return Err(Erro::invalido("data_futura", "Este dia ainda não chegou. Confira a data."));
    }
    let d = Despensa::busca(tx, &citados(&refeicoes)).await?;
    for c in citados(&refeicoes) {
        d.acha(c)?;
    }
    nomeia(&mut refeicoes, &d);
    let d = ensina(tx, s, antes, &refeicoes, d).await?;
    Ok((dia, refeicoes, d))
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Recordatorio>)> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let nota = talvez(e.nota.as_deref(), "a nota", 4000)?;
    let id = e.id.unwrap_or_else(novo_id);
    // O toque repetido devolve o que já está guardado, sem contar as medidas de novo.
    let dono: Option<Uuid> =
        sqlx::query_scalar("select paciente_id from recordatorios where clinica_id = $1 and id = $2")
            .bind(s.clinica.id)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    if dono.is_some_and(|p| p != paciente) {
        return Err(Erro::NaoEncontrado);
    }
    if dono.is_none() {
        let (dia, refeicoes, d) = pronto(&mut tx, &s, e.dia, e.refeicoes, &[]).await?;
        sqlx::query(
            "insert into recordatorios (clinica_id, id, paciente_id, dia, refeicoes, nota, kcal, alimentos, criado_por) \
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(paciente)
        .bind(dia)
        .bind(Jsonb(&refeicoes))
        .bind(nota)
        .bind(caloria(&refeicoes, &d))
        .bind(Jsonb(&d))
        .bind(s.usuario)
        .execute(&mut *tx)
        .await
        .map_err(passou)?;
        auditoria::registra(&mut tx, &s, "criou_recordatorio", "recordatorio", Some(id), None).await?;
        eventos::publica(&mut tx, s.clinica.id, "recordatorio", paciente, 1).await?;
    }
    let r = mostra(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, r))
}

/// Preso até o fim, de quem pede e na versão certa. Devolve de quem é e o que havia.
async fn meu(tx: &mut Tx, s: &Sessao, id: Uuid, versao: i32) -> Resposta<(Uuid, Vec<Refeicao>)> {
    let (paciente, por, v, r): (Uuid, Uuid, i32, Jsonb<Vec<Refeicao>>) = sqlx::query_as(
        "select paciente_id, criado_por, versao, refeicoes from recordatorios where clinica_id = $1 and id = $2 for update",
    )
    .bind(s.clinica.id)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if por != s.usuario {
        return Err(Erro::SemAcesso);
    }
    if v == versao { Ok((paciente, r.0)) } else { Err(Erro::VersaoAntiga) }
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<Recordatorio>> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let nota = talvez(e.nota.as_deref(), "a nota", 4000)?;
    let (paciente, antes) = meu(&mut tx, &s, id, e.versao).await?;
    let (dia, refeicoes, d) = pronto(&mut tx, &s, Some(e.dia), e.refeicoes, &antes).await?;
    sqlx::query(
        "update recordatorios set dia = $3, refeicoes = $4, nota = $5, kcal = $6, alimentos = $7, versao = versao + 1 \
         where clinica_id = $1 and id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(dia)
    .bind(Jsonb(&refeicoes))
    .bind(nota)
    .bind(caloria(&refeicoes, &d))
    .bind(Jsonb(&d))
    .execute(&mut *tx)
    .await
    .map_err(passou)?;
    auditoria::registra(&mut tx, &s, "mudou_recordatorio", "recordatorio", Some(id), None).await?;
    eventos::publica(&mut tx, s.clinica.id, "recordatorio", paciente, e.versao + 1).await?;
    let r = mostra(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(r)
}

#[derive(Deserialize)]
pub struct Versao {
    versao: i32,
}

pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Versao>,
) -> Resposta<StatusCode> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let (paciente, _) = meu(&mut tx, &s, id, e.versao).await?;
    auditoria::registra(&mut tx, &s, "apagou_recordatorio", "recordatorio", Some(id), None).await?;
    sqlx::query("delete from recordatorios where clinica_id = $1 and id = $2")
        .bind(s.clinica.id)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(passou)?;
    eventos::publica(&mut tx, s.clinica.id, "recordatorio", paciente, e.versao).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
