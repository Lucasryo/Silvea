//! Roteiros. Os da norma são fixos e citam o artigo; a clínica escreve os dela. A resposta guarda o roteiro como
//! estava no dia: mudar a pergunta depois não muda o que foi respondido.

use std::collections::HashMap;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Resposta, Sessao, areas,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    roteiros::{ROTEIROS, Roteiro},
    tipos::{Lista, achou, configura, exige_texto, pessoa, registra, repetido, rotina, texto, traduz, veio},
};

const PAGINA: i64 = 30;

/// `q` é quem respondeu.
macro_rules! respostas {
    ($filtro:literal) => {
        concat!(
            "select jsonb_build_object('id', r.id, 'lista', r.lista, 'nome', r.nome, 'quando', r.quando, 'por', ",
            pessoa!("q"),
            ", 'sim', r.sim, 'nao', r.nao, 'por_cento', round(100.0 * r.sim / nullif(r.sim + r.nao, 0))::int, \
                 'itens', (select jsonb_agg(i || jsonb_build_object('ocorrencia_id', o.id) order by n) \
                     from jsonb_array_elements(r.itens) with ordinality x(i, n) \
                     left join vig_ocorrencias o on o.resposta_id = r.id and o.item = i ->> 'id')) \
             from vig_respostas r join usuarios q on q.id = r.por ",
            $filtro
        )
    };
}

