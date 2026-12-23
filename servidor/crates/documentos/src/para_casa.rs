//! O que fazer em casa hoje, no celular do paciente. Ele marca, responde e desmarca no mesmo dia. O programa é da
//! equipe, em `areas`: aqui entra só a marca.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Resposta, banco::Tx, clinica::Clinica, erro::Corpo, modulos, novo_id};
use serde::Deserialize;
use serde_json::Value;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::{
    links::Assunto,
    paciente::{Conteudo, apelido},
    porta::{Aberto, Batida},
    texto::{aceita_opcional, dia},
};

/// Marcas de um dia num programa, contando as desmarcadas. O máximo de verdade é 120: 20 itens, 6 vezes cada.
const NUM_DIA: i64 = 400;

/// Os itens de hoje com o que já foi marcado, a semana e o próximo dia com alguma coisa. Sem quem, o programa
/// encerrou, acabou ou o módulo saiu: o link não abre.
pub async fn para_o_paciente(tx: &mut Tx, app: &App, c: &Clinica, l: &Aberto) -> Resposta<Conteudo> {
    let ajustes = app.ajustes(c.id).await?;
    if modulos::acha("para_casa").is_none_or(|m| modulos::estado(&ajustes, m) == "desligado") {
        return Ok(None);
    }
    Ok(sqlx::query_as(concat!(
        "select ",
        apelido!(),
        ", jsonb_build_object('nome', c.nome, 'recado', c.recado, 'de', c.de, 'ate', c.ate, 'dia', h.hoje, \
             'por', (select jsonb_build_object('nome', coalesce(f.nome, u.nome), 'conselho', f.conselho) from usuarios u \
                 left join profissionais f on f.clinica_id = u.clinica_id and f.usuario_id = u.id \
                 where u.clinica_id = c.clinica_id and u.id = c.criado_por limit 1), \
             'hoje', (select coalesce(jsonb_agg((i.v - '{dias,desde}'::text[]) || jsonb_build_object('marcas', \
                     (select coalesce(jsonb_agg(jsonb_build_object('id', m.id, 'vez', m.vez, 'quando', m.quando, 'nota', m.nota, \
                             'texto', m.texto) order by m.vez), '[]') \
                      from casa_marcas m where m.clinica_id = c.clinica_id and m.programa_id = c.id and m.dia = h.hoje \
                         and m.item_id = (i.v ->> 'id')::uuid and m.desmarcada_em is null)) order by i.n), '[]') \
                 from jsonb_array_elements(c.itens) with ordinality i(v, n) where h.hoje >= c.de \
                     and (i.v -> 'dias' = '[]' or i.v -> 'dias' @> to_jsonb(extract(dow from h.hoje)::int))), \
             'semana', (select coalesce(jsonb_agg(jsonb_build_object('dia', s.dia, 'feitos', s.feitos, 'total', s.total) order by s.dia), '[]') \
                 from (select x.dia, sum(x.feitos) as feitos, sum(x.vezes) as total from casa_semana(c, $2) x group by x.dia) s), \
             'proximo_dia', (select min(d.dia) from (select greatest(h.hoje + 1, c.de) + g as dia from generate_series(0, 6) g) d \
                 where (c.ate is null or d.dia <= c.ate) and exists (select from jsonb_array_elements(c.itens) i(v) \
                     where i.v -> 'dias' = '[]' or i.v -> 'dias' @> to_jsonb(extract(dow from d.dia)::int)))) \
         from casa_programas c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
             cross join (select (now() at time zone $2)::date as hoje) h \
         where c.id = $1 and c.situacao = 'andando' and (c.ate is null or c.ate >= h.hoje)"
    ))
    .bind(l.assunto_id)
    .bind(&c.fuso)
    .fetch_optional(&mut **tx)
    .await?)
}

/// O programa preso até o fim: dois toques entram em fila, e quem edita espera.
#[derive(sqlx::FromRow)]
struct Programa {
    paciente_id: Uuid,
    versao: i32,
    hoje: Date,
    /// O item, se ele é de hoje.
    item: Option<Value>,
}

