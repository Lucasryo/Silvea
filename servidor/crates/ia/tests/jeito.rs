//! O jeito de cada um, com banco de verdade.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use apoio::Banca;
use axum::http::StatusCode;
use ia::Ia;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;

const R: Cargo = Cargo::Recepcao;
const ROTA: &str = "/assistente/jeito";

fn jeito(versao: i32, atalhos: &Value) -> Option<Value> {
    Some(json!({ "versao": versao, "fundo": "serra", "chama": " Bibi ", "antes": true, "atalhos": atalhos }))
}
fn atalho(nome: &str, passos: &[&str]) -> Value {
    json!({ "id": novo_id(), "nome": nome, "passos": passos })
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn guarda_so_o_da_pessoa_e_nao_atropela_outro_aparelho(dono: PgPool) {
    let b = Banca::nova(dono, ia::rotas(Ia::nova(None, None))).await;
    let vazio = json!({ "versao": 0, "fundo": "dia", "chama": "", "antes": false, "atalhos": [] });
    assert_eq!(b.pede(0, R, "GET", ROTA, None).await, (StatusCode::OK, vazio.clone()));
    let a = atalho("Fim do dia", &["Quem falta confirmar amanhã?", "Marcar ___ na sexta às 10h"]);
    let (st, v) = b.pede(0, R, "PUT", ROTA, jeito(0, &json!([a]))).await;
    assert_eq!(
        (st, &v["versao"], &v["chama"], &v["atalhos"][0]),
        (StatusCode::OK, &json!(1), &json!("Bibi"), &a)
    );
    assert_eq!(b.pede(0, R, "GET", ROTA, None).await.1, v);
    // O outro aparelho ainda estava na versão zero: nada se perde.
    assert_eq!(b.pede(0, R, "PUT", ROTA, jeito(0, &json!([]))).await.0, StatusCode::CONFLICT);
    assert_eq!(b.pede(0, R, "PUT", ROTA, jeito(1, &json!([]))).await.1["versao"], json!(2));
    // Colega, gerência e vizinho têm o seu, vazio. E quem nunca teve não inventa versão.
    for (n, quem) in [(0, Cargo::Gerencia), (0, Cargo::Profissional), (1, R)] {
        assert_eq!(b.pede(n, quem, "GET", ROTA, None).await.1, vazio);
        assert_eq!(b.pede(n, quem, "PUT", ROTA, jeito(2, &json!([]))).await.0, StatusCode::CONFLICT);
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn recusa_o_que_nao_cabe(dono: PgPool) {
    let b = Banca::nova(dono, ia::rotas(Ia::nova(None, None))).await;
    let muitos: Vec<Value> = (0..21).map(|_| atalho("a", &["b"])).collect();
    let igual = atalho("a", &["b"]);
    let longo = "x".repeat(301);
    for ruim in [
        json!(muitos),
        json!([igual.clone(), igual]),
        json!([atalho(" ", &["b"])]),
        json!([atalho("a", &[])]),
        json!([atalho("a", &["1", "2", "3", "4", "5", "6"])]),
        json!([atalho("a", &[longo.as_str()])]),
    ] {
        assert_eq!(b.pede(0, R, "PUT", ROTA, jeito(0, &ruim)).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let mut torto = jeito(0, &json!([])).unwrap();
    torto["fundo"] = json!("https://fora.exemplo/x.png");
    assert_eq!(b.pede(0, R, "PUT", ROTA, Some(torto)).await.0, StatusCode::UNPROCESSABLE_ENTITY);
}
