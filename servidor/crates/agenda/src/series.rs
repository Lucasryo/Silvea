//! Vários horários da mesma pessoa de uma vez: dez sessões, retorno a cada mês. A hora é a do relógio da
//! clínica, então a semana em que o relógio muda não desloca ninguém.

use std::sync::Arc;

use axum::{Extension, Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::{
    compromissos::{confere_duracao, por_que},
    grade::Memoria,
    tipos::{
        Compromisso, Dia, Hora, Mudanca, colunas, confere_periodo, registra_e_avisa, texto, traduz, veio,
    },
    vagas::{Procura, Vaga, procura},
};

const MAIOR: usize = 60;

async fn todos(tx: &mut Tx, serie: Uuid) -> Resposta<Vec<Compromisso>> {
    Ok(sqlx::query_as(concat!(
        "select ",
        colunas!(),
        " from compromissos c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
          where c.serie_id = $1 order by c.serie_n"
    ))
    .bind(serie)
    .fetch_all(&mut **tx)
    .await?)
}

/// Uma frase para o conjunto: quem mexeu em sessenta horários não quer sessenta avisos.
async fn fecha(mut tx: Tx, s: &Sessao, acao: &'static str, serie: Uuid, detalhe: Value) -> Resposta<()> {
    let m = Mudanca { acao, alvo: "serie", id: serie, versao: 0, detalhe, avisa: false };
    registra_e_avisa(&mut tx, s, m).await?;
    sqlx::query("select avisa('bloqueio', $1, 0)").bind(serie).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

fn traduz_da_serie(e: Erro) -> Erro {
    match traduz(e) {
        Erro::Conflito { codigo, .. } => Erro::conflito(
            codigo,
            "Um dos horários da série não cabe mais. Confira a lista e escolha outro para ele.",
        ),
        e => e,
    }
}

#[derive(Deserialize)]
pub struct Ver {
    profissional_id: Uuid,
    tipo_id: Uuid,
    inicio: Hora,
    cada_dias: i32,
    vezes: i32,
    duracao_min: Option<i32>,
}

#[derive(FromRow)]
struct Ponto {
    inicio: OffsetDateTime,
    dia: Dia,
    ocupado: bool,
    bloqueado: bool,
    fora: bool,
}

/// Os horários da série antes de marcar, com o porquê de cada um que não cabe e os livres mais perto dele.
pub async fn ve(State(app): State<App>, Quem(s): Quem, Corpo(v): Corpo<Ver>) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarAgenda)?;
    confere_duracao(v.duracao_min)?;
    if !(2..=60).contains(&v.vezes) || !(1..=180).contains(&v.cada_dias) {
        return Err(Erro::invalido(
            "serie_invalida",
            "Uma série tem de 2 a 60 horários, com até 180 dias entre eles.",
        ));
    }
    confere_periodo(v.inicio, Hora(v.inicio.0 + Duration::MINUTE))?;
    let mut tx = app.tx(&s).await?;
    let pontos: Vec<Ponto> = sqlx::query_as(
        "with t as (select coalesce($6, p.duracao_min, t.duracao_min)::int as dura, d.sala_id \
                    from tipos_atendimento t join profissionais d on d.id = $1 and d.ativo \
                    left join profissional_tipos p on p.tipo_id = t.id and p.profissional_id = d.id \
                    where t.id = $2 and t.ativo), \
              x as (select ((($3::timestamptz at time zone $7) + make_interval(days => $4 * g)) at time zone $7) as inicio, \
                           (($3::timestamptz at time zone $7) + make_interval(days => $4 * g)) as aqui, \
                           t.dura, t.sala_id from t, generate_series(0, $5 - 1) g) \
         select x.inicio, x.aqui::date as dia, \
           exists (select 1 from compromissos c where c.inicio > x.inicio - interval '12 hours' \
                     and c.inicio < x.inicio + make_interval(mins => x.dura) and c.fim > x.inicio and not c.encaixe \
                     and c.situacao not in ('cancelado','faltou') and (c.profissional_id = $1 or c.sala_id = x.sala_id)) as ocupado, \
           exists (select 1 from bloqueios b where b.fim > x.inicio and b.inicio < x.inicio + make_interval(mins => x.dura) \
                     and (b.profissional_id = $1 or b.sala_id = x.sala_id \
                          or (b.profissional_id is null and b.sala_id is null))) as bloqueado, \
           not exists (select 1 from expedientes e where e.profissional_id = $1 and e.dia = extract(dow from x.aqui)::int \
                     and make_interval(mins => e.de_min) <= x.aqui - x.aqui::date::timestamp \
                     and make_interval(mins => e.ate_min) >= x.aqui - x.aqui::date::timestamp + make_interval(mins => x.dura)) as fora \
         from x order by x.inicio",
    )
    .bind(v.profissional_id)
    .bind(v.tipo_id)
    .bind(v.inicio)
    .bind(v.cada_dias)
    .bind(v.vezes)
    .bind(v.duracao_min)
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    if pontos.is_empty() {
        return Err(Erro::NaoEncontrado);
    }
    let mut itens = vec![];
    // Poucas buscas, e só para quem precisa: numa série torta de ponta a ponta o começo é errado, não os dias.
    let mut buscas = 0;
    for p in pontos {
        let porque = if p.bloqueado {
            Some("bloqueado")
        } else if p.ocupado {
            Some("ocupado")
        } else {
            p.fora.then_some("fora_do_horario")
        };
        let mut perto = vec![];
        if porque.is_some() && buscas < 6 {
            buscas += 1;
            let quer = Perto {
                profissional_id: v.profissional_id,
                tipo_id: v.tipo_id,
                duracao_min: v.duracao_min,
                inicio: p.inicio,
                dia: p.dia,
            };
            perto = mais_perto(&mut tx, &s.clinica.fuso, quer, 4).await?;
        }
        itens.push(
            json!({ "inicio": Hora(p.inicio), "livre": porque.is_none(), "por_que": porque, "perto": perto }),
        );
    }
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

#[derive(Clone, Copy)]
pub struct Perto {
    pub profissional_id: Uuid,
    pub tipo_id: Uuid,
    pub duracao_min: Option<i32>,
    pub inicio: OffsetDateTime,
    pub dia: Dia,
}

/// Os livres mais perto de um horário que não cabe, com a mesma pessoa. Não olha para trás de agora.
pub async fn mais_perto(tx: &mut Tx, fuso: &str, q: Perto, quantos: usize) -> Resposta<Vec<Vaga>> {
    let agora = OffsetDateTime::now_utc();
    let de = q.dia.0.saturating_sub(Duration::days(3)).max(agora.date().saturating_sub(Duration::DAY));
    let p = Procura {
        profissional_id: Some(q.profissional_id),
        tipo_id: q.tipo_id,
        de: Dia(de),
        dias: 11,
        duracao_min: q.duracao_min,
        online: false,
        maximo: 500,
    };
    let mut v = procura(tx, fuso, p, agora).await?;
    v.sort_by_key(|v| (v.inicio.0 - q.inicio).abs());
    v.truncate(quantos);
    v.sort_by_key(|v| v.inicio);
    Ok(v)
}

#[derive(Deserialize)]
pub struct Criar {
    id: Option<Uuid>,
    nome: Option<String>,
    paciente_id: Uuid,
    profissional_id: Uuid,
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    sala_id: Option<Option<Uuid>>,
    tipo_id: Uuid,
    convenio_id: Option<Uuid>,
    equipamento_id: Option<Uuid>,
    duracao_min: Option<i32>,
    nota: Option<String>,
    /// Os horários já conferidos na tela.
    inicios: Vec<Hora>,
}

pub async fn cria(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Corpo(mut n): Corpo<Criar>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarAgenda)?;
    confere_duracao(n.duracao_min)?;
    n.inicios.sort_unstable();
    n.inicios.dedup();
    if !(2..=MAIOR).contains(&n.inicios.len()) {
        return Err(Erro::invalido("serie_invalida", "Uma série tem de 2 a 60 horários."));
    }
    for i in &n.inicios {
        confere_periodo(*i, Hora(i.0 + Duration::MINUTE))?;
    }
    let (nome, nota) = (texto(n.nome, 80, "Nome")?, texto(n.nota, 500, "Nota")?);
    let id = n.id.unwrap_or_else(novo_id);
    let ids: Vec<Uuid> = n.inicios.iter().map(|_| novo_id()).collect();
    let mut tx = app.tx(&s).await?;
    let nova = sqlx::query(
        "insert into series (clinica_id, id, paciente_id, nome, total, criado_por) values ($1, $2, $3, $4, $5, $6) \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(n.paciente_id)
    .bind(nome)
    .bind(i16::try_from(ids.len()).unwrap_or(0))
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    if nova.rows_affected() == 0 {
        let itens = todos(&mut tx, id).await?;
        tx.commit().await?;
        return Ok((StatusCode::CREATED, Json(json!({ "id": id, "itens": itens }))));
    }
    let feitos = sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, nota, \
                                   criado_por, convenio_id, equipamento_id, serie_id, serie_n) \
         select $1, x.id, $3, d.id, case when $5 then $6 else d.sala_id end, t.id, x.inicio, \
                x.inicio + make_interval(mins => coalesce($8, p.duracao_min, t.duracao_min)), $9, $10, $11, $12, $2, x.n \
         from unnest($13::uuid[], $14::timestamptz[]) with ordinality x(id, inicio, n) \
         join profissionais d on d.id = $4 and d.ativo join tipos_atendimento t on t.id = $7 and t.ativo \
         left join profissional_tipos p on p.profissional_id = d.id and p.tipo_id = t.id order by x.n",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(n.paciente_id)
    .bind(n.profissional_id)
    .bind(n.sala_id.is_some())
    .bind(n.sala_id.flatten())
    .bind(n.tipo_id)
    .bind(n.duracao_min)
    .bind(nota)
    .bind(s.usuario)
    .bind(n.convenio_id)
    .bind(n.equipamento_id)
    .bind(&ids)
    .bind(&n.inicios)
    .execute(&mut *tx)
    .await
    .map_err(|e| traduz_da_serie(e.into()))?;
    if feitos.rows_affected() == 0 {
        return Err(Erro::NaoEncontrado);
    }
    let itens = todos(&mut tx, id).await?;
    fecha(tx, &s, "marcou", id, json!({ "quantos": ids.len(), "profissional_id": n.profissional_id }))
        .await?;
    memoria.esquece(s.clinica.id).await;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "itens": itens }))))
}

