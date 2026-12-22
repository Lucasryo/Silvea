//! Quando a clínica abre e os feriados. O feriado vira bloqueio do dia inteiro, que é o que a agenda respeita.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

use crate::tipos::{Dia, Mudanca, exige_texto, registra, traduz};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, FromRow)]
pub struct Aberta {
    /// 0 é domingo e 6 é sábado, como no expediente.
    dia: i16,
    /// Minutos desde a meia-noite.
    de_min: i16,
    ate_min: i16,
}

#[derive(Serialize, FromRow)]
pub struct Feriado {
    dia: Dia,
    nome: String,
}

#[derive(Serialize)]
pub struct Horarios {
    /// Só os dias em que abre.
    dias: Vec<Aberta>,
    /// De hoje em diante.
    feriados: Vec<Feriado>,
}

async fn tudo(tx: &mut Tx, fuso: &str) -> Resposta<Horarios> {
    let dias = sqlx::query_as("select dia, de_min, ate_min from horarios_clinica order by dia")
        .fetch_all(&mut **tx)
        .await?;
    let feriados = sqlx::query_as(
        "select dia, nome from feriados where dia >= (now() at time zone $1)::date order by dia limit 100",
    )
    .bind(fuso)
    .fetch_all(&mut **tx)
    .await?;
    Ok(Horarios { dias, feriados })
}

pub async fn le(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Horarios>> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let h = tudo(&mut tx, &s.clinica.fuso).await?;
    tx.commit().await?;
    Ok(Json(h))
}

#[derive(Deserialize)]
pub struct Semana {
    /// Dia que não vem fica fechado.
    dias: Vec<Aberta>,
}

pub async fn grava(State(app): State<App>, Quem(s): Quem, Corpo(c): Corpo<Semana>) -> Resposta<StatusCode> {
    s.exige(Permissao::GerenciarEquipe)?;
    let mut vistos = [false; 7];
    for d in &c.dias {
        let livre = usize::try_from(d.dia).ok().and_then(|i| vistos.get_mut(i)).filter(|v| !**v);
        let (Some(v), true) = (livre, d.de_min >= 0 && d.ate_min <= 1440 && d.ate_min > d.de_min) else {
            return Err(Erro::invalido("horario_invalido", "Confira a hora de abrir e a de fechar."));
        };
        *v = true;
    }
    let (dias, (de, ate)): (Vec<i16>, (Vec<i16>, Vec<i16>)) =
        c.dias.iter().map(|d| (d.dia, (d.de_min, d.ate_min))).unzip();
    let mut tx = app.tx(&s).await?;
    sqlx::query(
        "with fora as (delete from horarios_clinica where dia <> all ($2)) \
         insert into horarios_clinica (clinica_id, dia, de_min, ate_min) \
         select $1, * from unnest($2::smallint[], $3::smallint[], $4::smallint[]) \
         on conflict (clinica_id, dia) do update set de_min = excluded.de_min, ate_min = excluded.ate_min",
    )
    .bind(s.clinica.id)
    .bind(&dias)
    .bind(&de)
    .bind(&ate)
    .execute(&mut *tx)
    .await?;
    let m = Mudanca {
        acao: "mudou_o_horario",
        alvo: "clinica",
        id: s.clinica.id,
        versao: 0,
        detalhe: json!({ "dias": c.dias }),
        // O mesmo aviso do bloqueio: a agenda aberta se refaz.
        avisa: Some(("bloqueio", s.clinica.id)),
    };
    registra(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct NovoFeriado {
    nome: String,
    /// A pessoa viu que há gente marcada e quer fechar assim mesmo.
    #[serde(default)]
    manter: bool,
}

/// Bloqueio e feriado têm a mesma chave: mudar o nome não cria outro bloqueio.
const ID: &str = "md5('feriado/' || $1::text || '/' || $2::text)::uuid";

pub async fn feriado(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(dia): Caminho<Dia>,
    Corpo(f): Corpo<NovoFeriado>,
) -> Resposta<Json<Feriado>> {
    s.exige(Permissao::GerenciarEquipe)?;
    if !(2020..2100).contains(&dia.0.year()) {
        return Err(Erro::invalido("dia_invalido", "Confira a data."));
    }
    let nome = exige_texto(f.nome, 2, 120, "Nome")?;
    let mut tx = app.tx(&s).await?;
    // Só junta o pedaço fixo acima.
    let sql = format!(
        "with f as (insert into feriados (clinica_id, dia, nome) values ($1, $2, $3) \
                    on conflict (clinica_id, dia) do update set nome = excluded.nome) \
         insert into bloqueios (clinica_id, id, inicio, fim, motivo, sobre_marcados, criado_por) \
         values ($1, {ID}, $2::date::timestamp at time zone $4, ($2::date + 1)::timestamp at time zone $4, $3, $5, $6) \
         on conflict (clinica_id, id) do update set motivo = excluded.motivo returning id"
    );
    let bloqueio: Uuid = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(s.clinica.id)
        .bind(dia)
        .bind(&nome)
        .bind(&s.clinica.fuso)
        .bind(f.manter)
        .bind(s.usuario)
        .fetch_one(&mut *tx)
        .await
        .map_err(traduz)?;
    let m = Mudanca {
        acao: "criou_feriado",
        alvo: "bloqueio",
        id: bloqueio,
        versao: 0,
        detalhe: json!({ "dia": dia, "nome": nome, "manter": f.manter }),
        avisa: Some(("bloqueio", bloqueio)),
    };
    registra(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(Json(Feriado { dia, nome }))
}

pub async fn tira_feriado(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(dia): Caminho<Dia>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::GerenciarEquipe)?;
    let mut tx = app.tx(&s).await?;
    // Só junta o pedaço fixo acima.
    let sql = format!(
        "with f as (delete from feriados where clinica_id = $1 and dia = $2 returning 1), \
              b as (delete from bloqueios where clinica_id = $1 and id = {ID}) \
         select {ID} from f"
    );
    let bloqueio: Uuid = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(s.clinica.id)
        .bind(dia)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let m = Mudanca {
        acao: "tirou_feriado",
        alvo: "bloqueio",
        id: bloqueio,
        versao: 0,
        detalhe: json!({ "dia": dia }),
        avisa: Some(("bloqueio", bloqueio)),
    };
    registra(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
