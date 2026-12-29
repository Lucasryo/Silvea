//! A empresa que a profissional visita, e o que ficou para acertar. O dia a dia da cozinha não é daqui.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos, novo_id, registros,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::{
    grupos::campo,
    nutrientes::arredonda,
    roteiros,
    tipos::{Dia, Hora, hoje, talvez, telefone, texto, veio},
};

pub const PAGINA: usize = 30;
const TIPOS: [&str; 5] = ["restaurante", "industria", "escola", "hospital", "outro"];

/// # Errors
/// Sem a permissão, ou com o módulo desligado.
pub async fn pode(app: &App, s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::RegistrarRotina)?;
    app.exige_modulo(s, "empresas").await
}

pub async fn entra(app: &App, s: &Sessao) -> Resposta<Tx> {
    pode(app, s).await?;
    app.tx(s).await
}

#[derive(Deserialize)]
struct DoBanco {
    id: Uuid,
    dia: Dia,
    situacao: String,
    conforme_pct: Option<i16>,
    roteiro: String,
    vistos: i32,
}

#[derive(Serialize, Deserialize)]
#[serde(try_from = "DoBanco")]
struct Ultima {
    id: Uuid,
    dia: Dia,
    situacao: String,
    conforme_pct: Option<i16>,
    sem_resposta: i32,
}

