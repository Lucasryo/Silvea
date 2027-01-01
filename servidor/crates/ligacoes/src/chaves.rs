//! Chaves de acesso. A chave aparece uma vez, para quem criou. O banco guarda o resumo, e chave não muda: quem precisa
//! de outro alcance faz outra e corta esta.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::{Quem, novo_token, resume},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    comum::{Hora, anota, entra, exige},
    ia::pedidos::larga,
};

pub const PREFIXO: &str = "slc_";

/// O que uma chave pode. A ordem é a da tela.
pub const ALCANCES: &[(&str, &str)] = &[
    ("agenda.ler", "Ver os horários marcados e os livres."),
    ("agenda.marcar", "Marcar, confirmar e desmarcar."),
    ("pacientes.ler", "Ver o cadastro: nome, telefone, documento e convênio. Nunca o prontuário."),
    ("pacientes.gravar", "Criar e corrigir cadastro."),
    ("contatos.gravar", "Pôr gente nova na lista de interessados."),
    ("dinheiro.ler", "Ver o que foi recebido e devolvido."),
    ("opinioes.ler", "Ver as notas, sem o texto que o paciente escreveu."),
];

#[derive(Serialize, FromRow)]
pub struct Item {
    id: Uuid,
    nome: String,
    comeco: String,
    alcance: Vec<String>,
    /// Quem responde por ela. Saiu da clínica, a chave não entra mais.
    quem: String,
    quem_ativo: bool,
    criada_em: Hora,
    expira_em: Hora,
    usada_em: Option<Hora>,
    usos_hoje: i32,
    cortada_em: Option<Hora>,
    versao: i32,
    /// Só chave de IA tem.
    #[serde(skip_serializing_if = "Option::is_none")]
    modo: Option<String>,
    /// Quem entrou por consentimento. A tela recebe só a casa dele, em `de`.
    #[serde(skip)]
    cliente: Option<String>,
}

macro_rules! item {
    ($depois:literal) => {
        concat!(
            "select k.id, k.nome, k.comeco, k.alcance, u.nome as quem, u.ativo as quem_ativo, k.criada_em, k.expira_em, k.usada_em, \
                    case when k.usos_dia = (now() at time zone $1)::date then k.usos_hoje else 0 end as usos_hoje, \
                    k.cortada_em, k.versao, k.modo, k.cliente \
             from ligacoes_chaves k join usuarios u on u.clinica_id = k.clinica_id and u.id = coalesce(k.responsavel, k.criada_por) ",
            $depois
        )
    };
}

