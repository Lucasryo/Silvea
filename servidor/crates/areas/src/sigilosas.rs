//! Anotação sigilosa: registro à parte do prontuário, que só quem escreveu abre. O texto fecha aqui, antes do
//! banco, e completa sempre o mesmo tamanho: histórico, desfazer, cópia e arquivo de levar embora só veem a cifra,
//! e nem o quanto foi escrito. Nenhum erro ou aviso deste arquivo leva o texto.

use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse as _, Response},
};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    cofre::Cofre,
    diario::Codigo,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    prova::exige_prova,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::comum::{Pagina, Versao, anota_calado, cursor, em_pagina, le_cursor, leu};

const MODULO: &str = "nota_sigilosa";
/// O que o cofre fecha, sempre inteiro: 4 bytes de tamanho, o texto e zeros até o fim. Perto de 16 mil letras. Mudou
/// aqui, muda a regra `sigilosa_fechada` do banco.
const CHEIO: usize = 16_384;
const DE_OUTRO: &str = "Só quem escreveu abre esta anotação.";

/// O autor no assunto: trocar o dono da linha no banco não abre o texto. O paciente fica de fora porque muda quando
/// dois cadastros viram um.
fn assunto(clinica: Uuid, id: Uuid, autor: Uuid) -> String {
    format!("sigilosa/{clinica}/{id}/{autor}")
}

fn fecha(cofre: &Cofre, assunto: &str, texto: &str) -> Resposta<Vec<u8>> {
    let texto = texto.trim();
    if texto.is_empty() {
        return Err(Erro::invalido("vazia", "Escreva a anotação."));
    }
    let claro = enche(texto, CHEIO)
        .ok_or_else(|| Erro::invalido("texto_longo", "A anotação passou do tamanho. Divida em duas."))?;
    cofre.fecha(assunto, &claro)
}

/// 4 bytes de tamanho, o texto e zeros até `cheio`. Nada quando não cabe.
pub fn enche(texto: &str, cheio: usize) -> Option<Vec<u8>> {
    let tamanho = u32::try_from(texto.len()).ok().filter(|_| texto.len() + 4 <= cheio)?;
    let mut claro = Vec::with_capacity(cheio);
    claro.extend_from_slice(&tamanho.to_be_bytes());
    claro.extend_from_slice(texto.as_bytes());
    claro.resize(cheio, 0);
    Some(claro)
}

pub fn abre_texto(cofre: &Cofre, assunto: &str, cifra: &[u8]) -> Resposta<String> {
    let claro = cofre.abre(assunto, cifra)?;
    let quebrou = || Erro::Interno("anotação com formato estranho".into());
    let (n, resto) = claro.split_first_chunk::<4>().ok_or_else(quebrou)?;
    let n = usize::try_from(u32::from_be_bytes(*n)).map_err(|_| quebrou())?;
    let texto = resto.get(..n).ok_or_else(quebrou)?;
    String::from_utf8(texto.to_vec()).map_err(|_| quebrou())
}

/// 403 com o porquê: é de outra pessoa, e nenhum acesso abre.
pub fn so_o_autor(mensagem: &str) -> Response {
    let corpo = json!({ "erro": { "codigo": "so_o_autor", "mensagem": mensagem } });
    let mut r = (StatusCode::FORBIDDEN, Json(corpo)).into_response();
    r.extensions_mut().insert(Codigo("so_o_autor"));
    r
}

