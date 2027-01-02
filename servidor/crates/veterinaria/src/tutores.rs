//! O tutor: quem recebe o recado e a conta. O contato dele vai sozinho para a ficha de cada animal, pelo banco.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro,
    Permissao::{EditarPaciente, VerFichaPaciente},
    Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos, novo_id,
    registros::{TELEFONE_PEDE, cpf_certo, so_letras, telefone_certo, telefone_guardado},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::tipos::{da_busca, entra, talvez, texto, veio};

const PAGINA: usize = 30;

#[derive(Serialize, sqlx::FromRow)]
pub struct Tutor {
    id: Uuid,
    nome: String,
    cpf: Option<String>,
    telefone: Option<String>,
    email: Option<String>,
    endereco: Option<String>,
    animais: Value,
    versao: i32,
}

macro_rules! tutor {
    ($resto:literal) => {
        concat!(
            "select t.id, t.nome, t.cpf, t.telefone, t.email, t.endereco, t.versao, \
                 coalesce((select jsonb_agg(jsonb_build_object('id', p.id, 'nome', p.nome, 'especie', a.especie, 'obito', obito_do_animal(p.id)) \
                         order by obito_do_animal(p.id) is not null, p.nome, p.id) \
                     from animais a join pacientes p on p.clinica_id = a.clinica_id and p.id = a.paciente_id \
                     where a.clinica_id = t.clinica_id and a.tutor_id = t.id), '[]') as animais \
             from tutores t ",
            $resto
        )
    };
}

/// Mais uma palavra que precisa bater. O banco junta uma vez quem tem a palavra e depois só confere.
macro_rules! tambem {
    ($n:literal) => {
        concat!(
            " and (($4::text[])[",
            $n,
            "] is null or w.tutor_id in (select a.tutor_id from tutor_palavras a where a.clinica_id = $1 \
                 and a.palavra >= ($4::text[])[",
            $n,
            "] collate \"C\" and a.palavra < (($4::text[])[",
            $n,
            "] || chr(1114111)) collate \"C\"))"
        )
    };
}

/// As palavras do tutor e as dos animais dele, juntas: `thor joana` acha a Joana do Thor. Percorre o índice já em
/// ordem de palavra e nome e para na página cheia. Quem tem duas palavras que batem só entra na primeira.
const LISTA: &str = concat!(
    tutor!(
        "join (select w.palavra, w.nome as ordem, w.tutor_id from tutor_palavras w \
         where w.clinica_id = $1 and w.palavra >= $2 and w.palavra < $3 \
             and not exists (select 1 from tutor_palavras a where $2 <> '' and a.clinica_id = $1 and a.tutor_id = w.tutor_id \
                 and a.palavra >= $2 and a.palavra < w.palavra)"
    ),
    tambem!(1),
    tambem!(2),
    tambem!(3),
    tambem!(4),
    tambem!(5),
    " and ($5::uuid is null or (w.palavra, w.nome, w.tutor_id) > \
         (select x.palavra, x.nome, x.tutor_id from tutor_palavras x where x.clinica_id = $1 and x.tutor_id = $5 \
             and x.palavra >= $2 and x.palavra < $3 order by x.palavra limit 1)) \
     order by w.palavra, w.nome, w.tutor_id limit 31) q on q.tutor_id = t.id \
     where t.clinica_id = $1 order by q.palavra, q.ordem, q.tutor_id"
);

async fn le(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Tutor> {
    sqlx::query_as(tutor!("where t.clinica_id = $1 and t.id = $2"))
        .bind(s.clinica.id)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Procura {
    #[serde(default)]
    busca: String,
    cursor: Option<Uuid>,
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Procura>) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, VerFichaPaciente, "veterinaria").await?;
    let mut b = da_busca(&q.busca);
    // A palavra vazia está em todo tutor: sem busca, a lista anda pelo mesmo índice, em ordem de nome.
    let (de, ate) = if b.is_empty() {
        (String::new(), "\u{1}".to_owned())
    } else {
        let p = b.remove(0);
        let ate = format!("{p}{}", char::MAX);
        (p, ate)
    };
    let mut l: Vec<Tutor> = sqlx::query_as(LISTA)
        .bind(s.clinica.id)
        .bind(de)
        .bind(ate)
        .bind(b)
        .bind(q.cursor)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    let tem_mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let cursor = l.last().map(|t| t.id).filter(|_| tem_mais);
    Ok(Json(json!({ "itens": l, "cursor": cursor })))
}

