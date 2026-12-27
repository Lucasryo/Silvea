//! Sessões contadas: quantas a pessoa combinou, quantas já fez e em qual está hoje.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, areas,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::{Date, Duration, OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::comum::{
    Pagina, anota, area_de, cursor, dia, em_pagina, ja_foi, le_cursor, leu, nome, outra_area, so_a_dela,
    texto, veio, velha,
};

pub const MODULO: &str = "sessoes_fisio";

/// O tratamento `t`, com a conta e cada sessão. `n` é a ordem só das que aconteceram.
macro_rules! tratamento {
    () => {
        "jsonb_build_object('id', t.id, 'paciente_id', t.paciente_id, 'nome', t.nome, 'area', t.area, 'total', t.total, \
             'feitas', x.feitas, 'faltas', x.faltas, 'objetivo', t.objetivo, \
             'profissional', (select jsonb_build_object('id', f.id, 'nome', f.nome) from profissionais f \
                 where f.clinica_id = t.clinica_id and f.id = t.profissional_id), \
             'situacao', t.situacao, 'sessoes', x.sessoes, 'versao', t.versao, \
             'metas', (select jsonb_build_object('total', count(*), 'alcancadas', count(*) filter (where m.situacao = 'alcancada')) \
                 from tratamento_metas m where m.clinica_id = t.clinica_id and m.tratamento_id = t.id and m.situacao <> 'deixada'))"
    };
}
macro_rules! conta {
    () => {
        " cross join lateral (select count(*) filter (where s.como = 'feita') as feitas, count(*) filter (where s.como = 'faltou') as faltas, \
             coalesce(jsonb_agg(jsonb_build_object('id', s.id, 'n', case when s.como = 'feita' then s.n end, 'quando', s.quando, \
                 'atendimento_id', s.atendimento_id, 'como', s.como, 'nota', s.nota) order by s.quando, s.id), '[]') as sessoes \
           from (select y.*, count(*) filter (where y.como = 'feita') over (order by y.quando, y.id) as n \
                 from tratamento_sessoes y where y.clinica_id = t.clinica_id and y.tratamento_id = t.id) s) x "
    };
}

