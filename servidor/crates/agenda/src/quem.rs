//! Com quem se está falando, antes de marcar: o que já tem pela frente, a última vez que veio e as faltas do ano.
//! São fatos para a recepção oferecer ajuda. Nada aqui impede de marcar.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, erro::Caminho, sessao::Quem};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    confirmacoes::aceita_mensagem,
    tipos::{Dia, Hora},
};

#[derive(Serialize, FromRow)]
struct Proximo {
    id: Uuid,
    inicio: Hora,
    profissional_id: Uuid,
    tipo_id: Uuid,
    situacao: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    serie_id: Option<Uuid>,
}

#[derive(FromRow)]
struct Passado {
    faltas: i64,
    desmarcou: i64,
    veio: i64,
    ultima: Option<Dia>,
    ultima_com: Option<Uuid>,
    telefone: Option<String>,
    paga: Option<String>,
    paga_id: Option<Uuid>,
}

pub async fn quem(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let p: Passado = sqlx::query_as(
        "select count(*) filter (where c.situacao = 'faltou' and c.inicio > now() - interval '1 year') as faltas, \
                count(*) filter (where c.situacao = 'cancelado' and not c.pelo_atendimento and c.cancelado_em > c.inicio - interval '1 day' \
                                   and c.inicio > now() - interval '1 year') as desmarcou, \
                count(*) filter (where c.situacao = 'finalizado' and c.inicio > now() - interval '1 year') as veio, \
                (max(c.inicio) filter (where c.situacao = 'finalizado') at time zone $2)::date as ultima, \
                (array_agg(c.profissional_id order by c.inicio desc) filter (where c.situacao = 'finalizado'))[1] as ultima_com, \
                case when $3 then p.telefone end as telefone, \
                case when $4 then nullif(p.convenio, 'Particular') end as paga, \
                case when $4 then convenio_da_visita(p.clinica_id, null, nullif(p.convenio, 'Particular')) end as paga_id \
         from pacientes p left join compromissos c on c.clinica_id = p.clinica_id and c.paciente_id = p.id and c.inicio < now() \
         where p.id = $1 group by p.clinica_id, p.id",
    )
    .bind(paciente)
    .bind(&s.clinica.fuso)
    .bind(s.exige(Permissao::VerFichaPaciente).is_ok())
    .bind(s.exige(Permissao::EditarAgenda).is_ok())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let proximos: Vec<Proximo> = sqlx::query_as(
        "select id, inicio, profissional_id, tipo_id, situacao, serie_id from compromissos \
         where paciente_id = $1 and inicio > now() and situacao in ('marcado','confirmado') order by inicio limit 5",
    )
    .bind(paciente)
    .fetch_all(&mut *tx)
    .await?;
    let aceita = aceita_mensagem(&mut tx, paciente).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "proximos": proximos, "faltas_ano": p.faltas, "desmarcou_ano": p.desmarcou, "veio_ano": p.veio,
        "ultima_visita": p.ultima, "ultima_com": p.ultima_com, "aceita_mensagem": aceita, "telefone": p.telefone,
        // Quem paga pela ficha. Sem `id`, a clínica ainda não cadastrou este convênio.
        "convenio": p.paga.map(|nome| json!({ "id": p.paga_id, "nome": nome })),
    })))
}
