//! Papéis da casa que vencem: alvará, licença, laudo, treinamento. O papel fica com a clínica; aqui, a data e onde está.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    roteiros::{FUNCIONAMENTO, PRAGAS, RESIDUOS},
    tipos::{Dia, achou, exige_texto, papeis as guarda, registra, repetido, texto, traduz, troca, veio},
};

const TIPOS: [&str; 13] = [
    "alvara",
    "licenca",
    "conselho",
    "cnes",
    "seguro",
    "certificado",
    "contrato",
    "manutencao",
    "pragas",
    "agua",
    "residuos",
    "treinamento",
    "outro",
];

/// Os de quem atende sem sala de procedimento.
const DE_TODOS: [&str; 8] =
    ["conselho", "cnes", "alvara", "licenca", "seguro", "certificado", "contrato", "outro"];

/// `$1` é o fuso.
macro_rules! papeis {
    ($filtro:literal) => {
        concat!(
            "select jsonb_build_object('id', p.id, 'nome', p.nome, 'tipo', p.tipo, 'numero', p.numero, 'onde', p.onde, \
                 'vence_em', p.vence_em, 'faltam', p.vence_em - d.hoje, 'aviso', case when not p.ativo then null \
                     when p.vence_em < d.hoje then 'vencido' when p.vence_em <= d.hoje + 7 then '7' \
                     when p.vence_em <= d.hoje + 30 then '30' when p.vence_em <= d.hoje + 60 then '60' end, \
                 'ativo', p.ativo, 'versao', p.versao) \
             from vig_papeis p cross join (select (now() at time zone $1)::date as hoje) d ",
            $filtro
        )
    };
}
pub(crate) use papeis;

async fn um(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Value> {
    let p = sqlx::query_scalar(papeis!("where p.id = $2"))
        .bind(&s.clinica.fuso)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;
    achou(p)
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    guarda(&app, &s).await?;
    let inteira = app.modulo_ligado(&s, "vigilancia").await?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Value> =
        sqlx::query_scalar(papeis!("order by p.ativo desc, p.vence_em, sem_acento(p.nome), p.id limit 500"))
            .bind(&s.clinica.fuso)
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    // Prazo só onde a norma dá um. Os outros variam com a cidade, e quem sabe é a clínica.
    // Quem tem só os papéis não recebe conselho de caixa d'água nem de praga.
    if !inteira {
        return Ok(Json(json!({ "itens": itens, "ajuda": [], "tipos": DE_TODOS })));
    }
    let ajuda = json!([
        { "tipo": "licenca", "texto": "Fica à vista do público.", "norma": FUNCIONAMENTO, "onde": "Art. 10" },
        { "tipo": "agua", "texto": "A caixa d'água é limpa a cada seis meses, com registro.", "norma": FUNCIONAMENTO, "onde": "Art. 39", "meses": 6 },
        { "tipo": "pragas", "texto": "Guarde o comprovante que a empresa entrega.", "norma": PRAGAS, "onde": "Art. 19" },
        { "tipo": "residuos", "texto": "O prazo da revisão é o que o responsável pelo plano definiu.", "norma": RESIDUOS, "onde": "Art. 7" },
        { "tipo": "treinamento", "texto": "Registre data, horário, carga, conteúdo e instrutor.", "norma": FUNCIONAMENTO, "onde": "Art. 32" },
        { "tipo": "contrato", "texto": "Todo serviço terceirizado tem contrato.", "norma": FUNCIONAMENTO, "onde": "Art. 11" },
    ]);
    Ok(Json(json!({ "itens": itens, "ajuda": ajuda, "tipos": TIPOS })))
}

fn tipo(t: String) -> Resposta<String> {
    if TIPOS.contains(&t.as_str()) {
        Ok(t)
    } else {
        Err(Erro::invalido("tipo_desconhecido", "Escolha o tipo do papel."))
    }
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    nome: String,
    tipo: String,
    numero: Option<String>,
    onde: Option<String>,
    vence_em: Dia,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    guarda(&app, &s).await?;
    let nome = exige_texto(c.nome, 2, 120, "Nome")?;
    let (numero, onde) = (texto(c.numero, 60, "Número")?, texto(c.onde, 200, "Onde está")?);
    let tipo = tipo(c.tipo)?;
    let id = c.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let novo = sqlx::query(
        "insert into vig_papeis (clinica_id, id, nome, tipo, numero, onde, vence_em) values ($1, $2, $3, $4, $5, $6, $7) \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&nome)
    .bind(tipo)
    .bind(numero)
    .bind(onde)
    .bind(c.vence_em)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if novo == 1 {
        let d = json!({ "nome": nome, "vence_em": c.vence_em });
        registra(&mut tx, &s, "papel_da_casa", "guardou", id, 1, d).await?;
    }
    let p = um(&mut tx, &s, id).await?;
    if novo == 0 && p["nome"] != json!(nome) {
        return Err(repetido());
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(p)))
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    nome: Option<String>,
    tipo: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    numero: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    onde: Option<Option<String>>,
    /// Renovou: a data nova. A de antes fica no histórico.
    vence_em: Option<Dia>,
    ativo: Option<bool>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    guarda(&app, &s).await?;
    let nome = c.nome.map(|n| exige_texto(n, 2, 120, "Nome")).transpose()?;
    let tipo = c.tipo.map(tipo).transpose()?;
    let (muda_numero, numero) = troca(c.numero, 60, "Número")?;
    let (muda_onde, onde) = troca(c.onde, 200, "Onde está")?;
    let mut tx = app.tx(&s).await?;
    let antes = um(&mut tx, &s, id).await?;
    let versao: Option<i32> = sqlx::query_scalar(
        "update vig_papeis set nome = coalesce($3, nome), tipo = coalesce($4, tipo), \
             numero = case when $5 then $6 else numero end, onde = case when $7 then $8 else onde end, \
             vence_em = coalesce($9, vence_em), ativo = coalesce($10, ativo), versao = versao + 1 \
         where id = $1 and versao = $2 returning versao",
    )
    .bind(id)
    .bind(c.versao)
    .bind(nome)
    .bind(tipo)
    .bind(muda_numero)
    .bind(numero)
    .bind(muda_onde)
    .bind(onde)
    .bind(c.vence_em)
    .bind(c.ativo)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let versao = versao.ok_or(Erro::VersaoAntiga)?;
    let p = um(&mut tx, &s, id).await?;
    let d = json!({ "nome": p["nome"], "de": antes["vence_em"], "para": p["vence_em"] });
    registra(&mut tx, &s, "papel_da_casa", "mudou", id, versao, d).await?;
    tx.commit().await?;
    Ok(Json(p))
}
