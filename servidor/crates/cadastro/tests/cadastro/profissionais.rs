use axum::http::StatusCode as S;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{E, F, G, P, R, banca, erro};

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_atende_nasce_muda_e_sai(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let (t1, t2) = (Uuid::now_v7(), Uuid::now_v7());
    sqlx::query("insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Consulta', 45), ($1, $3, 'Retorno', 30)")
        .bind(c.id).bind(t1).bind(t2).execute(&b.dono).await.unwrap();
    // De outra especialidade: não entra sozinho na agenda de quem é do coração.
    sqlx::query("insert into tipos_atendimento (clinica_id, id, nome, duracao_min, especialidade) values ($1, $2, 'Consulta de gastro', 40, 'Gastroenterologia')")
        .bind(c.id).bind(Uuid::now_v7()).execute(&b.dono).await.unwrap();
    sqlx::query("insert into horarios_clinica (clinica_id, dia, de_min, ate_min) values ($1, 1, 480, 1080)")
        .bind(c.id)
        .execute(&b.dono)
        .await
        .unwrap();

    // Sem usuário: quem atende e não entra no sistema. O que não veio nasce do que a clínica já tem.
    let id = Uuid::now_v7();
    let corpo = json!({ "id": id, "nome": "Dra. Lia  Fontes", "conselho": "CRM", "numero": "445566", "uf": "sp", "duracao_min": 40,
        "sala_id": c.sala, "especialidades": [{ "nome": "Cardiologia", "rqe": "777" }] });
    let (st, v) = b.pede(0, G, "POST", "/profissionais", Some(corpo.clone())).await;
    assert_eq!(
        (st, &v["nome"], &v["curto"], &v["conselho"], &v["usuario"]),
        (S::CREATED, &json!("Dra. Lia Fontes"), &json!("Dra. Lia"), &json!("CRM 445566 SP"), &Value::Null),
        "{v}"
    );
    assert_eq!(v["expediente"], json!([{ "dia": 1, "de_min": 480, "ate_min": 1080 }]));
    assert_eq!(
        v["tipos"].as_array().unwrap().iter().map(|t| t["duracao_min"].clone()).collect::<Vec<_>>(),
        [json!(40), json!(40)]
    );
    assert_eq!(b.pede(0, G, "POST", "/profissionais", Some(corpo)).await.0, S::CREATED);
    let l = b.pede(0, G, "GET", "/profissionais", None).await.1;
    assert_eq!(l["itens"].as_array().unwrap().len(), 2, "repetir não duplica: {l}");
    let f = b.pede(0, G, "GET", &format!("/profissionais/{id}/ficha"), None).await.1;
    assert_eq!((&f["numero"], &f["especialidades"][0]["rqe"]), (&json!("445566"), &json!("777")));

    // Com usuário: só quem atende, e uma vez só.
    let com = |u: Uuid| {
        Some(json!({ "nome": "Paula Reis", "usuario_id": u, "tipos": [{ "id": t2 }], "expediente": [] }))
    };
    assert_eq!(
        erro(&b, G, "POST", "/profissionais", com(c.pessoas[&R].id)).await,
        (S::UNPROCESSABLE_ENTITY, "pessoa_nao_atende".into())
    );
    assert_eq!(
        erro(&b, G, "POST", "/profissionais", com(c.pessoas[&P].id)).await,
        (S::CONFLICT, "pessoa_ja_atende".into())
    );
    let (st, paula) = b.pede(0, G, "POST", "/profissionais", com(c.pessoas[&E].id)).await;
    assert_eq!(
        (st, &paula["tipos"], &paula["expediente"]),
        (S::CREATED, &json!([{ "id": t2, "duracao_min": null }]), &json!([])),
        "{paula}"
    );

    // Quem pode receitar não entra sem conselho: nem criando, nem ligando o acesso depois, nem apagando na ficha.
    let medica = Uuid::now_v7();
    sqlx::query("insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash) values ($1, $2, 'Dra. Nova', 'nova@x.exemplo', 'Profissional', 'x')")
        .bind(c.id).bind(medica).execute(&b.dono).await.unwrap();
    let falta = (S::UNPROCESSABLE_ENTITY, "falta_conselho".to_owned());
    let nova = json!({ "nome": "Dra. Nova", "usuario_id": medica });
    assert_eq!(erro(&b, G, "POST", "/profissionais", Some(nova.clone())).await, falta);
    let (_, solta) = b.pede(0, G, "POST", "/profissionais", Some(json!({ "nome": "Dra. Nova" }))).await;
    let dela = format!("/profissionais/{}", solta["id"].as_str().unwrap());
    let liga = Some(json!({ "versao": 1, "usuario_id": medica }));
    assert_eq!(erro(&b, G, "PATCH", &dela, liga.clone()).await, falta);
    let ficha = async |v: Value| {
        let f = b.pede(0, G, "GET", &format!("{dela}/ficha"), None).await.1;
        let mut m = v;
        m["versao"] = f["versao"].clone();
        erro(&b, G, "PATCH", &format!("{dela}/ficha"), Some(m)).await
    };
    assert_eq!(ficha(json!({ "conselho": "CRO", "numero": "1234", "uf": "SP" })).await.0, S::OK);
    let (st, ligada) = b.pede(0, G, "PATCH", &dela, liga).await;
    assert_eq!(st, S::OK, "{ligada}");
    assert_eq!(ficha(json!({ "conselho": null, "numero": null, "uf": null })).await, falta);

    let rota = format!("/profissionais/{id}");
    let m = json!({ "versao": 1, "curto": "Lia", "sala_id": null, "tipos": [{ "id": t1, "duracao_min": 60 }],
        "expediente": [{ "dia": 2, "de_min": 780, "ate_min": 1080 }, { "dia": 2, "de_min": 480, "ate_min": 720 }] });
    // O preço dela neste tipo é dito em Serviços e preços. Mudar o tempo aqui não o apaga.
    sqlx::query("update profissional_tipos set preco = 42000 where tipo_id = $1")
        .bind(t1)
        .execute(&b.dono)
        .await
        .unwrap();
    let (st, v) = b.pede(0, G, "PATCH", &rota, Some(m.clone())).await;
    assert_eq!(
        (st, &v["sala_id"], &v["tipos"][0]["duracao_min"], &v["expediente"][0]["de_min"], &v["versao"]),
        (S::OK, &Value::Null, &json!(60), &json!(480), &json!(2)),
        "{v}"
    );
    let precos: Vec<(Uuid, Option<i64>)> =
        sqlx::query_as("select tipo_id, preco from profissional_tipos where profissional_id = $1")
            .bind(id)
            .fetch_all(&b.dono)
            .await
            .unwrap();
    assert_eq!(precos, [(t1, Some(42000))]);
    assert_eq!(erro(&b, G, "PATCH", &rota, Some(m)).await.1, "versao_antiga");
    for (campo, x, cod) in [
        ("nome", json!(" "), "nome_invalido"),
        ("duracao_min", json!(2), "duracao_invalida"),
        ("conselho", json!("CRM"), "falta_conselho"),
        ("expediente", json!([{ "dia": 1, "de_min": 9, "ate_min": 3 }]), "expediente_invalido"),
        ("tipos", json!([{ "id": t1 }, { "id": t1 }]), "tipo_repetido"),
    ] {
        let mut n = json!({ "nome": "Caio Reis" });
        n[campo] = x;
        assert_eq!(
            erro(&b, G, "POST", "/profissionais", Some(n)).await,
            (S::UNPROCESSABLE_ENTITY, cod.into())
        );
    }

    // Com gente marcada não desliga. Sem, desliga, e volta igual.
    sqlx::query("insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, criado_por) \
        select $1, gen_random_uuid(), $2, $3, $4, now() + d * interval '1 day', now() + d * interval '1 day' + interval '30 min', $5 from unnest(array[-3, 2, 9]) d")
        .bind(c.id).bind(c.paciente).bind(id).bind(t1).bind(c.pessoas[&R].id).execute(&b.dono).await.unwrap();
    let v2 = Some(json!({ "versao": 2 }));
    let (st, r) = b.pede(0, G, "POST", &format!("{rota}/desligar"), v2.clone()).await;
    assert_eq!((st, &r["erro"]["codigo"]), (S::CONFLICT, &json!("tem_horarios")));
    assert!(r["erro"]["mensagem"].as_str().unwrap().contains("2 horários"), "{r}");
    sqlx::query("update compromissos set situacao = 'cancelado', motivo = 'teste' where inicio > now()")
        .execute(&b.dono)
        .await
        .unwrap();
    let (st, v) = b.pede(0, G, "POST", &format!("{rota}/desligar"), v2).await;
    assert_eq!((st, &v["ativo"], v["tipos"].as_array().unwrap().len()), (S::OK, &json!(false), 1), "{v}");
    assert_eq!(
        erro(&b, G, "POST", &format!("{rota}/desligar"), Some(json!({ "versao": 3 }))).await.1,
        "passo_errado"
    );
    assert_eq!(
        b.pede(0, G, "POST", &format!("{rota}/religar"), Some(json!({ "versao": 3 }))).await.1["ativo"],
        true
    );

    for cargo in [R, P, E, F] {
        assert_eq!(b.pede(0, cargo, "GET", "/profissionais", None).await.0, S::FORBIDDEN);
        assert_eq!(
            b.pede(0, cargo, "POST", "/profissionais", Some(json!({ "nome": "Caio Reis" }))).await.0,
            S::FORBIDDEN
        );
        assert_eq!(
            b.pede(0, cargo, "PATCH", &rota, Some(json!({ "versao": 4, "nome": "Outro" }))).await.0,
            S::FORBIDDEN
        );
        for r in ["desligar", "religar"] {
            assert_eq!(
                b.pede(0, cargo, "POST", &format!("{rota}/{r}"), Some(json!({ "versao": 4 }))).await.0,
                S::FORBIDDEN
            );
        }
    }
    // A casa ao lado não vê, não mexe e não usa nada daqui.
    assert!(!b.pede(1, G, "GET", "/profissionais", None).await.1.to_string().contains(&id.to_string()));
    assert_eq!(b.pede(1, G, "GET", &rota, None).await.0, S::NOT_FOUND);
    assert_eq!(
        b.pede(1, G, "PATCH", &rota, Some(json!({ "versao": 4, "nome": "Outro" }))).await.0,
        S::NOT_FOUND
    );
    for r in ["desligar", "religar"] {
        assert_eq!(
            b.pede(1, G, "POST", &format!("{rota}/{r}"), Some(json!({ "versao": 4 }))).await.0,
            S::NOT_FOUND
        );
    }
    for (campo, x) in [
        ("usuario_id", json!(c.pessoas[&E].id)),
        ("sala_id", json!(c.sala)),
        ("tipos", json!([{ "id": t1 }])),
    ] {
        let mut n = json!({ "nome": "Caio Reis" });
        n[campo] = x;
        assert_eq!(b.pede(1, G, "POST", "/profissionais", Some(n)).await.0, S::NOT_FOUND, "{campo}");
    }
}

