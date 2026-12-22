//! Marcar, mudar de lugar e andar com a fila. Choque de horário e bloqueio são regras do banco.

use std::sync::Arc;

use axum::{Extension, Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::{
    grade::Memoria,
    situacao::{self, Situacao},
    tipos::{
        Compromisso, Hora, Mudanca, colunas, confere_periodo, le_compromisso, registra_e_avisa, texto,
        traduz, veio,
    },
};

#[derive(Deserialize)]
pub struct Marcar {
    id: Option<Uuid>,
    paciente_id: Uuid,
    profissional_id: Uuid,
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    sala_id: Option<Option<Uuid>>,
    tipo_id: Uuid,
    inicio: Hora,
    duracao_min: Option<i32>,
    #[serde(default)]
    encaixe: bool,
    nota: Option<String>,
    espera_id: Option<Uuid>,
}

fn confere_duracao(d: Option<i32>) -> Resposta<()> {
    if d.is_some_and(|d| !(5..=720).contains(&d)) {
        return Err(Erro::invalido("duracao_invalida", "A duração vai de 5 minutos a 12 horas."));
    }
    Ok(())
}

pub async fn um(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Compromisso>> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let c = le_compromisso(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(Json(c))
}

pub async fn marca(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Corpo(m): Corpo<Marcar>,
) -> Resposta<(StatusCode, Json<Compromisso>)> {
    s.exige(Permissao::EditarAgenda)?;
    confere_duracao(m.duracao_min)?;
    confere_periodo(m.inicio, Hora(m.inicio.0 + time::Duration::MINUTE))?;
    let repetivel = m.id;
    let c = match insere(&app, &s, m).await {
        Ok(c) => c,
        // Pedido repetido pode bater na regra que ele mesmo criou, ou num bloqueio que veio depois.
        Err(e) => match (repetivel, e.regra()) {
            (Some(id), Some(_)) => {
                let mut tx = app.tx(&s).await?;
                let feito = le_compromisso(&mut tx, id).await?;
                tx.commit().await?;
                feito.ok_or_else(|| traduz(e))?
            }
            _ => return Err(traduz(e)),
        },
    };
    memoria.esquece(s.clinica.id).await;
    Ok((StatusCode::CREATED, Json(c)))
}

async fn insere(app: &App, s: &Sessao, m: Marcar) -> Resposta<Compromisso> {
    let id = m.id.unwrap_or_else(novo_id);
    let nota = texto(m.nota, 500, "Nota")?;
    let mut tx = app.tx(s).await?;
    let novo = sqlx::query_as::<_, Compromisso>(concat!(
        "with c as (insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, \
                                              inicio, fim, encaixe, nota, criado_por) \
           select $1, $2, $3, d.id, case when $5 then $6 else d.sala_id end, t.id, $8, \
                  $8 + make_interval(mins => coalesce($9, pt.duracao_min, t.duracao_min)), $10, $11, $12 \
           from profissionais d join tipos_atendimento t on t.id = $7 and t.ativo \
           left join profissional_tipos pt on pt.profissional_id = d.id and pt.tipo_id = t.id \
           where d.id = $4 and d.ativo \
           on conflict (clinica_id, id) do nothing returning *) \
         select ",
        colunas!(),
        " from c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id"
    ))
    .bind(s.clinica.id)
    .bind(id)
    .bind(m.paciente_id)
    .bind(m.profissional_id)
    .bind(m.sala_id.is_some())
    .bind(m.sala_id.flatten())
    .bind(m.tipo_id)
    .bind(m.inicio)
    .bind(m.duracao_min)
    .bind(m.encaixe)
    .bind(nota)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(c) = novo else {
        // Nada entrou: ou é o mesmo pedido de novo, ou o profissional ou o tipo não existem.
        let feito = le_compromisso(&mut tx, id).await?.ok_or(Erro::NaoEncontrado);
        tx.commit().await?;
        return feito;
    };
    if let Some(espera) = m.espera_id {
        let saiu = sqlx::query(
            "update espera set situacao = 'marcado', compromisso_id = $2, versao = versao + 1 \
             where id = $1 and paciente_id = $3 and situacao = 'esperando'",
        )
        .bind(espera)
        .bind(id)
        .bind(m.paciente_id)
        .execute(&mut *tx)
        .await?;
        // Outra pessoa já marcou este paciente: melhor avisar do que marcar duas vezes.
        if saiu.rows_affected() == 0 {
            return Err(Erro::NaoEncontrado);
        }
        let m = Mudanca {
            acao: "saiu_da_espera",
            alvo: "espera",
            id: espera,
            versao: 0,
            detalhe: json!({ "compromisso_id": id }),
            avisa: true,
        };
        registra_e_avisa(&mut tx, s, m).await?;
    }
    let detalhe = json!({ "inicio": c.inicio, "profissional_id": c.profissional_id, "encaixe": c.encaixe });
    fecha(tx, s, "marcou", &c, detalhe).await?;
    Ok(c)
}

async fn fecha(
    mut tx: Tx,
    s: &Sessao,
    acao: &'static str,
    c: &Compromisso,
    detalhe: serde_json::Value,
) -> Resposta<()> {
    let m = Mudanca { acao, alvo: "compromisso", id: c.id, versao: c.versao, detalhe, avisa: true };
    registra_e_avisa(&mut tx, s, m).await?;
    tx.commit().await?;
    Ok(())
}

/// Nenhuma linha mudou. Diz por quê.
async fn por_que(tx: &mut Tx, id: Uuid, versao: i32) -> Erro {
    let r = sqlx::query_as::<_, (Situacao, i32)>("select situacao, versao from compromissos where id = $1")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await;
    match r {
        Err(e) => e.into(),
        Ok(None) => Erro::NaoEncontrado,
        Ok(Some((_, v))) if v != versao => Erro::VersaoAntiga,
        Ok(Some((de, _))) => Erro::conflito(
            "passo_invalido",
            format!("Este horário está como {}. Não dá para fazer isto.", de.nome()),
        ),
    }
}

#[derive(Deserialize)]
pub struct Mover {
    versao: i32,
    inicio: Option<Hora>,
    duracao_min: Option<i32>,
    profissional_id: Option<Uuid>,
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    sala_id: Option<Option<Uuid>>,
    encaixe: Option<bool>,
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    nota: Option<Option<String>>,
}

pub async fn move_(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mover>,
) -> Resposta<Json<Compromisso>> {
    s.exige(Permissao::EditarAgenda)?;
    confere_duracao(m.duracao_min)?;
    if let Some(i) = m.inicio {
        confere_periodo(i, Hora(i.0 + time::Duration::MINUTE))?;
    }
    let muda_nota = m.nota.is_some();
    let nota = texto(m.nota.flatten(), 500, "Nota")?;
    let muda_lugar = m.inicio.is_some()
        || m.duracao_min.is_some()
        || m.profissional_id.is_some()
        || m.sala_id.is_some()
        || m.encaixe.is_some();
    let mut tx = app.tx(&s).await?;
    let c = sqlx::query_as::<_, Compromisso>(concat!(
        "with c as (update compromissos a set \
             inicio = coalesce($3, a.inicio), \
             fim = coalesce($3, a.inicio) + coalesce(make_interval(mins => $4), a.fim - a.inicio), \
             profissional_id = coalesce($5, a.profissional_id), \
             sala_id = case when $6 then $7 \
                            when $5 <> a.profissional_id then (select d.sala_id from profissionais d where d.id = $5) \
                            else a.sala_id end, \
             encaixe = coalesce($8, a.encaixe), nota = case when $9 then $10 else a.nota end, \
             versao = a.versao + 1 \
           where a.id = $1 and a.versao = $2 \
             and (not $11 or a.situacao in ('marcado','confirmado','chegou')) returning *) \
         select ",
        colunas!(),
        " from c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id"
    ))
    .bind(id)
    .bind(m.versao)
    .bind(m.inicio)
    .bind(m.duracao_min)
    .bind(m.profissional_id)
    .bind(m.sala_id.is_some())
    .bind(m.sala_id.flatten())
    .bind(m.encaixe)
    .bind(muda_nota)
    .bind(nota)
    .bind(muda_lugar)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let Some(c) = c else { return Err(por_que(&mut tx, id, m.versao).await) };
    let detalhe = json!({ "inicio": c.inicio, "fim": c.fim, "profissional_id": c.profissional_id,
        "sala_id": c.sala_id, "encaixe": c.encaixe });
    fecha(tx, &s, if muda_lugar { "mudou_de_lugar" } else { "mudou_a_nota" }, &c, detalhe).await?;
    memoria.esquece(s.clinica.id).await;
    Ok(Json(c))
}

#[derive(Deserialize)]
pub struct Passo {
    versao: i32,
    para: Situacao,
    motivo: Option<String>,
}

pub async fn situacao(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(p): Corpo<Passo>,
) -> Resposta<Json<Compromisso>> {
    let edita = s.exige(Permissao::EditarAgenda).is_ok();
    if !edita {
        s.exige(Permissao::MovimentarFila)?;
    }
    let motivo = texto(p.motivo, 300, "Motivo")?;
    if p.para == Situacao::Cancelado {
        s.exige(Permissao::EditarAgenda)?;
        if motivo.is_none() {
            return Err(Erro::invalido("falta_motivo", "Diga o motivo do cancelamento."));
        }
    }
    let mut tx = app.tx(&s).await?;
    // Voltar um passo apaga a hora do passo desfeito. Cancelar guarda o que já aconteceu.
    let c = sqlx::query_as::<_, Compromisso>(concat!(
        "with c as (update compromissos a set situacao = $3, versao = a.versao + 1, motivo = $5, \
             chegou_em = case when $3 in ('chegou','atendimento') then coalesce(a.chegou_em, now()) \
                              when $3 in ('finalizado','cancelado') then a.chegou_em end, \
             comecou_em = case when $3 = 'atendimento' then now() \
                               when $3 in ('finalizado','cancelado') then a.comecou_em end, \
             terminou_em = case when $3 = 'finalizado' then now() end \
           where a.id = $1 and a.versao = $2 and a.situacao = any($4) returning *) \
         select ",
        colunas!(),
        " from c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id"
    ))
    .bind(id)
    .bind(p.versao)
    .bind(p.para.nome())
    .bind(situacao::origens(p.para, edita))
    .bind(&motivo)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let Some(c) = c else { return Err(por_que(&mut tx, id, p.versao).await) };
    fecha(tx, &s, "mudou_a_situacao", &c, json!({ "para": p.para, "motivo": motivo })).await?;
    memoria.esquece(s.clinica.id).await;
    Ok(Json(c))
}
