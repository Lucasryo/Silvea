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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, FromRow)]
pub struct Pausa {
    de_min: i16,
    ate_min: i16,
}

#[derive(Serialize)]
pub struct Horarios {
    /// Só os dias em que abre.
    dias: Vec<Aberta>,
    /// A parada do meio do dia de quem atende, a mais comum. Mora no expediente de cada um, não na clínica.
    pausa: Option<Pausa>,
    /// Quantos atendem num horário só seu, que não acompanha o da clínica.
    proprios: i64,
    /// De hoje em diante.
    feriados: Vec<Feriado>,
}

/// Quem atende exatamente quando a clínica abre, com ou sem parada no meio. São os que acompanham uma mudança.
const ACOMPANHAM: &str = "select p.id from profissionais p where p.ativo and not exists ( \
     select 1 from (select e.dia, min(e.de_min) as de, max(e.ate_min) as ate from expedientes e where e.profissional_id = p.id group by e.dia) x \
       full join horarios_clinica h on h.dia = x.dia \
       where x.dia is null or h.dia is null or x.de <> h.de_min or x.ate <> h.ate_min)";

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
    let pausa = sqlx::query_as(
        "select de_min, ate_min from (select e.ate_min as de_min, lead(e.de_min) over (partition by e.profissional_id, e.dia order by e.de_min) as ate_min \
           from expedientes e join profissionais p on p.id = e.profissional_id and p.ativo) x \
         where ate_min > de_min group by 1, 2 order by count(*) desc, 1, 2 limit 1",
    )
    .fetch_optional(&mut **tx)
    .await?;
    let proprios = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select count(*) from profissionais p where p.ativo and p.id not in ({ACOMPANHAM})"
    )))
    .fetch_one(&mut **tx)
    .await?;
    Ok(Horarios { dias, pausa, proprios, feriados })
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
    /// Quando vem, quem atende no horário da clínica passa a atender no novo, com esta parada ou sem nenhuma. Sem ele,
    /// o expediente de ninguém muda.
    quem_atende: Option<Acompanha>,
}

#[derive(Deserialize)]
pub struct Acompanha {
    pausa: Option<Pausa>,
}

/// O expediente novo de quem acompanha a clínica. A parada que não cabe inteira dentro do dia não entra naquele dia.
async fn acompanha(tx: &mut Tx, clinica: Uuid, quem: &[Uuid], pausa: Option<Pausa>) -> Resposta<()> {
    sqlx::query("delete from expedientes where profissional_id = any($1)")
        .bind(quem)
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) \
         select $1, gen_random_uuid(), p, h.dia, t.de, t.ate from unnest($2::uuid[]) p cross join horarios_clinica h \
         cross join lateral (select h.de_min < $3 and $4 < h.ate_min as cabe) c \
         cross join lateral (values (h.de_min, case when c.cabe then $3 else h.ate_min end), (case when c.cabe then $4 end, h.ate_min)) t(de, ate) \
         where t.de is not null",
    )
    .bind(clinica)
    .bind(quem)
    .bind(pausa.map(|p| p.de_min))
    .bind(pausa.map(|p| p.ate_min))
    .execute(&mut **tx)
    .await?;
    Ok(())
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
    let pausa = c.quem_atende.as_ref().and_then(|a| a.pausa);
    if pausa.is_some_and(|p| p.de_min < 0 || p.ate_min > 1440 || p.de_min >= p.ate_min) {
        return Err(Erro::invalido("pausa_invalida", "Confira a hora da pausa: o fim vem depois do começo."));
    }
    let (dias, (de, ate)): (Vec<i16>, (Vec<i16>, Vec<i16>)) =
        c.dias.iter().map(|d| (d.dia, (d.de_min, d.ate_min))).unzip();
    let mut tx = app.tx(&s).await?;
    // Antes de mudar: depois, ninguém mais combina com o horário velho.
    let quem: Vec<Uuid> = if c.quem_atende.is_some() {
        sqlx::query_scalar(ACOMPANHAM).fetch_all(&mut *tx).await?
    } else {
        vec![]
    };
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
    if !quem.is_empty() {
        acompanha(&mut tx, s.clinica.id, &quem, pausa).await?;
    }
    let m = Mudanca {
        acao: "mudou_o_horario",
        alvo: "clinica",
        id: s.clinica.id,
        versao: 0,
        detalhe: json!({ "dias": c.dias, "pausa": pausa, "acompanham": quem.len() }),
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
