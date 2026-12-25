//! As ligações das clínicas com fora, somadas: quantas usam, quanto dá certo, quem está com problema. Se o outro lado
//! caiu para todo mundo, a equipe para aquela ligação em todas, com o motivo que as clínicas leem.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    erro::{Busca, Caminho, Corpo},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::{historia, medido},
    pecas::Tela,
    quem::{Opera, Quem},
};

const PAGINA: usize = 50;
/// As que existem hoje. As que esperam contrato não têm o que somar.
const LIGACOES: [(&str, &str); 7] = [
    ("chaves", "Chaves de acesso"),
    ("avisos", "Avisos para outros sistemas"),
    ("calendario", "Calendário"),
    ("whatsapp_oficial", "WhatsApp oficial"),
    ("botao_no_site", "Botão no site"),
    ("automacao", "Automação"),
    ("ia", "IAs ligadas"),
];

fn nome(id: &str) -> Resposta<&'static str> {
    LIGACOES.iter().find(|l| l.0 == id).map(|l| l.1).ok_or(Erro::NaoEncontrado)
}

pub async fn lista(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let faz = async {
        let l: Vec<J<Value>> = sqlx::query_scalar(
            "with u as materialized (select * from ligacoes_em_uso) \
             select jsonb_build_object('id', l.id, 'nome', l.nome, 'clinicas', count(u.clinica_id), \
                 'certas', coalesce(sum(u.certas), 0), 'erradas', coalesce(sum(u.erradas), 0), 'esperando', coalesce(sum(u.esperando), 0), \
                 'parada', (select jsonb_build_object('motivo', p.motivo, 'desde', p.desde, 'quem', q.nome) from ligacoes_paradas p \
                    left join plataforma_usuarios q on q.id = p.quem where p.ligacao = l.id), \
                 'com_problema', (select coalesce(jsonb_agg(to_jsonb(x)), '[]') from ( \
                    select jsonb_build_object('id', c.id, 'nome', c.nome) as clinica, y.ultimo_erro as erro, y.erradas, y.ultima_em as desde \
                    from u y join clinicas c on c.id = y.clinica_id where y.ligacao = l.id and y.com_problema order by y.erradas desc, c.nome limit 20) x)) \
             from unnest($1::text[], $2::text[]) with ordinality l(id, nome, o) left join u on u.ligacao = l.id group by l.id, l.nome, l.o order by l.o",
        )
        .bind(LIGACOES.map(|l| l.0).as_slice())
        .bind(LIGACOES.map(|l| l.1).as_slice())
        .fetch_all(&casa.banco)
        .await?;
        Ok(json!({ "itens": l }))
    };
    casa.guarda(Tela::Ligacoes, 15, faz).await.map(Json)
}

#[derive(Deserialize)]
pub struct Parar {
    motivo: String,
}
/// Ninguém perde o que configurou: a fila espera e anda quando voltar.
pub async fn para(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Caminho(id): Caminho<String>,
    Corpo(p): Corpo<Parar>,
) -> Resposta<StatusCode> {
    let nome = nome(&id)?;
    let motivo = medido(&p.motivo, 3, 300, "Motivo")?;
    let mut tx = casa.tx().await?;
    sqlx::query(
        "insert into ligacoes_paradas (ligacao, motivo, quem) values ($1, $2, $3) on conflict (ligacao) do update set motivo = $2, quem = $3",
    )
    .bind(&id)
    .bind(&motivo)
    .bind(q.id)
    .execute(&mut *tx)
    .await?;
    historia(&mut tx, &q, "parou_ligacao", None, json!({ "ligacao": id, "nome": nome, "motivo": motivo }))
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn volta(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Caminho(id): Caminho<String>,
) -> Resposta<StatusCode> {
    let nome = nome(&id)?;
    let mut tx = casa.tx().await?;
    let voltou = sqlx::query("delete from ligacoes_paradas where ligacao = $1")
        .bind(&id)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        == 1;
    if voltou {
        historia(&mut tx, &q, "voltou_ligacao", None, json!({ "ligacao": id, "nome": nome })).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Filtro {
    clinica: Option<Uuid>,
    situacao: Option<String>,
    cursor: Option<Uuid>,
}
/// `GET /plataforma/dev/entregas`: cada aviso que saiu. Sem o corpo, sem o nome do aviso e sem o endereço.
pub async fn entregas(State(casa): State<Casa>, _q: Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    if f.situacao.as_deref().is_some_and(|s| !["certa", "errada", "espera"].contains(&s)) {
        return Err(Erro::invalido("situacao_desconhecida", "Escolha certa, errada ou espera."));
    }
    let mut l: Vec<J<Value>> = sqlx::query_scalar(
        "select to_jsonb(x) from (select e.id, coalesce(e.terminou_em, e.aconteceu_em) as quando, jsonb_build_object('id', c.id, 'nome', c.nome) as clinica, \
             e.aviso_id as aviso, e.tipo as evento, case when e.situacao = 'mandando' then 'espera' else e.situacao end as situacao, e.status, e.ms, \
             e.tentativa, e.erro, e.proxima_em \
           from ligacoes_entregas e join clinicas c on c.id = e.clinica_id \
           where e.situacao <> 'retirada' and ($1::uuid is null or e.clinica_id = $1) \
             and ($2::text is null or e.situacao = $2 or ($2 = 'espera' and e.situacao = 'mandando')) \
             and ($3::uuid is null or (e.aconteceu_em, e.id) < (select a.aconteceu_em, a.id from ligacoes_entregas a where a.id = $3 limit 1)) \
           order by e.aconteceu_em desc, e.id desc limit $4) x",
    )
    .bind(f.clinica)
    .bind(&f.situacao)
    .bind(f.cursor)
    .bind(PAGINA as i64 + 1)
    .fetch_all(&casa.banco)
    .await?;
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let cursor = l.last().filter(|_| mais).map(|c| c["id"].clone());
    Ok(Json(json!({ "itens": l, "cursor": cursor })))
}