pub async fn uma(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let itens = todos(&mut tx, id).await?;
    tx.commit().await?;
    if itens.is_empty() {
        return Err(Erro::NaoEncontrado);
    }
    Ok(Json(json!({ "id": id, "itens": itens })))
}

#[derive(Deserialize)]
pub struct Mudar {
    /// Este e todos os seguintes que ainda não aconteceram.
    a_partir: Uuid,
    versao: i32,
    inicio: Option<Hora>,
    duracao_min: Option<i32>,
    profissional_id: Option<Uuid>,
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    sala_id: Option<Option<Uuid>>,
    tipo_id: Option<Uuid>,
}

pub async fn muda(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarAgenda)?;
    confere_duracao(m.duracao_min)?;
    if let Some(i) = m.inicio {
        confere_periodo(i, Hora(i.0 + Duration::MINUTE))?;
    }
    let mut tx = app.tx(&s).await?;
    // Empurrar uma semana põe cada um no lugar do seguinte por um instante.
    sqlx::query("set constraints sem_choque_profissional, sem_choque_sala, sem_choque_equipamento deferred")
        .execute(&mut *tx)
        .await?;
    let quantos = sqlx::query(
        "with b as (select c.serie_n, case when $4::timestamptz is null then interval '0' \
                      else ($4 at time zone $10) - (c.inicio at time zone $10) end as anda \
                    from compromissos c where c.id = $2 and c.serie_id = $1 and c.versao = $3) \
         update compromissos a set \
             inicio = ((a.inicio at time zone $10) + b.anda) at time zone $10, \
             fim = (((a.inicio at time zone $10) + b.anda) at time zone $10) \
                   + coalesce(make_interval(mins => $5), a.fim - a.inicio), \
             profissional_id = coalesce($6, a.profissional_id), \
             sala_id = case when $7 then $8 \
                            when $6 <> a.profissional_id then (select d.sala_id from profissionais d where d.id = $6) \
                            else a.sala_id end, \
             tipo_id = coalesce($9, a.tipo_id), versao = a.versao + 1 \
         from b where a.serie_id = $1 and a.serie_n >= b.serie_n and a.situacao in ('marcado','confirmado')",
    )
    .bind(id)
    .bind(m.a_partir)
    .bind(m.versao)
    .bind(m.inicio)
    .bind(m.duracao_min)
    .bind(m.profissional_id)
    .bind(m.sala_id.is_some())
    .bind(m.sala_id.flatten())
    .bind(m.tipo_id)
    .bind(&s.clinica.fuso)
    .execute(&mut *tx)
    .await
    .map_err(|e| traduz_da_serie(e.into()))?
    .rows_affected();
    if quantos == 0 {
        return Err(por_que(&mut tx, m.a_partir, m.versao, None).await);
    }
    sqlx::query("set constraints sem_choque_profissional, sem_choque_sala, sem_choque_equipamento immediate")
        .execute(&mut *tx)
        .await
        .map_err(|e| traduz_da_serie(e.into()))?;
    let itens = todos(&mut tx, id).await?;
    fecha(tx, &s, "mudou", id, json!({ "a_partir": m.a_partir, "quantos": quantos })).await?;
    memoria.esquece(s.clinica.id).await;
    Ok(Json(json!({ "id": id, "itens": itens })))
}

