//! Quais áreas a clínica atende, e a área de cada pessoa. Quem escolhe as da clínica é o painel da Silvea.
#![allow(clippy::unwrap_used, clippy::panic)]
mod comum;
use comum::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn gerencia(b: &apoio::Banca, metodo: &str, rota: &str, corpo: Value) -> (S, Value) {
    b.pede(0, Gerencia, metodo, rota, (metodo != "GET").then_some(corpo)).await
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_clinica_le_as_areas_e_nao_escolhe(dono: PgPool) {
    let b = apoio::Banca::com_motor(dono, areas::rotas(), areas::area()).await;
    let (st, v) = gerencia(&b, "GET", "/areas", json!({})).await;
    assert_eq!(
        (st, &v["versao"], &v["ordem"], &v["mais"]),
        (S::OK, &json!(0), &json!([]), &json!([])),
        "{v}"
    );
    assert_eq!(v["itens"].as_array().unwrap().len(), nucleo::areas::AREAS.len());
    assert_eq!(v["palavras"]["um"], "paciente");
    let r = gerencia(&b, "PUT", "/areas", json!({ "areas": ["veterinaria"], "versao": 0 })).await;
    assert_eq!(r.0, S::METHOD_NOT_ALLOWED, "o tipo de sistema se escolhe no painel");

    areas_da(&b, b.casas[0].id, &["veterinaria", "medica"]).await;
    let (_, v) = gerencia(&b, "GET", "/areas", json!({})).await;
    assert_eq!(
        (&v["ordem"], &v["mais"], &v["versao"], &v["itens"][0]["id"]),
        (&json!(["veterinaria", "medica"]), &json!(["medica"]), &json!(1), &json!("veterinaria")),
        "{v}"
    );
    assert_eq!(
        (&v["palavras"]["um"], &v["palavras"]["responsavel"]),
        (&json!("animal"), &json!("tutor")),
        "{v}"
    );
    // A outra casa não viu nada disso.
    assert_eq!(b.pede(1, Gerencia, "GET", "/areas", None).await.1["versao"], 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn area_de_cada_um_vem_do_conselho_ou_da_gerencia(dono: PgPool) {
    let b = banca(dono).await;
    b.atende(&["medica"]).await;
    let p = b.casas[0].profissional;
    sqlx::query("update profissionais set conselho = 'CREFITO 3 1234' where id = $1")
        .bind(p)
        .execute(&b.dono)
        .await
        .unwrap();
    let minha = async || certo(&b, "GET", "/areas", json!({})).await["minha"].clone();
    assert_eq!(minha().await, "medica", "a clínica não tem fisioterapia");
    areas_da(&b, b.casas[0].id, &["terapia_ocupacional", "podologia"]).await;
    assert_eq!(minha().await, "terapia_ocupacional", "o conselho serve a duas, e a clínica desempata");

    let rota = format!("/profissionais/{p}/area");
    assert_eq!(gerencia(&b, "PUT", &rota, json!({ "area": "podologia" })).await.0, S::NO_CONTENT);
    assert_eq!(minha().await, "podologia");
    let (_, v) = gerencia(&b, "GET", "/areas", json!({})).await;
    let dela = v["profissionais"].as_array().unwrap().iter().find(|x| x["id"] == json!(p)).unwrap();
    assert_eq!((&dela["area"], &dela["dita"]), (&json!("podologia"), &json!(true)), "{v}");
    assert_eq!(v["minha"], Value::Null, "a gerência não atende");
    assert!(certo(&b, "GET", "/areas", json!({})).await.get("profissionais").is_none());
    // Guardar de novo o que já está não vira passo no histórico.
    let antes = conta(&b, "select count(*) from auditoria").await;
    assert_eq!(gerencia(&b, "PUT", &rota, json!({ "area": "podologia" })).await.0, S::NO_CONTENT);
    assert_eq!(conta(&b, "select count(*) from auditoria").await, antes);
    // A Silvea tirou a área da clínica: a palavra da gerência espera, sem abrir o que a clínica não tem.
    areas_da(&b, b.casas[0].id, &["terapia_ocupacional"]).await;
    assert_eq!(minha().await, "terapia_ocupacional");
    let r = gerencia(&b, "PUT", &rota, json!({ "area": "podologia" })).await;
    assert_eq!(codigo(&r), (422, "fora_da_clinica"));
    assert_eq!(r.1["erro"]["mensagem"], "A clínica não tem esta área. Fale com a Silvea.");
    assert_eq!(gerencia(&b, "PUT", &rota, json!({ "area": null })).await.0, S::NO_CONTENT);
    assert_eq!(codigo(&gerencia(&b, "PUT", &rota, json!({ "area": "x" })).await), (422, "area_desconhecida"));
}

/// A tabela de quem atende tem dono em outra área, que dá a frase: aqui vai só a volta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn area_da_pessoa_volta_atras(dono: PgPool) {
    let b = banca(dono).await;
    areas_da(&b, b.casas[0].id, &["fono", "podologia"]).await;
    let rota = format!("/profissionais/{}/area", b.casas[0].profissional);
    assert_eq!(gerencia(&b, "PUT", &rota, json!({ "area": "podologia" })).await.0, S::NO_CONTENT);
    let area = async || certo(&b, "GET", "/areas", json!({})).await["minha"].clone();
    assert_eq!(area().await, "podologia");
    let (st, r) = b.volta(0, Gerencia, b.passo(0).await, "desfazer").await;
    assert_eq!(st, S::OK, "{r}");
    assert_eq!(area().await, "fono");
}
