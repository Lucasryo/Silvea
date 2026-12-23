//! Quem não pode não passa: o vizinho não acha, o cargo sem permissão não abre, e o módulo desligado some.
#![allow(clippy::unwrap_used, clippy::panic)]
mod comum;
use comum::*;
use nucleo::novo_id;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Um de cada na casa 0, e toda rota que mexe com eles: método, endereço, corpo e módulo.
async fn rotas(b: &apoio::Banca) -> Vec<(&'static str, String, Value, &'static str)> {
    let p = b.casas[0].paciente;
    let hoje = dia(b, 0).await;
    let ficha = json!({ "ficha": "antropometria", "valores": { "peso": 70, "altura": 170 } });
    let vacina = json!({ "vacina": "Tríplice viral", "aplicada_em": hoje });
    let trat = json!({ "nome": "Ombro direito", "total": 10 });
    let mapa = json!({ "desenho": "rosto", "pontos": [{ "id": "a", "x": 0.5, "y": 0.2, "produto": "Toxina", "quantidade": 4, "unidade": "U" }] });
    let avaliacao = id(&certo(b, "POST", &format!("/pacientes/{p}/avaliacoes"), ficha.clone()).await);
    let v = id(&certo(b, "POST", &format!("/pacientes/{p}/vacinas"), vacina.clone()).await);
    let t = id(&certo(b, "POST", &format!("/pacientes/{p}/tratamentos"), trat.clone()).await);
    let com = certo(b, "POST", &format!("/tratamentos/{t}/sessoes"), json!({ "como": "feita" })).await;
    let sessao = id(&com["sessoes"][0]);
    let s =
        id(&certo(b, "POST", &format!("/pacientes/{p}/sigilosas"), json!({ "texto": "Só eu leio" })).await);
    let a = id(&certo(b, "POST", &format!("/pacientes/{p}/aplicacoes"), mapa.clone()).await);
    let versao = json!({ "versao": 1 });
    let (f, vac, ses, sig, map) =
        ("modelos_especialidade", "vacinas", "sessoes_fisio", "nota_sigilosa", "mapa_aplicacao");
    let com_versao = |mut v: Value| {
        v["versao"] = 1.into();
        v
    };
    vec![
        ("GET", format!("/pacientes/{p}/avaliacoes"), json!({}), f),
        ("GET", format!("/pacientes/{p}/avaliacoes/linhas?ficha=antropometria"), json!({}), f),
        ("POST", "/fichas/antropometria/conta".into(), json!({ "paciente_id": p, "valores": {} }), f),
        ("POST", format!("/pacientes/{p}/avaliacoes"), ficha, f),
        ("PATCH", format!("/avaliacoes/{avaliacao}"), json!({ "versao": 1, "nota": "x" }), f),
        ("DELETE", format!("/avaliacoes/{avaliacao}"), versao.clone(), f),
        ("GET", format!("/pacientes/{p}/vacinas"), json!({}), vac),
        ("POST", format!("/pacientes/{p}/vacinas"), vacina, vac),
        ("PATCH", format!("/vacinas/{v}"), json!({ "versao": 1, "dose": "2ª" }), vac),
        ("DELETE", format!("/vacinas/{v}"), versao.clone(), vac),
        ("GET", format!("/pacientes/{p}/tratamentos"), json!({}), ses),
        ("POST", format!("/pacientes/{p}/tratamentos"), trat, ses),
        ("PATCH", format!("/tratamentos/{t}"), json!({ "versao": 2, "total": 12 }), ses),
        ("POST", format!("/tratamentos/{t}/sessoes"), json!({ "como": "feita" }), ses),
        ("DELETE", format!("/tratamentos/{t}/sessoes/{sessao}"), json!({}), ses),
        ("GET", format!("/pacientes/{p}/sigilosas"), json!({}), sig),
        ("GET", format!("/sigilosas/{s}"), json!({}), sig),
        ("POST", format!("/pacientes/{p}/sigilosas"), json!({ "texto": "Outra" }), sig),
        ("PUT", format!("/sigilosas/{s}"), json!({ "versao": 1, "texto": "Mudei" }), sig),
        ("DELETE", format!("/sigilosas/{s}"), versao, sig),
        ("GET", format!("/pacientes/{p}/aplicacoes"), json!({}), map),
        ("POST", format!("/pacientes/{p}/aplicacoes"), mapa.clone(), map),
        ("PUT", format!("/aplicacoes/{a}"), com_versao(mapa), map),
        ("POST", format!("/aplicacoes/{a}/repetir"), json!({}), map),
    ]
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vizinho_nao_acha_nada_e_nada_muda(dono: PgPool) {
    let b = banca(dono).await;
    let rotas = rotas(&b).await;
    let antes = b.foto(0).await;
    for (metodo, rota, corpo, _) in &rotas {
        let corpo = (*metodo != "GET").then(|| corpo.clone());
        // Quem atende na outra casa, com toda a permissão que o cargo dá.
        let r = b.pede(1, Profissional, metodo, rota, corpo.clone()).await;
        assert_eq!(codigo(&r), (404, "nao_encontrado"), "{metodo} {rota}: {}", r.1);
        // O mesmo cookie apontado para o endereço da casa 0 nem entra.
        let token = &b.casas[1].pessoas[&Profissional].token;
        let r = b.pede_com("lumiar", Some(token), metodo, rota, corpo).await;
        assert_eq!(r.0, S::UNAUTHORIZED, "{metodo} {rota}");
    }
    let papel = format!("/pacientes/{}/vacinas/papel", b.casas[0].paciente);
    assert_eq!(b.papel(1, Profissional, &papel).await.0, S::NOT_FOUND);
    let r = b
        .pede(
            1,
            Gerencia,
            "PUT",
            &format!("/profissionais/{}/area", b.casas[0].profissional),
            Some(json!({ "area": "fono" })),
        )
        .await;
    assert_eq!(r.0, S::NOT_FOUND);
    assert_eq!(b.foto(0).await, antes);
    for rota in ["/vacinas/vencendo", "/tratamentos/acabando"] {
        let r = b.pede(1, Recepcao, "GET", rota, None).await;
        assert_eq!((r.0, &r.1["itens"]), (S::OK, &json!([])), "{rota}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cargo_sem_prontuario_nao_passa(dono: PgPool) {
    let b = banca(dono).await;
    for (metodo, rota, corpo, _) in rotas(&b).await {
        let corpo = (metodo != "GET").then_some(corpo);
        for c in [Recepcao, Financeiro] {
            let r = b.pede(0, c, metodo, &rota, corpo.clone()).await;
            assert_eq!(codigo(&r), (403, "sem_acesso"), "{c:?} {metodo} {rota}: {}", r.1);
        }
        // Lê o prontuário e não escreve nele. A carteira de vacinas é a exceção: quem dá a dose é ela.
        if metodo != "GET" && !rota.contains("vacinas") {
            let r = b.pede(0, Enfermagem, metodo, &rota, corpo).await;
            assert_eq!(codigo(&r), (403, "sem_acesso"), "{metodo} {rota}: {}", r.1);
        }
    }
    let rota = format!("/pacientes/{}/vacinas", b.casas[0].paciente);
    let dose = json!({ "vacina": "Influenza", "aplicada_em": dia(&b, 0).await });
    let r = b.pede(0, Enfermagem, "POST", &rota, Some(dose)).await;
    assert_eq!(r.0, S::CREATED, "{}", r.1);
    let rota = format!("/vacinas/{}", r.1["id"].as_str().unwrap());
    let r = b.pede(0, Enfermagem, "DELETE", &rota, Some(json!({ "versao": r.1["versao"] }))).await;
    assert!(r.0.is_success(), "{}", r.1);
    let r = b.pede(0, Profissional, "PUT", "/areas", Some(json!({ "areas": ["fono"], "versao": 0 }))).await;
    assert_eq!(codigo(&r), (403, "sem_acesso"));
    let rota = format!("/profissionais/{}/area", b.casas[0].profissional);
    let r = b.pede(0, Profissional, "PUT", &rota, Some(json!({ "area": "fono" }))).await;
    assert_eq!(codigo(&r), (403, "sem_acesso"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn modulo_desligado_some_com_as_rotas_e_guarda_o_que_havia(dono: PgPool) {
    let b = banca(dono).await;
    let hoje = dia(&b, 0).await;
    let mut rotas = rotas(&b).await;
    rotas.extend([
        ("GET", "/fichas".into(), json!({}), "modelos_especialidade"),
        ("GET", "/vacinas/vencendo".into(), json!({}), "vacinas"),
        ("GET", "/tratamentos/acabando".into(), json!({}), "sessoes_fisio"),
        ("GET", format!("/tratamentos/na-agenda?de={hoje}&ate={hoje}"), json!({}), "sessoes_fisio"),
        ("GET", format!("/pacientes/{}/vacinas/papel", b.casas[0].paciente), json!({}), "vacinas"),
    ]);
    let antes = conta(&b, "select count(*) from sigilosas").await;
    for m in MODULOS {
        modulo(&b, b.casas[0].id, m, "desligado").await;
        for (metodo, rota, corpo, dele) in &rotas {
            if *dele == m {
                recusa(&b, metodo, rota, corpo.clone(), (403, "modulo_desligado")).await;
            }
        }
    }
    assert_eq!(conta(&b, "select count(*) from sigilosas").await, antes);
    // Escolher as áreas não depende de módulo.
    assert_eq!(quem_atende(&b, "GET", "/areas", json!({})).await.0, S::OK);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn toda_leitura_de_prontuario_entra_no_historico(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    for (metodo, rota, _, _) in rotas(&b).await {
        if metodo != "GET" && !rota.ends_with("/repetir") {
            continue;
        }
        // A leitura conta uma vez por hora: sem limpar, só a primeira rota seria provada.
        sqlx::raw_sql(
            "alter table auditoria disable trigger user; delete from auditoria where acao = 'leu_prontuario'; \
             alter table auditoria enable trigger user",
        )
        .execute(&b.dono)
        .await
        .unwrap();
        certo(&b, metodo, &rota, json!({})).await;
        assert_eq!(lidas(&b, p).await, 1, "{metodo} {rota} não anotou a leitura");
    }
    // Paciente que não existe não vira leitura nem lista vazia.
    recusa(&b, "GET", &format!("/pacientes/{}/vacinas", novo_id()), json!({}), (404, "nao_encontrado")).await;
}

async fn lidas(b: &apoio::Banca, p: uuid::Uuid) -> i64 {
    sqlx::query_scalar("select count(*) from auditoria where acao = 'leu_prontuario' and alvo_id = $1")
        .bind(p)
        .fetch_one(&b.dono)
        .await
        .unwrap()
}