async fn prende(tx: &mut Tx, c: &Clinica, l: &Aberto, item: Option<Uuid>) -> Resposta<Programa> {
    sqlx::query_scalar::<_, i32>("select 1 from casa_programas where id = $1 for no key update")
        .bind(l.assunto_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| l.fechado())?;
    sqlx::query_as(
        "select c.paciente_id, c.versao, h.hoje, (select i.v from jsonb_array_elements(c.itens) i(v) \
             where i.v ->> 'id' = $3::text and h.hoje >= c.de \
                 and (i.v -> 'dias' = '[]' or i.v -> 'dias' @> to_jsonb(extract(dow from h.hoje)::int)) limit 1) as item \
         from casa_programas c cross join (select (now() at time zone $2)::date as hoje) h \
         where c.id = $1 and c.situacao = 'andando' and (c.ate is null or c.ate >= h.hoje)",
    )
    .bind(l.assunto_id)
    .bind(&c.fuso)
    .bind(item.map(|i| i.to_string()))
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| l.fechado())
}

/// O de hoje, depois da mudança: a tela troca tudo de uma vez.
async fn devolve(mut tx: Tx, app: &App, b: &Batida, l: &Aberto) -> Resposta<Json<Value>> {
    let (_, v) = para_o_paciente(&mut tx, app, &b.clinica, l).await?.ok_or_else(|| l.fechado())?;
    tx.commit().await?;
    Ok(Json(v))
}

fn virou() -> Erro {
    Erro::conflito("virou_o_dia", "O dia virou. Veja o que tem para hoje.")
}

#[derive(Deserialize)]
pub struct Marca {
    id: Option<Uuid>,
    item_id: Uuid,
    /// Sem ela, a próxima que falta.
    vez: Option<i64>,
    nota: Option<i64>,
    texto: Option<String>,
    /// O dia que a tela mostrava. À meia-noite, a marca de ontem não entra em hoje.
    #[serde(default, with = "dia::option")]
    dia: Option<Date>,
}

fn responde(item: &Value, nota: Option<i64>, texto: Option<&str>) -> Resposta<Option<i16>> {
    let pergunta = item["pergunta"].as_str();
    if nota.is_some() && !matches!(pergunta, Some("dor" | "humor")) {
        return Err(Erro::invalido("sem_nota", "Este item não pede nota."));
    }
    let nota = nota
        .map(|n| i16::try_from(n).ok().filter(|n| (0..=10).contains(n)))
        .map(|n| n.ok_or_else(|| Erro::invalido("fora_da_faixa", "A nota vai de 0 a 10.")))
        .transpose()?;
    if item["tipo"] == "registrar" && nota.is_none() && texto.is_none() {
        return Err(Erro::invalido("falta_texto", "Escreva alguma coisa antes de guardar."));
    }
    Ok(nota)
}