#[derive(Deserialize)]
pub struct Cancelar {
    /// Sem ele, todos os que ainda não aconteceram.
    a_partir: Option<Uuid>,
    motivo: Option<String>,
    motivo_id: Option<Uuid>,
}

pub async fn cancela(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Cancelar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarAgenda)?;
    let motivo = texto(c.motivo, 300, "Motivo")?;
    if motivo.is_none() && c.motivo_id.is_none() {
        return Err(Erro::invalido("falta_motivo", "Diga o motivo do cancelamento."));
    }
    let mut tx = app.tx(&s).await?;
    let quantos = sqlx::query(
        "update compromissos a set situacao = 'cancelado', \
             motivo = coalesce($3, (select m.nome from motivos m where m.id = $4)), motivo_id = $4, versao = a.versao + 1 \
         where a.serie_id = $1 and a.situacao in ('marcado','confirmado') \
           and ($4::uuid is null or exists (select 1 from motivos m where m.id = $4 and m.uso = 'cancelamento')) \
           and ($2::uuid is null or a.serie_n >= (select x.serie_n from compromissos x where x.id = $2 and x.serie_id = $1))",
    )
    .bind(id)
    .bind(c.a_partir)
    .bind(&motivo)
    .bind(c.motivo_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?
    .rows_affected();
    let itens = todos(&mut tx, id).await?;
    if quantos == 0 {
        return Err(if itens.is_empty() {
            Erro::NaoEncontrado
        } else {
            Erro::conflito("passo_invalido", "Não há horário desta série para cancelar.")
        });
    }
    fecha(tx, &s, "cancelou", id, json!({ "quantos": quantos, "motivo": motivo, "motivo_id": c.motivo_id }))
        .await?;
    memoria.esquece(s.clinica.id).await;
    Ok(Json(json!({ "id": id, "itens": itens })))
}
