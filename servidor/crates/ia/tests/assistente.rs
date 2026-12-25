//! As conversas do Assistente, com banco de verdade. Aqui a IA nem existe: guardar conversa não depende dela.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use apoio::Banca;
use axum::http::StatusCode;
use ia::Ia;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const R: Cargo = Cargo::Recepcao;

async fn banca(dono: PgPool) -> Banca {
    Banca::nova(dono, ia::rotas(Ia::nova(None, None))).await
}
fn fala(quem: &str, texto: &str) -> Value {
    json!({ "id": novo_id(), "quem": quem, "conteudo": { "texto": texto } })
}
fn corpo(titulo: &str, falas: &[Value]) -> Option<Value> {
    Some(json!({ "titulo": titulo, "falas": falas }))
}
async fn conta(b: &Banca, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&b.dono).await.unwrap()
}
async fn manda(b: &Banca, id: Uuid, titulo: &str, falas: &[Value]) -> (StatusCode, Value) {
    b.pede(0, R, "POST", &format!("/assistente/conversas/{id}/falas"), corpo(titulo, falas)).await
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn guarda_na_ordem_troca_o_cartao_e_repete_sem_duplicar(dono: PgPool) {
    let b = banca(dono).await;
    let id = novo_id();
    let rota = format!("/assistente/conversas/{id}");
    let (a, mut c) = (fala("pessoa", "marca o Lucas dia 18/10"), fala("silvea", "Confirma?"));
    let (st, v) = manda(&b, id, "  Marcar o Lucas ", &[a.clone(), c.clone()]).await;
    assert_eq!(
        (st, v["titulo"].as_str(), v["id"].as_str()),
        (StatusCode::OK, Some("Marcar o Lucas"), Some(&*id.to_string())),
        "{v}"
    );
    // A resposta se perdeu e a tela manda de novo, com o cartão já em outro estado e mais uma fala.
    c["conteudo"] = json!({ "texto": "Feito.", "passo": { "faz": "marcar", "feito": true } });
    let d = fala("pessoa", "obrigada");
    for _ in 0..2 {
        assert_eq!(manda(&b, id, "Lucas", &[d.clone(), c.clone(), a.clone()]).await.0, StatusCode::OK);
    }
    let (st, v) = b.pede(0, R, "GET", &rota, None).await;
    assert_eq!((st, v["titulo"].as_str()), (StatusCode::OK, Some("Lucas")));
    let falas = v["falas"].as_array().unwrap();
    assert_eq!(falas.len(), 3, "{v}");
    for (f, certa) in falas.iter().zip([&a, &c, &d]) {
        assert_eq!(
            (&f["id"], &f["quem"], &f["conteudo"]),
            (&certa["id"], &certa["quem"], &certa["conteudo"])
        );
        assert!(f["criado_em"].is_string());
    }
    // Guardar conversa não enche o histórico da clínica nem vira passo de desfazer.
    assert_eq!(conta(&b, "select count(*) from auditoria").await, 0);
    assert_eq!(conta(&b, "select count(*) from passo_linhas").await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lista_por_paginas_da_mais_recente(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::query(
        "insert into assistente_conversas (clinica_id, id, usuario_id, titulo, mexido_em) \
         select $1, gen_random_uuid(), $2, 'c' || i, now() - make_interval(mins => i / 2) from generate_series(1, 120) i",
    )
    .bind(b.casas[0].id)
    .bind(b.casas[0].pessoas[&R].id)
    .execute(&b.dono)
    .await
    .unwrap();
    let (mut vistas, mut rota) = (vec![], "/assistente/conversas".to_owned());
    loop {
        let (st, v) = b.pede(0, R, "GET", &rota, None).await;
        assert_eq!(st, StatusCode::OK, "{v}");
        vistas.extend(v["itens"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_owned()));
        let Some(c) = v["cursor"].as_str() else { break };
        // A última da página sobe no meio da leitura: a próxima não repete nem pula.
        let ultima: Uuid = vistas.last().unwrap().parse().unwrap();
        manda(&b, ultima, "subiu", &[fala("pessoa", "oi")]).await;
        rota = format!("/assistente/conversas?cursor={c}");
    }
    assert_eq!(vistas.len(), 120);
    vistas.sort_unstable();
    vistas.dedup();
    assert_eq!(vistas.len(), 120);
    let (_, v) = b.pede(0, R, "GET", "/assistente/conversas", None).await;
    assert_eq!(v["itens"][0]["titulo"], "subiu");
    let (st, _) = b.pede(0, R, "GET", "/assistente/conversas?cursor=xx", None).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vizinho_colega_e_gerencia_nao_entram(dono: PgPool) {
    let b = banca(dono).await;
    let id = novo_id();
    let rota = format!("/assistente/conversas/{id}");
    let a = fala("pessoa", "segredo da recepção");
    manda(&b, id, "Minha", std::slice::from_ref(&a)).await;
    for (n, quem) in [(0, Cargo::Gerencia), (0, Cargo::Profissional), (1, R), (1, Cargo::Gerencia)] {
        assert_eq!(b.pede(n, quem, "GET", &rota, None).await.0, StatusCode::NOT_FOUND, "{n}");
        assert_eq!(b.pede(n, quem, "DELETE", &rota, None).await.0, StatusCode::NOT_FOUND, "{n}");
        assert_eq!(b.pede(n, quem, "POST", &format!("{rota}/voltar"), None).await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            b.pede(n, quem, "GET", "/assistente/conversas", None).await.1,
            json!({ "itens": [], "cursor": null })
        );
    }
    let mut torta = a.clone();
    torta["conteudo"] = json!({ "texto": "trocado" });
    // Colega: o número já é de outra pessoa. Vizinho: nasce uma conversa dele, na clínica dele, e a daqui não muda.
    for (n, quem, st) in [
        (0, Cargo::Gerencia, StatusCode::NOT_FOUND),
        (1, R, StatusCode::OK),
        (1, Cargo::Gerencia, StatusCode::NOT_FOUND),
    ] {
        let r = b.pede(n, quem, "POST", &format!("{rota}/falas"), corpo("Tomada", &[torta.clone()])).await;
        assert_eq!(r.0, st, "{n} {}", r.1);
    }
    let v = b.pede(0, R, "GET", &rota, None).await.1;
    assert_eq!((v["titulo"].as_str(), &v["falas"][0]["conteudo"]), (Some("Minha"), &a["conteudo"]));
    assert_eq!(v["falas"].as_array().unwrap().len(), 1);
    // Sem entrar, nada.
    assert_eq!(b.pede_com("lumiar", None, "GET", &rota, None).await.0, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn limites_dizem_o_que_houve(dono: PgPool) {
    let b = banca(dono).await;
    let muitas = |n: usize| (0..n).map(|_| fala("pessoa", "x")).collect::<Vec<_>>();
    let mut sem_objeto = fala("pessoa", "x");
    sem_objeto["conteudo"] = json!("texto");
    let igual = fala("pessoa", "x");
    // 16 KB certos: `{"texto":""}` são 12.
    let (cabe, passa) = ("a".repeat(16 * 1024 - 12), "a".repeat(16 * 1024 - 11));
    for (titulo, falas, codigo) in [
        ("t", muitas(21), "falas_demais"),
        ("t", vec![], "falas_demais"),
        ("  ", muitas(1), "titulo_invalido"),
        (&"é".repeat(81), muitas(1), "titulo_invalido"),
        ("t", vec![fala("pessoa", &passa)], "fala_longa"),
        ("t", vec![fala("outro", "x")], "pedido_invalido"),
        ("t", vec![sem_objeto], "pedido_invalido"),
        ("t", vec![igual.clone(), igual], "pedido_invalido"),
    ] {
        let (st, v) = manda(&b, novo_id(), titulo, &falas).await;
        assert_eq!(
            (st, v["erro"]["codigo"].as_str()),
            (StatusCode::UNPROCESSABLE_ENTITY, Some(codigo)),
            "{v}"
        );
        assert!(v["erro"]["mensagem"].as_str().unwrap().len() > 10);
    }
    assert_eq!(conta(&b, "select count(*) from assistente_conversas").await, 0);

    let id = novo_id();
    assert_eq!(manda(&b, id, &"é".repeat(80), &[fala("pessoa", &cabe)]).await.0, StatusCode::OK);
    for _ in 0..19 {
        assert_eq!(manda(&b, id, "t", &muitas(20)).await.0, StatusCode::OK);
    }
    let ultimas = muitas(19);
    assert_eq!(manda(&b, id, "t", &ultimas).await.0, StatusCode::OK);
    // Cheia não aceita mais uma, mas o cartão que já está nela ainda muda.
    let (st, v) = manda(&b, id, "não", &muitas(1)).await;
    assert_eq!((st, v["erro"]["codigo"].as_str()), (StatusCode::CONFLICT, Some("conversa_cheia")));
    assert_eq!(manda(&b, id, "t", &ultimas).await.0, StatusCode::OK);
    assert_eq!(conta(&b, "select count(*) from assistente_falas").await, 400);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn apaga_volta_e_some_no_prazo(dono: PgPool) {
    let b = banca(dono).await;
    let limpa = async || {
        sqlx::query_scalar::<_, i64>("select apaga_conversas_do_assistente()")
            .fetch_one(&b.app.banco)
            .await
            .unwrap()
    };
    let anda = async |id: Uuid, dias: i32| {
        sqlx::query(
            "update assistente_conversas set mexido_em = mexido_em - make_interval(days => $2), \
               some_em = some_em - make_interval(days => $2), apagada_em = apagada_em - make_interval(days => $2) where id = $1",
        )
        .bind(id)
        .bind(dias)
        .execute(&b.dono)
        .await
        .unwrap();
    };
    let ids: [Uuid; 3] = std::array::from_fn(|_| novo_id());
    for id in ids {
        manda(&b, id, "Conversa", &[fala("pessoa", "oi")]).await;
    }
    let rota = |id: Uuid| format!("/assistente/conversas/{id}");
    let le = async |id: Uuid| b.pede(0, R, "GET", &rota(id), None).await.0;

    // Apagar duas vezes é o mesmo que uma, e apagada ninguém lê nem escreve.
    for _ in 0..2 {
        assert_eq!(b.pede(0, R, "DELETE", &rota(ids[0]), None).await.0, StatusCode::NO_CONTENT);
    }
    assert_eq!(le(ids[0]).await, StatusCode::NOT_FOUND);
    assert_eq!(manda(&b, ids[0], "x", &[fala("pessoa", "oi")]).await.0, StatusCode::NOT_FOUND);
    let l = b.pede(0, R, "GET", "/assistente/conversas", None).await.1;
    assert_eq!(l["itens"].as_array().unwrap().len(), 2);

    // Seis dias depois ainda volta, inteira. Voltou, vale o prazo comprido de novo.
    anda(ids[0], 6).await;
    assert_eq!(limpa().await, 0);
    let (st, v) = b.pede(0, R, "POST", &format!("{}/voltar", rota(ids[0])), None).await;
    assert_eq!((st, v["titulo"].as_str()), (StatusCode::OK, Some("Conversa")));
    assert_eq!(le(ids[0]).await, StatusCode::OK);
    anda(ids[0], 83).await;
    assert_eq!(limpa().await, 0);

    // Apagada há mais de sete dias, some de vez, com as falas.
    b.pede(0, R, "DELETE", &rota(ids[1]), None).await;
    anda(ids[1], 8).await;
    assert_eq!(limpa().await, 1);
    assert_eq!(
        b.pede(0, R, "POST", &format!("{}/voltar", rota(ids[1])), None).await.0,
        StatusCode::NOT_FOUND
    );
    // Parada há mais de noventa dias, também. Quem continuou a dela ganha prazo novo.
    anda(ids[0], 2).await;
    anda(ids[2], 89).await;
    manda(&b, ids[2], "Conversa", &[fala("pessoa", "voltei")]).await;
    anda(ids[2], 5).await;
    assert_eq!(limpa().await, 1);
    assert_eq!((le(ids[0]).await, le(ids[2]).await), (StatusCode::NOT_FOUND, StatusCode::OK));
    assert_eq!(conta(&b, "select count(*) from assistente_falas").await, 2);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn modulo_desligado_fecha_tudo(dono: PgPool) {
    let b = banca(dono).await;
    let id = novo_id();
    manda(&b, id, "t", &[fala("pessoa", "oi")]).await;
    // O Assistente é do Faz para mim: sem ele, também não há.
    for modulo in ["assistente", "faz_para_mim"] {
        sqlx::query("delete from modulos_clinica").execute(&b.dono).await.unwrap();
        sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) values ($1, $2, 'desligado')")
            .bind(b.casas[0].id)
            .bind(modulo)
            .execute(&b.dono)
            .await
            .unwrap();
        b.app.esquece_modulos(b.casas[0].id).await;
        let rota = format!("/assistente/conversas/{id}");
        for (m, rota, c) in [
            ("GET", "/assistente/conversas".to_owned(), None),
            ("GET", rota.clone(), None),
            ("DELETE", rota.clone(), None),
            ("POST", format!("{rota}/voltar"), None),
            ("POST", format!("{rota}/falas"), corpo("t", &[fala("pessoa", "oi")])),
        ] {
            let (st, v) = b.pede(0, R, m, &rota, c).await;
            assert_eq!(
                (st, v["erro"]["codigo"].as_str()),
                (StatusCode::FORBIDDEN, Some("modulo_desligado")),
                "{m} {rota}"
            );
        }
    }
}

/// Duas abas falando ao mesmo tempo: entram as duas, uma depois da outra.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn duas_abas_nao_se_atropelam(dono: PgPool) {
    let b = banca(dono).await;
    let id = novo_id();
    let falas: Vec<Value> = (0..4).map(|i| fala("pessoa", &i.to_string())).collect();
    let r = futures_util::future::join_all(falas.iter().map(|f| manda(&b, id, "t", std::slice::from_ref(f))))
        .await;
    assert!(r.iter().all(|r| r.0 == StatusCode::OK), "{r:?}");
    assert_eq!(conta(&b, "select count(distinct n) from assistente_falas").await, 4);
}
