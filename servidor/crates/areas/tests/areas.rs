//! Quais áreas a clínica atende, e a área de cada pessoa.
#![allow(clippy::unwrap_used, clippy::panic)]
mod comum;
use comum::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn gerencia(b: &apoio::Banca, metodo: &str, rota: &str, corpo: Value) -> (S, Value) {
    b.pede(0, Gerencia, metodo, rota, (metodo != "GET").then_some(corpo)).await
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn escolher_liga_as_ferramentas_e_nunca_desliga(dono: PgPool) {
    let b = apoio::Banca::com_motor(dono, areas::rotas(), areas::area()).await;
    let (st, v) = gerencia(&b, "GET", "/areas", json!({})).await;
    assert_eq!(
        (st, &v["versao"], &v["ordem"], &v["mais"]),
        (S::OK, &json!(0), &json!([]), &json!([])),
        "{v}"
    );
    assert_eq!(v["itens"].as_array().unwrap().len(), nucleo::areas::AREAS.len());
    assert_eq!(v["palavras"]["um"], "paciente");

    let corpo = json!({ "areas": ["psicologia", "fisioterapia", "psicologia"], "versao": 0 });
    let (st, v) = gerencia(&b, "PUT", "/areas", corpo.clone()).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(
        (&v["ordem"], &v["mais"], &v["versao"]),
        (&json!(["psicologia", "fisioterapia"]), &json!(["fisioterapia"]), &json!(1))
    );
    assert_eq!((&v["itens"][0]["id"], &v["itens"][1]["id"]), (&json!("psicologia"), &json!("fisioterapia")));
    let ligou: Vec<&str> = v["ligou"].as_array().unwrap().iter().map(|m| m.as_str().unwrap()).collect();
    for m in ["nota_sigilosa", "sessoes_fisio"] {
        assert!(ligou.contains(&m), "{m}: {ligou:?}");
    }
    // Já vale para quem atende, sem sair e entrar.
    let rota = format!("/pacientes/{}/tratamentos", b.casas[0].paciente);
    assert_eq!(quem_atende(&b, "GET", &rota, json!({})).await.0, S::OK);

    // Quem olhava a tela antiga não passa por cima.
    let r = gerencia(&b, "PUT", "/areas", corpo).await;
    assert_eq!(codigo(&r), (409, "versao_antiga"));
    // Tirar a área não desliga nada.
    let (_, v) = gerencia(&b, "PUT", "/areas", json!({ "areas": ["veterinaria"], "versao": 1 })).await;
    assert_eq!(
        (&v["palavras"]["um"], &v["palavras"]["responsavel"]),
        (&json!("animal"), &json!("tutor")),
        "{v}"
    );
    assert_eq!(quem_atende(&b, "GET", &rota, json!({})).await.0, S::OK);

    for (corpo, codigo_certo) in [
        (json!({ "areas": [], "versao": 2 }), "sem_area"),
        (json!({ "areas": ["astrologia"], "versao": 2 }), "area_desconhecida"),
    ] {
        assert_eq!(codigo(&gerencia(&b, "PUT", "/areas", corpo).await), (422, codigo_certo));
    }
    // Guardar de novo o que já está não vira passo no histórico.
    let antes = conta(&b, "select count(*) from auditoria").await;
    let (st, v) = gerencia(&b, "PUT", "/areas", json!({ "areas": ["veterinaria"], "versao": 2 })).await;
    assert_eq!((st, &v["versao"], &v["ligou"]), (S::OK, &json!(2), &json!([])));
    assert_eq!(conta(&b, "select count(*) from auditoria").await, antes);
    // A outra casa não viu nada disso.
    assert_eq!(b.pede(1, Gerencia, "GET", "/areas", None).await.1["versao"], 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn area_de_cada_um_vem_do_conselho_ou_da_gerencia(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].profissional;
    sqlx::query("update profissionais set conselho = 'CREFITO 3 1234' where id = $1")
        .bind(p)
        .execute(&b.dono)
        .await
        .unwrap();
    let minha = async || certo(&b, "GET", "/areas", json!({})).await["minha"].clone();
    assert_eq!(minha().await, "fisioterapia");
    gerencia(&b, "PUT", "/areas", json!({ "areas": ["terapia_ocupacional"], "versao": 0 })).await;
    assert_eq!(minha().await, "terapia_ocupacional", "o conselho serve a duas, e a clínica desempata");

    let rota = format!("/profissionais/{p}/area");
    assert_eq!(gerencia(&b, "PUT", &rota, json!({ "area": "podologia" })).await.0, S::NO_CONTENT);
    assert_eq!(minha().await, "podologia");
    let (_, v) = gerencia(&b, "GET", "/areas", json!({})).await;
    let dela = v["profissionais"].as_array().unwrap().iter().find(|x| x["id"] == json!(p)).unwrap();
    assert_eq!((&dela["area"], &dela["dita"]), (&json!("podologia"), &json!(true)), "{v}");
    assert!(certo(&b, "GET", "/areas", json!({})).await.get("profissionais").is_none());
    assert_eq!(gerencia(&b, "PUT", &rota, json!({ "area": null })).await.0, S::NO_CONTENT);
    assert_eq!(minha().await, "terapia_ocupacional");
    assert_eq!(codigo(&gerencia(&b, "PUT", &rota, json!({ "area": "x" })).await), (422, "area_desconhecida"));
}

/// Desfazer a escolha da clínica mexe também nos módulos, que têm dono em outra área: aqui vai só a parte daqui.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn escolha_volta_atras(dono: PgPool) {
    let b = banca(dono).await;
    let (_, previa) =
        b.vai_e_volta(Gerencia, "PUT", "/areas", json!({ "areas": ["fono"], "versao": 0 })).await;
    assert!(previa["volta"].to_string().contains("não ter área"), "{previa}");
    gerencia(&b, "PUT", "/areas", json!({ "areas": ["fono"], "versao": 0 })).await;
    let (_, v) = gerencia(&b, "GET", "/areas", json!({})).await;
    let (_, previa) = b
        .vai_e_volta(Gerencia, "PUT", "/areas", json!({ "areas": ["podologia"], "versao": v["versao"] }))
        .await;
    assert!(previa["volta"].to_string().contains("onoaudiologia"), "{previa}");
    // A tabela de quem atende tem dono em outra área, que dá a frase: aqui vai só a volta.
    let rota = format!("/profissionais/{}/area", b.casas[0].profissional);
    assert_eq!(gerencia(&b, "PUT", &rota, json!({ "area": "podologia" })).await.0, S::NO_CONTENT);
    let area = async || certo(&b, "GET", "/areas", json!({})).await["minha"].clone();
    assert_eq!(area().await, "podologia");
    let (st, r) = b.volta(0, Gerencia, b.passo(0).await, "desfazer").await;
    assert_eq!(st, S::OK, "{r}");
    assert_ne!(area().await, "podologia");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_o_plano_nao_leva_fica_de_fora_e_e_dito(dono: PgPool) {
    let b = apoio::Banca::com_motor(dono, areas::rotas(), areas::area()).await;
    sqlx::query(
        "insert into recursos_clinica (clinica_id, modulo, estado) values ($1, 'nota_sigilosa', 'fora')",
    )
    .bind(b.casas[0].id)
    .execute(&b.dono)
    .await
    .unwrap();
    b.app.esquece_modulos(b.casas[0].id).await;
    let (st, v) = gerencia(&b, "PUT", "/areas", json!({ "areas": ["psicologia"], "versao": 0 })).await;
    assert_eq!((st, &v["fora"]), (S::OK, &json!(["nota_sigilosa"])), "{v}");
    assert!(!v["ligou"].to_string().contains("nota_sigilosa"), "{v}");
    let ligados = conta(&b, "select count(*) from modulos_clinica where modulo = 'nota_sigilosa'").await;
    assert_eq!(ligados, 0, "nem guardado como ligado: voltaria sozinho quando o plano mudasse");
    let rota = format!("/pacientes/{}/sigilosas", b.casas[0].paciente);
    recusa(&b, "GET", &rota, json!({}), (403, "modulo_desligado")).await;
}
