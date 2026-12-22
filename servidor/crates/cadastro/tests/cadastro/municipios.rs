use axum::http::StatusCode as S;
use serde_json::Value;
use sqlx::PgPool;

use crate::{G, R, banca};

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn acha_a_cidade_sem_acento(dono: PgPool) {
    let b = banca(dono).await;
    let acha = async |q: &str| {
        let (st, v) = b.pede(0, R, "GET", &format!("/municipios?{q}"), None).await;
        assert_eq!(st, S::OK, "{v}");
        v["itens"].as_array().unwrap().clone()
    };
    let primeiro = |l: &[Value]| {
        format!(
            "{} {} {}",
            l[0]["ibge"].as_str().unwrap(),
            l[0]["nome"].as_str().unwrap(),
            l[0]["uf"].as_str().unwrap()
        )
    };
    // "sao paulo" acha São Paulo antes de São Paulo de Olivença.
    assert_eq!(primeiro(&acha("busca=sao%20paulo").await), "3550308 São Paulo SP");
    assert_eq!(primeiro(&acha("busca=ribeirao%20pre&uf=sp").await), "3543402 Ribeirão Preto SP");
    assert_eq!(primeiro(&acha("busca=Olho-d%27%C3%81gua&uf=PI").await), "2207108 Olho D'Água do Piauí PI");
    let paulos = acha("busca=paulo&uf=SP").await;
    assert!(paulos.iter().any(|m| m["ibge"] == "3550308"), "acha pelo meio do nome");
    assert_eq!(
        (acha("busca=santa").await.len(), acha("busca=%25").await.len(), acha("").await.len()),
        (20, 0, 0)
    );
    assert_eq!(
        (acha("uf=MG").await.len(), acha("uf=DF").await.len(), acha("uf=XX").await.len()),
        (853, 1, 0)
    );

    let (n, ufs): (i64, i64) = sqlx::query_as("select count(*), count(distinct uf) from municipios")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!((n, ufs), (5571, 27));
    // Catálogo comum: a outra casa lê o mesmo, e o servidor não escreve nele. Sem entrar, nada.
    assert_eq!(b.pede(1, G, "GET", "/municipios?busca=niteroi", None).await.1["itens"][0]["ibge"], "3303302");
    let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
    assert!(sqlx::query("update municipios set nome = 'x'").execute(&mut *tx).await.is_err());
    assert_eq!(b.pede_com("lumiar", None, "GET", "/municipios?busca=a", None).await.0, S::UNAUTHORIZED);
}
