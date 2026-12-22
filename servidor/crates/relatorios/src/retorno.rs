//! O que voltou para a clínica porque alguém foi atrás. Só conta quem veio ou fechou de verdade, cada consulta uma
//! vez só, e todo número abre nos casos que o formam. Não promete que a pessoa não viria sozinha: diz o que aconteceu.

use axum::{Json, extract::State};
use nucleo::{App, Permissao, Resposta, erro::Busca, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::forma::{Dia, Hora, trecho};

const CASOS: usize = 300;
const TIPOS: [&str; 5] = ["espera", "campanha", "falta", "contato", "orcamento"];

#[derive(Deserialize)]
pub struct Pedido {
    de: Dia,
    ate: Dia,
}

#[derive(Serialize, FromRow)]
struct Caso {
    tipo: String,
    compromisso_id: Option<Uuid>,
    orcamento_id: Option<Uuid>,
    paciente_id: Option<Uuid>,
    paciente: Option<String>,
    profissional: Option<String>,
    /// O que foi feito para a pessoa voltar, e quando ela veio ou fechou.
    desde: Hora,
    quando: Hora,
    recebido: Option<i64>,
}

/// A ordem dos motivos é a de quem agiu mais perto da consulta. Vale só o primeiro horário marcado depois do que foi
/// feito: o segundo já é a pessoa voltando por conta própria.
const CONTA: &str = "\
with veio as materialized ( \
    select c.id, c.paciente_id, c.profissional_id, c.inicio, c.criado_em from compromissos c \
    where c.inicio >= $1 and c.inicio < $2 and c.situacao = 'finalizado' \
), motivo as ( \
    select 1 as ordem, 'espera' as tipo, v.id, e.criado_em as desde \
    from veio v join espera e on e.compromisso_id = v.id and e.situacao = 'marcado' \
    union all \
    select 2, 'campanha', v.id, m.enviada_em \
    from veio v join mensagens m on m.paciente_id = v.paciente_id and m.assunto in ('campanha', 'retorno') \
        and m.situacao = 'enviada' and m.enviada_em < v.criado_em and m.enviada_em > v.criado_em - interval '30 days' \
    union all \
    select 3, 'falta', v.id, f.inicio \
    from veio v join compromissos f on f.paciente_id = v.paciente_id and f.situacao = 'faltou' \
        and f.inicio < v.criado_em and f.inicio > v.criado_em - interval '30 days' \
    union all \
    select 4, 'contato', v.id, k.criado_em \
    from veio v join contatos k on k.paciente_id = v.paciente_id and k.apagado_em is null and k.criado_em <= v.criado_em \
    where not exists (select 1 from compromissos a where a.paciente_id = v.paciente_id and a.situacao = 'finalizado' \
        and a.inicio < v.inicio) \
), consulta as ( \
    select distinct on (v.id) m.tipo, v.id as compromisso_id, null::uuid as orcamento_id, v.paciente_id, \
        v.profissional_id, m.desde, v.inicio as quando \
    from motivo m join veio v on v.id = m.id \
    where m.tipo = 'espera' or not exists (select 1 from compromissos a where a.paciente_id = v.paciente_id \
        and a.id <> v.id and a.situacao <> 'cancelado' and a.criado_em > m.desde and a.criado_em < v.criado_em) \
    order by v.id, m.ordem, m.desde desc \
), caso as ( \
    select * from consulta \
    union all \
    select 'orcamento', null, o.id, o.paciente_id, o.profissional_id, x.desde, o.respondido_em \
    from orcamentos o cross join lateral (select max(k.quando) as desde from orcamento_contatos k \
        where k.orcamento_id = o.id and k.resposta <> 'fechou' and k.quando < o.respondido_em) x \
    where o.situacao = 'fechado' and o.respondido_em >= $1 and o.respondido_em < $2 and x.desde is not null \
) \
select k.tipo, k.compromisso_id, k.orcamento_id, case when $3 then k.paciente_id end as paciente_id, \
    case when $3 then coalesce(p.nome_social, p.nome) end as paciente, f.curto as profissional, k.desde, k.quando, \
    case when not $4 then null \
        when k.orcamento_id is not null then (select coalesce(sum(l.valor), 0)::bigint from lancamentos l \
            where l.orcamento_id = k.orcamento_id and l.tipo = 'entrada' and l.situacao = 'confirmado') \
        else (select coalesce(sum(l.valor), 0)::bigint from lancamentos l where l.compromisso_id = k.compromisso_id \
            and l.orcamento_id is null and l.tipo = 'entrada' and l.situacao = 'confirmado') end as recebido \
from caso k join pacientes p on p.id = k.paciente_id left join profissionais f on f.id = k.profissional_id \
order by k.quando desc, k.compromisso_id, k.orcamento_id";

pub async fn le(State(app): State<App>, Quem(s): Quem, Busca(b): Busca<Pedido>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerIndicadores)?;
    let (nome, dinheiro) =
        (s.permissoes.tem(Permissao::VerFichaPaciente), s.permissoes.tem(Permissao::VerFinanceiro));
    let mut tx = app.tx(&s).await?;
    let t = trecho(&mut tx, &s.clinica.fuso, b.de, b.ate).await?;
    let mut casos: Vec<Caso> = sqlx::query_as(CONTA)
        .bind(t.i_de)
        .bind(t.i_ate)
        .bind(nome)
        .bind(dinheiro)
        .fetch_all(&mut *tx)
        .await?;
    let mensalidade: Option<i64> = if dinheiro {
        sqlx::query_scalar(
            "select coalesce(c.valor, p.preco) from contratos c join planos p on p.id = c.plano_id",
        )
        .fetch_optional(&mut *tx)
        .await?
    } else {
        None
    };
    tx.commit().await?;

    let soma = |v: &[&Caso]| v.iter().map(|c| c.recebido).sum::<Option<i64>>().filter(|_| dinheiro);
    let grupos: Vec<Value> = TIPOS
        .iter()
        .map(|t| {
            let v: Vec<&Caso> = casos.iter().filter(|c| c.tipo == *t).collect();
            json!({ "tipo": t, "quantos": v.len(), "recebido": soma(&v) })
        })
        .collect();
    let total = json!({ "quantos": casos.len(), "recebido": soma(&casos.iter().collect::<Vec<_>>()) });
    let cortada = casos.len() > CASOS;
    casos.truncate(CASOS);
    Ok(Json(json!({
        "de": b.de, "ate": b.ate, "total": total, "grupos": grupos, "casos": casos, "cortada": cortada,
        "mensalidade": mensalidade,
    })))
}
