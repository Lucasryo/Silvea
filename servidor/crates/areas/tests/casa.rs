//! Para casa e as metas do tratamento. O lado do celular está em `documentos`: aqui as marcas entram pelo banco.
#![allow(clippy::unwrap_used, clippy::panic)]
mod comum;
use comum::*;
use nucleo::novo_id;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Marca `vez` do item, `ha` dias atrás.
async fn marca(b: &apoio::Banca, programa: &str, item: &Value, ha: i32, vez: i16, nota: Option<i16>) {
    sqlx::query(
        "insert into casa_marcas (clinica_id, id, programa_id, item_id, item, pergunta, dia, vez, quando, nota) \
         select $1, $2, $3, $4, $5, $6, (now() at time zone c.fuso)::date - $7, $8, now() - make_interval(days => $7), $9 \
         from clinicas c where c.id = $1",
    )
    .bind(b.casas[0].id)
    .bind(novo_id())
    .bind(programa.parse::<Uuid>().unwrap())
    .bind(item["id"].as_str().unwrap().parse::<Uuid>().unwrap())
    .bind(item["nome"].as_str().unwrap())
    .bind(item["pergunta"].as_str())
    .bind(ha)
    .bind(vez)
    .bind(nota)
    .execute(&b.dono)
    .await
    .unwrap();
}

