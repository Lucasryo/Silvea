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
    let liga = Some(json!({ "versao": 1, "usuario_id": medica, "pin": apoio::PIN, "motivo": "médica nova" }));
    assert_eq!(erro(&b, G, "PATCH", &dela, liga.clone()).await, falta);
    let ficha = async |v: Value| {
        let f = b.pede(0, G, "GET", &format!("{dela}/ficha"), None).await.1;
        let mut m = v;
        m["versao"] = f["versao"].clone();
        m["pin"] = json!(apoio::PIN);
        m["motivo"] = json!("acerto do registro");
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
            v["pin"] = json!(apoio::PIN);
            v["motivo"] = json!("também atendo");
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

/// Quem dá registro a uma pessoa que entra no sistema, ou se põe como quem atende, confirma com PIN e motivo. Quem já
/// atende fica sabendo, e a Silvea recebe o registro para conferir.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dar_registro_a_alguem_pede_pin_e_motivo_e_avisa_quem_atende(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let g = c.pessoas[&G].id;
    let corpo = |mais: Value| {
        let mut v = json!({ "nome": "Sofia Lins", "usuario_id": g, "conselho": "CRM", "numero": "445566", "uf": "SP" });
        v.as_object_mut().unwrap().extend(mais.as_object().unwrap().clone());
        Some(v)
    };
    let conta =
        async |sql: &'static str| sqlx::query_scalar::<_, i64>(sql).bind(g).fetch_one(&b.dono).await.unwrap();
    let quer = |s: S, c: &str| (s, c.to_owned());
    let e = async |c: Option<Value>| erro(&b, G, "POST", "/profissionais", c).await;
    assert_eq!(e(corpo(json!({}))).await, quer(S::UNPROCESSABLE_ENTITY, "pede_pin"));
    assert_eq!(e(corpo(json!({ "pin": apoio::PIN }))).await, quer(S::UNPROCESSABLE_ENTITY, "pede_pin"));
    assert_eq!(
        e(corpo(json!({ "pin": apoio::PIN, "motivo": "oi" }))).await,
        quer(S::UNPROCESSABLE_ENTITY, "falta_motivo")
    );
    assert_eq!(
        e(corpo(json!({ "pin": "0000", "motivo": "também atendo" }))).await,
        quer(S::UNPROCESSABLE_ENTITY, "pin_errado")
    );
    assert_eq!(
        e(corpo(json!({ "numero": "000000" }))).await,
        quer(S::UNPROCESSABLE_ENTITY, "registro_invalido")
    );
    assert_eq!(conta("select count(*) from profissionais where usuario_id = $1").await, 0);
    let sim = json!({ "pin": apoio::PIN, "motivo": "também atendo" });
    let (s, v) = b.pede(0, G, "POST", "/profissionais", corpo(sim.clone())).await;
    assert_eq!(s, S::CREATED, "a dona que também atende continua podendo: {v}");
    assert_eq!(conta("select count(*) from auditoria where usuario_id = $1 and acao = 'criou' and detalhe ->> 'motivo' = 'também atendo'").await, 1);
    let avisado: Vec<Uuid> =
        sqlx::query_scalar("select usuario_id from avisos_da_conta where tipo = 'novo_registro'")
            .fetch_all(&b.dono)
            .await
            .unwrap();
    assert_eq!(avisado, [c.pessoas[&P].id], "só quem já atende, e não quem fez");

    // O registro dela na ficha: a própria gerência também confirma. De quem só atende, não.
    let rota = format!("/profissionais/{}/ficha", v["id"].as_str().unwrap());
    let muda = |mais: Value| {
        let mut v = json!({ "versao": 1, "numero": "778899" });
        v.as_object_mut().unwrap().extend(mais.as_object().unwrap().clone());
        Some(v)
    };
    assert_eq!(erro(&b, G, "PATCH", &rota, muda(json!({}))).await, quer(S::UNPROCESSABLE_ENTITY, "pede_pin"));
    assert_eq!(
        b.pede(0, G, "PATCH", &rota, Some(json!({ "versao": 1, "telefone": "11987654321" }))).await.0,
        S::OK,
        "o resto da ficha não pede"
    );
    let mut com = sim.clone();
    com["versao"] = json!(2);
    assert_eq!(b.pede(0, G, "PATCH", &rota, muda(com)).await.0, S::OK);
    let (numero, conferido): (String, bool) =
        sqlx::query_as("select numero, conferido_em is not null from registros_a_conferir r join profissionais p on p.id = r.profissional_id where p.usuario_id = $1")
            .bind(g).fetch_one(&b.dono).await.unwrap();
    assert_eq!((numero.as_str(), conferido), ("778899", false));

    // Atende só ela, com secretária e enfermagem: o próprio registro não pede nada. Dar registro a outra pessoa pede.
    sqlx::query(
        "update profissionais set ativo = false where clinica_id = $1 and usuario_id is distinct from $2",
    )
    .bind(c.id)
    .bind(g)
    .execute(&b.dono)
    .await
    .unwrap();
    assert_eq!(b.pede(0, G, "PATCH", &rota, Some(json!({ "versao": 3, "numero": "990011" }))).await.0, S::OK);
    let outra = json!({ "nome": "Paula Reis", "usuario_id": c.pessoas[&E].id, "conselho": "COREN", "numero": "123456", "uf": "SP" });
    assert_eq!(e(Some(outra)).await, quer(S::UNPROCESSABLE_ENTITY, "pede_pin"));

    // Sozinha na clínica, nada a mais: é o primeiro dia dela.
    sqlx::query("update usuarios set ativo = false where clinica_id = $1 and id <> $2")
        .bind(c.id)
        .bind(g)
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(b.pede(0, G, "PATCH", &rota, Some(json!({ "versao": 4, "numero": "445566" }))).await.0, S::OK);
}

