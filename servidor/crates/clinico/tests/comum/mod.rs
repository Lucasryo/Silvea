#![allow(clippy::unwrap_used, dead_code, unused_imports)]
//! O que a `Banca` não cria: compromisso, segundo profissional, medicamentos e atalhos de pedido.
use apoio::{Banca, PIN};
use axum::http::StatusCode;
use nucleo::{Cargo, novo_id, sessao::novo_token};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

pub use Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};

pub const TEXTO: &str = "Queixa\nDor lombar.\n\nConduta\nRepouso e retorno.\n";

pub async fn banca(dono: PgPool) -> Banca {
    let b = Banca::com_motor(dono, clinico::rotas(), clinico::area()).await;
    sqlx::raw_sql(
        "insert into medicamentos (id, nome, busca, unidade, tipo, substancias) values \
         ('00000000-0000-0000-0000-000000000001', 'Amoxicilina 500 mg', 'amoxicilina 500 mg', 'cápsula', 'antibiotico', '{amoxicilina,penicilina}'), \
         ('00000000-0000-0000-0000-000000000002', 'Paracetamol 500 mg', 'paracetamol 500 mg', 'comprimido', 'simples', '{paracetamol}'), \
         ('00000000-0000-0000-0000-000000000003', 'Sertralina 50 mg', 'sertralina 50 mg', 'comprimido', 'controlado', '{sertralina}')",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    b
}

pub fn med(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

pub async fn compromisso(b: &Banca, casa: usize, profissional: Uuid, situacao: &str) -> Uuid {
    let c = &b.casas[casa];
    let (tipo, id) = (novo_id(), novo_id());
    sqlx::query(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Consulta', 45)",
    )
    .bind(c.id)
    .bind(tipo)
    .execute(&b.dono)
    .await
    .unwrap();
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, criado_por) \
         values ($1, $2, $3, $4, $5, now(), now() + interval '45 minutes', $6, true, $2)",
    )
    .bind(c.id).bind(id).bind(c.paciente).bind(profissional).bind(tipo).bind(situacao)
    .execute(&b.dono).await.unwrap();
    id
}

/// Outra pessoa que atende na casa 0. Devolve o id de profissional e o token dela.
pub async fn colega(b: &Banca) -> (Uuid, String) {
    let c = &b.casas[0];
    let (u, p) = (novo_id(), novo_id());
    let (token, resumo) = novo_token().unwrap();
    sqlx::query(
        "with u as (insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash, pin_hash) \
             select clinica_id, $2, 'Dr. Davi', 'davi@lumiar.exemplo', cargo, 'x', pin_hash from usuarios \
             where clinica_id = $1 and cargo = 'Profissional'), \
         p as (insert into profissionais (clinica_id, id, usuario_id, nome, curto, conselho) values ($1, $3, $2, 'Dr. Davi', 'Davi', 'CRM 654321 SP')) \
         insert into sessoes (clinica_id, token_hash, usuario_id, expira_em) values ($1, $4, $2, now() + interval '1 hour')",
    )
    .bind(c.id).bind(u).bind(p).bind(resumo.as_slice()).execute(&b.dono).await.unwrap();
    (p, token)
}

/// Na clínica de duas profissões, a arcada é de dentista e o resto de médica: a pessoa troca de área com a ferramenta.
/// Na de uma só, nada muda, e colega fica na área dele.
pub async fn veste(b: &Banca, casa: usize, rota: &str) {
    let mudou = sqlx::query(
        "update profissionais p set area = $2 where p.clinica_id = $1 and p.id = $3 and p.area is distinct from $2 \
             and exists (select from clinica_areas c where c.clinica_id = p.clinica_id and cardinality(c.areas) > 1)",
    )
    .bind(b.casas[casa].id)
    .bind(if rota.contains("/arcada") { "odonto" } else { "medica" })
    .bind(b.casas[casa].profissional)
    .execute(&b.dono)
    .await
    .unwrap();
    if mudou.rows_affected() > 0 {
        b.app.esquece(b.casas[casa].id).await;
    }
}

pub async fn medica(b: &Banca, metodo: &str, rota: &str, corpo: Value) -> (StatusCode, Value) {
    veste(b, 0, rota).await;
    b.pede(0, Profissional, metodo, rota, (metodo != "GET").then_some(corpo)).await
}

/// Abre um atendimento avulso da paciente da casa 0 e devolve o id.
pub async fn aberto(b: &Banca) -> String {
    let (st, a) = medica(b, "POST", "/atendimentos", json!({ "paciente_id": b.casas[0].paciente })).await;
    assert_eq!(st, StatusCode::CREATED, "{a}");
    a["id"].as_str().unwrap().to_owned()
}

pub async fn encerrado(b: &Banca) -> String {
    let id = aberto(b).await;
    let r = medica(b, "PUT", &format!("/atendimentos/{id}/rascunho"), json!({ "versao": 1, "texto": TEXTO }))
        .await;
    assert_eq!(r.0, StatusCode::OK, "{}", r.1);
    let r =
        medica(b, "POST", &format!("/atendimentos/{id}/encerrar"), json!({ "versao": 2, "pin": PIN })).await;
    assert_eq!(r.0, StatusCode::OK, "{}", r.1);
    id
}

pub fn codigo(r: &(StatusCode, Value)) -> (u16, &str) {
    (r.0.as_u16(), r.1["erro"]["codigo"].as_str().unwrap_or(""))
}

pub async fn conta(b: &Banca, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&b.dono).await.unwrap()
}

/// Espera a conta chegar em `n`, para o que outra tarefa grava.
pub async fn espera_conta(b: &Banca, sql: &'static str, n: i64) {
    for _ in 0..100 {
        if conta(b, sql).await == n {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(conta(b, sql).await, n, "{sql}");
}

/// Tenta mudar pelo SQL com o papel do servidor, dentro da clínica 0. Devolve a mensagem do banco.
pub async fn pelo_sql(b: &Banca, sql: &'static str) -> String {
    let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
    sqlx::query(sql).execute(&mut *tx).await.unwrap_err().to_string()
}
