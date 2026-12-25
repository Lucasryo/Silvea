//! Aonde a pessoa quer chegar no tratamento, medido. Quem diz que chegou é a pessoa que atende: aqui só se avisa.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::{OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::{
    comum::{anota, fixo, hoje, ja_foi, leu, nome, so_a_dela, texto, veio, velha},
    tratamentos::MODULO,
};

const POR_TRATAMENTO: i64 = 8;
const MAIOR: f64 = 1_000_000.0;

/// `agora` é a medida mais nova, a não ser que a pessoa tenha escrito outra coisa depois dela. `chegou` é só a conta:
/// quem muda a situação é a pessoa.
macro_rules! meta {
    () => {
        "select jsonb_build_object('id', m.id, 'tratamento_id', m.tratamento_id, 'nome', m.nome, 'comeco', m.comeco, 'alvo', m.alvo, \
             'agora', a.v, 'unidade', m.unidade, 'situacao', m.situacao, \
             'chegou', case when jsonb_typeof(m.alvo) = 'string' then coalesce(u.valor >= 10, false) \
                 when a.v is null then false \
                 when m.comeco is not null and m.comeco::float8 > m.alvo::float8 then a.v::float8 <= m.alvo::float8 \
                 else a.v::float8 >= m.alvo::float8 end, \
             'passos', (select coalesce(jsonb_agg(x.v order by x.quando, x.id), '[]') from ( \
                 select p.quando, p.id, jsonb_build_object('id', p.id, 'quando', p.quando, 'valor', p.valor, 'agora', p.agora, 'nota', p.nota, \
                     'por', (select f.nome from usuarios f where f.clinica_id = p.clinica_id and f.id = p.feita_por), \
                     'atendimento_id', p.atendimento_id) as v \
                 from tratamento_meta_passos p where p.clinica_id = m.clinica_id and p.meta_id = m.id \
                 and not exists (select from atendimentos t where t.clinica_id = p.clinica_id and t.id = p.atendimento_id and t.enganado_em is not null) \
                 order by p.quando desc, p.id desc limit 60) x), \
             'versao', m.versao) \
         from tratamento_metas m \
         left join lateral (select p.valor from tratamento_meta_passos p where p.clinica_id = m.clinica_id and p.meta_id = m.id \
                 and not exists (select from atendimentos t where t.clinica_id = p.clinica_id and t.id = p.atendimento_id and t.enganado_em is not null) \
             order by p.quando desc, p.id desc limit 1) u on true \
         left join lateral (select case when jsonb_typeof(m.alvo) = 'number' then to_jsonb(p.valor) else to_jsonb(p.agora) end as v \
             from tratamento_meta_passos p where p.clinica_id = m.clinica_id and p.meta_id = m.id \
                 and not exists (select from atendimentos t where t.clinica_id = p.clinica_id and t.id = p.atendimento_id and t.enganado_em is not null) \
                 and (m.agora_em is null or p.quando >= m.agora_em) and (jsonb_typeof(m.alvo) = 'number' or p.agora is not null) \
             order by p.quando desc, p.id desc limit 1) n on true \
         cross join lateral (select coalesce(n.v, m.agora, m.comeco) as v) a "
    };
}