pub async fn ve(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Tutor>> {
    let mut tx = entra(&app, &s, VerFichaPaciente, "veterinaria").await?;
    let t = le(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(t))
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    nome: String,
    cpf: Option<String>,
    telefone: Option<String>,
    email: Option<String>,
    endereco: Option<String>,
}

fn nome(t: &str) -> Resposta<String> {
    texto(&t.split_whitespace().collect::<Vec<_>>().join(" "), "o nome do tutor", 2, 160)
}
fn cpf(t: Option<&str>) -> Resposta<Option<String>> {
    let c = t.map(so_letras).filter(|c| !c.is_empty());
    if c.as_deref().is_some_and(|c| !cpf_certo(c)) {
        return Err(Erro::invalido("cpf_invalido", "Este CPF não existe. Confira os números."));
    }
    Ok(c)
}
fn telefone(t: Option<&str>) -> Resposta<Option<String>> {
    let t = talvez(t, "o telefone", 1, 30)?;
    if t.as_ref().is_some_and(|t| !telefone_certo(t)) {
        return Err(Erro::invalido("telefone_invalido", format!("Telefone: {TELEFONE_PEDE}")));
    }
    Ok(t.map(telefone_guardado))
}
fn email(t: Option<&str>) -> Resposta<Option<String>> {
    let t = talvez(t, "o e-mail", 1, 160)?.map(|t| t.to_lowercase());
    let certo = |t: &str| {
        !t.contains(' ') && t.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.'))
    };
    if t.as_deref().is_some_and(|t| !certo(t)) {
        return Err(Erro::invalido("email_invalido", "Confira o e-mail."));
    }
    Ok(t)
}

pub fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some("tutor_cpf") => Erro::conflito(
            "cpf_repetido",
            "Já existe um tutor com este CPF. Procure por ele e use o mesmo cadastro.",
        ),
        _ => e,
    }
}

/// Grava o tutor novo. O mesmo id de novo não faz outro. Devolve se nasceu agora.
///
/// # Errors
/// `cpf_repetido` e os erros de cada campo.
pub async fn grava(tx: &mut Tx, s: &Sessao, id: Uuid, n: &Novo) -> Resposta<bool> {
    let r = sqlx::query(
        "insert into tutores (clinica_id, id, nome, cpf, telefone, email, endereco) values ($1, $2, $3, $4, $5, $6, $7) \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(nome(&n.nome)?)
    .bind(cpf(n.cpf.as_deref())?)
    .bind(telefone(n.telefone.as_deref())?)
    .bind(email(n.email.as_deref())?)
    .bind(talvez(n.endereco.as_deref(), "o endereço", 2, 300)?)
    .execute(&mut **tx)
    .await
    .map_err(traduz)?;
    Ok(r.rows_affected() == 1)
}

impl Novo {
    pub fn id(&self) -> Uuid {
        self.id.unwrap_or_else(novo_id)
    }
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Tutor>)> {
    let mut tx = entra(&app, &s, EditarPaciente, "veterinaria").await?;
    let id = n.id();
    if grava(&mut tx, &s, id, &n).await? {
        auditoria::registra(&mut tx, &s, "criou_tutor", "tutor", Some(id), None).await?;
    }
    let t = le(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(t)))
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    nome: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    cpf: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    telefone: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    email: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    endereco: Option<Option<String>>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Tutor>> {
    let mut tx = entra(&app, &s, EditarPaciente, "veterinaria").await?;
    let nome = m.nome.as_deref().map(nome).transpose()?;
    // O telefone antigo, que ninguém mexeu, não trava o resto da ficha.
    let antes: Option<String> = sqlx::query_scalar("select telefone from tutores where id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .flatten();
    let pedido = m.telefone.as_ref().and_then(Option::as_deref).map(str::trim);
    let fone = if pedido == antes.as_deref() { antes.clone() } else { telefone(pedido)? };
    let mudou = sqlx::query(
        "update tutores set nome = coalesce($4, nome), cpf = case when $5 then $6 else cpf end, \
             telefone = case when $7 then $8 else telefone end, email = case when $9 then $10 else email end, \
             endereco = case when $11 then $12 else endereco end, versao = versao + 1 \
         where clinica_id = $1 and id = $2 and versao = $3",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(m.versao)
    .bind(nome)
    .bind(m.cpf.is_some())
    .bind(cpf(m.cpf.flatten().as_deref())?)
    .bind(m.telefone.is_some())
    .bind(fone)
    .bind(m.email.is_some())
    .bind(email(m.email.flatten().as_deref())?)
    .bind(m.endereco.is_some())
    .bind(talvez(m.endereco.flatten().as_deref(), "o endereço", 2, 300)?)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    let t = le(&mut tx, &s, id).await?;
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    auditoria::registra(&mut tx, &s, "mudou_tutor", "tutor", Some(id), None).await?;
    eventos::publica(&mut tx, s.clinica.id, "tutor", id, t.versao).await?;
    tx.commit().await?;
    Ok(Json(t))
}
