#![allow(clippy::unwrap_used)]
use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id, senha, sessao::novo_token};
use serde_json::{Value, json};
use sqlx::PgPool;

fn codigo(v: &Value) -> &str {
    v["erro"]["codigo"].as_str().unwrap_or("")
}
async fn banca(dono: PgPool) -> Banca {
    let b =
        Banca::com_motor(dono, identidade::rotas().merge(identidade::rota_de_entrar()), identidade::area())
            .await;
    let h = senha::embaralha("senha de antes".into()).await.unwrap();
    sqlx::query("update usuarios set senha_hash = $1").bind(h).execute(&b.dono).await.unwrap();
    b
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn troca_o_pin(dono: PgPool) {
    let b = banca(dono).await;
    let pin = async |senha: &str, pin: &str| {
        let (st, v) = b
            .pede(0, Cargo::Profissional, "PUT", "/eu/pin", Some(json!({ "senha": senha, "pin": pin })))
            .await;
        (st, codigo(&v).to_owned())
    };
    for errado in ["123", "1234567", "12a4", "１２３４"] {
        assert_eq!(pin("senha de antes", errado).await, (S::UNPROCESSABLE_ENTITY, "pin_invalido".into()));
    }
    assert_eq!(pin("outra senha", "8642").await, (S::UNPROCESSABLE_ENTITY, "senha_errada".into()));
    assert_eq!(pin("senha de antes", "8642").await.0, S::NO_CONTENT);
    let guardado: String = sqlx::query_scalar("select pin_hash from usuarios where id = $1")
        .bind(b.casas[0].pessoas[&Cargo::Profissional].id)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert!(senha::confere("8642".into(), Some(guardado)).await.unwrap());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn troca_a_senha_e_fecha_as_outras_sessoes(dono: PgPool) {
    let b = banca(dono).await;
    let casa = &b.casas[0];
    let (outra, resumo) = novo_token().unwrap();
    sqlx::query("insert into sessoes (clinica_id, token_hash, usuario_id, expira_em) values ($1, $2, $3, now() + interval '1 hour')")
        .bind(casa.id).bind(resumo.as_slice()).bind(casa.pessoas[&Cargo::Recepcao].id).execute(&b.dono).await.unwrap();
    assert_eq!(b.pede_com("lumiar", Some(&outra), "GET", "/eu", None).await.0, S::OK);

    let troca = async |atual: &str, nova: &str| {
        let (st, v) = b
            .pede(0, Cargo::Recepcao, "PUT", "/eu/senha", Some(json!({ "atual": atual, "nova": nova })))
            .await;
        (st, codigo(&v).to_owned())
    };
    assert_eq!(troca("senha de antes", "curta").await.1, "senha_fraca");
    assert_eq!(troca("senha de antes", "senha de antes").await.1, "senha_igual");
    assert_eq!(troca("errada", "senha de agora").await.1, "senha_errada");
    assert_eq!(troca("senha de antes", "senha de agora").await.0, S::NO_CONTENT);
    assert_eq!(b.pede_com("lumiar", Some(&outra), "GET", "/eu", None).await.0, S::UNAUTHORIZED);
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.0, S::OK, "quem trocou continua dentro");
    // Com a sessão na mão, tentar a senha sem parar também prende.
    for _ in 0..5 {
        assert_eq!(troca("chute", "senha de amanhã").await.1, "senha_errada");
    }
    assert_eq!(troca("senha de agora", "senha de amanhã").await.0, S::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn historico_em_paginas_filtros_e_vizinho(dono: PgPool) {
    let b = banca(dono).await;
    let casa = &b.casas[0];
    let (g, alvo) = (casa.pessoas[&Cargo::Gerencia].id, novo_id());
    for i in 0..120 {
        sqlx::query("insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) values ($1, $2, $3, 'teste', 'nada', $4)")
            .bind(casa.id).bind(novo_id()).bind((i % 2 == 0).then_some(g)).bind((i % 10 == 0).then_some(alvo))
            .execute(&b.dono).await.unwrap();
    }
    let (mut cursor, mut vistos, mut paginas) = (String::new(), std::collections::BTreeSet::new(), 0);
    loop {
        let (st, l) = b.pede(0, Cargo::Gerencia, "GET", &format!("/auditoria{cursor}"), None).await;
        assert_eq!(st, S::OK);
        vistos.extend(l["itens"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().to_owned()));
        paginas += 1;
        match l["cursor"].as_str() {
            Some(c) => cursor = format!("?cursor={c}"),
            None => break,
        }
    }
    assert_eq!((vistos.len(), paginas), (120, 3));
    let conta = async |f: String| {
        b.pede(0, Cargo::Gerencia, "GET", &f, None).await.1["itens"].as_array().unwrap().len()
    };
    assert_eq!(conta(format!("/auditoria?alvo_id={alvo}")).await, 12);
    assert_eq!(conta(format!("/auditoria?alvo_id={alvo}&usuario_id={g}")).await, 12);
    assert_eq!(conta(format!("/auditoria?usuario_id={}", novo_id())).await, 0);
    assert_eq!(
        b.pede(1, Cargo::Gerencia, "GET", &format!("/auditoria?alvo_id={alvo}"), None).await.1["itens"],
        json!([])
    );
    assert_eq!(
        b.pede(0, Cargo::Gerencia, "GET", "/auditoria?cursor=nada", None).await.0,
        S::UNPROCESSABLE_ENTITY
    );
    for c in [Cargo::Recepcao, Cargo::Profissional, Cargo::Enfermagem, Cargo::Financeiro] {
        assert_eq!(b.pede(0, c, "GET", "/auditoria", None).await.0, S::FORBIDDEN);
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn eu_diz_o_que_falta_para_assinar(dono: PgPool) {
    let b = banca(dono).await;
    let falta = async |c: Cargo| {
        let u = b.pede(0, c, "GET", "/eu", None).await.1["usuario"].clone();
        (u["tem_pin"].clone(), u["tem_conselho"].clone())
    };
    assert_eq!(falta(Cargo::Recepcao).await, (json!(true), Value::Null), "quem não atende não tem conselho");
    sqlx::query("update profissionais set conselho = null").execute(&b.dono).await.unwrap();
    sqlx::query("update usuarios set pin_hash = null").execute(&b.dono).await.unwrap();
    assert_eq!(falta(Cargo::Profissional).await, (json!(false), json!(false)));
    sqlx::query("update profissionais set conselho = 'CRM 123456 SP'").execute(&b.dono).await.unwrap();
    assert_eq!(falta(Cargo::Profissional).await.1, json!(true));
}