async fn uma(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    sqlx::query_scalar(concat!(meta!(), "where m.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(tratamento): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let area = so_a_dela(&mut tx, &s).await?;
    let paciente: Option<Uuid> = sqlx::query_scalar(
        "select paciente_id from tratamentos where id = $1 and ($2::text is null or area is null or area = $2)",
    )
        .bind(tratamento)
        .bind(area)
        .fetch_optional(&mut *tx)
        .await?;
    leu(&mut tx, &s, paciente.ok_or(Erro::NaoEncontrado)?).await?;
    // As que andam e as alcançadas não passam de oito. O limite é para quem deixou muitas para trás.
    let itens: Vec<Value> = sqlx::query_scalar(concat!(
        meta!(),
        "where m.tratamento_id = $1 order by m.situacao = 'deixada', m.criada_em, m.id limit 40"
    ))
    .bind(tratamento)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

/// Número ou texto curto.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Medida {
    Numero(f64),
    Texto(String),
}

/// Até três casas. Inteiro sai inteiro: a tela mostra 12, não 12,0.
fn numero(n: f64) -> Resposta<Value> {
    if n.is_finite() && n.abs() <= MAIOR {
        let n = (n * 1000.0).round() / 1000.0;
        #[allow(clippy::cast_possible_truncation)]
        return Ok(if n.fract() == 0.0 { json!(n as i64) } else { json!(n) });
    }
    Err(Erro::invalido("fora_da_faixa", "O número é grande demais. Confira."))
}

impl Medida {
    fn confere(self, campo: &str) -> Resposta<Option<Value>> {
        match self {
            Self::Numero(n) => numero(n).map(Some),
            Self::Texto(t) => Ok(texto(Some(t), 120, campo)?.map(Value::String)),
        }
    }
}

fn mede(m: Option<Medida>, campo: &str) -> Resposta<Option<Value>> {
    m.map_or(Ok(None), |m| m.confere(campo))
}

/// Os três em número, ou os três em palavras.
fn mesmo_jeito(alvo: &Value, outros: [Option<&Value>; 2]) -> Resposta<()> {
    if outros.into_iter().flatten().all(|v| v.is_number() == alvo.is_number()) {
        return Ok(());
    }
    Err(Erro::invalido(
        "misturado",
        "Escreva o começo, o alvo e o agora do mesmo jeito: todos em número ou todos em palavras.",
    ))
}

fn sem_alvo() -> Erro {
    Erro::invalido("sem_alvo", "Diga aonde a pessoa quer chegar.")
}

fn demais() -> Erro {
    Erro::invalido(
        "metas_demais",
        format!("Cabem até {POR_TRATAMENTO} metas por tratamento. Deixe uma para trás antes."),
    )
}

/// Trava o tratamento e conta as que valem: duas pessoas criando juntas não passam de oito.
async fn cabe(tx: &mut Tx, s: &Sessao, tratamento: Uuid) -> Resposta<(Uuid, String, i64)> {
    let area = so_a_dela(tx, s).await?;
    sqlx::query("select 1 from tratamentos where id = $1 and ($2::text is null or area is null or area = $2) for no key update")
        .bind(tratamento)
        .bind(area)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    Ok(sqlx::query_as(
        "select paciente_id, situacao, (select count(*) from tratamento_metas m where m.clinica_id = t.clinica_id \
             and m.tratamento_id = t.id and m.situacao <> 'deixada') from tratamentos t where t.id = $1",
    )
    .bind(tratamento)
    .fetch_one(&mut **tx)
    .await?)
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    nome: String,
    comeco: Option<Medida>,
    alvo: Medida,
    agora: Option<Medida>,
    unidade: Option<String>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(tratamento): Caminho<Uuid>,
    Corpo(e): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let nome = nome(&e.nome, 120, "O nome da meta")?;
    let alvo = e.alvo.confere("O alvo")?.ok_or_else(sem_alvo)?;
    let (comeco, agora) = (mede(e.comeco, "O começo")?, mede(e.agora, "O agora")?);
    mesmo_jeito(&alvo, [comeco.as_ref(), agora.as_ref()])?;
    let unidade = texto(e.unidade, 20, "A unidade")?;
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let (paciente, situacao, quantas) = cabe(&mut tx, &s, tratamento).await?;
    let dela: Option<Uuid> = sqlx::query_scalar("select tratamento_id from tratamento_metas where id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    if let Some(t) = dela {
        if t != tratamento {
            return Err(Erro::NaoEncontrado);
        }
        let v = uma(&mut tx, id).await?;
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(v)));
    }
    if situacao == "terminado" {
        return Err(Erro::conflito("terminado", "O tratamento terminou. Abra outro para ter metas novas."));
    }
    if quantas >= POR_TRATAMENTO {
        return Err(demais());
    }
    sqlx::query(
        "insert into tratamento_metas (clinica_id, id, tratamento_id, nome, comeco, alvo, agora, agora_em, unidade, criada_por) \
         values ($1, $2, $3, $4, $5, $6, $7, case when $7::jsonb is not null then now() end, $8, $9)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(tratamento)
    .bind(&nome)
    .bind(&comeco)
    .bind(&alvo)
    .bind(&agora)
    .bind(&unidade)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    let v = uma(&mut tx, id).await?;
    anota(&mut tx, &s, "criou_meta_do_tratamento", paciente, "tratamento", id, 1).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Situacao {
    Andando,
    Alcancada,
    Deixada,
}
impl Situacao {
    fn t(self) -> &'static str {
        match self {
            Self::Andando => "andando",
            Self::Alcancada => "alcancada",
            Self::Deixada => "deixada",
        }
    }
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    nome: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    comeco: Option<Option<Medida>>,
    alvo: Option<Medida>,
    #[serde(default, deserialize_with = "veio")]
    agora: Option<Option<Medida>>,
    #[serde(default, deserialize_with = "veio")]
    unidade: Option<Option<String>>,
    situacao: Option<Situacao>,
}

#[derive(sqlx::FromRow)]
struct Presa {
    paciente_id: Uuid,
    nome: String,
    comeco: Option<Value>,
    alvo: Value,
    agora: Option<Value>,
    unidade: Option<String>,
    situacao: String,
    versao: i32,
    tem_passo: bool,
}

/// Primeiro o tratamento, depois a meta: a mesma ordem de quem cria, para ninguém esperar em círculo.
async fn prende(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<(Presa, i64)> {
    let tratamento: Uuid = sqlx::query_scalar("select tratamento_id from tratamento_metas where id = $1")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let (_, _, quantas) = cabe(tx, s, tratamento).await?;
    let m = sqlx::query_as(
        "select t.paciente_id, m.nome, m.comeco, m.alvo, m.agora, m.unidade, m.situacao, m.versao, \
             exists (select from tratamento_meta_passos p where p.clinica_id = m.clinica_id and p.meta_id = m.id) as tem_passo \
         from tratamento_metas m join tratamentos t on t.clinica_id = m.clinica_id and t.id = m.tratamento_id where m.id = $1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    Ok((m, quantas))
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
    let (m, quantas) = prende(&mut tx, &s, id).await?;
    velha((m.versao == e.versao).then_some(()))?;
    let alvo = match e.alvo {
        Some(a) => a.confere("O alvo")?.ok_or_else(sem_alvo)?,
        None => m.alvo.clone(),
    };
    let comeco = e.comeco.map_or(Ok(m.comeco), |c| mede(c, "O começo"))?;
    let escreveu = e.agora.is_some();
    let agora = e.agora.map_or(Ok(m.agora), |a| mede(a, "O agora"))?;
    mesmo_jeito(&alvo, [comeco.as_ref(), agora.as_ref()])?;
    if m.tem_passo && alvo.is_number() != m.alvo.is_number() {
        return Err(Erro::conflito(
            "ja_tem_passo",
            "Já há medidas nesta meta. Para medir de outro jeito, crie outra.",
        ));
    }
    let situacao = e.situacao.map_or(m.situacao.as_str(), |x| x.t());
    if m.situacao == "deixada" && situacao != "deixada" && quantas >= POR_TRATAMENTO {
        return Err(demais());
    }
    sqlx::query(
        "update tratamento_metas set nome = $2, comeco = $3, alvo = $4, agora = $5, \
             agora_em = case when $5::jsonb is null then null when $6 then now() else agora_em end, \
             unidade = $7, situacao = $8, versao = versao + 1 where id = $1",
    )
    .bind(id)
    .bind(e.nome.map_or(Ok(m.nome), |n| nome(&n, 120, "O nome da meta"))?)
    .bind(&comeco)
    .bind(&alvo)
    .bind(&agora)
    .bind(escreveu)
    .bind(e.unidade.map_or(Ok(m.unidade), |u| texto(u, 20, "A unidade"))?)
    .bind(situacao)
    .execute(&mut *tx)
    .await?;
    let v = uma(&mut tx, id).await?;
    anota(&mut tx, &s, "mudou_meta_do_tratamento", m.paciente_id, "tratamento", id, m.versao + 1).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Passo {
    id: Option<Uuid>,
    valor: f64,
    agora: Option<String>,
    nota: Option<String>,
    #[serde(default, with = "rfc3339::option")]
    quando: Option<OffsetDateTime>,
    atendimento_id: Option<Uuid>,
}

/// Uma medida. Em meta de palavras, `valor` vai de 0 a 10: quanto do caminho já foi.
pub async fn anda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Passo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let (nota, agora) = (texto(e.nota, 1000, "A nota")?, texto(e.agora, 120, "O agora")?);
    let quando = ja_foi(e.quando.unwrap_or_else(OffsetDateTime::now_utc))?;
    let valor = numero(e.valor)?.as_f64().unwrap_or_default();
    let passo = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let (m, _) = prende(&mut tx, &s, id).await?;
    if e.id.is_some() {
        let dela: Option<Uuid> =
            sqlx::query_scalar("select meta_id from tratamento_meta_passos where id = $1")
                .bind(passo)
                .fetch_optional(&mut *tx)
                .await?;
        if let Some(dela) = dela {
            if dela != id {
                return Err(Erro::NaoEncontrado);
            }
            let v = uma(&mut tx, id).await?;
            tx.commit().await?;
            return Ok((StatusCode::OK, Json(v)));
        }
    }
    if m.situacao != "andando" {
        return Err(Erro::conflito("meta_fechada", "Esta meta não está andando. Reabra antes de medir."));
    }
    if m.alvo.is_number() {
        if agora.is_some() {
            return Err(Erro::invalido("misturado", "Esta meta é em número. Escreva só o valor."));
        }
    } else if !(0.0..=10.0).contains(&valor) {
        return Err(Erro::invalido("fora_da_faixa", "Nesta meta a medida vai de 0 a 10."));
    }
    sqlx::query(
        "insert into tratamento_meta_passos (clinica_id, id, meta_id, quando, valor, agora, nota, atendimento_id, feita_por) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(s.clinica.id)
    .bind(passo)
    .bind(id)
    .bind(quando)
    .bind(valor)
    .bind(&agora)
    .bind(&nota)
    .bind(e.atendimento_id)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(|e| fixo(e.into(), "Registre sem ligar a ele."))?;
    let v = andou(&mut tx, id).await?;
    anota(&mut tx, &s, "mediu_meta_do_tratamento", m.paciente_id, "tratamento", passo, m.versao + 1).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

async fn andou(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    sqlx::query("update tratamento_metas set versao = versao + 1 where id = $1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    uma(tx, id).await
}

/// Só quem mediu, e no mesmo dia.
pub async fn tira(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((id, passo)): Caminho<(Uuid, Uuid)>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let (m, _) = prende(&mut tx, &s, id).await?;
    let hoje = hoje(&mut tx, &s).await?;
    let (de, em): (Uuid, time::Date) = sqlx::query_as(
        "select feita_por, (criada_em at time zone $3)::date from tratamento_meta_passos where id = $1 and meta_id = $2",
    )
    .bind(passo)
    .bind(id)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if de != s.usuario {
        return Err(Erro::SemAcesso);
    }
    if em != hoje {
        return Err(Erro::conflito("passou_o_dia", "O dia da medida passou. Registre outra com o certo."));
    }
    sqlx::query("delete from tratamento_meta_passos where id = $1")
        .bind(passo)
        .execute(&mut *tx)
        .await
        .map_err(|e| fixo(e.into(), "Registre outra com o certo."))?;
    let v = andou(&mut tx, id).await?;
    anota(&mut tx, &s, "tirou_medida_do_tratamento", m.paciente_id, "tratamento", passo, m.versao + 1)
        .await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    #[test]
    fn numero_inteiro_sai_inteiro_e_o_absurdo_nao_entra() {
        assert_eq!(numero(12.0).unwrap(), json!(12));
        assert_eq!(numero(1.23456).unwrap(), json!(1.235));
        for n in [f64::NAN, f64::INFINITY, 1e9] {
            assert!(numero(n).is_err());
        }
    }

    #[test]
    fn numero_e_palavra_nao_se_misturam() {
        let (n, t) = (json!(3), json!("Com apoio"));
        assert!(mesmo_jeito(&n, [Some(&n), None]).is_ok() && mesmo_jeito(&t, [Some(&t), Some(&t)]).is_ok());
        assert!(mesmo_jeito(&n, [Some(&t), None]).is_err() && mesmo_jeito(&t, [None, Some(&n)]).is_err());
    }
}
