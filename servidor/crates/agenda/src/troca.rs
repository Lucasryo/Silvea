//! Um no lugar do outro, e o encaixe com a conta de quem atrasa.

use std::sync::Arc;

use axum::{Extension, Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Busca, Corpo},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::{
    compromissos::{confere_duracao, mudanca, por_que},
    grade::Memoria,
    tipos::{Compromisso, Hora, colunas, registra_e_avisa, traduz},
};

#[derive(Deserialize)]
struct Um {
    id: Uuid,
    versao: i32,
}

#[derive(Deserialize)]
pub struct Trocar {
    a: Um,
    b: Um,
}

/// Cada um fica com o dia, a hora, a pessoa e a sala do outro, e leva a própria duração.
pub async fn troca(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Corpo(t): Corpo<Trocar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarAgenda)?;
    if t.a.id == t.b.id {
        return Err(Erro::invalido("mesmo_horario", "Escolha dois horários diferentes."));
    }
    let mut tx = app.tx(&s).await?;
    // No meio da troca os dois ocupam o mesmo lugar. A conferência espera a troca terminar, e vem logo depois.
    sqlx::query("set constraints sem_choque_profissional, sem_choque_sala, sem_choque_equipamento deferred")
        .execute(&mut *tx)
        .await?;
    // A hora, a pessoa e o encaixe vão juntos: cada dia de cada um continua com os encaixes que tinha. O limite conta
    // linha por linha, e no meio da troca veria um a mais.
    sqlx::query("select set_config('app.acima_do_teto', 'sim', true)").execute(&mut *tx).await?;
    // Quem confirmou ou já chegou e vai para outro dia volta a marcado, como em mudar de lugar: a confirmação era do outro dia.
    let dois: Vec<Compromisso> = sqlx::query_as(concat!(
        "with c as (update compromissos a set inicio = o.inicio, fim = o.inicio + (a.fim - a.inicio), \
                      profissional_id = o.profissional_id, sala_id = o.sala_id, encaixe = o.encaixe, versao = a.versao + 1, \
                      situacao = case when a.situacao in ('confirmado','chegou') and d.outro then 'marcado' else a.situacao end, \
                      chegou_em = case when d.outro then null else a.chegou_em end, senha = case when d.outro then null else a.senha end \
                    from compromissos o cross join lateral (select (select count(distinct (x.inicio at time zone $5)::date) \
                           from compromissos x where x.id in ($1, $3)) > 1 as outro) d \
                    where ((a.id = $1 and o.id = $3) or (a.id = $3 and o.id = $1)) \
                      and (select count(*) from compromissos x where (x.id = $1 and x.versao = $2 or x.id = $3 and x.versao = $4) \
                             and x.situacao in ('marcado','confirmado','chegou')) = 2 \
                      and a.versao = case a.id when $1 then $2 else $4 end \
                    returning a.*) select ",
        colunas!(),
        " from c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id order by c.inicio"
    ))
    .bind(t.a.id)
    .bind(t.a.versao)
    .bind(t.b.id)
    .bind(t.b.versao)
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let [um, outro] = &dois[..] else {
        let e = por_que(&mut tx, t.a.id, t.a.versao, None).await;
        // O primeiro está certo e parado num estado que troca: o problema é o segundo.
        return Err(match e {
            Erro::Conflito { .. } => por_que(&mut tx, t.b.id, t.b.versao, None).await,
            e => e,
        });
    };
    sqlx::query("set constraints sem_choque_profissional, sem_choque_sala, sem_choque_equipamento immediate")
        .execute(&mut *tx)
        .await
        .map_err(|e| traduz(e.into()))?;
    registra_e_avisa(&mut tx, &s, mudanca("trocou", um, json!({ "com": outro.id }))).await?;
    registra_e_avisa(&mut tx, &s, mudanca("trocou", outro, json!({ "com": um.id }))).await?;
    tx.commit().await?;
    memoria.esquece(s.clinica.id).await;
    Ok(Json(json!({ "itens": dois })))
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct NaFila {
    id: Uuid,
    paciente: String,
    #[serde(serialize_with = "time::serde::rfc3339::serialize")]
    inicio: OffsetDateTime,
    #[serde(skip)]
    fim: OffsetDateTime,
}

