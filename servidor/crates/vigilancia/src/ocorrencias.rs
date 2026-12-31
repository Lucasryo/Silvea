//! O que saiu do esperado. Fecha com ação, responsável e a conferência de que resolveu, e o banco cobra os três.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    aparelhos::leitura,
    tipos::{Dia, Lista, achou, exige_texto, pessoa, registra, repetido, rotina, traduz, troca, veio},
};

const PAGINA: i64 = 40;

/// `$1` é o fuso. O que muda é o filtro.
macro_rules! ocorrencias {
    ($filtro:literal) => {
        concat!(
            "select jsonb_build_object('id', o.id, 'o_que', o.o_que, 'origem', o.origem, 'aparelho_id', o.aparelho_id, \
                 'aparelho', a.nome, 'resposta_id', o.resposta_id, 'item', o.item, 'ciclo_id', o.ciclo_id, 'lote', c.numero, \
                 'aberta_em', o.aberta_em, 'por', ",
            pessoa!("p"),
            ", 'acao', o.acao, 'responsavel', ",
            pessoa!("r"),
            ", 'prazo', o.prazo, 'atrasada', o.conferida_em is null and coalesce(o.prazo < (now() at time zone $1)::date, false), \
                 'conferida', case when o.conferida_em is not null then jsonb_build_object('por', ",
            pessoa!("f"),
            ", 'quando', o.conferida_em, 'como_ficou', o.como_ficou) end, \
                 'situacao', case when o.conferida_em is not null then 'fechada' \
                     when o.acao is not null and o.responsavel_id is not null then 'andando' else 'aberta' end, \
                 'leituras', (select coalesce(jsonb_agg(",
            leitura!(),
            " order by l.quando desc), '[]') from vig_leituras l join usuarios lu on lu.id = l.por \
                     where l.id in (select x.id from vig_leituras x where x.ocorrencia_id = o.id \
                         union all select k.id from vig_leituras x join vig_leituras k on k.corrige = x.id where x.ocorrencia_id = o.id)), \
                 'ultima', case when o.origem = 'leitura' then (select ",
            leitura!(),
            " from vig_leituras l join usuarios lu on lu.id = l.por where l.aparelho_id = o.aparelho_id \
                     and l.quando <= case when o.conferida_em is null then now() else o.conferida_em end \
                     and not exists (select from vig_leituras c where c.corrige = l.id) order by l.quando desc, l.id desc limit 1) end, \
                 'corrigida', (select jsonb_build_object('atual', trim_scale(c.atual), 'motivo', c.motivo) \
                     from vig_leituras l join vig_leituras c on c.corrige = l.id where l.ocorrencia_id = o.id and not c.fora \
                     and not exists (select from vig_leituras x where x.ocorrencia_id = o.id and x.id <> l.id) limit 1), \
                 'versao', o.versao) \
             from vig_ocorrencias o join usuarios p on p.id = o.por left join usuarios r on r.id = o.responsavel_id \
             left join usuarios f on f.id = o.conferida_por left join vig_aparelhos a on a.id = o.aparelho_id \
             left join vig_ciclos c on c.id = o.ciclo_id ",
            $filtro
        )
    };
}