async fn um(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    sqlx::query_scalar(concat!("select ", tratamento!(), " from tratamentos t", conta!(), "where t.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(p): Busca<Pagina>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let ate = le_cursor(p.cursor.as_deref())?;
    let mut tx = app.tx(&s).await?;
    leu(&mut tx, &s, paciente).await?;
    let area = so_a_dela(&mut tx, &s).await?;
    let itens: Vec<(Value, OffsetDateTime, Uuid)> = sqlx::query_as(concat!(
        "select ",
        tratamento!(),
        ", t.criado_em, t.id from tratamentos t",
        conta!(),
        "where t.paciente_id = $1 and (t.criado_em, t.id) < ($2, $3) and ($4::text is null or t.area is null or t.area = $4) \
         order by t.criado_em desc, t.id desc limit 31"
    ))
    .bind(paciente)
    .bind(ate.0)
    .bind(ate.1)
    .bind(area)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens = itens.into_iter().map(|(v, q, id)| (v, (q, id))).collect();
    Ok(Json(em_pagina(itens, |(q, id)| cursor(*q, *id))))
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    nome: String,
    total: i16,
    area: Option<String>,
    objetivo: Option<String>,
    profissional_id: Option<Uuid>,
}

fn total_certo(t: i16) -> Resposta<i16> {
    if (1..=400).contains(&t) {
        Ok(t)
    } else {
        Err(Erro::invalido("fora_da_faixa", "O total vai de 1 a 400 sessões."))
    }
}

fn area_certa(a: Option<String>) -> Resposta<Option<String>> {
    match a {
        Some(a) if areas::acha(&a).is_none() => {
            Err(Erro::invalido("area_desconhecida", "Esta área não existe."))
        }
        a => Ok(a),
    }
}

/// De que área nasce: a de quem atende, ou a que quem não atende disse.
async fn carimba(
    tx: &mut Tx,
    s: &nucleo::Sessao,
    dita: Option<String>,
    profissional: Option<Uuid>,
) -> Resposta<String> {
    let area = match so_a_dela(tx, s).await? {
        Some(a) if dita.as_deref().is_some_and(|d| d != a) => return Err(outra_area()),
        Some(a) => a.to_owned(),
        None => match dita {
            Some(d) => d,
            None => area_de(tx, profissional).await?.to_owned(),
        },
    };
    Ok(area)
}

fn sem_profissional(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    if e.regra() == Some("tratamentos_clinica_id_profissional_id_fkey") {
        return Erro::invalido("profissional_desconhecido", "Escolha um profissional da clínica.");
    }
    e
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let (nome, total) = (nome(&e.nome, 120, "O nome do tratamento")?, total_certo(e.total)?);
    let (area, objetivo) = (area_certa(e.area)?, texto(e.objetivo, 2000, "O objetivo")?);
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let quem = e.profissional_id.or(s.profissional);
    let area = carimba(&mut tx, &s, area, quem).await?;
    let entrou = sqlx::query(
        "insert into tratamentos (clinica_id, id, paciente_id, nome, area, total, objetivo, profissional_id, criado_por) \
         select $1, $2, p.id, $4, $5, $6, $7, $8, $9 from pacientes p where p.id = $3 on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(&nome)
    .bind(&area)
    .bind(total)
    .bind(&objetivo)
    .bind(quem)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(sem_profissional)?
    .rows_affected();
    let v = um(&mut tx, id).await?;
    // Id já usado em outra pessoa não conta de quem é.
    if v["paciente_id"] != json!(paciente) {
        return Err(Erro::NaoEncontrado);
    }
    if entrou == 0 {
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(v)));
    }
    anota(&mut tx, &s, "abriu_tratamento", paciente, "tratamento", id, 1).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Situacao {
    Andando,
    Terminado,
    Parado,
}
impl Situacao {
    fn t(self) -> &'static str {
        match self {
            Self::Andando => "andando",
            Self::Terminado => "terminado",
            Self::Parado => "parado",
        }
    }
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    nome: Option<String>,
    total: Option<i16>,
    #[serde(default, deserialize_with = "veio")]
    area: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    objetivo: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    profissional_id: Option<Option<Uuid>>,
    situacao: Option<Situacao>,
}

/// O tratamento preso até o fim: duas pessoas contando ao mesmo tempo entram em fila.
#[derive(sqlx::FromRow)]
struct Preso {
    paciente_id: Uuid,
    nome: String,
    area: Option<String>,
    total: i16,
    objetivo: Option<String>,
    profissional_id: Option<Uuid>,
    situacao: String,
    versao: i32,
    feitas: i64,
}

async fn prende(tx: &mut Tx, s: &nucleo::Sessao, id: Uuid) -> Resposta<Preso> {
    let area = so_a_dela(tx, s).await?;
    let achou: Option<Uuid> = sqlx::query_scalar(
        "select id from tratamentos where id = $1 and ($2::text is null or area is null or area = $2) for update",
    )
        .bind(id)
        .bind(area)
        .fetch_optional(&mut **tx)
        .await?;
    let id = achou.ok_or(Erro::NaoEncontrado)?;
    // Depois da fila: a conta lê o que o outro acabou de gravar.
    Ok(sqlx::query_as(
        "select paciente_id, nome, area, total, objetivo, profissional_id, situacao, versao, \
             (select count(*) from tratamento_sessoes s where s.clinica_id = t.clinica_id and s.tratamento_id = t.id and s.como = 'feita') as feitas \
         from tratamentos t where t.id = $1",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?)
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let t = prende(&mut tx, &s, id).await?;
    velha((t.versao == e.versao).then_some(()))?;
    let total = e.total.map_or(Ok(t.total), total_certo)?;
    if i64::from(total) < t.feitas {
        return Err(Erro::conflito(
            "ja_fez_mais",
            format!("Já foram {} sessões. O total não pode ser menor.", t.feitas),
        ));
    }
    let area = match e.area.map(area_certa).transpose()? {
        Some(nova)
            if nova != t.area
                && so_a_dela(&mut tx, &s).await?.is_some_and(|a| nova.as_deref() != Some(a)) =>
        {
            return Err(outra_area());
        }
        Some(nova) => nova,
        None => t.area,
    };
    sqlx::query(
        "update tratamentos set nome = $2, total = $3, area = $4, objetivo = $5, profissional_id = $6, situacao = $7, versao = versao + 1 \
         where id = $1",
    )
    .bind(id)
    .bind(e.nome.map_or(Ok(t.nome), |n| nome(&n, 120, "O nome do tratamento"))?)
    .bind(total)
    .bind(area)
    .bind(e.objetivo.map_or(Ok(t.objetivo), |o| texto(o, 2000, "O objetivo"))?)
    .bind(e.profissional_id.unwrap_or(t.profissional_id))
    .bind(e.situacao.map_or(t.situacao, |x| x.t().to_owned()))
    .execute(&mut *tx)
    .await
    .map_err(sem_profissional)?;
    let v = um(&mut tx, id).await?;
    anota(&mut tx, &s, "mudou_tratamento", t.paciente_id, "tratamento", id, t.versao + 1).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Como {
    Feita,
    Faltou,
    Desmarcou,
}
impl Como {
    fn t(self) -> &'static str {
        match self {
            Self::Feita => "feita",
            Self::Faltou => "faltou",
            Self::Desmarcou => "desmarcou",
        }
    }
}

#[derive(Deserialize)]
pub struct Sessao {
    id: Option<Uuid>,
    como: Como,
    #[serde(default, with = "rfc3339::option")]
    quando: Option<OffsetDateTime>,
    atendimento_id: Option<Uuid>,
    nota: Option<String>,
}

/// Conta uma sessão. O mesmo atendimento não conta duas vezes, mesmo com dois toques.
pub async fn conta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Sessao>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let nota = texto(e.nota, 1000, "A nota")?;
    let quando = ja_foi(e.quando.unwrap_or_else(OffsetDateTime::now_utc))?;
    let sessao = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let t = prende(&mut tx, &s, id).await?;
    if e.id.is_some() {
        let ja: bool = sqlx::query_scalar(
            "select exists (select from tratamento_sessoes where id = $1 and tratamento_id = $2)",
        )
        .bind(sessao)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if ja {
            let v = um(&mut tx, id).await?;
            tx.commit().await?;
            return Ok((StatusCode::OK, Json(v)));
        }
    }
    match &*t.situacao {
        "parado" => {
            return Err(Erro::conflito(
                "parado",
                "O tratamento está parado. Retome antes de contar a sessão.",
            ));
        }
        "terminado" => return Err(Erro::conflito("terminado", "O tratamento terminou. Abra outro.")),
        _ if e.como == Como::Feita && t.feitas >= i64::from(t.total) => {
            return Err(Erro::conflito(
                "completo",
                format!("As {} sessões já foram feitas. Aumente o total ou abra outro tratamento.", t.total),
            ));
        }
        _ => {}
    }
    if e.como != Como::Feita && foi_atendido(&mut tx, &s, &t, quando).await? {
        return Err(Erro::conflito(
            "ja_atendido",
            "Há atendimento desta pessoa neste dia. Conte como sessão feita, ou escolha outro dia para a falta.",
        ));
    }
    let entrou = sqlx::query(
        "insert into tratamento_sessoes (clinica_id, id, tratamento_id, quando, como, atendimento_id, nota, marcada_por) \
         select $1, $2, $3, $4, $5, $6, $7, $8 where $6::uuid is null or exists (select from atendimentos a where a.id = $6 and a.paciente_id = $9)",
    )
    .bind(s.clinica.id)
    .bind(sessao)
    .bind(id)
    .bind(quando)
    .bind(e.como.t())
    .bind(e.atendimento_id)
    .bind(&nota)
    .bind(s.usuario)
    .bind(t.paciente_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        let e = Erro::from(e);
        match e.regra() {
            Some("sessao_do_atendimento") => Erro::conflito("ja_contada", "Este atendimento já contou uma sessão."),
            Some("tratamento_sessoes_pkey") => Erro::NaoEncontrado,
            _ => e,
        }
    })?
    .rows_affected();
    if entrou == 0 {
        return Err(Erro::NaoEncontrado);
    }
    let v = andou(&mut tx, id).await?;
    let acao = match e.como {
        Como::Feita => "contou_sessao",
        Como::Faltou => "anotou_falta",
        Como::Desmarcou => "anotou_desmarque",
    };
    anota(&mut tx, &s, acao, t.paciente_id, "tratamento", id, t.versao + 1).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

/// Quem foi atendido naquele dia, por quem cuida do tratamento ou por quem está na sessão, não faltou.
async fn foi_atendido(tx: &mut Tx, s: &nucleo::Sessao, t: &Preso, quando: OffsetDateTime) -> Resposta<bool> {
    Ok(sqlx::query_scalar(
        "select exists (select from atendimentos a where a.paciente_id = $1 and a.profissional_id in ($2, $3) \
             and a.enganado_em is null and (a.situacao = 'encerrado' or btrim(a.texto) <> '') \
             and (a.comecou_em at time zone $5)::date = ($4 at time zone $5)::date)",
    )
    .bind(t.paciente_id)
    .bind(t.profissional_id)
    .bind(s.profissional)
    .bind(quando)
    .bind(&s.clinica.fuso)
    .fetch_one(&mut **tx)
    .await?)
}

async fn andou(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    sqlx::query("update tratamentos set versao = versao + 1 where id = $1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    um(tx, id).await
}

pub async fn tira(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((id, sessao)): Caminho<(Uuid, Uuid)>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let t = prende(&mut tx, &s, id).await?;
    let saiu = sqlx::query("delete from tratamento_sessoes where id = $1 and tratamento_id = $2")
        .bind(sessao)
        .bind(id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if saiu == 0 {
        return Err(Erro::NaoEncontrado);
    }
    let v = andou(&mut tx, id).await?;
    anota(&mut tx, &s, "tirou_sessao", t.paciente_id, "tratamento", id, t.versao + 1).await?;
    tx.commit().await?;
    Ok(Json(v))
}

/// O nome do tratamento é escrito por quem atende: só o lê quem lê prontuário. Os outros têm a profissão e a conta.
fn le_nome(s: &nucleo::Sessao) -> bool {
    s.permissoes.tem(Permissao::VerProntuario)
}

/// Quem está na penúltima, na última ou já fez todas e ninguém encerrou. Quem espera há mais tempo primeiro.
pub async fn acabando(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(p): Busca<Pagina>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFichaPaciente)?;
    app.exige_modulo(&s, MODULO).await?;
    let depois = match p.cursor.as_deref().filter(|c| !c.is_empty()) {
        Some(c) => le_cursor(Some(c))?,
        None => (OffsetDateTime::UNIX_EPOCH, Uuid::nil()),
    };
    let mut tx = app.tx(&s).await?;
    let area = so_a_dela(&mut tx, &s).await?;
    let itens: Vec<(Value, OffsetDateTime, Uuid)> = sqlx::query_as(
        "select jsonb_build_object('id', t.id, 'paciente', jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)), \
                 'telefone', p.telefone, 'nome', case when $4 then t.nome end, 'area', t.area, 'profissional', (select jsonb_build_object('id', f.id, 'nome', f.nome) \
                 from profissionais f where f.clinica_id = t.clinica_id and f.id = t.profissional_id), \
             'total', t.total, 'feitas', x.feitas, 'restam', t.total - x.feitas, 'versao', t.versao), t.criado_em, t.id \
         from tratamentos t join pacientes p on p.clinica_id = t.clinica_id and p.id = t.paciente_id \
         cross join lateral (select count(*) as feitas from tratamento_sessoes s \
             where s.clinica_id = t.clinica_id and s.tratamento_id = t.id and s.como = 'feita') x \
         where t.situacao = 'andando' and x.feitas > 0 and t.total - x.feitas <= 2 and (t.criado_em, t.id) > ($1, $2) and p.junto_de is null \
             and ($3::text is null or t.area is null or t.area = $3) \
             and not exists (select from pacientes_ficha f where f.clinica_id = p.clinica_id and f.paciente_id = p.id \
                 and (f.falecido_em is not null or not f.ativo)) \
         order by t.criado_em, t.id limit 31",
    )
    .bind(depois.0)
    .bind(depois.1)
    .bind(area)
    .bind(le_nome(&s))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens = itens.into_iter().map(|(v, q, id)| (v, (q, id))).collect();
    Ok(Json(em_pagina(itens, |(q, id)| cursor(*q, *id))))
}

#[derive(Deserialize)]
pub struct Quais {
    situacao: Option<Situacao>,
    #[serde(default)]
    meus: bool,
    cursor: Option<String>,
}

/// Os da clínica inteira, na situação pedida. Quem está mais perto do fim primeiro. Sem o objetivo, que é prontuário, e o
/// nome só para quem o lê.
pub async fn da_clinica(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Quais>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFichaPaciente)?;
    app.exige_modulo(&s, MODULO).await?;
    // Quantas faltam, e no empate o mais antigo.
    let depois = match q.cursor.as_deref().filter(|c| !c.is_empty()) {
        Some(c) => {
            let (n, resto) = c.split_once('_').unwrap_or_default();
            let (quando, id) = le_cursor(Some(resto).filter(|r| !r.is_empty()))?;
            (
                n.parse::<i64>()
                    .map_err(|_| Erro::invalido("pedido_invalido", "O endereço veio incompleto."))?,
                quando,
                id,
            )
        }
        None => (-1, OffsetDateTime::UNIX_EPOCH, Uuid::nil()),
    };
    let mut tx = app.tx(&s).await?;
    let area = so_a_dela(&mut tx, &s).await?;
    let itens: Vec<(Value, i64, OffsetDateTime, Uuid)> = sqlx::query_as(
        "select jsonb_build_object('id', t.id, 'paciente', jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)), \
                 'telefone', p.telefone, 'nome', case when $8 then t.nome end, 'area', t.area, 'profissional', (select jsonb_build_object('id', f.id, 'nome', f.nome) \
                 from profissionais f where f.clinica_id = t.clinica_id and f.id = t.profissional_id), \
             'total', t.total, 'feitas', x.feitas, 'faltas', x.faltas, 'restam', t.total - x.feitas, 'ultima', x.ultima, \
             'situacao', t.situacao, 'versao', t.versao) \
             || case when $2::uuid is null then '{}' else jsonb_build_object('meu', t.profissional_id is not distinct from $2) end, \
             t.total - x.feitas, t.criado_em, t.id \
         from tratamentos t join pacientes p on p.clinica_id = t.clinica_id and p.id = t.paciente_id \
         cross join lateral (select count(*) filter (where s.como = 'feita') as feitas, count(*) filter (where s.como = 'faltou') as faltas, \
                 max(s.quando) filter (where s.como = 'feita') as ultima from tratamento_sessoes s \
             where s.clinica_id = t.clinica_id and s.tratamento_id = t.id) x \
         where t.situacao = $1 and (not $3 or t.profissional_id = $2) and p.junto_de is null and ($7::text is null or t.area is null or t.area = $7) \
             and (t.total - x.feitas, t.criado_em, t.id) > ($4, $5, $6) \
             and ($1 <> 'andando' or not exists (select from pacientes_ficha f where f.clinica_id = p.clinica_id and f.paciente_id = p.id \
                 and (f.falecido_em is not null or not f.ativo))) \
         order by t.total - x.feitas, t.criado_em, t.id limit 31",
    )
    .bind(q.situacao.unwrap_or(Situacao::Andando).t())
    .bind(s.profissional)
    .bind(q.meus)
    .bind(depois.0)
    .bind(depois.1)
    .bind(depois.2)
    .bind(area)
    .bind(le_nome(&s))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens = itens.into_iter().map(|(v, n, q, id)| (v, (n, q, id))).collect();
    Ok(Json(em_pagina(itens, |(n, q, id)| format!("{n}_{}", cursor(*q, *id)))))
}

#[derive(Deserialize)]
pub struct Dias {
    #[serde(with = "dia")]
    de: Date,
    #[serde(with = "dia")]
    ate: Date,
}

/// Qual sessão é cada horário. O que já contou diz o número dela. O que ainda vem conta as feitas mais os horários
/// de antes, do mesmo paciente com o mesmo profissional. Passou do total, não diz nada: ninguém combinou aquela.
pub async fn na_agenda(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Dias>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerAgenda)?;
    app.exige_modulo(&s, MODULO).await?;
    if q.ate < q.de || q.ate - q.de > Duration::days(45) {
        return Err(Erro::invalido("periodo_invalido", "Escolha até 45 dias."));
    }
    let mut tx = app.tx(&s).await?;
    let area = so_a_dela(&mut tx, &s).await?;
    let itens: Vec<Value> = sqlx::query_scalar(
        "with marco as (select ($1::date)::timestamp at time zone $3 as de, ($2::date + 1)::timestamp at time zone $3 as ate, \
                 date_trunc('day', now() at time zone $3) at time zone $3 as hoje), \
         gente as (select distinct c.paciente_id, c.profissional_id from compromissos c, marco m where c.inicio >= m.de and c.inicio < m.ate), \
         em_curso as (select distinct on (g.paciente_id, g.profissional_id) g.paciente_id, g.profissional_id, t.clinica_id, t.id, t.nome, t.total \
             from gente g join tratamentos t on t.paciente_id = g.paciente_id and t.profissional_id = g.profissional_id and t.situacao = 'andando' \
                 and ($4::text is null or t.area is null or t.area = $4) \
             order by g.paciente_id, g.profissional_id, t.criado_em desc, t.id desc), \
         sessoes as (select t.id as tratamento_id, s.quando, a.compromisso_id, \
                 row_number() over (partition by t.id order by s.quando, s.id) as n \
             from em_curso t join tratamento_sessoes s on s.clinica_id = t.clinica_id and s.tratamento_id = t.id and s.como = 'feita' \
             left join atendimentos a on a.clinica_id = s.clinica_id and a.id = s.atendimento_id), \
         horarios as (select c.id, c.inicio, t.id as tratamento_id, t.nome, t.total, \
                 (select min(s.n) from sessoes s where s.tratamento_id = t.id and (s.compromisso_id = c.id \
                     or (s.compromisso_id is null and (s.quando at time zone $3)::date = (c.inicio at time zone $3)::date))) as foi \
             from em_curso t join compromissos c on c.paciente_id = t.paciente_id and c.profissional_id = t.profissional_id \
                 and c.situacao not in ('cancelado', 'faltou') cross join marco m where c.inicio >= least(m.de, m.hoje) and c.inicio < m.ate), \
         numerados as (select h.*, coalesce(h.foi, case when h.inicio >= m.hoje then (select count(*) from sessoes s where s.tratamento_id = h.tratamento_id) \
                 + count(*) filter (where h.foi is null and h.inicio >= m.hoje) over (partition by h.tratamento_id order by h.inicio, h.id) end) as n \
             from horarios h cross join marco m) \
         select jsonb_build_object('compromisso_id', x.id, 'tratamento_id', x.tratamento_id, 'nome', case when $5 then x.nome end, 'n', x.n, 'total', x.total) \
         from numerados x cross join marco m where x.inicio >= m.de and x.n <= x.total order by x.inicio, x.id limit 2000",
    )
    .bind(q.de)
    .bind(q.ate)
    .bind(&s.clinica.fuso)
    .bind(area)
    .bind(le_nome(&s))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}
