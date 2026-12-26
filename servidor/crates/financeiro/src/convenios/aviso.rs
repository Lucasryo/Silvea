//! O que falta para o convênio pagar, dito antes: ao marcar, na chegada e no pé do atendimento. Não leva valor
//! nenhum, porque quem marca e quem atende não vê esse dinheiro. Clínica só particular recebe sempre `null`.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, erro::Busca, sessao::Quem};
use serde::Deserialize;
use serde_json::Value;
use sqlx::types::Json as J;
use uuid::Uuid;

use crate::tipos::{Dia, confere_dia};

#[derive(Deserialize)]
pub struct Qual {
    /// Um horário que já existe.
    compromisso_id: Option<Uuid>,
    /// Ou o que se está marcando.
    paciente_id: Option<Uuid>,
    tipo_id: Option<Uuid>,
    dia: Option<Dia>,
}

/// `GET /convenios/aviso`
pub async fn ve(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Qual>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerAgenda)?;
    confere_dia(q.dia)?;
    if q.compromisso_id.is_none() && (q.paciente_id.is_none() || q.tipo_id.is_none()) {
        return Err(Erro::invalido("pedido_invalido", "Diga o horário, ou o paciente e o tipo."));
    }
    let mut tx = app.tx(&s).await?;
    let v: Option<J<Value>> = sqlx::query_scalar(
        "with q as (select c.clinica_id, c.id, c.paciente_id, c.tipo_id, c.convenio_id, (c.inicio at time \
         zone $1)::date as dia, c.particular from compromissos c where c.id = $2 \
           union all select clinica_atual(), null, $3, $4, null, coalesce($5, (now() at time zone \
           $1)::date), false where $2 is null), \
         v as (select q.*, nullif(p.convenio, 'Particular') as texto, p.convenio_validade as validade, \
         nullif(trim(f.carteirinha), '') as carteirinha, \
             convenio_da_visita(q.clinica_id, q.convenio_id, nullif(p.convenio, 'Particular'), p.convenio_id) as quem, \
             servico_do_tipo(q.clinica_id, q.tipo_id) as servico, t.nome as tipo, t.fora_do_convenio \
           from q join pacientes p on p.id = q.paciente_id join tipos_atendimento t on t.id = q.tipo_id \
           left join pacientes_ficha f on f.paciente_id = p.id), \
         a as (select x.*, x.sessoes - x.usadas as restam from v join autorizacoes x on x.paciente_id = \
         v.paciente_id and x.convenio_id = v.quem \
           left join procedimentos r on r.id = v.servico \
           where x.procedimento_id = v.servico or x.procedimento_id is null and \
           (position(sem_acento(v.tipo) in sem_acento(x.descricao)) > 0 \
             or position(sem_acento(r.nome) in sem_acento(x.descricao)) > 0)), \
         boa as (select a.* from a, v where a.situacao = 'autorizada' and (a.vence_em is null or a.vence_em \
         >= v.dia) and (a.sessoes is null or a.usadas < a.sessoes) \
           order by a.procedimento_id is null, a.vence_em nulls last, a.pedida_em, a.id limit 1), \
         feita as (select o.senha, o.autorizacao_id, o.entrega_id from v join producao o on \
         o.compromisso_id = v.id and o.situacao <> 'cancelado' and o.convenio_id is not null order by \
         o.automatica desc limit 1) \
         select case when v.particular or v.quem is null and v.texto is null then 'null'::jsonb else jsonb_build_object( \
           'convenio', coalesce((select nome from convenios where id = v.quem), v.texto), 'convenio_id', \
           v.quem, 'dia', v.dia, 'servico', coalesce((select nome from procedimentos where id = v.servico), \
           v.tipo), \
           'procedimento_id', v.servico, 'nao_cobra', v.fora_do_convenio, \
           'validade', v.validade, 'carteirinha', v.carteirinha is not null, 'pede_senha', \
           coalesce(s.pede_senha, false), 'papel', s.papel, \
           'feita', exists (select 1 from feita), 'senha', coalesce((select senha from feita), (select \
           senha from boa)), \
           'autorizacao', (select jsonb_build_object('id', b.id, 'descricao', b.descricao, 'sessoes', \
           b.sessoes, 'restam', b.restam, 'vence_em', b.vence_em) from boa b), \
           'pedida', exists (select 1 from a where a.situacao = 'pedida'), \
           'venceu', (select max(a.vence_em) from a where a.situacao = 'autorizada' and a.vence_em < v.dia \
           and not exists (select 1 from boa)), \
           'falta', to_jsonb(array_remove(array[ \
             case when v.quem is null then 'cadastro' end, \
             case when v.validade < v.dia then 'carteirinha_vencida' when v.quem is not null and \
             v.carteirinha is null then 'carteirinha' end, \
             case when s.pede_senha and not exists (select 1 from boa) and (select f.senha is null and \
             f.autorizacao_id is null from feita f) is not false then 'senha' end], null))) end \
         from v left join convenio_servicos s on s.convenio_id = v.quem and s.procedimento_id = v.servico",
    )
    .bind(&s.clinica.fuso)
    .bind(q.compromisso_id)
    .bind(q.paciente_id)
    .bind(q.tipo_id)
    .bind(q.dia)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    v.map(|J(v)| Json(v)).ok_or(Erro::NaoEncontrado)
}
