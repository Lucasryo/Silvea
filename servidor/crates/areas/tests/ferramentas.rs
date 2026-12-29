//! Fichas, vacinas, sessões e mapa de aplicação do começo ao fim, com a volta de cada coisa.
#![allow(clippy::unwrap_used, clippy::panic)]
mod comum;
use comum::*;
use nucleo::novo_id;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

/// Quem atende é a paciente de 58 anos do exemplo: mulher, para as contas que dependem disso.
async fn cadastro(b: &apoio::Banca, nascimento: &str, sexo: Option<&str>) {
    let c = &b.casas[0];
    sqlx::query("update pacientes set nascimento = $2::date where id = $1")
        .bind(c.paciente)
        .bind(nascimento)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query(
        "insert into pacientes_ficha (clinica_id, paciente_id, sexo) values ($1, $2, $3) \
         on conflict (clinica_id, paciente_id) do update set sexo = excluded.sexo",
    )
    .bind(c.id)
    .bind(c.paciente)
    .bind(sexo)
    .execute(&b.dono)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn avaliacao_faz_a_conta_com_o_cadastro_e_diz_o_que_faltou(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let rota = format!("/pacientes/{p}/avaliacoes");
    cadastro(&b, "1986-01-10", Some("feminino")).await;
    let valores = json!({ "peso": 70, "altura": 170, "atividade": 1.55 });
    let feita = certo(
        &b,
        "POST",
        &rota,
        json!({ "ficha": "antropometria", "valores": valores, "nota": " Primeira " }),
    )
    .await;
    // 70 / 1,7² = 24,2. Mifflin, mulher de 40: 700 + 1062,5 - 200 - 161 = 1401,5.
    assert_eq!(feita["contas"]["imc"], 24.2, "{feita}");
    let idade: i32 = sqlx::query_scalar("select extract(year from age((now() at time zone 'America/Sao_Paulo')::date, date '1986-01-10'))::int")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let repouso = feita["contas"]["gasto_repouso"].as_f64().unwrap();
    assert!((repouso - (700.0 + 1062.5 - 5.0 * f64::from(idade) - 161.0)).abs() <= 0.5, "{feita}");
    assert!(
        feita["faltou"]["cintura_quadril"].is_string()
            && feita["contas"].get("cintura_quadril").is_none_or(Value::is_null),
        "{feita}"
    );
    assert_eq!((&feita["nota"], &feita["pode_mudar"]), (&json!("Primeira"), &json!(true)));

    // Ao vivo dá o mesmo, e não grava.
    let antes = conta(&b, "select count(*) from avaliacoes").await;
    let viva =
        certo(&b, "POST", "/fichas/antropometria/conta", json!({ "paciente_id": p, "valores": valores }))
            .await;
    assert_eq!((&viva["contas"], &viva["faltou"]), (&feita["contas"], &feita["faltou"]));
    assert_eq!(conta(&b, "select count(*) from avaliacoes").await, antes);

    // Sem sexo no cadastro, a conta que precisa dele cala e diz o porquê.
    cadastro(&b, "1986-01-10", None).await;
    let v = certo(&b, "POST", "/fichas/antropometria/conta", json!({ "paciente_id": p, "valores": valores }))
        .await;
    assert!(
        v["contas"].get("gasto_repouso").is_none_or(Value::is_null)
            && v["faltou"]["gasto_repouso"].is_string(),
        "{v}"
    );
    // Fora da idade estudada também.
    cadastro(&b, "2015-01-10", Some("feminino")).await;
    let v = certo(&b, "POST", "/fichas/antropometria/conta", json!({ "paciente_id": p, "valores": valores }))
        .await;
    assert!(
        v["contas"].get("gasto_repouso").is_none_or(Value::is_null)
            && v["faltou"]["gasto_repouso"].is_string(),
        "{v}"
    );
    // E o que já foi guardado não muda com o cadastro.
    let l = certo(&b, "GET", &rota, json!({})).await;
    assert_eq!(l["itens"][0]["contas"], feita["contas"]);

    for (corpo, codigo_certo) in [
        (json!({ "ficha": "inventada", "valores": { "peso": 70 } }), "ficha_desconhecida"),
        (json!({ "ficha": "antropometria", "valores": { "signo": 3 } }), "campo_desconhecido"),
        (json!({ "ficha": "antropometria", "valores": {} }), "vazia"),
        (
            json!({ "ficha": "antropometria", "valores": { "peso": 70 }, "quando": "2999-01-01T00:00:00Z" }),
            "data_futura",
        ),
    ] {
        recusa(&b, "POST", &rota, corpo, (422, codigo_certo)).await;
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn avaliacao_de_atendimento_encerrado_nao_muda_nem_volta(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let rota = format!("/pacientes/{p}/avaliacoes");
    let a = atendimento(&b, p).await;
    let corpo = json!({ "ficha": "antropometria", "valores": { "peso": 70 }, "atendimento_id": a });
    let feita = certo(&b, "POST", &rota, corpo.clone()).await;
    let passo = b.passo(0).await;
    let dela = format!("/avaliacoes/{}", id(&feita));
    vai_e_volta(&b, "PATCH", &dela, json!({ "versao": 1, "valores": { "peso": 71 } })).await;
    let mapa = json!({ "desenho": "rosto", "atendimento_id": a,
        "pontos": [{ "id": "a", "x": 0.5, "y": 0.2, "produto": "Toxina", "quantidade": 4, "unidade": "U" }] });
    let aplicada = certo(&b, "POST", &format!("/pacientes/{p}/aplicacoes"), mapa.clone()).await;
    encerra(&b, a).await;

    let v = certo(&b, "GET", &rota, json!({})).await["itens"][0].clone();
    assert_eq!(v["pode_mudar"], false, "{v}");
    let versao = v["versao"].clone();
    recusa(&b, "PATCH", &dela, json!({ "versao": versao, "nota": "x" }), (409, "ja_encerrado")).await;
    recusa(&b, "DELETE", &dela, json!({ "versao": versao }), (409, "ja_encerrado")).await;
    recusa(&b, "POST", &rota, corpo, (409, "ja_encerrado")).await;
    let mut muda = mapa;
    muda["versao"] = 1.into();
    recusa(&b, "PUT", &format!("/aplicacoes/{}", id(&aplicada)), muda, (409, "ja_encerrado")).await;
    let (_, r) = b.volta(0, Profissional, passo, "desfazer").await;
    assert_eq!(r["pode"], false, "{r}");
    for sql in [
        "update avaliacoes set nota = 'x'",
        "delete from avaliacoes",
        "update aplicacoes set pontos = pontos",
    ] {
        assert!(pelo_sql(&b, sql).await.contains("encerrado"), "{sql}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn avaliacao_e_de_quem_fez_vale_um_dia_e_segue_o_atendimento(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let rota = format!("/pacientes/{p}/avaliacoes");
    // Quem não atende vê as da clínica, e pode pedir as de uma área.
    let (_, todas) = b.pede(0, Enfermagem, "GET", "/fichas", None).await;
    assert_eq!(todas["itens"].as_array().unwrap().len(), 11);
    let (_, so) = b.pede(0, Enfermagem, "GET", "/fichas?area=psicologia", None).await;
    assert!(
        so["itens"].as_array().unwrap().iter().all(|f| f["areas"].to_string().contains("psicologia")),
        "{so}"
    );

    let (env, peso) = (novo_id(), json!({ "peso": 70 }));
    let corpo = json!({ "id": env, "ficha": "antropometria", "valores": peso });
    vai_e_volta(&b, "POST", &rota, corpo.clone()).await;
    let feita = certo(&b, "POST", &rota, corpo.clone()).await;
    let (st, de_novo) = quem_atende(&b, "POST", &rota, corpo.clone()).await;
    assert_eq!((st, &de_novo["id"]), (S::OK, &feita["id"]), "o mesmo envio duas vezes grava uma");
    let dela = format!("/avaliacoes/{env}");
    let (_, token) = colega(&b).await;
    let r =
        b.pede_com("lumiar", Some(&token), "PATCH", &dela, Some(json!({ "versao": 1, "nota": "x" }))).await;
    assert_eq!(codigo(&r), (403, "sem_acesso"));
    let r = b.pede_com("lumiar", Some(&token), "POST", &rota, Some(corpo)).await;
    assert_eq!(r.0, S::NOT_FOUND);
    recusa(&b, "PATCH", &dela, json!({ "versao": 7, "nota": "x" }), (409, "versao_antiga")).await;
    vai_e_volta(
        &b,
        "DELETE",
        &dela,
        json!({ "versao": certo(&b, "GET", &rota, json!({})).await["itens"][0]["versao"] }),
    )
    .await;

    // Um dia depois, faz parte do prontuário.
    sqlx::raw_sql(
        "alter table avaliacoes disable trigger user; update avaliacoes set criada_em = now() - interval '25 hours'; \
         alter table avaliacoes enable trigger user",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    let v = certo(&b, "GET", &rota, json!({})).await["itens"][0].clone();
    recusa(&b, "PATCH", &dela, json!({ "versao": v["versao"], "nota": "x" }), (409, "passou_um_dia")).await;

    // Atendimento de outra pessoa não serve, e o que muda de pessoa leva o que foi preenchido nele.
    let raul = outra_pessoa(&b).await;
    let dele = atendimento(&b, raul).await;
    let corpo = json!({ "ficha": "antropometria", "valores": { "peso": 80 }, "atendimento_id": dele });
    recusa(&b, "POST", &rota, corpo.clone(), (404, "nao_encontrado")).await;
    certo(&b, "POST", &format!("/pacientes/{raul}/avaliacoes"), corpo).await;
    sqlx::query("update atendimentos set paciente_id = $2 where id = $1")
        .bind(dele)
        .bind(p)
        .execute(&b.dono)
        .await
        .unwrap();
    let l = certo(&b, "GET", &format!("/pacientes/{raul}/avaliacoes"), json!({})).await;
    assert_eq!(l["itens"], json!([]));
    assert_eq!(certo(&b, "GET", &rota, json!({})).await["itens"].as_array().unwrap().len(), 2);
    let linhas = certo(&b, "GET", &format!("{rota}/linhas?ficha=antropometria"), json!({})).await;
    let peso = linhas["linhas"].as_array().unwrap().iter().find(|l| l["id"] == "peso").unwrap();
    assert_eq!(peso["pontos"].as_array().unwrap().len(), 2, "{linhas}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn escala_publicada_soma_e_avisa_do_item_de_risco(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/avaliacoes", b.casas[0].paciente);
    let campos: Vec<String> = (1..=9).map(|n| format!("p{n}")).collect();
    let mut valores: serde_json::Map<String, Value> = campos.iter().map(|c| (c.clone(), json!(2))).collect();
    valores.insert(campos[8].clone(), json!(0));
    let v = certo(&b, "POST", &rota, json!({ "ficha": "phq9", "valores": valores })).await;
    assert_eq!((v["contas"]["soma"].as_f64(), v["avisos"].as_array().unwrap().len()), (Some(16.0), 0), "{v}");
    valores.insert(campos[8].clone(), json!(1));
    let v = certo(&b, "POST", &rota, json!({ "ficha": "phq9", "valores": valores })).await;
    assert_eq!(v["avisos"].as_array().unwrap().len(), 1, "{v}");
    // Com um item sem resposta não há soma: metade de escala não é escala.
    valores.remove(&campos[3]);
    let v = certo(&b, "POST", &rota, json!({ "ficha": "phq9", "valores": valores })).await;
    assert!(v["contas"].get("soma").is_none_or(Value::is_null) && v["faltou"]["soma"].is_string(), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vacina_do_registro_ao_aviso_e_ao_papel(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let rota = format!("/pacientes/{p}/vacinas");
    let (hoje, ontem, logo, longe) =
        (dia(&b, 0).await, dia(&b, -1).await, dia(&b, 10).await, dia(&b, 90).await);
    let corpo = json!({ "id": novo_id(), "vacina": "Hepatite B", "dose": "1ª", "aplicada_em": hoje, "lote": "AB12", "validade": hoje, "proxima_em": logo });
    vai_e_volta(&b, "POST", &rota, corpo.clone()).await;
    let feita = certo(&b, "POST", &rota, corpo.clone()).await;
    let dela = format!("/vacinas/{}", id(&feita));
    let muda = |c: Value| {
        let mut n = corpo.clone();
        n["id"] = json!(novo_id());
        n.as_object_mut().unwrap().extend(c.as_object().unwrap().clone());
        n
    };
    recusa(&b, "POST", &rota, muda(json!({ "validade": ontem })), (422, "lote_vencido")).await;
    recusa(&b, "POST", &rota, muda(json!({ "aplicada_em": logo })), (422, "data_futura")).await;
    recusa(&b, "POST", &rota, muda(json!({ "proxima_em": hoje })), (422, "proxima_antes")).await;
    recusa(&b, "PATCH", &dela, json!({ "versao": 1, "validade": ontem }), (422, "lote_vencido")).await;
    assert!(
        pelo_sql(&b, "update vacinas set validade = aplicada_em - 1")
            .await
            .contains("vacina_com_lote_vencido")
    );
    // Tomada em outro lugar entra pelo que está na carteira, mesmo com o lote daquele tempo.
    let fora = certo(
        &b,
        "POST",
        &rota,
        muda(json!({ "vacina": "Tétano", "fora": true, "validade": ontem, "proxima_em": longe })),
    )
    .await;
    assert_eq!(fora["fora"], true);
    vai_e_volta(&b, "PATCH", &dela, json!({ "versao": 1, "dose": "1ª de 3", "lote": null })).await;

    // Aparece para a recepção na hora de chamar, sem abrir o prontuário.
    let (st, l) = b.pede(0, Recepcao, "GET", "/vacinas/vencendo", None).await;
    assert_eq!(st, S::OK);
    let um = &l["itens"][0];
    assert_eq!((l["itens"].as_array().unwrap().len(), um["paciente"]["id"].clone()), (1, json!(p)), "{l}");
    assert!(um["mensagem"].as_str().unwrap().starts_with("Olá. A próxima visita de "), "{l}");
    // A vacina e a dose são prontuário: quem lê prontuário continua com o nome e a mensagem inteira.
    assert_eq!((&um["vacina"], &um["dose"]), (&Value::Null, &Value::Null));
    assert!(!l.to_string().contains("Hepatite") && um.get("lote").is_none(), "{l}");
    let l = certo(&b, "GET", "/vacinas/vencendo", json!({})).await;
    assert_eq!((&l["itens"][0]["vacina"], l["itens"].as_array().unwrap().len()), (&json!("Hepatite B"), 1));
    assert!(l["itens"][0]["mensagem"].as_str().unwrap().contains("dose de Hepatite B de "), "{l}");

    let (st, t) = b.papel(0, Profissional, &format!("{rota}/papel")).await;
    assert_eq!(st, S::OK, "{t}");
    assert!(t.contains("Hepatite B") && t.contains("Tétano"), "{t}");
    assert_eq!(b.papel(0, Recepcao, &format!("{rota}/papel")).await.0, S::FORBIDDEN);
    assert_eq!(b.impressos(0, "paciente").await, 1);

    let v = certo(&b, "GET", &rota, json!({})).await;
    let v = v["itens"].as_array().unwrap().iter().find(|v| v["id"] == feita["id"]).unwrap().clone();
    vai_e_volta(&b, "DELETE", &dela, json!({ "versao": v["versao"] })).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vencendo_pula_os_atrasados_com_o_primeiro_dia(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let (antes, ontem, hoje, logo) =
        (dia(&b, -30).await, dia(&b, -1).await, dia(&b, 0).await, dia(&b, 10).await);
    // Mais de uma página de atrasados na frente, como numa clínica que nunca chamou ninguém.
    for (nome, quando) in (0..33)
        .map(|n| (format!("Atrasada {n}"), &ontem))
        .chain([("De hoje".into(), &hoje)])
        .chain((0..32).map(|n| (format!("Logo {n}"), &logo)))
    {
        let corpo = json!({ "vacina": nome, "aplicada_em": antes, "proxima_em": quando });
        certo(&b, "POST", &format!("/pacientes/{p}/vacinas"), corpo).await;
    }
    let todas = certo(&b, "GET", "/vacinas/vencendo", json!({})).await;
    assert!(todas["itens"].as_array().unwrap().iter().all(|i| i["atrasada"] == true), "{todas}");
    let rota = format!("/vacinas/vencendo?de={hoje}");
    let um = certo(&b, "GET", &rota, json!({})).await;
    assert_eq!(um["itens"][0]["vacina"], "De hoje", "o próprio dia entra: {um}");
    let segue = |c: &Value| format!("{rota}&cursor={}", c["cursor"].as_str().unwrap());
    let dois = certo(&b, "GET", &segue(&um), json!({})).await;
    assert!(dois["cursor"].is_null());
    let mut ids: Vec<String> =
        [&um, &dois].iter().flat_map(|v| v["itens"].as_array().unwrap()).map(id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 33);
    // Cursor de uma lista sem `de` não traz os atrasados de volta.
    let l = certo(&b, "GET", &segue(&todas), json!({})).await;
    assert_eq!(l["itens"][0]["vacina"], "De hoje", "{l}");
    let l = certo(&b, "GET", &format!("{rota}&ate={ontem}"), json!({})).await;
    assert_eq!(l["itens"], json!([]));
    recusa(&b, "GET", "/vacinas/vencendo?de=ontem", json!({}), (422, "pedido_invalido")).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn listas_andam_por_pagina_sem_repetir_nem_pular(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let hoje = dia(&b, 0).await;
    for n in 0..35 {
        let corpo =
            json!({ "vacina": format!("Dose {n}"), "aplicada_em": hoje, "proxima_em": dia(&b, 5).await });
        certo(&b, "POST", &format!("/pacientes/{p}/vacinas"), corpo).await;
        let t = certo(
            &b,
            "POST",
            &format!("/pacientes/{p}/tratamentos"),
            json!({ "nome": format!("Ciclo {n}"), "total": 2 }),
        )
        .await;
        certo(&b, "POST", &format!("/tratamentos/{}/sessoes", id(&t)), json!({ "como": "feita" })).await;
        certo(
            &b,
            "POST",
            &format!("/pacientes/{p}/avaliacoes"),
            json!({ "ficha": "antropometria", "valores": { "peso": 70 } }),
        )
        .await;
    }
    for rota in [
        format!("/pacientes/{p}/vacinas"),
        "/vacinas/vencendo".into(),
        format!("/pacientes/{p}/tratamentos"),
        "/tratamentos/acabando".into(),
        "/tratamentos".into(),
        format!("/pacientes/{p}/avaliacoes"),
    ] {
        let um = certo(&b, "GET", &rota, json!({})).await;
        let cursor = um["cursor"].as_str().unwrap_or_else(|| panic!("{rota} sem cursor"));
        let dois = certo(&b, "GET", &format!("{rota}?cursor={cursor}"), json!({})).await;
        assert!(dois["cursor"].is_null(), "{rota}");
        let mut ids: Vec<String> =
            [&um, &dois].iter().flat_map(|v| v["itens"].as_array().unwrap()).map(id).collect();
        assert_eq!(ids.len(), 35, "{rota}");
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 35, "{rota} repetiu");
        recusa(&b, "GET", &format!("{rota}?cursor=lixo"), json!({}), (422, "pedido_invalido")).await;
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sessao_conta_uma_vez_por_atendimento_e_para_no_total(dono: PgPool) {
    let b = banca(dono).await;
    areas_da(&b, b.casas[0].id, &["fisioterapia"]).await;
    let p = b.casas[0].paciente;
    let rota = format!("/pacientes/{p}/tratamentos");
    let corpo = json!({ "nome": "Ombro direito", "total": 3, "objetivo": "Pentear o cabelo", "area": "fisioterapia" });
    vai_e_volta(&b, "POST", &rota, corpo.clone()).await;
    let t = certo(&b, "POST", &rota, corpo).await;
    let abriu = b.passo(0).await;
    assert_eq!((&t["feitas"], &t["profissional"]["id"]), (&json!(0), &json!(b.casas[0].profissional)));
    let dele = format!("/tratamentos/{}", id(&t));
    let sessoes = format!("{dele}/sessoes");

    let a = atendimento(&b, p).await;
    // Dois toques ao mesmo tempo no mesmo atendimento.
    let c = json!({ "como": "feita", "atendimento_id": a });
    let (um, dois) =
        tokio::join!(quem_atende(&b, "POST", &sessoes, c.clone()), quem_atende(&b, "POST", &sessoes, c));
    let (bom, ruim) = if um.0 == S::CREATED { (um, dois) } else { (dois, um) };
    assert_eq!((bom.0, codigo(&ruim)), (S::CREATED, (409, "ja_contada")), "{} {}", bom.1, ruim.1);
    assert_eq!(bom.1["feitas"], 1);
    let (_, previa) =
        vai_e_volta(&b, "POST", &sessoes, json!({ "como": "faltou", "nota": "Avisou tarde" })).await;
    assert!(!previa.to_string().contains("Avisou tarde"), "a prévia não leva a nota: {previa}");
    let v = certo(&b, "POST", &sessoes, json!({ "como": "faltou" })).await;
    assert_eq!((&v["feitas"], &v["faltas"]), (&json!(1), &json!(1)), "falta não conta como feita");
    let v = certo(&b, "POST", &sessoes, json!({ "como": "feita" })).await;
    let ns: Vec<&Value> = v["sessoes"].as_array().unwrap().iter().map(|s| &s["n"]).collect();
    assert_eq!(ns, [&json!(1), &Value::Null, &json!(2)], "{v}");

    // Já dá para ver quem está acabando, sem objetivo nem nota.
    let (st, l) = b.pede(0, Recepcao, "GET", "/tratamentos/acabando", None).await;
    assert_eq!(
        (st, &l["itens"][0]["restam"], &l["itens"][0]["feitas"]),
        (S::OK, &json!(1), &json!(2)),
        "{l}"
    );
    assert!(!l.to_string().contains("cabelo"), "{l}");
    // O nome quem escreve é quem atende: a recepção tem a pessoa, a profissão e a conta.
    assert_eq!((&l["itens"][0]["nome"], &l["itens"][0]["area"]), (&Value::Null, &json!("fisioterapia")));
    assert!(!l.to_string().contains("Ombro"), "{l}");
    let l = certo(&b, "GET", "/tratamentos/acabando", json!({})).await;
    assert_eq!(l["itens"][0]["nome"], "Ombro direito", "{l}");

    let ultima = certo(&b, "POST", &sessoes, json!({ "como": "feita" })).await;
    recusa(&b, "POST", &sessoes, json!({ "como": "feita" }), (409, "completo")).await;
    recusa(&b, "PATCH", &dele, json!({ "versao": ultima["versao"], "total": 2 }), (409, "ja_fez_mais")).await;
    let sai = format!("{sessoes}/{}", id(ultima["sessoes"].as_array().unwrap().last().unwrap()));
    vai_e_volta(&b, "DELETE", &sai, json!({})).await;
    let v = certo(&b, "GET", &rota, json!({})).await["itens"][0].clone();
    assert_eq!(v["feitas"], 3);
    vai_e_volta(
        &b,
        "PATCH",
        &dele,
        json!({ "versao": v["versao"], "situacao": "terminado", "objetivo": null }),
    )
    .await;
    let v = certo(&b, "GET", &rota, json!({})).await["itens"][0].clone();
    certo(&b, "PATCH", &dele, json!({ "versao": v["versao"], "situacao": "parado" })).await;
    recusa(&b, "POST", &sessoes, json!({ "como": "faltou" }), (409, "parado")).await;
    // Com sessão contada, abrir não volta atrás.
    let (_, r) = b.volta(0, Profissional, abriu, "desfazer").await;
    assert_eq!(r["pode"], false, "{r}");

    let raul = outra_pessoa(&b).await;
    let outro =
        certo(&b, "POST", &format!("/pacientes/{raul}/tratamentos"), json!({ "nome": "Joelho", "total": 5 }))
            .await;
    encerra(&b, a).await;
    let a2 = atendimento(&b, p).await;
    recusa(
        &b,
        "POST",
        &format!("/tratamentos/{}/sessoes", id(&outro)),
        json!({ "como": "feita", "atendimento_id": a2 }),
        (404, "nao_encontrado"),
    )
    .await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn os_tratamentos_da_clinica_vem_do_mais_perto_do_fim(dono: PgPool) {
    let b = banca(dono).await;
    areas_da(&b, b.casas[0].id, &["fisioterapia"]).await;
    let (raul, (davi, dele)) = (outra_pessoa(&b).await, colega(&b).await);
    let abre = async |p: Uuid, nome: &str, total: i32, quem: Uuid| {
        let c = json!({ "nome": nome, "total": total, "objetivo": "Pentear o cabelo", "area": "fisioterapia", "profissional_id": quem });
        id(&certo(&b, "POST", &format!("/pacientes/{p}/tratamentos"), c).await)
    };
    let (eu, nair) = (b.casas[0].profissional, b.casas[0].paciente);
    let ombro = abre(nair, "Ombro", 10, eu).await;
    let joelho = abre(raul, "Joelho", 3, davi).await;
    let coluna = abre(raul, "Coluna", 3, eu).await;
    let conta = async |t: &str, como: &str| {
        certo(&b, "POST", &format!("/tratamentos/{t}/sessoes"), json!({ "como": como })).await
    };
    conta(&joelho, "feita").await;
    conta(&joelho, "faltou").await;
    let v = conta(&joelho, "feita").await;
    let v2 = certo(
        &b,
        "PATCH",
        &format!("/tratamentos/{joelho}"),
        json!({ "versao": v["versao"], "nome": "Joelho direito" }),
    )
    .await;

    let (st, l) = b.pede(0, Recepcao, "GET", "/tratamentos", None).await;
    assert_eq!(st, S::OK, "{l}");
    let nomes = |l: &Value| -> Vec<String> {
        l["itens"].as_array().unwrap().iter().map(|t| t["nome"].as_str().unwrap().to_owned()).collect()
    };
    assert!(l["itens"].as_array().unwrap().iter().all(|t| t["nome"].is_null()), "{l}");
    let dela = certo(&b, "GET", "/tratamentos", json!({})).await;
    assert_eq!(nomes(&dela), ["Joelho direito", "Coluna", "Ombro"], "{dela}");
    let j = &l["itens"][0];
    assert_eq!(
        [&j["total"], &j["feitas"], &j["faltas"], &j["restam"], &j["versao"], &j["area"], &j["situacao"]],
        [
            &json!(3),
            &json!(2),
            &json!(1),
            &json!(1),
            &v2["versao"],
            &json!("fisioterapia"),
            &json!("andando")
        ]
    );
    assert_eq!((&j["paciente"]["nome"], &j["profissional"]["id"]), (&json!("Raul Pimenta"), &json!(davi)));
    assert!(j["ultima"].is_string() && l["itens"][1]["ultima"].is_null(), "{l}");
    assert!(!l.to_string().contains("cabelo"), "o objetivo é prontuário: {l}");
    assert!(j.get("meu").is_none(), "quem não atende não tem os seus: {l}");

    // Quem atende sabe quais são os seus, e vê só eles se quiser.
    let l = certo(&b, "GET", "/tratamentos", json!({})).await;
    let meus: Vec<bool> =
        l["itens"].as_array().unwrap().iter().map(|t| t["meu"].as_bool().unwrap()).collect();
    assert_eq!(meus, [false, true, true]);
    assert_eq!(nomes(&certo(&b, "GET", "/tratamentos?meus=true", json!({})).await), ["Coluna", "Ombro"]);
    let l = b.pede_com("lumiar", Some(&dele), "GET", "/tratamentos?meus=true", None).await.1;
    assert_eq!(nomes(&l), ["Joelho direito"]);
    let l = b.pede(0, Recepcao, "GET", "/tratamentos?meus=true", None).await.1;
    assert_eq!(l["itens"], json!([]));

    for (t, s) in [(&ombro, "parado"), (&coluna, "terminado")] {
        certo(&b, "PATCH", &format!("/tratamentos/{t}"), json!({ "versao": 1, "situacao": s })).await;
        let l = certo(&b, "GET", &format!("/tratamentos?situacao={s}"), json!({})).await;
        assert_eq!((nomes(&l).len(), &l["itens"][0]["id"]), (1, &json!(t)), "{l}");
    }
    assert_eq!(nomes(&certo(&b, "GET", "/tratamentos", json!({})).await), ["Joelho direito"]);
    let r = quem_atende(&b, "GET", "/tratamentos?situacao=perdido", json!({})).await;
    assert_eq!(r.0, S::UNPROCESSABLE_ENTITY);
    veste(&b, 1, "/tratamentos").await;
    for s in ["andando", "parado", "terminado"] {
        let l = b.pede(1, Profissional, "GET", &format!("/tratamentos?situacao={s}"), None).await;
        assert_eq!((l.0, &l.1["itens"]), (S::OK, &json!([])), "o vizinho não vê nada");
    }
}

async fn horario(b: &apoio::Banca, tipo: Uuid, dias: i32, situacao: &str) -> Uuid {
    let (c, id) = (&b.casas[0], novo_id());
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, criado_por) \
         values ($1, $2, $3, $4, $5, now() + make_interval(days => $6), now() + make_interval(days => $6, mins => 40), $7, true, $2)",
    )
    .bind(c.id)
    .bind(id)
    .bind(c.paciente)
    .bind(c.profissional)
    .bind(tipo)
    .bind(dias)
    .bind(situacao)
    .execute(&b.dono)
    .await
    .unwrap();
    id
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_agenda_sabe_qual_sessao_e_cada_horario(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let tipo = novo_id();
    sqlx::query(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Sessão', 40)",
    )
    .bind(b.casas[0].id)
    .bind(tipo)
    .execute(&b.dono)
    .await
    .unwrap();
    let t = certo(&b, "POST", &format!("/pacientes/{p}/tratamentos"), json!({ "nome": "Ombro", "total": 4 }))
        .await;
    let sessoes = format!("/tratamentos/{}/sessoes", id(&t));
    let semana = horario(&b, tipo, -7, "finalizado").await;
    let quando: String = sqlx::query_scalar("select to_char(now() - interval '7 days', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') from (select set_config('TimeZone', 'UTC', false)) x")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    certo(&b, "POST", &sessoes, json!({ "como": "feita", "quando": quando })).await;
    let marcados = [
        horario(&b, tipo, 1, "confirmado").await,
        horario(&b, tipo, 2, "cancelado").await,
        horario(&b, tipo, 3, "marcado").await,
        horario(&b, tipo, 5, "marcado").await,
        horario(&b, tipo, 8, "marcado").await,
    ];
    let rota = format!("/tratamentos/na-agenda?de={}&ate={}", dia(&b, -10).await, dia(&b, 20).await);
    let (st, l) = b.pede(0, Recepcao, "GET", &rota, None).await;
    assert_eq!(st, S::OK, "{l}");
    let lidos: Vec<(String, i64)> = l["itens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["compromisso_id"].as_str().unwrap().to_owned(), i["n"].as_i64().unwrap()))
        .collect();
    // O cancelado não conta, e o quinto horário passa das quatro combinadas.
    let certos: Vec<(String, i64)> = [(semana, 1), (marcados[0], 2), (marcados[2], 3), (marcados[3], 4)]
        .iter()
        .map(|(i, n)| (i.to_string(), *n))
        .collect();
    assert_eq!(lidos, certos, "{l}");
    assert_eq!((&l["itens"][0]["total"], &l["itens"][0]["nome"]), (&json!(4), &Value::Null));
    // Olhar só um pedaço da frente dá o mesmo número.
    let rota = format!("/tratamentos/na-agenda?de={}&ate={}", dia(&b, 5).await, dia(&b, 5).await);
    let l = certo(&b, "GET", &rota, json!({})).await;
    assert_eq!((l["itens"].as_array().unwrap().len(), &l["itens"][0]["n"]), (1, &json!(4)), "{l}");
    assert_eq!(l["itens"][0]["nome"], "Ombro");
    let longe = format!("/tratamentos/na-agenda?de={}&ate={}", dia(&b, 0).await, dia(&b, 90).await);
    recusa(&b, "GET", &longe, json!({}), (422, "periodo_invalido")).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn aplicacao_soma_avisa_do_limite_e_recusa_lote_vencido(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/aplicacoes", b.casas[0].paciente);
    let (hoje, ontem) = (dia(&b, 0).await, dia(&b, -1).await);
    let ponto = |n: &str, q: f64, validade: &str| json!({ "id": n, "x": 0.4, "y": 0.2, "produto": "Toxina", "lote": "C77", "validade": validade, "quantidade": q, "unidade": "U", "plano": "músculo" });
    let corpo = json!({ "desenho": "rosto", "pontos": [ponto("a", 2.5, &hoje), ponto("b", 2.5, &hoje)], "limites": [{ "produto": "toxina", "maximo": 4 }] });
    vai_e_volta(&b, "POST", &rota, corpo.clone()).await;
    let v = certo(&b, "POST", &rota, corpo.clone()).await;
    assert_eq!(v["somas"], json!([{ "produto": "Toxina", "unidade": "U", "total": 5.0 }]), "{v}");
    assert_eq!(v["avisos"].as_array().unwrap().len(), 1, "passou do limite: avisa, e grava do mesmo jeito");
    let mut ruim = corpo.clone();
    ruim["pontos"][1] = ponto("b", 1.0, &ontem);
    recusa(&b, "POST", &rota, ruim.clone(), (422, "lote_vencido")).await;
    let dela = format!("/aplicacoes/{}", id(&v));
    ruim["versao"] = 1.into();
    recusa(&b, "PUT", &dela, ruim, (422, "lote_vencido")).await;
    let mut menos = corpo.clone();
    menos["pontos"] = json!([ponto("a", 3.0, &hoje)]);
    menos["versao"] = 1.into();
    vai_e_volta(&b, "PUT", &dela, menos).await;

    let antes = conta(&b, "select count(*) from aplicacoes").await;
    let r = certo(&b, "POST", &format!("{dela}/repetir"), json!({})).await;
    assert_eq!(conta(&b, "select count(*) from aplicacoes").await, antes, "repetir não grava");
    for (n, p) in r["pontos"].as_array().unwrap().iter().enumerate() {
        assert_eq!(
            (&p["lote"], &p["validade"], &p["quantidade"]),
            (&Value::Null, &Value::Null, &json!(2.5)),
            "{r}"
        );
        assert_ne!(p["id"], v["pontos"][n]["id"]);
    }
    // O que volta entra direto no registro novo.
    let novo = json!({ "desenho": r["desenho"], "pontos": r["pontos"], "limites": r["limites"] });
    certo(&b, "POST", &rota, novo).await;
    let (_, token) = colega(&b).await;
    let mut dele = corpo;
    dele["versao"] = 1.into();
    let r = b.pede_com("lumiar", Some(&token), "PUT", &dela, Some(dele)).await;
    assert_eq!(codigo(&r), (403, "sem_acesso"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dose_do_animal_fala_com_o_tutor(dono: PgPool) {
    let b = banca(dono).await;
    let (c, thor, tutor) = (&b.casas[0], outra_pessoa(&b).await, novo_id());
    sqlx::query("insert into tutores (clinica_id, id, nome, telefone) values ($1, $2, 'Ana Prado', '(11) 90000-0300')")
        .bind(c.id)
        .bind(tutor)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("update pacientes set nome = 'Thor' where id = $1")
        .bind(thor)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query(
        "insert into animais (clinica_id, paciente_id, tutor_id, especie) values ($1, $2, $3, 'cao')",
    )
    .bind(c.id)
    .bind(thor)
    .bind(tutor)
    .execute(&b.dono)
    .await
    .unwrap();
    let (hoje, logo) = (dia(&b, 0).await, dia(&b, 5).await);
    for p in [thor, c.paciente] {
        let corpo = json!({ "vacina": "Antirrábica", "aplicada_em": hoje, "proxima_em": logo });
        certo(&b, "POST", &format!("/pacientes/{p}/vacinas"), corpo).await;
    }
    let (_, l) = b.pede(0, Recepcao, "GET", "/vacinas/vencendo", None).await;
    let de =
        |p: Uuid| l["itens"].as_array().unwrap().iter().find(|i| i["paciente"]["id"] == json!(p)).unwrap();
    let bicho = de(thor);
    assert_eq!(
        bicho["tutor"],
        json!({ "id": tutor, "nome": "Ana Prado", "telefone": "(11) 90000-0300" }),
        "{l}"
    );
    assert_eq!(bicho["telefone"], "(11) 90000-0300");
    let recado = bicho["mensagem"].as_str().unwrap();
    assert!(recado.starts_with("Olá, Ana. A próxima dose de Antirrábica de Thor é em "), "{recado}");
    // Do animal, o tutor é chamado pela vacina. Da gente, na mesma clínica, a recepção não vê qual é.
    let gente = de(c.paciente);
    assert_eq!((&bicho["vacina"], &gente["vacina"]), (&json!("Antirrábica"), &Value::Null));
    assert!(
        gente["tutor"].is_null() && gente["mensagem"].as_str().unwrap().starts_with("Olá. A próxima visita"),
        "{gente}"
    );
}

/// Quem foi atendido no dia não faltou nele, e falta anotada nunca se chama sessão contada.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn falta_nao_cabe_em_dia_atendido(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let t = certo(
        &b,
        "POST",
        &format!("/pacientes/{}/tratamentos", c.paciente),
        json!({ "nome": "Joelho", "total": 8 }),
    )
    .await;
    let rota = format!("/tratamentos/{}/sessoes", id(&t));
    certo(&b, "POST", &rota, json!({ "como": "desmarcou" })).await;
    sqlx::query(
        "insert into atendimentos (clinica_id, id, paciente_id, profissional_id, texto) values ($1, gen_random_uuid(), $2, $3, 'Veio e fez a série.')",
    )
    .bind(c.id).bind(c.paciente).bind(c.profissional).execute(&b.dono).await.unwrap();
    recusa(&b, "POST", &rota, json!({ "como": "faltou" }), (409, "ja_atendido")).await;
    let ontem = OffsetDateTime::now_utc() - Duration::days(2);
    let ontem = ontem.format(&Rfc3339).unwrap();
    certo(&b, "POST", &rota, json!({ "como": "faltou", "quando": ontem })).await;
    let v = certo(&b, "POST", &rota, json!({ "como": "feita" })).await;
    assert_eq!(v["feitas"], 1, "{v}");
    let acoes: Vec<String> = sqlx::query_scalar(
        "select acao from auditoria where clinica_id = $1 and acao in ('contou_sessao', 'anotou_falta', 'anotou_desmarque') order by quando, id",
    )
    .bind(c.id).fetch_all(&b.dono).await.unwrap();
    assert_eq!(acoes, ["anotou_desmarque", "anotou_falta", "contou_sessao"]);
}

/// Nenhuma dose antes de nascer, a mesma dose no mesmo dia pergunta, e se tira no dia em que foi anotada, com qualquer data.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dose_errada_nao_entra_e_sai_no_dia(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let rota = format!("/pacientes/{p}/vacinas");
    cadastro(&b, "2024-06-10", None).await;
    let nova = |em: &str| json!({ "id": novo_id(), "vacina": "Tétano", "aplicada_em": em });
    recusa(&b, "POST", &rota, nova("2024-06-09"), (422, "antes_do_nascimento")).await;
    let v = certo(&b, "POST", &rota, nova("2024-06-10")).await;
    assert_eq!(v["pode_apagar"], true, "{v}");
    let dela = format!("/vacinas/{}", id(&v));
    recusa(
        &b,
        "PATCH",
        &dela,
        json!({ "versao": 1, "aplicada_em": "2024-01-01" }),
        (422, "antes_do_nascimento"),
    )
    .await;
    let mut outra = nova("2024-06-10");
    outra["vacina"] = json!("tetano");
    recusa(&b, "POST", &rota, outra.clone(), (409, "ja_anotada")).await;
    outra["outra"] = json!(true);
    let outra = certo(&b, "POST", &rota, outra).await;
    // A data errada é a que mais se tira: vale o dia em que foi anotada.
    certo(&b, "DELETE", &dela, json!({ "versao": 1 })).await;
    sqlx::query("update vacinas set criada_em = now() - interval '2 days'").execute(&b.dono).await.unwrap();
    let v = certo(&b, "GET", &rota, json!({})).await["itens"][0].clone();
    assert_eq!(v["pode_apagar"], false, "{v}");
    recusa(
        &b,
        "DELETE",
        &format!("/vacinas/{}", id(&outra)),
        json!({ "versao": v["versao"] }),
        (409, "passou_o_dia"),
    )
    .await;
}

/// O peso do animal se compara com a espécie e com o último peso dele. O estranho pergunta, o impossível não entra.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn peso_do_animal_se_confere(dono: PgPool) {
    let b = banca(dono).await;
    b.atende(&["veterinaria"]).await;
    let c = &b.casas[0];
    sqlx::query(
        "with t as (insert into tutores (clinica_id, id, nome) values ($1, gen_random_uuid(), 'Rita Lemos') returning id) \
         insert into animais (clinica_id, paciente_id, tutor_id, especie) select $1, $2, id, 'gato' from t",
    )
    .bind(c.id)
    .bind(c.paciente)
    .execute(&b.dono)
    .await
    .unwrap();
    let rota = format!("/pacientes/{}/avaliacoes", c.paciente);
    let nova = |v: Value, certo: bool| json!({ "id": novo_id(), "ficha": "sinais_animal", "valores": v, "conferido": certo });
    recusa(&b, "POST", &rota, nova(json!({ "peso": 34 }), true), (422, "medida_impossivel")).await;
    recusa(&b, "POST", &rota, nova(json!({ "peso": 14 }), false), (409, "confira_medida")).await;
    let v = certo(&b, "POST", &rota, nova(json!({ "peso": 4.2 }), false)).await;
    recusa(&b, "POST", &rota, nova(json!({ "peso": 2.4 }), false), (409, "confira_medida")).await;
    certo(&b, "POST", &rota, nova(json!({ "peso": 2.4 }), true)).await;
    // Mudar outra coisa na mesma medida não pergunta do peso de novo.
    let dela = format!("/avaliacoes/{}", id(&v));
    certo(
        &b,
        "PATCH",
        &dela,
        json!({ "versao": v["versao"], "valores": { "peso": 4.2, "temperatura": 38.4 } }),
    )
    .await;
    recusa(&b, "PATCH", &dela, json!({ "versao": 2, "valores": { "peso": 42 } }), (422, "medida_impossivel"))
        .await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_o_peso_de_hoje_usa_a_ultima_altura_do_adulto(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let rota = format!("/pacientes/{p}/avaliacoes");
    cadastro(&b, "1986-01-10", Some("feminino")).await;
    let com = |v: Value| json!({ "ficha": "antropometria", "valores": v });
    certo(&b, "POST", &rota, com(json!({ "peso": 70, "altura": 170 }))).await;
    // 72 / 1,7² = 24,9: o índice é o do peso de hoje, e não o da primeira vez.
    let viva = json!({ "paciente_id": p, "valores": { "peso": 72 } });
    let v = certo(&b, "POST", "/fichas/antropometria/conta", viva.clone()).await;
    assert_eq!(v["contas"]["imc"], 24.9, "{v}");
    let v = certo(&b, "POST", &rota, com(json!({ "peso": 72 }))).await;
    assert_eq!(v["contas"]["imc"], 24.9, "{v}");
    assert!(
        v["valores"].get("altura").is_none(),
        "a altura de antes entra na conta, e não vira medida de hoje"
    );

    // Criança cresce: a altura de antes não serve, e a conta pede a de hoje.
    cadastro(&b, "2018-01-10", Some("feminino")).await;
    let v = certo(&b, "POST", "/fichas/antropometria/conta", viva).await;
    assert!(v["contas"].get("imc").is_none_or(Value::is_null) && v["faltou"]["imc"].is_string(), "{v}");
}
