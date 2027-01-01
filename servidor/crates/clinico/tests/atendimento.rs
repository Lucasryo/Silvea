#![allow(clippy::unwrap_used)]
mod comum;

use apoio::PIN;
use comum::*;
use nucleo::{Cargo, eventos::Aviso, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn da_chegada_ao_adendo(dono: PgPool) {
    let b = banca(dono).await;
    let ouvinte = tokio::spawn(nucleo::eventos::ouve(b.app.clone()));
    let mut avisos = b.app.eventos.escuta(b.casas[0].id);
    // O primeiro `recarregue` diz que o servidor já está ouvindo o banco.
    avisos.recv().await.unwrap();

    let c = compromisso(&b, 0, b.casas[0].profissional, "chegou").await;
    let (st, a) = medica(&b, "POST", "/atendimentos", json!({ "compromisso_id": c })).await;
    assert_eq!(st, 201, "{a}");
    assert_eq!(
        (&a["situacao"], &a["versao"], &a["compromisso_id"]),
        (&json!("aberto"), &json!(1), &json!(c))
    );
    assert_eq!(
        (&a["paciente"]["nome"], &a["profissional"]["nome"]),
        (&json!("Nair Coelho"), &json!("Dra. Marina Falcão"))
    );
    let id = a["id"].as_str().unwrap().to_owned();
    let mut tipos = vec![];
    for _ in 0..2 {
        if let Aviso::Mudou(e) = avisos.recv().await.unwrap() {
            tipos.push((e.tipo.clone(), e.id.to_string(), e.versao));
        }
    }
    tipos.sort();
    assert_eq!(tipos, [("atendimento".into(), id.clone(), 1), ("compromisso".into(), c.to_string(), 2)]);
    ouvinte.abort();

    let rota = format!("/atendimentos/{id}");
    let marcas = json!([{ "id": 1, "regiao": "lombar", "lado": "direito", "forca": 6, "ponto": [-0.05, 1.09, -0.15] }]);
    let r = medica(&b, "PUT", &format!("{rota}/rascunho"), json!({ "versao": 1, "texto": TEXTO })).await;
    assert_eq!(r, (axum::http::StatusCode::OK, json!({ "versao": 2 })));
    let r = medica(
        &b,
        "PUT",
        &format!("{rota}/rascunho"),
        json!({ "versao": 2, "marcas": marcas, "exame": { "estomago": { "e": "olho" } } }),
    )
    .await;
    assert_eq!(r.1["versao"], 3);

    let (st, a) = b.pede(0, Enfermagem, "GET", &rota, None).await;
    assert_eq!(
        (st.as_u16(), &a["texto"], &a["marcas"]),
        (200, &json!(TEXTO), &marcas),
        "parte que não veio fica"
    );
    assert_eq!(a["exame"]["estomago"]["e"], "olho");

    sqlx::query("update tipos_atendimento set retorno_dias = 30").execute(&b.dono).await.unwrap();
    let r = medica(&b, "POST", &format!("{rota}/encerrar"), json!({ "versao": 3, "pin": PIN })).await;
    assert_eq!((r.0.as_u16(), &r.1["versao"]), (200, &json!(4)), "{}", r.1);
    let (sit, terminou, versao, volta): (String, bool, i32, Option<i32>) = sqlx::query_as(
        "select situacao, terminou_em is not null, versao, \
             retorno_em - (terminou_em at time zone 'America/Sao_Paulo')::date from compromissos where id = $1",
    )
    .bind(c)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!((sit.as_str(), terminou, versao), ("finalizado", true, 3));
    assert_eq!(volta, Some(30), "o prazo de volta nasce também quando quem atende encerra");

    let ad = json!({ "id": novo_id(), "texto": " Trouxe a radiografia. ", "pin": PIN });
    let primeiro = medica(&b, "POST", &format!("{rota}/adendos"), ad.clone()).await;
    assert_eq!((primeiro.0.as_u16(), &primeiro.1["texto"]), (201, &json!("Trouxe a radiografia.")));
    assert_eq!(medica(&b, "POST", &format!("{rota}/adendos"), ad).await, primeiro, "repetir não duplica");

    let (_, a) = medica(&b, "GET", &rota, Value::Null).await;
    assert_eq!((&a["situacao"], a["adendos"].as_array().unwrap().len()), (&json!("encerrado"), 1));
    assert_eq!((&a["resumo_hash"], &a["adendos"][0]["autor"]), (&r.1["resumo_hash"], &json!("Profissional")));
    // Reabrir o horário finalizado mostra o que foi escrito, sem mexer em nada.
    let (st, de_novo) = medica(&b, "POST", "/atendimentos", json!({ "compromisso_id": c })).await;
    assert_eq!((st.as_u16(), &de_novo["id"], &de_novo["situacao"]), (200, &json!(id), &json!("encerrado")));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn resumo_confere_com_o_que_esta_no_banco(dono: PgPool) {
    let b = banca(dono).await;
    let id = aberto(&b).await;
    let corpo = json!({ "versao": 1, "texto": TEXTO, "marcas": [{ "z": 1.0, "a": 0.5 }], "exame": { "b": {}, "a": [1] } });
    medica(&b, "PUT", &format!("/atendimentos/{id}/rascunho"), corpo).await;
    let (_, r) =
        medica(&b, "POST", &format!("/atendimentos/{id}/encerrar"), json!({ "versao": 2, "pin": PIN })).await;
    let (texto, marcas, exame, quando, paciente): (String, Value, Value, time::OffsetDateTime, uuid::Uuid) =
        sqlx::query_as(
            "select texto, marcas, exame, encerrado_em, paciente_id from atendimentos where id::text = $1",
        )
        .bind(&id)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let d = clinico::resumo::Dono {
        clinica: b.casas[0].id,
        id: id.parse().unwrap(),
        paciente,
        profissional: b.casas[0].profissional,
        quando,
    };
    let assinou = json!({ "nome": "Dra. Marina Falcão", "conselho": "CRM 123456 SP", "especialidade": null });
    let conta =
        clinico::resumo::de_atendimento(&d, &texto, &marcas, &exame, (&json!([]), None), Some(&assinou));
    assert_eq!(r["resumo_hash"], clinico::resumo::hexa(&conta));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_cliques_em_comecar_abrem_um_so(dono: PgPool) {
    let b = banca(dono).await;
    let c = compromisso(&b, 0, b.casas[0].profissional, "confirmado").await;
    for corpo in [json!({ "compromisso_id": c }), json!({ "paciente_id": b.casas[0].paciente })] {
        let faz = || medica(&b, "POST", "/atendimentos", corpo.clone());
        let r = tokio::join!(faz(), faz(), faz(), faz());
        let r = [r.0, r.1, r.2, r.3];
        assert!(r.iter().all(|x| x.1["id"] == r[0].1["id"] && x.0.is_success()), "{r:?}");
        assert!(r.iter().filter(|x| x.0 == 201).count() <= 1);
    }
    // O avulso achou o que já estava aberto pelo horário.
    assert_eq!(conta(&b, "select count(*) from atendimentos").await, 1);
    assert_eq!(conta(&b, "select count(*) from auditoria where acao = 'abriu_atendimento'").await, 1);
    assert_eq!(conta(&b, "select versao::bigint from compromissos").await, 2);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_avulsos_ao_mesmo_tempo_abrem_um_so(dono: PgPool) {
    let b = banca(dono).await;
    let corpo = json!({ "paciente_id": b.casas[0].paciente });
    let faz = || medica(&b, "POST", "/atendimentos", corpo.clone());
    let r = tokio::join!(faz(), faz(), faz(), faz());
    assert!([&r.1, &r.2, &r.3].iter().all(|x| x.1["id"] == r.0.1["id"]));
    assert_eq!(conta(&b, "select count(*) from atendimentos").await, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn horario_fechado_ou_de_outro_nao_abre(dono: PgPool) {
    let b = banca(dono).await;
    for s in ["cancelado", "faltou", "finalizado"] {
        let c = compromisso(&b, 0, b.casas[0].profissional, s).await;
        let r = medica(&b, "POST", "/atendimentos", json!({ "compromisso_id": c })).await;
        assert_eq!(codigo(&r), (409, "nao_abre"), "{s}");
    }
    let (davi, _) = colega(&b).await;
    let c = compromisso(&b, 0, davi, "chegou").await;
    let r = medica(&b, "POST", "/atendimentos", json!({ "compromisso_id": c })).await;
    assert_eq!(codigo(&r), (409, "outro_profissional"));
    // O dia ainda não veio: não se atende a pessoa de depois de amanhã.
    let c = compromisso(&b, 0, b.casas[0].profissional, "confirmado").await;
    sqlx::query("update compromissos set inicio = inicio + interval '2 days', fim = fim + interval '2 days' where id = $1")
        .bind(c)
        .execute(&b.dono)
        .await
        .unwrap();
    let r = medica(&b, "POST", "/atendimentos", json!({ "compromisso_id": c })).await;
    assert_eq!(codigo(&r), (409, "ainda_nao"));
    for corpo in [json!({}), json!({ "compromisso_id": c, "paciente_id": c })] {
        assert_eq!(codigo(&medica(&b, "POST", "/atendimentos", corpo).await), (422, "pedido_invalido"));
    }
    assert_eq!(conta(&b, "select count(*) from atendimentos").await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn rascunho_antigo_nao_sobrescreve(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/atendimentos/{}/rascunho", aberto(&b).await);
    let grava = |c: Value| medica(&b, "PUT", &rota, c);
    assert_eq!(grava(json!({ "versao": 1, "texto": "da aba um" })).await.1["versao"], 2);
    // A rede caiu e a tela mandou de novo: não é choque.
    assert_eq!(grava(json!({ "versao": 1, "texto": "da aba um" })).await.1["versao"], 2);
    assert_eq!(codigo(&grava(json!({ "versao": 1, "texto": "da aba dois" })).await), (409, "versao_antiga"));
    // Mesmo texto, mas o último envio foi de outra parte: a aba perdeu as marcas e precisa saber.
    assert_eq!(grava(json!({ "versao": 2, "marcas": [{}] })).await.1["versao"], 3);
    assert_eq!(codigo(&grava(json!({ "versao": 2, "texto": "da aba um" })).await), (409, "versao_antiga"));
    assert_eq!(codigo(&grava(json!({ "versao": 9, "texto": "x" })).await), (409, "versao_antiga"));
    let (_, a) = medica(&b, "GET", rota.trim_end_matches("/rascunho"), Value::Null).await;
    assert_eq!((&a["texto"], &a["marcas"], &a["versao"]), (&json!("da aba um"), &json!([{}]), &json!(3)));

    assert_eq!(codigo(&grava(json!({ "versao": 3 })).await), (422, "pedido_invalido"));
    assert_eq!(
        codigo(&grava(json!({ "versao": 3, "texto": "a".repeat(50_001) })).await),
        (422, "texto_longo")
    );
    assert_eq!(codigo(&grava(json!({ "versao": 3, "marcas": {} })).await), (422, "desenho_invalido"));
    assert_eq!(grava(json!({ "versao": 3, "texto": "com \0 nulo" })).await.1["versao"], 4);
    assert_eq!(
        conta(&b, "select count(*) from auditoria where acao <> 'leu_prontuario'").await,
        1,
        "rascunho não enche o histórico"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_salvamentos_juntos_so_um_entra(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/atendimentos/{}/rascunho", aberto(&b).await);
    let grava = |t: &str| medica(&b, "PUT", &rota, json!({ "versao": 1, "texto": t }));
    let (x, y) = tokio::join!(grava("um"), grava("dois"));
    let mut st = [x.0.as_u16(), y.0.as_u16()];
    st.sort_unstable();
    assert_eq!(st, [200, 409]);
}

/// O salvamento sozinho e o Encerrar da outra aba saem juntos: o que fica encerrado é um texto inteiro, e quem perdeu
/// fica sabendo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn salvar_e_encerrar_juntos_nao_perdem_texto(dono: PgPool) {
    let b = banca(dono).await;
    let id = aberto(&b).await;
    let (salva, fecha) = (format!("/atendimentos/{id}/rascunho"), format!("/atendimentos/{id}/encerrar"));
    let grava = |v: i32, t: &str| medica(&b, "PUT", &salva, json!({ "versao": v, "texto": t }));
    assert_eq!(grava(1, TEXTO).await.0, 200);
    let novo = format!("{TEXTO} E mais uma linha.");
    let (s, e) =
        tokio::join!(grava(2, &novo), medica(&b, "POST", &fecha, json!({ "versao": 2, "pin": PIN })));
    let texto = medica(&b, "GET", &format!("/atendimentos/{id}"), json!({})).await.1["texto"].clone();
    match (codigo(&s), codigo(&e)) {
        ((200, _), r) => assert_eq!((r, &texto), ((409, "versao_antiga"), &json!(novo))),
        (r, (200, _)) => assert_eq!((r, &texto), ((409, "encerrado"), &json!(TEXTO))),
        r => panic!("{r:?}"),
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn encerrar_confere_tudo(dono: PgPool) {
    let b = banca(dono).await;
    let id = aberto(&b).await;
    let fecha = |v: i32, pin: &'static str| {
        let rota = format!("/atendimentos/{id}/encerrar");
        let b = &b;
        async move { medica(b, "POST", &rota, json!({ "versao": v, "pin": pin })).await }
    };
    let adendo =
        medica(&b, "POST", &format!("/atendimentos/{id}/adendos"), json!({ "texto": "x", "pin": PIN })).await;
    assert_eq!(codigo(&adendo), (409, "aberto"));
    assert_eq!(codigo(&fecha(1, "0000").await), (422, "pin_errado"));
    assert_eq!(codigo(&fecha(1, PIN).await), (422, "falta_evolucao"));
    let r =
        medica(&b, "PUT", &format!("/atendimentos/{id}/rascunho"), json!({ "versao": 1, "texto": TEXTO }))
            .await;
    assert_eq!(r.0, 200);
    assert_eq!(codigo(&fecha(1, PIN).await), (409, "versao_antiga"));
    // Dois cliques em encerrar: um fecha, o outro ouve que já fechou.
    let (x, y) = tokio::join!(fecha(2, PIN), fecha(2, PIN));
    let mut r = [codigo(&x), codigo(&y)];
    r.sort_unstable();
    assert_eq!(r, [(200, ""), (409, "encerrado")]);
    assert_eq!(conta(&b, "select count(*) from auditoria where acao = 'encerrou_atendimento'").await, 1);
    let r =
        medica(&b, "PUT", &format!("/atendimentos/{id}/rascunho"), json!({ "versao": 3, "texto": "outro" }))
            .await;
    assert_eq!(codigo(&r), (409, "encerrado"));
}

/// O que a IA ajudou a escrever aparece na leitura, no papel e no resumo que tranca. O escrito à mão não diz nada.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_ajuda_da_ia_fica_no_prontuario(dono: PgPool) {
    let b = banca(dono).await;
    let a_mao = encerrado(&b).await;
    let v = b.pede(0, Profissional, "GET", &format!("/atendimentos/{a_mao}"), None).await.1;
    assert_eq!((&v["ajuda_ia"], &v["ajuda_ia_contada_em"]), (&json!([]), &Value::Null));
    let (_, papel) = b.papel(0, Profissional, &format!("/atendimentos/{a_mao}/papel")).await;
    assert!(!papel.contains("artificial"), "{papel}");

    let id = aberto(&b).await;
    let corpo = json!({ "versao": 1, "texto": TEXTO, "marcas": [], "exame": {} });
    medica(&b, "PUT", &format!("/atendimentos/{id}/rascunho"), corpo).await;
    sqlx::query(
        "update atendimentos set ajuda_ia_contada_em = '2026-12-21T13:25:00Z', ajuda_ia = \
             '[{\"pedido_id\":\"00000000-0000-0000-0000-000000000009\",\"de\":\"notas\",\"linhas\":2,\"em\":\"2026-12-21T13:20:00Z\"}]' \
         where id::text = $1",
    )
    .bind(&id)
    .execute(&b.dono)
    .await
    .unwrap();
    let r =
        medica(&b, "POST", &format!("/atendimentos/{id}/encerrar"), json!({ "versao": 2, "pin": PIN })).await;
    assert_eq!(r.0, 200, "{}", r.1);
    let v = b.pede(0, Profissional, "GET", &format!("/atendimentos/{id}"), None).await.1;
    assert_eq!((v["ajuda_ia"][0]["linhas"].as_i64(), v["ajuda_ia_contada_em"].is_string()), (Some(2), true));
    let (_, papel) = b.papel(0, Profissional, &format!("/atendimentos/{id}/papel")).await;
    let papel = papel.split_whitespace().collect::<Vec<_>>().join(" ");
    for t in [
        "Uma inteligência artificial organizou 2 linhas deste texto, a partir das anotações.",
        "Dra. Marina Falcão conferiu em 21/12/2026 às 10:20.",
        "A ajuda foi contada durante o atendimento, em 21/12/2026 às 10:25.",
    ] {
        assert!(papel.contains(t), "{t}: {papel}");
    }

    // A conta que tranca muda com a ajuda, e nem o dono do banco a apaga depois.
    let quando: time::OffsetDateTime =
        sqlx::query_scalar("select encerrado_em from atendimentos where id::text = $1")
            .bind(&id)
            .fetch_one(&b.dono)
            .await
            .unwrap();
    let d = clinico::resumo::Dono {
        clinica: b.casas[0].id,
        id: id.parse().unwrap(),
        paciente: v["paciente"]["id"].as_str().unwrap().parse().unwrap(),
        profissional: b.casas[0].profissional,
        quando,
    };
    let assinou = json!({ "nome": "Dra. Marina Falcão", "conselho": "CRM 123456 SP", "especialidade": null });
    let conta = |ajuda: &Value, contada| {
        let r = clinico::resumo::de_atendimento(
            &d,
            TEXTO,
            &json!([]),
            &json!({}),
            (ajuda, contada),
            Some(&assinou),
        );
        clinico::resumo::hexa(&r)
    };
    let contada = Some(time::macros::datetime!(2026-12-21 13:25 UTC));
    assert_eq!(v["resumo_hash"], conta(&v["ajuda_ia"], contada));
    assert_ne!(v["resumo_hash"], conta(&json!([]), None));
    for sql in
        ["update atendimentos set ajuda_ia = '[]'", "update atendimentos set ajuda_ia_contada_em = null"]
    {
        let e = sqlx::query(sql).execute(&b.dono).await.unwrap_err().to_string();
        assert!(e.contains("não pode ser alterado"), "{sql}: {e}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn encerrado_nao_muda_nem_pelo_sql(dono: PgPool) {
    let b = banca(dono).await;
    let id = encerrado(&b).await;
    medica(&b, "POST", &format!("/atendimentos/{id}/adendos"), json!({ "texto": "Emenda", "pin": PIN }))
        .await;
    for sql in [
        "update atendimentos set texto = 'outro'",
        "update atendimentos set situacao = 'aberto', encerrado_em = null, encerrado_por = null, resumo_hash = null",
    ] {
        assert!(pelo_sql(&b, sql).await.contains("não pode ser alterado"), "{sql}");
    }
    for sql in ["delete from atendimentos", "update adendos set texto = 'x'", "delete from adendos"] {
        assert!(pelo_sql(&b, sql).await.contains("permission denied"), "{sql}");
    }
    // Nem o dono do banco.
    for sql in [
        "update atendimentos set texto = 'x'",
        "delete from atendimentos",
        "update adendos set texto = 'x'",
        "delete from adendos",
    ] {
        assert!(
            sqlx::query(sql)
                .execute(&b.dono)
                .await
                .unwrap_err()
                .to_string()
                .contains("não pode ser alterado"),
            "{sql}"
        );
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_nao_atende_nao_escreve_e_quem_nao_pode_nao_le(dono: PgPool) {
    let b = banca(dono).await;
    let id = aberto(&b).await;
    let rota = format!("/atendimentos/{id}");
    let p = b.casas[0].paciente;
    for c in [Recepcao, Gerencia, Financeiro] {
        for r in [rota.clone(), format!("/pacientes/{p}/linha"), format!("/pacientes/{p}/alergias")] {
            assert_eq!(codigo(&b.pede(0, c, "GET", &r, None).await), (403, "sem_acesso"), "{c:?} {r}");
        }
    }
    assert_eq!(b.pede(0, Enfermagem, "GET", &rota, None).await.0, 200);
    for (m, r, c) in [
        ("POST", "/atendimentos".into(), json!({ "paciente_id": p })),
        ("PUT", format!("{rota}/rascunho"), json!({ "versao": 1, "texto": "x" })),
        ("POST", format!("{rota}/encerrar"), json!({ "versao": 1, "pin": PIN })),
        ("POST", format!("{rota}/adendos"), json!({ "texto": "x", "pin": PIN })),
        ("PUT", "/frases/oi".into(), json!({ "texto": "x" })),
        ("POST", "/receitas".into(), json!({ "paciente_id": p, "itens": [] })),
    ] {
        assert_eq!(codigo(&b.pede(0, Enfermagem, m, &r, Some(c)).await), (403, "sem_acesso"), "{r}");
    }
    let rota_da_alergia = format!("/pacientes/{p}/alergias");
    // Alergia é a exceção: a enfermagem pergunta, registra e retira. Quem não lê prontuário não registra.
    let alergia = |n: usize, c: Cargo| {
        b.pede(n, c, "POST", &rota_da_alergia, Some(json!({ "substancia": "Dipirona" })))
    };
    assert_eq!(alergia(0, Enfermagem).await.0, 201);
    assert_eq!(codigo(&alergia(1, Enfermagem).await), (404, "nao_encontrado"));
    for c in [Recepcao, Gerencia, Financeiro] {
        assert_eq!(codigo(&alergia(0, c).await), (403, "sem_acesso"), "{c:?}");
    }
    // Colega lê, mas não escreve no que é de outro.
    let (_, davi) = colega(&b).await;
    assert_eq!(b.pede_com("lumiar", Some(&davi), "GET", &rota, None).await.0, 200);
    let r = b
        .pede_com(
            "lumiar",
            Some(&davi),
            "PUT",
            &format!("{rota}/rascunho"),
            Some(json!({ "versao": 1, "texto": "x" })),
        )
        .await;
    assert_eq!(codigo(&r), (403, "sem_acesso"));
    let r = b
        .pede_com(
            "lumiar",
            Some(&davi),
            "POST",
            &format!("{rota}/encerrar"),
            Some(json!({ "versao": 1, "pin": PIN })),
        )
        .await;
    assert_eq!(codigo(&r), (403, "sem_acesso"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vizinho_recebe_404(dono: PgPool) {
    let b = banca(dono).await;
    let id = aberto(&b).await;
    let c = compromisso(&b, 0, b.casas[0].profissional, "chegou").await;
    for (m, r, c) in [
        ("GET", format!("/atendimentos/{id}"), None),
        ("GET", format!("/atendimentos/{id}/servicos"), None),
        ("PUT", format!("/atendimentos/{id}/rascunho"), Some(json!({ "versao": 1, "texto": "x" }))),
        ("POST", format!("/atendimentos/{id}/encerrar"), Some(json!({ "versao": 1, "pin": PIN }))),
        ("POST", format!("/atendimentos/{id}/adendos"), Some(json!({ "texto": "x", "pin": PIN }))),
        ("POST", "/atendimentos".into(), Some(json!({ "compromisso_id": c }))),
        ("POST", "/atendimentos".into(), Some(json!({ "paciente_id": b.casas[0].paciente }))),
    ] {
        assert_eq!(codigo(&b.pede(1, Profissional, m, &r, c).await), (404, "nao_encontrado"), "{m} {r}");
    }
    assert_eq!(conta(&b, "select count(*) from atendimentos").await, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn leitura_entra_no_historico_uma_vez_por_hora(dono: PgPool) {
    let b = banca(dono).await;
    let id = aberto(&b).await;
    let (rota, linha) = (format!("/atendimentos/{id}"), format!("/pacientes/{}/linha", b.casas[0].paciente));
    // Juntas e por caminhos diferentes: a chave da tabela é que segura.
    let le = |r| b.pede(0, Enfermagem, "GET", r, None);
    let r = tokio::join!(le(&rota), le(&rota), le(&linha), le(&linha));
    assert!([r.0.0, r.1.0, r.2.0, r.3.0].iter().all(|s| *s == 200));
    medica(&b, "GET", &rota, Value::Null).await;
    const LEU: &str =
        "select count(distinct (usuario_id, alvo_id)) from auditoria where acao = 'leu_prontuario'";
    espera_conta(&b, LEU, 2).await;
    // Conta por pessoa, e não por linha: a hora pode virar no meio do teste, e aí cada uma tem duas.
    let na_mesma_hora = "select count(*) - count(distinct (usuario_id, alvo_id, date_trunc('hour', quando))) \
                         from auditoria where acao = 'leu_prontuario'";
    assert_eq!(conta(&b, na_mesma_hora).await, 0);
    medica(&b, "GET", &rota, Value::Null).await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert_eq!(conta(&b, LEU).await, 2);
    let (u, p, d): (uuid::Uuid, uuid::Uuid, Option<Value>) = sqlx::query_as(
        "select usuario_id, alvo_id, detalhe from auditoria where acao = 'leu_prontuario' and usuario_id = $1",
    )
    .bind(b.casas[0].pessoas[&Enfermagem].id).fetch_one(&b.dono).await.unwrap();
    assert_eq!((u, p, d), (b.casas[0].pessoas[&Enfermagem].id, b.casas[0].paciente, None));
    // Quem recebeu 404 não leu nada.
    b.pede(1, Profissional, "GET", &rota, None).await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert_eq!(conta(&b, LEU).await, 2);
}

/// O texto do papel numa linha só, e em quantas páginas saiu.
fn corrido(papel: &str) -> (String, usize) {
    (papel.split_whitespace().collect::<Vec<_>>().join(" "), papel.matches("Página ").count())
}

/// Registro no paciente errado continua imprimível, e cada página diz que é do paciente errado, quando e por quê.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn papel_do_registro_enganado_diz_em_cada_pagina(dono: PgPool) {
    let b = banca(dono).await;
    let id = aberto(&b).await;
    let longo = "Dor lombar há três dias, sem febre, piora ao sentar e melhora ao andar.\n".repeat(160);
    medica(&b, "PUT", &format!("/atendimentos/{id}/rascunho"), json!({ "versao": 1, "texto": longo })).await;
    medica(&b, "POST", &format!("/atendimentos/{id}/encerrar"), json!({ "versao": 2, "pin": PIN })).await;
    let rota = format!("/atendimentos/{id}/papel");
    let (_, antes) = b.papel(0, Profissional, &rota).await;
    assert!(!antes.contains("paciente errado"), "{antes}");
    let c = json!({ "versao": 3, "pin": PIN, "motivo": "Abri a ficha da irmã." });
    assert_eq!(medica(&b, "POST", &format!("/atendimentos/{id}/engano"), c).await.0, 200);
    let (_, depois) = b.papel(0, Profissional, &rota).await;
    let (texto, paginas) = corrido(&depois);
    assert!(paginas > 2, "{paginas}");
    assert_eq!(texto.matches("Registro feito no paciente errado. Marcado por").count(), paginas, "{depois}");
    assert_eq!(texto.matches("Motivo: Abri a ficha da irmã.").count(), paginas, "{depois}");
    let dia: String = sqlx::query_scalar(
        "select to_char(enganado_em at time zone 'America/Sao_Paulo', 'DD/MM/YYYY \"às\" HH24:MI') from atendimentos",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert!(texto.contains(&format!("em {dia}. Motivo")), "{depois}");
}

/// Trocar o nome e o registro na equipe não muda o papel do que já foi encerrado.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn papel_antigo_guarda_o_nome_do_dia(dono: PgPool) {
    let b = banca(dono).await;
    let id = encerrado(&b).await;
    let adendo = json!({ "texto": "Voltou com melhora.", "pin": PIN });
    assert_eq!(medica(&b, "POST", &format!("/atendimentos/{id}/adendos"), adendo).await.0, 201);
    sqlx::raw_sql(
        "update profissionais set nome = 'Dra. Outra Pessoa', conselho = 'CRM 999999 RJ'; update usuarios set nome = 'Outra Pessoa'",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    let (_, papel) = b.papel(0, Profissional, &format!("/atendimentos/{id}/papel")).await;
    assert!(!papel.contains("Outra Pessoa") && !papel.contains("999999"), "{papel}");
    let (_, v) = medica(&b, "GET", &format!("/atendimentos/{id}/selo"), Value::Null).await;
    assert_eq!(v["confere"], true, "{v}");
    assert_eq!(v["certificado"], Value::Null);
    let novo = encerrado(&b).await;
    let (_, papel) = b.papel(0, Profissional, &format!("/atendimentos/{novo}/papel")).await;
    assert!(papel.contains("Dra. Outra Pessoa") && papel.contains("999999"), "{papel}");
}

/// O selo confere depois de juntar fichas, e deixa de conferir com uma letra mudada por fora. A volta diária conta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn selo_confere_e_acusa_o_que_mudou_por_fora(dono: PgPool) {
    let b = banca(dono).await;
    let aberta = aberto(&b).await;
    let rota = |id: &str| format!("/atendimentos/{id}/selo");
    assert_eq!(codigo(&medica(&b, "GET", &rota(&aberta), Value::Null).await), (409, "aberto"));
    medica(&b, "PUT", &format!("/atendimentos/{aberta}/rascunho"), json!({ "versao": 1, "texto": TEXTO }))
        .await;
    medica(&b, "POST", &format!("/atendimentos/{aberta}/encerrar"), json!({ "versao": 2, "pin": PIN })).await;
    let id = aberta;
    let confere = async || medica(&b, "GET", &rota(&id), Value::Null).await.1["confere"].clone();
    assert_eq!(confere().await, true);
    assert_eq!(b.pede(1, Profissional, "GET", &rota(&id), None).await.0, 404, "o vizinho");
    assert_eq!(b.pede(0, Recepcao, "GET", &rota(&id), None).await.0, 403);

    // Juntar troca o paciente, e o selo segue valendo. Separar também.
    let (casa, de, para, junta) = (b.casas[0].id, b.casas[0].paciente, novo_id(), novo_id());
    sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Nair C.')")
        .bind(casa)
        .bind(para)
        .execute(&b.dono)
        .await
        .unwrap();
    let quem: uuid::Uuid = sqlx::query_scalar("select id from usuarios where clinica_id = $1 limit 1")
        .bind(casa)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let mut tx = b.app.tx_da_clinica(casa).await.unwrap();
    sqlx::query("select junta_cadastros($1, $2, $3, $4, 'Mesma pessoa')")
        .bind(junta)
        .bind(de)
        .bind(para)
        .bind(quem)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(conta(&b, "select count(*) from atendimentos a join pacientes p on p.id = a.paciente_id and p.nome = 'Nair C.'").await, 1);
    assert_eq!(confere().await, true, "juntou");
    let volta = async || clinico::confere_os_selos(&b.app, &mut Default::default()).await.unwrap();
    assert_eq!(volta().await, 0);
    let mut tx = b.app.tx_da_clinica(casa).await.unwrap();
    sqlx::query("select separa_cadastros($1, $2, 'Eram duas')")
        .bind(junta)
        .bind(quem)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(confere().await, true, "separou");

    // Quem tem o banco na mão tira a tranca e muda uma letra.
    for (muda, desmuda) in [
        ("texto = texto || '.'", "texto = left(texto, -1)"),
        (
            "assinou = jsonb_set(assinou, '{nome}', '\"Outra\"')",
            "assinou = jsonb_set(assinou, '{nome}', to_jsonb((select nome from profissionais where id = profissional_id)))",
        ),
        ("encerrado_em = encerrado_em - interval '1 day'", "encerrado_em = encerrado_em + interval '1 day'"),
    ] {
        for (feito, ruins) in [(muda, 1), (desmuda, 0)] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "alter table atendimentos disable trigger atendimento_encerrado_fixo; update atendimentos set {feito}; \
                 alter table atendimentos enable trigger atendimento_encerrado_fixo"
            )))
            .execute(&b.dono)
            .await
            .unwrap();
            assert_eq!((confere().await, volta().await), (json!(ruins == 0), ruins), "{feito}");
        }
    }
}

/// O que se encerrou antes de o nome ser guardado confere pela forma antiga.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn selo_antigo_continua_conferindo(dono: PgPool) {
    let b = banca(dono).await;
    let id = encerrado(&b).await;
    let quando: time::OffsetDateTime =
        sqlx::query_scalar("select encerrado_em from atendimentos").fetch_one(&b.dono).await.unwrap();
    let d = clinico::resumo::Dono {
        clinica: b.casas[0].id,
        id: id.parse().unwrap(),
        paciente: b.casas[0].paciente,
        profissional: b.casas[0].profissional,
        quando,
    };
    let antigo = clinico::resumo::de_atendimento(&d, TEXTO, &json!([]), &json!({}), (&json!([]), None), None);
    sqlx::raw_sql("alter table atendimentos disable trigger atendimento_encerrado_fixo")
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("update atendimentos set assinou = null, resumo_hash = $1")
        .bind(antigo.as_slice())
        .execute(&b.dono)
        .await
        .unwrap();
    let (_, v) = medica(&b, "GET", &format!("/atendimentos/{id}/selo"), Value::Null).await;
    assert_eq!((&v["confere"], &v["assinou"]), (&json!(true), &Value::Null), "{v}");
}