/// A dona que também atende: continua gerente, lê e escreve prontuário enquanto tem agenda, e perde ao sair dela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_dona_que_atende(dono: PgPool) {
    let b = banca(dono).await;
    let dona = b.casas[0].pessoas[&G].id;
    let rota = format!("/pacientes/{}/exames", b.casas[0].paciente);
    assert_eq!(b.pede(0, G, "GET", &rota, None).await.0, S::FORBIDDEN);
    let corpo = |registro: bool| {
        let mut v = json!({ "nome": "Dra. Sofia Lins", "usuario_id": dona });
        if registro {
            v["conselho"] = json!("CRM");
            v["numero"] = json!("998877");
            v["uf"] = json!("SP");
        }
        Some(v)
    };
    // Sem registro no conselho, ninguém ganha prontuário.
    assert_eq!(
        erro(&b, G, "POST", "/profissionais", corpo(false)).await,
        (S::UNPROCESSABLE_ENTITY, "falta_conselho".into())
    );
    let (st, p) = b.pede(0, G, "POST", "/profissionais", corpo(true)).await;
    assert_eq!(st, S::CREATED, "{p}");
    assert_eq!(b.pede(0, G, "GET", &rota, None).await.0, S::OK);
    let id = p["id"].as_str().unwrap();
    let (st, p) = b
        .pede(0, G, "POST", &format!("/profissionais/{id}/desligar"), Some(json!({ "versao": p["versao"] })))
        .await;
    assert_eq!(st, S::OK, "{p}");
    assert_eq!(b.pede(0, G, "GET", &rota, None).await.0, S::FORBIDDEN, "saiu da agenda, saiu do prontuário");
}
