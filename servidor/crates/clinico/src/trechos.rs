//! Os pedaços da evolução que falam de remédio: o que falta responder, o que ficou de fora com o motivo, e a resposta
//! "não é para a receita". Quem faz a conta é `cobre.rs`.

use std::collections::{HashMap, HashSet};

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, areas,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::{
    avisos::{Alergia, Item, alergias_de, mesma_alergia},
    catalogo::{self, Catalogo},
    cobre::{Falta, Texto, chave},
    corta::{Corte, Porque},
    leitura,
    texto::aceita,
};

/// De uma vez, no toque que deixa todos de fora.
const MAIOR: usize = 40;

/// O texto de uma evolução, o que as receitas dela levam e o que já foi respondido.
#[derive(sqlx::FromRow)]
struct Escrito {
    id: Uuid,
    texto: String,
    itens: Jsonb<Vec<Item>>,
    respondidos: Vec<String>,
    alergias: Option<Jsonb<Vec<Alergia>>>,
}
impl Escrito {
    fn le(&self, c: &Catalogo) -> (Texto, HashSet<String>, Vec<Falta>) {
        let respondidos: HashSet<String> = self.respondidos.iter().cloned().collect();
        let t = Texto::novo(&self.texto, Some(c));
        let mut f = t.faltam(&self.itens, &respondidos, c);
        // O que não saiu por causa da alergia da ficha já tem a linha que conta a troca, em `relido.rs`.
        let alergias = self.alergias.as_ref().map_or(&[][..], |a| &a.0);
        let trocado = |x: &Corte| alergias.iter().any(|a| mesma_alergia(&x.nome, &a.substancia, c));
        f.retain(|f| f.porque != Porque::NaoSei || f.itens.is_empty() || !f.itens.iter().all(trocado));
        (t, respondidos, f)
    }
    fn faltam(&self, c: &Catalogo) -> Vec<Falta> {
        self.le(c).2
    }
}
macro_rules! escritos {
    ($onde:literal) => {
        concat!(
            "select t.id, t.texto, (select coalesce(jsonb_agg(i), '[]') from receitas o, jsonb_array_elements(o.itens) i \
                 where o.atendimento_id = t.id and o.situacao <> 'cancelada' and not o.cuidado) as itens, \
             array(select d.trecho from trechos_respondidos d where d.atendimento_id = t.id) as respondidos, ",
            alergias_de!("t.paciente_id"),
            " as alergias from atendimentos t where ",
            $onde
        )
    };
}

/// Recusa enquanto houver pedaço do texto sem resposta. Vale para assinar a receita da consulta e para encerrar.
///
/// # Errors
/// `trecho_sem_resposta`, com o nome do remédio quando se sabe. O pedaço do texto não vai na mensagem.
pub async fn confere(tx: &mut Tx, atendimento: Uuid, c: &Catalogo) -> Resposta<()> {
    let e: Option<Escrito> =
        sqlx::query_as(escritos!("t.id = $1")).bind(atendimento).fetch_optional(&mut **tx).await?;
    e.and_then(|e| e.faltam(c).first().map(recusa)).map_or(Ok(()), Err)
}
fn recusa(f: &Falta) -> Erro {
    let nome = f.itens.iter().map(|i| &*i.nome).collect::<Vec<_>>().join(" e ");
    let m = match f.porque {
        Porque::NaoSei if nome.is_empty() => {
            "Um pedaço do texto da consulta fala de remédio e não foi entendido. Diga se vai para a receita."
                .into()
        }
        Porque::NaoSei => format!("O texto da consulta diz {nome}, e a receita não. Diga se vai para ela."),
        _ => format!("O texto da consulta deixa dúvida em {nome}. Diga qual vale."),
    };
    Erro::conflito("trecho_sem_resposta", m)
}

