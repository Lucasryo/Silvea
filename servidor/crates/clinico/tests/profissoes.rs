//! Clínica de duas profissões: o prontuário de uma não existe para a outra. Alergia é de todos, e quem não atende
//! continua vendo o que a permissão dá.
#![allow(clippy::unwrap_used, clippy::panic)]
mod comum;
use apoio::PIN;
use axum::http::StatusCode as S;
use comum::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn tipos(v: &Value) -> Vec<&str> {
    v["itens"].as_array().unwrap().iter().map(|i| i["tipo"].as_str().unwrap()).collect()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_prontuario_e_de_cada_profissao(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let (_, token) = b.duas_profissoes("medica", "odonto").await;
    let ela = async |m: &str, r: &str, corpo: Value| {
        b.pede_com("lumiar", Some(&token), m, r, (m != "GET").then_some(corpo)).await
    };
    let consulta = encerrado(&b).await;
    let remedio = json!({ "medicamento_id": med(2), "nome": "Paracetamol 500 mg", "dose": 1, "unidade": "comprimido",
        "vezes": 3, "dias": 5, "quantidade": 15 });
    let (st, r) = medica(&b, "POST", "/receitas", json!({ "paciente_id": p, "itens": [remedio] })).await;
    assert_eq!(st, S::CREATED, "{r}");
    let receita = r["id"].as_str().unwrap().to_owned();
    let alergia = json!({ "substancia": "Látex", "gravidade": "grave" });
    assert_eq!(medica(&b, "POST", &format!("/pacientes/{p}/alergias"), alergia).await.0, S::CREATED);

    // A dentista: nada do que a médica escreveu, nem a prova de que existe.
    let linha = format!("/pacientes/{p}/linha");
    let (_, v) = ela("GET", &linha, json!({})).await;
    assert!(tipos(&v).is_empty(), "{v}");
    let antes = b.foto(0).await;
    for (m, rota, corpo) in [
        ("GET", format!("/atendimentos/{consulta}"), json!({})),
        ("GET", format!("/atendimentos/{consulta}/papel"), json!({})),
        ("POST", format!("/atendimentos/{consulta}/adendos"), json!({ "texto": "Complemento", "pin": PIN })),
        (
            "POST",
            format!("/atendimentos/{consulta}/engano"),
            json!({ "versao": 3, "motivo": "Era de outra pessoa", "pin": PIN }),
        ),
        ("GET", format!("/receitas/{receita}"), json!({})),
        ("GET", format!("/receitas/{receita}/papel"), json!({})),
        ("POST", "/receitas".into(), json!({ "paciente_id": p, "atendimento_id": consulta, "itens": [] })),
    ] {
        let r = ela(m, &rota, corpo).await;
        assert_eq!(codigo(&r), (404, "nao_encontrado"), "{m} {rota}: {}", r.1);
    }
    assert_eq!(b.foto(0).await, antes);
    // Alergia protege a pessoa em qualquer cadeira.
    let (_, v) = ela("GET", &format!("/pacientes/{p}/alergias"), json!({})).await;
    assert_eq!(v["itens"][0]["substancia"], "Látex");

    // O dela aparece para ela, e não para a médica.
    let (st, a) = ela("POST", "/atendimentos", json!({ "paciente_id": p })).await;
    assert_eq!(st, S::CREATED, "{a}");
    assert_eq!(tipos(&ela("GET", &linha, json!({})).await.1), ["atendimento"]);
    let dela = format!("/atendimentos/{}", a["id"].as_str().unwrap());
    assert_eq!(codigo(&medica(&b, "GET", &dela, json!({})).await), (404, "nao_encontrado"));
    assert_eq!(tipos(&medica(&b, "GET", &linha, json!({})).await.1), ["receita", "atendimento"]);

    // A enfermagem e quem mais lê sem atender veem as duas.
    let (_, v) = b.pede(0, Enfermagem, "GET", &linha, None).await;
    assert_eq!(tipos(&v), ["atendimento", "receita", "atendimento"]);
    assert_eq!(b.pede(0, Enfermagem, "GET", &dela, None).await.0, S::OK);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn colega_da_mesma_profissao_continua_lendo(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let consulta = encerrado(&b).await;
    let (_, token) = colega(&b).await;
    // Clínica de uma profissão só, e depois a mesma dupla numa clínica de duas.
    for duas in [false, true] {
        if duas {
            b.atende(&["medica", "odonto"]).await;
            sqlx::query("update profissionais set area = 'medica' where clinica_id = $1")
                .bind(b.casas[0].id)
                .execute(&b.dono)
                .await
                .unwrap();
            b.app.esquece(b.casas[0].id).await;
        }
        let r = b.pede_com("lumiar", Some(&token), "GET", &format!("/atendimentos/{consulta}"), None).await;
        assert_eq!(r.0, S::OK, "{}", r.1);
        let r = b.pede_com("lumiar", Some(&token), "GET", &format!("/pacientes/{p}/linha"), None).await;
        assert_eq!(tipos(&r.1), ["atendimento"]);
    }
}

/// Alergia é de quem cuida, em toda profissão, e da enfermagem. Quem só recebe não registra nem lê.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_e_de_quem_cuida(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let rota = format!("/pacientes/{p}/alergias");
    let (_, token) = b.duas_profissoes("medica", "fisioterapia").await;
    assert_eq!(
        b.pede(0, Enfermagem, "POST", &format!("{rota}/nenhuma"), Some(json!({}))).await.0,
        S::NO_CONTENT
    );
    let nova = |s: &str| Some(json!({ "substancia": s, "gravidade": "grave" }));
    let r = b.pede_com("lumiar", Some(&token), "POST", &rota, nova("Látex")).await;
    assert_eq!(r.0, S::CREATED, "{}", r.1);
    let (st, v) = b.pede(0, Enfermagem, "POST", &rota, nova("Dipirona")).await;
    assert_eq!(st, S::CREATED, "{v}");
    let tira = format!("{rota}/{}/retirar", v["id"].as_str().unwrap());
    // As três rotas: sem o papel, 403. Da clínica vizinha, a pessoa não existe. E nada muda.
    let antes = b.foto(0).await;
    let motivo = || Some(json!({ "motivo": "Era enjoo" }));
    for (r, corpo) in
        [(rota.clone(), nova("Iodo")), (format!("{rota}/nenhuma"), Some(json!({}))), (tira.clone(), motivo())]
    {
        for c in [Recepcao, Gerencia, Financeiro] {
            assert_eq!(
                codigo(&b.pede(0, c, "POST", &r, corpo.clone()).await),
                (403, "sem_acesso"),
                "{c:?} {r}"
            );
        }
        for c in [Enfermagem, Profissional] {
            let v = b.pede(1, c, "POST", &r, corpo.clone()).await;
            assert_eq!(codigo(&v), (404, "nao_encontrado"), "{c:?} {r}");
        }
    }
    assert_eq!(b.foto(0).await, antes);
    let r = b.pede(0, Enfermagem, "POST", &tira, Some(json!({ "motivo": "Era enjoo" }))).await;
    assert_eq!(r.0, S::NO_CONTENT, "{}", r.1);
    for c in [Recepcao, Financeiro] {
        assert_eq!(codigo(&b.pede(0, c, "GET", &rota, None).await), (403, "sem_acesso"));
    }
}

/// Quem abre pela ficha abre o horário de hoje, e o que ficou aberto está sempre à mão.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn abrir_pela_ficha_liga_ao_horario_de_hoje(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let horario = compromisso(&b, 0, c.profissional, "confirmado").await;
    let (st, a) =
        medica(&b, "POST", "/atendimentos", json!({ "paciente_id": c.paciente, "pergunta": true })).await;
    assert_eq!((st, &a["compromisso_id"]), (S::CREATED, &json!(horario)), "{a}");
    let como = async || -> String {
        sqlx::query_scalar("select situacao from compromissos where id = $1")
            .bind(horario)
            .fetch_one(&b.dono)
            .await
            .unwrap()
    };
    assert_eq!(como().await, "atendimento");
    // O aberto continua, sem pergunta e sem outra folha.
    let (st, de_novo) =
        medica(&b, "POST", "/atendimentos", json!({ "paciente_id": c.paciente, "pergunta": true })).await;
    assert_eq!((st, &de_novo["id"]), (S::OK, &a["id"]), "{de_novo}");
    let (_, v) = medica(&b, "GET", "/atendimentos/abertos", json!({})).await;
    assert_eq!(
        (v["itens"].as_array().unwrap().len(), &v["itens"][0]["compromisso_id"]),
        (1, &json!(horario)),
        "{v}"
    );
    for quem in [Recepcao, Financeiro, Enfermagem] {
        assert_eq!(codigo(&b.pede(0, quem, "GET", "/atendimentos/abertos", None).await), (403, "sem_acesso"));
    }
    assert_eq!(b.pede(1, Profissional, "GET", "/atendimentos/abertos", None).await.1["itens"], json!([]));

    let id = a["id"].as_str().unwrap();
    let (st, r) = medica(
        &b,
        "PUT",
        &format!("/atendimentos/{id}/rascunho"),
        json!({ "versao": a["versao"], "texto": TEXTO }),
    )
    .await;
    assert_eq!(st, S::OK, "{r}");
    // A pessoa é da colega nesta hora: pergunta antes, e quem confirma abre a sua.
    let (_, token) = colega(&b).await;
    let ela =
        async |corpo: Value| b.pede_com("lumiar", Some(&token), "POST", "/atendimentos", Some(corpo)).await;
    let antes = b.foto(0).await;
    assert_eq!(
        codigo(&ela(json!({ "paciente_id": c.paciente, "pergunta": true })).await),
        (409, "com_colega")
    );
    assert_eq!(b.foto(0).await, antes);

    let (st, r) = medica(
        &b,
        "POST",
        &format!("/atendimentos/{id}/encerrar"),
        json!({ "versao": r["versao"], "pin": PIN }),
    )
    .await;
    assert_eq!(st, S::OK, "{r}");
    let r = medica(&b, "POST", "/atendimentos", json!({ "paciente_id": c.paciente, "pergunta": true })).await;
    assert_eq!(codigo(&r), (409, "ja_atendeu_hoje"), "{}", r.1);
    let (st, r) = medica(&b, "POST", "/atendimentos", json!({ "paciente_id": c.paciente })).await;
    assert_eq!((st, &r["compromisso_id"]), (S::CREATED, &json!(null)), "{r}");
}

