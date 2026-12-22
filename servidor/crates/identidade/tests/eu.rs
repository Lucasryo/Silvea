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

/// A trava da tela: confere a pessoa da sessão, e mais ninguém.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn destrava_a_tela(dono: PgPool) {
    let b = banca(dono).await;
    let r = Cargo::Recepcao;
    let confere = async |casa: usize, c: Cargo, corpo: Value| {
        let (st, v) = b.pede(casa, c, "POST", "/eu/conferir", Some(corpo)).await;
        (st.as_u16(), codigo(&v).to_owned())
    };
    let certo = (204, String::new());
    assert_eq!(confere(0, r, json!({ "pin": apoio::PIN })).await, certo);
    assert_eq!(confere(0, r, json!({ "senha": "senha de antes" })).await, certo);
    for ruim in [json!({}), json!({ "pin": apoio::PIN, "senha": "senha de antes" })] {
        assert_eq!(confere(0, r, ruim).await, (422, "pedido_invalido".into()));
    }
    assert_eq!(
        b.pede_com("lumiar", None, "POST", "/eu/conferir", Some(json!({ "pin": apoio::PIN }))).await.0,
        S::UNAUTHORIZED
    );
    // A sessão de uma clínica não vale no endereço da outra.
    let token = &b.casas[0].pessoas[&r].token;
    assert_eq!(
        b.pede_com("aroeira", Some(token), "POST", "/eu/conferir", Some(json!({ "pin": apoio::PIN })))
            .await
            .0,
        S::UNAUTHORIZED
    );

    // Acertar zera a conta: quatro erros e um acerto, duas vezes, não prendem.
    for (campo, bom, erro) in [("pin", apoio::PIN, "pin_errado"), ("senha", "senha de antes", "senha_errada")]
    {
        for _ in 0..2 {
            for _ in 0..4 {
                assert_eq!(confere(0, r, json!({ (campo): "0000" })).await, (422, erro.into()));
            }
            assert_eq!(confere(0, r, json!({ (campo): bom })).await, certo);
        }
        for _ in 0..5 {
            assert_eq!(confere(0, r, json!({ (campo): "0000" })).await, (422, erro.into()));
        }
        assert_eq!(confere(0, r, json!({ (campo): bom })).await, (429, "muitas_tentativas".into()));
        // Preso é a pessoa: a colega e a vizinha seguem.
        assert_eq!(confere(0, Cargo::Financeiro, json!({ (campo): bom })).await, certo);
        assert_eq!(confere(1, r, json!({ (campo): bom })).await, certo);
    }
    sqlx::query("update usuarios set pin_hash = null").execute(&b.dono).await.unwrap();
    assert_eq!(confere(1, r, json!({ "pin": "1111" })).await, (422, "sem_pin".into()));
}