/// A médica convidada sem registro põe o dela ao entrar, e a agenda nasce junto. Só para si, só na primeira vez.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_foi_convidado_poe_o_proprio_registro(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    // A enfermagem da banca não tem ficha: com o cargo de quem atende, é a convidada.
    let sonia = c.pessoas[&E].id;
    sqlx::query("update usuarios set cargo = 'Profissional', nome = 'dra Sônia Melo' where id = $1")
        .bind(sonia)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("insert into horarios_clinica (clinica_id, dia, de_min, ate_min) values ($1, 1, 480, 1080)")
        .bind(c.id)
        .execute(&b.dono)
        .await
        .unwrap();
    let diz = |n: &str| Some(json!({ "conselho": "CRM", "numero": n, "uf": "PE" }));
    let invalido = (S::UNPROCESSABLE_ENTITY, "registro_invalido".to_owned());
    for torto in ["12O456", "12345O", "123456789"] {
        assert_eq!(erro(&b, E, "POST", "/meu-registro", diz(torto)).await, invalido, "{torto}");
    }
    let (st, v) = b.pede(0, E, "POST", "/meu-registro", diz("21345")).await;
    assert_eq!(
        (st, &v["nome"], &v["curto"], &v["conselho"], &v["usuario"]["id"]),
        (S::CREATED, &json!("dra Sônia Melo"), &json!("dra Sônia"), &json!("CRM 21345 PE"), &json!(sonia)),
        "{v}"
    );
    assert_eq!(v["expediente"], json!([{ "dia": 1, "de_min": 480, "ate_min": 1080 }]));
    let ja = (S::CONFLICT, "pessoa_ja_atende".to_owned());
    assert_eq!(erro(&b, E, "POST", "/meu-registro", diz("99887")).await, ja);
    // Nem quem já atende, nem quem perdeu a ficha por decisão de quem cuida da equipe.
    assert_eq!(erro(&b, P, "POST", "/meu-registro", diz("99887")).await, ja);
    sqlx::query("update profissionais set usuario_id = null, ativo = false where usuario_id = $1")
        .bind(sonia)
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(erro(&b, E, "POST", "/meu-registro", diz("99887")).await, ja);
    // Quem não atende não vira quem atende por aqui, nem a gerência, que pede PIN e motivo no caminho dela.
    for q in [R, F, G] {
        assert_eq!(b.pede(0, q, "POST", "/meu-registro", diz("99887")).await.0, S::FORBIDDEN, "{q:?}");
    }
    // A vizinha só grava na própria casa, e nada do que foi dito aqui aparece lá.
    let la = b.casas[1].pessoas[&E].id;
    sqlx::query("update usuarios set cargo = 'Profissional' where id = $1")
        .bind(la)
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(b.pede(1, E, "POST", "/meu-registro", diz("21345")).await.0, S::CREATED);
    let quantas = |casa: Uuid| {
        sqlx::query_scalar::<_, i64>("select count(*) from profissionais where clinica_id = $1")
            .bind(casa)
            .fetch_one(&b.dono)
    };
    assert_eq!((quantas(c.id).await.unwrap(), quantas(b.casas[1].id).await.unwrap()), (2, 2));
    let l = b.pede(1, G, "GET", "/profissionais", None).await.1;
    assert!(!l.to_string().contains("Sônia"), "{l}");
}
