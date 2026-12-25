//! O mapa das relações, com a mesma guarda da anotação sigilosa, e o entre sessões.
#![allow(clippy::unwrap_used, clippy::panic)]
mod comum;
use comum::*;
use nucleo::novo_id;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn mapa(versao: i32, nome: &str) -> Value {
    json!({ "versao": versao, "nota": "Falar da casa antiga",
        "pessoas": [{ "id": "eu", "nome": "Nair", "geracao": 0, "x": 0.5, "y": 0.5 },
                    { "id": "irmao", "nome": nome, "papel": "irmão", "geracao": 0, "idade": 61, "x": 0.8, "y": 0.5 }],
        "lacos": [{ "de": "eu", "para": "irmao", "tipo": "rompido", "nota": "Desde a venda" }] })
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_o_autor_abre_e_o_colega_so_sabe_que_existe(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let rota = format!("/pacientes/{p}/relacoes");
    let nada = certo(&b, "GET", &rota, json!({})).await;
    assert_eq!((&nada["id"], &nada["versao"], &nada["mapas"]), (&json!(null), &json!(0), &json!([])));
    let v = certo(&b, "PUT", &rota, mapa(0, "Anselmo")).await;
    assert_eq!((&v["versao"], &v["mapas"][0]["minha"]), (&json!(1), &json!(true)), "{v}");
    let lido = certo(&b, "GET", &rota, json!({})).await;
    assert_eq!(
        (&lido["pessoas"][1]["nome"], &lido["lacos"][0]["nota"]),
        (&json!("Anselmo"), &json!("Desde a venda"))
    );
    assert_eq!(lido["pessoas"][0]["falecida"], false);

    let (_, colega) = colega(&b).await;
    let gerencia = b.casas[0].pessoas[&Gerencia].token.clone();
    let hoje = dia(&b, 0).await;
    let dela = v["id"].as_str().unwrap();
    for t in [&colega, &gerencia] {
        for r in [
            rota.clone(),
            format!("{rota}?mapa={dela}"),
            format!("{rota}/versoes?mapa={dela}"),
            format!("{rota}/versoes/{hoje}?mapa={dela}"),
        ] {
            let (st, v) = b.pede_com("lumiar", Some(t), "GET", &r, None).await;
            assert!(!v.to_string().contains("Anselmo") && !v.to_string().contains("venda"), "{r}: {v}");
            if r.contains("mapa=") {
                assert_eq!(st, S::FORBIDDEN, "{r}: {v}");
            }
        }
    }
    let (_, v) = b.pede_com("lumiar", Some(&colega), "GET", &rota, None).await;
    assert_eq!(
        (&v["id"], &v["mapas"][0]["minha"], &v["pessoas"]),
        (&json!(null), &json!(false), &json!([])),
        "{v}"
    );
    let r = b
        .pede_com("lumiar", Some(&colega), "PUT", &format!("{rota}?mapa={dela}"), Some(mapa(1, "Outro")))
        .await;
    assert_eq!(codigo(&r), (403, "so_o_autor"), "{}", r.1);
    // O colega tem o próprio, sem tocar no dela.
    let r = b.pede_com("lumiar", Some(&colega), "PUT", &rota, Some(mapa(0, "Beto"))).await;
    assert_eq!((r.0, r.1["mapas"].as_array().unwrap().len()), (S::OK, 2), "{}", r.1);
    assert_eq!(certo(&b, "GET", &rota, json!({})).await["pessoas"][1]["nome"], "Anselmo");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn versao_repeticao_e_volta(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/relacoes", b.casas[0].paciente);
    recusa(&b, "PUT", &rota, mapa(3, "Anselmo"), (409, "versao_antiga")).await;
    certo(&b, "PUT", &rota, mapa(0, "Anselmo")).await;
    assert_eq!(certo(&b, "PUT", &rota, mapa(0, "Anselmo")).await["versao"], 1, "o mesmo envio de novo");
    recusa(&b, "PUT", &rota, mapa(0, "Beto"), (409, "versao_antiga")).await;
    assert_eq!(certo(&b, "PUT", &rota, mapa(1, "Beto")).await["versao"], 2);
    let mut solto = mapa(2, "Beto");
    solto["lacos"][0]["para"] = json!("ninguem");
    recusa(&b, "PUT", &rota, solto, (422, "laco_solto")).await;

    let passo = b.passo(0).await;
    // Nem a gerência, que desfaz pelos outros, mexe no mapa alheio.
    let (st, r) = b.volta(0, Gerencia, passo, "desfazer").await;
    assert_ne!(st, S::OK, "{r}");
    let (_, previa) = quem_atende(&b, "GET", &format!("/passos/{passo}/desfazer"), json!({})).await;
    assert!(!previa.to_string().contains("Beto") && !previa.to_string().contains("cifra"), "{previa}");
    let (st, r) = b.volta(0, Profissional, passo, "desfazer").await;
    assert_eq!(st, S::OK, "{r}");
    assert_eq!(certo(&b, "GET", &rota, json!({})).await["pessoas"][1]["nome"], "Anselmo");
    let hoje = dia(&b, 0).await;
    let v = certo(&b, "GET", &format!("{rota}/versoes/{hoje}"), json!({})).await;
    assert_eq!(v["pessoas"][1]["nome"], "Anselmo", "a volta acerta o dia também");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn guarda_um_por_dia_e_os_vinte_ultimos(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/relacoes", b.casas[0].paciente);
    certo(&b, "PUT", &rota, mapa(0, "Anselmo")).await;
    certo(&b, "PUT", &rota, mapa(1, "Beto")).await;
    let l = certo(&b, "GET", &format!("{rota}/versoes"), json!({})).await;
    assert_eq!((l["itens"].as_array().unwrap().len(), &l["itens"][0]["pessoas"]), (1, &json!(2)), "{l}");
    // Vinte e cinco dias para trás, com o mesmo desenho.
    sqlx::query(
        "insert into relacoes_versoes select clinica_id, relacao_id, dia - g, quando - g * interval '1 day', 1, cifra \
         from relacoes_versoes, generate_series(1, 25) g",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    certo(&b, "PUT", &rota, mapa(2, "Caio")).await;
    let l = certo(&b, "GET", &format!("{rota}/versoes"), json!({})).await;
    let itens = l["itens"].as_array().unwrap();
    assert_eq!((itens.len(), &itens[0]["dia"]), (20, &json!(dia(&b, 0).await)));
    assert_eq!(conta(&b, "select count(*) from relacoes_versoes").await, 20);
    let ontem = dia(&b, -1).await;
    assert_eq!(
        certo(&b, "GET", &format!("{rota}/versoes/{ontem}"), json!({})).await["pessoas"][1]["nome"],
        "Beto"
    );
    recusa(&b, "GET", &format!("{rota}/versoes/2001-01-01"), json!({}), (404, "nao_encontrado")).await;
    recusa(&b, "GET", &format!("{rota}/versoes/ontem"), json!({}), (422, "data_invalida")).await;
    // Quem escreve os dias é só o banco.
    assert!(pelo_sql(&b, "delete from relacoes_versoes").await.contains("permission denied"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn no_banco_so_ha_cifra_do_mesmo_tamanho(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/relacoes", b.casas[0].paciente);
    certo(&b, "PUT", &rota, json!({ "versao": 0, "pessoas": [], "lacos": [] })).await;
    certo(&b, "PUT", &rota, mapa(1, "Anselmo")).await;
    for t in ["relacoes", "relacoes_versoes", "passo_linhas", "passos", "auditoria"] {
        let sql = format!("select coalesce(string_agg(to_jsonb(t)::text, ' '), '') from {t} t");
        let v: String = sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_one(&b.dono).await.unwrap();
        assert!(!v.contains("Anselmo") && !v.contains("venda"), "{t}");
        assert!(v.split('"').filter(|p| p.len() > 1000).all(|p| p.len() == 87_428), "{t}");
    }
    let e = pelo_sql(&b, "update relacoes set cifra = 'Anselmo'").await;
    assert!(e.contains("relacoes_fechada"), "{e}");
    let e = pelo_sql(&b, "update relacoes set autor_id = (select id from usuarios where cargo = 'Gerencia')")
        .await;
    assert!(e.contains("de quem escreveu"), "{e}");
}

async fn horario(b: &apoio::Banca, situacao: &str, dias: i32) -> Uuid {
    let (c, id, tipo) = (&b.casas[0], novo_id(), novo_id());
    sqlx::query("insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Sessão ' || $2, 50)")
        .bind(c.id).bind(tipo).execute(&b.dono).await.unwrap();
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, criado_por) \
         values ($1, $2, $3, $4, $5, now() - make_interval(days => $6), now() - make_interval(days => $6) + interval '50 minutes', $7, true, $2)",
    )
    .bind(c.id).bind(id).bind(c.paciente).bind(c.profissional).bind(tipo).bind(dias).bind(situacao)
    .execute(&b.dono).await.unwrap();
    id
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn entre_sessoes_junta_presenca_escala_e_humor(dono: PgPool) {
    let b = banca(dono).await;
    let (c, p) = (b.casas[0].id, b.casas[0].paciente);
    modulo(&b, c, "para_casa", "ligado").await;
    for (s, d) in [("finalizado", 21), ("faltou", 14), ("cancelado", 7), ("finalizado", 200), ("marcado", -3)]
    {
        horario(&b, s, d).await;
    }
    let solto = atendimento(&b, p).await;
    let valores: Value =
        (1..=7).map(|n| (format!("p{n}"), json!(2))).collect::<serde_json::Map<_, _>>().into();
    certo(&b, "POST", &format!("/pacientes/{p}/avaliacoes"), json!({ "ficha": "gad7", "valores": valores }))
        .await;
    certo(
        &b,
        "POST",
        &format!("/pacientes/{p}/avaliacoes"),
        json!({ "ficha": "antropometria", "valores": { "peso": 70 } }),
    )
    .await;
    let programa = novo_id();
    sqlx::query("insert into casa_programas (clinica_id, id, paciente_id, nome, de, andando_desde, itens, criado_por) \
         values ($1, $2, $3, 'Diário', current_date - 20, current_date - 20, '[{\"id\": \"x\"}]', $4)")
        .bind(c).bind(programa).bind(p).bind(b.casas[0].pessoas[&Profissional].id).execute(&b.dono).await.unwrap();
    for (vez, nota, tirada, pergunta) in
        [(1, 3, false, "humor"), (2, 6, false, "humor"), (3, 10, true, "humor"), (4, 9, false, "dor")]
    {
        sqlx::query("insert into casa_marcas (clinica_id, id, programa_id, item_id, item, pergunta, dia, vez, nota, desmarcada_em) \
             values ($1, $2, $3, $1, 'Como foi o dia', $7, $8::date, $4, $5, case when $6 then now() end)")
            .bind(c).bind(novo_id()).bind(programa).bind(vez).bind(nota).bind(tirada).bind(pergunta).bind(dia(&b, -2).await)
            .execute(&b.dono).await.unwrap();
    }
    let rota = format!("/pacientes/{p}/entre-sessoes");
    let v = certo(&b, "GET", &rota, json!({})).await;
    let como: Vec<&str> =
        v["sessoes"].as_array().unwrap().iter().map(|s| s["como"].as_str().unwrap()).collect();
    assert_eq!(como, ["veio", "faltou", "desmarcou", "veio"], "{v}");
    assert_eq!(v["sessoes"][3]["atendimento_id"], json!(solto));
    assert_eq!(
        (&v["escalas"][0]["itens"], &v["escalas"][1]["itens"][0]["total"]),
        (&json!([]), &json!(14)),
        "{v}"
    );
    assert_eq!(v["escalas"][1]["itens"].as_array().unwrap().len(), 1);
    assert_eq!(v["humor"], json!([{ "dia": dia(&b, -2).await, "media": 4.5, "vezes": 2 }]));
    assert_eq!(v["ate"], json!(dia(&b, 0).await));
    let longe = certo(&b, "GET", &format!("{rota}?dias=300"), json!({})).await;
    assert_eq!(longe["sessoes"].as_array().unwrap().len(), 5);
    recusa(&b, "GET", &format!("{rota}?dias=2"), json!({}), (422, "fora_da_faixa")).await;
    modulo(&b, c, "para_casa", "desligado").await;
    assert_eq!(certo(&b, "GET", &rota, json!({})).await["humor"], json!(null));
    assert_eq!(b.pede(1, Profissional, "GET", &rota, None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, Recepcao, "GET", &rota, None).await.0, S::FORBIDDEN);
}

/// Evolução escrita no paciente errado sai da linha dele, e daqui também: só conta a que valeu.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn entre_sessoes_nao_conta_a_evolucao_marcada_como_engano(dono: PgPool) {
    let b = banca(dono).await;
    let (c, p) = (&b.casas[0], b.casas[0].paciente);
    let h = horario(&b, "finalizado", 5).await;
    let valeu = novo_id();
    for (id, onde, engano) in [(novo_id(), Some(h), true), (valeu, Some(h), false), (novo_id(), None, true)] {
        sqlx::query(
            "insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id, situacao, texto, comecou_em, \
                 encerrado_em, encerrado_por, resumo_hash, enganado_em, enganado_por, enganado_motivo) \
             values ($1, $2, $3, $4, $5, 'encerrado', 'Texto', now() - interval '4 days', now(), $2, '\\x00', \
                 case when $6 then now() end, case when $6 then $2 end, case when $6 then 'Era de outra pessoa' end)",
        )
        .bind(c.id)
        .bind(id)
        .bind(p)
        .bind(c.profissional)
        .bind(onde)
        .bind(engano)
        .execute(&b.dono)
        .await
        .unwrap();
    }
    // A escala que foi junto com o engano também é de outra pessoa.
    sqlx::query("alter table avaliacoes disable trigger user").execute(&b.dono).await.unwrap();
    sqlx::query(
        "insert into avaliacoes (clinica_id, id, paciente_id, ficha, quando, valores, contas, feita_por, atendimento_id) \
         select $1, gen_random_uuid(), $2, 'phq9', now(), '{\"p1\": 1}', jsonb_build_object('soma', case when a.enganado_em is null then 4 else 21 end), $3, a.id \
         from atendimentos a where a.paciente_id = $2",
    )
    .bind(c.id)
    .bind(p)
    .bind(c.pessoas[&Profissional].id)
    .execute(&b.dono)
    .await
    .unwrap();
    let v = certo(&b, "GET", &format!("/pacientes/{p}/entre-sessoes"), json!({})).await;
    let somas: Vec<&Value> =
        v["escalas"][0]["itens"].as_array().unwrap().iter().map(|i| &i["total"]).collect();
    assert_eq!(somas, [&json!(4)], "{v}");
    let quais: Vec<&Value> = v["sessoes"].as_array().unwrap().iter().map(|s| &s["atendimento_id"]).collect();
    assert_eq!(quais, [&json!(valeu)], "{v}");
}