/// Era a pessoa errada: o horário dela volta a ser o que era, confirmado ou não.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn paciente_errado_devolve_a_confirmacao(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    for era in ["confirmado", "marcado"] {
        let horario = compromisso(&b, 0, c.profissional, era).await;
        let outra: Uuid = sqlx::query_scalar("insert into pacientes (clinica_id, id, nome) values ($1, gen_random_uuid(), 'Rosa Lima') returning id")
            .bind(c.id).fetch_one(&b.dono).await.unwrap();
        let (st, a) = medica(&b, "POST", "/atendimentos", json!({ "compromisso_id": horario })).await;
        assert_eq!(st, S::CREATED, "{a}");
        let r = medica(
            &b,
            "POST",
            &format!("/atendimentos/{}/mover", a["id"].as_str().unwrap()),
            json!({ "versao": a["versao"], "paciente_id": outra, "motivo": "Abri a ficha errada" }),
        )
        .await;
        assert_eq!(r.0, S::OK, "{}", r.1);
        let volta: String = sqlx::query_scalar("select situacao from compromissos where id = $1")
            .bind(horario)
            .fetch_one(&b.dono)
            .await
            .unwrap();
        assert_eq!(volta, era);
        sqlx::query("update compromissos set situacao = 'cancelado' where id = $1")
            .bind(horario)
            .execute(&b.dono)
            .await
            .unwrap();
    }
}
