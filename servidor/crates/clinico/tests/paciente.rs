#![allow(clippy::unwrap_used)]
mod comum;

use comum::*;
use nucleo::novo_id;
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn linha_do_tempo_pagina_sem_repetir_nem_pular(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let rota = format!("/pacientes/{}/linha", c.paciente);
    let (st, vazia) = medica(&b, "GET", &rota, Value::Null).await;
    assert_eq!((st.as_u16(), vazia), (200, json!({ "itens": [], "cursor": null })));
    // 40 atendimentos e 25 receitas, vários no mesmo instante.
    sqlx::query(
        "with a as (insert into atendimentos (clinica_id, id, paciente_id, profissional_id, texto, comecou_em, situacao, \
                 encerrado_em, encerrado_por, resumo_hash) \
             select $1, gen_random_uuid(), $2, $3, E'Queixa\n\nDor ' || i, now() - make_interval(days => i / 3), \
                 'encerrado', now(), $1, 'x' from generate_series(1, 40) i) \
         insert into receitas (clinica_id, id, paciente_id, profissional_id, itens, criada_em) \
         select $1, gen_random_uuid(), $2, $3, '[{\"nome\": \"Dipirona\"}, {\"nome\": \"Losartana\"}]', \
             now() - make_interval(days => i / 2) from generate_series(1, 25) i",
    )
    .bind(c.id).bind(c.paciente).bind(c.profissional).execute(&b.dono).await.unwrap();
    let (mut vistos, mut cursor, mut paginas) = (vec![], String::new(), 0);
    loop {
        let (st, r) = medica(&b, "GET", &format!("{rota}?cursor={cursor}"), Value::Null).await;
        assert_eq!(st, 200);
        vistos.extend(r["itens"].as_array().unwrap().clone());
        paginas += 1;
        match r["cursor"].as_str() {
            Some(c) => cursor = c.to_owned(),
            None => break,
        }
    }
    assert_eq!((vistos.len(), paginas), (65, 3));
    let ids: std::collections::HashSet<_> = vistos.iter().map(|v| v["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 65);
    let quando: Vec<&str> = vistos.iter().map(|v| v["quando"].as_str().unwrap()).collect();
    assert!(quando.windows(2).all(|q| q[0] >= q[1]));
    let r = vistos.iter().find(|v| v["tipo"] == "receita").unwrap();
    assert_eq!(
        (&r["resumo"], &r["profissional"]),
        (&json!("Dipirona, Losartana"), &json!("Dra. Marina Falcão"))
    );
    assert!(vistos.iter().any(|v| v["resumo"] == "Dor 1"));
    assert_eq!(codigo(&medica(&b, "GET", &format!("{rota}?cursor=lixo"), Value::Null).await).0, 422);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_registra_uma_vez_e_retira_com_motivo(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/alergias", b.casas[0].paciente);
    let nova = json!({ "id": novo_id(), "substancia": "Penicilina", "gravidade": "grave" });
    let (st, a) = medica(&b, "POST", &rota, nova.clone()).await;
    assert_eq!((st.as_u16(), &a["gravidade"]), (201, &json!("grave")), "{a}");
    assert_eq!(medica(&b, "POST", &rota, nova).await.1["id"], a["id"], "repetir o pedido não duplica");
    let r = medica(&b, "POST", &rota, json!({ "substancia": "PENICILINÁ" })).await;
    assert_eq!(codigo(&r), (409, "alergia_repetida"));
    for c in [json!({ "substancia": " " }), json!({ "substancia": "Iodo", "gravidade": "muita" })] {
        assert_eq!(medica(&b, "POST", &rota, c).await.0, 422);
    }
    let (_, l) = b.pede(0, Enfermagem, "GET", &rota, None).await;
    assert_eq!(l["itens"].as_array().unwrap().len(), 1);
    assert_eq!(l["itens"][0]["conhecida"], Value::Null, "a penicilina a Silvea conhece");
    assert!(pelo_sql(&b, "update alergias set substancia = 'Iodo'").await.contains("não pode ser alterada"));

    let tira = format!("{rota}/{}/retirar", a["id"].as_str().unwrap());
    assert_eq!(codigo(&medica(&b, "POST", &tira, json!({ "motivo": " " })).await), (422, "falta_motivo"));
    assert_eq!(medica(&b, "POST", &tira, json!({ "motivo": "Teste negativo" })).await.0, 204);
    assert_eq!(
        codigo(&medica(&b, "POST", &tira, json!({ "motivo": "De novo" })).await),
        (409, "ja_retirada")
    );
    assert_eq!(
        medica(&b, "GET", &rota, Value::Null).await.1,
        json!({ "itens": [], "perguntada": null, "contadas": [], "escritas": [], "negada_no_texto": null })
    );
    assert_eq!(medica(&b, "POST", &rota, json!({ "substancia": "Penicilina" })).await.0, 201, "pode voltar");
    // O histórico sabe que mexeu, sem dizer em quê.
    let d: Vec<String> = sqlx::query_scalar("select detalhe::text from auditoria where acao like '%alergia'")
        .fetch_all(&b.dono)
        .await
        .unwrap();
    assert!(
        d.len() == 3 && !d.iter().any(|d| d.to_lowercase().contains("penic") || d.contains("negativo")),
        "{d:?}"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_que_a_silvea_nao_reconhece_volta_marcada_na_ficha_e_na_consulta(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let rota = format!("/pacientes/{p}/alergias");
    for s in ["Xaropada da vó", "Dipirona"] {
        assert_eq!(medica(&b, "POST", &rota, json!({ "substancia": s })).await.0, 201);
    }
    let diz =
        |l: &Value| -> Vec<Value> { l.as_array().unwrap().iter().map(|a| a["conhecida"].clone()).collect() };
    let certo = [json!(false), Value::Null];
    assert_eq!(diz(&medica(&b, "GET", &rota, Value::Null).await.1["itens"]), certo);
    let (_, a) = medica(&b, "POST", "/atendimentos", json!({ "paciente_id": p })).await;
    assert_eq!(diz(&a["alergias"]), certo, "{a}");
    let (_, a) =
        medica(&b, "GET", &format!("/atendimentos/{}", a["id"].as_str().unwrap()), Value::Null).await;
    assert_eq!(diz(&a["alergias"]), certo);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn perguntei_e_nao_tem_vale_ate_registrarem_uma(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/alergias", b.casas[0].paciente);
    let nenhuma = format!("{rota}/nenhuma");
    assert_eq!(
        medica(&b, "GET", &rota, Value::Null).await.1,
        json!({ "itens": [], "perguntada": null, "contadas": [], "escritas": [], "negada_no_texto": null })
    );
    assert_eq!(medica(&b, "POST", &nenhuma, Value::Null).await.0, 204);
    let p = medica(&b, "GET", &rota, Value::Null).await.1["perguntada"].clone();
    assert!(p["em"].is_string() && p["por"].is_string(), "{p}");
    // Apareceu uma alergia: a resposta antiga não vale mais, nem depois de retirada.
    let a = medica(&b, "POST", &rota, json!({ "substancia": "Dipirona" })).await.1;
    assert_eq!(medica(&b, "GET", &rota, Value::Null).await.1["perguntada"], Value::Null);
    assert_eq!(codigo(&medica(&b, "POST", &nenhuma, Value::Null).await), (409, "tem_alergia"));
    let tira = format!("{rota}/{}/retirar", a["id"].as_str().unwrap());
    assert_eq!(medica(&b, "POST", &tira, json!({ "motivo": "Teste negativo" })).await.0, 204);
    assert_eq!(medica(&b, "GET", &rota, Value::Null).await.1["perguntada"], Value::Null);
    assert_eq!(medica(&b, "POST", &nenhuma, Value::Null).await.0, 204);
    let vizinho = format!("/pacientes/{}/alergias/nenhuma", b.casas[1].paciente);
    assert_eq!(medica(&b, "POST", &vizinho, Value::Null).await.0, 404);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vizinho_nao_ve_linha_nem_alergia(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}", b.casas[0].paciente);
    let (_, a) = medica(&b, "POST", &format!("{rota}/alergias"), json!({ "substancia": "Iodo" })).await;
    for (m, r, c) in [
        ("GET", "linha".to_owned(), None),
        ("GET", "alergias".into(), None),
        ("POST", "alergias".into(), Some(json!({ "substancia": "Dipirona" }))),
        (
            "POST",
            format!("alergias/{}/retirar", a["id"].as_str().unwrap()),
            Some(json!({ "motivo": "nada" })),
        ),
    ] {
        let r = b.pede(1, Profissional, m, &format!("{rota}/{r}"), c).await;
        assert_eq!(codigo(&r), (404, "nao_encontrado"), "{m}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn frase_da_pessoa_ganha_da_clinica(dono: PgPool) {
    let b = banca(dono).await;
    for (casa, t) in [(0, "da clínica"), (1, "da vizinha")] {
        sqlx::query("insert into frases (clinica_id, id, atalho, texto) values ($1, $2, 'retorno', $3)")
            .bind(b.casas[casa].id)
            .bind(novo_id())
            .bind(t)
            .execute(&b.dono)
            .await
            .unwrap();
    }
    let lista = || async { medica(&b, "GET", "/frases", Value::Null).await.1["itens"].clone() };
    assert_eq!(lista().await, json!([{ "atalho": "retorno", "texto": "da clínica", "minha": false }]));
    for t in ["minha", "minha dois"] {
        assert_eq!(medica(&b, "PUT", "/frases/retorno", json!({ "texto": t })).await.0, 204);
    }
    assert_eq!(lista().await, json!([{ "atalho": "retorno", "texto": "minha dois", "minha": true }]));
    let (_, davi) = colega(&b).await;
    let (_, dele) = b.pede_com("lumiar", Some(&davi), "GET", "/frases", None).await;
    assert_eq!(dele["itens"][0]["texto"], "da clínica");
    assert_eq!(medica(&b, "DELETE", "/frases/retorno", Value::Null).await.0, 204);
    assert_eq!(medica(&b, "DELETE", "/frases/retorno", Value::Null).await.0, 404, "a da clínica fica");
    assert_eq!(lista().await[0]["texto"], "da clínica");
    assert_eq!(
        codigo(&medica(&b, "PUT", "/frases/N%C3%A3o", json!({ "texto": "x" })).await),
        (422, "atalho_invalido")
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ficha_no_papel(dono: PgPool) {
    let b = banca(dono).await;
    let paciente = b.casas[0].paciente;
    let alergias = format!("/pacientes/{paciente}/alergias");
    assert_eq!(medica(&b, "POST", &alergias, json!({ "substancia": "Penicilina" })).await.0, 201);
    let itens = json!([
        { "medicamento_id": med(2), "dose": 1, "vezes": 3, "dias": 5, "quantidade": 15 },
        { "medicamento_id": med(3), "dose": 1, "vezes": 1, "dias": 2, "quantidade": 2 },
    ]);
    let r = medica(&b, "POST", "/receitas", json!({ "paciente_id": paciente, "itens": itens })).await.1;
    let assina = format!("/receitas/{}/assinar", r["id"].as_str().unwrap());
    let r = medica(&b, "POST", &assina, json!({ "versao": 1, "pin": apoio::PIN, "cientes": [] })).await;
    assert_eq!(r.0, 200, "{}", r.1);
    // Três dias depois, um acabou e o outro corre.
    let mut tx = b.dono.begin().await.unwrap();
    sqlx::query("set local session_replication_role = replica").execute(&mut *tx).await.unwrap();
    sqlx::query("update receitas set assinada_em = assinada_em - interval '3 days'")
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let leituras = "select count(distinct (usuario_id, alvo_id)) from auditoria where acao = 'leu_prontuario' \
                    and usuario_id in (select id from usuarios where cargo in ('Recepcao', 'Enfermagem'))";

    let rota = format!("/pacientes/{paciente}/papel");
    // Quem está no balcão recebe a ficha sem nada de saúde, e não conta como leitura.
    let antes = conta(&b, leituras).await;
    let (st, t) = b.papel(0, Recepcao, &rota).await;
    assert_eq!(st, 200, "{t}");
    assert!(t.contains("Nair Coelho") && !t.contains("Penicilina") && !t.contains("Paracetamol"), "{t}");
    let (st, t) = b.papel(0, Recepcao, &format!("{rota}?modelo=atendimento")).await;
    assert!(st == 200 && !t.contains("Penicilina"), "{t}");
    assert!(t.contains("não vê alergias"), "em branco pareceria que não há alergia: {t}");
    assert_eq!(conta(&b, leituras).await, antes);

    let (st, t) = b.papel(0, Enfermagem, &rota).await;
    assert_eq!(st, 200, "{t}");
    assert!(t.contains("Penicilina") && t.contains("Paracetamol") && !t.contains("Sertralina"), "{t}");
    espera_conta(&b, leituras, antes + 1).await;
    let t = b.papel(0, Enfermagem, &format!("{rota}?modelo=atendimento")).await.1;
    assert!(t.contains("Penicilina") && !t.contains("não vê alergias"), "{t}");
    assert_eq!(b.impressos(0, "paciente").await, 4);

    for (r, tem) in
        [("/pacientes/papel", "Nome completo"), ("/pacientes/papel?modelo=atendimento", "Evolução")]
    {
        let (st, t) = b.papel(1, Recepcao, r).await;
        assert!(st == 200 && t.contains(tem) && !t.contains("Nair"), "{t}");
    }
    b.papel_do_vizinho(&rota).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_papel_diz_se_negou_ou_se_ninguem_perguntou(dono: PgPool) {
    let b = banca(dono).await;
    let paciente = b.casas[0].paciente;
    let alergias = format!("/pacientes/{paciente}/alergias");
    let papel = format!("/pacientes/{paciente}/papel");
    for (pergunta, diz, nao) in
        [(false, "Nenhuma alergia na ficha", "Nega alergia"), (true, "Nega alergia", "Nenhuma alergia")]
    {
        if pergunta {
            let r = medica(&b, "POST", &format!("{alergias}/nenhuma"), json!({})).await;
            assert!(r.0.is_success(), "{}", r.1);
        }
        for rota in [papel.clone(), format!("{papel}?modelo=atendimento")] {
            let t = b.papel(0, Enfermagem, &rota).await.1;
            assert!(t.contains(diz) && !t.contains(nao), "{rota}: {t}");
            let t = b.papel(0, Recepcao, &rota).await.1;
            assert!(!t.contains(diz) && !t.contains(nao), "o balcão não lê: {t}");
        }
    }
}
