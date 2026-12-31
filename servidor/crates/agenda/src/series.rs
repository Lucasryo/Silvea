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
        Compromisso, Dia, Hora, Mudanca, colunas, confere_periodo, confere_quem_paga, registra_e_avisa,
        texto, traduz, veio,
    },
    vagas::{Janela, Procura, Vaga, procura_em},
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
    inicio: Option<Hora>,
    cada_dias: Option<i32>,
    vezes: Option<i32>,
    duracao_min: Option<i32>,
    /// Os horários já escolhidos, no lugar de começo, distância e vezes: dois dias na semana, uma data trocada.
    #[serde(default)]
    inicios: Vec<Hora>,
    /// Sem ela, a sala fixa de quem atende.
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    sala_id: Option<Option<Uuid>>,
    equipamento_id: Option<Uuid>,
    /// Ao mudar uma série, os horários dela que vão andar não contam como ocupados.
    a_partir: Option<Uuid>,
    /// O serviço do segundo horário em diante, no tempo dele: só a primeira conversa é a primeira.
    depois_tipo_id: Option<Uuid>,
}

impl Ver {
    fn confere(&mut self) -> Resposta<()> {
        confere_duracao(self.duracao_min)?;
        let limite = || {
            Erro::invalido("serie_invalida", "Uma série tem de 2 a 60 horários, com até 180 dias entre eles.")
        };
        if self.inicios.is_empty() {
            let (Some(i), Some(cada), Some(vezes)) = (self.inicio, self.cada_dias, self.vezes) else {
                return Err(limite());
            };
            if !(2..=60).contains(&vezes) || !(1..=180).contains(&cada) {
                return Err(limite());
            }
            return confere_periodo(i, Hora(i.0 + Duration::MINUTE));
        }
        self.inicios.sort_unstable();
        self.inicios.dedup();
        if self.inicios.len() > MAIOR {
            return Err(limite());
        }
        self.inicios.iter().try_for_each(|i| confere_periodo(*i, Hora(i.0 + Duration::MINUTE)))
    }
}

#[derive(FromRow)]
struct Ponto {
    inicio: OffsetDateTime,
    dia: Dia,
    ocupado: bool,
    /// O que está escrito no horário fechado: feriado, reunião.
    fechado: Option<String>,
    fora: bool,
}

impl Ponto {
    fn por_que(&self) -> Option<&'static str> {
        if self.fechado.is_some() {
            Some("bloqueado")
        } else if self.ocupado {
            Some("ocupado")
        } else {
            self.fora.then_some("fora_do_horario")
        }
    }
}

