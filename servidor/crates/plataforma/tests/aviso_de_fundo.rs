//! O aviso de fundo diz de que clínica era, e o painel acha a clínica.
//! Mora sozinho: a lista desses avisos é do programa inteiro, e uma prova vizinha levaria o desta ou contaria um erro a mais.
#![allow(clippy::unwrap_used, clippy::panic)]
use axum::http::StatusCode as S;
use serde_json::json;
use sqlx::PgPool;

mod comum;
use comum::{banca, entra};

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn aviso_de_fundo_leva_a_clinica(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let texto = "quem cobra não respondeu direito: o Stripe demorou a responder";
    nucleo::diario::solta(false, "plataforma::assinatura::trabalha", texto, Some(b.casas[0].id));
    plataforma::bate_ja(&b.app).await.unwrap();
    let (st, _, v) = b.pede_cru("painel", Some(&c), "GET", "/plataforma/erros", None).await;
    assert_eq!(st, S::OK, "{v}");
    let e = v["itens"].as_array().unwrap().iter().find(|e| e["titulo"] == texto).unwrap();
    assert_eq!(e["clinicas"], 1, "{e}");
    let rota = format!("/plataforma/erros/{}", e["id"].as_str().unwrap());
    let (_, _, v) = b.pede_cru("painel", Some(&c), "GET", &rota, None).await;
    assert_eq!(v["onde_foi"][0]["id"], json!(b.casas[0].id), "{v}");
}
