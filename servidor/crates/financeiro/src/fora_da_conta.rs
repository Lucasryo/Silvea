//! O atendimento feito que não virou produção: quem atendeu não recebe por ele, e ninguém saberia. Aparece no Repasses,
//! com nome e valor, e um toque leva para a conta. A linha nasce por `produz_da_visita`, a mesma do fim da consulta.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, Sessao, auditoria, banco::Tx, erro::Corpo, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::tipos::{Dia, Mes};

/// Quantos vão na tela. O resto está na contagem, e entra junto com quem conta todos.
const CABEM: i32 = 50;
/// Quantos um toque leva de uma vez.
const LEVA: usize = 1000;

#[derive(Serialize, FromRow)]
pub struct Visita {
    id: Uuid,
    dia: Dia,
    paciente: String,
    servico: String,
    profissional: Jsonb<Value>,
    /// Vazio é convênio sem preço combinado.
    valor: Option<i64>,
    /// `conta` entra com um toque. `convenio` espera a clínica dizer o convênio e o serviço, na tela dele.
    porque: String,
    convenio: Option<String>,
}

#[derive(Serialize, Default)]
pub struct Fora {
    /// Quantos entram com um toque, e quanto somam.
    n: i64,
    soma: i64,
    /// Quantos esperam a resposta em Convênios.
    convenio: i64,
    itens: Vec<Visita>,
}

/// `$1` fuso, `$2` mês. As visitas dos doze meses até o fim deste. Quem decide o que é cobrado são as mesmas perguntas de
/// `produz_da_visita`: visita sem preço e sem cobrança não aparece, porque a clínica não disse que cobra. Linha que
/// alguém cancelou à mão foi decidida; a que o desfazer tirou volta para cá.
macro_rules! fora {
    () => {
        "with visitas as (select c.id, c.inicio, (c.inicio at time zone $1)::date as dia, coalesce(p.nome_social, p.nome) as paciente, \
             t.nome as servico, jsonb_build_object('id', f.id, 'nome', f.nome, 'curto', f.curto) as profissional, \
             c.clinica_id, c.paciente_id, pac.valor as do_pacote, coalesce(pt.preco, t.preco) as preco, t.fora_do_convenio, \
             convenio_da_visita(c.clinica_id, c.convenio_id, nullif(p.convenio, 'Particular'), p.convenio_id) as convenio_id, \
             nullif(p.convenio, 'Particular') as texto, servico_do_tipo(c.clinica_id, c.tipo_id) as servico_id, \
             pac.valor is null and not c.particular \
               and (c.convenio_id is not null or coalesce(p.convenio, 'Particular') <> 'Particular') as de_convenio \
           from compromissos c join pacientes p on p.id = c.paciente_id join tipos_atendimento t on t.id = c.tipo_id \
           join profissionais f on f.id = c.profissional_id \
           left join profissional_tipos pt on pt.tipo_id = c.tipo_id and pt.profissional_id = c.profissional_id \
           left join lateral (select k.preco / k.total as valor from pacote_usos u join pacotes k on k.id = u.pacote_id \
             where u.compromisso_id = c.id and u.vale limit 1) pac on true \
           where c.situacao = 'finalizado' \
             and c.inicio >= (($2::date - interval '11 months') at time zone $1) \
             and c.inicio < (($2::date + interval '1 month') at time zone $1) \
             and not exists (select 1 from producao o where o.compromisso_id = c.id and (o.situacao <> 'cancelado' \
               or coalesce(o.explicacao, '') not in ('Desfeito', 'O atendimento foi reaberto', 'O atendimento mudou'))) \
             and not exists (select 1 from atendimentos a where a.compromisso_id = c.id and a.enganado_em is not null)), \
         fora as (select v.id, v.inicio, v.dia, v.paciente, v.servico, v.profissional, \
             case when v.de_convenio then 'convenio' else 'conta' end as porque, \
             case when v.de_convenio then coalesce(k.nome, v.texto) end as convenio, \
             case when v.de_convenio then nullif(preco_do_convenio(v.clinica_id, v.convenio_id, v.servico_id, v.dia), 0) \
                  when v.do_pacote is not null then v.do_pacote \
                  when v.preco > 0 then v.preco else cobrado_na_visita(v.clinica_id, v.id) end as valor \
           from visitas v left join convenios k on k.id = v.convenio_id \
           where case when v.de_convenio then not v.fora_do_convenio when v.do_pacote is not null then true else \
             not exists (select 1 from clube_usos u where u.paciente_id = v.paciente_id and u.desfeito_em is null \
                           and (u.compromisso_id = v.id or u.dia = v.dia)) \
             and not exists (select 1 from orcamentos o join lancamentos l on l.orcamento_id = o.id and l.situacao <> 'cancelado' \
                               where o.paciente_id = v.paciente_id and o.situacao = 'fechado' \
                                 and o.respondido_em > now() - interval '12 months') end) "
    };
}