/// Os horários da série antes de marcar, com o porquê de cada um que não cabe e os livres mais perto dele.
pub async fn ve(State(app): State<App>, Quem(s): Quem, Corpo(mut v): Corpo<Ver>) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarAgenda)?;
    v.confere()?;
    let mut tx = app.tx(&s).await?;
    let pontos: Vec<Ponto> = sqlx::query_as(
        "with t as (select t.id, coalesce(case when t.id = $2 then $6 end, p.duracao_min, t.duracao_min)::int as dura, \
                           case when $9 then $10 else d.sala_id end as sala_id \
                    from tipos_atendimento t join profissionais d on d.id = $1 and d.ativo \
                    left join profissional_tipos p on p.tipo_id = t.id and p.profissional_id = d.id \
                    where t.id in ($2, $13) and t.ativo), \
              x as (select ((($3::timestamptz at time zone $7) + make_interval(days => $4 * g)) at time zone $7) as inicio, \
                           (($3::timestamptz at time zone $7) + make_interval(days => $4 * g)) as aqui, \
                           t.dura, t.sala_id from generate_series(0, $5 - 1) g join t on t.id = case when g = 0 then $2 else coalesce($13, $2) end \
                    where cardinality($8::timestamptz[]) = 0 \
                    union all \
                    select q, q at time zone $7, t.dura, t.sala_id from unnest($8::timestamptz[]) with ordinality u(q, n) \
                    join t on t.id = case when n = 1 then $2 else coalesce($13, $2) end) \
         select x.inicio, x.aqui::date as dia, \
           exists (select 1 from compromissos c where c.inicio > x.inicio - interval '12 hours' \
                     and c.inicio < x.inicio + make_interval(mins => x.dura) and c.fim > x.inicio and not c.encaixe \
                     and not coalesce(c.serie_id = k.serie_id and c.serie_n >= k.serie_n and c.situacao in ('marcado','confirmado'), false) \
                     and c.situacao not in ('cancelado','faltou') and (c.profissional_id = $1 or c.sala_id = x.sala_id or c.equipamento_id = $11)) as ocupado, \
           (select b.motivo from bloqueios b where b.fim > x.inicio and b.inicio < x.inicio + make_interval(mins => x.dura) \
                     and (b.profissional_id = $1 or b.sala_id = x.sala_id \
                          or (b.profissional_id is null and b.sala_id is null)) order by b.inicio limit 1) as fechado, \
           not exists (select 1 from expedientes e where e.profissional_id = $1 and e.dia = extract(dow from x.aqui)::int \
                     and make_interval(mins => e.de_min) <= x.aqui - x.aqui::date::timestamp \
                     and make_interval(mins => e.ate_min) >= x.aqui - x.aqui::date::timestamp + make_interval(mins => x.dura)) as fora \
         from x left join compromissos k on k.id = $12 and k.serie_id is not null order by x.inicio",
    )
    .bind(v.profissional_id)
    .bind(v.tipo_id)
    .bind(v.inicio)
    .bind(v.cada_dias)
    .bind(v.vezes)
    .bind(v.duracao_min)
    .bind(&s.clinica.fuso)
    .bind(&v.inicios)
    .bind(v.sala_id.is_some())
    .bind(v.sala_id.flatten())
    .bind(v.equipamento_id)
    .bind(v.a_partir)
    .bind(v.depois_tipo_id)
    .fetch_all(&mut *tx)
    .await?;
    // Falta algum quando um dos serviços não é desta clínica ou saiu de uso.
    let quantos =
        if v.inicios.is_empty() { v.vezes.map_or(0, i32::unsigned_abs) as usize } else { v.inicios.len() };
    if pontos.is_empty() || pontos.len() != quantos {
        return Err(Erro::NaoEncontrado);
    }
    // Poucas buscas, e só para quem precisa: numa série torta de ponta a ponta o começo é errado, não os dias.
    let quer: Vec<Perto> = pontos
        .iter()
        .enumerate()
        .filter(|(_, p)| p.por_que().is_some())
        .take(6)
        .map(|(n, p)| {
            let (tipo_id, duracao_min) = match v.depois_tipo_id {
                Some(outro) if n > 0 && outro != v.tipo_id => (outro, None),
                _ => (v.tipo_id, v.duracao_min),
            };
            Perto { tipo_id, duracao_min, inicio: p.inicio, dia: p.dia }
        })
        .collect();
    let mut achados = mais_perto(&mut tx, &s.clinica.fuso, v.profissional_id, &quer, 4).await?.into_iter();
    let itens: Vec<Value> = pontos
        .iter()
        .map(|p| {
            let porque = p.por_que();
            let perto = porque.and_then(|_| achados.next()).unwrap_or_default();
            json!({ "inicio": Hora(p.inicio), "livre": porque.is_none(), "por_que": porque, "motivo": p.fechado, "perto": perto })
        })
        .collect();
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

#[derive(Clone, Copy)]
pub struct Perto {
    pub tipo_id: Uuid,
    pub duracao_min: Option<i32>,
    pub inicio: OffsetDateTime,
    pub dia: Dia,
}

/// Os livres mais perto de cada horário que não cabe, com a mesma pessoa. Não olha para trás de agora. Não havendo
/// o que procurar, não vai ao banco.
pub async fn mais_perto(
    tx: &mut Tx,
    fuso: &str,
    profissional_id: Uuid,
    quer: &[Perto],
    quantos: usize,
) -> Resposta<Vec<Vec<Vaga>>> {
    let agora = OffsetDateTime::now_utc();
    let ontem = agora.date().saturating_sub(Duration::DAY);
    let janelas: Vec<Janela> = quer
        .iter()
        .map(|q| Janela {
            de: Dia(q.dia.0.saturating_sub(Duration::days(3)).max(ontem)),
            tipo_id: q.tipo_id,
            duracao_min: q.duracao_min,
        })
        .collect();
    let Some(primeira) = janelas.first() else { return Ok(vec![]) };
    let p = Procura {
        profissional_id: Some(profissional_id),
        tipo_id: primeira.tipo_id,
        de: primeira.de,
        dias: 11,
        duracao_min: primeira.duracao_min,
        online: false,
        minuto: None,
        menos: None,
        maximo: 500,
    };
    let mut achados = procura_em(tx, fuso, p, &janelas, agora).await?;
    for (v, q) in achados.iter_mut().zip(quer) {
        v.sort_by_key(|v| (v.inicio.0 - q.inicio).abs());
        v.truncate(quantos);
        v.sort_by_key(|v| v.inicio);
    }
    Ok(achados)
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
    /// O serviço do segundo em diante, no tempo dele. Sem ele, todos são `tipo_id`.
    depois_tipo_id: Option<Uuid>,
    /// Quem paga todas as sessões, como em `POST /agenda/compromissos`.
    convenio_id: Option<Uuid>,
    #[serde(default)]
    particular: bool,
    equipamento_id: Option<Uuid>,
    duracao_min: Option<i32>,
    nota: Option<String>,
    /// Os horários já conferidos na tela.
    inicios: Vec<Hora>,
    /// Todas as datas fogem do jeito do tipo.
    por_video: Option<bool>,
    /// Quem estava na lista de espera sai dela junto.
    espera_id: Option<Uuid>,
}