/// As que valem e as que saíram há pouco. Passou de cem, sobra chave velha demais para uma tela.
pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Item> = sqlx::query_as(item!(
        "where k.modo is null order by (k.cortada_em is not null or k.expira_em < now()), k.id desc limit 100"
    ))
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let alcances: Vec<Value> =
        ALCANCES.iter().map(|(id, texto)| json!({ "id": id, "texto": texto })).collect();
    Ok(Json(json!({ "itens": itens, "alcances": alcances })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nova {
    id: Option<Uuid>,
    nome: String,
    alcance: Vec<String>,
    dias: i32,
    pin: String,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(mut n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    entra(&app, &s).await?;
    let nome = exige(&n.nome, 2, 60, "Nome")?;
    n.alcance.sort_unstable();
    n.alcance.dedup();
    if n.alcance.is_empty() || !n.alcance.iter().all(|a| ALCANCES.iter().any(|x| x.0 == a)) {
        return Err(Erro::invalido("alcance_invalido", "Escolha o que a chave pode fazer."));
    }
    if !(1..=730).contains(&n.dias) {
        return Err(Erro::invalido("dias_invalidos", "A chave vale de 1 dia a 2 anos."));
    }
    app.exige_pin(&s, &n.pin).await?;
    let id = n.id.unwrap_or_else(novo_id);
    let chave = format!("{PREFIXO}{}", novo_token()?.0);
    let mut tx = app.tx(&s).await?;
    let pronta = Pronta {
        id,
        nome: &nome,
        resumo: &resume(&chave),
        comeco: &chave[..PREFIXO.len() + 4],
        modo: None,
        cliente: None,
    };
    let nova = grava(&mut tx, &s, pronta, &n.alcance, n.dias).await?;
    if nova {
        anota(
            &mut tx,
            &s,
            "criou",
            "chave",
            Some(id),
            json!({ "nome": nome, "alcance": n.alcance, "dias": n.dias }),
        )
        .await?;
    }
    let item = le(&mut tx, &s.clinica.fuso, id).await?;
    tx.commit().await?;
    let mut v = valor(&item)?;
    // O mesmo pedido repetido não ganha a chave de novo: ela já foi mostrada, e o banco não a tem.
    v["chave"] = if nova { chave.into() } else { Value::Null };
    Ok((StatusCode::CREATED, Json(v)))
}

pub struct Pronta<'a> {
    pub id: Uuid,
    pub nome: &'a str,
    pub resumo: &'a [u8; 32],
    /// O que a tela mostra para reconhecer qual é.
    pub comeco: &'a str,
    pub modo: Option<&'a str>,
    pub cliente: Option<&'a str>,
}

/// `false` quando o id já existe.
pub async fn grava(tx: &mut Tx, s: &Sessao, c: Pronta<'_>, alcance: &[String], dias: i32) -> Resposta<bool> {
    let n = sqlx::query(
        "insert into ligacoes_chaves (clinica_id, id, nome, resumo, comeco, alcance, criada_por, expira_em, modo, cliente) \
         values ($1, $2, $3, $4, $5, $6, $7, now() + make_interval(days => $8), $9, $10) on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(c.id)
    .bind(c.nome)
    .bind(c.resumo.as_slice())
    .bind(c.comeco)
    .bind(alcance)
    .bind(s.usuario)
    .bind(dias)
    .bind(c.modo)
    .bind(c.cliente)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    Ok(n > 0)
}

fn valor(i: &Item) -> Resposta<Value> {
    serde_json::to_value(i).map_err(|e| Erro::Interno(e.to_string()))
}

/// As das IAs, com a casa de quem entrou por consentimento.
pub async fn de_ia(tx: &mut Tx, fuso: &str) -> Resposta<Vec<(Uuid, Option<String>, Value)>> {
    let l: Vec<Item> = sqlx::query_as(item!(
        "where k.modo is not null order by (k.cortada_em is not null or k.expira_em < now()), k.id desc limit 100"
    ))
    .bind(fuso)
    .fetch_all(&mut **tx)
    .await?;
    l.into_iter()
        .map(|i| {
            let casa = i.cliente.as_deref().and_then(|c| c.split('/').nth(2)).map(str::to_owned);
            Ok((i.id, casa, valor(&i)?))
        })
        .collect()
}

pub async fn uma(tx: &mut Tx, fuso: &str, id: Uuid) -> Resposta<Value> {
    valor(&le(tx, fuso, id).await?)
}

async fn le(tx: &mut Tx, fuso: &str, id: Uuid) -> Resposta<Item> {
    sqlx::query_as(item!("where k.id = $2"))
        .bind(fuso)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Corte {
    motivo: String,
}

/// Vale no pedido seguinte: nada guarda a chave na memória.
pub async fn corta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Corte>,
) -> Resposta<Json<Item>> {
    entra(&app, &s).await?;
    let motivo = exige(&c.motivo, 3, 300, "Motivo")?;
    let mut tx = app.tx(&s).await?;
    let cortou: Option<String> = sqlx::query_scalar(
        "update ligacoes_chaves set cortada_em = now(), cortada_por = $2, cortada_motivo = $3, versao = versao + 1 \
         where id = $1 and cortada_em is null returning nome",
    )
    .bind(id)
    .bind(s.usuario)
    .bind(&motivo)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(nome) = cortou {
        anota(&mut tx, &s, "cortou", "chave", Some(id), json!({ "nome": nome, "motivo": motivo })).await?;
        larga(&mut tx, id).await?;
    }
    let item = le(&mut tx, &s.clinica.fuso, id).await?;
    tx.commit().await?;
    Ok(Json(item))
}
