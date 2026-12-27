//! O serviço que se cobra à parte: o exame, o curativo, a aplicação que alguém fez durante a visita. A pessoa escolhe
//! na tabela, e o valor cai na conta na hora. Ninguém digita preço, e a consulta continua sendo cobrada como sempre.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Corpo},
    eventos, novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::{FromRow, types::Json as J};
use uuid::Uuid;

use crate::tipos::{Dia, com_historico, escrita, traduz};

/// Quem lança atendimento faz por qualquer um. Quem atende, só na própria visita, e sem ver preço.
fn lanca(s: &Sessao) -> bool {
    s.exige(Permissao::LancarAtendimento).or_else(|_| s.exige(Permissao::EditarFinanceiro)).is_ok()
}

fn exige(s: &Sessao, compromisso: Option<Uuid>) -> Resposta<()> {
    if lanca(s) {
        return Ok(());
    }
    s.exige(Permissao::EditarProntuario)?;
    if compromisso.is_some() && s.profissional.is_some() { Ok(()) } else { Err(Erro::SemAcesso) }
}

/// Onde o serviço foi feito, e de quem é.
#[derive(FromRow)]
struct Onde {
    paciente: Uuid,
    /// Quem atendeu. Sem horário, quem anota é que diz.
    profissional: Option<Uuid>,
    dia: Dia,
    convenio: Option<Uuid>,
    convenio_nome: Option<String>,
    /// O serviço da própria visita, que já se cobra sozinho.
    dela: Option<Uuid>,
    caiu: bool,
}

async fn onde(tx: &mut Tx, s: &Sessao, compromisso: Option<Uuid>, paciente: Option<Uuid>) -> Resposta<Onde> {
    let sql = match (compromisso, paciente) {
        (Some(_), None) => {
            "select x.*, v.nome as convenio_nome from (select c.paciente_id as paciente, c.profissional_id as profissional, \
                least((c.inicio at time zone $2)::date, (now() at time zone $2)::date) as dia, \
                case when not c.particular then convenio_da_visita(c.clinica_id, c.convenio_id, nullif(p.convenio, 'Particular'), p.convenio_id) end as convenio, \
                servico_do_tipo(c.clinica_id, c.tipo_id) as dela, c.situacao in ('cancelado','faltou') as caiu \
              from compromissos c join pacientes p on p.id = c.paciente_id where c.id = $1) x \
             left join convenios v on v.id = x.convenio"
        }
        (None, Some(_)) => {
            "select x.*, v.nome as convenio_nome from (select p.id as paciente, null::uuid as profissional, \
                (now() at time zone $2)::date as dia, \
                convenio_da_visita(p.clinica_id, null, nullif(p.convenio, 'Particular'), p.convenio_id) as convenio, \
                null::uuid as dela, false as caiu from pacientes p where p.id = $1) x \
             left join convenios v on v.id = x.convenio"
        }
        _ => return Err(Erro::invalido("sem_visita", "Diga o horário ou a pessoa.")),
    };
    let o: Onde = sqlx::query_as(sql)
        .bind(compromisso.or(paciente))
        .bind(&s.clinica.fuso)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    if lanca(s) || o.profissional == s.profissional { Ok(o) } else { Err(Erro::SemAcesso) }
}

#[derive(Deserialize)]
pub struct Qual {
    compromisso_id: Option<Uuid>,
    paciente_id: Option<Uuid>,
}