pub async fn marca(State(app): State<App>, b: Batida, Corpo(e): Corpo<Marca>) -> Resposta<Json<Value>> {
    let (mut tx, l) = b.para(&app, &[Assunto::ParaCasa]).await?;
    let texto = aceita_opcional(e.texto.as_deref(), 600)?;
    let p = prende(&mut tx, &b.clinica, &l, Some(e.item_id)).await?;
    // O mesmo pedido de novo, por queda de rede, mesmo que a pessoa já tenha desmarcado depois.
    if let Some(id) = e.id {
        let dele: Option<Uuid> = sqlx::query_scalar("select programa_id from casa_marcas where id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
        match dele {
            Some(d) if d == l.assunto_id => return devolve(tx, &app, &b, &l).await,
            Some(_) => return Err(l.fechado()),
            None => {}
        }
    }
    if e.dia.is_some_and(|d| d != p.hoje) {
        return Err(virou());
    }
    let item = p
        .item
        .ok_or_else(|| Erro::conflito("nao_e_de_hoje", "Isto não está na lista de hoje. Atualize a tela."))?;
    let nota = responde(&item, e.nota, texto.as_deref())?;
    let vezes = item["vezes_por_dia"].as_i64().unwrap_or(1);
    let (ja, todas): (Vec<i16>, i64) = sqlx::query_as(
        "select coalesce(array_agg(vez) filter (where item_id = $3 and desmarcada_em is null), '{}'), count(*) \
         from casa_marcas where programa_id = $1 and dia = $2",
    )
    .bind(l.assunto_id)
    .bind(p.hoje)
    .bind(e.item_id)
    .fetch_one(&mut *tx)
    .await?;
    if todas >= NUM_DIA {
        return Err(Erro::conflito("marcas_demais", "Foram marcas demais hoje. Continue amanhã."));
    }
    let livre = |v: &i64| ja.iter().all(|j| i64::from(*j) != *v);
    let vez = match e.vez {
        Some(v) if !(1..=vezes).contains(&v) => {
            return Err(Erro::invalido("fora_da_faixa", format!("Este item é de {vezes} por dia.")));
        }
        Some(v) => Some(v).filter(livre),
        None => (1..=vezes).find(livre),
    }
    .ok_or_else(|| Erro::conflito("ja_marcado", "Já está marcado. Desmarque para escrever de novo."))?;
    sqlx::query(
        "with m as (insert into casa_marcas (clinica_id, id, programa_id, item_id, item, pergunta, dia, vez, nota, texto) \
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) returning 1) \
         select avisa('para_casa', $11, $12) from m",
    )
    .bind(b.clinica.id)
    .bind(e.id.unwrap_or_else(novo_id))
    .bind(l.assunto_id)
    .bind(e.item_id)
    .bind(item["nome"].as_str().unwrap_or_default())
    .bind(item["pergunta"].as_str())
    .bind(p.hoje)
    .bind(i16::try_from(vez).unwrap_or(1))
    .bind(nota)
    .bind(&texto)
    .bind(p.paciente_id)
    .bind(p.versao)
    .execute(&mut *tx)
    .await?;
    devolve(tx, &app, &b, &l).await
}

#[derive(Deserialize)]
pub struct Desmarca {
    id: Uuid,
}

/// Só o de hoje. A linha fica guardada como desmarcada: o que a pessoa escreveu não se perde.
pub async fn desmarca(State(app): State<App>, b: Batida, Corpo(e): Corpo<Desmarca>) -> Resposta<Json<Value>> {
    let (mut tx, l) = b.para(&app, &[Assunto::ParaCasa]).await?;
    let p = prende(&mut tx, &b.clinica, &l, None).await?;
    let (dia, antes): (Date, Option<OffsetDateTime>) =
        sqlx::query_as("select dia, desmarcada_em from casa_marcas where id = $1 and programa_id = $2")
            .bind(e.id)
            .bind(l.assunto_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    if antes.is_none() {
        if dia != p.hoje {
            return Err(virou());
        }
        sqlx::query(
            "with m as (update casa_marcas set desmarcada_em = now() where id = $1 returning 1) \
             select avisa('para_casa', $2, $3) from m",
        )
        .bind(e.id)
        .bind(p.paciente_id)
        .bind(p.versao)
        .execute(&mut *tx)
        .await?;
    }
    devolve(tx, &app, &b, &l).await
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_resposta_cabe_no_que_o_item_pergunta() {
        let i = |tipo: &str, p: Option<&str>| json!({ "tipo": tipo, "pergunta": p });
        assert_eq!(responde(&i("fazer", Some("dor")), Some(4), None).unwrap(), Some(4));
        assert_eq!(responde(&i("fazer", None), None, None).unwrap(), None);
        for n in [-1, 11, 90_000] {
            assert!(responde(&i("fazer", Some("humor")), Some(n), None).is_err());
        }
        assert!(responde(&i("fazer", Some("livre")), Some(4), None).is_err(), "não pede nota");
        assert!(responde(&i("registrar", None), None, None).is_err(), "diário vazio");
        assert!(responde(&i("registrar", None), None, Some("Pão e café")).is_ok());
    }
}
