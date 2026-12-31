//! Rotas de nutrição, com alimentos de mentira: os números daqui são redondos para a conta caber na cabeça.

#![allow(clippy::unwrap_used)]

use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::permissao::Cargo::{self, Financeiro as F, Gerencia as G, Profissional as P, Recepcao as R};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn banca(dono: PgPool) -> Banca {
    let b = Banca::com_motor(dono, nutricao::rotas(), nutricao::area()).await;
    b.atende(&["nutricao"]).await;
    sqlx::raw_sql(
        "insert into modulos_clinica (clinica_id, modulo, estado) select id, 'nutricao', 'ligado' from clinicas; \
         update profissionais set conselho = 'CRN 12345 SP'; \
         insert into alimentos (id, nome, busca, grupo, fonte, por_100g) values \
           (md5('arroz')::uuid, 'Arroz, exemplo, cozido', sem_acento('Arroz, exemplo, cozido'), 'Cereais', 'Fonte de mentira', '{\"kcal\":130,\"proteina\":2.5,\"carbo\":28,\"gordura\":0.2,\"fibra\":1.6,\"sodio\":1}'), \
           (md5('pao')::uuid, 'Pão, exemplo', sem_acento('Pão, exemplo'), 'Cereais', 'Fonte de mentira', '{\"kcal\":300,\"proteina\":8,\"carbo\":60,\"gordura\":3}'), \
           (md5('bolo')::uuid, 'Bolo, exemplo', sem_acento('Bolo, exemplo'), 'Cereais', 'Fonte de mentira', '{\"kcal\":400,\"proteina\":6,\"carbo\":55,\"gordura\":18}'), \
           (md5('leite')::uuid, 'Leite, exemplo', sem_acento('Leite, exemplo'), 'Leites', 'Fonte de mentira', '{\"kcal\":60,\"proteina\":3,\"carbo\":5,\"gordura\":3}'), \
           (md5('sal')::uuid, 'Sal, exemplo', sem_acento('Sal, exemplo'), 'Temperos', 'Fonte de mentira', '{\"sodio\":39000}')",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    b
}

/// O id que o banco deu a cada alimento de mentira.
async fn id(b: &Banca, n: &str) -> Uuid {
    sqlx::query_scalar("select md5($1)::uuid").bind(n).fetch_one(&b.dono).await.unwrap()
}

async fn erro(b: &Banca, c: Cargo, m: &str, r: &str, v: Option<Value>) -> (S, String) {
    let (st, v) = b.pede(0, c, m, r, v).await;
    (st, v["erro"]["codigo"].as_str().unwrap_or_default().to_owned())
}

fn nomes(v: &Value) -> Vec<&str> {
    v["itens"].as_array().unwrap().iter().map(|i| i["nome"].as_str().unwrap()).collect()
}

/// Um rascunho com um almoço: 200 g de arroz, com pão no lugar, e uma pitada de sal.
async fn rascunho(b: &Banca) -> (String, Value) {
    let n = b.casas[0].paciente;
    let (st, p) = b
        .pede(
            0,
            P,
            "POST",
            &format!("/pacientes/{n}/planos-alimentares"),
            Some(json!({ "nome": "Plano da Nair" })),
        )
        .await;
    assert_eq!(st, S::CREATED, "{p}");
    let r = format!("/planos-alimentares/{}", p["id"].as_str().unwrap());
    let corpo = json!({
        "versao": 1, "nome": "Plano da Nair", "meta": { "kcal": 1800, "proteina": null, "carbo": null, "gordura": null },
        "orientacoes": "Nair, beba água.",
        "refeicoes": [
            { "nome": "Almoço", "hora": "12:30", "nota": null, "itens": [
                { "alimento_id": id(b, "arroz").await, "nome": "nome trocado", "gramas": 200, "medida": "colher de sopa", "quantidade": 8,
                  "trocas": [{ "alimento_id": id(b, "pao").await, "gramas": 87, "medida": null, "quantidade": null }] },
                { "alimento_id": id(b, "sal").await, "gramas": 1, "medida": null, "quantidade": null }] },
            { "nome": "Ceia", "hora": null, "nota": "Se der fome", "itens": [
                { "alimento_id": id(b, "leite").await, "gramas": 200, "medida": "copo", "quantidade": 1 }] }],
    });
    let (st, p) = b.pede(0, P, "PUT", &r, Some(corpo)).await;
    assert_eq!(st, S::OK, "{p}");
    (r, p)
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn acha_alimento_por_qualquer_palavra(dono: PgPool) {
    let b = banca(dono).await;
    let acha = async |q: &str| b.pede(0, P, "GET", &format!("/alimentos?{q}"), None).await.1;
    let v = acha("busca=EXEMPLO%20coz").await;
    assert_eq!(nomes(&v), ["Arroz, exemplo, cozido"]);
    assert_eq!(v["itens"][0]["fonte"], "Fonte de mentira");
    assert_eq!(v["itens"][0]["proprio"], false);
    assert_eq!(nomes(&acha("busca=pao").await), ["Pão, exemplo"]);
    assert_eq!(
        nomes(&acha("grupo=Cereais").await),
        ["Arroz, exemplo, cozido", "Bolo, exemplo", "Pão, exemplo"]
    );
    assert_eq!(nomes(&acha("grupo=Leites&busca=exemplo").await), ["Leite, exemplo"]);
    assert_eq!(acha("").await["itens"], json!([]), "ninguém usou nada ainda");
    assert_eq!(acha("").await["grupos"], json!(["Cereais", "Leites", "Temperos"]));
    // Ausente é ausente, nunca zero.
    assert!(acha("busca=sal").await["itens"][0]["por_100g"].get("kcal").is_none());

    // O nome mais simples vem antes, e quem só tem a palavra no meio vem por último.
    sqlx::query("insert into alimentos (id, nome, busca, grupo, fonte, por_100g) select gen_random_uuid(), n, sem_acento(n), 'Frutas', 'Fonte de mentira', '{\"kcal\":1}' \
                 from unnest(array['Mamão verde, doce em calda', 'Mamão, doce em calda', 'Mamão, Papaia, cru', 'Creme de mamão', 'Mamãozinho']) n")
        .execute(&b.dono).await.unwrap();
    let pela_simples = [
        "Mamãozinho",
        "Mamão, Papaia, cru",
        "Mamão, doce em calda",
        "Mamão verde, doce em calda",
        "Creme de mamão",
    ];
    assert_eq!(nomes(&acha("busca=mama").await), pela_simples);
    assert_eq!(nomes(&acha("busca=mam%C3%A3o").await)[..2], ["Mamão, Papaia, cru", "Mamão, doce em calda"]);

    // Trinta por vez, sem pular nem repetir.
    sqlx::query("insert into alimentos (id, nome, busca, grupo, fonte, por_100g) select gen_random_uuid(), n, sem_acento(n), 'Muitos', 'Fonte de mentira', '{\"kcal\":1}' from (select 'Fruta ' || lpad(g::text, 2, '0') n from generate_series(1, 65) g) x")
        .execute(&b.dono).await.unwrap();
    let (mut todos, mut cursor) = (vec![], String::new());
    for pagina in 0.. {
        let v = acha(&format!("busca=fruta{cursor}")).await;
        todos.extend(nomes(&v).into_iter().map(str::to_owned));
        let Some(c) = v["cursor"].as_str() else {
            assert_eq!(pagina, 2);
            break;
        };
        cursor = format!("&cursor={c}");
    }
    assert_eq!(todos, (1..=65).map(|i| format!("Fruta {i:02}")).collect::<Vec<_>>());

    for c in [R, F] {
        assert_eq!(b.pede(0, c, "GET", "/alimentos", None).await.0, S::FORBIDDEN);
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alimento_da_clinica(dono: PgPool) {
    let b = banca(dono).await;
    let novo = json!({ "nome": "Tapioca da casa", "grupo": "Cereais", "por_100g": { "kcal": 240, "carbo": 60 }, "medidas": [{ "nome": "unidade", "gramas": 80 }] });
    // `vai_e_volta` deixa o banco como estava: o que o teste usa depois é feito de novo.
    b.vai_e_volta(P, "POST", "/alimentos", novo.clone()).await;
    let a = b.pede(0, P, "POST", "/alimentos", Some(novo.clone())).await.1;
    assert_eq!(
        (a["proprio"].as_bool(), a["versao"].as_i64(), &a["fonte"]),
        (Some(true), Some(1), &json!("Da clínica"))
    );
    let r = format!("/alimentos/{}", a["id"].as_str().unwrap());
    let (m, _) = b.vai_e_volta(P, "PATCH", &r, json!({ "versao": b.pede(0, P, "GET", "/alimentos?busca=tapioca", None).await.1["itens"][0]["versao"], "nome": "Tapioca doce" })).await;
    assert_eq!((&m["nome"], &m["por_100g"]["kcal"]), (&json!("Tapioca doce"), &json!(240.0)));
    assert_eq!(
        erro(&b, P, "PATCH", &r, Some(json!({ "versao": 0, "nome": "Outra" }))).await,
        (S::CONFLICT, "versao_antiga".into())
    );
    for (v, codigo) in [
        (json!({ "nome": "X1", "por_100g": {} }), "sem_nutriente"),
        (json!({ "nome": "X1", "por_100g": { "proteina": 101 } }), "fora_da_faixa"),
        (json!({ "nome": "X1", "por_100g": { "kcal": -1 } }), "fora_da_faixa"),
        (json!({ "nome": " ", "por_100g": { "kcal": 1 } }), "texto_invalido"),
        (
            json!({ "nome": "X1", "por_100g": { "kcal": 1 }, "medidas": [{ "nome": "copo", "gramas": 0 }] }),
            "gramas_invalidas",
        ),
    ] {
        assert_eq!(
            erro(&b, P, "POST", "/alimentos", Some(v)).await,
            (S::UNPROCESSABLE_ENTITY, codigo.into())
        );
    }
    // O do catálogo é de todos.
    let arroz = format!("/alimentos/{}", id(&b, "arroz").await);
    assert_eq!(
        erro(&b, P, "PATCH", &arroz, Some(json!({ "versao": 1, "nome": "Meu" }))).await.1,
        "do_catalogo"
    );
    assert_eq!(erro(&b, P, "DELETE", &arroz, None).await.1, "do_catalogo");

    // A outra clínica não acha, não troca, não muda e não tira.
    assert_eq!(b.pede(1, P, "GET", "/alimentos?busca=tapioca", None).await.1["itens"], json!([]));
    assert_eq!(b.pede(1, P, "GET", &format!("{r}/trocas"), None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "PATCH", &r, Some(json!({ "versao": 1, "nome": "Meu" }))).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "DELETE", &r, None).await.0, S::NOT_FOUND);
    for c in [R, F, G] {
        assert_eq!(b.pede(0, c, "POST", "/alimentos", Some(novo.clone())).await.0, S::FORBIDDEN, "{c:?}");
    }
    b.vai_e_volta(P, "DELETE", &r, Value::Null).await;
    assert_eq!(b.pede(0, P, "DELETE", &r, None).await.0, S::NO_CONTENT);
    assert_eq!(b.pede(0, P, "GET", "/alimentos?busca=tapioca", None).await.1["itens"], json!([]));
    assert_eq!(b.pede(0, P, "DELETE", &r, None).await.0, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn trocas_da_mesma_energia(dono: PgPool) {
    let b = banca(dono).await;
    let r = format!("/alimentos/{}/trocas?gramas=150", id(&b, "arroz").await);
    let (st, v) = b.pede(0, P, "GET", &r, None).await;
    assert_eq!(st, S::OK, "{v}");
    // 150 g de arroz são 195 kcal: 65 g de pão ou 49 g de bolo. O leite é de outro grupo.
    let l: Vec<(&str, f64)> = v["itens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["alimento"]["nome"].as_str().unwrap(), t["gramas"].as_f64().unwrap()))
        .collect();
    assert_eq!(l, [("Pão, exemplo", 65.0), ("Bolo, exemplo", 49.0)]);
    assert_eq!(
        v["itens"][0]["diferenca"],
        json!({ "kcal": 0.0, "proteina": 1.5, "carbo": -3.0, "gordura": 1.7 })
    );
    let sal = format!("/alimentos/{}/trocas", id(&b, "sal").await);
    assert_eq!(erro(&b, P, "GET", &sal, None).await, (S::CONFLICT, "sem_energia".into()));
    assert_eq!(erro(&b, P, "GET", &format!("{sal}?gramas=0"), None).await.1, "gramas_invalidas");
    assert_eq!(b.pede(0, R, "GET", &r, None).await.0, S::FORBIDDEN);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn receita_e_alimento(dono: PgPool) {
    let b = banca(dono).await;
    let nova = json!({
        "nome": "Pudim de pão, exemplo", "rende": { "porcoes": 4, "gramas": 400 }, "minutos": 40,
        "preparo": "Misture e asse.", "alergenos": ["Leite", "leite", "Leite"],
        "ingredientes": [
            { "alimento_id": id(&b, "pao").await, "gramas": 100, "medida": "fatia", "quantidade": 4 },
            { "alimento_id": id(&b, "leite").await, "gramas": 500, "medida": null, "quantidade": null }],
    });
    b.vai_e_volta(P, "POST", "/receitas-de-cozinha", nova.clone()).await;
    let v = b.pede(0, P, "POST", "/receitas-de-cozinha", Some(nova.clone())).await.1;
    // 300 + 300 = 600 kcal na receita, 150 por porção e, pronta, 150 em 100 g.
    assert_eq!((&v["por_porcao"]["kcal"], &v["porcao_g"]), (&json!(150.0), &json!(100.0)));
    assert_eq!(v["ingredientes"][0]["nome"], "Pão, exemplo");
    assert_eq!(v["alergenos"], json!(["Leite", "leite"]));
    assert!(v["sem_dado"].as_array().unwrap().contains(&json!("sodio")));
    let r = format!("/receitas-de-cozinha/{}", v["id"].as_str().unwrap());
    let folha = b.pede(0, P, "GET", &r, None).await.1;
    // A folha traz os alimentos, para a tela somar sem perguntar um a um. A lista, não.
    let mut l: Vec<_> = folha["alimentos"].as_array().unwrap().iter().map(|a| a["nome"].clone()).collect();
    l.sort_by_key(ToString::to_string);
    assert_eq!(l, ["Leite, exemplo", "Pão, exemplo"]);
    assert!(folha["alimentos"][0]["por_100g"]["kcal"].is_number(), "{folha}");
    let lista = b.pede(0, P, "GET", "/receitas-de-cozinha", None).await.1;
    assert_eq!(lista["itens"][0]["alimentos"], Value::Null);
    let versao = folha["versao"].clone();

    // Entra na busca e nas trocas como alimento.
    let a = b.pede(0, P, "GET", "/alimentos?busca=pudim", None).await.1["itens"][0].clone();
    assert_eq!(
        (&a["receita"]["minutos"], &a["por_100g"]["kcal"], &a["medidas"][0]),
        (&json!(40), &json!(150.0), &json!({ "nome": "porção", "gramas": 100.0 }))
    );
    let t = b.pede(0, P, "GET", &format!("/alimentos/{}/trocas", v["id"].as_str().unwrap()), None).await;
    assert_eq!((t.0, &t.1["itens"]), (S::OK, &json!([])));

    // Entra no plano, com o alérgeno avisado, e a lista de compras abre os ingredientes.
    let n = b.casas[0].paciente;
    sqlx::query("insert into alergias (clinica_id, id, paciente_id, substancia, gravidade, registrada_por) values ($1, gen_random_uuid(), $2, 'Proteína do leite', 'grave', $3)")
        .bind(b.casas[0].id).bind(n).bind(b.casas[0].pessoas[&P].id).execute(&b.dono).await.unwrap();
    let p = b
        .pede(
            0,
            P,
            "POST",
            &format!("/pacientes/{n}/planos-alimentares"),
            Some(json!({ "nome": "Com pudim" })),
        )
        .await
        .1;
    let rp = format!("/planos-alimentares/{}", p["id"].as_str().unwrap());
    let (st, p) = b.pede(0, P, "PUT", &rp, Some(json!({ "versao": 1, "nome": "Com pudim", "refeicoes": [
        { "nome": "Lanche", "itens": [{ "alimento_id": v["id"], "gramas": 100, "medida": "porção", "quantidade": 1 }] }] }))).await;
    assert_eq!((st, &p["somas"]["total"]["kcal"]), (S::OK, &json!(150.0)), "{p}");
    assert_eq!(
        (&p["avisos"][0]["alergia"], &p["avisos"][0]["por"]),
        (&json!("Proteína do leite"), &json!("Leite"))
    );
    let c = b.pede(0, P, "GET", &format!("{rp}/compras?dias=2"), None).await.1;
    assert_eq!(
        c,
        json!({ "grupos": [
        { "nome": "Cereais", "itens": [{ "nome": "Pão, exemplo", "gramas": 50.0, "medida": "fatia", "quantidade": 2.0 }] },
        { "nome": "Leites", "itens": [{ "nome": "Leite, exemplo", "gramas": 250.0, "medida": null, "quantidade": null }] }] })
    );

    // Receita dentro de receita, sem ingrediente e com alimento de outra casa.
    let mut errada = nova.clone();
    errada["ingredientes"][0]["alimento_id"] = v["id"].clone();
    assert_eq!(
        erro(&b, P, "POST", "/receitas-de-cozinha", Some(errada.clone())).await.1,
        "receita_na_receita"
    );
    errada["ingredientes"] = json!([]);
    assert_eq!(erro(&b, P, "POST", "/receitas-de-cozinha", Some(errada.clone())).await.1, "sem_ingrediente");
    errada["ingredientes"] = json!([{ "alimento_id": Uuid::now_v7(), "gramas": 1 }]);
    assert_eq!(erro(&b, P, "POST", "/receitas-de-cozinha", Some(errada)).await.1, "alimento_desconhecido");

    let mut outra = nova.clone();
    outra["versao"] = versao;
    outra["rende"] = json!({ "porcoes": 2, "gramas": null });
    let (m, _) = b.vai_e_volta(P, "PUT", &r, outra.clone()).await;
    assert_eq!(
        (&m["por_porcao"]["kcal"], &m["porcao_g"], &m["rende"]["gramas"]),
        (&json!(300.0), &json!(300.0), &Value::Null)
    );
    outra["versao"] = json!(0);
    assert_eq!(erro(&b, P, "PUT", &r, Some(outra)).await.1, "versao_antiga");
    assert_eq!(
        nomes(&b.pede(0, P, "GET", "/receitas-de-cozinha?busca=pao", None).await.1),
        ["Pudim de pão, exemplo"]
    );
    assert_eq!(b.pede(0, P, "GET", "/receitas-de-cozinha?busca=xis", None).await.1["itens"], json!([]));

    assert_eq!(b.pede(1, P, "GET", &r, None).await.0, S::NOT_FOUND);
    let mut dela = nova.clone();
    dela["versao"] = json!(1);
    assert_eq!(b.pede(1, P, "PUT", &r, Some(dela)).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "DELETE", &r, None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "GET", "/receitas-de-cozinha", None).await.1["itens"], json!([]));
    assert_eq!(b.pede(0, R, "GET", &r, None).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(0, G, "DELETE", &r, None).await.0, S::FORBIDDEN);
    b.vai_e_volta(P, "DELETE", &r, Value::Null).await;
    assert_eq!(b.pede(0, P, "DELETE", &r, None).await.0, S::NO_CONTENT);
    assert_eq!(b.pede(0, P, "GET", &r, None).await.0, S::NOT_FOUND);
    // Tirada da busca, a receita continua no plano que já a usa.
    assert_eq!(
        b.pede(0, P, "GET", &rp, None).await.1["somas"]["total"]["kcal"],
        json!(150.0),
        "a volta de tudo deixou a receita como nasceu: 600 kcal em 400 g"
    );
    let versao = b.pede(0, P, "GET", &rp, None).await.1["versao"].clone();
    assert_eq!(
        b.pede(0, P, "POST", &format!("{rp}/valer"), Some(json!({ "versao": versao }))).await.0,
        S::OK
    );
    let c: Value = sqlx::query_scalar("select celular from planos_alimentares where situacao = 'valendo'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let rec = &c["receitas"][0];
    assert_eq!(
        (&rec["nome"], &rec["preparo"], &rec["rende"]["porcoes"], &rec["ingredientes"][0]["nome"]),
        (&json!("Pudim de pão, exemplo"), &json!("Misture e asse."), &json!(4.0), &json!("Pão, exemplo"))
    );
    assert_eq!(c["refeicoes"][0]["itens"][0]["alimento_id"], rec["id"]);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_plano_soma_e_a_clinica_aprende(dono: PgPool) {
    let b = banca(dono).await;
    let (r, p) = rascunho(&b).await;
    assert_eq!(p["refeicoes"][0]["itens"][0]["nome"], "Arroz, exemplo, cozido", "o nome é o do alimento");
    assert_eq!(p["somas"]["total"]["kcal"], json!(380.0), "260 do arroz e 120 do leite: a troca não soma");
    assert_eq!(p["somas"]["refeicoes"][p["refeicoes"][1]["id"].as_str().unwrap()]["proteina"], json!(6.0));
    assert!(
        p["somas"]["sem_dado"].as_array().unwrap().contains(&json!("kcal")),
        "o sal não tem caloria anotada"
    );
    assert!(p["por"].is_string());
    // Cada alimento citado vem junto, uma vez, o da troca também, e já com a medida que ela acabou de ensinar.
    let mut citados: Vec<_> =
        p["alimentos"].as_array().unwrap().iter().map(|a| a["nome"].as_str().unwrap()).collect();
    citados.sort_unstable();
    assert_eq!(citados, ["Arroz, exemplo, cozido", "Leite, exemplo", "Pão, exemplo", "Sal, exemplo"]);
    let arroz = |v: &Value| {
        v["alimentos"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["nome"] == "Arroz, exemplo, cozido")
            .unwrap()
            .clone()
    };
    assert_eq!(arroz(&p)["medidas"], json!([{ "nome": "colher de sopa", "gramas": 25.0 }]));
    assert_eq!(arroz(&p)["por_100g"]["kcal"], json!(130.0));
    let v = b.pede(0, P, "GET", &r, None).await.1;
    assert_eq!(
        (&v["alimentos"], &v["avisos"]),
        (&p["alimentos"], &json!([])),
        "guardar e abrir dizem o mesmo"
    );
    // O que ela usou aparece sem buscar, com a medida que ela escreveu.
    let v = b.pede(0, P, "GET", "/alimentos", None).await.1;
    let mut n = nomes(&v);
    n.sort_unstable();
    assert_eq!(n, ["Arroz, exemplo, cozido", "Leite, exemplo", "Pão, exemplo", "Sal, exemplo"]);
    let arroz =
        v["itens"].as_array().unwrap().iter().find(|a| a["nome"] == "Arroz, exemplo, cozido").unwrap();
    assert_eq!(arroz["medidas"], json!([{ "nome": "colher de sopa", "gramas": 25.0 }]));
    assert_eq!(
        b.pede(1, P, "GET", "/alimentos?busca=arroz", None).await.1["itens"][0]["medidas"],
        json!([]),
        "a vizinha não aprende junto"
    );
    assert_eq!(b.pede(1, P, "GET", "/alimentos", None).await.1["itens"], json!([]));

    let base = |v: Value| {
        let mut c = json!({ "versao": 2, "nome": "X da casa", "refeicoes": [] });
        for (k, x) in v.as_object().unwrap() {
            c[k] = x.clone();
        }
        Some(c)
    };
    for (v, codigo) in [
        (json!({ "versao": 1 }), "versao_antiga"),
        (json!({ "refeicoes": [{ "nome": "A", "hora": "7h", "itens": [] }] }), "hora_invalida"),
        (
            json!({ "refeicoes": [{ "nome": "A", "itens": [{ "alimento_id": Uuid::now_v7(), "gramas": 1 }] }] }),
            "alimento_desconhecido",
        ),
        (
            json!({ "refeicoes": [{ "nome": "A", "itens": [{ "alimento_id": id(&b, "pao").await, "gramas": -1 }] }] }),
            "gramas_invalidas",
        ),
        (json!({ "de": "2026-12-21", "ate": "2026-12-20" }), "datas_trocadas"),
        (json!({ "meta": { "kcal": -5 } }), "meta_invalida"),
    ] {
        assert_eq!(erro(&b, P, "PUT", &r, base(v)).await.1, codigo);
    }
    assert_eq!(b.pede(0, P, "GET", &r, None).await.1["versao"], 2);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_vale_nao_muda_mais(dono: PgPool) {
    let b = banca(dono).await;
    let n = b.casas[0].paciente;
    let (r, p) = rascunho(&b).await;
    let versao = json!({ "versao": p["versao"] });
    // Só quem tem registro no conselho, e nunca o vazio.
    sqlx::query("update profissionais set conselho = null").execute(&b.dono).await.unwrap();
    assert_eq!(
        erro(&b, P, "POST", &format!("{r}/valer"), Some(versao.clone())).await,
        (S::CONFLICT, "sem_conselho".into())
    );
    sqlx::query("update profissionais set conselho = 'CRN 12345 SP'").execute(&b.dono).await.unwrap();
    let vazio = b
        .pede(0, P, "POST", &format!("/pacientes/{n}/planos-alimentares"), Some(json!({ "nome": "Nada" })))
        .await
        .1;
    let rv = format!("/planos-alimentares/{}", vazio["id"].as_str().unwrap());
    assert_eq!(erro(&b, P, "POST", &format!("{rv}/valer"), Some(json!({ "versao": 1 }))).await.1, "vazio");
    assert_eq!(
        erro(&b, P, "POST", &format!("{r}/valer"), Some(json!({ "versao": 1 }))).await.1,
        "versao_antiga"
    );

    let (st, v) = b.pede(0, P, "POST", &format!("{r}/valer"), Some(versao.clone())).await;
    assert_eq!((st, &v["situacao"]), (S::OK, &json!("valendo")), "{v}");
    assert!(v["por"].is_string());
    assert!(v["de"].is_string());

    // O catálogo muda, a clínica muda, e o plano continua dizendo o que o paciente recebeu.
    sqlx::query("update alimentos set nome = 'Outro nome', por_100g = '{\"kcal\":999}'")
        .execute(&b.dono)
        .await
        .unwrap();
    let depois = b.pede(0, P, "GET", &r, None).await.1;
    assert_eq!(depois, v);
    assert!(!depois["alimentos"].to_string().contains("999"), "os alimentos do que vale são os do dia");
    let c = b.pede(0, P, "GET", &format!("{r}/compras"), None).await.1;
    assert_eq!(
        c["grupos"][0]["itens"][0],
        json!({ "nome": "Arroz, exemplo, cozido", "gramas": 1400.0, "medida": "colher de sopa", "quantidade": 56.0 })
    );
    let celular: Value =
        sqlx::query_scalar("select celular from planos_alimentares where situacao = 'valendo'")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert_eq!(
        (&celular["compras_dias"], &celular["refeicoes"][0]["itens"][0]["trocas"][0]["nome"]),
        (&json!(7), &json!("Pão, exemplo"))
    );
    assert!(!celular.to_string().contains("kcal"), "o paciente vê comida, não caloria");

    let corpo = json!({ "versao": v["versao"], "nome": "Outro", "refeicoes": [] });
    assert_eq!(erro(&b, P, "PUT", &r, Some(corpo)).await, (S::CONFLICT, "ja_vale".into()));
    assert_eq!(
        erro(&b, P, "POST", &format!("{r}/valer"), Some(json!({ "versao": v["versao"] }))).await.1,
        "ja_vale"
    );
    assert_eq!(erro(&b, P, "DELETE", &r, None).await.1, "ja_vale");
    // Nem por fora das rotas.
    for sql in [
        "update planos_alimentares set orientacoes = 'x' where situacao = 'valendo'",
        "delete from planos_alimentares where situacao = 'valendo'",
        "update planos_alimentares set situacao = 'rascunho', valendo_em = null, alimentos = null, celular = null where situacao = 'valendo'",
    ] {
        assert!(sqlx::raw_sql(sql).execute(&b.dono).await.is_err(), "{sql}");
    }

    // Copia, põe a cópia para valer, e o de antes encerra na mesma hora.
    let (st, copia) = b.pede(0, P, "POST", &format!("{r}/copiar"), Some(json!({}))).await;
    assert_eq!(
        (st, &copia["situacao"], &copia["somas"]["total"]["kcal"]),
        (S::CREATED, &json!("rascunho"), &json!(4006.0)),
        "a cópia usa os números de agora"
    );
    let rc = format!("/planos-alimentares/{}", copia["id"].as_str().unwrap());
    assert_eq!(
        b.pede(0, P, "POST", &format!("{rc}/valer"), Some(json!({ "versao": copia["versao"] }))).await.0,
        S::OK
    );
    assert_eq!(b.pede(0, P, "GET", &r, None).await.1["situacao"], "encerrado");
    let l = b.pede(0, P, "GET", &format!("/pacientes/{n}/planos-alimentares"), None).await.1;
    assert_eq!(
        (&l["itens"][0]["situacao"], &l["itens"][0]["kcal"], l["itens"].as_array().unwrap().len()),
        (&json!("valendo"), &json!(4006), 3)
    );
    assert_eq!(
        erro(
            &b,
            P,
            "POST",
            &format!("{r}/encerrar"),
            Some(json!({ "versao": b.pede(0, P, "GET", &r, None).await.1["versao"] }))
        )
        .await
        .1,
        "nao_vale"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn como_cada_plano_volta(dono: PgPool) {
    let b = banca(dono).await;
    let n = b.casas[0].paciente;
    let (r, p) = rascunho(&b).await;
    let novos = format!("/pacientes/{n}/planos-alimentares");
    b.vai_e_volta(P, "POST", &novos, json!({ "nome": "Mais um", "a_partir_de": p["id"] })).await;
    b.vai_e_volta(P, "POST", &format!("{r}/copiar"), json!({ "nome": "Cópia" })).await;
    b.vai_e_volta(P, "POST", &format!("{r}/modelo"), json!({})).await;
    let m = b.pede(0, P, "POST", &format!("{r}/modelo"), Some(json!({}))).await.1;
    assert_eq!(
        (&m["situacao"], &m["paciente_id"], &m["nome"], &m["orientacoes"]),
        (&json!("modelo"), &Value::Null, &json!("Plano da ___"), &json!("___, beba água."))
    );
    let l = b.pede(0, P, "GET", "/modelos-alimentares", None).await.1;
    assert_eq!(
        l["itens"],
        json!([{ "id": m["id"], "nome": "Plano da ___", "situacao": "modelo", "de": null, "ate": null, "kcal": 380, "por": m["por"], "versao": m["versao"] }])
    );
    assert_eq!(b.pede(1, P, "GET", "/modelos-alimentares", None).await.1["itens"], json!([]));
    for c in [R, F] {
        assert_eq!(b.pede(0, c, "GET", "/modelos-alimentares", None).await.0, S::FORBIDDEN);
    }
    let rm = format!("/planos-alimentares/{}", m["id"].as_str().unwrap());
    assert_eq!(erro(&b, P, "POST", &format!("{rm}/valer"), Some(json!({ "versao": 1 }))).await.1, "e_modelo");
    let d = b.pede(0, P, "POST", &novos, Some(json!({ "nome": "Do modelo", "a_partir_de": m["id"] }))).await;
    assert_eq!((d.0, &d.1["somas"]["total"]["kcal"]), (S::CREATED, &json!(380.0)));
    b.vai_e_volta(P, "DELETE", &rm, Value::Null).await;

    // Valer não volta: copia. Encerrar volta, enquanto não há outro no lugar.
    let v = b.pede(0, P, "POST", &format!("{r}/valer"), Some(json!({ "versao": p["versao"] }))).await.1;
    let (st, x) = b.volta(0, P, b.passo(0).await, "desfazer").await;
    assert_eq!(
        (st, &x["pode"], &x["no_lugar"]["acao"]),
        (S::OK, &json!(false), &json!("copiar_plano_alimentar"))
    );
    b.vai_e_volta(P, "POST", &format!("{r}/encerrar"), json!({ "versao": v["versao"] })).await;
    let v = b.pede(0, P, "GET", &r, None).await.1;
    assert_eq!(v["situacao"], "valendo", "encerrar voltou");
    assert_eq!(
        b.pede(0, P, "POST", &format!("{r}/encerrar"), Some(json!({ "versao": v["versao"] }))).await.0,
        S::OK
    );
    let passo = b.passo(0).await;
    let rd = format!("/planos-alimentares/{}", d.1["id"].as_str().unwrap());
    assert_eq!(
        b.pede(0, P, "POST", &format!("{rd}/valer"), Some(json!({ "versao": d.1["versao"] }))).await.0,
        S::OK
    );
    let (st, x) = b.volta(0, P, passo, "desfazer").await;
    assert_eq!((st, &x["pode"]), (S::OK, &json!(false)), "dois planos não valem ao mesmo tempo: {x}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_plano_e_de_uma_clinica_e_de_quem_pode_ler(dono: PgPool) {
    let b = banca(dono).await;
    let n = b.casas[0].paciente;
    let (r, _) = rascunho(&b).await;
    let novos = format!("/pacientes/{n}/planos-alimentares");
    for (m, rota, v) in [
        ("GET", r.clone(), None),
        ("GET", format!("{r}/compras"), None),
        ("GET", novos.clone(), None),
        ("POST", novos.clone(), Some(json!({ "nome": "Meu plano" }))),
        ("PUT", r.clone(), Some(json!({ "versao": 2, "nome": "Meu plano", "refeicoes": [] }))),
        ("DELETE", r.clone(), None),
        ("POST", format!("{r}/valer"), Some(json!({ "versao": 2 }))),
        ("POST", format!("{r}/encerrar"), Some(json!({ "versao": 2 }))),
        ("POST", format!("{r}/copiar"), Some(json!({}))),
        ("POST", format!("{r}/modelo"), Some(json!({}))),
    ] {
        assert_eq!(b.pede(1, P, m, &rota, v.clone()).await.0, S::NOT_FOUND, "{m} {rota}");
        for c in [R, F] {
            assert_eq!(b.pede(0, c, m, &rota, v.clone()).await.0, S::FORBIDDEN, "{c:?} {m} {rota}");
        }
    }
    let (_, uso) = b.pede(0, P, "GET", "/planos-alimentares", None).await;
    assert!(uso["itens"][0]["criado_em"].is_string(), "{uso}");
    assert_eq!(uso["itens"].as_array().unwrap().len(), 1, "{uso}");
    assert_eq!(uso["itens"][0]["paciente"]["id"], json!(n));
    assert_eq!(
        b.pede(1, P, "GET", "/planos-alimentares", None).await.1,
        json!({ "itens": [] }),
        "a vizinha não vê"
    );
    for c in [R, F] {
        assert_eq!(b.pede(0, c, "GET", "/planos-alimentares", None).await.0, S::FORBIDDEN);
    }
    assert_eq!(b.papel(1, P, &format!("{r}/papel")).await.0, S::NOT_FOUND);
    assert_eq!(b.papel(0, R, &format!("{r}/papel")).await.0, S::FORBIDDEN);
    // Copiar o de outra pessoa da mesma clínica também não: só por modelo.
    let outra = Uuid::now_v7();
    sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Rosa Amaral')")
        .bind(b.casas[0].id)
        .bind(outra)
        .execute(&b.dono)
        .await
        .unwrap();
    let de = r.rsplit('/').next().unwrap();
    assert_eq!(
        b.pede(
            0,
            P,
            "POST",
            &format!("/pacientes/{outra}/planos-alimentares"),
            Some(json!({ "nome": "Da Rosa", "a_partir_de": de }))
        )
        .await
        .0,
        S::NOT_FOUND
    );
    // Quem abriu fica no histórico.
    let leu: i64 =
        sqlx::query_scalar("select count(distinct (usuario_id, alvo_id)) from auditoria where acao = 'leu_prontuario' and alvo_id = $1")
            .bind(n)
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert!(leu >= 1);

    sqlx::query("delete from modulos_clinica").execute(&b.dono).await.unwrap();
    b.app.esquece_modulos(b.casas[0].id).await;
    for (m, rota) in [
        ("GET", "/alimentos"),
        ("GET", "/receitas-de-cozinha"),
        ("GET", "/modelos-alimentares"),
        ("GET", r.as_str()),
    ] {
        assert_eq!(erro(&b, P, m, rota, None).await, (S::FORBIDDEN, "modulo_desligado".into()), "{rota}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_papel_diz_a_comida_e_a_fonte(dono: PgPool) {
    let b = banca(dono).await;
    let (r, p) = rascunho(&b).await;
    let (st, t) = b.papel(0, P, &format!("{r}/papel")).await;
    assert_eq!(st, S::OK, "{t}");
    let plano = t.split_whitespace().collect::<Vec<_>>().join(" ");
    for parte in [
        "Almoço, 12:30",
        "Arroz, exemplo, cozido, 8 colher de sopa (200 g)",
        "No lugar, pode ser: Pão, exemplo, 87 g",
        "Se der fome",
        "beba água",
        "Fonte de mentira",
    ] {
        assert!(plano.contains(parte), "falta {parte}: {plano}");
    }
    assert!(!plano.contains("kcal") && !plano.contains("1800"));
    b.pede(0, P, "POST", &format!("{r}/valer"), Some(json!({ "versao": p["versao"] }))).await;
    let t = b.papel(0, P, &format!("{r}/papel")).await.1;
    assert!(t.contains("CRN 12345 SP"), "{t}");
}
