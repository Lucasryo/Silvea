#![allow(clippy::unwrap_used)]
mod comum;
use axum::http::StatusCode;
use comum::*;
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn atestado_do_rascunho_ao_cancelamento(dono: PgPool) {
    let b = banca(dono).await;
    b.compromisso(0, "finalizado", "0").await;
    let (st, d) = b.doc(Profissional, ATESTADO, json!({})).await;
    assert_eq!(st, StatusCode::CREATED, "{d}");
    assert_eq!(d["faltam"], json!(["hora de chegada", "hora de saída", "dias de afastamento"]), "{d}");
    let rota = format!("/documentos/{}", d["id"].as_str().unwrap());

    assert_eq!(codigo(&b.emite(Profissional, &d, json!({})).await), (422, "falta_preencher"));
    let campos = json!({ "Hora de chegada": "10:20", "hora de saida": "10:50", "dias de afastamento": "2 dias (CID M54.5)" });
    let (st, d) = b.pede(0, Profissional, "PUT", &rota, Some(json!({ "versao": 1, "campos": campos }))).await;
    assert_eq!((st, &d["faltam"]), (StatusCode::OK, &json!([])), "{d}");
    assert!(d["texto"].as_str().unwrap().contains("das 10:20 às 10:50"));
    // O mesmo envio de novo devolve o mesmo, e versão velha com outro conteúdo não passa por cima.
    let (st, de_novo) =
        b.pede(0, Profissional, "PUT", &rota, Some(json!({ "versao": 1, "campos": campos }))).await;
    assert_eq!((st, &de_novo["versao"]), (StatusCode::OK, &json!(2)));
    let velha = b.pede(0, Profissional, "PUT", &rota, Some(json!({ "versao": 1, "titulo": "Outro" }))).await;
    assert_eq!(velha.0, StatusCode::CONFLICT);

    assert_eq!(codigo(&b.emite(Profissional, &d, json!({})).await), (422, "falta_autorizacao_cid"));
    assert_eq!(codigo(&b.emite(Profissional, &d, json!({ "pin": "0000" })).await).0, 422);
    let (st, d) = b.emite(Profissional, &d, json!({ "cid_autorizado": true })).await;
    assert_eq!((st, &d["situacao"]), (StatusCode::OK, &json!("emitido")), "{d}");
    assert_eq!(d["resumo_hash"].as_str().unwrap().len(), 64);

    assert_eq!(
        codigo(&b.pede(0, Profissional, "PUT", &rota, Some(json!({ "versao": 3 }))).await),
        (409, "emitido")
    );
    assert_eq!(codigo(&b.pede(0, Profissional, "DELETE", &rota, None).await), (409, "emitido"));
    for sql in [
        "update documentos set texto = 'outro'",
        "update documentos set situacao = 'rascunho'",
        "update documentos set visto_em = now(), titulo = 'outro'",
        "delete from documentos",
    ] {
        assert!(b.pelo_sql(sql).await.unwrap_err().contains("não pode ser alterado"), "{sql}");
    }
    let cancela = format!("{rota}/cancelar");
    let sem = b
        .pede(0, Profissional, "POST", &cancela, Some(json!({ "versao": 3, "pin": "2468", "motivo": " " })))
        .await;
    assert_eq!(codigo(&sem), (422, "falta_motivo"));
    let (st, d) = b
        .pede(
            0,
            Profissional,
            "POST",
            &cancela,
            Some(json!({ "versao": 3, "pin": "2468", "motivo": "Data errada" })),
        )
        .await;
    assert_eq!((st, &d["situacao"]), (StatusCode::OK, &json!("cancelado")), "{d}");
    assert!(d["texto"].as_str().unwrap().contains("Nair Coelho"), "o texto fica");
    assert!(
        b.pelo_sql("update documentos set visto_em = now()").await.is_err(),
        "cancelado não muda em nada"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn resposta_impossivel_nao_sai_no_papel(dono: PgPool) {
    let b = banca(dono).await;
    b.compromisso(0, "finalizado", "0").await;
    let (_, mut d) = b.doc(Profissional, ATESTADO, json!({})).await;
    let rota = format!("/documentos/{}", d["id"].as_str().unwrap());
    for (chegada, saida, dias, certo) in [
        ("25:99", "10:50", "2 dias", false),
        ("10:20", "09:00", "2 dias", false),
        ("10:20", "10:50", "-3 dias", false),
        ("10:20", "10:50", "2 dias", true),
    ] {
        let campos =
            json!({ "hora de chegada": chegada, "hora de saida": saida, "dias de afastamento": dias });
        // O rascunho guarda o que a pessoa escreveu: quem não deixa passar é a emissão.
        let (st, novo) = b
            .pede(0, Profissional, "PUT", &rota, Some(json!({ "versao": d["versao"], "campos": campos })))
            .await;
        assert_eq!(st, StatusCode::OK, "{novo}");
        d = novo;
        let r = b.emite(Profissional, &d, json!({})).await;
        if certo {
            assert_eq!((r.0, &r.1["situacao"]), (StatusCode::OK, &json!("emitido")), "{}", r.1);
        } else {
            assert_eq!(codigo(&r), (422, "resposta_invalida"), "{chegada} {saida} {dias}");
        }
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_cargo_no_seu_papel(dono: PgPool) {
    let b = banca(dono).await;
    // Atestado é de quem prescreve. A recepção emite declaração.
    for c in [Recepcao, Enfermagem, Financeiro, Gerencia] {
        assert_eq!(b.doc(c, ATESTADO, json!({})).await.0, StatusCode::FORBIDDEN, "{c:?}");
    }
    let (st, dec) =
        b.doc(Recepcao, DECLARACAO, json!({ "hora de chegada": "10:00", "hora de saída": "11:00" })).await;
    assert_eq!(st, StatusCode::CREATED, "{dec}");
    assert_eq!(b.doc(Financeiro, DECLARACAO, json!({})).await.0, StatusCode::FORBIDDEN);
    let (_, ate) = b.doc(Profissional, ATESTADO, json!({})).await;

    // Quem não vê prontuário não lê nem vê na lista o que leva a palavra do profissional.
    let rota = format!("/documentos/{}", ate["id"].as_str().unwrap());
    assert_eq!(b.pede(0, Recepcao, "GET", &rota, None).await.0, StatusCode::FORBIDDEN);
    assert_eq!(b.pede(0, Enfermagem, "GET", &rota, None).await.0, StatusCode::FORBIDDEN);
    let quantos =
        async |c| b.pede(0, c, "GET", "/documentos", None).await.1["itens"].as_array().unwrap().len();
    assert_eq!((quantos(Recepcao).await, quantos(Profissional).await), (1, 2));
    assert_eq!(
        b.conta("select count(distinct (usuario_id, alvo_id)) from auditoria where acao = 'leu_prontuario'")
            .await,
        0
    );
    assert_eq!(b.pede(0, Profissional, "GET", &rota, None).await.0, StatusCode::OK);
    assert_eq!(
        b.conta("select count(distinct (usuario_id, alvo_id)) from auditoria where acao = 'leu_prontuario'")
            .await,
        1
    );

    // Rascunho se apaga, e fica no histórico que houve.
    assert_eq!(b.pede(0, Recepcao, "DELETE", &rota, None).await.0, StatusCode::FORBIDDEN);
    assert_eq!(b.pede(0, Profissional, "DELETE", &rota, None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(b.pede(0, Profissional, "GET", &rota, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(b.conta("select count(*) from auditoria where acao = 'apagou_rascunho'").await, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vizinho_recebe_nao_encontrado(dono: PgPool) {
    let b = banca(dono).await;
    let d = b.termo().await;
    let c = b.compromisso(0, "marcado", "0").await;
    let id = d["id"].as_str().unwrap();
    let paciente = b.casas[0].paciente;
    let modelo = json!({ "versao": 1, "tipo": "outro", "nome": "Meu", "texto": "x", "assina": "recepcao" });
    let id_do_modelo = nucleo::novo_id();
    let (st, _) = b
        .pede(
            0,
            Gerencia,
            "PUT",
            &format!("/documentos/modelos/{id_do_modelo}"),
            Some(json!({ "versao": 0, "tipo": "outro", "nome": "Meu", "texto": "x", "assina": "recepcao" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    sqlx::query("insert into avisos_paciente (clinica_id, id, paciente_id, tipo, assunto_id, dados) values ($1, $2, $3, 'alergia', $2, '{}')")
        .bind(b.casas[0].id).bind(c).bind(paciente).execute(&b.dono).await.unwrap();
    for (cargo, metodo, rota, corpo) in [
        (Profissional, "GET", format!("/documentos/{id}"), None),
        (Profissional, "PUT", format!("/documentos/{id}"), Some(json!({ "versao": 2 }))),
        (Profissional, "DELETE", format!("/documentos/{id}"), None),
        (
            Profissional,
            "POST",
            format!("/documentos/{id}/emitir"),
            Some(json!({ "versao": 2, "pin": "2468" })),
        ),
        (
            Profissional,
            "POST",
            format!("/documentos/{id}/cancelar"),
            Some(json!({ "versao": 2, "pin": "2468", "motivo": "teste" })),
        ),
        (
            Profissional,
            "POST",
            "/documentos".into(),
            Some(json!({ "paciente_id": paciente, "modelo_id": TERMO })),
        ),
        (Profissional, "POST", "/links".into(), Some(json!({ "assunto": "documento", "assunto_id": id }))),
        (Recepcao, "POST", "/links".into(), Some(json!({ "assunto": "chegada", "assunto_id": c }))),
        (Recepcao, "GET", format!("/pacientes/{paciente}/consentimentos"), None),
        (
            Recepcao,
            "POST",
            format!("/pacientes/{paciente}/consentimentos"),
            Some(json!({ "finalidade": "imagem", "aceita": true, "origem": "balcão" })),
        ),
        (Profissional, "GET", format!("/preconsultas/{c}"), None),
        (Profissional, "POST", format!("/preconsultas/{c}/conferir"), Some(json!({ "versao": 1 }))),
        (Profissional, "POST", format!("/avisos/{c}/conferir"), Some(json!({ "resultado": "visto" }))),
        (Gerencia, "PUT", format!("/documentos/modelos/{id_do_modelo}"), Some(modelo)),
    ] {
        let r = b.pede(1, cargo, metodo, &rota, corpo).await;
        assert_eq!(r.0, StatusCode::NOT_FOUND, "{metodo} {rota}: {}", r.1);
    }
    for rota in ["/documentos", "/avisos"] {
        assert_eq!(b.pede(1, Profissional, "GET", rota, None).await.1["itens"], json!([]), "{rota}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn modelo_da_clinica_passa_a_valer(dono: PgPool) {
    let b = banca(dono).await;
    let (_, l) = b.pede(0, Recepcao, "GET", "/documentos/modelos", None).await;
    assert_eq!(l["itens"].as_array().unwrap().len(), 5);
    assert_eq!(l["itens"][0]["perguntas"], json!(["dias de afastamento"]));
    let rota = format!("/documentos/modelos/{DECLARACAO}");
    let novo = json!({ "versao": 0, "tipo": "declaracao", "nome": "Declaração", "texto": "Esteve aqui: [nome do paciente].", "assina": "recepcao" });
    assert_eq!(b.pede(0, Recepcao, "PUT", &rota, Some(novo.clone())).await.0, StatusCode::FORBIDDEN);
    let (st, m) = b.pede(0, Gerencia, "PUT", &rota, Some(novo.clone())).await;
    assert_eq!((st, &m["versao"]), (StatusCode::OK, &json!(1)), "{m}");
    assert_eq!(b.pede(0, Gerencia, "PUT", &rota, Some(novo)).await.0, StatusCode::CONFLICT, "versão velha");
    assert_eq!(b.doc(Recepcao, DECLARACAO, json!({})).await.1["texto"], "Esteve aqui: Nair Coelho.");
    let ruim =
        json!({ "versao": 0, "tipo": "atestado", "nome": "Atestado", "texto": "x", "assina": "recepcao" });
    let r = b.pede(0, Gerencia, "PUT", &format!("/documentos/modelos/{ATESTADO}"), Some(ruim)).await;
    assert_eq!(codigo(&r), (422, "quem_assina"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn consentimento_guarda_a_historia(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/consentimentos", b.casas[0].paciente);
    let (_, l) = b.pede(0, Recepcao, "GET", &rota, None).await;
    assert_eq!(l["atual"]["campanhas"], json!(null), "sem resposta não é sim");
    let id = nucleo::novo_id();
    for (aceita, id) in [(true, Some(id)), (true, Some(id)), (false, None)] {
        let c = json!({ "id": id, "finalidade": "campanhas", "aceita": aceita, "origem": "balcão" });
        let (st, v) = b.pede(0, Recepcao, "POST", &rota, Some(c)).await;
        assert_eq!(st, StatusCode::CREATED, "{v}");
    }
    let (_, l) = b.pede(0, Recepcao, "GET", &rota, None).await;
    assert_eq!(
        (&l["atual"]["campanhas"]["aceita"], l["itens"].as_array().unwrap().len()),
        (&json!(false), 2)
    );
    let outro = json!({ "id": id, "finalidade": "imagem", "aceita": true, "origem": "balcão" });
    assert_eq!(codigo(&b.pede(0, Recepcao, "POST", &rota, Some(outro)).await), (409, "id_repetido"));
    let c = json!({ "finalidade": "imagem", "aceita": true, "origem": "balcão" });
    assert_eq!(b.pede(0, Enfermagem, "POST", &rota, Some(c)).await.0, StatusCode::FORBIDDEN);
    assert!(b.pelo_sql("update consentimentos set aceita = true").await.is_err());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lista_anda_por_cursor_sem_pular_nem_repetir(dono: PgPool) {
    let b = banca(dono).await;
    // Todos no mesmo instante: quem desempata é o id.
    sqlx::query(
        "insert into documentos (clinica_id, id, paciente_id, tipo, assina, titulo, base, texto, criado_por) \
         select $1, gen_random_uuid(), $2, 'declaracao', 'recepcao', 'Declaração', 'x', 'x', $2 from generate_series(1, 120)",
    )
    .bind(b.casas[0].id).bind(b.casas[0].paciente).execute(&b.dono).await.unwrap();
    let (mut vistos, mut cursor) = (std::collections::HashSet::new(), String::new());
    for esperado in [50, 50, 20] {
        let (st, l) = b.pede(0, Recepcao, "GET", &format!("/documentos?cursor={cursor}"), None).await;
        assert_eq!(st, StatusCode::OK, "{l}");
        let itens = l["itens"].as_array().unwrap();
        assert_eq!(itens.len(), esperado);
        vistos.extend(itens.iter().map(|i| i["id"].to_string()));
        cursor = l["cursor"].as_str().unwrap_or_default().to_owned();
    }
    assert_eq!((vistos.len(), cursor.as_str()), (120, ""));
    for (f, n) in [("dia=2000-01-01", 0), ("situacao=rascunho", 50), ("situacao=aguarda_paciente", 0)] {
        let (_, l) = b.pede(0, Recepcao, "GET", &format!("/documentos?{f}"), None).await;
        assert_eq!(l["itens"].as_array().unwrap().len(), n, "{f}");
    }
    assert_eq!(
        b.pede(0, Recepcao, "GET", "/documentos?situacao=x", None).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_permissao_nao_passa(dono: PgPool) {
    let b = banca(dono).await;
    let d = b.termo().await;
    let id = d["id"].as_str().unwrap();
    let c = b.compromisso(0, "marcado", "0").await;
    let fim = json!({ "versao": 2, "pin": "2468", "motivo": "teste" });
    for (cargo, metodo, rota, corpo) in [
        (Enfermagem, "GET", "/documentos".to_owned(), None),
        (Enfermagem, "GET", "/documentos/modelos".into(), None),
        (
            Profissional,
            "PUT",
            format!("/documentos/modelos/{TERMO}"),
            Some(json!({ "versao": 0, "tipo": "termo", "nome": "Termo", "texto": "x", "assina": "os_dois" })),
        ),
        (Recepcao, "PUT", format!("/documentos/{id}"), Some(json!({ "versao": 2 }))),
        (Recepcao, "POST", format!("/documentos/{id}/emitir"), Some(fim.clone())),
        (Gerencia, "POST", format!("/documentos/{id}/cancelar"), Some(fim)),
        (Recepcao, "POST", format!("/preconsultas/{c}/conferir"), Some(json!({ "versao": 1 }))),
    ] {
        let r = b.pede(0, cargo, metodo, &rota, corpo).await;
        assert_eq!(codigo(&r), (403, "sem_acesso"), "{metodo} {rota}");
    }
    let (st, _) = b.pede_com("lumiar", None, "GET", "/documentos", None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

/// Clínica de duas profissões: atestado, link e resposta da pré-consulta são de quem é daquela área. O da recepção é de todos.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn documento_de_cada_profissao(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "chegou", "0").await;
    let (_, token) = b.duas_profissoes("medica", "odonto").await;
    let (_, ate) = b.doc(Profissional, ATESTADO, json!({})).await;
    let (st, dec) =
        b.doc(Recepcao, DECLARACAO, json!({ "hora de chegada": "10:00", "hora de saída": "11:00" })).await;
    assert_eq!(st, StatusCode::CREATED, "{dec}");
    let (ate, dec) = (ate["id"].as_str().unwrap(), dec["id"].as_str().unwrap());
    let ela = async |m: &str, r: String, corpo: Value| {
        b.pede_com("lumiar", Some(&token), m, &r, (m != "GET").then_some(corpo)).await
    };
    let lista = format!("/documentos?paciente_id={}", b.casas[0].paciente);
    let (_, l) = ela("GET", lista.clone(), json!({})).await;
    assert_eq!(
        l["itens"].as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap()).collect::<Vec<_>>(),
        [dec]
    );
    assert_eq!(ela("GET", format!("/documentos/{dec}"), json!({})).await.0, StatusCode::OK);
    for (m, r, corpo) in [
        ("GET", format!("/documentos/{ate}"), json!({})),
        ("GET", format!("/documentos/{ate}/papel"), json!({})),
        ("POST", "/links".into(), json!({ "assunto": "documento", "assunto_id": ate })),
        ("GET", format!("/preconsultas/{c}"), json!({})),
        ("POST", format!("/preconsultas/{c}/conferir"), json!({ "versao": 1 })),
    ] {
        let r2 = ela(m, r.clone(), corpo).await;
        assert_eq!(codigo(&r2), (404, "nao_encontrado"), "{m} {r}: {}", r2.1);
    }
    assert_eq!(b.pede(0, Profissional, "GET", &lista, None).await.1["itens"].as_array().unwrap().len(), 2);
    assert_eq!(b.pede(0, Profissional, "GET", &format!("/preconsultas/{c}"), None).await.0, StatusCode::OK);
}