macro_rules! cartao {
    () => {
        "jsonb_build_object('id', g.id, 'de', jsonb_build_object('id', g.autor_id, 'nome', (select u.nome from usuarios u \
             where u.clinica_id = g.clinica_id and u.id = g.autor_id)), 'minha', g.autor_id = $1, 'quando', g.quando, 'versao', g.versao)"
    };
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
    let itens: Vec<(Value, OffsetDateTime, Uuid)> = sqlx::query_as(concat!(
        "select ",
        cartao!(),
        ", g.quando, g.id from sigilosas g where g.paciente_id = $2 and (g.quando, g.id) < ($3, $4) \
         order by g.quando desc, g.id desc limit 31"
    ))
    .bind(s.usuario)
    .bind(paciente)
    .bind(ate.0)
    .bind(ate.1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens = itens.into_iter().map(|(v, q, id)| (v, (q, id))).collect();
    Ok(Json(em_pagina(itens, |(q, id)| cursor(*q, *id))))
}

/// Do autor, com a cifra pronta para abrir. De outra pessoa, o banco nem manda a cifra.
type Aberta = (Uuid, bool, Option<Vec<u8>>, Value, i32);

async fn acha(tx: &mut nucleo::banco::Tx, s: &Sessao, id: Uuid, com_cifra: bool) -> Resposta<Aberta> {
    sqlx::query_as(concat!(
        "select g.paciente_id, g.autor_id = $1, case when $3 and g.autor_id = $1 then decode(g.cifra, 'base64') end, ",
        cartao!(),
        ", g.versao from sigilosas g where g.id = $2"
    ))
    .bind(s.usuario)
    .bind(id)
    .bind(com_cifra)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

pub async fn abre(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Response> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let cofre = app.cofre()?;
    let mut tx = app.tx(&s).await?;
    exige_prova(&mut tx, &s).await?;
    let (paciente, _, cifra, mut v, _) = acha(&mut tx, &s, id, true).await?;
    let Some(cifra) = cifra else { return Ok(so_o_autor(DE_OUTRO)) };
    leu(&mut tx, &s, paciente).await?;
    tx.commit().await?;
    v["texto"] = abre_texto(cofre, &assunto(s.clinica.id, id, s.usuario), &cifra)?.into();
    Ok(Json(v).into_response())
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    texto: String,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let id = e.id.unwrap_or_else(novo_id);
    let cifra = fecha(app.cofre()?, &assunto(s.clinica.id, id, s.usuario), &e.texto)?;
    let mut tx = app.tx(&s).await?;
    exige_prova(&mut tx, &s).await?;
    let nova: Option<Value> = sqlx::query_scalar(concat!(
        "with g as (insert into sigilosas (clinica_id, id, paciente_id, autor_id, cifra) \
             select $2, $3, p.id, $1, translate(encode($5, 'base64'), E'\\n', '') from pacientes p where p.id = $4 \
             on conflict (clinica_id, id) do nothing returning *) select ",
        cartao!(),
        " from g"
    ))
    .bind(s.usuario)
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(&cifra)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(v) = nova else {
        let (de, minha, _, v, _) = acha(&mut tx, &s, id, false).await?;
        if de != paciente || !minha {
            return Err(Erro::NaoEncontrado);
        }
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(v)));
    };
    anota_calado(&mut tx, &s, "guardou_sigilosa", paciente, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    texto: String,
}

pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Response> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let cifra = fecha(app.cofre()?, &assunto(s.clinica.id, id, s.usuario), &e.texto)?;
    let mut tx = app.tx(&s).await?;
    exige_prova(&mut tx, &s).await?;
    let (paciente, minha, ..) = acha(&mut tx, &s, id, false).await?;
    if !minha {
        return Ok(so_o_autor(DE_OUTRO));
    }
    let v: Value = sqlx::query_scalar(concat!(
        "with g as (update sigilosas set cifra = translate(encode($4, 'base64'), E'\\n', ''), versao = versao + 1 \
             where id = $2 and autor_id = $1 and versao = $3 returning *) select ",
        cartao!(),
        " from g"
    ))
    .bind(s.usuario)
    .bind(id)
    .bind(e.versao)
    .bind(&cifra)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    anota_calado(&mut tx, &s, "mudou_sigilosa", paciente, id).await?;
    tx.commit().await?;
    Ok(Json(v).into_response())
}

pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Versao>,
) -> Resposta<Response> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    exige_prova(&mut tx, &s).await?;
    let (paciente, minha, ..) = acha(&mut tx, &s, id, false).await?;
    if !minha {
        return Ok(so_o_autor(DE_OUTRO));
    }
    let saiu = sqlx::query("delete from sigilosas where id = $1 and autor_id = $2 and versao = $3")
        .bind(id)
        .bind(s.usuario)
        .bind(e.versao)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if saiu == 0 {
        return Err(Erro::VersaoAntiga);
    }
    anota_calado(&mut tx, &s, "apagou_sigilosa", paciente, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    const CABE: usize = CHEIO - 4;

    #[test]
    fn todo_texto_fecha_do_mesmo_tamanho() {
        let c = Cofre::sorteado().unwrap();
        let a = assunto(novo_id(), novo_id(), novo_id());
        let cheio = "ã".repeat(CABE / 2);
        for t in ["Oi", "Uma frase um pouco maior, com acento.", &cheio] {
            let f = fecha(&c, &a, t).unwrap();
            assert_eq!(f.len(), 17 + CHEIO + 16);
            assert_eq!(abre_texto(&c, &a, &f).unwrap(), t);
        }
        // Trecho comprido: duas letras apareceriam por acaso no meio da cifra.
        let f = fecha(&c, &a, "Uma frase").unwrap();
        assert!(!f.windows(9).any(|w| w == b"Uma frase"));
        for (t, codigo) in [("  \n", "vazia"), (&*format!("{cheio}a"), "texto_longo")] {
            let e = fecha(&c, &a, t).unwrap_err().to_string();
            assert!(e.starts_with(codigo) && !e.contains("ãã"), "{codigo}");
        }
    }

    #[test]
    fn so_abre_com_o_autor_e_a_clinica_certos() {
        let c = Cofre::sorteado().unwrap();
        let (clinica, id, autor) = (novo_id(), novo_id(), novo_id());
        let f = fecha(&c, &assunto(clinica, id, autor), "Só eu").unwrap();
        for a in [
            assunto(clinica, id, novo_id()),
            assunto(novo_id(), id, autor),
            assunto(clinica, novo_id(), autor),
        ] {
            assert!(abre_texto(&c, &a, &f).is_err());
        }
    }
}
