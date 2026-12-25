//! Ouvir a consulta, com o sim do paciente anotado antes. O som chega em pedaços de até 15 segundos, vira texto e
//! some: nem o servidor nem o banco guardam som.

use axum::{
    Extension, Json,
    body::Bytes,
    extract::{Query, State},
    http::StatusCode,
};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos::publica,
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    organiza::Frase,
    porta::{Fala, Falha, Ia},
};

/// 15 segundos em 16 kHz, um canal, 16 bits, e uma folga.
const SOM_MAX: usize = 500_000;

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    /// A pessoa perguntou ao paciente e ele disse sim. Sem isto não grava.
    concordou: bool,
}

pub async fn comeca(
    State(app): State<App>,
    Extension(ia): Extension<Ia>,
    Quem(s): Quem,
    Caminho(atendimento): Caminho<Uuid>,
    Corpo(e): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarProntuario)?;
    let profissional = s.exige_profissional()?;
    app.exige_modulo(&s, "consulta_falada").await?;
    if ia.ouvido.is_none() {
        return Err(Erro::conflito("ia_fora", "Este servidor ainda não sabe ouvir."));
    }
    if !e.concordou {
        return Err(Erro::invalido("sem_consentimento", "Pergunte ao paciente antes de gravar."));
    }
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let ja: Option<bool> =
        sqlx::query_scalar("select atendimento_id = $2 and usuario_id = $3 from gravacoes where id = $1")
            .bind(id)
            .bind(atendimento)
            .bind(s.usuario)
            .fetch_optional(&mut *tx)
            .await?;
    match ja {
        Some(true) => return Ok((StatusCode::OK, Json(json!({ "id": id })))),
        Some(false) => return Err(Erro::conflito("id_repetido", "Este número já foi usado. Tente de novo.")),
        None => {}
    }
    let consentimento = novo_id();
    let paciente: Uuid = sqlx::query_scalar(
        "insert into consentimentos (clinica_id, id, paciente_id, finalidade, aceita, origem, usuario_id) \
         select clinica_id, $2, paciente_id, 'gravacao', true, 'Disse sim no começo da consulta', $4 \
         from atendimentos where id = $1 and profissional_id = $3 and situacao = 'aberto' returning paciente_id",
    )
    .bind(atendimento)
    .bind(consentimento)
    .bind(profissional)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    sqlx::query(
        "insert into gravacoes (clinica_id, id, atendimento_id, consentimento_id, usuario_id) values ($1, $2, $3, $4, $5)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(atendimento)
    .bind(consentimento)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    auditoria::registra(
        &mut tx,
        &s,
        "consentimento",
        "paciente",
        Some(paciente),
        Some(json!({ "finalidade": "gravacao", "aceita": true })),
    )
    .await?;
    auditoria::registra(&mut tx, &s, "ouviu", "atendimento", Some(atendimento), None).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

/// A minha gravação, que ainda não foi apagada.
async fn minha(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<(Uuid, bool)> {
    sqlx::query_as(
        "select g.atendimento_id, a.situacao = 'aberto' from gravacoes g join atendimentos a on a.id = g.atendimento_id \
         where g.id = $1 and g.usuario_id = $2 and g.apagada_em is null",
    )
    .bind(id)
    .bind(s.usuario)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

/// WAV simples: 16 kHz, um canal, 16 bits.
fn som_certo(b: &[u8]) -> bool {
    b.len() > 44
        && b.len() <= SOM_MAX
        && b.starts_with(b"RIFF")
        && &b[8..16] == b"WAVEfmt "
        && b[20..24] == [1, 0, 1, 0]
        && b[24..28] == 16_000u32.to_le_bytes()
        && b[34..36] == [16, 0]
}

#[derive(Deserialize)]
pub struct Momento {
    de_ms: i32,
}

/// Um pedaço de som. Repetir o mesmo número serve para mandar de novo o que falhou.
pub async fn pedaco(
    State(app): State<App>,
    Extension(ia): Extension<Ia>,
    Quem(s): Quem,
    Caminho((id, n)): Caminho<(Uuid, i32)>,
    Query(m): Query<Momento>,
    som: Bytes,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarProntuario)?;
    let Some(ouvido) = ia.ouvido.clone() else {
        return Err(Erro::conflito("ia_fora", "Este servidor ainda não sabe ouvir."));
    };
    if !(0..=2000).contains(&n) || !(0..=36_000_000).contains(&m.de_ms) || !som_certo(&som) {
        return Err(Erro::invalido("som_invalido", "O som não chegou no formato certo."));
    }
    let mut tx = app.tx(&s).await?;
    // Segura a conversa: quem apaga espera este pedaço, e o pedaço que chega depois já a encontra apagada.
    sqlx::query("select from gravacoes where id = $1 for share").bind(id).execute(&mut *tx).await?;
    let (_, aberto) = minha(&mut tx, &s, id).await?;
    if !aberto {
        return Err(Erro::conflito("encerrado", "Este atendimento já foi encerrado."));
    }
    let novo: Option<i32> = sqlx::query_scalar(
        "insert into gravacao_pedacos (clinica_id, gravacao_id, n, de_ms) values ($1, $2, $3, $4) \
         on conflict (clinica_id, gravacao_id, n) do update set situacao = 'indo', criado_em = now() \
         where gravacao_pedacos.situacao = 'falhou' or \
           (gravacao_pedacos.situacao = 'indo' and gravacao_pedacos.criado_em < now() - interval '2 minutes') \
         returning n",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(n)
    .bind(m.de_ms)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    if novo.is_some() {
        let (app, vagas, clinica) = (app.clone(), ia.vagas_do_ouvido.clone(), s.clinica.id);
        tokio::spawn(async move {
            let Ok(_vaga) = vagas.acquire_owned().await else { return };
            let r = ouvido.ouve(som.to_vec()).await;
            if let Err(e) = guarda(&app, clinica, (id, n, m.de_ms), r).await {
                tracing::error!(erro = %e, "o que foi ouvido não foi guardado");
            }
        });
    }
    Ok((StatusCode::ACCEPTED, Json(json!({ "n": n }))))
}

async fn guarda(
    app: &App,
    clinica: Uuid,
    (id, n, de): (Uuid, i32, i32),
    r: Result<Vec<Fala>, Falha>,
) -> Resposta<()> {
    let (situacao, falas) = match r {
        Ok(f) => (
            "pronto",
            f.into_iter().map(|f| json!({ "de": de + f.de, "ate": de + f.ate, "texto": f.texto })).collect(),
        ),
        Err(_) => ("falhou", vec![]),
    };
    let mut tx = app.tx_da_clinica(clinica).await?;
    // Apagou a conversa enquanto isto era ouvido: a linha já não existe e nada volta.
    sqlx::query("update gravacao_pedacos set situacao = $3, falas = $4 where gravacao_id = $1 and n = $2")
        .bind(id)
        .bind(n)
        .bind(situacao)
        .bind(Value::Array(falas))
        .execute(&mut *tx)
        .await?;
    publica(&mut tx, clinica, "ia", id, n + 1).await?;
    tx.commit().await?;
    Ok(())
}

async fn inteira(tx: &mut Tx, id: Uuid) -> Resposta<Json<Value>> {
    let v: Value = sqlx::query_scalar(
        "select jsonb_build_object('id', g.id, 'atendimento_id', g.atendimento_id, 'comecou_em', g.comecou_em, \
            'parou_em', g.parou_em, 'pedacos', coalesce((select jsonb_agg(jsonb_build_object('n', p.n, 'de_ms', p.de_ms, \
                'situacao', p.situacao, 'falas', p.falas) order by p.n) from gravacao_pedacos p where p.gravacao_id = g.id), '[]')) \
         from gravacoes g where g.id = $1",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(Json(v))
}

pub async fn le(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    minha(&mut tx, &s, id).await?;
    inteira(&mut tx, id).await
}

/// A última conversa deste atendimento, para a tela que recarregou. Nula quando não há.
pub async fn ultima(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(atendimento): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let id: Option<Uuid> = sqlx::query_scalar(
        "select id from gravacoes where atendimento_id = $1 and usuario_id = $2 and apagada_em is null \
         order by comecou_em desc limit 1",
    )
    .bind(atendimento)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    match id {
        Some(id) => inteira(&mut tx, id).await,
        None => Ok(Json(Value::Null)),
    }
}

pub async fn para(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    minha(&mut tx, &s, id).await?;
    sqlx::query("update gravacoes set parou_em = coalesce(parou_em, now()) where id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let v = inteira(&mut tx, id).await?;
    tx.commit().await?;
    Ok(v)
}

/// O paciente mudou de ideia, ou a pessoa não quer mais a conversa: o texto some na hora.
pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    let mut tx = app.tx(&s).await?;
    let (atendimento, _) = minha(&mut tx, &s, id).await?;
    // Marca antes de tirar: a marca espera o pedaço que está no meio, e aí o que ele deixou também sai.
    sqlx::query(
        "update gravacoes set apagada_em = now(), parou_em = coalesce(parou_em, now()) where id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("delete from gravacao_pedacos where gravacao_id = $1").bind(id).execute(&mut *tx).await?;
    auditoria::registra(&mut tx, &s, "apagou_conversa", "atendimento", Some(atendimento), None).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// O que foi ouvido, em frases, para organizar.
pub async fn frases(tx: &mut Tx, id: Uuid, atendimento: Uuid) -> Resposta<Vec<Frase>> {
    let falas: Vec<(String, i32)> = sqlx::query_as(
        "select f->>'texto', (f->>'de')::int from gravacoes g join gravacao_pedacos p on p.gravacao_id = g.id \
         cross join lateral jsonb_array_elements(p.falas) with ordinality x(f, i) \
         where g.id = $1 and g.atendimento_id = $2 and g.apagada_em is null order by p.n, x.i",
    )
    .bind(id)
    .bind(atendimento)
    .fetch_all(&mut **tx)
    .await?;
    Ok(falas.into_iter().map(|(texto, de)| Frase { texto, de: Some(de) }).collect())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_entra_o_som_combinado() {
        let mut w = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        w.extend(16_000u32.to_le_bytes());
        w.extend(32_000u32.to_le_bytes());
        w.extend([2, 0, 16, 0]);
        w.extend(b"data\0\0\0\0\0\0");
        assert!(som_certo(&w));
        w[24] = 0;
        assert!(!som_certo(&w), "outra velocidade");
        assert!(!som_certo(b"RIFF"));
    }
}