impl TryFrom<DoBanco> for Ultima {
    type Error = &'static str;
    fn try_from(v: DoBanco) -> Result<Self, Self::Error> {
        let sem_resposta =
            roteiros::sem_resposta(&v.roteiro, v.vistos).map_err(|_| "roteiro desconhecido")?;
        Ok(Self { id: v.id, dia: v.dia, situacao: v.situacao, conforme_pct: v.conforme_pct, sem_resposta })
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Empresa {
    pub id: Uuid,
    pub nome: String,
    cnpj: Option<String>,
    pub tipo: String,
    endereco: Option<String>,
    contato: Option<String>,
    telefone: Option<String>,
    email: Option<String>,
    horas_mes: Option<f64>,
    responsavel_tecnica: bool,
    pub situacao: String,
    versao: i32,
    ultima_visita: Option<Jsonb<Ultima>>,
    abertas: i64,
    vencidas: i64,
}

macro_rules! empresa {
    ($resto:literal) => {
        concat!(
            "select e.id, e.nome, e.cnpj, e.tipo, e.endereco, e.contato, e.telefone, e.email, e.horas_mes::float8 as horas_mes, \
                 e.responsavel_tecnica, e.situacao, e.versao, v.v as ultima_visita, p.abertas, p.vencidas \
             from empresas e \
             left join lateral (select jsonb_build_object('id', v.id, 'dia', v.dia, 'situacao', v.situacao, 'conforme_pct', v.conforme_pct, 'roteiro', v.roteiro, 'vistos', jsonb_array_length(v.respostas)) as v \
                 from visitas_tecnicas v where v.clinica_id = e.clinica_id and v.empresa_id = e.id order by v.dia desc, v.id desc limit 1) v on true \
             left join lateral (select count(*) as abertas, count(*) filter (where p.ate < (now() at time zone $2)::date) as vencidas \
                 from empresa_pendencias p where p.clinica_id = e.clinica_id and p.empresa_id = e.id and p.situacao = 'aberta') p on true \
             where e.clinica_id = $1 ",
            $resto
        )
    };
}

/// # Errors
/// `NaoEncontrado` quando não é desta clínica.
pub async fn acha(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Empresa> {
    sqlx::query_as(empresa!("and e.id = $3"))
        .bind(s.clinica.id)
        .bind(&s.clinica.fuso)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

/// Para começar algo novo nela.
///
/// # Errors
/// `empresa_encerrada`, ou `NaoEncontrado`.
pub async fn em_dia(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Empresa> {
    let e = acha(tx, s, id).await?;
    if e.situacao == "ativa" {
        Ok(e)
    } else {
        Err(Erro::conflito(
            "empresa_encerrada",
            "O trabalho nesta empresa foi encerrado. Deixe ativa de novo antes.",
        ))
    }
}

fn uma_de<'a>(t: &'a str, quais: &[&str], codigo: &'static str, diga: &str) -> Resposta<&'a str> {
    if quais.contains(&t) { Ok(t) } else { Err(Erro::invalido(codigo, diga)) }
}
fn tipo_certo(t: &str) -> Resposta<&str> {
    uma_de(t, &TIPOS, "tipo_desconhecido", "Escolha restaurante, indústria, escola, hospital ou outro.")
}
fn situacao_certa(t: &str) -> Resposta<&str> {
    uma_de(t, &["ativa", "encerrada"], "situacao_invalida", "A empresa fica ativa ou encerrada.")
}

fn cnpj_certo(t: Option<&str>) -> Resposta<Option<String>> {
    let c = registros::so_letras(t.unwrap_or_default());
    if c.is_empty() {
        Ok(None)
    } else if registros::cnpj_certo(&c) {
        Ok(Some(c))
    } else {
        Err(Erro::invalido("cnpj_invalido", "Este CNPJ não existe. Confira os números."))
    }
}

fn email_certo(t: Option<&str>) -> Resposta<Option<String>> {
    let t = talvez(t, "o e-mail", 200)?;
    let certo = |e: &str| {
        !e.contains(char::is_whitespace)
            && e.split_once('@').is_some_and(|(a, b)| {
                !a.is_empty()
                    && !b.contains('@')
                    && b.contains('.')
                    && !b.starts_with('.')
                    && !b.ends_with('.')
            })
    };
    if t.as_deref().is_none_or(certo) {
        Ok(t)
    } else {
        Err(Erro::invalido("email_invalido", "Confira o e-mail."))
    }
}

fn horas_certas(h: Option<f64>) -> Resposta<Option<f64>> {
    match h.map(|h| arredonda(h, 1)) {
        Some(h) if !(h > 0.0 && h <= 744.0) => {
            Err(Erro::invalido("horas_invalidas", "Escreva quantas horas por mês, de 0,1 a 744."))
        }
        h => Ok(h),
    }
}

fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some("empresa_cnpj") => Erro::conflito("cnpj_repetido", "Já existe uma empresa com este CNPJ."),
        Some("pendencia_aberta") => {
            Erro::conflito("ja_tem_pendencia", "Este item já tem outra pendência aberta nesta empresa.")
        }
        Some(r) if r.ends_with("_fkey") => Erro::NaoEncontrado,
        _ => e,
    }
}

#[derive(Deserialize)]
pub struct Quais {
    situacao: Option<String>,
}

/// As ativas primeiro, em ordem de nome.
pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Quais>) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s).await?;
    let l: Vec<Empresa> = sqlx::query_as(empresa!(
        "and ($3::text is null or e.situacao = $3) order by e.situacao, sem_acento(e.nome), e.id limit 200"
    ))
    .bind(s.clinica.id)
    .bind(&s.clinica.fuso)
    .bind(q.situacao.as_deref().map(situacao_certa).transpose()?)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l })))
}

pub async fn ve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Empresa>> {
    let mut tx = entra(&app, &s).await?;
    let e = acha(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(e))
}

