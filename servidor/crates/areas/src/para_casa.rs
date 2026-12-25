//! Para casa: o que a pessoa faz entre um encontro e outro, e o que ela marcou pelo celular. A conta de quanto foi
//! feito mora no banco (`casa_semana`, `casa_resumo`), porque o celular, em `documentos`, mostra a mesma.

use std::collections::BTreeMap;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, areas, auditoria,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::comum::{
    Pagina, Versao, anota, area_de, cursor, dia, em_pagina, hoje, le_cursor, leu, nome, outra_area,
    so_a_dela, texto, veio_dia, velha,
};

pub const MODULO: &str = "para_casa";
const ITENS: usize = 20;
const MODELOS: i64 = 100;

macro_rules! programa {
    () => {
        "jsonb_build_object('id', p.id, 'paciente_id', p.paciente_id, 'nome', p.nome, 'situacao', p.situacao, 'de', p.de, 'ate', p.ate, \
             'itens', p.itens, 'recado', p.recado, 'encerrado_em', p.encerrado_em, 'criado_em', p.criado_em, \
             'por', (select jsonb_build_object('id', u.id, 'nome', u.nome) from usuarios u where u.clinica_id = p.clinica_id and u.id = p.criado_por), \
             'versao', p.versao, 'resumo', to_jsonb(r))"
    };
}

