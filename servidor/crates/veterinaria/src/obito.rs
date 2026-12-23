//! Óbito. A ficha fica para leitura, e ninguém liga para o tutor lembrando da vacina: some de todo lembrete, os
//! horários marcados saem da agenda e o que ainda não foi enviado não sai mais.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro,
    Permissao::EditarProntuario,
    Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::tipos::{Dia, Hora, entra, hoje, texto};

const MODULO: &str = "veterinaria";
/// O que fica escrito no horário desmarcado. A recepção entende sem abrir a ficha, e `reabre_horarios`, no banco, só
/// reabre o que tem este texto.
const MOTIVO: &str = "Óbito do paciente";

#[derive(Deserialize)]
pub struct Novo {
    quando: Dia,
    como: String,
    nota: Option<String>,
}

/// Prende a ficha até o fim. Devolve o nascimento, para o dia da morte não vir antes.
async fn prende(tx: &mut Tx, s: &Sessao, paciente: Uuid) -> Resposta<Option<Dia>> {
    let (nascimento, junto): (Option<Dia>, bool) = sqlx::query_as(
        "select nascimento, junto_de is not null from pacientes where clinica_id = $1 and id = $2 for update",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if junto { Err(Erro::NaoEncontrado) } else { Ok(nascimento) }
}

async fn avisa(tx: &mut Tx, s: &Sessao, tipo: &'static str, l: &[(Uuid, i32)]) -> Resposta<()> {
    for (id, versao) in l {
        eventos::publica(tx, s.clinica.id, tipo, *id, *versao).await?;
    }
    Ok(())
}

/// A data vai para a ficha, que é onde as listas de vacina, retorno, campanha e busca olham.
async fn na_ficha(tx: &mut Tx, s: &Sessao, paciente: Uuid, quando: Option<Dia>) -> Resposta<()> {
    sqlx::query(
        "insert into pacientes_ficha as f (clinica_id, paciente_id, falecido_em) values ($1, $2, $3) \
         on conflict (clinica_id, paciente_id) do update set falecido_em = $3, versao = f.versao + 1",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .bind(quando)
    .execute(&mut **tx)
    .await?;
    let versao: i32 = sqlx::query_scalar("select versao from pacientes where clinica_id = $1 and id = $2")
        .bind(s.clinica.id)
        .bind(paciente)
        .fetch_one(&mut **tx)
        .await?;
    eventos::publica(tx, s.clinica.id, "paciente", paciente, versao).await
}

pub async fn registra(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(n): Corpo<Novo>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, EditarProntuario, MODULO).await?;
    if !["natural", "eutanasia", "outro"].contains(&n.como.as_str()) {
        return Err(Erro::invalido("como_invalido", "Escolha natural, eutanásia ou outro."));
    }
    let nota = n.nota.as_deref().map(|t| texto(t, "a nota", 0, 4000)).transpose()?.filter(|t| !t.is_empty());
    if n.quando.0 > hoje(&mut tx, &s).await? {
        return Err(Erro::invalido("data_futura", "A data é depois de hoje. Confira."));
    }
    let nascimento = prende(&mut tx, &s, paciente).await?;
    if n.quando.0.year() < 1900 || nascimento.is_some_and(|d| n.quando < d) {
        return Err(Erro::invalido("data_invalida", "A data é antes do nascimento. Confira as duas."));
    }
    let ja: bool =
        sqlx::query_scalar("select exists (select 1 from obitos where clinica_id = $1 and paciente_id = $2)")
            .bind(s.clinica.id)
            .bind(paciente)
            .fetch_one(&mut *tx)
            .await?;
    if ja {
        return Err(Erro::conflito("ja_registrado", "O óbito já está registrado nesta ficha."));
    }
    let horarios: Vec<(Uuid, String, i32)> = sqlx::query_as(
        "with o as (select id, situacao from compromissos where clinica_id = $1 and paciente_id = $2 \
                      and inicio > now() and situacao in ('marcado','confirmado') order by id for update) \
         update compromissos c set situacao = 'cancelado', motivo = $3, versao = c.versao + 1 from o \
         where c.clinica_id = $1 and c.id = o.id returning c.id, o.situacao, c.versao",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .bind(MOTIVO)
    .fetch_all(&mut *tx)
    .await?;
    let espera: Vec<(Uuid, i32)> = sqlx::query_as(
        "update espera set situacao = 'desistiu', versao = versao + 1 \
         where clinica_id = $1 and paciente_id = $2 and situacao = 'esperando' returning id, versao",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .fetch_all(&mut *tx)
    .await?;
    let mensagens: Vec<(Uuid, i32)> = sqlx::query_as(
        "update mensagens set situacao = 'cancelada', versao = versao + 1 \
         where clinica_id = $1 and paciente_id = $2 and situacao in ('pronta','aprovada','falhou') returning id, versao",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .fetch_all(&mut *tx)
    .await?;
    let alta: Vec<(Uuid, i32)> = sqlx::query_as(
        "update internacoes set alta_em = now(), alta_por = $3, alta_nota = 'Óbito registrado na ficha.', versao = versao + 1 \
         where clinica_id = $1 and paciente_id = $2 and alta_em is null returning id, versao",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .bind(s.usuario)
    .fetch_all(&mut *tx)
    .await?;
    na_ficha(&mut tx, &s, paciente, Some(n.quando)).await?;
    // Por último: o desfazer volta de trás para a frente, e a ficha precisa estar viva antes de os horários voltarem.
    let guarda: Vec<Value> =
        horarios.iter().map(|(id, sit, _)| json!({ "id": id, "situacao": sit })).collect();
    sqlx::query(
        "insert into obitos (clinica_id, paciente_id, quando, como, nota, desmarcados, da_espera, por) \
         values ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .bind(n.quando)
    .bind(&n.como)
    .bind(nota)
    .bind(Jsonb(guarda))
    .bind(espera.iter().map(|e| e.0).collect::<Vec<_>>())
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    let detalhe = json!({ "desmarcados": horarios.len(), "alta": !alta.is_empty() });
    auditoria::registra(&mut tx, &s, "registrou_obito", "paciente", Some(paciente), Some(detalhe)).await?;
    let horarios: Vec<(Uuid, i32)> = horarios.into_iter().map(|h| (h.0, h.2)).collect();
    avisa(&mut tx, &s, "compromisso", &horarios).await?;
    avisa(&mut tx, &s, "espera", &espera).await?;
    avisa(&mut tx, &s, "mensagem", &mensagens).await?;
    avisa(&mut tx, &s, "internacao", &alta).await?;
    let obito: Value =
        sqlx::query_scalar("select obito_do_animal($1, true)").bind(paciente).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    let ids: Vec<Uuid> = horarios.into_iter().map(|h| h.0).collect();
    Ok(Json(json!({ "obito": obito, "desmarcados": ids, "alta": !alta.is_empty() })))
}

#[derive(Deserialize)]
pub struct Voltar {
    versao: i32,
}

#[derive(sqlx::FromRow)]
struct Reaberto {
    id: Uuid,
    inicio: Hora,
    versao: i32,
    voltou: bool,
}

/// Foi engano, ou era outro animal. O horário que ainda está livre volta; o que alguém já ocupou, a tela mostra.
pub async fn volta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(v): Corpo<Voltar>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, EditarProntuario, MODULO).await?;
    prende(&mut tx, &s, paciente).await?;
    let (versao, desmarcados, da_espera): (i32, Value, Vec<Uuid>) = sqlx::query_as(
        "select versao, desmarcados, da_espera from obitos where clinica_id = $1 and paciente_id = $2 for update",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if versao != v.versao {
        return Err(Erro::VersaoAntiga);
    }
    sqlx::query("delete from obitos where clinica_id = $1 and paciente_id = $2")
        .bind(s.clinica.id)
        .bind(paciente)
        .execute(&mut *tx)
        .await?;
    na_ficha(&mut tx, &s, paciente, None).await?;
    let horarios: Vec<Reaberto> = sqlx::query_as("select * from reabre_horarios($1) order by inicio, id")
        .bind(desmarcados)
        .fetch_all(&mut *tx)
        .await?;
    let espera: Vec<(Uuid, i32)> = sqlx::query_as(
        "update espera set situacao = 'esperando', versao = versao + 1 \
         where clinica_id = $1 and paciente_id = $2 and id = any($3) and situacao = 'desistiu' returning id, versao",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .bind(da_espera)
    .fetch_all(&mut *tx)
    .await?;
    let (voltaram, ficaram): (Vec<_>, Vec<_>) = horarios.into_iter().partition(|h| h.voltou);
    let detalhe = json!({ "voltaram": voltaram.len(), "nao_voltaram": ficaram.len() });
    auditoria::registra(&mut tx, &s, "voltou_obito", "paciente", Some(paciente), Some(detalhe)).await?;
    let avisos: Vec<(Uuid, i32)> = voltaram.iter().map(|h| (h.id, h.versao)).collect();
    avisa(&mut tx, &s, "compromisso", &avisos).await?;
    avisa(&mut tx, &s, "espera", &espera).await?;
    tx.commit().await?;
    let diz = |l: Vec<Reaberto>| -> Vec<Value> {
        l.into_iter().map(|h| json!({ "id": h.id, "inicio": h.inicio })).collect()
    };
    Ok(Json(json!({ "voltaram": diz(voltaram), "nao_voltaram": diz(ficaram) })))
}
