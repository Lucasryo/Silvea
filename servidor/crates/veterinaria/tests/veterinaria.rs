//! Rotas de veterinária: tutores, animais, dose e internação.

#![allow(clippy::unwrap_used)]

use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::permissao::Cargo::{self, Enfermagem as E, Financeiro as F, Profissional as P, Recepcao as R};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn banca(dono: PgPool) -> Banca {
    let b = Banca::com_motor(dono, veterinaria::rotas(), veterinaria::area()).await;
    b.atende(&["veterinaria"]).await;
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select c.id, m, 'ligado' from clinicas c, unnest('{veterinaria,internacao}'::text[]) m")
        .execute(&b.dono)
        .await
        .unwrap();
    b
}

async fn erro(b: &Banca, c: Cargo, m: &str, r: &str, v: Value) -> (u16, String) {
    let (st, v) = b.pede(0, c, m, r, Some(v)).await;
    (st.as_u16(), v["erro"]["codigo"].as_str().unwrap_or_default().to_owned())
}

/// Telefone, e-mail e CPF que estão na ficha do paciente.
async fn contato(b: &Banca, id: &Value) -> (Option<String>, Option<String>, Option<String>) {
    sqlx::query_as("select telefone, email, cpf from pacientes where id = $1::uuid")
        .bind(id.as_str().unwrap())
        .fetch_one(&b.dono)
        .await
        .unwrap()
}

/// Os pacientes que a busca da agenda acha por este começo de palavra.
async fn acha(b: &Banca, p: &str) -> Vec<String> {
    sqlx::query_scalar("select x.nome from paciente_palavras w join pacientes x on x.id = w.paciente_id where w.palavra like $1 || '%' group by 1 order by 1")
        .bind(p).fetch_all(&b.dono).await.unwrap()
}