async fn um(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Value> {
    sqlx::query_scalar(concat!(
        "select ",
        programa!(),
        " from casa_programas p cross join lateral casa_resumo(p, $2) r where p.id = $1"
    ))
    .bind(id)
    .bind(&s.clinica.fuso)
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
        programa!(),
        ", p.criado_em, p.id from casa_programas p cross join lateral casa_resumo(p, $4) r \
         where p.paciente_id = $1 and (p.criado_em, p.id) < ($2, $3) and ($5::text is null or p.area is null or p.area = $5) \
         order by p.criado_em desc, p.id desc limit 31"
    ))
    .bind(paciente)
    .bind(ate.0)
    .bind(ate.1)
    .bind(&s.clinica.fuso)
    .bind(area)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens = itens.into_iter().map(|(v, q, id)| (v, (q, id))).collect();
    Ok(Json(em_pagina(itens, |(q, id)| cursor(*q, *id))))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Tipo {
    Fazer,
    Registrar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Pergunta {
    Dor,
    Humor,
    Livre,
}

#[derive(Debug, Deserialize)]
pub struct ItemNovo {
    id: Option<Uuid>,
    tipo: Tipo,
    nome: String,
    como: Option<String>,
    quantas: Option<String>,
    /// 0 é domingo. Vazio é todo dia.
    #[serde(default)]
    dias: Vec<i64>,
    vezes_por_dia: Option<i64>,
    pergunta: Option<Pergunta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Item {
    id: Uuid,
    tipo: Tipo,
    nome: String,
    como: Option<String>,
    quantas: Option<String>,
    dias: Vec<i64>,
    vezes_por_dia: i64,
    pergunta: Option<Pergunta>,
    /// De quando vale este combinado. Só o servidor escreve.
    #[serde(with = "dia")]
    desde: Date,
}

/// Confere cada item. `antes` são os que já estavam: quem não mudou os dias nem as vezes continua a conta.
fn confere(itens: Vec<ItemNovo>, antes: &[Item], hoje: Date) -> Resposta<Vec<Item>> {
    if itens.is_empty() {
        return Err(Erro::invalido("sem_item", "Ponha pelo menos um item."));
    }
    if itens.len() > ITENS {
        return Err(Erro::invalido("itens_demais", format!("Cabem até {ITENS} itens.")));
    }
    let velhos: BTreeMap<Uuid, &Item> = antes.iter().map(|i| (i.id, i)).collect();
    let mut l: Vec<Item> = Vec::with_capacity(itens.len());
    for i in itens {
        let nome = nome(&i.nome, 120, "O nome do item")?;
        let mut dias = i.dias;
        if dias.iter().any(|d| !(0..=6).contains(d)) {
            return Err(Erro::invalido("dia_invalido", format!("Confira os dias da semana de {nome}.")));
        }
        dias.sort_unstable();
        dias.dedup();
        if dias.len() == 7 {
            dias.clear();
        }
        let vezes = i.vezes_por_dia.unwrap_or(1);
        if !(1..=6).contains(&vezes) {
            return Err(Erro::invalido("fora_da_faixa", format!("{nome}: de 1 a 6 vezes por dia.")));
        }
        let id = i.id.unwrap_or_else(novo_id);
        if l.iter().any(|x| x.id == id) {
            return Err(Erro::invalido("item_repetido", format!("{nome} veio duas vezes.")));
        }
        let desde =
            velhos.get(&id).filter(|v| v.dias == dias && v.vezes_por_dia == vezes).map_or(hoje, |v| v.desde);
        l.push(Item {
            id,
            tipo: i.tipo,
            como: texto(i.como, 1000, "Como fazer")?,
            quantas: texto(i.quantas, 60, "Quantas vezes")?,
            nome,
            dias,
            vezes_por_dia: vezes,
            pergunta: i.pergunta,
            desde,
        });
    }
    Ok(l)
}

fn datas(de: Date, ate: Option<Date>, hoje: Date) -> Resposta<()> {
    let longe = |d: Date| (d - hoje).whole_days() > 730;
    if de.year() < 2000 || longe(de) || ate.is_some_and(longe) {
        return Err(Erro::invalido("data_invalida", "Confira as datas. Elas vão até dois anos à frente."));
    }
    if ate.is_some_and(|a| a < de) {
        return Err(Erro::invalido("datas_trocadas", "O último dia vem antes do primeiro."));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    nome: String,
    #[serde(default, with = "dia::option")]
    de: Option<Date>,
    #[serde(default, with = "dia::option")]
    ate: Option<Date>,
    itens: Vec<ItemNovo>,
    recado: Option<String>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let (nome, recado) = (nome(&e.nome, 120, "O nome do programa")?, texto(e.recado, 1000, "O recado")?);
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let hoje = hoje(&mut tx, &s).await?;
    let de = e.de.unwrap_or(hoje);
    datas(de, e.ate, hoje)?;
    let itens = confere(e.itens, &[], hoje)?;
    let area = area_de(&mut tx, s.profissional).await?;
    let entrou = sqlx::query(
        "insert into casa_programas (clinica_id, id, paciente_id, nome, de, ate, itens, recado, andando_desde, criado_por, area) \
         select $1, $2, p.id, $4, $5, $6, $7, $8, $5, $9, $10 from pacientes p where p.id = $3 on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(&nome)
    .bind(de)
    .bind(e.ate)
    .bind(Jsonb(&itens))
    .bind(&recado)
    .bind(s.usuario)
    .bind(area)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let v = um(&mut tx, &s, id).await?;
    // Id já usado em outra pessoa não conta de quem é.
    if v["paciente_id"] != json!(paciente) {
        return Err(Erro::NaoEncontrado);
    }
    if entrou == 0 {
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(v)));
    }
    anota(&mut tx, &s, "passou_para_casa", paciente, MODULO, id, 1).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(sqlx::FromRow)]
struct Preso {
    paciente_id: Uuid,
    situacao: String,
    de: Date,
    ate: Option<Date>,
    itens: Jsonb<Vec<Item>>,
    encerrado_no_dia: Option<Date>,
}

/// O programa preso até o fim: a marca do celular e quem edita entram em fila.
async fn prende(tx: &mut Tx, s: &Sessao, id: Uuid, versao: i32) -> Resposta<Preso> {
    let area = so_a_dela(tx, s).await?;
    let (p, atual): (Uuid, i32) =
        sqlx::query_as("select id, versao from casa_programas where id = $1 and ($2::text is null or area is null or area = $2) for no key update")
            .bind(id)
            .bind(area)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    velha((atual == versao).then_some(()))?;
    Ok(sqlx::query_as(
        "select paciente_id, situacao, de, ate, itens, (encerrado_em at time zone $2)::date as encerrado_no_dia \
         from casa_programas where id = $1",
    )
    .bind(p)
    .bind(&s.clinica.fuso)
    .fetch_one(&mut **tx)
    .await?)
}

#[derive(Deserialize)]
pub struct Inteiro {
    versao: i32,
    nome: String,
    #[serde(default, with = "dia::option")]
    de: Option<Date>,
    #[serde(default, with = "dia::option")]
    ate: Option<Date>,
    itens: Vec<ItemNovo>,
    recado: Option<String>,
}

pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Inteiro>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let (nome, recado) = (nome(&e.nome, 120, "O nome do programa")?, texto(e.recado, 1000, "O recado")?);
    let mut tx = app.tx(&s).await?;
    let p = prende(&mut tx, &s, id, e.versao).await?;
    if p.situacao == "encerrado" {
        return Err(encerrado());
    }
    let hoje = hoje(&mut tx, &s).await?;
    let de = e.de.unwrap_or(p.de);
    datas(de, e.ate, hoje)?;
    let itens = confere(e.itens, &p.itens, hoje)?;
    sqlx::query(
        "update casa_programas set nome = $2, de = $3, ate = $4, itens = $5, recado = $6, versao = versao + 1 where id = $1",
    )
    .bind(id)
    .bind(&nome)
    .bind(de)
    .bind(e.ate)
    .bind(Jsonb(&itens))
    .bind(&recado)
    .execute(&mut *tx)
    .await?;
    let v = um(&mut tx, &s, id).await?;
    anota(&mut tx, &s, "mudou_para_casa", p.paciente_id, MODULO, id, e.versao + 1).await?;
    tx.commit().await?;
    Ok(Json(v))
}

fn encerrado() -> Erro {
    Erro::conflito("encerrado", "O programa está encerrado. Retome antes de mudar.")
}

pub async fn encerra(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Versao>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let p = prende(&mut tx, &s, id, e.versao).await?;
    if p.situacao == "encerrado" {
        return Err(Erro::conflito("encerrado", "O programa já está encerrado."));
    }
    sqlx::query(
        "update casa_programas set situacao = 'encerrado', encerrado_em = now(), versao = versao + 1 where id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let v = um(&mut tx, &s, id).await?;
    anota(&mut tx, &s, "encerrou_para_casa", p.paciente_id, MODULO, id, e.versao + 1).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Retomada {
    versao: i32,
    /// Sem o campo, fica a data que estava. Nulo é sem fim marcado.
    #[serde(default, deserialize_with = "veio_dia")]
    ate: Option<Option<Date>>,
}

pub async fn retoma(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Retomada>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let p = prende(&mut tx, &s, id, e.versao).await?;
    let Some(fim) = p.encerrado_no_dia else {
        return Err(Erro::conflito("andando", "O programa já está andando."));
    };
    let hoje = hoje(&mut tx, &s).await?;
    let ate = e.ate.unwrap_or(p.ate);
    if ate.is_some_and(|a| a < hoje) {
        return Err(Erro::conflito("data_passou", "O último dia já passou. Escolha outro para retomar."));
    }
    datas(p.de, ate, hoje)?;
    // Encerrado e retomado no mesmo dia não perdeu dia nenhum.
    sqlx::query(
        "update casa_programas set situacao = 'andando', encerrado_em = null, ate = $2, \
             andando_desde = case when $3 then andando_desde else $4 end, versao = versao + 1 where id = $1",
    )
    .bind(id)
    .bind(ate)
    .bind(fim == hoje)
    .bind(hoje)
    .execute(&mut *tx)
    .await?;
    let v = um(&mut tx, &s, id).await?;
    anota(&mut tx, &s, "retomou_para_casa", p.paciente_id, MODULO, id, e.versao + 1).await?;
    tx.commit().await?;
    Ok(Json(v))
}

/// O que a pessoa marcou, do mais novo. O nome e a pergunta são os da hora em que ela marcou.
pub async fn registros(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Pagina>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let ate = le_cursor(q.cursor.as_deref())?;
    let mut tx = app.tx(&s).await?;
    let area = so_a_dela(&mut tx, &s).await?;
    let paciente: Option<Uuid> = sqlx::query_scalar(
        "select paciente_id from casa_programas where id = $1 and ($2::text is null or area is null or area = $2)",
    )
        .bind(id)
        .bind(area)
        .fetch_optional(&mut *tx)
        .await?;
    leu(&mut tx, &s, paciente.ok_or(Erro::NaoEncontrado)?).await?;
    let itens: Vec<(Value, OffsetDateTime, Uuid)> = sqlx::query_as(
        "select jsonb_build_object('id', m.id, 'item_id', m.item_id, 'item', m.item, 'pergunta', m.pergunta, 'dia', m.dia, \
             'quando', m.quando, 'vez', m.vez, 'nota', m.nota, 'texto', m.texto), m.quando, m.id \
         from casa_marcas m where m.programa_id = $1 and m.desmarcada_em is null and (m.quando, m.id) < ($2, $3) \
         order by m.quando desc, m.id desc limit 31",
    )
    .bind(id)
    .bind(ate.0)
    .bind(ate.1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens = itens.into_iter().map(|(v, q, id)| (v, (q, id))).collect();
    Ok(Json(em_pagina(itens, |(q, id)| cursor(*q, *id))))
}

// Modelos da clínica -------------------------------------------------------------------------------------------------

macro_rules! modelo {
    () => {
        "jsonb_build_object('id', m.id, 'area', m.area, 'nome', m.nome, 'itens', m.itens, 'recado', m.recado, \
             'por', (select u.nome from usuarios u where u.clinica_id = m.clinica_id and u.id = m.criado_por), 'versao', m.versao)"
    };
}

#[derive(Deserialize)]
pub struct DaArea {
    area: Option<String>,
}

fn area_certa(a: Option<String>) -> Resposta<Option<String>> {
    match a.filter(|a| !a.is_empty()) {
        Some(a) if areas::acha(&a).is_none() => {
            Err(Erro::invalido("area_desconhecida", "Esta área não existe."))
        }
        a => Ok(a),
    }
}

/// Com `area`, os dela e os que servem a todas. Não passam de `MODELOS`, então vêm todos.
pub async fn modelos(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<DaArea>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let pedida = area_certa(q.area)?;
    let mut tx = app.tx(&s).await?;
    let area = so_a_dela(&mut tx, &s).await?.map(str::to_owned).or(pedida);
    let itens: Vec<Value> = sqlx::query_scalar(concat!(
        "select ",
        modelo!(),
        " from casa_modelos m where $1::text is null or m.area is null or m.area = $1 order by m.nome, m.id limit 100"
    ))
    .bind(&area)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

#[derive(Deserialize)]
pub struct Modelo {
    id: Option<Uuid>,
    area: Option<String>,
    nome: String,
    itens: Vec<ItemNovo>,
    recado: Option<String>,
}

/// O item do modelo não tem `desde`: quem começa a contar é o programa que nasce dele.
fn sem_desde(itens: &[Item]) -> Value {
    let mut v = json!(itens);
    for i in v.as_array_mut().into_iter().flatten() {
        if let Some(o) = i.as_object_mut() {
            o.remove("desde");
        }
    }
    v
}

pub async fn guarda_modelo(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Modelo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let (nome, recado) = (nome(&e.nome, 120, "O nome do modelo")?, texto(e.recado, 1000, "O recado")?);
    let dita = area_certa(e.area)?;
    let itens = sem_desde(&confere(e.itens, &[], Date::MIN)?);
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let area = match so_a_dela(&mut tx, &s).await? {
        Some(a) if dita.as_deref().is_some_and(|d| d != a) => return Err(outra_area()),
        Some(a) => Some(a.to_owned()),
        None => dita,
    };
    let entrou: bool = sqlx::query_scalar(
        "with n as (insert into casa_modelos (clinica_id, id, area, nome, itens, recado, criado_por) \
             select $1, $2, $3, $4, $5, $6, $7 where (select count(*) from casa_modelos) < $8 \
             on conflict (clinica_id, id) do nothing returning 1) select exists (select from n)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&area)
    .bind(&nome)
    .bind(&itens)
    .bind(&recado)
    .bind(s.usuario)
    .bind(MODELOS)
    .fetch_one(&mut *tx)
    .await?;
    let v: Option<Value> =
        sqlx::query_scalar(concat!("select ", modelo!(), " from casa_modelos m where m.id = $1"))
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let v = v.ok_or_else(|| {
        Erro::invalido(
            "modelos_demais",
            format!("Cabem até {MODELOS} modelos. Apague um que não se usa mais."),
        )
    })?;
    if !entrou {
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(v)));
    }
    auditoria::registra(&mut tx, &s, "guardou_modelo_de_casa", "modelo_de_casa", Some(id), None).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

pub async fn apaga_modelo(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let area = so_a_dela(&mut tx, &s).await?;
    let saiu = sqlx::query(
        "delete from casa_modelos where id = $1 and ($2::text is null or area is null or area = $2)",
    )
    .bind(id)
    .bind(area)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if saiu == 0 {
        return Err(Erro::NaoEncontrado);
    }
    auditoria::registra(&mut tx, &s, "apagou_modelo_de_casa", "modelo_de_casa", Some(id), None).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;

    fn item(mut v: Value) -> ItemNovo {
        v["tipo"] = "fazer".into();
        v["nome"] = "Ponte".into();
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn a_conta_recomeca_so_quando_mudam_os_dias_ou_as_vezes() {
        let id = Uuid::from_u128(1);
        let (ontem, hoje) = (date!(2026 - 12 - 20), date!(2026 - 12 - 21));
        let l = confere(vec![item(json!({ "id": id, "dias": [5, 1, 1] }))], &[], ontem).unwrap();
        assert_eq!((l[0].dias.as_slice(), l[0].vezes_por_dia, l[0].desde), (&[1, 5][..], 1, ontem));
        let de_novo = |v: Value| confere(vec![item(v)], &l, hoje).unwrap()[0].desde;
        assert_eq!(de_novo(json!({ "id": id, "dias": [1, 5], "como": "Devagar" })), ontem);
        assert_eq!(de_novo(json!({ "id": id, "dias": [1] })), hoje);
        assert_eq!(de_novo(json!({ "id": id, "dias": [1, 5], "vezes_por_dia": 2 })), hoje);
        assert_eq!(de_novo(json!({ "dias": [1, 5] })), hoje);
    }

    #[test]
    fn item_errado_diz_o_que_e() {
        let hoje = date!(2026 - 12 - 21);
        let id = Uuid::from_u128(1);
        let nao = |l: Vec<ItemNovo>| match confere(l, &[], hoje).unwrap_err() {
            Erro::Invalido { codigo, .. } => codigo,
            _ => "",
        };
        assert_eq!(nao(vec![]), "sem_item");
        assert_eq!(nao((0..21).map(|_| item(json!({}))).collect()), "itens_demais");
        assert_eq!(nao(vec![item(json!({ "dias": [7] }))]), "dia_invalido");
        assert_eq!(nao(vec![item(json!({ "vezes_por_dia": 7 }))]), "fora_da_faixa");
        assert_eq!(nao(vec![item(json!({ "id": id })), item(json!({ "id": id }))]), "item_repetido");
        assert_eq!(nao(vec![item(json!({ "quantas": "x".repeat(61) }))]), "texto_longo");
        let todo_dia = confere(vec![item(json!({ "dias": [0, 1, 2, 3, 4, 5, 6] }))], &[], hoje).unwrap();
        assert!(todo_dia[0].dias.is_empty(), "todo dia se escreve de um jeito só");
    }

    #[test]
    fn datas_fora_de_ordem_ou_de_outro_seculo() {
        let hoje = date!(2026 - 12 - 21);
        assert!(datas(hoje, None, hoje).is_ok() && datas(hoje, Some(hoje), hoje).is_ok());
        assert!(datas(hoje, Some(date!(2026 - 12 - 20)), hoje).is_err());
        assert!(datas(date!(1026 - 12 - 21), None, hoje).is_err());
        assert!(datas(hoje, Some(date!(2126 - 12 - 21)), hoje).is_err());
    }
}
