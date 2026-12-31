//! A nutricionista fora do consultório: recordatório, grupos, empresas, visitas e pendências.

#![allow(clippy::unwrap_used)]

use apoio::{Banca, PIN};
use axum::http::StatusCode as S;
use nucleo::permissao::Cargo::{self, Financeiro as F, Gerencia as G, Profissional as P, Recepcao as R};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn banca(dono: PgPool) -> Banca {
    let b = Banca::com_motor(dono, nutricao::rotas(), nutricao::area()).await;
    b.atende(&["nutricao"]).await;
    sqlx::raw_sql(
        "insert into modulos_clinica (clinica_id, modulo, estado) select c.id, m, 'ligado' from clinicas c, unnest(array['nutricao', 'grupos', 'empresas']) m; \
         update profissionais set conselho = 'CRN 12345 SP'; \
         insert into alimentos (id, nome, busca, grupo, fonte, por_100g) values \
           (md5('arroz')::uuid, 'Arroz, exemplo', 'arroz, exemplo', 'Cereais', 'Fonte de mentira', '{\"kcal\":130,\"proteina\":2.5}'), \
           (md5('leite')::uuid, 'Leite, exemplo', 'leite, exemplo', 'Leites', 'Fonte de mentira', '{\"kcal\":60,\"proteina\":3}'), \
           (md5('sal')::uuid, 'Sal, exemplo', 'sal, exemplo', 'Temperos', 'Fonte de mentira', '{\"sodio\":39000}')",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    b
}

async fn id(b: &Banca, n: &str) -> Uuid {
    sqlx::query_scalar("select md5($1)::uuid").bind(n).fetch_one(&b.dono).await.unwrap()
}

async fn erro(b: &Banca, c: Cargo, m: &str, r: &str, v: Value) -> (S, String) {
    let (st, v) = b.pede(0, c, m, r, Some(v)).await;
    (st, v["erro"]["codigo"].as_str().unwrap_or_default().to_owned())
}
fn e422(c: &str) -> (S, String) {
    (S::UNPROCESSABLE_ENTITY, c.into())
}
fn e409(c: &str) -> (S, String) {
    (S::CONFLICT, c.into())
}

async fn leituras(b: &Banca, paciente: Uuid) -> i64 {
    sqlx::query_scalar("select count(distinct (usuario_id, alvo_id)) from auditoria where acao = 'leu_prontuario' and alvo_id = $1")
        .bind(paciente)
        .fetch_one(&b.dono)
        .await
        .unwrap()
}

/// Mais uma pessoa na clínica, com o nome dito.
async fn pessoa(b: &Banca, n: usize, nome: &str) -> Uuid {
    sqlx::query_scalar(
        "insert into pacientes (clinica_id, id, nome) values ($1, md5($1::text || $2)::uuid, $2) returning id",
    )
    .bind(b.casas[n].id)
    .bind(nome)
    .fetch_one(&b.dono)
    .await
    .unwrap()
}

/// Almoço de 200 g de arroz e uma pitada de sal, e o lanche de 200 g de leite: 380 kcal.
async fn comida(b: &Banca) -> Value {
    json!([
        { "nome": "Almoço", "hora": "12:30", "nota": "Comeu no trabalho", "itens": [
            { "alimento_id": id(b, "arroz").await, "nome": "outro nome", "gramas": 200, "medida": "colher de sopa", "quantidade": 8 },
            { "alimento_id": id(b, "sal").await, "gramas": 0.5, "medida": null, "quantidade": null }] },
        { "nome": "Lanche", "hora": null, "nota": null, "itens": [
            { "alimento_id": id(b, "leite").await, "gramas": 200, "medida": "copo", "quantidade": 1 }] }
    ])
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn recordatorio_de_ponta_a_ponta(dono: PgPool) {
    let b = banca(dono).await;
    let n = b.casas[0].paciente;
    let rota = format!("/pacientes/{n}/recordatorios");
    let corpo = json!({ "refeicoes": comida(&b).await, "nota": "Dia comum" });
    let (st, r) = b.pede(0, P, "POST", &rota, Some(corpo.clone())).await;
    assert_eq!(st, S::CREATED, "{r}");
    assert_eq!(r["somas"]["total"]["kcal"], 380.0);
    assert_eq!(r["refeicoes"][0]["itens"][0]["nome"], "Arroz, exemplo", "o nome é o do alimento");
    assert_eq!((&r["pode_mudar"], &r["versao"]), (&json!(true), &json!(1)));
    let ontem: bool =
        sqlx::query_scalar("select $1::date = (now() at time zone 'America/Sao_Paulo')::date - 1")
            .bind(r["dia"].as_str().unwrap())
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert!(ontem, "sem dia é ontem");
    assert_eq!(leituras(&b, n).await, 1);

    let um = format!("/recordatorios/{}", r["id"].as_str().unwrap());
    let mut novo = json!({ "versao": 1, "dia": r["dia"], "refeicoes": r["refeicoes"], "nota": null });
    novo["refeicoes"][1]["itens"] = json!([]);
    let (m, _) = b.vai_e_volta(P, "PUT", &um, novo.clone()).await;
    assert_eq!((&m["somas"]["total"]["kcal"], &m["versao"]), (&json!(260.0), &json!(2)));
    let v = b.pede(0, P, "GET", &um, None).await.1["versao"].clone();
    novo["versao"] = json!(0);
    assert_eq!(erro(&b, P, "PUT", &um, novo.clone()).await, e409("versao_antiga"));
    novo["versao"] = v.clone();
    novo["dia"] = json!("2999-01-01");
    assert_eq!(erro(&b, P, "PUT", &um, novo.clone()).await, e422("data_futura"));
    novo["dia"] = r["dia"].clone();
    novo["refeicoes"][0]["itens"][0]["alimento_id"] = json!(Uuid::from_u128(9));
    assert_eq!(erro(&b, P, "PUT", &um, novo).await, e422("alimento_desconhecido"));

    // Mudar o alimento depois não muda o que foi contado.
    sqlx::raw_sql("update alimentos set por_100g = '{\"kcal\":999}' where id = md5('leite')::uuid")
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(b.pede(0, P, "GET", &um, None).await.1["somas"]["total"]["kcal"], 380.0);
    let l = b.pede(0, P, "GET", &rota, None).await.1;
    assert_eq!((&l["itens"][0]["kcal"], &l["itens"][0]["refeicoes"]), (&json!(380), &json!(2)));
    assert_eq!(l["cursor"], Value::Null);

    // Vira o começo do plano, sem a nota do que a pessoa contou.
    let planos = format!("/pacientes/{n}/planos-alimentares");
    let de = json!({ "nome": "Do recordatório", "a_partir_de_recordatorio": r["id"] });
    let (st, p) = b.pede(0, P, "POST", &planos, Some(de)).await;
    assert_eq!(st, S::CREATED, "{p}");
    assert_eq!((&p["refeicoes"][0]["nome"], &p["refeicoes"][0]["nota"]), (&json!("Almoço"), &Value::Null));
    let duas = json!({ "nome": "Das duas", "a_partir_de_recordatorio": r["id"], "a_partir_de": p["id"] });
    assert_eq!(erro(&b, P, "POST", &planos, duas).await, e422("uma_base"));
    let outra = pessoa(&b, 0, "Rute de Mentira").await;
    let de = json!({ "nome": "De outra pessoa", "a_partir_de_recordatorio": r["id"] });
    assert_eq!(
        erro(&b, P, "POST", &format!("/pacientes/{outra}/planos-alimentares"), de).await.0,
        S::NOT_FOUND
    );

    // Quem não lê prontuário, e a clínica do lado.
    for c in [R, F] {
        assert_eq!(b.pede(0, c, "GET", &um, None).await.0, S::FORBIDDEN);
        assert_eq!(b.pede(0, c, "POST", &rota, Some(corpo.clone())).await.0, S::FORBIDDEN);
    }
    assert_eq!(b.pede(1, P, "GET", &um, None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "GET", &rota, None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "POST", &rota, Some(json!({ "refeicoes": [] }))).await.0, S::NOT_FOUND);
    let muda = json!({ "versao": v, "dia": r["dia"], "refeicoes": [], "nota": null });
    assert_eq!(b.pede(1, P, "PUT", &um, Some(muda.clone())).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "DELETE", &um, Some(json!({ "versao": v }))).await.0, S::NOT_FOUND);

    b.vai_e_volta(P, "DELETE", &um, json!({ "versao": v })).await;
    let v = b.pede(0, P, "GET", &um, None).await.1["versao"].clone();
    // Passou um dia: é prontuário, e nem o banco deixa.
    sqlx::raw_sql(
        "alter table recordatorios disable trigger fixa; update recordatorios set criado_em = now() - interval '25 hours'; \
         alter table recordatorios enable trigger fixa",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    let mut muda = muda;
    muda["versao"] = v.clone();
    assert_eq!(erro(&b, P, "PUT", &um, muda).await, e409("passou_um_dia"));
    assert_eq!(erro(&b, P, "DELETE", &um, json!({ "versao": v })).await, e409("passou_um_dia"));
    assert_eq!(b.pede(0, P, "GET", &um, None).await.1["pode_mudar"], false);
}

/// O que foi medido num atendimento que depois ganhou a marca de escrito na ficha errada.
async fn enganado(b: &Banca, paciente: Uuid, ficha: &str, valores: Value, contas: Value) {
    let (c, a) = (&b.casas[0], Uuid::now_v7());
    let quem = c.pessoas[&P].id;
    sqlx::query(
        "insert into atendimentos (clinica_id, id, paciente_id, profissional_id, texto) values ($1, $2, $3, $4, 'Texto')",
    )
    .bind(c.id)
    .bind(a)
    .bind(paciente)
    .bind(c.profissional)
    .execute(&b.dono)
    .await
    .unwrap();
    sqlx::query(
        "insert into avaliacoes (clinica_id, id, paciente_id, ficha, quando, valores, contas, feita_por, atendimento_id) \
         values ($1, gen_random_uuid(), $2, $3, now(), $4, $5, $6, $7)",
    )
    .bind(c.id)
    .bind(paciente)
    .bind(ficha)
    .bind(valores)
    .bind(contas)
    .bind(quem)
    .bind(a)
    .execute(&b.dono)
    .await
    .unwrap();
    sqlx::query(
        "update atendimentos set situacao = 'encerrado', encerrado_em = now(), encerrado_por = $2, resumo_hash = '\\x00', \
             enganado_em = now(), enganado_por = $2, enganado_motivo = 'Era de outra pessoa' where id = $1",
    )
    .bind(a)
    .bind(quem)
    .execute(&b.dono)
    .await
    .unwrap();
}

async fn grupo(b: &Banca) -> String {
    let (st, g) = b.pede(0, P, "POST", "/grupos", Some(json!({ "nome": "Box de Mentira" }))).await;
    assert_eq!(st, S::CREATED, "{g}");
    g["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn grupo_e_quem_esta_nele(dono: PgPool) {
    let b = banca(dono).await;
    let n = b.casas[0].paciente;
    let torto = json!({ "nome": "Turma das seis", "telefone": "123" });
    let r = b.pede(0, P, "POST", "/grupos", Some(torto)).await;
    assert_eq!((r.0, &r.1["erro"]["codigo"]), (S::UNPROCESSABLE_ENTITY, &json!("telefone_invalido")));
    let novo = json!({ "nome": "Turma das seis", "onde": "Galpão 3", "telefone": " " });
    let (g, _) = b.vai_e_volta(P, "POST", "/grupos", novo).await;
    assert_eq!((&g["situacao"], &g["telefone"], &g["pessoas"]), (&json!("ativo"), &Value::Null, &json!([])));

    let g = format!("/grupos/{}", grupo(&b).await);
    let gente = format!("{g}/pessoas");
    b.vai_e_volta(P, "PATCH", &g, json!({ "versao": 1, "nome": "Box novo", "contato": "Coach Bento" })).await;
    let v = b.pede(0, P, "GET", &g, None).await.1["versao"].clone();
    assert_eq!(
        erro(&b, P, "PATCH", &g, json!({ "versao": 0, "nome": "Box velho" })).await,
        e409("versao_antiga")
    );
    assert_eq!(
        erro(&b, P, "PATCH", &g, json!({ "versao": v, "situacao": "parado" })).await,
        e422("situacao_invalida")
    );

    let rute = pessoa(&b, 0, "Rute de Mentira").await;
    sqlx::query(
        "insert into avaliacoes (clinica_id, id, paciente_id, ficha, quando, valores, contas, feita_por) \
         values ($1, gen_random_uuid(), $2, 'antropometria', now(), '{\"peso\":61.5}', '{\"gasto_dia\":2100,\"gasto_repouso\":1400}', $3)",
    )
    .bind(b.casas[0].id)
    .bind(rute)
    .bind(b.casas[0].pessoas[&P].id)
    .execute(&b.dono)
    .await
    .unwrap();
    // A medida que foi parar na ficha dela por engano não vira o peso nem a meta dela.
    enganado(&b, rute, "antropometria", json!({ "peso": 98.0 }), json!({ "gasto_dia": 3100 })).await;
    b.vai_e_volta(P, "POST", &gente, json!({ "ids": [n, rute] })).await;
    let (st, com) = b.pede(0, P, "POST", &gente, Some(json!({ "ids": [n, rute, n] }))).await;
    assert_eq!((st, com["pessoas"].as_array().unwrap().len()), (S::OK, 2), "{com}");
    // De novo não repete, nem vira outro passo.
    let passo = b.passo(0).await;
    b.pede(0, P, "POST", &gente, Some(json!({ "paciente_id": n }))).await;
    assert_eq!(b.passo(0).await, passo);
    let da_rute =
        com["pessoas"].as_array().unwrap().iter().find(|p| p["paciente"]["id"] == json!(rute)).unwrap();
    assert_eq!((&da_rute["ultima_avaliacao"]["peso"], &da_rute["plano"]), (&json!(61.5), &Value::Null));
    assert_eq!(leituras(&b, rute).await, 1);
    assert_eq!(b.pede(0, P, "GET", "/grupos", None).await.1["itens"][0]["pessoas"], 2);

    // A recepção vê a lista, sem peso nem plano, e nada fica como leitura de prontuário.
    let r = b.pede(0, R, "GET", &g, None).await.1;
    assert!(r["pessoas"][0]["paciente"]["nome"].is_string());
    assert!(r["pessoas"][0].get("ultima_avaliacao").is_none() && r["pessoas"][0].get("plano").is_none());
    assert_eq!(leituras(&b, rute).await, 1);
    assert_eq!(b.pede(0, R, "POST", &gente, Some(json!({ "ids": [n] }))).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(0, R, "GET", &format!("{g}/metas-sugeridas"), None).await.0, S::FORBIDDEN);

    let m = b.pede(0, P, "GET", &format!("{g}/metas-sugeridas"), None).await.1;
    let da = |p: Uuid| {
        m["itens"].as_array().unwrap().iter().find(|i| i["paciente"]["id"] == json!(p)).unwrap().clone()
    };
    assert_eq!((&da(rute)["kcal"], &da(rute)["falta"]), (&json!(2100.0), &Value::Null));
    assert_eq!((&da(n)["kcal"], &da(n)["falta"]), (&Value::Null, &json!("Falta a avaliação de medidas.")));
    assert!(m["fonte"].as_str().unwrap().contains("2001"));

    // O vizinho não vê, não muda e não põe a sua gente aqui; nem a daqui entra com gente de lá.
    let de_la = b.casas[1].paciente;
    for (m, r, v) in [
        ("GET", g.clone(), None),
        ("PATCH", g.clone(), Some(json!({ "versao": 1, "nome": "Meu" }))),
        ("POST", gente.clone(), Some(json!({ "ids": [de_la] }))),
        ("DELETE", format!("{gente}/{n}"), None),
        ("GET", format!("{g}/metas-sugeridas"), None),
        (
            "POST",
            format!("{g}/planos"),
            Some(
                json!({ "modelo_id": n, "pessoas": [{ "paciente_id": de_la, "plano_id": n, "kcal": null }] }),
            ),
        ),
    ] {
        assert_eq!(b.pede(1, P, m, &r, v).await.0, S::NOT_FOUND, "{m} {r}");
    }
    assert_eq!(b.pede(0, P, "POST", &gente, Some(json!({ "ids": [de_la] }))).await.0, S::NOT_FOUND);
    assert_eq!(erro(&b, P, "POST", &gente, json!({})).await, e422("sem_pessoas"));

    b.vai_e_volta(P, "DELETE", &format!("{gente}/{rute}"), Value::Null).await;
    assert_eq!(b.pede(0, P, "DELETE", &format!("{gente}/{rute}"), None).await.0, S::NO_CONTENT);
    assert_eq!(b.pede(0, P, "DELETE", &format!("{gente}/{rute}"), None).await.0, S::NOT_FOUND);
    b.pede(0, P, "PATCH", &g, Some(json!({ "versao": v, "situacao": "encerrado" }))).await;
    assert_eq!(erro(&b, P, "POST", &gente, json!({ "ids": [rute] })).await, e409("grupo_encerrado"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn um_plano_para_cada_um(dono: PgPool) {
    let b = banca(dono).await;
    let n = b.casas[0].paciente;
    let rute = pessoa(&b, 0, "Rute de Mentira").await;
    let fora = pessoa(&b, 0, "Davi de Mentira").await;
    sqlx::query("insert into alergias (clinica_id, id, paciente_id, substancia, gravidade, registrada_por) values ($1, gen_random_uuid(), $2, 'Leite', 'grave', $3)")
        .bind(b.casas[0].id).bind(rute).bind(b.casas[0].pessoas[&P].id).execute(&b.dono).await.unwrap();
    // O modelo tem 380 kcal.
    let (_, p) = b
        .pede(
            0,
            P,
            "POST",
            &format!("/pacientes/{n}/planos-alimentares"),
            Some(json!({ "nome": "Base do box" })),
        )
        .await;
    let plano = format!("/planos-alimentares/{}", p["id"].as_str().unwrap());
    let corpo = json!({ "versao": 1, "nome": "Base do box", "meta": { "kcal": 380, "proteina": 20, "carbo": null, "gordura": null },
        "refeicoes": comida(&b).await, "orientacoes": "Beba água." });
    b.pede(0, P, "PUT", &plano, Some(corpo)).await;
    let m = b.pede(0, P, "POST", &format!("{plano}/modelo"), Some(json!({}))).await.1["id"].clone();
    let g = grupo(&b).await;
    b.pede(0, P, "POST", &format!("/grupos/{g}/pessoas"), Some(json!({ "ids": [n, rute] }))).await;
    let rota = format!("/grupos/{g}/planos");
    let (um, dois) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let lote = json!({ "modelo_id": m, "pessoas": [
        { "paciente_id": n, "plano_id": um, "kcal": null }, { "paciente_id": rute, "plano_id": dois, "kcal": 950 }] });

    let mut ouve = sqlx::postgres::PgListener::connect_with(&b.dono).await.unwrap();
    ouve.listen("silvea").await.unwrap();
    let (feito, previa) = b.vai_e_volta(P, "POST", &rota, lote.clone()).await;
    // Os outros aparelhos ficam sabendo, um aviso por plano e sem nome de ninguém.
    for plano in [um, dois] {
        let n = tokio::time::timeout(std::time::Duration::from_secs(10), ouve.recv()).await.unwrap().unwrap();
        let v: Value = serde_json::from_str(n.payload()).unwrap();
        assert_eq!((&v["tipo"], &v["id"]), (&json!("plano_alimentar"), &json!(plano)), "{v}");
        assert_eq!(v["clinica"], json!(b.casas[0].id));
    }
    assert_eq!(previa["volta"].as_array().unwrap().len(), 2, "{previa}");
    assert_eq!((&feito["pessoas"][0]["kcal"], &feito["pessoas"][0]["avisos"]), (&json!(380), &json!([])));
    assert_eq!(feito["pessoas"][1]["avisos"][0]["alergia"], "Leite");
    let (st, _) = b.pede(0, P, "POST", &rota, Some(lote.clone())).await;
    assert_eq!(st, S::CREATED);
    // O toque repetido não faz dois, nem vira outro passo.
    let passo = b.passo(0).await;
    assert_eq!(b.pede(0, P, "POST", &rota, Some(lote.clone())).await.0, S::CREATED);
    assert_eq!(b.passo(0).await, passo);

    let da_rute = b.pede(0, P, "GET", &format!("/planos-alimentares/{dois}"), None).await.1;
    assert_eq!((&da_rute["situacao"], &da_rute["nome"]), (&json!("rascunho"), &json!("Base do box")));
    // 950 é 2,5 vezes o modelo: o arroz e a medida crescem juntos, a pitada de sal não.
    let almoco = &da_rute["refeicoes"][0]["itens"];
    assert_eq!((&almoco[0]["gramas"], &almoco[0]["quantidade"]), (&json!(500.0), &json!(20.0)));
    assert_eq!(almoco[1]["gramas"], 0.5);
    assert_eq!((&da_rute["meta"]["kcal"], &da_rute["meta"]["proteina"]), (&json!(950.0), &json!(50.0)));

    let com = |pessoas: Value| json!({ "modelo_id": m, "pessoas": pessoas });
    let muitas: Vec<Value> = (10..71u128)
        .map(|i| json!({ "paciente_id": Uuid::from_u128(i), "plano_id": Uuid::from_u128(i), "kcal": null }))
        .collect();
    for (v, certo) in [
        (com(json!([])), e422("sem_pessoas")),
        (com(json!(muitas)), e422("pessoas_demais")),
        (
            com(
                json!([{ "paciente_id": n, "plano_id": um, "kcal": null }, { "paciente_id": n, "plano_id": dois, "kcal": null }]),
            ),
            e422("pessoa_repetida"),
        ),
        (
            com(json!([{ "paciente_id": n, "plano_id": Uuid::from_u128(5), "kcal": 100 }])),
            e422("kcal_invalida"),
        ),
        (
            com(json!([{ "paciente_id": fora, "plano_id": Uuid::from_u128(5), "kcal": null }])),
            e422("fora_do_grupo"),
        ),
        (com(json!([{ "paciente_id": n, "plano_id": dois, "kcal": null }])), e409("plano_repetido")),
        (
            json!({ "modelo_id": um, "pessoas": [{ "paciente_id": n, "plano_id": Uuid::from_u128(5), "kcal": null }] }),
            e409("nao_e_modelo"),
        ),
    ] {
        assert_eq!(erro(&b, P, "POST", &rota, v).await, certo);
    }
    for c in [R, F] {
        assert_eq!(b.pede(0, c, "POST", &rota, Some(lote.clone())).await.0, S::FORBIDDEN);
    }
    // Um já valeu: o lote não volta, e diz por quê.
    let v = b.pede(0, P, "GET", &format!("/planos-alimentares/{um}"), None).await.1["versao"].clone();
    assert_eq!(
        b.pede(0, P, "POST", &format!("/planos-alimentares/{um}/valer"), Some(json!({ "versao": v })))
            .await
            .0,
        S::OK
    );
    let previa = b.pede(0, P, "GET", &format!("/passos/{passo}/desfazer"), None).await.1;
    assert_eq!(previa["pode"], false, "{previa}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn empresa_da_clinica(dono: PgPool) {
    let b = banca(dono).await;
    let nova = json!({ "nome": "Cantina de Mentira", "tipo": "restaurante", "cnpj": "11.222.333/0001-81", "horas_mes": 8.5, "responsavel_tecnica": true });
    b.vai_e_volta(P, "POST", "/empresas", nova.clone()).await;
    let (st, e) = b.pede(0, P, "POST", "/empresas", Some(nova.clone())).await;
    assert_eq!(st, S::CREATED, "{e}");
    assert_eq!(
        (&e["cnpj"], &e["horas_mes"], &e["abertas"]),
        (&json!("11222333000181"), &json!(8.5), &json!(0))
    );
    let r = format!("/empresas/{}", e["id"].as_str().unwrap());
    let (m, _) =
        b.vai_e_volta(P, "PATCH", &r, json!({ "versao": 1, "tipo": "escola", "horas_mes": null })).await;
    assert_eq!(
        (&m["tipo"], &m["horas_mes"], &m["cnpj"]),
        (&json!("escola"), &Value::Null, &json!("11222333000181"))
    );
    for (v, certo) in [
        (json!({ "nome": "Outra", "tipo": "outro", "cnpj": "11222333000181" }), e409("cnpj_repetido")),
        (json!({ "nome": "Outra", "tipo": "outro", "cnpj": "11222333000182" }), e422("cnpj_invalido")),
        (json!({ "nome": "Outra", "tipo": "bar" }), e422("tipo_desconhecido")),
        (json!({ "nome": "Outra", "tipo": "outro", "email": "sem arroba" }), e422("email_invalido")),
        (json!({ "nome": "Outra", "tipo": "outro", "horas_mes": 0 }), e422("horas_invalidas")),
        (json!({ "nome": " ", "tipo": "outro" }), e422("texto_invalido")),
    ] {
        assert_eq!(erro(&b, P, "POST", "/empresas", v).await, certo);
    }
    assert_eq!(erro(&b, P, "PATCH", &r, json!({ "versao": 0 })).await, e409("versao_antiga"));
    // O mesmo CNPJ na clínica do lado é problema dela.
    assert_eq!(b.pede(1, P, "GET", "/empresas", None).await.1["itens"], json!([]));
    assert_eq!(b.pede(1, P, "GET", &r, None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "PATCH", &r, Some(json!({ "versao": 1 }))).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "GET", &format!("{r}/visitas"), None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "POST", &format!("{r}/visitas"), Some(json!({}))).await.0, S::NOT_FOUND);
    let p = json!({ "texto": "Trocar a tela", "quem": "Rosa", "ate": "2999-01-01" });
    assert_eq!(b.pede(1, P, "POST", &format!("{r}/pendencias"), Some(p)).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "POST", "/empresas", Some(nova)).await.0, S::CREATED);
    for rota in ["/empresas", "/empresas/roteiros", "/empresas/pendencias"] {
        assert_eq!(b.pede(0, F, "GET", rota, None).await.0, S::FORBIDDEN, "{rota}");
        assert_eq!(b.pede(0, R, "GET", rota, None).await.0, S::OK, "{rota}");
    }
    // Sem o módulo, nada.
    sqlx::raw_sql("update modulos_clinica set estado = 'desligado' where modulo = 'empresas'")
        .execute(&b.dono)
        .await
        .unwrap();
    b.app.esquece_modulos(b.casas[0].id).await;
    assert_ne!(b.pede(0, P, "GET", "/empresas", None).await.0, S::OK);
}

async fn visita(b: &Banca, empresa: &str) -> String {
    let (st, v) = b.pede(0, P, "POST", &format!("{empresa}/visitas"), Some(json!({}))).await;
    assert_eq!(st, S::CREATED, "{v}");
    format!("/visitas-tecnicas/{}", v["id"].as_str().unwrap())
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn visita_fecha_e_deixa_pendencia(dono: PgPool) {
    let b = banca(dono).await;
    let e = b
        .pede(0, P, "POST", "/empresas", Some(json!({ "nome": "Cantina de Mentira", "tipo": "restaurante" })))
        .await
        .1;
    let e = format!("/empresas/{}", e["id"].as_str().unwrap());
    let (v, _) = b.vai_e_volta(P, "POST", &format!("{e}/visitas"), json!({})).await;
    assert_eq!(
        (&v["roteiro"]["id"], &v["conta"]["conforme_pct"]),
        (&json!("servico_de_alimentacao"), &Value::Null)
    );
    assert_eq!(
        erro(&b, P, "POST", &format!("{e}/visitas"), json!({ "roteiro": "xis" })).await,
        e422("roteiro_desconhecido")
    );
    assert_eq!(
        erro(&b, P, "POST", &format!("{e}/visitas"), json!({ "dia": "2999-01-01" })).await,
        e422("data_futura")
    );

    let r = visita(&b, &e).await;
    let fecha = format!("{r}/fechar");
    assert_eq!(erro(&b, P, "POST", &fecha, json!({ "versao": 1, "pin": PIN })).await, e409("vazia"));
    let hoje = b.pede(0, P, "GET", &r, None).await.1["dia"].clone();
    let com = |versao: i32, respostas: Value| json!({ "versao": versao, "dia": hoje, "respostas": respostas, "texto": "Cozinha em reforma." });
    let sem_prazo = json!([
        { "item_id": "alim_pia", "vale": "nao", "nota": "Sem sabonete", "quem": null, "ate": null },
        { "item_id": "alim_luz", "vale": "sim", "nota": null, "quem": null, "ate": null },
        { "item_id": "alim_oleo", "vale": "nao_se_aplica", "nota": null, "quem": null, "ate": null }]);
    let (st, v) = b.pede(0, P, "PUT", &r, Some(com(1, sem_prazo.clone()))).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(
        (&v["conta"]["conforme_pct"], &v["conta"]["sim"], &v["versao"]),
        (&json!(50), &json!(1), &json!(2))
    );
    assert_eq!(v["respostas"][0]["item_id"], "alim_luz", "na ordem do roteiro");
    assert_eq!(erro(&b, P, "PUT", &r, com(1, sem_prazo.clone())).await, e409("versao_antiga"));
    assert_eq!(
        erro(&b, P, "PUT", &r, com(2, json!([{ "item_id": "ind_piso", "vale": "sim" }]))).await,
        e422("item_desconhecido")
    );
    assert_eq!(erro(&b, P, "POST", &fecha, json!({ "versao": 2, "pin": PIN })).await, e422("falta_prazo"));
    let mut certo = sem_prazo;
    certo[0]["quem"] = json!("Rosa");
    certo[0]["ate"] = json!("2000-01-01");
    b.pede(0, P, "PUT", &r, Some(com(2, certo.clone()))).await;
    assert_eq!(erro(&b, P, "POST", &fecha, json!({ "versao": 3, "pin": PIN })).await, e422("prazo_antes"));
    certo[0]["ate"] = json!("2999-01-01");
    b.pede(0, P, "PUT", &r, Some(com(3, certo.clone()))).await;
    // Quem não tem conselho escreve, mas não fecha.
    assert_eq!(erro(&b, R, "POST", &fecha, json!({ "versao": 4, "pin": PIN })).await, e409("sem_conselho"));
    let (st, rascunho) = b.papel(0, P, &format!("{r}/papel")).await;
    assert_eq!(st, S::OK);
    // A marca atravessada sai em pedaços na leitura. O que importa: ninguém recebe nem assina um rascunho.
    assert!(rascunho.contains("Sem sabonete") && !rascunho.contains("Recebi pela empresa"), "{rascunho}");
    // Sem o PIN certo não fecha, e quem é de fora nem chega nele.
    assert_eq!(erro(&b, P, "POST", &fecha, json!({ "versao": 4 })).await.0, S::UNPROCESSABLE_ENTITY);
    assert_eq!(erro(&b, P, "POST", &fecha, json!({ "versao": 4, "pin": "0000" })).await, e422("pin_errado"));
    assert_eq!(erro(&b, F, "POST", &fecha, json!({ "versao": 4, "pin": PIN })).await.0, S::FORBIDDEN);
    let u = &b.pede(0, P, "GET", "/empresas", None).await.1["itens"][0]["ultima_visita"];
    assert_eq!((&u["situacao"], &u["sem_resposta"]), (&json!("rascunho"), &v["conta"]["sem_resposta"]));
    let (st, v) = b.pede(0, P, "POST", &fecha, Some(json!({ "versao": 4, "pin": PIN }))).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!((&v["situacao"], &v["por"]["conselho"]), (&json!("fechada"), &json!("CRN 12345 SP")));
    let p = &v["pendencias"][0];
    assert_eq!(
        (&p["texto"], &p["quem"], &p["onde"], &p["vencida"]),
        (&json!("Sem sabonete"), &json!("Rosa"), &json!("4.1.14"), &json!(false))
    );

    // Fechada não muda, não some e não volta, nem pelo banco.
    let passo = b.passo(0).await;
    let previa = b.pede(0, P, "GET", &format!("/passos/{passo}/desfazer"), None).await.1;
    assert_eq!(
        (&previa["pode"], &previa["no_lugar"]["acao"]),
        (&json!(false), &json!("nova_visita_tecnica"))
    );
    assert_eq!(erro(&b, P, "PUT", &r, com(5, json!([]))).await, e409("ja_fechada"));
    assert_eq!(erro(&b, P, "DELETE", &r, json!({ "versao": 5 })).await, e409("ja_fechada"));
    assert!(
        sqlx::raw_sql("update visitas_tecnicas set texto = 'x' where situacao = 'fechada'")
            .execute(&b.dono)
            .await
            .is_err()
    );

    // A segunda compara com a primeira, e o item que continua errado não vira duas pendências.
    let r2 = visita(&b, &e).await;
    let agora = json!([
        { "item_id": "alim_pia", "vale": "nao", "nota": "Ainda sem sabonete", "quem": "Rosa", "ate": "2999-02-01" },
        { "item_id": "alim_luz", "vale": "nao", "nota": null, "quem": "Bento", "ate": "2999-02-01" }]);
    let (_, v) = b.pede(0, P, "PUT", &r2, Some(com(1, agora))).await;
    assert_eq!(
        (&v["anterior"]["conforme_pct"], &v["anterior"]["pioraram"]),
        (&json!(50), &json!(["alim_luz"]))
    );
    b.pede(0, P, "POST", &format!("{r2}/fechar"), Some(json!({ "versao": 2, "pin": PIN }))).await;
    let l = b.pede(0, P, "GET", "/empresas/pendencias", None).await.1;
    let l = l["itens"].as_array().unwrap();
    assert_eq!(l.len(), 2);
    assert!(l.iter().any(|p| p["texto"] == "Ainda sem sabonete" && p["versao"] == 2));

    let (st, folha) = b.papel(0, P, &format!("{r2}/papel")).await;
    assert_eq!(st, S::OK);
    for t in [
        "Visita técnica",
        "Cantina de Mentira",
        "O que falta",
        "acertar, 2 itens",
        "Rosa",
        "01/02/2999",
        "Deixou de estar certo",
        "RDC 216/2004",
        "Recebi pela empresa",
        "CRN 12345",
    ] {
        assert!(folha.contains(t), "falta {t}: {folha}");
    }
    b.papel_do_vizinho(&format!("{r2}/papel")).await;
    let visitas = b.pede(0, P, "GET", &format!("{e}/visitas"), None).await.1;
    assert_eq!(visitas["itens"].as_array().unwrap().len(), 2);
    let mut faltou: Vec<_> =
        visitas["itens"].as_array().unwrap().iter().map(|v| v["sem_resposta"].as_i64()).collect();
    faltou.sort_unstable();
    assert_eq!(faltou, [Some(44), Some(45)], "47 itens, com três e dois vistos");
    let e = b.pede(0, P, "GET", &e, None).await.1;
    assert_eq!((&e["ultima_visita"]["conforme_pct"], &e["abertas"]), (&json!(0), &json!(2)));
    assert_eq!(b.pede(1, P, "GET", &r, None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "PUT", &r, Some(com(5, json!([])))).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "POST", &fecha, Some(json!({ "versao": 5, "pin": PIN }))).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "DELETE", &r, Some(json!({ "versao": 5 }))).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, F, "GET", &r, None).await.0, S::FORBIDDEN);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pin_errado_cinco_vezes_prende(dono: PgPool) {
    let b = banca(dono).await;
    let e = b
        .pede(0, P, "POST", "/empresas", Some(json!({ "nome": "Cantina de Mentira", "tipo": "outro" })))
        .await
        .1;
    let r = visita(&b, &format!("/empresas/{}", e["id"].as_str().unwrap())).await;
    let fecha = format!("{r}/fechar");
    for _ in 0..5 {
        assert_eq!(
            erro(&b, P, "POST", &fecha, json!({ "versao": 1, "pin": "0000" })).await,
            e422("pin_errado")
        );
    }
    let preso = (S::TOO_MANY_REQUESTS, "muitas_tentativas".to_owned());
    assert_eq!(erro(&b, P, "POST", &fecha, json!({ "versao": 1, "pin": PIN })).await, preso);
    assert_eq!(b.pede(0, P, "GET", &r, None).await.1["situacao"], "rascunho");
    sqlx::raw_sql("update usuarios set pin_hash = null, pin_erros = 0, pin_preso_ate = null")
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(erro(&b, P, "POST", &fecha, json!({ "versao": 1, "pin": PIN })).await, e422("sem_pin"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn rascunho_da_visita_apaga_e_volta(dono: PgPool) {
    let b = banca(dono).await;
    let e = b
        .pede(0, G, "POST", "/empresas", Some(json!({ "nome": "Fábrica de Mentira", "tipo": "industria" })))
        .await
        .1;
    let e = format!("/empresas/{}", e["id"].as_str().unwrap());
    let r = visita(&b, &e).await;
    let v = b.pede(0, P, "GET", &r, None).await.1;
    assert_eq!(v["roteiro"]["norma"]["nome"], "RDC 275/2002");
    b.vai_e_volta(P, "DELETE", &r, json!({ "versao": 1 })).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pendencias_de_todas_as_empresas(dono: PgPool) {
    let b = banca(dono).await;
    let mut empresas = vec![];
    for n in ["Cantina de Mentira", "Padaria de Mentira"] {
        let e = b.pede(0, P, "POST", "/empresas", Some(json!({ "nome": n, "tipo": "restaurante" }))).await.1;
        empresas.push(e["id"].as_str().unwrap().to_owned());
    }
    let rota = format!("/empresas/{}/pendencias", empresas[0]);
    let nova = json!({ "texto": "Trocar a tela da janela", "quem": "Rosa", "ate": "2999-01-01" });
    b.vai_e_volta(P, "POST", &rota, nova.clone()).await;
    let p = b.pede(0, P, "POST", &rota, Some(nova.clone())).await.1;
    let r = format!("/empresas/pendencias/{}", p["id"].as_str().unwrap());
    let mut passado = nova.clone();
    passado["ate"] = json!("2000-01-01");
    assert_eq!(erro(&b, P, "POST", &rota, passado).await, e422("prazo_antes"));
    b.vai_e_volta(P, "PATCH", &r, json!({ "versao": 1, "ate": "2999-03-01" })).await;
    let v = b.pede(0, P, "GET", "/empresas/pendencias", None).await.1["itens"][0]["versao"].clone();
    let (m, _) = b.vai_e_volta(P, "PATCH", &r, json!({ "versao": v, "situacao": "resolvida" })).await;
    assert!(m["resolvida_em"].is_string());
    assert_eq!(
        erro(&b, P, "PATCH", &r, json!({ "versao": 0, "quem": "Bento" })).await,
        e409("versao_antiga")
    );
    assert_eq!(erro(&b, P, "PATCH", &r, json!({ "versao": v, "situacao": "pronta" })).await.0, S::CONFLICT);
    assert_eq!(b.pede(1, P, "PATCH", &r, Some(json!({ "versao": v }))).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "GET", "/empresas/pendencias", None).await.1["itens"], json!([]));
    assert_eq!(b.pede(0, F, "PATCH", &r, Some(json!({ "versao": v }))).await.0, S::FORBIDDEN);

    // Vencida primeiro, trinta por vez, sem pular nem repetir.
    sqlx::query(
        "insert into empresa_pendencias (clinica_id, id, empresa_id, texto, quem, ate, criada_por) \
         select $1, gen_random_uuid(), $2, 'Acertar ' || g, 'Bento', current_date + (g % 7) - 3, $3 from generate_series(1, 64) g",
    )
    .bind(b.casas[0].id)
    .bind(empresas[1].parse::<Uuid>().unwrap())
    .bind(b.casas[0].pessoas[&P].id)
    .execute(&b.dono)
    .await
    .unwrap();
    let (mut todas, mut cursor) = (vec![], String::new());
    loop {
        let v = b.pede(0, P, "GET", &format!("/empresas/pendencias?situacao=aberta{cursor}"), None).await.1;
        todas.extend(v["itens"].as_array().unwrap().clone());
        let Some(c) = v["cursor"].as_str() else { break };
        cursor = format!("&cursor={c}");
    }
    assert_eq!(todas.len(), 65);
    assert!(todas.is_sorted_by_key(|p| p["ate"].as_str().unwrap().to_owned()));
    assert_eq!((&todas[0]["vencida"], &todas[64]["vencida"]), (&json!(true), &json!(false)));
    let so = format!("/empresas/pendencias?empresa_id={}", empresas[0]);
    assert_eq!(b.pede(0, P, "GET", &so, None).await.1["itens"].as_array().unwrap().len(), 1);

    // Encerrada, nada de novo começa nela.
    b.pede(
        0,
        P,
        "PATCH",
        &format!("/empresas/{}", empresas[0]),
        Some(json!({ "versao": 1, "situacao": "encerrada" })),
    )
    .await;
    assert_eq!(erro(&b, P, "POST", &rota, nova).await, e409("empresa_encerrada"));
}