/// O programa começou há `dias`, com o combinado de agora valendo desde lá.
async fn comecou(b: &apoio::Banca, programa: &str, dias: i32) {
    sqlx::query(
        "update casa_programas p set de = (now() at time zone c.fuso)::date - $2, andando_desde = (now() at time zone c.fuso)::date - $2, \
             itens = (select jsonb_agg(i.v || jsonb_build_object('desde', (now() at time zone c.fuso)::date - $2) order by i.n) \
                 from jsonb_array_elements(p.itens) with ordinality i(v, n)) from clinicas c where c.id = p.clinica_id and p.id = $1",
    )
    .bind(programa.parse::<Uuid>().unwrap())
    .bind(dias)
    .execute(&b.dono)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn programa_do_comeco_ao_fim(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/para-casa", b.casas[0].paciente);
    let (hoje, daqui) = (dia(&b, 0).await, dia(&b, 20).await);
    let corpo = json!({ "id": novo_id(), "nome": " Ombro em casa ", "ate": daqui, "recado": "Pare se doer muito", "itens": [
        { "tipo": "fazer", "nome": "Pêndulo", "como": "Incline o corpo", "quantas": "3 vezes de 12", "vezes_por_dia": 2, "pergunta": "dor" },
        { "tipo": "registrar", "nome": "O que comeu", "dias": [5, 1, 1] },
    ] });
    let (st, v) = quem_atende(&b, "POST", &rota, corpo.clone()).await;
    assert_eq!(
        (st, &v["nome"], &v["de"], &v["ate"], &v["situacao"]),
        (S::CREATED, &json!("Ombro em casa"), &json!(hoje), &json!(daqui), &json!("andando")),
        "{v}"
    );
    assert_eq!((&v["itens"][1]["dias"], &v["itens"][0]["desde"]), (&json!([1, 5]), &json!(hoje)));
    assert_eq!(
        v["resumo"],
        json!({ "feitos_7d": 0, "esperados_7d": 0, "ultimo_em": null, "dor_media_7d": null, "humor_media_7d": null }),
        "hoje ainda dá tempo, não é falta"
    );
    // O mesmo id, por queda de rede.
    let (st, de_novo) = quem_atende(&b, "POST", &rota, corpo).await;
    assert_eq!((st, &de_novo), (S::OK, &v));
    let outra = format!("/pacientes/{}/para-casa", outra_pessoa(&b).await);
    let alheio = json!({ "id": v["id"], "nome": "Outro", "itens": [{ "tipo": "fazer", "nome": "Andar" }] });
    recusa(&b, "POST", &outra, alheio, (404, "nao_encontrado")).await;

    let dele = format!("/para-casa/{}", id(&v));
    let mut novo = json!({ "versao": 1, "nome": "Ombro", "de": v["de"], "ate": null, "itens": v["itens"], "recado": null });
    let (st, v) = quem_atende(&b, "PUT", &dele, novo.clone()).await;
    assert_eq!(
        (st, &v["versao"], &v["ate"], &v["recado"]),
        (S::OK, &json!(2), &Value::Null, &Value::Null),
        "{v}"
    );
    recusa(&b, "PUT", &dele, novo.clone(), (409, "versao_antiga")).await;
    recusa(&b, "POST", &format!("{dele}/encerrar"), json!({ "versao": 1 }), (409, "versao_antiga")).await;
    recusa(&b, "POST", &format!("{dele}/retomar"), json!({ "versao": 2 }), (409, "andando")).await;
    let v = certo(&b, "POST", &format!("{dele}/encerrar"), json!({ "versao": 2 })).await;
    assert_eq!((&v["situacao"], &v["versao"]), (&json!("encerrado"), &json!(3)));
    novo["versao"] = 3.into();
    recusa(&b, "PUT", &dele, novo, (409, "encerrado")).await;
    recusa(&b, "POST", &format!("{dele}/encerrar"), json!({ "versao": 3 }), (409, "encerrado")).await;
    let ontem = dia(&b, -1).await;
    recusa(
        &b,
        "POST",
        &format!("{dele}/retomar"),
        json!({ "versao": 3, "ate": ontem }),
        (409, "data_passou"),
    )
    .await;
    let v = certo(&b, "POST", &format!("{dele}/retomar"), json!({ "versao": 3, "ate": daqui })).await;
    assert_eq!(
        (&v["situacao"], &v["ate"], &v["encerrado_em"]),
        (&json!("andando"), &json!(daqui), &Value::Null)
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn programa_errado_diz_o_que_falta(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/para-casa", b.casas[0].paciente);
    let item = |mais: Value| {
        let mut i = json!({ "tipo": "fazer", "nome": "Andar" });
        i.as_object_mut().unwrap().extend(mais.as_object().unwrap().clone());
        i
    };
    let com = |itens: Vec<Value>| json!({ "nome": "Em casa", "itens": itens });
    for (corpo, codigo_certo) in [
        (com(vec![]), "sem_item"),
        (com((0..21).map(|_| item(json!({}))).collect()), "itens_demais"),
        (com(vec![item(json!({ "vezes_por_dia": 0 }))]), "fora_da_faixa"),
        (com(vec![item(json!({ "dias": [-1] }))]), "dia_invalido"),
        (com(vec![item(json!({ "como": "x".repeat(1001) }))]), "texto_longo"),
        (
            json!({ "nome": "Em casa", "de": dia(&b, 3).await, "ate": dia(&b, 1).await, "itens": [item(json!({}))] }),
            "datas_trocadas",
        ),
    ] {
        let r = quem_atende(&b, "POST", &rota, corpo).await;
        assert_eq!(codigo(&r), (422, codigo_certo), "{}", r.1);
        let frase = r.1["erro"]["mensagem"].as_str().unwrap();
        assert!(!frase.contains(['_', '—', '!']), "{frase}");
    }
    assert_eq!(conta(&b, "select count(*) from casa_programas").await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_resumo_conta_sete_dias_e_nao_cobra_o_de_hoje(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/para-casa", b.casas[0].paciente);
    let itens = json!([
        { "tipo": "fazer", "nome": "Pêndulo", "vezes_por_dia": 2, "pergunta": "dor" },
        { "tipo": "registrar", "nome": "Como foi o dia", "pergunta": "humor" },
    ]);
    let v = certo(&b, "POST", &rota, json!({ "nome": "Em casa", "itens": itens })).await;
    let (prog, exercicio, diario) = (id(&v), &v["itens"][0], &v["itens"][1]);
    comecou(&b, &prog, 30).await;
    for (item, ha, vez, nota) in [
        (exercicio, 0, 1, Some(4)),
        (exercicio, 1, 1, Some(6)),
        (exercicio, 1, 2, Some(6)),
        (diario, 2, 1, Some(8)),
        // Fora dos sete dias.
        (exercicio, 7, 1, Some(10)),
    ] {
        marca(&b, &prog, item, ha, vez, nota).await;
    }
    let l = certo(&b, "GET", &rota, json!({})).await;
    let r = &l["itens"][0]["resumo"];
    // Seis dias fechados de três, e mais a única de hoje.
    assert_eq!(
        (&r["feitos_7d"], &r["esperados_7d"], &r["dor_media_7d"], &r["humor_media_7d"]),
        (&json!(4), &json!(19), &json!(5.3), &json!(8)),
        "{r}"
    );
    assert!(r["ultimo_em"].is_string());

    let l = certo(&b, "GET", &format!("/para-casa/{prog}/registros"), json!({})).await;
    let notas: Vec<i64> =
        l["itens"].as_array().unwrap().iter().map(|m| m["nota"].as_i64().unwrap()).collect();
    assert_eq!((notas.len(), notas[0], notas[4]), (5, 4, 10), "do mais novo: {l}");
    assert_eq!((&l["itens"][0]["item"], &l["cursor"]), (&json!("Pêndulo"), &Value::Null));

    // Desmarcada sai da conta e da lista, e continua no banco.
    sqlx::query("update casa_marcas set desmarcada_em = now() where nota = 4")
        .execute(&b.dono)
        .await
        .unwrap();
    let l = certo(&b, "GET", &rota, json!({})).await;
    assert_eq!(l["itens"][0]["resumo"]["feitos_7d"], 3);
    assert_eq!(conta(&b, "select count(*) from casa_marcas").await, 5);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn registros_andam_por_pagina(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/para-casa", b.casas[0].paciente);
    let itens = json!([{ "tipo": "fazer", "nome": "Andar", "vezes_por_dia": 6 }]);
    let v = certo(&b, "POST", &rota, json!({ "nome": "Em casa", "itens": itens })).await;
    for ha in 0..6 {
        for vez in 1..=6 {
            marca(&b, &id(&v), &v["itens"][0], ha, vez, None).await;
        }
    }
    let rota = format!("/para-casa/{}/registros", id(&v));
    let um = certo(&b, "GET", &rota, json!({})).await;
    let dois =
        certo(&b, "GET", &format!("{rota}?cursor={}", um["cursor"].as_str().unwrap()), json!({})).await;
    let ids: std::collections::BTreeSet<String> =
        [&um, &dois].iter().flat_map(|p| p["itens"].as_array().unwrap()).map(id).collect();
    assert_eq!((ids.len(), &dois["cursor"]), (36, &Value::Null), "nenhum repetido nem perdido");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_marca_do_paciente_nao_se_mexe_por_aqui(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/para-casa", b.casas[0].paciente);
    let itens = json!([{ "tipo": "fazer", "nome": "Andar" }]);
    let v = certo(&b, "POST", &rota, json!({ "nome": "Em casa", "itens": itens })).await;
    marca(&b, &id(&v), &v["itens"][0], 0, 1, None).await;
    marca(&b, &id(&v), &v["itens"][0], 2, 1, None).await;
    for sql in ["update casa_marcas set nota = 3", "delete from casa_marcas"] {
        let e = pelo_sql(&b, sql).await;
        assert!(e.contains("permission denied"), "{sql}: {e}");
    }
    let e = pelo_sql(&b, "update casa_marcas set desmarcada_em = now()").await;
    assert!(e.contains("não pode ser alterado"), "a de dois dias atrás não sai: {e}");
    // Com marca, o programa se encerra; não some.
    let passo = b.passo(0).await;
    let (_, p) = b.pede(0, Profissional, "GET", &format!("/passos/{passo}/desfazer"), None).await;
    assert_eq!(p["pode"], false, "{p}");
    assert!(p.to_string().contains("Encerre em vez de apagar"), "{p}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn modelos_por_area(dono: PgPool) {
    let b = banca(dono).await;
    areas_da(&b, b.casas[0].id, &["fisioterapia"]).await;
    let faz = async |nome: &str, area: Value| {
        let itens = json!([{ "tipo": "fazer", "nome": "Ponte" }]);
        certo(&b, "POST", "/para-casa/modelos", json!({ "nome": nome, "area": area, "itens": itens })).await
    };
    let coluna = faz("Coluna", json!("fisioterapia")).await;
    faz("Água", Value::Null).await;
    faz("Diário", json!("nutricao")).await;
    assert!(coluna["itens"][0].get("desde").is_none() && coluna["itens"][0]["id"].is_string(), "{coluna}");
    let nomes = async |q: &str| -> Vec<String> {
        let l = certo(&b, "GET", &format!("/para-casa/modelos{q}"), json!({})).await;
        l["itens"].as_array().unwrap().iter().map(|m| m["nome"].as_str().unwrap().into()).collect()
    };
    assert_eq!(nomes("").await.len(), 3);
    let mut da_fisio = nomes("?area=fisioterapia").await;
    da_fisio.sort();
    assert_eq!(da_fisio, ["Coluna", "Água"]);
    recusa(&b, "GET", "/para-casa/modelos?area=x", json!({}), (422, "area_desconhecida")).await;
    let dele = format!("/para-casa/modelos/{}", id(&coluna));
    assert_eq!(quem_atende(&b, "DELETE", &dele, json!({})).await.0, S::NO_CONTENT);
    recusa(&b, "DELETE", &dele, json!({}), (404, "nao_encontrado")).await;
    // Do modelo nasce um programa: os itens servem do jeito que vieram.
    let rota = format!("/pacientes/{}/para-casa", b.casas[0].paciente);
    let v = certo(&b, "POST", &rota, json!({ "nome": "Coluna", "itens": coluna["itens"] })).await;
    assert_eq!(v["itens"][0]["id"], coluna["itens"][0]["id"]);

    sqlx::query(
        "insert into casa_modelos (clinica_id, id, nome, itens, criado_por) \
         select m.clinica_id, gen_random_uuid(), 'Mais um', m.itens, m.criado_por from casa_modelos m cross join generate_series(1, 49)",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    let corpo = json!({ "nome": "Demais", "itens": [{ "tipo": "fazer", "nome": "Ponte" }] });
    recusa(&b, "POST", "/para-casa/modelos", corpo, (422, "modelos_demais")).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn meta_em_numero_e_em_palavra(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/tratamentos", b.casas[0].paciente);
    let t = id(&certo(&b, "POST", &rota, json!({ "nome": "Joelho", "total": 10 })).await);
    let metas = format!("/tratamentos/{t}/metas");
    // Dor que tem de baixar: chega por baixo.
    let dor = json!({ "id": novo_id(), "nome": "Dor", "comeco": 8, "alvo": 2, "unidade": "de 10" });
    let (st, m) = quem_atende(&b, "POST", &metas, dor.clone()).await;
    assert_eq!(
        (st, &m["agora"], &m["chegou"], &m["alvo"]),
        (S::CREATED, &json!(8), &json!(false), &json!(2)),
        "{m}"
    );
    assert_eq!(quem_atende(&b, "POST", &metas, dor).await.0, S::OK, "o mesmo id não duplica");
    let passos = format!("/tratamentos/metas/{}/passos", id(&m));
    let p = json!({ "id": novo_id(), "valor": 5.5, "nota": "Subiu a escada" });
    let m = certo(&b, "POST", &passos, p.clone()).await;
    assert_eq!((&m["agora"], &m["passos"][0]["valor"], &m["versao"]), (&json!(5.5), &json!(5.5), &json!(2)));
    assert_eq!(certo(&b, "POST", &passos, p).await["passos"].as_array().unwrap().len(), 1);
    let m = certo(&b, "POST", &passos, json!({ "valor": 2 })).await;
    assert_eq!((&m["chegou"], &m["situacao"]), (&json!(true), &json!("andando")), "avisa, não decide: {m}");
    let dela = format!("/tratamentos/metas/{}", id(&m));
    recusa(&b, "PATCH", &dela, json!({ "versao": 1, "nome": "Dor ao subir" }), (409, "versao_antiga")).await;
    let palavra = json!({ "versao": 3, "comeco": null, "alvo": "Sem dor", "agora": null });
    recusa(&b, "PATCH", &dela, palavra, (409, "ja_tem_passo")).await;
    let m = certo(&b, "PATCH", &dela, json!({ "versao": 3, "agora": 3 })).await;
    assert_eq!(
        (&m["agora"], &m["chegou"]),
        (&json!(3), &json!(false)),
        "o que a pessoa escreveu depois vale"
    );
    certo(&b, "PATCH", &dela, json!({ "versao": 4, "situacao": "alcancada" })).await;
    recusa(&b, "POST", &passos, json!({ "valor": 1 }), (409, "meta_fechada")).await;

    let m =
        certo(&b, "POST", &metas, json!({ "nome": "Andar", "comeco": "Com apoio", "alvo": "Sozinha" })).await;
    let passos = format!("/tratamentos/metas/{}/passos", id(&m));
    recusa(&b, "POST", &passos, json!({ "valor": 11 }), (422, "fora_da_faixa")).await;
    let m = certo(&b, "POST", &passos, json!({ "valor": 6, "agora": "Só na rua" })).await;
    assert_eq!((&m["agora"], &m["chegou"]), (&json!("Só na rua"), &json!(false)));
    recusa(&b, "POST", &metas, json!({ "nome": "Subir", "comeco": 3, "alvo": "Bem" }), (422, "misturado"))
        .await;
    recusa(&b, "POST", &metas, json!({ "nome": "Subir", "alvo": " " }), (422, "sem_alvo")).await;

    let l = certo(&b, "GET", &rota, json!({})).await;
    assert_eq!(l["itens"][0]["metas"], json!({ "total": 2, "alcancadas": 1 }), "{l}");
    for n in 0..6 {
        certo(&b, "POST", &metas, json!({ "nome": format!("Meta {n}"), "alvo": 1 })).await;
    }
    recusa(&b, "POST", &metas, json!({ "nome": "A nona", "alvo": 1 }), (422, "metas_demais")).await;
    // Deixar uma para trás abre lugar, e ela não volta com a casa cheia.
    certo(&b, "PATCH", &dela, json!({ "versao": 5, "situacao": "deixada" })).await;
    certo(&b, "POST", &metas, json!({ "nome": "A nona", "alvo": 1 })).await;
    recusa(&b, "PATCH", &dela, json!({ "versao": 6, "situacao": "andando" }), (422, "metas_demais")).await;
    let l = certo(&b, "GET", &metas, json!({})).await;
    assert_eq!(l["itens"].as_array().unwrap().last().unwrap()["nome"], "Dor", "a deixada vai para o fim");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn medida_so_sai_no_dia_por_quem_fez_e_com_o_atendimento_aberto(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let t = id(&certo(
        &b,
        "POST",
        &format!("/pacientes/{p}/tratamentos"),
        json!({ "nome": "Joelho", "total": 9 }),
    )
    .await);
    let m =
        id(&certo(&b, "POST", &format!("/tratamentos/{t}/metas"), json!({ "nome": "Dobrar", "alvo": 120 }))
            .await);
    let passos = format!("/tratamentos/metas/{m}/passos");
    let mede = async |corpo: Value| {
        let v = certo(&b, "POST", &passos, corpo).await;
        format!("{passos}/{}", id(v["passos"].as_array().unwrap().last().unwrap()))
    };
    let medida = mede(json!({ "valor": 90 })).await;
    let (_, token) = colega(&b).await;
    let r = b.pede_com("lumiar", Some(&token), "DELETE", &medida, None).await;
    assert_eq!(codigo(&r), (403, "sem_acesso"));
    let v = certo(&b, "DELETE", &medida, json!({})).await;
    assert_eq!(v["passos"], json!([]));

    let velha = mede(json!({ "valor": 91 })).await;
    sqlx::raw_sql(
        "alter table tratamento_meta_passos disable trigger user; \
         update tratamento_meta_passos set criada_em = now() - interval '25 hours'; \
         alter table tratamento_meta_passos enable trigger user",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    recusa(&b, "DELETE", &velha, json!({}), (409, "passou_o_dia")).await;

    let a = atendimento(&b, p).await;
    let na_consulta = mede(json!({ "valor": 95, "atendimento_id": a })).await;
    let alheio = atendimento(&b, outra_pessoa(&b).await).await;
    let corpo = json!({ "valor": 1, "atendimento_id": alheio });
    recusa(&b, "POST", &passos, corpo, (404, "nao_encontrado")).await;
    encerra(&b, a).await;
    recusa(&b, "DELETE", &na_consulta, json!({}), (409, "ja_encerrado")).await;
    recusa(&b, "POST", &passos, json!({ "valor": 1, "atendimento_id": a }), (409, "ja_encerrado")).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn tudo_volta_atras(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let casa = json!({ "nome": "Em casa", "itens": [{ "tipo": "fazer", "nome": "Andar" }] });
    let volta = async |metodo: &str, rota: &str, corpo: Value| {
        let (_, previa) = b.vai_e_volta(Profissional, metodo, rota, corpo).await;
        assert!(!previa["volta"].to_string().contains('_'), "{previa}");
    };
    volta("POST", &format!("/pacientes/{p}/para-casa"), casa.clone()).await;
    let v = certo(&b, "POST", &format!("/pacientes/{p}/para-casa"), casa.clone()).await;
    let dele = format!("/para-casa/{}", id(&v));
    let mut corpo = casa.clone();
    corpo["versao"] = v["versao"].clone();
    volta("PUT", &dele, corpo).await;
    let versao = async || -> Value {
        certo(&b, "GET", &format!("/pacientes/{p}/para-casa"), json!({})).await["itens"][0]["versao"].clone()
    };
    volta("POST", &format!("{dele}/encerrar"), json!({ "versao": versao().await })).await;
    certo(&b, "POST", &format!("{dele}/encerrar"), json!({ "versao": versao().await })).await;
    volta("POST", &format!("{dele}/retomar"), json!({ "versao": versao().await })).await;
    volta("POST", "/para-casa/modelos", casa.clone()).await;
    let m = id(&certo(&b, "POST", "/para-casa/modelos", casa).await);
    volta("DELETE", &format!("/para-casa/modelos/{m}"), json!({})).await;

    let t = id(&certo(
        &b,
        "POST",
        &format!("/pacientes/{p}/tratamentos"),
        json!({ "nome": "Joelho", "total": 9 }),
    )
    .await);
    let metas = format!("/tratamentos/{t}/metas");
    let meta = json!({ "nome": "Dobrar", "alvo": 120 });
    volta("POST", &metas, meta.clone()).await;
    let m = certo(&b, "POST", &metas, meta).await;
    let dela = format!("/tratamentos/metas/{}", id(&m));
    volta("PATCH", &dela, json!({ "versao": m["versao"], "situacao": "alcancada" })).await;
    volta("POST", &format!("{dela}/passos"), json!({ "valor": 90 })).await;
    let v = certo(&b, "POST", &format!("{dela}/passos"), json!({ "valor": 90 })).await;
    volta("DELETE", &format!("{dela}/passos/{}", id(&v["passos"][0])), json!({})).await;
}

/// Fisioterapia e fono na mesma clínica: cada uma vê e mexe só no que é da sua área, e quem não atende vê tudo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn uma_profissao_nao_ve_o_que_a_outra_passou(dono: PgPool) {
    let b = banca(dono).await;
    let casa = b.casas[0].id;
    areas_da(&b, casa, &["fisioterapia", "fono"]).await;
    let (fono, token) = colega(&b).await;
    for (id, area) in [(b.casas[0].profissional, "fisioterapia"), (fono, "fono")] {
        sqlx::query("update profissionais set area = $2 where id = $1")
            .bind(id)
            .bind(area)
            .execute(&b.dono)
            .await
            .unwrap();
    }
    let p = b.casas[0].paciente;
    let trata =
        certo(&b, "POST", &format!("/pacientes/{p}/tratamentos"), json!({ "nome": "Joelho", "total": 2 }))
            .await;
    assert_eq!(trata["area"], "fisioterapia", "a área vem de quem atende");
    let casa_dela =
        json!({ "nome": "Em casa", "itens": [{ "tipo": "fazer", "nome": "Agachar", "vezes_por_dia": 1 }] });
    let faz = certo(&b, "POST", &format!("/pacientes/{p}/para-casa"), casa_dela.clone()).await;
    let (t, c) = (id(&trata), id(&faz));
    certo(&b, "POST", &format!("/tratamentos/{t}/sessoes"), json!({ "como": "feita" })).await;

    let ela = async |metodo: &str, rota: String, corpo: Option<Value>| {
        b.pede_com("lumiar", Some(&token), metodo, &rota, corpo).await
    };
    for r in [
        format!("/pacientes/{p}/tratamentos"),
        format!("/pacientes/{p}/para-casa"),
        "/tratamentos".into(),
        "/tratamentos/acabando".into(),
    ] {
        let (st, v) = ela("GET", r.clone(), None).await;
        assert_eq!((st, &v["itens"]), (S::OK, &json!([])), "{r}");
    }
    for (m, r, corpo) in [
        ("GET", format!("/tratamentos/{t}/metas"), None),
        ("POST", format!("/tratamentos/{t}/metas"), Some(json!({ "nome": "Dor", "alvo": 1 }))),
        ("PATCH", format!("/tratamentos/{t}"), Some(json!({ "versao": 2, "nome": "Outro" }))),
        ("POST", format!("/tratamentos/{t}/sessoes"), Some(json!({ "como": "feita" }))),
        ("GET", format!("/para-casa/{c}/registros"), None),
        ("POST", format!("/para-casa/{c}/encerrar"), Some(json!({ "versao": 1 }))),
    ] {
        let (st, v) = ela(m, r.clone(), corpo).await;
        assert_eq!(st, S::NOT_FOUND, "{m} {r}: {v}");
    }
    // O modelo guardado também é de cada uma.
    certo(&b, "POST", "/para-casa/modelos", casa_dela.clone()).await;
    let (_, v) = ela("GET", "/para-casa/modelos".into(), None).await;
    assert_eq!(v["itens"], json!([]), "{v}");
    let mut da_outra = casa_dela.clone();
    da_outra["area"] = json!("fisioterapia");
    assert_eq!(codigo(&ela("POST", "/para-casa/modelos".into(), Some(da_outra)).await), (422, "outra_area"));
    // O dela nasce com a área dela, e a outra não vê. Dizer a área da outra não vale.
    let novo = |area: Value| Some(json!({ "nome": "Voz", "total": 5, "area": area }));
    let r = format!("/pacientes/{p}/tratamentos");
    assert_eq!(codigo(&ela("POST", r.clone(), novo(json!("fisioterapia"))).await), (422, "outra_area"));
    let (st, v) = ela("POST", r.clone(), novo(Value::Null)).await;
    assert_eq!((st, &v["area"]), (S::CREATED, &json!("fono")), "{v}");
    let minhas = certo(&b, "GET", &r, json!({})).await;
    assert_eq!(minhas["itens"].as_array().unwrap().len(), 1, "{minhas}");
    // A gerência não atende: vê os da clínica.
    let (_, v) = b.pede(0, nucleo::Cargo::Gerencia, "GET", "/tratamentos", None).await;
    assert_eq!(v["itens"].as_array().unwrap().len(), 2, "{v}");
}