pub async fn uma(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Value> {
    let o = sqlx::query_scalar(ocorrencias!("where o.id = $2"))
        .bind(&s.clinica.fuso)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;
    achou(o)
}

#[derive(Deserialize)]
pub struct Quais {
    #[serde(default)]
    situacao: Situacao,
    cursor: Option<Uuid>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Situacao {
    #[default]
    Abertas,
    Fechadas,
}

/// Abertas vêm todas, da que tem prazo mais perto. Fechadas, de página em página.
pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Quais>) -> Resposta<Json<Value>> {
    rotina(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let l = match q.situacao {
        Situacao::Abertas => Lista::inteira(
            sqlx::query_scalar(ocorrencias!(
                "where o.conferida_em is null order by o.prazo nulls first, o.aberta_em desc, o.id desc limit 300"
            ))
            .bind(&s.clinica.fuso)
            .fetch_all(&mut *tx)
            .await?,
        ),
        Situacao::Fechadas => Lista::corta(
            sqlx::query_scalar(ocorrencias!(
                "where o.conferida_em is not null and ($2::uuid is null or (o.aberta_em, o.id) < \
                     (select x.aberta_em, x.id from vig_ocorrencias x where x.id = $2)) \
                 order by o.aberta_em desc, o.id desc limit $3"
            ))
            .bind(&s.clinica.fuso)
            .bind(q.cursor)
            .bind(PAGINA + 1)
            .fetch_all(&mut *tx)
            .await?,
            usize::try_from(PAGINA).unwrap_or(40),
        ),
    };
    // Quem pode ficar responsável: a lista de usuários é da gerência, e aqui basta o nome.
    let equipe: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('id', id, 'nome', nome) from usuarios where ativo order by sem_acento(nome), id limit 300",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l.itens, "cursor": l.cursor, "equipe": equipe })))
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    /// Pode faltar quando vem de um item de roteiro: o texto é o da pergunta.
    o_que: Option<String>,
    aparelho_id: Option<Uuid>,
    resposta_id: Option<Uuid>,
    item: Option<String>,
    acao: Option<String>,
    responsavel_id: Option<Uuid>,
    prazo: Option<Dia>,
}

/// O item respondido com não, com a nota de quem respondeu. Um toque só, e nada para escrever.
async fn do_item(tx: &mut Tx, resposta: Uuid, item: &str) -> Resposta<String> {
    let i: Value = sqlx::query_scalar(
        "select i from vig_respostas r, jsonb_array_elements(r.itens) i where r.id = $1 and i ->> 'id' = $2",
    )
    .bind(resposta)
    .bind(item)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if i["resposta"] != "nao" {
        return Err(Erro::conflito("item_em_ordem", "Só vira ocorrência o item respondido com não."));
    }
    let (texto, nota) = (i["texto"].as_str().unwrap_or_default(), i["nota"].as_str().unwrap_or_default());
    let frase = format!("Não está em ordem: {texto} {nota}");
    Ok(frase.trim_end().chars().take(500).collect())
}

/// "Ok" não conta o que foi feito, e o banco também recusa.
fn feito(acao: String) -> Resposta<String> {
    exige_texto(acao, 3, 1000, "O que foi feito")
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    rotina(&app, &s).await?;
    let acao = c.acao.filter(|a| !a.trim().is_empty()).map(feito).transpose()?;
    let id = c.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let (o_que, origem) = match (c.resposta_id, &c.item) {
        (Some(r), Some(i)) => (do_item(&mut tx, r, i).await?, "lista"),
        (None, None) => (exige_texto(c.o_que.unwrap_or_default(), 3, 500, "O que aconteceu")?, "pessoa"),
        _ => return Err(Erro::invalido("falta_item", "Diga a resposta e o item dela.")),
    };
    let nova = sqlx::query(
        "insert into vig_ocorrencias (clinica_id, id, o_que, origem, aparelho_id, resposta_id, item, por, acao, responsavel_id, prazo) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&o_que)
    .bind(origem)
    .bind(c.aparelho_id)
    .bind(c.resposta_id)
    .bind(c.item)
    .bind(s.usuario)
    .bind(acao)
    .bind(c.responsavel_id)
    .bind(c.prazo)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if nova == 1 {
        registra(&mut tx, &s, "ocorrencia", "abriu", id, 1, json!({ "origem": origem })).await?;
    }
    let o = uma(&mut tx, &s, id).await?;
    if nova == 0 && o["o_que"] != json!(o_que) {
        return Err(repetido());
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(o)))
}

fn ja_fechada() -> Erro {
    Erro::conflito(
        "ja_fechada",
        "Esta ocorrência já foi conferida e fechada. Se voltou a acontecer, abra outra.",
    )
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    #[serde(default, deserialize_with = "veio")]
    acao: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    responsavel_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "veio")]
    prazo: Option<Option<Dia>>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    rotina(&app, &s).await?;
    let (muda_acao, acao) = troca(c.acao, 1000, "O que foi feito")?;
    let acao = acao.map(feito).transpose()?;
    let mut tx = app.tx(&s).await?;
    let antes = uma(&mut tx, &s, id).await?;
    if !antes["conferida"].is_null() {
        return Err(ja_fechada());
    }
    let versao: Option<i32> = sqlx::query_scalar(
        "update vig_ocorrencias set acao = case when $3 then $4 else acao end, \
             responsavel_id = case when $5 then $6 else responsavel_id end, \
             prazo = case when $7 then $8 else prazo end, versao = versao + 1 \
         where id = $1 and versao = $2 and conferida_em is null returning versao",
    )
    .bind(id)
    .bind(c.versao)
    .bind(muda_acao)
    .bind(acao)
    .bind(c.responsavel_id.is_some())
    .bind(c.responsavel_id.flatten())
    .bind(c.prazo.is_some())
    .bind(c.prazo.flatten())
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let versao = versao.ok_or(Erro::VersaoAntiga)?;
    registra(&mut tx, &s, "ocorrencia", "mudou", id, versao, json!({})).await?;
    let o = uma(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(o))
}

#[derive(Deserialize)]
pub struct Conferir {
    versao: i32,
    como_ficou: String,
}

pub async fn confere(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Conferir>,
) -> Resposta<Json<Value>> {
    rotina(&app, &s).await?;
    let como = exige_texto(c.como_ficou, 3, 1000, "Como ficou")?;
    let mut tx = app.tx(&s).await?;
    let antes = uma(&mut tx, &s, id).await?;
    if !antes["conferida"].is_null() {
        return Err(ja_fechada());
    }
    if antes["acao"].is_null() {
        return Err(Erro::conflito("falta_acao", "Escreva o que foi feito antes de conferir."));
    }
    if antes["responsavel"].is_null() {
        return Err(Erro::conflito("falta_responsavel", "Diga quem ficou responsável antes de conferir."));
    }
    let versao: Option<i32> = sqlx::query_scalar(
        "update vig_ocorrencias set conferida_em = now(), conferida_por = $3, como_ficou = $4, versao = versao + 1 \
         where id = $1 and versao = $2 and conferida_em is null returning versao",
    )
    .bind(id)
    .bind(c.versao)
    .bind(s.usuario)
    .bind(como)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let versao = versao.ok_or(Erro::VersaoAntiga)?;
    registra(&mut tx, &s, "ocorrencia", "conferiu", id, versao, json!({})).await?;
    let o = uma(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(o))
}
