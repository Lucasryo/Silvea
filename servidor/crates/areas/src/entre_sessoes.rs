//! O tempo entre uma sessão e outra, numa linha só: presença, escalas e o humor que a pessoa marcou no celular. Só lê o
//! que já existe, e não conclui nada.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, areas,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    comum::{leu, so_a_dela},
    fichas,
};

#[derive(Deserialize)]
pub struct Filtro {
    dias: Option<i32>,
}

const ESCALAS: [(&str, i32); 2] = [("phq9", 27), ("gad7", 21)];

pub async fn ve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    let dias = f.dias.unwrap_or(90);
    if !(7..=730).contains(&dias) {
        return Err(Erro::invalido("fora_da_faixa", "Escolha de 7 a 730 dias."));
    }
    let modelos = app.modulo_ligado(&s, "modelos_especialidade").await?;
    let com_humor = app.modulo_ligado(&s, "para_casa").await?;
    let mut tx = app.tx(&s).await?;
    leu(&mut tx, &s, paciente).await?;
    let area = so_a_dela(&mut tx, &s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    // A escala é de quem a usa: a outra profissão não vê nem que existe.
    let com_escalas = modelos && fichas::da_area(area).iter().any(|f| ESCALAS.iter().any(|e| e.0 == f.id));
    // Uma ida só. O período é de dias inteiros na hora da clínica, e hoje conta até agora. Em `s` vem o horário da
    // agenda com o atendimento dele, e o atendimento que nasceu sem horário.
    let (de, ate, sessoes, pontos, humor): (String, String, Value, Value, Value) = sqlx::query_as(
        "with h as (select (now() at time zone $2)::date as hoje), \
         r as (select hoje, hoje - $3 + 1 as de, (hoje - $3 + 1)::timestamp at time zone $2 as desde from h), \
         s as (select c.inicio as quando, a.id as atendimento_id, coalesce(a.profissional_id, c.profissional_id) as com, \
                   case when a.id is not null or c.situacao in ('chegou', 'atendimento', 'finalizado') then 'veio' \
                        when c.situacao = 'faltou' then 'faltou' else 'desmarcou' end as como \
               from r, compromissos c left join atendimentos a on a.clinica_id = c.clinica_id and a.compromisso_id = c.id and a.enganado_em is null \
               where c.paciente_id = $1 and c.inicio >= r.desde and c.inicio <= now() \
                 and (coalesce(a.profissional_id, c.profissional_id) = any($8)) is not true \
                 and (a.id is not null or c.situacao not in ('marcado', 'confirmado')) \
                 and not (c.pelo_atendimento and c.situacao = 'cancelado') \
               union all \
               select a.comecou_em, a.id, a.profissional_id, 'veio' from r, atendimentos a \
               where a.paciente_id = $1 and a.compromisso_id is null and a.enganado_em is null and a.comecou_em >= r.desde \
                 and (a.profissional_id = any($8)) is not true), \
         e as (select v.ficha, v.id, v.quando, v.contas from r, avaliacoes v \
               where $4 and v.paciente_id = $1 and v.ficha = any($6) and v.quando >= r.desde and v.contas ? 'soma' and (v.feita_por = any($9)) is not true \
                 and not exists (select from atendimentos t where t.clinica_id = v.clinica_id and t.id = v.atendimento_id and t.enganado_em is not null)), \
         m as (select m.dia, round(avg(m.nota), 1)::float8 as media, count(*) as vezes \
               from r, casa_programas p join casa_marcas m on m.clinica_id = p.clinica_id and m.programa_id = p.id \
               where $5 and p.paciente_id = $1 and ($7::text is null or p.area is null or p.area = $7) and m.pergunta = 'humor' and m.nota is not null \
                 and m.desmarcada_em is null and m.dia between r.de and r.hoje group by m.dia) \
         select to_char(r.de, 'YYYY-MM-DD'), to_char(r.hoje, 'YYYY-MM-DD'), \
             (select coalesce(jsonb_agg(jsonb_build_object('quando', x.quando, 'como', x.como, 'atendimento_id', x.atendimento_id, \
                     'com', jsonb_build_object('id', f.id, 'nome', f.nome)) order by x.quando), '[]') \
                 from (select * from s order by quando desc limit 500) x join profissionais f on f.id = x.com), \
             (select coalesce(jsonb_agg(jsonb_build_object('ficha', x.ficha, 'item', jsonb_build_object('id', x.id, 'quando', x.quando, \
                     'total', x.contas -> 'soma', 'faixa', x.contas -> 'faixa')) order by x.quando), '[]') \
                 from (select e.*, row_number() over (partition by ficha order by quando desc) as n from e) x where x.n <= 200), \
             (select coalesce(jsonb_agg(jsonb_build_object('dia', m.dia, 'media', m.media, 'vezes', m.vezes) order by m.dia), '[]') from m) \
         from r",
    )
    .bind(paciente)
    .bind(&s.clinica.fuso)
    .bind(dias)
    .bind(com_escalas)
    .bind(com_humor)
    .bind(ESCALAS.map(|e| e.0).as_slice())
    .bind(area)
    .bind(outra.profissionais)
    .bind(outra.usuarios)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let vazia = vec![];
    let pontos = pontos.as_array().unwrap_or(&vazia);
    let escalas: Vec<Value> = ESCALAS
        .iter()
        .map(|(id, maximo)| {
            let itens: Vec<&Value> = pontos.iter().filter(|p| p["ficha"] == *id).map(|p| &p["item"]).collect();
            json!({ "ficha": id, "nome": fichas::acha(id).ok().map(|f| f.nome), "maximo": maximo, "itens": itens })
        })
        .collect();
    Ok(Json(json!({
        "de": de, "ate": ate, "sessoes": sessoes,
        "escalas": com_escalas.then_some(escalas),
        "humor": com_humor.then_some(humor),
    })))
}
