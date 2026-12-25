#![allow(clippy::unwrap_used, clippy::panic, dead_code, unused_imports)]
//! O que a `Banca` não cria: módulo ligado, atendimento, colega que também atende e atalhos de pedido.
use apoio::Banca;
use axum::http::StatusCode;
use nucleo::{Cargo, novo_id, sessao::novo_token};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

pub use Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
pub use axum::http::StatusCode as S;

pub const MODULOS: [&str; 10] = [
    "modelos_especialidade",
    "vacinas",
    "sessoes_fisio",
    "nota_sigilosa",
    "mapa_aplicacao",
    "para_casa",
    "mapa_relacoes",
    "boca_garganta",
    "casa_comodos",
    "calculos",
];

/// As duas casas com tudo ligado: assim o vizinho para na clínica, e não no módulo.
pub async fn banca(dono: PgPool) -> Banca {
    let b = Banca::com_motor(dono, areas::rotas(), areas::area()).await;
    b.atende(&[
        "medica",
        "nutricao",
        "psicologia",
        "fisioterapia",
        "fono",
        "terapia_ocupacional",
        "estetica",
        "podologia",
    ])
    .await;
    for c in &b.casas {
        for m in MODULOS {
            modulo(&b, c.id, m, "ligado").await;
        }
    }
    b
}

pub async fn modulo(b: &Banca, clinica: Uuid, modulo: &str, estado: &str) {
    sqlx::query(
        "insert into modulos_clinica (clinica_id, modulo, estado) values ($1, $2, $3) \
         on conflict (clinica_id, modulo) do update set estado = excluded.estado",
    )
    .bind(clinica)
    .bind(modulo)
    .bind(estado)
    .execute(&b.dono)
    .await
    .unwrap();
    b.app.esquece_modulos(clinica).await;
}

/// O tipo de sistema, como o painel da Silvea grava.
pub async fn areas_da(b: &Banca, clinica: Uuid, areas: &[&str]) {
    sqlx::query(
        "insert into clinica_areas (clinica_id, areas) values ($1, $2) \
         on conflict (clinica_id) do update set areas = excluded.areas, versao = clinica_areas.versao + 1",
    )
    .bind(clinica)
    .bind(areas)
    .execute(&b.dono)
    .await
    .unwrap();
}

pub async fn quem_atende(b: &Banca, metodo: &str, rota: &str, corpo: Value) -> (S, Value) {
    b.pede(0, Profissional, metodo, rota, (metodo != "GET").then_some(corpo)).await
}

pub async fn certo(b: &Banca, metodo: &str, rota: &str, corpo: Value) -> Value {
    let (st, v) = quem_atende(b, metodo, rota, corpo).await;
    assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
    v
}

pub fn codigo(r: &(S, Value)) -> (u16, &str) {
    (r.0.as_u16(), r.1["erro"]["codigo"].as_str().unwrap_or(""))
}

pub async fn recusa(b: &Banca, metodo: &str, rota: &str, corpo: Value, certo: (u16, &str)) {
    let r = quem_atende(b, metodo, rota, corpo).await;
    assert_eq!(codigo(&r), certo, "{metodo} {rota}: {}", r.1);
}

pub fn id(v: &Value) -> String {
    v["id"].as_str().unwrap_or_else(|| panic!("sem id: {v}")).to_owned()
}

/// Atendimento aberto da paciente da casa 0.
pub async fn atendimento(b: &Banca, paciente: Uuid) -> Uuid {
    let id = novo_id();
    sqlx::query(
        "insert into atendimentos (clinica_id, id, paciente_id, profissional_id) values ($1, $2, $3, $4)",
    )
    .bind(b.casas[0].id)
    .bind(id)
    .bind(paciente)
    .bind(b.casas[0].profissional)
    .execute(&b.dono)
    .await
    .unwrap();
    id
}

pub async fn encerra(b: &Banca, id: Uuid) {
    sqlx::query(
        "update atendimentos set situacao = 'encerrado', encerrado_em = now(), encerrado_por = $2, resumo_hash = '\\x00' where id = $1",
    )
    .bind(id)
    .bind(b.casas[0].pessoas[&Profissional].id)
    .execute(&b.dono)
    .await
    .unwrap();
}

pub async fn outra_pessoa(b: &Banca) -> Uuid {
    let id = novo_id();
    sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Raul Pimenta')")
        .bind(b.casas[0].id)
        .bind(id)
        .execute(&b.dono)
        .await
        .unwrap();
    id
}

/// Outra pessoa que atende na casa 0. Devolve o id de profissional e o token dela.
pub async fn colega(b: &Banca) -> (Uuid, String) {
    let (u, p) = (novo_id(), novo_id());
    let (token, resumo) = novo_token().unwrap();
    sqlx::query(
        "with u as (insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash, pin_hash) \
             select clinica_id, $2, 'Dr. Davi', 'davi@lumiar.exemplo', cargo, 'x', pin_hash from usuarios \
             where clinica_id = $1 and cargo = 'Profissional'), \
         p as (insert into profissionais (clinica_id, id, usuario_id, nome, curto) values ($1, $3, $2, 'Dr. Davi', 'Davi')) \
         insert into sessoes (clinica_id, token_hash, usuario_id, expira_em) values ($1, $4, $2, now() + interval '1 hour')",
    )
    .bind(b.casas[0].id)
    .bind(u)
    .bind(p)
    .bind(resumo.as_slice())
    .execute(&b.dono)
    .await
    .unwrap();
    (p, token)
}

pub async fn conta(b: &Banca, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&b.dono).await.unwrap()
}

/// O dia de hoje na hora da clínica, mais `n` dias.
pub async fn dia(b: &Banca, n: i32) -> String {
    sqlx::query_scalar(
        "select to_char((now() at time zone c.fuso)::date + $2, 'YYYY-MM-DD') from clinicas c where c.id = $1",
    )
    .bind(b.casas[0].id)
    .bind(n)
    .fetch_one(&b.dono)
    .await
    .unwrap()
}

/// Muda pelo SQL com o papel do servidor, dentro da clínica 0. Devolve a mensagem do banco.
pub async fn pelo_sql(b: &Banca, sql: &'static str) -> String {
    let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
    sqlx::query(sql).execute(&mut *tx).await.unwrap_err().to_string()
}