pub async fn acha(tx: &mut Tx, s: &Sessao, mes: Mes) -> Resposta<Fora> {
    let (n, soma, convenio, ids): (i64, i64, i64, Option<Vec<Uuid>>) = sqlx::query_as(concat!(
        fora!(),
        "select count(*) filter (where porque = 'conta' and valor > 0), \
           coalesce(sum(valor) filter (where porque = 'conta' and valor > 0), 0)::bigint, \
           count(*) filter (where porque = 'convenio'), \
           (array_agg(id order by inicio desc, id desc) filter (where porque = 'convenio' or valor > 0))[1:$3] from fora"
    ))
    .bind(&s.clinica.fuso)
    .bind(mes)
    .bind(CABEM)
    .fetch_one(&mut **tx)
    .await?;
    // O comum é não haver nenhum, e aí não se lê a lista.
    let Some(ids) = ids else {
        return Ok(Fora::default());
    };
    // A conta já disse quais vão na tela: a lista vai direto nelas, sem passar de novo pelo ano inteiro.
    let itens = sqlx::query_as(concat!(
        fora!(),
        "select id, dia, paciente, servico, profissional, valor, porque, convenio from fora \
         where id = any($3) order by inicio desc, id desc"
    ))
    .bind(&s.clinica.fuso)
    .bind(mes)
    .bind(ids)
    .fetch_all(&mut **tx)
    .await?;
    Ok(Fora { n, soma, convenio, itens })
}

#[derive(Deserialize)]
pub struct Contar {
    mes: Mes,
    /// Só estas. Sem a lista, todas as que o mês mostra.
    visitas: Option<Vec<Uuid>>,
}

/// `POST /repasses/contar`: leva para a conta o que ficou de fora. O que ganhou conta nesse meio tempo não entra de novo.
pub async fn conta(State(app): State<App>, Quem(s): Quem, Corpo(c): Corpo<Contar>) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    app.exige_modulo(&s, "repasses").await?;
    if c.visitas.as_ref().is_some_and(|v| v.is_empty() || v.len() > LEVA) {
        return Err(Erro::invalido("visitas_invalidas", "Escolha de 1 a 1000 atendimentos."));
    }
    let mut tx = app.tx(&s).await?;
    let ids: Vec<Uuid> = sqlx::query_scalar(concat!(
        fora!(),
        "select id from fora where porque = 'conta' and valor > 0 and ($3::uuid[] is null or id = any($3)) \
         order by inicio, id limit 1000"
    ))
    .bind(&s.clinica.fuso)
    .bind(c.mes)
    .bind(&c.visitas)
    .fetch_all(&mut *tx)
    .await?;
    if ids.is_empty() {
        // Visita que não é desta clínica cai aqui também: a busca não a enxerga.
        return Err(Erro::conflito("nada_a_contar", "Estes atendimentos já estão na conta."));
    }
    let quantos: i64 = sqlx::query_scalar("select count(produz_da_visita($1, x)) from unnest($2::uuid[]) x")
        .bind(s.clinica.id)
        .bind(&ids)
        .fetch_one(&mut *tx)
        .await?;
    let um = ids.first().copied().filter(|_| ids.len() == 1);
    auditoria::registra(&mut tx, &s, "contou", "producao", um, Some(json!({ "quantos": quantos }))).await?;
    tx.commit().await?;
    Ok(Json(json!({ "quantos": quantos })))
}