/// Os mesmos para todas as clínicas: moram no programa.
pub async fn roteiros(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::RegistrarRotina)?;
    app.exige_modulo(&s, "empresas").await?;
    Ok(Json(json!({ "itens": roteiros::ROTEIROS })))
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    nome: String,
    tipo: String,
    cnpj: Option<String>,
    endereco: Option<String>,
    contato: Option<String>,
    telefone: Option<String>,
    email: Option<String>,
    horas_mes: Option<f64>,
    #[serde(default)]
    responsavel_tecnica: bool,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Empresa>)> {
    let mut tx = entra(&app, &s).await?;
    let id = e.id.unwrap_or_else(novo_id);
    let nova = sqlx::query(
        "insert into empresas (clinica_id, id, nome, cnpj, tipo, endereco, contato, telefone, email, horas_mes, responsavel_tecnica, criada_por) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10::float8::numeric, $11, $12) on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(texto(&e.nome, "o nome da empresa", 2, 160)?)
    .bind(cnpj_certo(e.cnpj.as_deref())?)
    .bind(tipo_certo(&e.tipo)?)
    .bind(talvez(e.endereco.as_deref(), "o endereço", 300)?)
    .bind(talvez(e.contato.as_deref(), "o contato", 120)?)
    .bind(telefone(e.telefone.as_deref())?)
    .bind(email_certo(e.email.as_deref())?)
    .bind(horas_certas(e.horas_mes)?)
    .bind(e.responsavel_tecnica)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected()
        == 1;
    if nova {
        auditoria::registra(&mut tx, &s, "criou_empresa", "empresa", Some(id), None).await?;
        eventos::publica(&mut tx, s.clinica.id, "empresa", id, 1).await?;
    }
    let e = acha(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(e)))
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudanca {
    versao: i32,
    nome: Option<String>,
    tipo: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    cnpj: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    endereco: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    contato: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    telefone: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    email: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    horas_mes: Option<Option<f64>>,
    responsavel_tecnica: Option<bool>,
    situacao: Option<String>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<Empresa>> {
    let mut tx = entra(&app, &s).await?;
    let nome = e.nome.as_deref().map(|n| texto(n, "o nome da empresa", 2, 160)).transpose()?;
    let endereco = campo(&e.endereco, "o endereço", 300)?;
    let contato = campo(&e.contato, "o contato", 120)?;
    let fone = (e.telefone.is_some(), telefone(e.telefone.as_ref().and_then(Option::as_deref))?);
    let versao: i32 =
        sqlx::query_scalar("select versao from empresas where clinica_id = $1 and id = $2 for update")
            .bind(s.clinica.id)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    if versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    sqlx::query(
        "update empresas set nome = coalesce($3, nome), tipo = coalesce($4, tipo), situacao = coalesce($5, situacao), \
             responsavel_tecnica = coalesce($6, responsavel_tecnica), cnpj = case when $7 then $8 else cnpj end, \
             endereco = case when $9 then $10 else endereco end, contato = case when $11 then $12 else contato end, \
             telefone = case when $13 then $14 else telefone end, email = case when $15 then $16 else email end, \
             horas_mes = case when $17 then $18::float8::numeric else horas_mes end, versao = versao + 1 \
         where clinica_id = $1 and id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(nome)
    .bind(e.tipo.as_deref().map(tipo_certo).transpose()?)
    .bind(e.situacao.as_deref().map(situacao_certa).transpose()?)
    .bind(e.responsavel_tecnica)
    .bind(e.cnpj.is_some())
    .bind(cnpj_certo(e.cnpj.flatten().as_deref())?)
    .bind(endereco.0)
    .bind(endereco.1)
    .bind(contato.0)
    .bind(contato.1)
    .bind(fone.0)
    .bind(fone.1)
    .bind(e.email.is_some())
    .bind(email_certo(e.email.flatten().as_deref())?)
    .bind(e.horas_mes.is_some())
    .bind(horas_certas(e.horas_mes.flatten())?)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    auditoria::registra(&mut tx, &s, "mudou_empresa", "empresa", Some(id), None).await?;
    eventos::publica(&mut tx, s.clinica.id, "empresa", id, versao + 1).await?;
    let e = acha(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(e))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Pendencia {
    id: Uuid,
    empresa: Jsonb<Value>,
    visita_id: Option<Uuid>,
    item_id: Option<String>,
    /// Onde está na norma, quando veio de um item do roteiro.
    #[sqlx(skip)]
    onde: Option<&'static str>,
    texto: String,
    quem: String,
    ate: Dia,
    situacao: String,
    vencida: bool,
    resolvida_em: Option<Hora>,
    versao: i32,
}

impl Pendencia {
    pub fn com_onde(mut self) -> Self {
        self.onde = self.item_id.as_deref().and_then(roteiros::item).map(|i| i.onde);
        self
    }
}

/// `$1` a clínica e `$2` o fuso.
macro_rules! pendencia {
    ($resto:literal) => {
        concat!(
            "select p.id, jsonb_build_object('id', e.id, 'nome', e.nome) as empresa, p.visita_id, p.item as item_id, p.texto, p.quem, p.ate, \
                 p.situacao, p.situacao = 'aberta' and p.ate < (now() at time zone $2)::date as vencida, p.resolvida_em, p.versao \
             from empresa_pendencias p join empresas e on e.clinica_id = p.clinica_id and e.id = p.empresa_id \
             where p.clinica_id = $1 ",
            $resto
        )
    };
}

/// As abertas da empresa e as que esta visita fez.
///
/// # Errors
/// Quando o banco não responde.
pub async fn da_visita(tx: &mut Tx, s: &Sessao, empresa: Uuid, visita: Uuid) -> Resposta<Vec<Pendencia>> {
    let l: Vec<Pendencia> = sqlx::query_as(pendencia!(
        "and p.empresa_id = $3 and (p.situacao = 'aberta' or p.visita_id = $4) order by p.situacao, p.ate, p.id limit 300"
    ))
    .bind(s.clinica.id)
    .bind(&s.clinica.fuso)
    .bind(empresa)
    .bind(visita)
    .fetch_all(&mut **tx)
    .await?;
    Ok(l.into_iter().map(Pendencia::com_onde).collect())
}

async fn uma(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Json<Pendencia>> {
    let p: Pendencia = sqlx::query_as(pendencia!("and p.id = $3"))
        .bind(s.clinica.id)
        .bind(&s.clinica.fuso)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    Ok(Json(p.com_onde()))
}

#[derive(Deserialize)]
pub struct Procura {
    situacao: Option<String>,
    empresa_id: Option<Uuid>,
    cursor: Option<Uuid>,
}

fn da_pendencia(t: &str) -> Resposta<&str> {
    uma_de(t, &["aberta", "resolvida"], "situacao_invalida", "A pendência fica aberta ou resolvida.")
}

/// De todas as empresas. A vencida há mais tempo primeiro; das resolvidas, a mais nova.
pub async fn pendencias(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Procura>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s).await?;
    let sql = match da_pendencia(q.situacao.as_deref().unwrap_or("aberta"))? {
        "aberta" => pendencia!(
            "and p.situacao = 'aberta' and ($3::uuid is null or p.empresa_id = $3) and ($4::uuid is null or (p.ate, p.id) > \
                 (select c.ate, c.id from empresa_pendencias c where c.clinica_id = $1 and c.id = $4)) order by p.ate, p.id limit 31"
        ),
        _ => pendencia!(
            "and p.situacao = 'resolvida' and ($3::uuid is null or p.empresa_id = $3) and ($4::uuid is null or (p.resolvida_em, p.id) < \
                 (select c.resolvida_em, c.id from empresa_pendencias c where c.clinica_id = $1 and c.id = $4)) \
             order by p.resolvida_em desc, p.id desc limit 31"
        ),
    };
    let mut l: Vec<Pendencia> = sqlx::query_as(sql)
        .bind(s.clinica.id)
        .bind(&s.clinica.fuso)
        .bind(q.empresa_id)
        .bind(q.cursor)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let cursor = l.last().filter(|_| mais).map(|p| p.id);
    let l: Vec<Pendencia> = l.into_iter().map(Pendencia::com_onde).collect();
    Ok(Json(json!({ "itens": l, "cursor": cursor })))
}

#[derive(Deserialize)]
pub struct NovaPendencia {
    id: Option<Uuid>,
    texto: String,
    quem: String,
    ate: Dia,
}

pub async fn anota(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(empresa): Caminho<Uuid>,
    Corpo(e): Corpo<NovaPendencia>,
) -> Resposta<(StatusCode, Json<Pendencia>)> {
    let mut tx = entra(&app, &s).await?;
    em_dia(&mut tx, &s, empresa).await?;
    let id = e.id.unwrap_or_else(novo_id);
    if e.ate < hoje(&mut tx, &s).await? {
        return Err(Erro::invalido("prazo_antes", "O prazo já passou. Escolha hoje ou um dia depois."));
    }
    let nova = sqlx::query(
        "insert into empresa_pendencias (clinica_id, id, empresa_id, texto, quem, ate, criada_por) values ($1, $2, $3, $4, $5, $6, $7) \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(empresa)
    .bind(texto(&e.texto, "o que falta acertar", 2, 1000)?)
    .bind(texto(&e.quem, "quem vai resolver", 2, 120)?)
    .bind(e.ate)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected()
        == 1;
    if nova {
        auditoria::registra(&mut tx, &s, "criou_pendencia", "pendencia", Some(id), None).await?;
        eventos::publica(&mut tx, s.clinica.id, "empresa", empresa, 1).await?;
    }
    let p = uma(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, p))
}

#[derive(Deserialize)]
pub struct MudaPendencia {
    versao: i32,
    texto: Option<String>,
    quem: Option<String>,
    ate: Option<Dia>,
    situacao: Option<String>,
}

pub async fn muda_pendencia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<MudaPendencia>,
) -> Resposta<Json<Pendencia>> {
    let mut tx = entra(&app, &s).await?;
    let (empresa, antes, versao): (Uuid, String, i32) = sqlx::query_as(
        "select empresa_id, situacao, versao from empresa_pendencias where clinica_id = $1 and id = $2 for update",
    )
    .bind(s.clinica.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    let agora = e.situacao.as_deref().map(da_pendencia).transpose()?.unwrap_or(&antes);
    sqlx::query(
        "update empresa_pendencias set texto = coalesce($3, texto), quem = coalesce($4, quem), ate = coalesce($5, ate), situacao = $6, \
             resolvida_em = case when $6 = 'resolvida' then coalesce(resolvida_em, now()) end, \
             resolvida_por = case when $6 = 'resolvida' then coalesce(resolvida_por, $7) end, versao = versao + 1 \
         where clinica_id = $1 and id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(e.texto.as_deref().map(|t| texto(t, "o que falta acertar", 2, 1000)).transpose()?)
    .bind(e.quem.as_deref().map(|t| texto(t, "quem vai resolver", 2, 120)).transpose()?)
    .bind(e.ate)
    .bind(agora)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    let fez =
        if agora == "resolvida" && antes == "aberta" { "resolveu_pendencia" } else { "mudou_pendencia" };
    auditoria::registra(&mut tx, &s, fez, "pendencia", Some(id), None).await?;
    eventos::publica(&mut tx, s.clinica.id, "empresa", empresa, versao + 1).await?;
    let p = uma(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(p)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn confere_o_que_se_escreve() {
        assert_eq!(cnpj_certo(Some("11.222.333/0001-81")).ok().flatten().as_deref(), Some("11222333000181"));
        assert!(cnpj_certo(Some("11.222.333/0001-82")).is_err());
        assert!(cnpj_certo(Some(" ")).is_ok_and(|c| c.is_none()));
        for e in ["a@b", "a b@c.com", "@c.com", "a@c.", "a@@c.com"] {
            assert!(email_certo(Some(e)).is_err(), "{e}");
        }
        assert!(email_certo(Some("cozinha@exemplo.com.br")).is_ok());
        assert!(horas_certas(Some(0.0)).is_err() && horas_certas(Some(f64::NAN)).is_err());
        assert!(horas_certas(Some(12.5)).is_ok());
    }
}
