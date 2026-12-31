//! A clínica que se abre sozinha: o caminho feliz, e cada jeito de abusar dele.
#![allow(clippy::unwrap_used, clippy::panic)]
mod comum;

use apoio::Banca;
use axum::http::{HeaderMap, StatusCode as S, header};
use comum::{banca, codigo, contrata, entra, versao_dos_termos};
use nucleo::sessao::resume;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn fora(b: &Banca, rota: &str, c: Value) -> (S, Value) {
    let (st, _, v) = b.pede_cru("abrir", None, "POST", rota, Some(c)).await;
    (st, v)
}
async fn painel(b: &Banca, t: &str, metodo: &str, rota: &str, c: Option<Value>) -> (S, Value) {
    let (st, _, v) = b.pede_cru("painel", Some(t), metodo, rota, c).await;
    (st, v)
}
async fn convida(b: &Banca, t: &str, mais: Value) -> Value {
    let mut c = json!({ "para": "Lia, da Horta", "plano": "essencial", "teste_dias": 14 });
    c.as_object_mut().unwrap().extend(mais.as_object().unwrap().clone());
    let (st, v) = painel(b, t, "POST", "/plataforma/abertura/convites", Some(c)).await;
    assert_eq!(st, S::CREATED, "{v}");
    v
}
async fn comeca(b: &Banca, convite: &Value) -> Value {
    let (st, v) = fora(b, "/abertura/comeco", json!({ "convite": convite["segredo"] })).await;
    assert_eq!(st, S::OK, "{v}");
    v["visita"].clone()
}
fn ficha(visita: &Value, slug: &str) -> Value {
    json!({
        "visita": visita, "area": "nutricao", "jeito": "sozinho", "nome": "Clínica Quintal Verde", "slug": slug,
        "pessoa": "Lia Prado", "atende": true, "registro": { "conselho": "CRN", "numero": "12345", "uf": "SP" },
        "email": "Lia@quintal.exemplo", "senha": "uma frase bem comprida", "pin": "4815", "termos": versao_dos_termos(),
    })
}
fn com(mut v: Value, campo: &str, novo: Value) -> Value {
    v[campo] = novo;
    v
}
/// Vezes por hora não atrapalham quem prova outra coisa.
async fn zera(b: &Banca) {
    sqlx::query("delete from abertura_contas").execute(&b.dono).await.unwrap();
}
async fn conta(b: &Banca, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&b.dono).await.unwrap()
}
fn acha_a_conta(sal: &Value) -> u64 {
    let sal = sal.as_str().unwrap();
    (0u64..)
        .find(|n| {
            let r = resume(&format!("{sal}:{n}"));
            r[0] == 0 && r[1] == 0
        })
        .unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn do_convite_ate_dentro_da_clinica(dono: PgPool) {
    let b = banca(dono).await;
    let t = entra(&b).await;
    let c = convida(&b, &t, json!({ "area": "nutricao" })).await;
    assert_eq!(c["endereco"], "abrir.localhost");
    let segredo = c["segredo"].as_str().unwrap();
    let (_, v) = painel(&b, &t, "GET", "/plataforma/abertura", None).await;
    assert!(!v.to_string().contains(segredo), "o segredo não aparece de novo");

    let (st, v) = fora(&b, "/abertura/comeco", json!({ "convite": segredo })).await;
    assert_eq!(
        (st, &v["porta"], &v["area"], &v["teste_dias"]),
        (S::OK, &json!("convite"), &json!("nutricao"), &json!(14))
    );
    assert_eq!(v["enigma"], Value::Null, "quem tem convite não faz conta");
    assert!(!v.to_string().contains("Lia"), "o apelido do convite é só da equipe");
    let visita = v["visita"].clone();
    for (p, area) in [(2, Some("nutricao")), (3, None), (2, None), (5, None)] {
        let c = json!({ "visita": visita, "passo": p, "area": area });
        assert_eq!(fora(&b, "/abertura/passo", c).await.0, S::NO_CONTENT);
    }
    let (_, v) = painel(&b, &t, "GET", "/plataforma/abertura", None).await;
    assert_eq!(
        (&v["funil"]["abriu"], &v["funil"]["senha"], &v["funil"]["criou"]),
        (&json!(1), &json!(1), &json!(0))
    );
    assert_eq!(
        (&v["convites"][0]["foi_ate"], &v["funil"]["visitas"][0]["area"]),
        (&json!(5), &json!("nutricao"))
    );

    let (_, v) = fora(
        &b,
        "/abertura/endereco",
        json!({ "visita": visita, "nome": "Clínica Lumiar", "area": "nutricao" }),
    )
    .await;
    assert_eq!(
        (&v["slug"], &v["livre"], &v["sugestao"]),
        (&json!("lumiar"), &json!(false), &json!("lumiar-nutricao"))
    );
    let (st, v) = fora(&b, "/abertura/criar", ficha(&visita, "quintal-verde")).await;
    assert_eq!((st, &v["slug"]), (S::CREATED, &json!("quintal-verde")), "{v}");
    let passe = v["passe"].clone();

    // A resposta se perdeu: o segundo toque não faz outra clínica, e o bilhete velho deixa de valer.
    let (st, v) = fora(&b, "/abertura/criar", ficha(&visita, "quintal-verde")).await;
    assert_eq!(st, S::CREATED);
    let novo = v["passe"].clone();
    assert_ne!(passe, novo);
    let chega = async |slug: &'static str, p: &Value| {
        b.pede_cru(slug, None, "POST", "/entrar/chegada", Some(json!({ "passe": p }))).await
    };
    let (st, _, v) = chega("quintal-verde", &passe).await;
    assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "passe_vencido"));
    assert_eq!(
        chega("lumiar", &novo).await.0,
        S::UNPROCESSABLE_ENTITY,
        "na clínica do vizinho não abre nada"
    );
    let (st, h, _) = chega("quintal-verde", &novo).await;
    assert_eq!(st, S::NO_CONTENT);
    let cookie = h[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_owned();
    assert_eq!(chega("quintal-verde", &novo).await.0, S::UNPROCESSABLE_ENTITY, "vale uma vez");
    // Depois que alguém entrou, a visita não dá mais bilhete.
    let (st, v) = fora(&b, "/abertura/criar", ficha(&visita, "quintal-verde")).await;
    assert_eq!((st, &v["passe"]), (S::CREATED, &Value::Null));

    let (_, _, eu) = b.pede_cru("quintal-verde", Some(&cookie), "GET", "/eu", None).await;
    assert_eq!(eu["senha_provisoria"], false, "{eu}");
    assert_eq!((&eu["usuario"]["tem_pin"], &eu["usuario"]["tem_conselho"]), (&json!(true), &json!(true)));
    assert_eq!(
        (&eu["area"], &eu["jeito"], &eu["teste"]["dias"]),
        (&json!("nutricao"), &json!("sozinho"), &json!(14))
    );
    assert_eq!(eu["teste"]["perto"], false);
    assert!(eu["modulos"].as_array().unwrap().contains(&json!("nutricao")));
    let c = json!({ "email": "lia@quintal.exemplo", "senha": "uma frase bem comprida" });
    assert_eq!(b.pede_com("quintal-verde", None, "POST", "/entrar", Some(c)).await.0, S::NO_CONTENT);
    let c = json!({ "pin": "4815" });
    assert_eq!(
        b.pede_cru("quintal-verde", Some(&cookie), "POST", "/eu/conferir", Some(c)).await.0,
        S::NO_CONTENT
    );

    assert_eq!(conta(&b, "select count(*) from expedientes e join clinicas c on c.id = e.clinica_id and c.slug = 'quintal-verde'").await, 5);
    let aceita: String = sqlx::query_scalar("select versao from aceites").fetch_one(&b.dono).await.unwrap();
    assert_eq!(aceita, versao_dos_termos());
    let (_, v) = painel(&b, &t, "GET", "/plataforma/abertura", None).await;
    assert_eq!(
        (&v["funil"]["criou"], &v["funil"]["paciente"], &v["convites"][0]["estado"]),
        (&json!(1), &json!(0), &json!("usado"))
    );
    assert_eq!(
        (&v["testes"][0]["nome"], &v["testes"][0]["dias"]),
        (&json!("Clínica Quintal Verde"), &json!(14))
    );
    let (_, v) = painel(&b, &t, "GET", "/plataforma/historico", None).await;
    assert_eq!((&v["itens"][0]["acao"], &v["itens"][0]["quem"]), (&json!("abriu_clinica"), &Value::Null));
    let (_, v) = painel(&b, &t, "GET", "/plataforma/historico/conferir", None).await;
    assert_eq!(v["quebrou"], Value::Null, "linha sem pessoa não quebra a corrente");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn convite_so_vale_o_que_diz(dono: PgPool) {
    let b = banca(dono).await;
    let t = entra(&b).await;
    // Inventado, cortado, vencido e já usado dizem a mesma coisa.
    let cortado = convida(&b, &t, json!({})).await;
    let rota = format!("/plataforma/abertura/convites/{}", cortado["id"].as_str().unwrap());
    let aberta = comeca(&b, &cortado).await;
    assert_eq!(painel(&b, &t, "DELETE", &rota, None).await.0, S::NO_CONTENT);
    assert_eq!(painel(&b, &t, "DELETE", &rota, None).await.0, S::NOT_FOUND);
    let (st, v) = fora(&b, "/abertura/criar", ficha(&aberta, "quintal-verde")).await;
    assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "convite_nao_vale"), "cortado no meio do caminho");
    let vencido = convida(&b, &t, json!({})).await;
    sqlx::query(
        "update abertura_convites set vale_ate = now() - interval '1 minute' where cortado_em is null",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    let mut ditos = vec![];
    for c in [json!({ "segredo": "0".repeat(64) }), cortado, vencido] {
        let (st, v) = fora(&b, "/abertura/comeco", json!({ "convite": c["segredo"] })).await;
        assert_eq!(st, S::UNPROCESSABLE_ENTITY);
        ditos.push(v);
    }
    assert!(ditos.windows(2).all(|p| p[0] == p[1]), "{ditos:?}");

    // Um uso, quatro visitas ao mesmo tempo: nasce uma clínica só, e quem perdeu não deixa pedaço.
    zera(&b).await;
    let c = convida(&b, &t, json!({})).await;
    let mut visitas = vec![];
    for _ in 0..4 {
        visitas.push(comeca(&b, &c).await);
    }
    let (a1, a2, a3, a4) = (
        ficha(&visitas[0], "casa-a"),
        ficha(&visitas[1], "casa-b"),
        ficha(&visitas[2], "casa-c"),
        ficha(&visitas[3], "casa-d"),
    );
    let r = tokio::join!(
        fora(&b, "/abertura/criar", a1),
        fora(&b, "/abertura/criar", a2),
        fora(&b, "/abertura/criar", a3),
        fora(&b, "/abertura/criar", a4),
    );
    let l = [r.0, r.1, r.2, r.3];
    assert_eq!(l.iter().filter(|x| x.0 == S::CREATED).count(), 1, "{l:?}");
    assert_eq!(conta(&b, "select count(*) from clinicas where slug like 'casa-%'").await, 1);
    assert_eq!(conta(&b, "select max(usos)::bigint from abertura_convites").await, 1);

    // O que não nasce não gasta o convite, e o que quem vendeu fixou não se troca.
    zera(&b).await;
    let c = convida(&b, &t, json!({ "area": "nutricao", "jeito": "sozinho" })).await;
    let v = comeca(&b, &c).await;
    let boa = ficha(&v, "horta-nova");
    for (campo, valor, cod) in [
        ("slug", json!("lumiar"), "slug_repetido"),
        ("slug", json!("painel"), "slug_reservado"),
        ("slug", json!("silvea-oficial"), "slug_reservado"),
        ("slug", json!("Horta Nova"), "slug_invalido"),
        ("area", json!("medica"), "falta_conselho"),
        ("senha", json!("curta"), "senha_fraca"),
        ("pin", json!("12a4"), "pin_invalido"),
        ("registro", json!({ "conselho": "CRM", "numero": "1", "uf": "SP" }), "falta_conselho"),
        ("atende", json!(false), "sem_quem_atende"),
        ("email", json!("sem arroba"), "email_invalido"),
        ("termos", json!("2020-01-01"), "termos_mudaram"),
        ("visita", json!("x"), "visita_vencida"),
    ] {
        zera(&b).await;
        let (st, r) = fora(&b, "/abertura/criar", com(boa.clone(), campo, valor.clone())).await;
        assert!(st == S::UNPROCESSABLE_ENTITY || st == S::CONFLICT, "{campo} {valor}: {st}");
        assert_eq!(codigo(&r), cod, "{campo} {valor}");
    }
    let outra = json!({ "conselho": "CRM", "numero": "1", "uf": "SP" });
    let (_, r) =
        fora(&b, "/abertura/criar", com(com(boa.clone(), "area", json!("medica")), "registro", outra)).await;
    assert_eq!(codigo(&r), "fora_do_convite");
    let (st, r) = fora(&b, "/abertura/criar", boa).await;
    assert_eq!(st, S::CREATED, "{r}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_porta_nasce_fechada_e_cada_um_no_seu_endereco(dono: PgPool) {
    let b = banca(dono).await;
    let (st, v) = fora(&b, "/abertura/comeco", json!({})).await;
    assert_eq!((st, &v), (S::OK, &json!({ "porta": "fechada" })), "sem visita nem lista de profissões");
    // A abertura só existe em `abrir`, e em `abrir` não existe mais nada.
    for casa in ["lumiar", "painel", "nada"] {
        assert_eq!(
            b.pede_com(casa, None, "POST", "/abertura/comeco", Some(json!({}))).await.0,
            S::NOT_FOUND,
            "{casa}"
        );
    }
    let gerente = b.casas[0].pessoas[&nucleo::Cargo::Gerencia].token.clone();
    for rota in ["/eu", "/clinica", "/plataforma/eu", "/plataforma/abertura"] {
        assert_eq!(b.pede_com("abrir", Some(&gerente), "GET", rota, None).await.0, S::NOT_FOUND, "{rota}");
    }
    assert!(b.app.atende("abrir.localhost").await.unwrap());
    // Sem a marca da nossa tela, outro site não manda.
    let p = axum::http::Request::post("/abertura/comeco")
        .header("host", "abrir.localhost:8081")
        .header("content-type", "application/json")
        .body(axum::body::Body::from("{}"))
        .unwrap();
    let r = tower::ServiceExt::oneshot(b.rotas.clone(), p).await.unwrap();
    assert!(r.status().is_client_error(), "{}", r.status());

    // Só o dono mexe na porta.
    let t = entra(&b).await;
    let abre = |porta: &str, versao: i32, por_dia: i16| json!({ "porta": porta, "plano": "essencial", "teste_dias": 14, "por_dia": por_dia, "versao": versao });
    sqlx::query("update plataforma_usuarios set papel = 'atendimento'").execute(&b.dono).await.unwrap();
    assert_eq!(
        painel(&b, &t, "PUT", "/plataforma/abertura/porta", Some(abre("aberta", 1, 1))).await.0,
        S::FORBIDDEN
    );
    assert_eq!(
        painel(
            &b,
            &t,
            "POST",
            "/plataforma/abertura/convites",
            Some(json!({ "para": "Lia", "plano": "rede" }))
        )
        .await
        .0,
        S::CREATED
    );
    sqlx::query("update plataforma_usuarios set papel = 'leitura'").execute(&b.dono).await.unwrap();
    assert_eq!(
        painel(
            &b,
            &t,
            "POST",
            "/plataforma/abertura/convites",
            Some(json!({ "para": "Lia", "plano": "rede" }))
        )
        .await
        .0,
        S::FORBIDDEN
    );
    assert_eq!(painel(&b, &t, "GET", "/plataforma/abertura", None).await.0, S::OK);
    sqlx::query("update plataforma_usuarios set papel = 'dono'").execute(&b.dono).await.unwrap();
    assert_eq!(
        painel(&b, &t, "PUT", "/plataforma/abertura/porta", Some(abre("aberta", 9, 1))).await.0,
        S::CONFLICT
    );
    assert_eq!(
        painel(&b, &t, "PUT", "/plataforma/abertura/porta", Some(abre("escancarada", 1, 1))).await.0,
        S::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        painel(&b, &t, "PUT", "/plataforma/abertura/porta", Some(abre("aberta", 1, 1))).await.0,
        S::NO_CONTENT
    );

    // Aberta: pede a conta do aparelho, e a conta de uma visita não serve a outra.
    let (_, v1) = fora(&b, "/abertura/comeco", json!({})).await;
    let (_, v2) = fora(&b, "/abertura/comeco", json!({})).await;
    assert_eq!((&v1["porta"], &v1["enigma"]["bits"]), (&json!("aberta"), &json!(16)));
    let n = acha_a_conta(&v1["enigma"]["sal"]);
    let f = ficha(&v1["visita"], "porta-um");
    let (_, r) = fora(&b, "/abertura/criar", f.clone()).await;
    assert_eq!(codigo(&r), "falta_a_conta");
    let (_, r) =
        fora(&b, "/abertura/criar", com(ficha(&v2["visita"], "porta-dois"), "conta", json!(n))).await;
    assert_eq!(codigo(&r), "falta_a_conta");
    let (st, r) = fora(&b, "/abertura/criar", com(f, "conta", json!(n))).await;
    assert_eq!(st, S::CREATED, "{r}");
    // Uma por dia: a segunda vai para a fila, mesmo com a página já aberta.
    let n2 = acha_a_conta(&v2["enigma"]["sal"]);
    let (st, r) =
        fora(&b, "/abertura/criar", com(ficha(&v2["visita"], "porta-dois"), "conta", json!(n2))).await;
    assert_eq!((st, codigo(&r)), (S::CONFLICT, "so_fila"));
    let pedido = json!({ "visita": v2["visita"], "nome": "Lia Prado", "telefone": "(11) 90000-0000", "clinica": "Horta Dois", "area": "nutricao", "conta": n2 });
    assert_eq!(
        codigo(&fora(&b, "/abertura/pedido", com(pedido.clone(), "conta", Value::Null)).await.1),
        "falta_a_conta"
    );
    assert_eq!(fora(&b, "/abertura/pedido", pedido.clone()).await.0, S::ACCEPTED);
    assert_eq!(fora(&b, "/abertura/pedido", pedido).await.0, S::ACCEPTED, "tocar duas vezes é um pedido só");
    let (_, v) = painel(&b, &t, "GET", "/plataforma/abertura", None).await;
    assert_eq!(v["pedidos"].as_array().unwrap().len(), 1);
    let rota = format!("/plataforma/abertura/pedidos/{}", v["pedidos"][0]["id"].as_str().unwrap());
    let (st, c) = painel(&b, &t, "POST", &format!("{rota}/aprovar"), Some(json!({}))).await;
    assert_eq!((st, &c["telefone"]), (S::CREATED, &json!("11900000000")));
    assert_eq!(
        painel(&b, &t, "POST", &format!("{rota}/recusar"), None).await.0,
        S::NOT_FOUND,
        "já respondido"
    );
    let v = comeca(&b, &c).await;
    let (st, r) = fora(&b, "/abertura/criar", ficha(&v, "porta-dois")).await;
    assert_eq!(st, S::CREATED, "aprovado entra como convidado: {r}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_rede_tem_um_tanto_por_hora(dono: PgPool) {
    let b = banca(dono).await;
    let mut l = vec![];
    for _ in 0..13 {
        l.push(fora(&b, "/abertura/comeco", json!({ "convite": "chute" })).await.0);
    }
    assert_eq!(l[11], S::UNPROCESSABLE_ENTITY);
    assert_eq!(l[12], S::TOO_MANY_REQUESTS, "{l:?}");
    let t = entra(&b).await;
    let c = convida(&b, &t, json!({})).await;
    let v = comeca(&b, &c).await;
    let mut l = vec![];
    for _ in 0..13 {
        l.push(fora(&b, "/abertura/criar", com(ficha(&v, "x"), "pin", json!("1"))).await.0);
    }
    assert_eq!((l[11], l[12]), (S::UNPROCESSABLE_ENTITY, S::TOO_MANY_REQUESTS));
    let guardado: String =
        sqlx::query_scalar("select string_agg(encode(chave, 'hex'), ' ') from abertura_contas")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert!(guardado.split(' ').all(|c| c.len() == 64), "a rede de ninguém fica escrita");
}

/// O que o papel das clínicas alcança da abertura: nada, e o vizinho não vê aceite nem bilhete.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ninguem_de_dentro_ve_a_abertura(dono: PgPool) {
    let b = banca(dono).await;
    let t = entra(&b).await;
    let c = convida(&b, &t, json!({})).await;
    let v = comeca(&b, &c).await;
    assert_eq!(fora(&b, "/abertura/criar", ficha(&v, "horta-nova")).await.0, S::CREATED);
    for sql in [
        "select 1 from abertura_convites",
        "select 1 from abertura_visitas",
        "select 1 from abertura_pedidos",
        "select 1 from abertura_porta",
        "select 1 from abertura_contas",
        "update contratos set teste_ate = null",
        "update contratos set situacao = 'ativa'",
        "insert into aceites select * from aceites",
    ] {
        let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
        assert!(sqlx::query(sql).execute(&mut *tx).await.is_err(), "{sql}");
    }
    let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
    for sql in ["select count(*) from aceites", "select count(*) from chegada_passes"] {
        let n: i64 = sqlx::query_scalar(sql).fetch_one(&mut *tx).await.unwrap();
        assert_eq!(n, 0, "{sql}");
    }
    drop(tx);
    let mut con = b.dono.acquire().await.unwrap();
    sqlx::raw_sql("set role silvea_plataforma").execute(&mut *con).await.unwrap();
    for sql in ["select 1 from aceites", "select 1 from chegada_passes", "update clinicas set slug = 'x'"] {
        assert!(sqlx::raw_sql(sql).execute(&mut *con).await.is_err(), "{sql}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_fim_do_teste_e_uma_pessoa_que_decide(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let t = entra(&b).await;
    let lumiar = b.casas[0].id;
    let c = convida(&b, &t, json!({})).await;
    let v = comeca(&b, &c).await;
    let (_, r) = fora(&b, "/abertura/criar", ficha(&v, "horta-nova")).await;
    let (_, h, _): (S, HeaderMap, Value) =
        b.pede_cru("horta-nova", None, "POST", "/entrar/chegada", Some(json!({ "passe": r["passe"] }))).await;
    let cookie = h[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_owned();
    let dentro = async |metodo: &str, rota: &str, c: Option<Value>| {
        b.pede_cru("horta-nova", Some(&cookie), metodo, rota, c).await
    };
    let um = async || painel(&b, &t, "GET", "/plataforma/abertura", None).await.1["testes"][0].clone();
    let id = um().await["id"].as_str().unwrap().to_owned();
    let muda = async |c: Value| {
        let mut c = c;
        let versao: i32 = sqlx::query_scalar("select versao from contratos where clinica_id = $1::uuid")
            .bind(&id)
            .fetch_one(&b.dono)
            .await
            .unwrap();
        c["versao"] = versao.into();
        painel(&b, &t, "POST", &format!("/plataforma/clinicas/{id}/teste"), Some(c)).await
    };
    let leitura = json!({ "faz": "leitura", "aviso": "O período de teste acabou." });
    // Longe do fim, ver a tela não conta como aviso.
    assert_eq!(dentro("POST", "/teste/visto", None).await.0, S::NO_CONTENT);
    assert_eq!(um().await["teste_aviso_em"], Value::Null);
    assert_eq!(codigo(&muda(leitura.clone()).await.1), "teste_sem_aviso", "antes do prazo");
    let empurra = async |sql: &'static str| {
        sqlx::query(sql).execute(&b.dono).await.unwrap();
    };
    empurra("update contratos set teste_ate = current_date - 2 where nasceu_em_teste").await;
    assert_eq!(codigo(&muda(leitura.clone()).await.1), "teste_sem_aviso", "venceu, mas ninguém avisou");
    // Prazo vencido não para nada: a clínica continua escrevendo.
    let nota = json!({ "pin": "4815" });
    assert_eq!(dentro("POST", "/eu/conferir", Some(nota.clone())).await.0, S::NO_CONTENT);
    assert_eq!(dentro("POST", "/teste/visto", None).await.0, S::NO_CONTENT);
    assert_eq!(codigo(&muda(leitura.clone()).await.1), "teste_sem_aviso", "avisada agora há pouco");
    empurra("update contratos set teste_aviso_em = now() - interval '4 days' where nasceu_em_teste").await;
    assert_eq!(um().await["pode_leitura"], true);
    let (st, r) = muda(leitura.clone()).await;
    assert_eq!((st, &r["teste"]["situacao"]), (S::OK, &json!("suspensa")), "{r}");
    let (st, _, v) = dentro("POST", "/eu/conferir", Some(nota.clone())).await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "clinica_suspensa"));
    assert_eq!(dentro("GET", "/equipe", None).await.0, S::OK, "ler continua");
    // Mais dias devolve a escrita, e pede aviso novo antes de qualquer outra leitura.
    let (_, r) = muda(json!({ "faz": "estender", "dias": 10 })).await;
    assert_eq!(
        (&r["teste"]["dias"], &r["teste"]["situacao"], &r["teste"]["teste_aviso_em"]),
        (&json!(10), &json!("implantacao"), &Value::Null)
    );
    assert_eq!(dentro("POST", "/eu/conferir", Some(nota)).await.0, S::NO_CONTENT);
    let (st, r) = muda(json!({ "faz": "cliente" })).await;
    assert_eq!((st, &r["teste"]), (S::OK, &Value::Null), "saiu da lista de teste");
    assert_eq!(dentro("GET", "/eu", None).await.2["teste"], Value::Null);
    assert_eq!(codigo(&muda(leitura.clone()).await.1), "sem_teste");
    // Clínica que não nasceu em teste nunca passa por aqui.
    let c = com(leitura, "versao", json!(1));
    assert_eq!(
        codigo(&painel(&b, &t, "POST", &format!("/plataforma/clinicas/{lumiar}/teste"), Some(c)).await.1),
        "sem_teste"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_plano_escolhido_no_site_e_o_que_a_clinica_recebe(dono: PgPool) {
    let b = banca(dono).await;
    let t = entra(&b).await;
    let plano = |slug: &'static str| {
        let dono = b.dono.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "select plano_id from contratos k join clinicas c on c.id = k.clinica_id where c.slug = $1",
            )
            .bind(slug)
            .fetch_one(&dono)
            .await
            .unwrap()
        }
    };
    let ids = |v: &Value| -> Vec<String> {
        v["planos"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap().to_owned()).collect()
    };
    // O que o site mostra é o que a página oferece, e a lista daqui é a de lá.
    let site: serde_json::Map<String, Value> =
        serde_json::from_str(include_str!("../../../../web/src/vitrine/no-site.json")).unwrap();
    let mut do_site: Vec<&str> = site.keys().map(String::as_str).collect();
    let mut daqui = plataforma::PLANOS_DO_SITE.to_vec();
    do_site.sort_unstable();
    daqui.sort_unstable();
    assert_eq!(do_site, daqui);

    // O convite já diz o plano: a página mostra só ele, e trocar por fora não passa.
    let c = convida(&b, &t, json!({})).await;
    let (_, v) = fora(&b, "/abertura/comeco", json!({ "convite": c["segredo"] })).await;
    assert_eq!((ids(&v), &v["plano"]), (vec!["essencial".to_owned()], &json!("essencial")));
    let f = ficha(&v["visita"], "do-convite");
    let (st, r) = fora(&b, "/abertura/criar", com(f.clone(), "plano", json!("rede"))).await;
    assert_eq!((st, codigo(&r)), (S::UNPROCESSABLE_ENTITY, "fora_do_convite"));
    assert_eq!(fora(&b, "/abertura/criar", com(f, "plano", json!("essencial"))).await.0, S::CREATED);
    assert_eq!(plano("do-convite").await, "essencial");

    // Sem convite, escolhe entre os do site. Plano combinado com uma clínica só não aparece nem se pede.
    sqlx::query(
        "insert into planos (id, nome, preco, usuarios_ate) values ('combinado', 'Combinado', 90000, 3)",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    sqlx::query(
        "update abertura_porta set porta = 'aberta', plano_id = 'clinica', por_dia = 9, teste_dias = 7",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    let (_, v) = fora(&b, "/abertura/comeco", json!({})).await;
    assert_eq!(
        (ids(&v), &v["plano"]),
        (["essencial", "clinica", "rede"].map(String::from).to_vec(), &json!("clinica"))
    );
    assert!(!v.to_string().contains("90000"), "o preço combinado com uma clínica não sai para fora: {v}");
    let f = com(ficha(&v["visita"], "da-porta"), "conta", json!(acha_a_conta(&v["enigma"]["sal"])));
    for inventado in ["combinado", "gratis", ""] {
        let (st, r) = fora(&b, "/abertura/criar", com(f.clone(), "plano", json!(inventado))).await;
        assert_eq!((st, codigo(&r)), (S::UNPROCESSABLE_ENTITY, "plano_desconhecido"), "{inventado}");
    }
    assert_eq!(fora(&b, "/abertura/criar", com(f, "plano", json!("rede"))).await.0, S::CREATED);
    assert_eq!(plano("da-porta").await, "rede");
    // Quem não disse nada fica com o da porta, como antes.
    let (_, v) = fora(&b, "/abertura/comeco", json!({})).await;
    let f = com(ficha(&v["visita"], "sem-dizer"), "conta", json!(acha_a_conta(&v["enigma"]["sal"])));
    assert_eq!(fora(&b, "/abertura/criar", f).await.0, S::CREATED);
    assert_eq!(plano("sem-dizer").await, "clinica");

    // Em fila, o plano vai com o pedido, o painel vê, e o convite de quem aprova sai com ele.
    sqlx::query("update abertura_porta set porta = 'fila'").execute(&b.dono).await.unwrap();
    for (quer, sai) in [(json!("rede"), "rede"), (Value::Null, "clinica")] {
        zera(&b).await;
        let (_, v) = fora(&b, "/abertura/comeco", json!({})).await;
        let pedido = json!({ "visita": v["visita"], "nome": "Lia Prado", "telefone": "(11) 90000-0000", "clinica": "Horta Dois",
            "area": "nutricao", "plano": quer, "conta": acha_a_conta(&v["enigma"]["sal"]) });
        let (_, r) = fora(&b, "/abertura/pedido", com(pedido.clone(), "plano", json!("combinado"))).await;
        assert_eq!(codigo(&r), "plano_desconhecido");
        assert_eq!(fora(&b, "/abertura/pedido", pedido).await.0, S::ACCEPTED);
        let (_, v) = painel(&b, &t, "GET", "/plataforma/abertura", None).await;
        assert_eq!((v["pedidos"].as_array().unwrap().len(), &v["pedidos"][0]["plano"]), (1, &quer));
        let rota =
            format!("/plataforma/abertura/pedidos/{}/aprovar", v["pedidos"][0]["id"].as_str().unwrap());
        assert_eq!(painel(&b, &t, "POST", &rota, Some(json!({}))).await.0, S::CREATED);
        let (_, v) = painel(&b, &t, "GET", "/plataforma/abertura", None).await;
        assert_eq!(v["convites"][0]["plano"], json!(sai));
    }
}

/// Os termos mudaram depois do aceite: quem cuida do sistema lê o que mudou, aceita uma vez, e fica escrito.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn termos_novos_se_aceitam_uma_vez(dono: PgPool) {
    use nucleo::Cargo::{Gerencia, Recepcao};
    let b = banca(dono).await;
    let ve = async || b.pede(0, Gerencia, "GET", "/termos", None).await.1;
    assert_eq!(ve().await["novos"], false, "quem nunca aceitou por aqui não tem o que comparar");
    let velho = |dia: &'static str| {
        sqlx::query(
            "insert into aceites (clinica_id, versao, usuario_id, texto_resumo) \
             select u.clinica_id, $1, u.id, decode(repeat('00', 32), 'hex') from usuarios u where u.cargo = 'Gerencia'",
        )
        .bind(dia)
        .execute(&b.dono)
    };
    velho("2026-01-01").await.unwrap();
    let v = ve().await;
    assert_eq!((&v["novos"], &v["versao"]), (&json!(true), &json!(comum::versao_dos_termos())));
    assert!(!v["mudou"].as_array().unwrap().is_empty() && v["partes"].as_array().unwrap().len() > 5, "{v}");
    assert_eq!(b.pede(0, Recepcao, "GET", "/termos", None).await.0, S::FORBIDDEN);
    let aceita = async |versao: &str| {
        b.pede(0, Gerencia, "POST", "/termos/aceitar", Some(json!({ "versao": versao }))).await
    };
    assert_eq!(codigo(&aceita("2026-01-01").await.1), "termos_mudaram", "não se aceita o que não se leu");
    let versao = comum::versao_dos_termos();
    assert_eq!(aceita(&versao).await.0, S::NO_CONTENT);
    assert_eq!(aceita(&versao).await.0, S::NO_CONTENT, "tocar duas vezes é um aceite só");
    assert_eq!(ve().await["novos"], false);
    assert_eq!(
        b.pede(1, Gerencia, "GET", "/termos", None).await.1["novos"],
        true,
        "a vizinha ainda não aceitou"
    );
    let n: i64 = sqlx::query_scalar("select count(*) from auditoria where acao = 'aceitou_termos'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(n, 1);
}

/// Quem abriu sozinho e chamou a segunda pessoa passa a ver o menu da equipe, sem pedir a ninguém.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_segunda_pessoa_faz_a_clinica_ter_equipe(dono: PgPool) {
    let b = banca(dono).await;
    let t = entra(&b).await;
    let c = convida(&b, &t, json!({ "plano": "clinica" })).await;
    let v = comeca(&b, &c).await;
    let (st, r) = fora(&b, "/abertura/criar", ficha(&v, "horta-nova")).await;
    assert_eq!(st, S::CREATED, "{r}");
    let passe = Some(json!({ "passe": r["passe"] }));
    let (_, h, _) = b.pede_cru("horta-nova", None, "POST", "/entrar/chegada", passe).await;
    let cookie = h[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_owned();
    let jeito = async || b.pede_cru("horta-nova", Some(&cookie), "GET", "/eu", None).await.2["jeito"].clone();
    assert_eq!(jeito().await, "sozinho");
    let nair = json!({ "nome": "Nair Coelho", "email": "nair@quintal.exemplo", "cargo": "Recepcao", "senha": "outra frase comprida" });
    let (st, _, r) = b.pede_cru("horta-nova", Some(&cookie), "POST", "/equipe", Some(nair)).await;
    assert_eq!(st, S::CREATED, "{r}");
    assert_eq!(jeito().await, "equipe");
}
