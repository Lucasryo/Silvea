//! "Vou sim" e "não vou conseguir", do celular do paciente, antes da hora. Quem desmarca solta o horário para outra
//! pessoa, e quem se arrepende volta enquanto ele estiver livre.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Resposta, erro::Corpo, novo_id};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    chegada::{busca, passou},
    links::Assunto,
    porta::Batida,
};

/// O motivo guardado diz que foi a pessoa quem respondeu, e a agenda lê isto (`agenda::tipos`). Só o que ela desmarcou, ela traz de volta.
pub const VEM: &str = "Confirmou pelo celular";
pub const NAO_VEM: &str = "Desmarcou pelo celular";
pub const OUTRO_DIA: &str = "Pediu outro dia pelo celular";

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Resp {
    Vou,
    NaoVou,
    /// Desmarca e entra na lista de espera, com o mesmo profissional e o mesmo tipo.
    OutroDia,
}

#[derive(Deserialize)]
pub struct Presenca {
    resposta: Resp,
    /// Só no link de marcar sozinho, que é da pessoa e não de um horário.
    compromisso_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
struct Marcado {
    situacao: String,
    motivo: Option<String>,
    no_futuro: bool,
    paciente_id: Uuid,
    profissional_id: Uuid,
    tipo_id: Uuid,
}

pub async fn responde(State(app): State<App>, b: Batida, Corpo(p): Corpo<Presenca>) -> Resposta<Json<Value>> {
    let (mut tx, mut l) =
        b.para_mudar(&app, &[Assunto::Chegada, Assunto::Preconsulta, Assunto::Agendar]).await?;
    if l.assunto == Assunto::Agendar {
        l.assunto_id = p.compromisso_id.ok_or(Erro::NaoEncontrado)?;
    }
    // Sem travar a linha: a agenda trava a clínica primeiro, e a ordem trocada pararia as duas. O `update` confere.
    let c: Marcado = sqlx::query_as(
        "select situacao, motivo, inicio > now() as no_futuro, paciente_id, profissional_id, tipo_id \
         from compromissos where id = $1 and paciente_id = $2",
    )
    .bind(l.assunto_id)
    .bind(l.paciente_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| l.fechado())?;
    let foi_ela = c.situacao == "cancelado" && matches!(c.motivo.as_deref(), Some(NAO_VEM | OUTRO_DIA));
    let (acao, para, motivo) = match p.resposta {
        Resp::Vou if foi_ela => ("reabriu", "confirmado", VEM),
        Resp::Vou => ("confirmou", "confirmado", VEM),
        Resp::NaoVou => ("cancelou", "cancelado", NAO_VEM),
        Resp::OutroDia => ("cancelou", "cancelado", OUTRO_DIA),
    };
    // Tocou duas vezes, ou a resposta se perdeu no caminho: já está como a pessoa queria.
    let ja = c.situacao == para && (para == "confirmado" || c.motivo.as_deref() == Some(motivo));
    if !ja {
        if !c.no_futuro {
            return Err(passou());
        }
        if !(foi_ela || matches!(c.situacao.as_str(), "marcado" | "confirmado")) {
            return Err(Erro::conflito("mudou", "Este horário mudou. Fale com a clínica."));
        }
        sqlx::query(
            "insert into auditoria (clinica_id, id, acao, alvo, alvo_id, detalhe) values ($1, $2, $3, 'compromisso', $4, $5)",
        )
        .bind(b.clinica.id)
        .bind(novo_id())
        .bind(acao)
        .bind(l.assunto_id)
        .bind(json!({ "por": "celular", "de": c.situacao, "para": para, "motivo": motivo }))
        .execute(&mut *tx)
        .await?;
        let versao: Option<i32> = sqlx::query_scalar(
            "update compromissos set situacao = $2, motivo = $3, motivo_id = null, versao = versao + 1 \
             where id = $1 and situacao = $4 and inicio > now() returning versao",
        )
        .bind(l.assunto_id)
        .bind(para)
        .bind(motivo)
        .bind(&c.situacao)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| ocupado(e.into()))?;
        avisa(&mut tx, "compromisso", l.assunto_id, versao.ok_or(Erro::VersaoAntiga)?).await?;
        // O pedido de outro dia acompanha a resposta: entra na lista com ela e sai quando ela muda.
        let saiu: Vec<(Uuid, i32)> = sqlx::query_as(
            "update espera set situacao = 'desistiu', versao = versao + 1 \
             where paciente_id = $1 and tipo_id = $2 and situacao = 'esperando' and preferencia = $3 returning id, versao",
        )
        .bind(c.paciente_id)
        .bind(c.tipo_id)
        .bind(OUTRO_DIA)
        .fetch_all(&mut *tx)
        .await?;
        for (id, versao) in saiu {
            avisa(&mut tx, "espera", id, versao).await?;
        }
        if motivo == OUTRO_DIA {
            let id = novo_id();
            sqlx::query(
                "insert into espera (clinica_id, id, paciente_id, profissional_id, tipo_id, preferencia) \
                 values ($1, $2, $3, $4, $5, $6)",
            )
            .bind(b.clinica.id)
            .bind(id)
            .bind(c.paciente_id)
            .bind(c.profissional_id)
            .bind(c.tipo_id)
            .bind(OUTRO_DIA)
            .execute(&mut *tx)
            .await?;
            avisa(&mut tx, "espera", id, 1).await?;
        }
    }
    let v = busca(&mut tx, &b.clinica, &l).await?.ok_or_else(|| l.fechado())?;
    tx.commit().await?;
    Ok(Json(v.json()))
}

async fn avisa(tx: &mut nucleo::banco::Tx, tipo: &str, id: Uuid, versao: i32) -> Resposta<()> {
    sqlx::query("select avisa($1, $2, $3)").bind(tipo).bind(id).bind(versao).execute(&mut **tx).await?;
    Ok(())
}

/// Alguém já ficou com o horário que ela tinha soltado.
fn ocupado(e: Erro) -> Erro {
    match e.regra() {
        Some(
            "sem_choque_profissional"
            | "sem_choque_sala"
            | "sem_choque_equipamento"
            | "bloqueado"
            | "teto_de_encaixe",
        ) => Erro::conflito("horario_ocupado", "Este horário já foi para outra pessoa. Fale com a clínica."),
        _ => e,
    }
}