/// A que horas cada um começa de verdade, um depois do outro. Devolve também quando o último termina.
fn corre(fila: &[(OffsetDateTime, Duration)]) -> (Vec<OffsetDateTime>, OffsetDateTime) {
    let mut livre = OffsetDateTime::UNIX_EPOCH;
    let comecos = fila
        .iter()
        .map(|(inicio, dura)| {
            let c = livre.max(*inicio);
            livre = c + *dura;
            c
        })
        .collect();
    (comecos, livre)
}

/// Quantos minutos cada um da fila atrasa a mais se alguém entrar em `inicio`, e quanto espera quem entrou. Atraso
/// que já existia não conta.
fn atrasa(fila: &[NaFila], inicio: OffsetDateTime, dura: Duration) -> (Vec<i64>, i64) {
    let sem: Vec<_> = fila.iter().map(|c| (c.inicio, c.fim - c.inicio)).collect();
    let lugar = fila.iter().take_while(|c| c.inicio <= inicio).count();
    let mut com = sem.clone();
    com.insert(lugar, (inicio, dura));
    let (antes, _) = corre(&sem);
    let (mut depois, _) = corre(&com);
    let espera = (depois.remove(lugar) - inicio).whole_minutes();
    (antes.iter().zip(&depois).map(|(a, d)| (*d - *a).whole_minutes()).collect(), espera)
}

#[derive(Deserialize)]
pub struct Pedido {
    profissional_id: Uuid,
    tipo_id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    inicio: OffsetDateTime,
    duracao_min: Option<i32>,
    /// Quem já está neste dia e vai mudar de lugar: não atrasa a si mesmo.
    sem: Option<Uuid>,
}

#[derive(FromRow)]
struct Turno {
    de: OffsetDateTime,
    ate: OffsetDateTime,
}