/// O que falta responder no texto de cada uma destas receitas, para a lista que assina várias de uma vez.
///
/// # Errors
/// Quando o banco não responde.
pub async fn das_receitas(
    app: &App,
    s: &Sessao,
    tx: &mut Tx,
    receitas: &[Uuid],
) -> Resposta<HashMap<Uuid, Vec<String>>> {
    let delas: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "select id, atendimento_id from receitas where id = any($1) and atendimento_id is not null and not cuidado",
    )
    .bind(receitas)
    .fetch_all(&mut **tx)
    .await?;
    let c = catalogo::do_banco(app, s).await?;
    let l: Vec<Escrito> = sqlx::query_as(escritos!("t.id = any($1)"))
        .bind(delas.iter().map(|x| x.1).collect::<Vec<_>>())
        .fetch_all(&mut **tx)
        .await?;
    let do_texto: HashMap<Uuid, Vec<String>> = l
        .iter()
        .map(|e| (e.id, e.faltam(&c).into_iter().map(|f| f.trecho).collect::<Vec<_>>()))
        .filter(|(_, v)| !v.is_empty())
        .collect();
    Ok(delas.into_iter().filter_map(|(r, t)| Some((r, do_texto.get(&t)?.clone()))).collect())
}

fn item(x: &Corte) -> Value {
    json!({ "nome": x.nome, "como": x.como, "trecho": x.trecho })
}

/// `GET /atendimentos/{id}/trechos`
pub async fn ve(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    let c = catalogo::do_banco(&app, &s).await?;
    let leitura = leitura::comeca(&s, id).await;
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let e: Escrito = sqlx::query_as(escritos!("t.id = $1 and (t.profissional_id = any($2)) is not true"))
        .bind(id)
        .bind(outra.profissionais)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    if leitura.nova {
        sqlx::query("select anota_leitura($1, t.paciente_id) from atendimentos t where t.id = $2")
            .bind(s.usuario)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    leitura.fecha(tx).await?;
    let (t, guardados, faltam) = e.le(&c);
    let faltam: Vec<Value> = faltam
        .iter()
        .map(|f| json!({ "trecho": f.trecho, "porque": f.porque.nome(), "itens": f.itens.iter().map(item).collect::<Vec<_>>() }))
        .collect();
    let fora: Vec<Value> = t
        .c
        .fora
        .iter()
        .map(|f| json!({ "trecho": f.trecho, "classe": f.classe.nome(), "itens": f.itens.iter().map(item).collect::<Vec<_>>() }))
        .collect();
    Ok(Json(json!({ "faltam": faltam, "fora": fora, "respondidos": t.respondidos(&guardados) })))
}

#[derive(Deserialize)]
pub struct NaoVai {
    trechos: Vec<String>,
}

/// `POST /atendimentos/{id}/trechos`: "não é para a receita". Mudou o pedaço, a pergunta volta.
pub async fn nao_vai(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<NaoVai>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::EditarProntuario)?;
    if e.trechos.is_empty() || e.trechos.len() > MAIOR {
        return Err(Erro::invalido("pedido_invalido", format!("Mande de 1 a {MAIOR} pedaços.")));
    }
    let trechos = e.trechos.into_iter().map(|t| aceita(t, 8000)).collect::<Resposta<Vec<_>>>()?;
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let texto: String = sqlx::query_scalar(
        "select texto from atendimentos where id = $1 and (profissional_id = any($2)) is not true",
    )
    .bind(id)
    .bind(outra.profissionais)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    // O pedaço saiu do texto: não há o que guardar.
    let t = Texto::novo(&texto, None);
    let trechos: Vec<String> = trechos.iter().filter(|x| t.tem(x)).map(|x| chave(x)).collect();
    if trechos.is_empty() {
        return Ok(StatusCode::NO_CONTENT);
    }
    let ids: Vec<Uuid> = trechos.iter().map(|_| novo_id()).collect();
    sqlx::query(
        "with nova as ( \
             insert into trechos_respondidos (clinica_id, id, atendimento_id, trecho, usuario_id) \
             select $1, f.id, $2, f.trecho, $3 from unnest($4::uuid[], $5::text[]) f(id, trecho) \
             on conflict do nothing returning id) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
         select $1, $6, $3, 'deixou_fora_da_receita', 'atendimento', $2 where exists (select from nova)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .bind(ids)
    .bind(trechos)
    .bind(novo_id())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
