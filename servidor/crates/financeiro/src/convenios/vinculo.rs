//! A ligação da ficha com o convênio: a lista do seletor, os nomes que alguém só escreveu e o convênio que cada um é.
//! Quem liga sozinho, quando o nome casa, é o banco (`banco/migracoes/0118_convenio_vinculado.sql`).

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao as P, Resposta, auditoria, banco::Tx, erro::Corpo, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use super::exige;
use crate::tipos::{Lista, Nome, NomeDoBanco, texto, veio};

/// `GET /convenios/opcoes`: só o nome dos que estão em uso. Quem marca e quem cadastra não vê prazo, preço nem dinheiro.
pub async fn opcoes(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Lista<Nome>>> {
    exige(&s, &[P::VerAgenda, P::EditarPaciente])?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<(Uuid, String)> =
        sqlx::query_as("select id, nome from convenios where ativo order by nome, id limit 500")
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(Json(Lista { itens: itens.into_iter().map(|(id, nome)| Nome { id, nome }).collect(), cursor: None }))
}

#[derive(Serialize, FromRow)]
pub struct Solto {
    /// O jeito mais comum de escrever este nome.
    texto: String,
    fichas: i64,
    /// O convênio em uso com este nome, para confirmar num toque.
    sugestao: NomeDoBanco,
}
#[derive(Serialize)]
pub struct Soltos {
    /// Todas as fichas, também as que não couberam na lista.
    fichas: i64,
    itens: Vec<Solto>,
}

/// `GET /convenios/a-vincular`: o que está escrito nas fichas e não é convênio nenhum.
pub async fn a_vincular(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Soltos>> {
    s.exige(P::ConfigurarFaturamento)?;
    let mut tx = app.tx(&s).await?;
    let fichas: i64 = sqlx::query_scalar(
        "select count(*) from pacientes where convenio is not null and convenio_id is null and junto_de is null",
    )
    .fetch_one(&mut *tx)
    .await?;
    let itens = sqlx::query_as::<_, Solto>(
        "select x.texto, x.fichas, case when v.id is not null then jsonb_build_object('id', v.id, 'nome', v.nome) end as sugestao \
         from (select (array_agg(e.convenio order by e.n desc, e.convenio))[1] as texto, sum(e.n)::bigint as fichas \
               from (select convenio, count(*) as n from pacientes \
                     where convenio is not null and convenio_id is null and junto_de is null group by 1) e \
               group by coalesce(nome_de_convenio(e.convenio), e.convenio) order by 2 desc, 1 limit 200) x \
           left join convenios v on v.id = convenio_do_texto(clinica_atual(), x.texto) order by x.fichas desc, x.texto",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Soltos { fichas, itens }))
}

/// Quantas fichas cabem num pedido. Cada uma vai para o diário, que é o que deixa voltar.
const LOTE: i64 = 2000;

/// Liga ao convênio as fichas com este texto, ou passa a particular. Devolve quantas foram.
pub async fn liga(tx: &mut Tx, escrito: &str, convenio: Option<Uuid>) -> Resposta<u64> {
    Ok(sqlx::query(
        "update pacientes p set convenio_id = $2, convenio = case when $2::uuid is not null then p.convenio end, versao = p.versao + 1 \
         where p.id in (select x.id from pacientes x where x.convenio is not null and x.convenio_id is null and x.junto_de is null \
             and coalesce(nome_de_convenio(x.convenio), x.convenio) = coalesce(nome_de_convenio($1), $1) order by x.id limit $3 for update)",
    )
    .bind(escrito)
    .bind(convenio)
    .bind(LOTE)
    .execute(&mut **tx)
    .await?
    .rows_affected())
}

/// O nome passa a ser um dos `tambem` do convênio, para a próxima ficha já nascer ligada. Nome que já é de algum
/// convênio não muda de dono por aqui.
pub async fn aprende(tx: &mut Tx, escrito: &str, convenio: Uuid) -> Resposta<()> {
    sqlx::query(
        "update convenios set tambem = tambem || $2::text, versao = versao + 1 \
         where id = $1 and convenio_do_texto(clinica_id, $2) is null and cardinality(tambem) < 20",
    )
    .bind(convenio)
    .bind(escrito)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Vincular {
    texto: String,
    /// Nulo é particular, e tem de vir escrito: esquecer o campo não solta ninguém.
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    convenio_id: Option<Option<Uuid>>,
}

/// `POST /convenios/vincular`: todas as fichas com este texto, de uma vez.
pub async fn vincula(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Vincular>,
) -> Resposta<Json<Value>> {
    s.exige(P::ConfigurarFaturamento)?;
    let (Some(escrito), Some(convenio)) = (texto(Some(n.texto), 200, "Convênio")?, n.convenio_id) else {
        return Err(Erro::invalido(
            "falta_escolher",
            "Diga o nome escrito e o convênio dele, ou particular.",
        ));
    };
    let mut tx = app.tx(&s).await?;
    if let Some(id) = convenio {
        let ativo: Option<bool> = sqlx::query_scalar("select ativo from convenios where id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
        if !ativo.ok_or(Erro::NaoEncontrado)? {
            return Err(Erro::invalido(
                "convenio_desativado",
                "Este convênio está fora de uso. Escolha outro.",
            ));
        }
    }
    let quantas = liga(&mut tx, &escrito, convenio).await?;
    if quantas == 0 {
        return Err(Erro::NaoEncontrado);
    }
    if let Some(id) = convenio {
        aprende(&mut tx, &escrito, id).await?;
    }
    let faltam: i64 = sqlx::query_scalar(
        "select count(*) from pacientes where convenio is not null and convenio_id is null and junto_de is null \
         and coalesce(nome_de_convenio(convenio), convenio) = coalesce(nome_de_convenio($1), $1)",
    )
    .bind(&escrito)
    .fetch_one(&mut *tx)
    .await?;
    let acao = if convenio.is_some() { "vinculou" } else { "fez_particular" };
    // O texto não vai: é o que alguém escreveu numa ficha de paciente.
    auditoria::registra(&mut tx, &s, acao, "convenio", convenio, Some(json!({ "quantos": quantas }))).await?;
    sqlx::query("select avisa('convenio', $1, 0)")
        .bind(convenio.unwrap_or(s.clinica.id))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "quantas": quantas, "faltam": faltam })))
}