async fn da_clinica(tx: &mut Tx, id: Uuid) -> Resposta<Option<Value>> {
    let l = sqlx::query_scalar(
        "select jsonb_build_object('id', id, 'nome', nome, 'da_casa', true, 'vale', null, 'norma', null, 'cada_dias', cada_dias, \
             'itens', itens, 'ativo', ativo, 'versao', versao) from vig_listas where id = $1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(l)
}

fn da_norma(r: &Roteiro, areas: &[String]) -> Value {
    let itens: Vec<_> =
        r.itens.iter().map(|i| json!({ "id": i.id, "texto": i.texto, "onde": i.onde })).collect();
    json!({ "id": r.id, "nome": r.nome, "da_casa": false, "vale": r.vale_para(areas), "norma": r.norma, "cada_dias": null,
            "itens": itens, "ativo": true, "versao": 0 })
}

/// O roteiro, venha da norma ou da clínica.
async fn acha(app: &App, s: &Sessao, tx: &mut Tx, id: &str) -> Resposta<Value> {
    if let Some(r) = ROTEIROS.iter().find(|r| r.id == id) {
        if let Some(m) = r.modulo {
            app.exige_modulo(s, m).await?;
        }
        let casa = areas::da_casa(tx).await?;
        return if r.serve(&casa) { Ok(da_norma(r, &casa)) } else { Err(Erro::NaoEncontrado) };
    }
    let id = id.parse().map_err(|_| Erro::NaoEncontrado)?;
    achou(da_clinica(tx, id).await?)
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    rotina(&app, &s).await?;
    let esteriliza = app.modulo_ligado(&s, "esterilizacao").await?;
    let mut tx = app.tx(&s).await?;
    let mut itens: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('id', id, 'nome', nome, 'da_casa', true, 'vale', null, 'norma', null, 'cada_dias', cada_dias, \
             'itens', itens, 'ativo', ativo, 'versao', versao) from vig_listas order by ativo desc, sem_acento(nome), id limit 200",
    )
    .fetch_all(&mut *tx)
    .await?;
    let casa = areas::da_casa(&mut tx).await?;
    itens.extend(
        ROTEIROS
            .iter()
            .filter(|r| r.serve(&casa) && r.modulo.is_none_or(|m| m == "esterilizacao" && esteriliza))
            .map(|r| da_norma(r, &casa)),
    );
    let ultimas: Vec<Value> = sqlx::query_scalar(concat!(
        "select distinct on (r.lista) jsonb_build_object('id', r.id, 'lista', r.lista, 'quando', r.quando, \
             'por', ",
        pessoa!("q"),
        ", 'sim', r.sim, 'nao', r.nao, 'por_cento', round(100.0 * r.sim / nullif(r.sim + r.nao, 0))::int) \
         from vig_respostas r join usuarios q on q.id = r.por order by r.lista, r.quando desc, r.id desc"
    ))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    for l in &mut itens {
        let u = ultimas.iter().find(|u| u["lista"] == l["id"]).cloned();
        l["ultima"] = u.unwrap_or(Value::Null);
    }
    Ok(Json(json!({ "itens": itens })))
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Item {
    /// Quem já existia vem com o id, e continua o mesmo quando o texto muda.
    id: Option<String>,
    texto: String,
}

fn itens(l: Vec<Item>) -> Resposta<Value> {
    if l.is_empty() || l.len() > 60 {
        return Err(Erro::invalido("itens_demais", "O roteiro tem de 1 a 60 itens."));
    }
    let mut vistos = std::collections::HashSet::new();
    let mut sai = vec![];
    for i in l {
        let texto = exige_texto(i.texto, 3, 300, "Item")?;
        let id =
            i.id.filter(|x| (1..=40).contains(&x.len()) && vistos.insert(x.clone()))
                .unwrap_or_else(|| novo_id().to_string());
        sai.push(json!({ "id": id, "texto": texto }));
    }
    Ok(Value::Array(sai))
}

fn prazo(d: Option<i16>) -> Resposta<Option<i16>> {
    if d.is_some_and(|d| !(1..=730).contains(&d)) {
        return Err(Erro::invalido("prazo_impossivel", "Use de 1 a 730 dias."));
    }
    Ok(d)
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    nome: String,
    itens: Vec<Item>,
    cada_dias: Option<i16>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    configura(&app, &s).await?;
    let nome = exige_texto(c.nome, 2, 80, "Nome")?;
    let (itens, cada) = (itens(c.itens)?, prazo(c.cada_dias)?);
    let id = c.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let nova = sqlx::query(
        "insert into vig_listas (clinica_id, id, nome, itens, cada_dias) values ($1, $2, $3, $4, $5) \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&nome)
    .bind(itens)
    .bind(cada)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if nova == 1 {
        registra(&mut tx, &s, "roteiro", "criou", id, 1, json!({ "nome": nome })).await?;
    }
    let l = achou(da_clinica(&mut tx, id).await?)?;
    if nova == 0 && l["nome"] != json!(nome) {
        return Err(repetido());
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(l)))
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    nome: Option<String>,
    itens: Option<Vec<Item>>,
    #[serde(default, deserialize_with = "veio")]
    cada_dias: Option<Option<i16>>,
    ativo: Option<bool>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    configura(&app, &s).await?;
    let nome = c.nome.map(|n| exige_texto(n, 2, 80, "Nome")).transpose()?;
    let itens = c.itens.map(itens).transpose()?;
    let cada = prazo(c.cada_dias.flatten())?;
    let mut tx = app.tx(&s).await?;
    let versao: Option<i32> = sqlx::query_scalar(
        "update vig_listas set nome = coalesce($3, nome), itens = coalesce($4, itens), \
             cada_dias = case when $5 then $6 else cada_dias end, ativo = coalesce($7, ativo), versao = versao + 1 \
         where id = $1 and versao = $2 returning versao",
    )
    .bind(id)
    .bind(c.versao)
    .bind(nome)
    .bind(itens)
    .bind(c.cada_dias.is_some())
    .bind(cada)
    .bind(c.ativo)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let l = achou(da_clinica(&mut tx, id).await?)?;
    let versao = versao.ok_or(Erro::VersaoAntiga)?;
    registra(&mut tx, &s, "roteiro", "mudou", id, versao, json!({ "nome": l["nome"] })).await?;
    tx.commit().await?;
    Ok(Json(l))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Sinal {
    Sim,
    Nao,
    NaoSeAplica,
}

#[derive(Deserialize)]
pub struct Responder {
    id: Option<Uuid>,
    respostas: HashMap<String, Sinal>,
    #[serde(default)]
    notas: HashMap<String, String>,
}

/// O roteiro respondido inteiro, com a conta. O que não se aplica fica escrito e sai dela.
fn responde(
    roteiro: &Value,
    respostas: &HashMap<String, Sinal>,
    notas: &mut HashMap<String, String>,
) -> Resposta<(Value, i16, i16)> {
    let (mut sim, mut nao, mut sai) = (0, 0, vec![]);
    for i in roteiro["itens"].as_array().into_iter().flatten() {
        let id = i["id"].as_str().unwrap_or_default();
        let r = *respostas
            .get(id)
            .ok_or_else(|| Erro::invalido("falta_item", "Responda todos os itens antes de guardar."))?;
        match r {
            Sinal::Sim => sim += 1,
            Sinal::Nao => nao += 1,
            Sinal::NaoSeAplica => {}
        }
        let nota = texto(notas.remove(id), 300, "Observação")?;
        sai.push(json!({ "id": id, "texto": i["texto"], "onde": i["onde"], "resposta": r, "nota": nota }));
    }
    Ok((Value::Array(sai), sim, nao))
}

async fn uma(tx: &mut Tx, id: Uuid) -> Resposta<Option<Value>> {
    Ok(sqlx::query_scalar(respostas!("where r.id = $1")).bind(id).fetch_optional(&mut **tx).await?)
}

pub async fn guarda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(lista): Caminho<String>,
    Corpo(mut c): Corpo<Responder>,
) -> Resposta<(StatusCode, Json<Value>)> {
    rotina(&app, &s).await?;
    let id = c.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let roteiro = acha(&app, &s, &mut tx, &lista).await?;
    if roteiro["ativo"] == false {
        return Err(Erro::conflito("roteiro_parado", "Este roteiro está fora de uso."));
    }
    let (itens, sim, nao) = responde(&roteiro, &c.respostas, &mut c.notas)?;
    let nova = sqlx::query(
        "insert into vig_respostas (clinica_id, id, lista, nome, por, itens, sim, nao) values ($1, $2, $3, $4, $5, $6, $7, $8) \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&lista)
    .bind(roteiro["nome"].as_str())
    .bind(s.usuario)
    .bind(itens)
    .bind(sim)
    .bind(nao)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if nova == 1 {
        let d = json!({ "sim": sim, "nao": nao });
        registra(&mut tx, &s, "roteiro_respondido", "respondeu", id, 1, d).await?;
    }
    let r = achou(uma(&mut tx, id).await?)?;
    if nova == 0 && r["lista"] != json!(lista) {
        return Err(repetido());
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(r)))
}

#[derive(Deserialize)]
pub struct Quais {
    lista: Option<String>,
    cursor: Option<Uuid>,
}

pub async fn respostas(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Quais>,
) -> Resposta<Json<Lista>> {
    rotina(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_scalar(respostas!(
        "where ($1::text is null or r.lista = $1) and ($2::uuid is null or (r.quando, r.id) < \
             (select x.quando, x.id from vig_respostas x where x.id = $2)) order by r.quando desc, r.id desc limit $3"
    ))
    .bind(q.lista)
    .bind(q.cursor)
    .bind(PAGINA + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(itens, usize::try_from(PAGINA).unwrap_or(30))))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    #[test]
    fn o_que_nao_se_aplica_sai_da_conta_e_faltar_item_nao_passa() {
        let roteiro = json!({ "itens": [{ "id": "a", "texto": "A?" }, { "id": "b", "texto": "B?" }, { "id": "c", "texto": "C?" }] });
        let mut r = HashMap::from([("a".to_owned(), Sinal::Sim), ("b".to_owned(), Sinal::NaoSeAplica)]);
        assert!(responde(&roteiro, &r, &mut HashMap::new()).is_err());
        r.insert("c".into(), Sinal::Nao);
        let mut notas = HashMap::from([("c".to_owned(), "  falta comprar ".to_owned())]);
        let (itens, sim, nao) = responde(&roteiro, &r, &mut notas).unwrap();
        assert_eq!((sim, nao), (1, 1));
        assert_eq!(itens[2]["nota"], "falta comprar");
        assert_eq!(itens[1]["resposta"], "nao_se_aplica");
    }

    #[test]
    fn item_com_id_repetido_ganha_outro() {
        let i = |id: Option<&str>| Item { id: id.map(Into::into), texto: "Texto".into() };
        let v = itens(vec![i(Some("x")), i(Some("x")), i(None)]).unwrap();
        assert_eq!(v[0]["id"], "x");
        assert_ne!(v[1]["id"], "x");
    }
}