/// Quem o encaixe atrasa, e quanto, e os pontos do dia em que ele atrasa menos.
pub async fn encaixe(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Pedido>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerAgenda)?;
    app.exige_modulo(&s, "encaixe_certo").await?;
    confere_duracao(q.duracao_min)?;
    let mut tx = app.tx(&s).await?;
    let dura: i32 = sqlx::query_scalar(
        "select coalesce($3, p.duracao_min, t.duracao_min)::int from tipos_atendimento t \
         left join profissional_tipos p on p.tipo_id = t.id and p.profissional_id = $2 where t.id = $1",
    )
    .bind(q.tipo_id)
    .bind(q.profissional_id)
    .bind(q.duracao_min)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let fila: Vec<NaFila> = sqlx::query_as(
        "select c.id, coalesce(p.nome_social, p.nome) as paciente, c.inicio, c.fim \
         from compromissos c join pacientes p on p.id = c.paciente_id \
         where c.profissional_id = $1 and c.id is distinct from $4 and c.situacao in ('marcado','confirmado','chegou','atendimento') \
           and c.inicio >= ($2 at time zone $3)::date::timestamp at time zone $3 \
           and c.inicio < (($2 at time zone $3)::date + 1)::timestamp at time zone $3 order by c.inicio, c.id",
    )
    .bind(q.profissional_id)
    .bind(q.inicio)
    .bind(&s.clinica.fuso)
    .bind(q.sem)
    .fetch_all(&mut *tx)
    .await?;
    let turnos: Vec<Turno> = sqlx::query_as(
        "select (d.dia + make_interval(mins => e.de_min)) at time zone $3 as de, \
                (d.dia + make_interval(mins => e.ate_min)) at time zone $3 as ate \
         from expedientes e, lateral (select ($2 at time zone $3)::date::timestamp as dia) d \
         where e.profissional_id = $1 and e.dia = extract(dow from d.dia)::int order by 1",
    )
    .bind(q.profissional_id)
    .bind(q.inicio)
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    let (teto, ja): (Option<i16>, i64) = sqlx::query_as(
        "select p.encaixes_dia, (select count(*) from compromissos c where c.profissional_id = p.id and c.encaixe \
             and c.situacao not in ('cancelado','faltou') \
             and c.inicio >= ($2 at time zone $3)::date::timestamp at time zone $3 \
             and c.inicio < (($2 at time zone $3)::date + 1)::timestamp at time zone $3) \
         from profissionais p where p.id = $1",
    )
    .bind(q.profissional_id)
    .bind(q.inicio)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;

    let dura = Duration::minutes(dura.into());
    let (aqui, espera) = atrasa(&fila, q.inicio, dura);
    let atrasados: Vec<Value> = fila
        .iter()
        .zip(&aqui)
        .filter(|(_, m)| **m > 0)
        .map(
            |(c, m)| json!({ "id": c.id, "paciente": c.paciente, "inicio": Hora(c.inicio), "atraso_min": m }),
        )
        .collect();
    let agora = OffsetDateTime::now_utc();
    let mut pontos: Vec<(i64, OffsetDateTime, i64)> = vec![];
    for t in &turnos {
        let mut i = t.de;
        while i + dura <= t.ate {
            if i >= agora {
                let (outros, espera) = atrasa(&fila, i, dura);
                let outros: i64 = outros.iter().sum();
                pontos.push((outros + espera, i, outros));
            }
            i += Duration::minutes(5);
        }
    }
    // O que faz menos gente esperar, contando quem entra; no empate, o mais cedo. Pontos colados dizem a mesma coisa.
    pontos.sort_unstable();
    let mut melhores: Vec<(i64, OffsetDateTime, i64)> = vec![];
    for p in pontos {
        if melhores.len() == 3 {
            break;
        }
        if melhores.iter().all(|m| (m.1 - p.1).abs() >= dura) {
            melhores.push(p);
        }
    }
    let melhores: Vec<Value> = melhores
        .iter()
        .map(|(soma, i, m)| json!({ "inicio": Hora(*i), "atraso_min": m, "espera_min": soma - m }))
        .collect();
    Ok(Json(json!({
        "duracao_min": dura.whole_minutes(),
        "espera_min": espera,
        "maior_atraso_min": aqui.iter().max().copied().unwrap_or(0),
        "atrasados": atrasados,
        "teto": teto,
        "encaixes": ja,
        "melhores": melhores,
    })))
}

#[cfg(test)]
mod testes {
    use time::macros::datetime;

    use super::*;

    fn na(h: u8, m: u8, dura: i64) -> NaFila {
        let inicio = datetime!(2026-12-21 00:00 UTC) + Duration::minutes(i64::from(h) * 60 + i64::from(m));
        NaFila { id: Uuid::nil(), paciente: "Nair".into(), inicio, fim: inicio + Duration::minutes(dura) }
    }

    #[test]
    fn encaixe_empurra_ate_achar_folga() {
        let fila = [na(9, 0, 30), na(9, 30, 30), na(10, 0, 30), na(11, 0, 30)];
        // Entra às 9h30, depois de quem já estava marcado para 9h30, com 20 minutos.
        assert_eq!(atrasa(&fila, fila[1].inicio, Duration::minutes(20)), (vec![0, 0, 20, 0], 30));
        // Na folga das 10h30 não atrasa ninguém.
        assert_eq!(atrasa(&fila, fila[2].fim, Duration::minutes(30)), (vec![0, 0, 0, 0], 0));
    }

    #[test]
    fn atraso_que_ja_existia_nao_e_culpa_do_encaixe() {
        let fila = [na(9, 0, 40), na(9, 30, 30), na(10, 0, 30)];
        assert_eq!(atrasa(&fila, fila[2].fim, Duration::minutes(5)), (vec![0, 0, 0], 10));
        assert_eq!(atrasa(&fila, fila[0].inicio, Duration::minutes(10)).0, [0, 10, 10]);
        assert!(atrasa(&[], fila[0].inicio, Duration::minutes(10)).0.is_empty());
    }
}