async fn animal(b: &Banca, nome: &str, tutor: &Value) -> Value {
    let (st, v) = b
        .pede(0, R, "POST", "/animais", Some(json!({ "nome": nome, "especie": "cao", "tutor_id": tutor })))
        .await;
    assert_eq!(st, S::CREATED, "{v}");
    v
}
async fn tutor(b: &Banca, nome: &str, telefone: &str) -> Value {
    let (st, v) = b.pede(0, R, "POST", "/tutores", Some(json!({ "nome": nome, "telefone": telefone }))).await;
    assert_eq!(st, S::CREATED, "{v}");
    v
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

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_contato_do_tutor_vale_para_todos_os_animais(dono: PgPool) {
    let b = banca(dono).await;
    let novo = json!({ "nome": "  Joana   Prado ", "cpf": "529.982.247-25", "telefone": "(19) 95555-0101", "email": "Joana@Exemplo.com.br", "endereco": "Rua das Flores, 10" });
    b.vai_e_volta(R, "POST", "/tutores", novo.clone()).await;
    let t = b.pede(0, R, "POST", "/tutores", Some(novo.clone())).await.1;
    assert_eq!(
        (&t["nome"], &t["cpf"], &t["email"]),
        (&json!("Joana Prado"), &json!("52998224725"), &json!("joana@exemplo.com.br"))
    );
    assert_eq!(erro(&b, R, "POST", "/tutores", novo).await, (409, "cpf_repetido".into()));

    let corpo = json!({ "nome": "Thor", "especie": "cao", "raca": "Labrador", "sexo": "macho", "castrado": true, "pelagem": "Amarela",
        "microchip": "981 020-000 123 456", "porte": "Grande", "nascimento": "2020-05-01", "nascimento_estimado": true, "tutor_id": t["id"] });
    b.vai_e_volta(R, "POST", "/animais", corpo.clone()).await;
    let a = b.pede(0, R, "POST", "/animais", Some(corpo.clone())).await.1;
    assert_eq!(
        (&a["microchip"], &a["nascimento"], &a["tutor"]["nome"], &a["peso"]),
        (&json!("981020000123456"), &json!("2020-05-01"), &json!("Joana Prado"), &Value::Null)
    );
    assert_eq!(
        contato(&b, &a["paciente_id"]).await,
        (Some("(19) 95555-0101".into()), Some("joana@exemplo.com.br".into()), None),
        "o CPF é só do tutor"
    );
    let mut igual = corpo.clone();
    igual["nome"] = json!("Outro");
    assert_eq!(erro(&b, R, "POST", "/animais", igual).await, (409, "microchip_repetido".into()));
    let mia = animal(&b, "Mia", &t["id"]).await;
    // A busca da agenda acha os dois pela dona, pelo CPF dela e cada um pelo próprio nome.
    for p in ["joan", "52998", "95555"] {
        assert_eq!(acha(&b, p).await, ["Mia", "Thor"], "{p}");
    }
    assert_eq!(acha(&b, "thor").await, ["Thor"]);

    // Mudou no tutor, mudou nos dois, e desfazer volta nos dois.
    let r = format!("/tutores/{}", t["id"].as_str().unwrap());
    let muda = json!({ "versao": 1, "telefone": "(19) 95555-0202", "nome": "Joana Prado Lima" });
    b.vai_e_volta(R, "PATCH", &r, muda.clone()).await;
    // Telefone se confere só quando muda: o antigo, sem DDD, não trava o resto.
    sqlx::query("update tutores set telefone = '5555-0101'").execute(&b.dono).await.unwrap();
    let v: i32 = sqlx::query_scalar("select versao from tutores where id = $1::uuid")
        .bind(t["id"].as_str().unwrap())
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let fone = |f: &str| json!({ "versao": v, "telefone": f });
    let (st, e) = b.pede(0, R, "PATCH", &r, Some(fone("5555-0102"))).await;
    assert_eq!((st.as_u16(), &e["erro"]["codigo"]), (422, &json!("telefone_invalido")), "{e}");
    assert_eq!(b.pede(0, R, "PATCH", &r, Some(fone("5555-0101"))).await.0, S::OK);
    sqlx::query("update tutores set telefone = '(19) 95555-0202'").execute(&b.dono).await.unwrap();
    // O peso vem da última ficha de sinais, que é de outra área.
    sqlx::query("insert into avaliacoes (clinica_id, id, paciente_id, ficha, quando, valores, feita_por) \
                 select $1, gen_random_uuid(), $2::uuid, 'sinais_animal', now() - d * interval '1 day', jsonb_build_object('peso', kg), $3 \
                 from (values (9, 1.8), (1, 2.1)) x(d, kg)")
        .bind(b.casas[0].id)
        .bind(a["paciente_id"].as_str().unwrap())
        .bind(b.casas[0].pessoas[&P].id)
        .execute(&b.dono)
        .await
        .unwrap();
    // O de hoje foi escrito na ficha errada: se valesse, a dose da anestesia sairia de outro animal.
    enganado(
        &b,
        a["paciente_id"].as_str().unwrap().parse().unwrap(),
        "sinais_animal",
        json!({ "peso": 38.0 }),
        json!({}),
    )
    .await;
    let ficha = format!("/pacientes/{}/animal", a["paciente_id"].as_str().unwrap());
    assert_eq!(b.pede(0, R, "GET", &ficha, None).await.1["peso"]["kg"], json!(2.1));
    let versao = b.pede(0, R, "GET", &r, None).await.1["versao"].clone();
    let mut muda = muda;
    muda["versao"] = versao;
    assert_eq!(b.pede(0, R, "PATCH", &r, Some(muda.clone())).await.0, S::OK);
    assert_eq!(erro(&b, R, "PATCH", &r, muda).await, (409, "versao_antiga".into()));
    for x in [&a, &mia] {
        assert_eq!(contato(&b, &x["paciente_id"]).await.0.as_deref(), Some("(19) 95555-0202"));
    }
    assert_eq!(acha(&b, "lima").await, ["Mia", "Thor"]);
    assert_eq!(acha(&b, "0101").await, [""; 0]);
    // Por outra tela, ninguém separa os dois.
    sqlx::query("update pacientes set telefone = '(11) 90000-0000', cpf = '11144477735' where nome = 'Thor'")
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(
        contato(&b, &a["paciente_id"]).await,
        (Some("(19) 95555-0202".into()), Some("joana@exemplo.com.br".into()), None)
    );

    let l = b.pede(0, R, "GET", "/tutores?busca=prado%20joa", None).await.1;
    assert_eq!(
        (&l["itens"][0]["animais"][0]["nome"], &l["itens"][0]["animais"][1]["nome"], &l["cursor"]),
        (&json!("Mia"), &json!("Thor"), &Value::Null)
    );
    assert_eq!(b.pede(0, R, "GET", "/tutores?busca=joana%20xis", None).await.1["itens"], json!([]));
    assert_eq!(b.pede(0, R, "GET", "/tutores", None).await.1["itens"].as_array().unwrap().len(), 1);

    let ids = format!(
        "/animais?ids={},{},{}",
        a["paciente_id"].as_str().unwrap(),
        mia["paciente_id"].as_str().unwrap(),
        b.casas[0].paciente
    );
    let l = b.pede(0, R, "GET", &ids, None).await.1;
    assert_eq!(l["itens"].as_array().unwrap().len(), 2, "gente não vem");
    let thor = l["itens"].as_array().unwrap().iter().find(|x| x["paciente_id"] == a["paciente_id"]).unwrap();
    assert_eq!(
        *thor,
        json!({ "paciente_id": a["paciente_id"], "especie": "cao", "raca": "Labrador", "obito": null,
            "tutor": { "id": t["id"], "nome": "Joana Prado Lima", "telefone": "(19) 95555-0202" } })
    );
    assert_eq!(b.pede(1, R, "GET", &ids, None).await.1["itens"], json!([]));
    assert_eq!(erro(&b, R, "GET", "/animais?ids=xis", Value::Null).await.1, "ids_invalidos");
    let muitos = vec![Uuid::nil().to_string(); 61].join(",");
    assert_eq!(erro(&b, R, "GET", &format!("/animais?ids={muitos}"), Value::Null).await.1, "ids_demais");
}

/// Quem liga diz o nome do bicho: "é do Thor".
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_tutor_se_acha_pelo_nome_do_animal(dono: PgPool) {
    let b = banca(dono).await;
    let joana = tutor(&b, "Joana Prado", "(11) 95555-0101").await;
    let caio = tutor(&b, "Caio Mel Reis", "(11) 95555-0202").await;
    let thor = animal(&b, "Thor", &joana["id"]).await;
    animal(&b, "Mel Açucena", &joana["id"]).await;
    animal(&b, "Thorin", &caio["id"]).await;
    let nomes = async |casa: usize, q: &str| -> Vec<String> {
        let (st, l) = b.pede(casa, R, "GET", &format!("/tutores?busca={q}"), None).await;
        assert_eq!(st, S::OK, "{l}");
        l["itens"].as_array().unwrap().iter().map(|t| t["nome"].as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(nomes(0, "thor").await, ["Joana Prado", "Caio Mel Reis"]);
    assert_eq!(nomes(0, "THORI").await, ["Caio Mel Reis"]);
    // A palavra do animal e a do tutor juntas, em qualquer ordem, e a de dois animais do mesmo tutor.
    for q in ["thor%20joana", "prado%20tho", "acucena%20thor%20jo"] {
        assert_eq!(nomes(0, q).await, ["Joana Prado"], "{q}");
    }
    assert_eq!(nomes(0, "thorin%20joana").await, [""; 0]);
    // Um tutor é uma linha só, mesmo quando ele e o animal batem.
    assert_eq!(nomes(0, "mel").await, ["Caio Mel Reis", "Joana Prado"]);
    assert_eq!(nomes(1, "thor").await, [""; 0], "o vizinho não vê");

    // O animal mudou de nome, trocou de tutor, e o tutor mudou de nome.
    let id = thor["paciente_id"].as_str().unwrap();
    let nome = async |n: &str| {
        sqlx::query("update pacientes set nome = $1 where id = $2::uuid")
            .bind(n)
            .bind(id)
            .execute(&b.dono)
            .await
            .unwrap();
    };
    nome("Bidu").await;
    assert_eq!(nomes(0, "bidu").await, ["Joana Prado"]);
    assert_eq!(nomes(0, "thor").await, ["Caio Mel Reis"]);
    let troca = json!({ "tutor_id": caio["id"], "motivo": "Mudou de casa" });
    let r = format!("/pacientes/{id}/animal/tutor");
    let (st, v) = b.pede(0, R, "POST", &r, Some(troca)).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(nomes(0, "bidu").await, ["Caio Mel Reis"]);
    let r = format!("/tutores/{}", caio["id"].as_str().unwrap());
    let versao = b.pede(0, R, "GET", &r, None).await.1["versao"].clone();
    let muda = json!({ "versao": versao, "nome": "Caio Dias" });
    assert_eq!(b.pede(0, R, "PATCH", &r, Some(muda)).await.0, S::OK);
    assert_eq!(nomes(0, "bidu%20dias").await, ["Caio Dias"]);
    assert_eq!(nomes(0, "reis").await, [""; 0]);
}

/// Dois balcões cadastrando animal do mesmo tutor no mesmo instante: os dois entram, e os dois se acham.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn animais_do_mesmo_tutor_ao_mesmo_tempo(dono: PgPool) {
    let b = banca(dono).await;
    let t = tutor(&b, "Joana Prado", "(11) 95555-0101").await;
    let novo = |n: &str| Some(json!({ "nome": n, "especie": "cao", "tutor_id": t["id"] }));
    let (a, c, d, e) = tokio::join!(
        b.pede(0, R, "POST", "/animais", novo("Thor")),
        b.pede(0, R, "POST", "/animais", novo("Mia")),
        b.pede(0, R, "POST", "/animais", novo("Bidu")),
        b.pede(0, R, "POST", "/animais", novo("Rex")),
    );
    for (st, v) in [a, c, d, e] {
        assert!(st.is_success(), "{st} {v}");
    }
    let l = b.pede(0, R, "GET", "/tutores?busca=thor%20mia%20bidu%20rex", None).await.1;
    assert_eq!(l["itens"].as_array().unwrap().len(), 1, "{l}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn tutores_andam_por_pagina_sem_repetir(dono: PgPool) {
    let b = banca(dono).await;
    for n in 0..35 {
        let t = tutor(&b, &format!("Tutor{n:02} Lima"), "(11) 95555-0101").await;
        animal(&b, "Luna", &t["id"]).await;
        // O segundo animal bate de novo na mesma busca, com outra palavra.
        animal(&b, "Lunares", &t["id"]).await;
    }
    for q in ["", "luna", "lima%20lun"] {
        let r = format!("/tutores?busca={q}");
        let um = b.pede(0, R, "GET", &r, None).await.1;
        let cursor = um["cursor"].as_str().unwrap_or_else(|| panic!("{q} sem cursor"));
        let dois = b.pede(0, R, "GET", &format!("{r}&cursor={cursor}"), None).await.1;
        assert!(dois["cursor"].is_null(), "{q}");
        let nomes: Vec<&str> = [&um, &dois]
            .iter()
            .flat_map(|v| v["itens"].as_array().unwrap())
            .map(|t| t["nome"].as_str().unwrap())
            .collect();
        let certo: Vec<String> = (0..35).map(|n| format!("Tutor{n:02} Lima")).collect();
        assert_eq!(nomes, certo, "{q}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn animal_muda_e_troca_de_tutor(dono: PgPool) {
    let b = banca(dono).await;
    // O tutor pode nascer junto.
    let junto = json!({ "nome": "Pipoca", "especie": "coelho", "tutor": { "nome": "Beto Sales", "telefone": "(19) 95555-0303" } });
    b.vai_e_volta(R, "POST", "/animais", junto.clone()).await;
    let a = b.pede(0, R, "POST", "/animais", Some(junto)).await.1;
    let r = format!("/pacientes/{}/animal", a["paciente_id"].as_str().unwrap());
    b.vai_e_volta(R, "PATCH", &r, json!({ "versao": 1, "raca": "Rex", "sexo": "femea", "nascimento": "2024-02-29", "especie": "coelho" })).await;
    let versao = b.pede(0, R, "GET", &r, None).await.1["versao"].clone();
    let (st, m) = b
        .pede(0, R, "PATCH", &r, Some(json!({ "versao": versao, "especie": "roedor", "porte": "Mini" })))
        .await;
    assert_eq!(
        (st, &m["especie"], &m["porte"], &m["raca"]),
        (S::OK, &json!("roedor"), &json!("Mini"), &Value::Null)
    );
    let (st, m) = b.pede(0, R, "PATCH", &r, Some(json!({ "versao": m["versao"], "porte": null }))).await;
    assert_eq!((st, &m["porte"], &m["especie"]), (S::OK, &Value::Null, &json!("roedor")));

    let outra = tutor(&b, "Lia Moraes", "(19) 95555-0404").await;
    let rt = format!("{r}/tutor");
    let troca = json!({ "tutor_id": outra["id"], "motivo": "Foi adotada pela irmã" });
    b.vai_e_volta(R, "POST", &rt, troca.clone()).await;
    assert_eq!(contato(&b, &a["paciente_id"]).await.0.as_deref(), Some("(19) 95555-0303"), "voltou");
    let (st, x) = b.pede(0, R, "POST", &rt, Some(troca.clone())).await;
    assert_eq!((st, &x["tutor"]["nome"]), (S::OK, &json!("Lia Moraes")));
    assert_eq!(contato(&b, &a["paciente_id"]).await.0.as_deref(), Some("(19) 95555-0404"));
    assert_eq!((acha(&b, "beto").await, acha(&b, "lia").await), (vec![], vec!["Pipoca".into()]));
    let guardou: Value = sqlx::query_scalar(
        "select detalhe from auditoria where acao = 'trocou_tutor' order by quando desc limit 1",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(guardou["motivo"], "Foi adotada pela irmã");
    assert_eq!(erro(&b, R, "POST", &rt, json!({ "tutor_id": outra["id"], "motivo": " " })).await.0, 422);
    assert_eq!(
        erro(&b, R, "POST", &rt, json!({ "tutor_id": Uuid::now_v7(), "motivo": "Mudou" })).await.0,
        404
    );

    for (v, codigo) in [
        (json!({ "nome": "Rex", "especie": "cao" }), "sem_tutor"),
        (json!({ "nome": "Rex", "especie": "dragao", "tutor_id": outra["id"] }), "especie_invalida"),
        (json!({ "nome": "Rex", "especie": "cao", "sexo": "x", "tutor_id": outra["id"] }), "sexo_invalido"),
        (
            json!({ "nome": "Rex", "especie": "cao", "microchip": "12", "tutor_id": outra["id"] }),
            "microchip_invalido",
        ),
        (
            json!({ "nome": "Rex", "especie": "cao", "nascimento": "2999-01-01", "tutor_id": outra["id"] }),
            "nascimento_invalido",
        ),
        (
            json!({ "nome": "Rex", "especie": "cao", "tutor": { "nome": "Ana Dias", "cpf": "123" } }),
            "cpf_invalido",
        ),
    ] {
        assert_eq!(erro(&b, R, "POST", "/animais", v).await, (422, codigo.into()));
    }
    let sobrou: i64 = sqlx::query_scalar("select count(*) from pacientes where nome = 'Rex'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(sobrou, 0, "ou entra tudo, ou nada");

    // O tutor que já tem animal não some por engano.
    let t = tutor(&b, "Caio Reis", "(19) 95555-0505").await;
    let passo = b.passo(0).await;
    animal(&b, "Fubá", &t["id"]).await;
    let (st, x) = b.volta(0, R, passo, "desfazer").await;
    assert!(st == S::OK && x["pode"] == false || !st.is_success(), "{st} {x}");
}

/// Lista importada, ou clínica que ligou a veterinária depois: a ficha já existe, com o contato do dono nela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn completa_a_ficha_que_ja_existe(dono: PgPool) {
    let b = banca(dono).await;
    let ficha = async |casa: usize, cpf: Option<&str>| {
        let id = Uuid::now_v7();
        sqlx::query("insert into pacientes (clinica_id, id, nome, nascimento, cpf, telefone, email) values ($1, $2, 'Bidu da Rita', '2019-03-04', $3, '(19) 95555-0606', 'rita@exemplo.com.br')")
            .bind(b.casas[casa].id).bind(id).bind(cpf).execute(&b.dono).await.unwrap();
        id
    };
    let bidu = ficha(0, Some("52998224725")).await;
    let corpo = json!({ "id": bidu, "nome": "Bidu", "especie": "cao", "raca": "Beagle", "tutor": { "id": Uuid::now_v7(), "nome": "Rita Lopes" } });
    b.vai_e_volta(R, "POST", "/animais", corpo.clone()).await;
    assert_eq!(
        contato(&b, &json!(bidu)).await,
        (Some("(19) 95555-0606".into()), Some("rita@exemplo.com.br".into()), Some("52998224725".into())),
        "desfeito, a ficha volta como era"
    );
    let (st, a) = b.pede(0, R, "POST", "/animais", Some(corpo.clone())).await;
    assert_eq!(
        (st, &a["paciente_id"], &a["nome"], &a["especie"], &a["nascimento"]),
        (S::CREATED, &json!(bidu), &json!("Bidu"), &json!("cao"), &json!("2019-03-04")),
        "o nascimento que a ficha já tinha fica"
    );
    // O que era do dono foi para o tutor, e nada se perdeu.
    let t = b.pede(0, R, "GET", &format!("/tutores/{}", a["tutor"]["id"].as_str().unwrap()), None).await.1;
    assert_eq!(
        (&t["cpf"], &t["telefone"], &t["email"]),
        (&json!("52998224725"), &json!("(19) 95555-0606"), &json!("rita@exemplo.com.br"))
    );
    assert_eq!(
        contato(&b, &json!(bidu)).await,
        (Some("(19) 95555-0606".into()), Some("rita@exemplo.com.br".into()), None)
    );
    assert_eq!(acha(&b, "rita").await, ["Bidu"]);
    // De novo não faz outro, nem troca nada.
    assert_eq!(b.pede(0, R, "POST", "/animais", Some(corpo)).await, (S::CREATED, a));
    let quantos: (i64, i64) =
        sqlx::query_as("select (select count(*) from animais), (select count(*) from tutores)")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert_eq!(quantos, (1, 1));

    // O CPF da ficha já é de outro tutor: é ele que a pessoa precisa escolher.
    let outra = ficha(0, Some("52998224725")).await;
    let com = |tutor: Value| json!({ "id": outra, "nome": "Lua", "especie": "gato", "tutor": tutor });
    assert_eq!(
        erro(&b, R, "POST", "/animais", com(json!({ "nome": "Rita L." }))).await,
        (409, "cpf_repetido".into())
    );
    let v = json!({ "id": outra, "nome": "Lua", "especie": "gato", "tutor_id": t["id"] });
    // O id de uma ficha da vizinha não alcança a ficha dela: aqui ele é só um id que ninguém usou.
    let dela = ficha(1, None).await;
    let mut alheia = v.clone();
    alheia["id"] = json!(dela);
    let (st, x) = b.pede(0, R, "POST", "/animais", Some(alheia)).await;
    assert_eq!(
        (st, &x["nome"], &x["nascimento"]),
        (S::CREATED, &json!("Lua"), &Value::Null),
        "nada dela veio"
    );
    let ficou: (String, Option<String>, i32) =
        sqlx::query_as("select nome, telefone, versao from pacientes where clinica_id = $1 and id = $2")
            .bind(b.casas[1].id)
            .bind(dela)
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert_eq!(ficou, ("Bidu da Rita".into(), Some("(19) 95555-0606".into()), 1));
    assert_eq!(b.pede(1, R, "GET", &format!("/pacientes/{dela}/animal"), None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, R, "POST", "/animais", Some(v)).await.0, S::CREATED);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_clinica_com_os_seus(dono: PgPool) {
    let b = banca(dono).await;
    let t = tutor(&b, "Joana Prado", "(19) 95555-0101").await;
    let a = animal(&b, "Thor", &t["id"]).await;
    let i = b.pede(0, P, "POST", "/internacao", Some(json!({ "paciente_id": a["paciente_id"], "box": "1", "motivo": "Soro", "cuidados": [{ "texto": "Soro", "a_cada_h": 2 }] }))).await.1;
    let (rt, ra, ri) = (
        format!("/tutores/{}", t["id"].as_str().unwrap()),
        format!("/pacientes/{}/animal", a["paciente_id"].as_str().unwrap()),
        format!("/internacao/{}", i["id"].as_str().unwrap()),
    );
    let dela = b.pede(1, R, "POST", "/tutores", Some(json!({ "nome": "Outra Pessoa" }))).await.1;
    for (c, m, r, v) in [
        (R, "GET", rt.clone(), None),
        (R, "PATCH", rt, Some(json!({ "versao": 1, "nome": "Minha" }))),
        (R, "GET", ra.clone(), None),
        (R, "PATCH", ra.clone(), Some(json!({ "versao": 1, "porte": "Grande" }))),
        (R, "POST", format!("{ra}/tutor"), Some(json!({ "tutor_id": dela["id"], "motivo": "Meu" }))),
        (R, "POST", "/animais".into(), Some(json!({ "nome": "Rex", "especie": "cao", "tutor_id": t["id"] }))),
        (
            P,
            "POST",
            "/internacao".into(),
            Some(json!({ "paciente_id": a["paciente_id"], "box": "1", "motivo": "Meu" })),
        ),
        (P, "GET", ri.clone(), None),
        (P, "PATCH", ri.clone(), Some(json!({ "versao": 1, "box": "2" }))),
        (P, "POST", format!("{ri}/alta"), Some(json!({ "versao": 1, "nota": "" }))),
        (
            P,
            "POST",
            format!("{ri}/cuidados/{}/fiz", i["cuidados"][0]["id"].as_str().unwrap()),
            Some(json!({})),
        ),
        (P, "GET", format!("/pacientes/{}/internacoes", a["paciente_id"].as_str().unwrap()), None),
    ] {
        assert_eq!(b.pede(1, c, m, &r, v).await.0, S::NOT_FOUND, "{m} {r}");
    }
    assert_eq!(b.pede(1, R, "GET", "/tutores?busca=joana", None).await.1["itens"], json!([]));
    assert_eq!(b.pede(1, P, "GET", "/internacao", None).await.1["itens"], json!([]));

    // Quem não pode, não pode.
    for (c, m, r) in [
        (E, "POST", "/tutores"),
        (F, "POST", "/animais"),
        (R, "GET", "/internacao"),
        (R, "POST", "/internacao"),
        (R, "POST", "/doses"),
        (F, "GET", "/internacao"),
    ] {
        let v = match r {
            "/doses" => json!({ "peso_kg": 1, "dose_mg_kg": 1 }),
            "/tutores" => json!({ "nome": "Ana Dias" }),
            "/animais" => json!({ "nome": "Rex", "especie": "cao" }),
            _ => json!({ "paciente_id": Uuid::nil(), "box": "1", "motivo": "xx" }),
        };
        assert_eq!(b.pede(0, c, m, r, (m == "POST").then_some(v)).await.0, S::FORBIDDEN, "{c:?} {m} {r}");
    }
    sqlx::query("delete from modulos_clinica").execute(&b.dono).await.unwrap();
    b.app.esquece_modulos(b.casas[0].id).await;
    for (m, r, v) in [
        ("GET", "/tutores", None),
        ("GET", ra.as_str(), None),
        ("GET", "/racas", None),
        ("GET", "/internacao", None),
        ("GET", ri.as_str(), None),
        ("POST", "/doses", Some(json!({ "peso_kg": 1, "dose_mg_kg": 1 }))),
    ] {
        let (st, x) = b.pede(0, P, m, r, v).await;
        assert_eq!((st, &x["erro"]["codigo"]), (S::FORBIDDEN, &json!("modulo_desligado")), "{m} {r}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dose_e_racas(dono: PgPool) {
    let b = banca(dono).await;
    let (st, v) = b
        .pede(
            0,
            P,
            "POST",
            "/doses",
            Some(json!({ "peso_kg": 12, "dose_mg_kg": 10, "concentracao_mg_ml": 50 })),
        )
        .await;
    assert_eq!(
        (st, &v["mg"], &v["ml"], &v["comprimidos"], &v["conta"]),
        (
            S::OK,
            &json!(120.0),
            &json!(2.4),
            &Value::Null,
            &json!("12 kg x 10 mg/kg = 120 mg\n120 mg / 50 mg/ml = 2,4 ml")
        )
    );
    assert_eq!(
        erro(&b, P, "POST", "/doses", json!({ "peso_kg": 0, "dose_mg_kg": 10 })).await,
        (422, "numero_invalido".into())
    );
    assert_eq!(
        b.pede(0, R, "GET", "/racas?especie=cao&busca=ingles", None).await.1["itens"],
        json!(["Bulldog Inglês"])
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn internacao_do_comeco_a_alta(dono: PgPool) {
    let b = banca(dono).await;
    let t = tutor(&b, "Joana Prado", "(19) 95555-0101").await;
    let (thor, mia) = (animal(&b, "Thor", &t["id"]).await, animal(&b, "Mia", &t["id"]).await);
    let entra = |a: &Value, lugar: &str| json!({ "paciente_id": a["paciente_id"], "box": lugar, "motivo": "Vômito há dois dias", "cuidados": [{ "texto": "Soro, 20 ml/h", "a_cada_h": 4 }, { "texto": "Temperatura", "a_cada_h": 8 }] });
    b.vai_e_volta(P, "POST", "/internacao", entra(&thor, "Box 1")).await;
    let (st, i) = b.pede(0, P, "POST", "/internacao", Some(entra(&thor, " Box  1 "))).await;
    assert_eq!(
        (st, &i["box"], &i["paciente"]["tutor"]["nome"], &i["alta"]),
        (S::CREATED, &json!("Box 1"), &json!("Joana Prado"), &Value::Null),
        "{i}"
    );
    assert!(i["por"].is_string());
    assert_eq!(i["cuidados"][0]["proximo"], i["desde"], "o que ninguém fez já está na hora");
    assert_eq!(erro(&b, P, "POST", "/internacao", entra(&mia, "BOX 1")).await, (409, "box_ocupado".into()));
    assert_eq!(erro(&b, P, "POST", "/internacao", entra(&thor, "Box 2")).await, (409, "ja_internado".into()));
    let j = b.pede(0, P, "POST", "/internacao", Some(entra(&mia, "Box 2"))).await.1;
    let r = format!("/internacao/{}", i["id"].as_str().unwrap());

    // Fez: o próximo conta daí. O mesmo toque duas vezes conta uma.
    let soro = i["cuidados"].as_array().unwrap().iter().find(|c| c["a_cada_h"] == 4).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let fiz = format!("{r}/cuidados/{soro}/fiz");
    // O feito não some: desfazer risca, e refazer tira o risco.
    assert_eq!(b.pede(0, E, "POST", &fiz, Some(json!({ "nota": "Tranquilo" }))).await.0, S::OK);
    let passo = b.passo(0).await;
    for (ida, vale) in [("desfazer", false), ("refazer", true), ("desfazer", false)] {
        assert_eq!(b.volta(0, E, passo, ida).await.0, S::OK, "{ida}");
        let v = b.pede(0, P, "GET", &r, None).await.1;
        assert_eq!(v["feitos"].as_array().unwrap().len(), usize::from(vale), "{ida}");
    }
    let guardado: i64 =
        sqlx::query_scalar("select count(*) from internacao_feitos").fetch_one(&b.dono).await.unwrap();
    assert_eq!(guardado, 1);
    // Quem está com o painel aberto fica sabendo na hora.
    let mut ouve = sqlx::postgres::PgListener::connect_with(&b.dono).await.unwrap();
    ouve.listen("silvea").await.unwrap();
    let toque = json!({ "id": Uuid::now_v7(), "nota": "Tranquilo", "valores": { "ml": 80 } });
    for _ in 0..2 {
        let (st, v) = b.pede(0, E, "POST", &fiz, Some(toque.clone())).await;
        assert_eq!((st, &v["id"], &v["paciente"]["tutor"]["nome"]), (S::OK, &i["id"], &json!("Joana Prado")));
        assert_eq!(
            v["cuidados"].as_array().unwrap().len(),
            i["cuidados"].as_array().unwrap().len(),
            "vem inteira"
        );
    }
    let aviso = tokio::time::timeout(std::time::Duration::from_secs(5), ouve.recv()).await.unwrap().unwrap();
    let aviso: Value = serde_json::from_str(aviso.payload()).unwrap();
    assert_eq!((&aviso["tipo"], &aviso["id"]), (&json!("internacao"), &i["id"]));
    let v = b.pede(0, P, "GET", &r, None).await.1;
    assert_eq!(
        (v["feitos"].as_array().unwrap().len(), &v["feitos"][0]["valores"]["ml"], &v["feitos"][0]["texto"]),
        (1, &json!(80), &json!("Soro, 20 ml/h"))
    );
    let c = &v["cuidados"][1];
    assert_eq!(
        (c["id"].as_str(), &c["ultimo"]["nota"]),
        (Some(soro.as_str()), &json!("Tranquilo")),
        "o atrasado vem antes"
    );
    let quatro: bool = sqlx::query_scalar("select $1::timestamptz = $2::timestamptz + interval '4 hours'")
        .bind(c["proximo"].as_str())
        .bind(c["ultimo"]["quando"].as_str())
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert!(quatro);

    // Muda: um cuidado com outro intervalo, um novo, e o que não veio sai. O que foi feito continua como estava escrito.
    let muda = json!({ "versao": 1, "box": "Box 3", "cuidados": [{ "id": soro, "texto": "Soro, 10 ml/h", "a_cada_h": 6 }, { "texto": "Água", "a_cada_h": 12 }] });
    b.vai_e_volta(P, "PATCH", &r, muda.clone()).await;
    let versao = b.pede(0, P, "GET", &r, None).await.1["versao"].clone();
    let mut muda = muda;
    muda["versao"] = versao;
    let (st, m) = b.pede(0, P, "PATCH", &r, Some(muda.clone())).await;
    assert_eq!((st, &m["box"], m["cuidados"].as_array().unwrap().len()), (S::OK, &json!("Box 3"), 2), "{m}");
    assert_eq!(erro(&b, P, "PATCH", &r, muda).await, (409, "versao_antiga".into()));
    assert_eq!(b.pede(0, P, "GET", &r, None).await.1["feitos"][0]["texto"], "Soro, 20 ml/h");
    assert_eq!(
        erro(&b, P, "PATCH", &r, json!({ "versao": m["versao"], "box": "Box 2" })).await.1,
        "box_ocupado"
    );
    assert_eq!(
        erro(
            &b,
            P,
            "PATCH",
            &r,
            json!({ "versao": m["versao"], "cuidados": [{ "texto": "Nada", "a_cada_h": 0 }] })
        )
        .await
        .1,
        "intervalo_invalido"
    );
    // O cuidado de um não é cuidado do outro.
    let alheio = j["cuidados"][0]["id"].as_str().unwrap();
    assert_eq!(
        b.pede(0, E, "POST", &format!("{r}/cuidados/{alheio}/fiz"), Some(json!({}))).await.0,
        S::NOT_FOUND
    );
    assert_eq!(b.pede(0, P, "PATCH", &r, Some(json!({ "versao": m["versao"], "cuidados": [{ "id": alheio, "texto": "Meu", "a_cada_h": 1 }] }))).await.0, S::NOT_FOUND);

    let p = b.pede(0, P, "GET", "/internacao", None).await.1;
    assert_eq!((p["itens"].as_array().unwrap().len(), &p["boxes"]), (2, &json!(["Box 2", "Box 3"])));
    let leu: i64 =
        sqlx::query_scalar("select count(distinct alvo_id) from auditoria where acao = 'leu_prontuario'")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert_eq!(leu, 2, "o painel também é leitura");

    // Alta: volta enquanto o box está livre, e depois dela nada muda.
    let versao = b.pede(0, P, "GET", &r, None).await.1["versao"].clone();
    let (_, previa) = b
        .vai_e_volta(P, "POST", &format!("{r}/alta"), json!({ "versao": versao, "nota": "Comeu bem." }))
        .await;
    assert!(previa["volta"].to_string().contains("Box 3"), "{previa}");
    let versao = b.pede(0, P, "GET", &r, None).await.1["versao"].clone();
    let (st, v) = b
        .pede(0, P, "POST", &format!("{r}/alta"), Some(json!({ "versao": versao, "nota": "Comeu bem." })))
        .await;
    assert_eq!((st, &v["alta"]["nota"]), (S::OK, &json!("Comeu bem.")));
    let passo = b.passo(0).await;
    let depois = format!("{r}/cuidados/{soro}/fiz");
    assert_eq!(erro(&b, E, "POST", &depois, json!({})).await, (409, "ja_teve_alta".into()));
    assert_eq!(
        erro(&b, P, "PATCH", &r, json!({ "versao": v["versao"], "motivo": "Outro" })).await,
        (409, "ja_teve_alta".into())
    );
    for sql in [
        "update internacoes set motivo = 'x' where alta_em is not null",
        "delete from internacao_feitos where false or true",
    ] {
        let r = sqlx::raw_sql(sql).execute(&b.app.banco).await;
        assert!(r.is_err() || r.unwrap().rows_affected() == 0, "{sql}");
    }
    let l = b
        .pede(0, P, "GET", &format!("/pacientes/{}/internacoes", thor["paciente_id"].as_str().unwrap()), None)
        .await
        .1;
    assert_eq!(l["itens"].as_array().unwrap().len(), 1);
    // Outro entrou no box: a alta não volta, e a tela diz por quê.
    let fuba = animal(&b, "Fubá", &t["id"]).await;
    assert_eq!(b.pede(0, P, "POST", "/internacao", Some(entra(&fuba, "Box 3"))).await.0, S::CREATED);
    let (_, x) = b.volta(0, P, passo, "desfazer").await;
    assert!(x.to_string().contains("O box já tem outro paciente"), "{x}");
}

/// Dois ao mesmo tempo no mesmo box: o banco deixa um só.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_alergia_aparece_no_box_e_no_cuidado_que_a_cita(dono: PgPool) {
    let b = banca(dono).await;
    let t = tutor(&b, "Joana Prado", "(19) 95555-0101").await;
    let thor = animal(&b, "Thor", &t["id"]).await;
    sqlx::query("insert into alergias (clinica_id, id, paciente_id, substancia, registrada_por) values ($1, $2, $3::uuid, 'Dipirona', $2)")
        .bind(b.casas[0].id)
        .bind(Uuid::now_v7())
        .bind(thor["paciente_id"].as_str().unwrap())
        .execute(&b.dono)
        .await
        .unwrap();
    let novo = json!({ "paciente_id": thor["paciente_id"], "box": "Box 1", "motivo": "Febre", "cuidados": [{ "texto": "Aplicar novalgina", "a_cada_h": 8 }, { "texto": "Temperatura", "a_cada_h": 4 }] });
    let i = b.pede(0, P, "POST", "/internacao", Some(novo)).await.1;
    let r = format!("/internacao/{}", i["id"].as_str().unwrap());
    let confere = |v: &Value| {
        assert_eq!(v["paciente"]["alergias"], json!(["Dipirona"]), "{v}");
        for c in v["cuidados"].as_array().unwrap() {
            let cita = c["texto"] == "Aplicar novalgina";
            assert_eq!(c["alergia"], if cita { json!(["Dipirona"]) } else { Value::Null }, "{c}");
        }
    };
    confere(&i);
    confere(&b.pede(0, E, "GET", "/internacao", None).await.1["itens"][0]);
    confere(&b.pede(0, E, "GET", &r, None).await.1);

    // Dois cliques seguidos são um cuidado feito. Com outra anotação, são dois.
    let c = i["cuidados"].as_array().unwrap().iter().find(|c| c["texto"] == "Temperatura").unwrap();
    let fiz = format!("{r}/cuidados/{}/fiz", c["id"].as_str().unwrap());
    for nota in [json!({}), json!({}), json!({ "nota": "38,5" })] {
        assert_eq!(b.pede(0, E, "POST", &fiz, Some(nota)).await.0, S::OK);
    }
    let v = b.pede(0, E, "GET", &r, None).await.1;
    assert_eq!(v["feitos"].as_array().unwrap().len(), 2, "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_no_mesmo_box_ao_mesmo_tempo(dono: PgPool) {
    let b = banca(dono).await;
    let t = tutor(&b, "Joana Prado", "(19) 95555-0101").await;
    let mut l = vec![];
    for n in ["Thor", "Mia", "Fubá", "Nina"] {
        l.push(animal(&b, n, &t["id"]).await["paciente_id"].clone());
    }
    let p = |i: usize| {
        b.pede(
            0,
            P,
            "POST",
            "/internacao",
            Some(json!({ "paciente_id": l[i], "box": "1", "motivo": "Soro" })),
        )
    };
    let (x, y, z, w) = tokio::join!(p(0), p(1), p(2), p(3));
    let mut st = [x.0, y.0, z.0, w.0];
    st.sort_unstable();
    assert_eq!(st, [S::CREATED, S::CONFLICT, S::CONFLICT, S::CONFLICT]);
}

/// O pedido do cliente: nada de animal na odonto. Nem com o módulo ligado no banco.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn outra_profissao_nao_entra_nem_com_o_modulo_ligado(dono: PgPool) {
    let b = banca(dono).await;
    let (st, _) = b.pede(0, Cargo::Profissional, "GET", "/tutores", None).await;
    assert!(st.is_success());
    for outra in ["odonto", "medica", "nutricao", "estetica"] {
        b.atende(&[outra]).await;
        for rota in ["/tutores", "/internacao"] {
            let (st, v) = b.pede(0, Cargo::Profissional, "GET", rota, None).await;
            assert_eq!(v["erro"]["codigo"], "modulo_desligado", "{outra} {rota}: {st} {v}");
        }
    }
    // Na clínica das duas, só entra quem é da veterinária. A recepção, que serve às duas, entra.
    b.atende(&["odonto", "veterinaria"]).await;
    let codigo = async |c| b.pede(0, c, "GET", "/tutores", None).await.1["erro"]["codigo"].clone();
    assert_eq!((codigo(P).await, codigo(R).await), (json!("modulo_desligado"), Value::Null));
    sqlx::query("update profissionais set area = 'veterinaria'").execute(&b.dono).await.unwrap();
    b.app.esquece(b.casas[0].id).await;
    assert_eq!(codigo(P).await, Value::Null);
}