pub async fn cria(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Corpo(mut n): Corpo<Criar>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarAgenda)?;
    confere_duracao(n.duracao_min)?;
    confere_quem_paga(n.convenio_id, n.particular)?;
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
                                   criado_por, convenio_id, equipamento_id, serie_id, serie_n, por_video, particular) \
         select $1, x.id, $3, d.id, case when $5 then $6 else d.sala_id end, t.id, x.inicio, \
                x.inicio + make_interval(mins => coalesce(case when t.id = $7 then $8 end, p.duracao_min, t.duracao_min)), $9, $10, $11, $12, $2, x.n, nullif($15, t.por_video), $16 \
         from unnest($13::uuid[], $14::timestamptz[]) with ordinality x(id, inicio, n) \
         join profissionais d on d.id = $4 and d.ativo \
         join tipos_atendimento t on t.id = case when x.n = 1 then $7 else coalesce($17, $7) end and t.ativo \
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
    .bind(n.por_video)
    .bind(n.particular)
    .bind(n.depois_tipo_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| traduz_da_serie(e.into()))?;
    if feitos.rows_affected() != ids.len() as u64 {
        return Err(Erro::NaoEncontrado);
    }
    if let Some(espera) = n.espera_id {
        let saiu = sqlx::query(
            "update espera set situacao = 'marcado', compromisso_id = $2, versao = versao + 1 \
             where id = $1 and paciente_id = $3 and situacao = 'esperando'",
        )
        .bind(espera)
        .bind(ids.first())
        .bind(n.paciente_id)
        .execute(&mut *tx)
        .await?;
        if saiu.rows_affected() == 0 {
            return Err(Erro::NaoEncontrado);
        }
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
    /// Os que não cabem na hora nova e vão para outra, um a um.
    #[serde(default)]
    trocas: Vec<Troca>,
}

#[derive(Deserialize)]
pub struct Troca {
    id: Uuid,
    inicio: Hora,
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
    if m.trocas.len() > MAIOR {
        return Err(Erro::invalido("serie_invalida", "Uma série tem de 2 a 60 horários."));
    }
    for t in &m.trocas {
        confere_periodo(t.inicio, Hora(t.inicio.0 + Duration::MINUTE))?;
    }
    let (troca_ids, troca_horas): (Vec<Uuid>, Vec<Hora>) = m.trocas.iter().map(|t| (t.id, t.inicio)).unzip();
    let mut tx = app.tx(&s).await?;
    // Empurrar uma semana põe cada um no lugar do seguinte por um instante.
    sqlx::query("set constraints sem_choque_profissional, sem_choque_sala, sem_choque_equipamento deferred")
        .execute(&mut *tx)
        .await?;
    let quantos = sqlx::query(
        "with b as (select c.serie_n, case when $4::timestamptz is null then interval '0' \
                      else ($4 at time zone $10) - (c.inicio at time zone $10) end as anda \
                    from compromissos c where c.id = $2 and c.serie_id = $1 and c.versao = $3), \
              z as (select c.id, coalesce(t.inicio, ((c.inicio at time zone $10) + b.anda) at time zone $10) as inicio \
                    from b, compromissos c left join unnest($11::uuid[], $12::timestamptz[]) t(id, inicio) on t.id = c.id \
                    where c.serie_id = $1 and c.serie_n >= b.serie_n and c.situacao in ('marcado','confirmado') \
                      and (c.id = $2 or c.inicio > now())) \
         update compromissos a set \
             inicio = z.inicio, \
             fim = z.inicio + coalesce(make_interval(mins => $5), a.fim - a.inicio), \
             profissional_id = coalesce($6, a.profissional_id), \
             sala_id = case when $7 then $8 \
                            when $6 <> a.profissional_id then (select d.sala_id from profissionais d where d.id = $6) \
                            else a.sala_id end, \
             situacao = case when (z.inicio at time zone $10)::date <> (a.inicio at time zone $10)::date then 'marcado' else a.situacao end, \
             tipo_id = coalesce($9, a.tipo_id), versao = a.versao + 1 \
         from z where a.id = z.id and a.situacao in ('marcado','confirmado')",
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
    .bind(&troca_ids)
    .bind(&troca_horas)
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

/// O que passou e ficou marcado não se cancela por aqui: quem veio ou faltou se resolve no próprio dia.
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
           and (a.id = $2 or a.inicio > now()) \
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
