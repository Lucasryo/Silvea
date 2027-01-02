//! Quanto custa marcar cada serviço, com cada pessoa, para quem paga: particular ou um convênio. É a mesma regra
//! que o banco usa quando o atendimento termina (`produz_da_visita`), para a tela nunca prometer outro valor.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, erro::Busca, sessao::Quem};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::tipos::Dia;

#[derive(Deserialize)]
pub struct Pergunta {
    /// Sem ele, particular.
    convenio_id: Option<Uuid>,
    /// O dia do atendimento: o combinado com o convênio muda de tempos em tempos. Sem ele, hoje.
    dia: Option<Dia>,
}

pub async fn precos(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(p): Busca<Pergunta>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ReceberNoBalcao)
        .or_else(|_| s.exige(Permissao::VerFinanceiro))
        .or_else(|_| s.exige(Permissao::VenderPacote))
        .or_else(|_| s.exige(Permissao::LancarAtendimento))
        .or_else(|_| s.exige(Permissao::VerFaturamento))?;
    let mut tx = app.tx(&s).await?;
    let nome: Option<String> = match p.convenio_id {
        None => None,
        Some(id) => Some(
            sqlx::query_scalar("select nome from convenios where id = $1")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(Erro::NaoEncontrado)?,
        ),
    };
    let itens: Value = sqlx::query_scalar(
        "select coalesce(jsonb_agg(jsonb_build_object('tipo_id', t.id, 'procedimento_id', t.procedimento_id, \
             'preco', case when $2::uuid is null then t.preco when not t.fora_do_convenio then nullif(coalesce(k.preco, r.preco), 0) end, \
             'nao_paga', $2 is not null and t.fora_do_convenio, 'combinado', coalesce(k.preco, 0) > 0 and not t.fora_do_convenio, \
             'pessoas', case when $2 is null then (select coalesce(jsonb_object_agg(x.profissional_id, x.preco), '{}') \
                 from profissional_tipos x where x.tipo_id = t.id and x.preco is not null) else '{}' end) \
             order by t.ordem, t.nome), '[]') \
         from tipos_atendimento t \
         left join procedimentos r on $2 is not null and r.id = servico_do_tipo($1, t.id) \
         left join lateral (select preco_do_convenio($1, $2, r.id, coalesce($3, (now() at time zone $4)::date)) as preco) k on $2 is not null \
         where t.ativo",
    )
    .bind(s.clinica.id)
    .bind(p.convenio_id)
    .bind(p.dia)
    .bind(&s.clinica.fuso)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "convenio": nome, "itens": itens })))
}