/// `GET /producao/a-parte`: o que dá para escolher e o que já foi anotado nesta visita.
pub async fn ve(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Qual>) -> Resposta<Json<Value>> {
    exige(&s, q.compromisso_id)?;
    let mut tx = app.tx(&s).await?;
    let o = onde(&mut tx, &s, q.compromisso_id, q.paciente_id).await?;
    let J(v): J<Value> = sqlx::query_scalar(
        "select jsonb_build_object( \
           'convenio', case when $3::uuid is not null then jsonb_build_object('id', $3::uuid, 'nome', $4::text) end, \
           'quem', case when $1::uuid is null then coalesce((select jsonb_agg(jsonb_build_object('id', f.id, 'nome', f.curto) order by f.ordem, f.id) \
               from profissionais f where f.ativo), '[]') end, \
           'servicos', coalesce((select jsonb_agg(jsonb_build_object('id', p.id, 'nome', p.nome, \
                 'preco', case when $5 then p.preco end, \
                 'na_agenda', exists (select 1 from tipos_atendimento t where t.ativo and (t.procedimento_id = p.id or sem_acento(t.nome) = sem_acento(p.nome)))) \
               order by p.nome, p.id) \
               from (select * from procedimentos x where x.ativo and x.id is distinct from $2 order by x.nome limit 2000) p), '[]'), \
           'feitos', coalesce((select jsonb_agg(jsonb_build_object('id', d.id, 'nome', p.nome, 'valor', case when $5 then d.valor end, \
                 'convenio', d.convenio_id is not null, 'pago', d.situacao = 'recebido') order by d.id) \
               from producao d join procedimentos p on p.id = d.procedimento_id \
               where d.a_parte_de = $1 and d.parte_de is null and d.situacao <> 'cancelado'), '[]'))",
    )
    .bind(q.compromisso_id)
    .bind(o.dela)
    .bind(o.convenio)
    .bind(o.convenio_nome)
    .bind(lanca(&s))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Feito {
    id: Option<Uuid>,
    /// A visita em que foi feito. Sem ela, a pessoa e quem fez.
    compromisso_id: Option<Uuid>,
    paciente_id: Option<Uuid>,
    profissional_id: Option<Uuid>,
    procedimento_id: Uuid,
    /// Quem paga, quando a visita é de convênio: `true` é o convênio, `false` é a própria pessoa.
    convenio: Option<bool>,
}

/// `POST /producao/a-parte`: o serviço foi feito. Nasce a conta em aberto da pessoa, ou a linha do convênio.
pub async fn faz(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Feito>,
) -> Resposta<(StatusCode, Json<Value>)> {
    exige(&s, n.compromisso_id)?;
    let (id, conta) = (n.id.unwrap_or_else(novo_id), novo_id());
    let mut tx = app.tx(&s).await?;
    let o = onde(&mut tx, &s, n.compromisso_id, n.paciente_id).await?;
    if o.caiu {
        return Err(Erro::conflito("visita_nao_houve", "Esta visita foi cancelada ou a pessoa faltou."));
    }
    if o.dela == Some(n.procedimento_id) {
        return Err(Erro::conflito(
            "e_da_visita",
            "Este serviço é o da própria visita, e já entra na conta.",
        ));
    }
    let Some(quem) = o.profissional.or(n.profissional_id) else {
        return Err(Erro::invalido("sem_quem_fez", "Diga quem fez."));
    };
    let convenio = match (o.convenio, n.convenio) {
        (Some(_), None) => return Err(Erro::invalido("quem_paga", "Diga quem paga este serviço.")),
        (None, Some(true)) => {
            return Err(Erro::invalido("sem_convenio", "Esta visita não tem convênio da clínica."));
        }
        (c, Some(true)) => c,
        _ => None,
    };
    let fez: Option<i32> = escrita(
        concat!(
            "with x as (select p.id, p.nome, coalesce(preco_do_convenio($1, $7, p.id, $9), p.preco) as valor \
                          from procedimentos p where p.id = $6 and p.ativo), \
                  o as (insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, convenio_id, a_parte_de, \
                          dia, valor, lancamento_id) \
                        select $1, $3, f.id, $5, x.id, $7, $8, $9, x.valor, case when $7 is null and x.valor > 0 then $10 end \
                          from x join profissionais f on f.id = $4 and f.ativo \
                        on conflict (clinica_id, id) do nothing returning id, versao, valor, lancamento_id), \
                  l as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, criado_por) \
                        select $1, o.lancamento_id, 'entrada', x.nome, 'atendimentos', o.valor, h.hoje, h.hoje, $5, $2 \
                          from o, x, (select (now() at time zone $11)::date as hoje) h where o.lancamento_id is not null), \
                  m as (select o.id, o.versao, jsonb_build_object('servico', x.nome, 'valor', o.valor) as detalhe from o, x)",
            com_historico!("fez", "producao")
        ),
        &s,
    )
    .bind(id)
    .bind(quem)
    .bind(o.paciente)
    .bind(n.procedimento_id)
    .bind(convenio)
    .bind(n.compromisso_id)
    .bind(o.dia)
    .bind(conta)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let (J(v), conta): (J<Value>, Option<Uuid>) = sqlx::query_as(
        "select jsonb_build_object('id', d.id, 'nome', p.nome, 'valor', case when $2 then d.valor end, \
            'convenio', d.convenio_id is not null, 'pago', d.situacao = 'recebido', 'lancamento_id', d.lancamento_id), d.lancamento_id \
         from producao d join procedimentos p on p.id = d.procedimento_id where d.id = $1",
    )
    .bind(id)
    .bind(lanca(&s))
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if fez.is_some()
        && let Some(l) = conta
    {
        eventos::publica(&mut tx, s.clinica.id, "caixa", l, 1).await?;
    }
    tx.commit().await?;
    Ok((if fez.is_some() { StatusCode::CREATED } else { StatusCode::OK }, Json(v)))
}
