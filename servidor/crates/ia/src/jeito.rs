//! O Assistente do jeito de cada pessoa. Mora no servidor para valer em todo aparelho, e só o dono lê.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Resposta, erro::Corpo, sessao::Quem};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const FUNDOS: [&str; 8] = ["dia", "mar", "lago", "luz", "praia", "serra", "nuvem", "liso"];
const ATALHOS_MAX: usize = 20;
const PASSOS_MAX: usize = 5;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Atalho {
    id: Uuid,
    nome: String,
    /// As frases, na ordem. `___` é o que se completa na hora.
    passos: Vec<String>,
}

#[derive(Serialize, Deserialize, sqlx::FromRow, Debug)]
pub struct Jeito {
    /// O que a tela tinha quando mudou. Zero é quem nunca mexeu.
    versao: i32,
    fundo: String,
    chama: String,
    antes: bool,
    #[sqlx(json)]
    atalhos: Vec<Atalho>,
}

fn arruma(mut j: Jeito) -> Resposta<Jeito> {
    let cabe = |t: &str, de: usize, ate: usize| (de..=ate).contains(&t.chars().count());
    if !FUNDOS.contains(&j.fundo.as_str()) {
        return Err(Erro::invalido("pedido_invalido", "Escolha um dos fundos da lista."));
    }
    j.chama = j.chama.trim().to_owned();
    if !cabe(&j.chama, 0, 30) {
        return Err(Erro::invalido("nome_longo", "Use até 30 letras em como te chamo."));
    }
    if j.atalhos.len() > ATALHOS_MAX {
        return Err(Erro::invalido("atalhos_demais", "Cabem até 20 atalhos. Apague um para criar outro."));
    }
    for a in &mut j.atalhos {
        a.nome = a.nome.trim().to_owned();
        for p in &mut a.passos {
            *p = p.trim().to_owned();
        }
        if !cabe(&a.nome, 1, 40)
            || !(1..=PASSOS_MAX).contains(&a.passos.len())
            || !a.passos.iter().all(|p| cabe(p, 1, 300))
        {
            return Err(Erro::invalido(
                "atalho_invalido",
                "Um atalho tem nome de até 40 letras e de 1 a 5 pedidos.",
            ));
        }
    }
    let mut ids: Vec<Uuid> = j.atalhos.iter().map(|a| a.id).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() != j.atalhos.len() {
        return Err(Erro::invalido("pedido_invalido", "Os atalhos não chegaram inteiros."));
    }
    Ok(j)
}

pub async fn le(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Jeito>> {
    app.exige_modulo(&s, "assistente").await?;
    let mut tx = app.tx(&s).await?;
    let j: Option<Jeito> = sqlx::query_as(
        "select versao, fundo, chama, antes, atalhos from assistente_jeitos \
         where clinica_id = clinica_atual() and usuario_id = $1",
    )
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(j.unwrap_or(Jeito {
        versao: 0,
        fundo: "dia".into(),
        chama: String::new(),
        antes: false,
        atalhos: vec![],
    })))
}

/// Troca tudo de uma vez. A versão segura o atalho criado em outro aparelho, que esta tela ainda não viu.
pub async fn guarda(State(app): State<App>, Quem(s): Quem, Corpo(j): Corpo<Jeito>) -> Resposta<Json<Jeito>> {
    app.exige_modulo(&s, "assistente").await?;
    let j = arruma(j)?;
    let mut tx = app.tx(&s).await?;
    let novo: Option<Jeito> = sqlx::query_as(
        "insert into assistente_jeitos as a (clinica_id, usuario_id, fundo, chama, antes, atalhos) \
         select clinica_atual(), $1, $2, $3, $4, $5 \
          where $6 = 0 or exists (select from assistente_jeitos where clinica_id = clinica_atual() and usuario_id = $1) \
         on conflict (clinica_id, usuario_id) do update set fundo = excluded.fundo, chama = excluded.chama, \
           antes = excluded.antes, atalhos = excluded.atalhos, versao = a.versao + 1, mexido_em = now() \
           where a.versao = $6 \
         returning versao, fundo, chama, antes, atalhos",
    )
    .bind(s.usuario)
    .bind(&j.fundo)
    .bind(&j.chama)
    .bind(j.antes)
    .bind(sqlx::types::Json(&j.atalhos))
    .bind(j.versao)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    novo.map(Json).ok_or_else(|| {
        Erro::conflito("mudou", "O seu Assistente mudou em outro aparelho. Confira e guarde de novo.")
    })
}
