//! Prevenção, cirurgia, óbito e o mapa do pé.

#![allow(clippy::unwrap_used)]

use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::permissao::Cargo::{self, Enfermagem as E, Financeiro as F, Profissional as P, Recepcao as R};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn banca(dono: PgPool) -> Banca {
    let b = Banca::com_motor(dono, veterinaria::rotas(), veterinaria::area()).await;
    b.atende(&["veterinaria", "podologia"]).await;
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select c.id, m, 'ligado' from clinicas c, unnest('{veterinaria,internacao,cirurgia_animal,mapa_pe}'::text[]) m")
        .execute(&b.dono)
        .await
        .unwrap();
    b
}

async fn erro(b: &Banca, c: Cargo, m: &str, r: &str, v: Value) -> (u16, String) {
    let (st, v) = b.pede(0, c, m, r, Some(v)).await;
    (st.as_u16(), v["erro"]["codigo"].as_str().unwrap_or_default().to_owned())
}

/// Manda e confere que deu certo.
async fn faz(b: &Banca, c: Cargo, m: &str, r: &str, v: Value) -> Value {
    let (st, v) = b.pede(0, c, m, r, Some(v)).await;
    assert!(st.is_success(), "{m} {r}: {st} {v}");
    v
}

async fn ve(b: &Banca, c: Cargo, r: &str) -> Value {
    let (st, v) = b.pede(0, c, "GET", r, None).await;
    assert_eq!(st, S::OK, "{r}: {v}");
    v
}

/// A versão de agora: desfazer e refazer também contam.
async fn versao(b: &Banca, sql: &'static str) -> i32 {
    sqlx::query_scalar(sql).fetch_one(&b.dono).await.unwrap()
}

async fn roda(b: &Banca, sql: &'static str) -> u64 {
    sqlx::query(sql).execute(&b.dono).await.unwrap().rows_affected()
}

/// Quem atende passa a ser desta profissão: na clínica das duas, cada um só alcança a sua.
async fn vira(b: &Banca, area: &str) {
    sqlx::query("update profissionais set area = $1").bind(area).execute(&b.dono).await.unwrap();
    for c in &b.casas {
        b.app.esquece(c.id).await;
    }
}

async fn thor(b: &Banca) -> String {
    let novo = json!({ "nome": "Thor", "especie": "cao", "nascimento": "2020-05-01",
        "tutor": { "nome": "Helena Tavares", "telefone": "(19) 95555-0141" } });
    faz(b, R, "POST", "/animais", novo).await["paciente_id"].as_str().unwrap().to_owned()
}

/// O dia de hoje na clínica, mais tantos.
async fn dia(b: &Banca, mais: i32) -> String {
    sqlx::query_scalar("select to_char((now() at time zone 'America/Sao_Paulo')::date + $1, 'YYYY-MM-DD')")
        .bind(mais)
        .fetch_one(&b.dono)
        .await
        .unwrap()
}

/// Todas as rotas daqui: sem permissão, do vizinho e com o módulo desligado.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_um_no_seu_lugar(dono: PgPool) {
    let b = banca(dono).await;
    let a = thor(&b).await;
    let hoje = dia(&b, 0).await;
    let prev = json!({ "tipo": "pulgas", "produto": "Coleira Exemplo", "dado_em": hoje });
    let pe = json!({ "lado": "direito", "vista": "planta", "x": 0.5, "y": 0.2, "tipo": "calo" });
    let p = faz(&b, E, "POST", &format!("/pacientes/{a}/prevencoes"), prev.clone()).await;
    let c = faz(&b, P, "POST", &format!("/pacientes/{a}/cirurgias"), json!({ "procedimento": "Castração" }))
        .await;
    vira(&b, "podologia").await;
    let k = faz(&b, P, "POST", &format!("/pacientes/{a}/pes"), pe.clone()).await;
    let id = |v: &Value| v["id"].as_str().unwrap().to_owned();
    let (p, c, k) = (id(&p), id(&c), id(&k));
    let ponto =
        faz(&b, E, "POST", &format!("/cirurgias/{c}/linha"), json!({ "tipo": "medida", "fc": 90 })).await;
    let ponto = id(&ponto["ponto"]);
    let v = json!({ "versao": 1 });
    for (m, r, corpo, quem_nao) in [
        ("GET", format!("/pacientes/{a}/prevencoes"), Value::Null, R),
        ("POST", format!("/pacientes/{a}/prevencoes"), prev, R),
        ("DELETE", format!("/prevencoes/{p}"), v.clone(), R),
        ("GET", format!("/pacientes/{a}/cirurgias"), Value::Null, R),
        ("POST", format!("/pacientes/{a}/cirurgias"), json!({ "procedimento": "Castração" }), E),
        ("GET", format!("/cirurgias/{c}"), Value::Null, R),
        ("PATCH", format!("/cirurgias/{c}"), json!({ "versao": 1, "risco": 2 }), E),
        ("POST", format!("/cirurgias/{c}/linha"), json!({ "tipo": "medida", "fc": 90 }), R),
        ("DELETE", format!("/cirurgias/{c}/linha/{ponto}"), Value::Null, R),
        ("POST", format!("/cirurgias/{c}/encerrar"), json!({ "versao": 1, "descricao": "Feita." }), E),
        ("GET", format!("/cirurgias/{c}/papel"), Value::Null, R),
        ("POST", format!("/pacientes/{a}/obito"), json!({ "quando": hoje, "como": "natural" }), E),
        ("POST", format!("/pacientes/{a}/obito/voltar"), v, E),
        ("GET", format!("/pacientes/{a}/pes"), Value::Null, R),
        ("POST", format!("/pacientes/{a}/pes"), pe, E),
        ("PATCH", format!("/pes/{k}"), json!({ "versao": 1, "situacao": "resolvido" }), E),
    ] {
        let corpo = Some(corpo).filter(|c| !c.is_null());
        vira(&b, if r.contains("/pes") { "podologia" } else { "veterinaria" }).await;
        assert_eq!(b.pede(0, quem_nao, m, &r, corpo.clone()).await.0, S::FORBIDDEN, "{m} {r}");
        let (st, v) = b.pede(1, P, m, &r, corpo.clone()).await;
        // Encerrar pergunta antes quem é a pessoa, e o conselho dela não diz nada da cirurgia.
        assert_eq!(st, S::NOT_FOUND, "vizinho {m} {r}: {v}");
    }
    sqlx::query("update usuarios set permissoes_menos = 8 where cargo = 'Financeiro'")
        .execute(&b.dono)
        .await
        .unwrap();
    vira(&b, "veterinaria").await;
    assert_eq!(b.pede(0, F, "GET", "/prevencoes/vencendo", None).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(0, R, "GET", "/cirurgias", None).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(1, P, "GET", "/cirurgias", None).await.1["itens"], json!([]));
    assert_eq!(b.pede(1, P, "GET", "/prevencoes/vencendo", None).await.1["itens"], json!([]));
    // O mesmo id na clínica ao lado é outra coisa, e o ponto de uma cirurgia não se lê por outra.
    let meu = faz(
        &b,
        P,
        "POST",
        &format!("/pacientes/{a}/cirurgias"),
        json!({ "procedimento": "Limpeza de dente" }),
    )
    .await;
    let outra = format!("/cirurgias/{}/linha", id(&meu));
    assert_eq!(erro(&b, E, "POST", &outra, json!({ "id": ponto, "tipo": "medida", "fc": 70 })).await.0, 404);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_o_modulo_nao_abre(dono: PgPool) {
    let b = Banca::com_motor(dono, veterinaria::rotas(), veterinaria::area()).await;
    let a = b.casas[0].paciente;
    for r in [
        format!("/pacientes/{a}/prevencoes"),
        "/prevencoes/vencendo".into(),
        "/cirurgias".into(),
        "/cirurgias/usados".into(),
        format!("/pacientes/{a}/pes"),
    ] {
        assert_eq!(b.pede(0, P, "GET", &r, None).await.0, S::FORBIDDEN, "{r}");
    }
    let morreu = json!({ "quando": "2026-01-01", "como": "natural" });
    assert_eq!(
        erro(&b, P, "POST", &format!("/pacientes/{a}/obito"), morreu).await,
        (403, "modulo_desligado".into())
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn prevencao_vence_e_chama_o_tutor(dono: PgPool) {
    let b = banca(dono).await;
    let a = thor(&b).await;
    let r = format!("/pacientes/{a}/prevencoes");
    let (hoje, logo, longe) = (dia(&b, 0).await, dia(&b, 10).await, dia(&b, 90).await);
    let nova = |tipo: &str, produto: &str, em: &str, proxima: Value| json!({ "tipo": tipo, "produto": produto, "dado_em": em, "peso_kg": 33.6, "proxima_em": proxima });
    let certa = nova("vermifugo", " Vermífugo   Exemplo ", &hoje, json!(logo));
    b.vai_e_volta(E, "POST", &r, certa.clone()).await;
    for (campo, valor, codigo) in [
        ("tipo", json!("banho"), "tipo_invalido"),
        ("dado_em", json!(logo), "data_futura"),
        ("dado_em", json!("1800-01-01"), "data_invalida"),
        ("proxima_em", json!(hoje), "proxima_antes"),
        ("peso_kg", json!(0), "peso_invalido"),
        ("produto", json!(" "), "texto_invalido"),
    ] {
        let mut v = certa.clone();
        v[campo] = valor;
        assert_eq!(erro(&b, P, "POST", &r, v).await, (422, codigo.into()), "{campo}");
    }
    let mut com_id = certa.clone();
    com_id["id"] = json!(Uuid::now_v7());
    let p = faz(&b, E, "POST", &r, com_id.clone()).await;
    assert_eq!(
        (&p["produto"], &p["peso_kg"], &p["por"], &p["pode_apagar"], &p["em_casa"]),
        (&json!("Vermífugo Exemplo"), &json!(33.6), &json!("Enfermagem"), &json!(true), &json!(false))
    );
    let (st, de_novo) = b.pede(0, E, "POST", &r, Some(com_id)).await;
    assert_eq!((st, &de_novo["id"]), (S::OK, &p["id"]));
    assert_eq!(ve(&b, P, &r).await["itens"].as_array().unwrap().len(), 1);

    let v = ve(&b, R, "/prevencoes/vencendo").await;
    let um = &v["itens"][0];
    assert_eq!(
        (&um["paciente"]["nome"], &um["tutor"]["nome"], &um["telefone"], &um["atrasada"]),
        (&json!("Thor"), &json!("Helena Tavares"), &json!("(19) 95555-0141"), &json!(false))
    );
    assert!(um["mensagem"].as_str().unwrap().starts_with("Olá, Helena. A próxima vez de vermífugo"), "{um}");
    assert_eq!(ve(&b, R, &format!("/prevencoes/vencendo?ate={hoje}")).await["itens"], json!([]));
    // Coleira de outro produto é outra coisa; o mesmo tipo depois tira da lista.
    faz(&b, E, "POST", &r, nova("outro", "Coleira A", &dia(&b, -30).await, json!(logo))).await;
    faz(&b, E, "POST", &r, nova("outro", "Escova B", &hoje, Value::Null)).await;
    assert_eq!(ve(&b, R, "/prevencoes/vencendo").await["itens"].as_array().unwrap().len(), 2);
    faz(&b, E, "POST", &r, nova("vermifugo", "Outro vermífugo", &hoje, json!(longe))).await;
    assert_eq!(ve(&b, R, "/prevencoes/vencendo").await["itens"].as_array().unwrap().len(), 1);

    let apaga = format!("/prevencoes/{}", p["id"].as_str().unwrap());
    assert_eq!(erro(&b, E, "DELETE", &apaga, json!({ "versao": 2 })).await, (409, "versao_antiga".into()));
    b.vai_e_volta(E, "DELETE", &apaga, json!({ "versao": 1 })).await;
    roda(&b, "update prevencoes set criada_em = now() - interval '2 days'").await;
    let v =
        versao(&b, "select versao from prevencoes where tipo = 'vermifugo' order by criada_em, id limit 1")
            .await;
    assert_eq!(erro(&b, E, "DELETE", &apaga, json!({ "versao": v })).await, (409, "passou_o_dia".into()));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cirurgia_do_preparo_ao_papel(dono: PgPool) {
    let b = banca(dono).await;
    let a = thor(&b).await;
    let nova = json!({ "id": Uuid::now_v7(), "procedimento": " Castração ", "risco": 2, "equipe": [{ "papel": "anestesia", "nome": "Ciro Paz" }] });
    let todas = format!("/pacientes/{a}/cirurgias");
    b.vai_e_volta(P, "POST", &todas, json!({ "procedimento": "Castração" })).await;
    let c = faz(&b, P, "POST", &todas, nova.clone()).await;
    assert_eq!(
        (&c["procedimento"], &c["situacao"], &c["paciente"]["tutor"]["nome"], &c["pontos"], &c["linha"]),
        (&json!("Castração"), &json!("preparo"), &json!("Helena Tavares"), &json!(0), &json!([]))
    );
    assert_eq!(c["roteiro"].as_array().unwrap().len(), 3);
    assert_eq!(b.pede(0, P, "POST", &todas, Some(nova)).await.0, S::OK, "o mesmo envio de novo");
    let r = format!("/cirurgias/{}", c["id"].as_str().unwrap());
    let linha = format!("{r}/linha");
    for (m, v, codigo) in [
        ("PATCH", json!({ "versao": 1, "risco": 6 }), "risco_invalido"),
        (
            "PATCH",
            json!({ "versao": 1, "equipe": [{ "papel": "chefe", "nome": "Ciro" }] }),
            "equipe_invalida",
        ),
        ("PATCH", json!({ "versao": 1, "checagem": { "antes": ["contagem"] } }), "checagem_invalida"),
        ("PATCH", json!({ "versao": 1, "situacao": "encerrada" }), "situacao_invalida"),
        ("POST", json!({ "tipo": "medida" }), "ponto_vazio"),
        ("POST", json!({ "tipo": "medida", "spo2": 101 }), "medida_invalida"),
        ("POST", json!({ "tipo": "medida", "fc": 90, "ha_s": 7201 }), "fora_da_faixa"),
        ("POST", json!({ "tipo": "medida", "fc": 90, "ha_s": -1 }), "fora_da_faixa"),
    ] {
        let rota = if m == "POST" { &linha } else { &r };
        assert_eq!(erro(&b, P, m, rota, v).await, (422, codigo.into()));
    }
    assert_eq!(
        erro(&b, E, "PATCH", &r, json!({ "versao": 1, "situacao": "recuperacao" })).await,
        (409, "fora_de_ordem".into())
    );
    b.vai_e_volta(E, "PATCH", &r, json!({ "versao": 1, "situacao": "andando" })).await;
    let v = versao(&b, "select versao from cirurgias").await;
    let c = faz(&b, E, "PATCH", &r, json!({ "versao": v, "situacao": "andando", "checagem": { "antes": ["jejum", "certo"], "pausa": ["equipe"] } })).await;
    assert!(c["comecou_em"].is_string());
    assert_eq!(c["checagem"], json!({ "antes": ["certo", "jejum"], "pausa": ["equipe"], "fim": [] }));
    assert_eq!(
        erro(&b, P, "PATCH", &r, json!({ "versao": 1, "risco": 3 })).await,
        (409, "versao_antiga".into())
    );

    // O ponto: o mesmo toque conta uma, e a versão da cirurgia não anda.
    b.vai_e_volta(
        E,
        "POST",
        &linha,
        json!({ "tipo": "remedio", "remedio": "Remédio Exemplo", "dose": "0,5 ml" }),
    )
    .await;
    let toque = json!({ "id": Uuid::now_v7(), "tipo": "medida", "fc": 120, "temp": 38.44 });
    let p = faz(&b, E, "POST", &linha, toque.clone()).await;
    assert_eq!(
        (&p["ponto"]["temp"], &p["ponto"]["pode_tirar"], &p["versao"]),
        (&json!(38.4), &json!(true), &c["versao"])
    );
    let (st, igual) = b.pede(0, E, "POST", &linha, Some(toque)).await;
    assert_eq!((st, &igual["ponto"]["quando"]), (S::OK, &p["ponto"]["quando"]));
    faz(&b, E, "POST", &linha, json!({ "tipo": "medida", "fc": 96, "fr": 20 })).await;
    faz(&b, E, "POST", &linha, json!({ "tipo": "evento", "nota": "Mudou de lado" })).await;
    faz(
        &b,
        E,
        "POST",
        &linha,
        json!({ "tipo": "remedio", "remedio": "Analgésico Exemplo", "dose": "0,3 ml" }),
    )
    .await;

    let tira = format!("{linha}/{}", p["ponto"]["id"].as_str().unwrap());
    assert_eq!(erro(&b, P, "DELETE", &tira, json!({})).await, (409, "ponto_de_outro".into()));
    b.vai_e_volta(E, "DELETE", &tira, json!({})).await;
    // Quem já tem ponto não some pelo desfazer.
    let criou: Uuid =
        sqlx::query_scalar("select id from passos where acao = 'criou_cirurgia' order by id desc limit 1")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    let previa = b.pede(0, P, "GET", &format!("/passos/{criou}/desfazer"), None).await.1;
    assert_eq!(previa["pode"], json!(false), "{previa}");

    // Hoje mostra, amanhã não.
    assert_eq!(ve(&b, P, "/cirurgias").await["itens"][0]["pontos"], json!(4));
    assert_eq!(ve(&b, P, &format!("/cirurgias?dia={}", dia(&b, 1).await)).await["itens"], json!([]));
    assert_eq!(ve(&b, P, "/cirurgias?situacao=preparo").await["itens"], json!([]));

    // Com o rascunho, o papel sai do mesmo jeito.
    let papel = format!("{r}/papel");
    let (st, t) = b.papel(0, P, &papel).await;
    assert_eq!(st, S::OK, "{t}");
    let fim = json!({ "versao": c["versao"], "descricao": "Sem intercorrência." });
    roda(&b, "update profissionais set conselho = null").await;
    assert_eq!(
        erro(&b, P, "POST", &format!("{r}/encerrar"), fim.clone()).await,
        (409, "sem_conselho".into())
    );
    roda(&b, "update profissionais set conselho = 'CRMV 12345 SP'").await;
    assert_eq!(
        erro(&b, P, "POST", &format!("{r}/encerrar"), json!({ "versao": c["versao"] })).await,
        (422, "falta_descricao".into())
    );
    let c = faz(&b, P, "POST", &format!("{r}/encerrar"), fim).await;
    assert_eq!((&c["situacao"], &c["encerrada"]["conselho"]), (&json!("encerrada"), &json!("CRMV 12345 SP")));
    assert!(c["terminou_em"].is_string() && c["linha"][0]["pode_tirar"] == json!(false));
    for (m, rota, v) in [
        ("PATCH", &r, json!({ "versao": c["versao"], "descricao": "Outra" })),
        ("POST", &linha, json!({ "tipo": "medida", "fc": 80 })),
        ("DELETE", &tira, json!({})),
    ] {
        assert_eq!(erro(&b, E, m, rota, v.clone()).await.0, if m == "PATCH" { 403 } else { 409 }, "{m}");
        assert_eq!(erro(&b, P, m, rota, v).await, (409, "cirurgia_encerrada".into()), "{m}");
    }
    // Nem por fora da rota.
    assert!(sqlx::query("update cirurgias set descricao = 'x'").execute(&b.dono).await.is_err());
    assert!(sqlx::query("delete from cirurgia_linha").execute(&b.dono).await.is_err());
    let (st, t) = b.papel(0, P, &papel).await;
    assert_eq!(st, S::OK, "{t}");
    for x in [
        "Castração",
        "Helena Tavares",
        "Remédios",
        "Analgésico Exemplo",
        "Mudou de lado",
        "Sem intercorrência",
    ] {
        assert!(t.contains(x), "falta {x}: {t}");
    }
}

/// O que foi medido sem internet entra na hora em que foi medido, e o prazo de tirar conta da chegada.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ponto_que_esperou_a_internet(dono: PgPool) {
    let b = banca(dono).await;
    let a = thor(&b).await;
    let c = faz(&b, P, "POST", &format!("/pacientes/{a}/cirurgias"), json!({ "procedimento": "Castração" }))
        .await;
    let r = format!("/cirurgias/{}", c["id"].as_str().unwrap());
    faz(&b, E, "PATCH", &r, json!({ "versao": 1, "situacao": "andando" })).await;
    roda(&b, "update cirurgias set criada_em = now() - interval '90 minutes', comecou_em = now() - interval '60 minutes'").await;
    let id = Uuid::now_v7();
    let ponto = |id: Uuid, ha: i64| json!({ "id": id, "tipo": "medida", "fc": 100, "ha_s": ha });
    let p = faz(&b, E, "POST", &format!("{r}/linha"), ponto(id, 1800)).await;
    assert_eq!(p["ponto"]["pode_tirar"], json!(true), "chegou agora: {p}");
    let mede = "select round(extract(epoch from chegou_em - quando))::int from cirurgia_linha where id = $1";
    let quanto =
        async |id: Uuid| -> i32 { sqlx::query_scalar(mede).bind(id).fetch_one(&b.dono).await.unwrap() };
    assert_eq!(quanto(id).await, 1800);
    // Repetido depois, com a espera maior, a hora é a do primeiro.
    let (st, de_novo) = b.pede(0, E, "POST", &format!("{r}/linha"), Some(ponto(id, 1900))).await;
    assert_eq!((st, &de_novo["ponto"]["quando"]), (S::OK, &p["ponto"]["quando"]));
    // Nunca antes de a cirurgia começar.
    let cedo = Uuid::now_v7();
    faz(&b, E, "POST", &format!("{r}/linha"), ponto(cedo, 7200)).await;
    assert!((3600..3630).contains(&quanto(cedo).await));
    // A linha sai na ordem do que foi medido, e não do que chegou.
    let l = ve(&b, P, &r).await["linha"].clone();
    assert_eq!((&l[0]["id"], &l[1]["id"]), (&json!(cedo), &json!(id)));
    // Medido há meia hora e chegado agora: dá para tirar. Chegado há 16 minutos, não.
    let tira = |id: Uuid| format!("{r}/linha/{id}");
    assert_eq!(b.pede(0, E, "DELETE", &tira(id), None).await.0, S::NO_CONTENT);
    roda(&b, "update cirurgia_linha set quando = now() - interval '20 minutes', chegou_em = now() - interval '16 minutes'").await;
    assert_eq!(erro(&b, E, "DELETE", &tira(cedo), json!({})).await, (409, "ponto_antigo".into()));
}

/// Dois horários, um lugar na espera, uma internação e um recado por mandar.
async fn cheia(b: &Banca, a: &str) {
    let tipo = Uuid::now_v7();
    for sql in [
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) select $1, $4, 'Consulta', 30 \
         where $2::uuid is not null and $3::uuid is not null and $5::uuid is not null",
        "insert into compromissos (clinica_id, id, profissional_id, tipo_id, paciente_id, inicio, fim, situacao, criado_por) \
         select $1, gen_random_uuid(), $3, $4, $2::uuid, now() + h * interval '1 day', now() + h * interval '1 day' + interval '30 minutes', \
             case h when 2 then 'marcado' else 'confirmado' end, $5 from generate_series(2, 3) h",
        "insert into internacoes (clinica_id, id, paciente_id, box, motivo, por) \
         select $1, gen_random_uuid(), $2::uuid, 'Box 1', 'Observação', $5 where $3::uuid is not null and $4::uuid is not null",
        "insert into espera (clinica_id, id, paciente_id, tipo_id) \
         select $1, gen_random_uuid(), $2::uuid, $4 where $3::uuid is not null and $5::uuid is not null",
    ] {
        sqlx::query(sql)
            .bind(b.casas[0].id)
            .bind(a)
            .bind(b.casas[0].profissional)
            .bind(tipo)
            .bind(b.casas[0].pessoas[&P].id)
            .execute(&b.dono)
            .await
            .unwrap();
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn obito_fecha_a_ficha_e_volta_se_foi_engano(dono: PgPool) {
    let b = banca(dono).await;
    let a = thor(&b).await;
    cheia(&b, &a).await;
    let (hoje, amanha) = (dia(&b, 0).await, dia(&b, 1).await);
    let prev = format!("/pacientes/{a}/prevencoes");
    let vermifugo =
        json!({ "tipo": "vermifugo", "produto": "Exemplo", "dado_em": hoje, "proxima_em": amanha });
    faz(&b, E, "POST", &prev, vermifugo.clone()).await;
    let r = format!("/pacientes/{a}/obito");
    let obito =
        |quando: &str| json!({ "quando": quando, "como": "eutanasia", "nota": "Com o tutor ao lado." });
    for (v, codigo) in [
        (obito(&amanha), "data_futura"),
        (obito("2019-01-01"), "data_invalida"),
        (json!({ "quando": hoje, "como": "sumiu" }), "como_invalido"),
    ] {
        assert_eq!(erro(&b, P, "POST", &r, v).await, (422, codigo.into()));
    }
    // O desfazer do passo traz tudo de volta, a alta e a espera também.
    b.vai_e_volta(P, "POST", &r, obito(&hoje)).await;

    let f = faz(&b, P, "POST", &r, obito(&hoje)).await;
    assert_eq!(
        (f["desmarcados"].as_array().unwrap().len(), &f["alta"], &f["obito"]["como"]),
        (2, &json!(true), &json!("eutanasia"))
    );
    assert_eq!(erro(&b, P, "POST", &r, obito(&hoje)).await, (409, "ja_registrado".into()));
    let ficha = format!("/pacientes/{a}/animal");
    assert_eq!(ve(&b, P, &ficha).await["obito"]["nota"], json!("Com o tutor ao lado."));
    assert_eq!(ve(&b, R, &ficha).await["obito"]["nota"], Value::Null, "a nota é do prontuário");
    let na_lista = &ve(&b, R, &format!("/animais?ids={a}")).await["itens"][0]["obito"].clone();
    assert_eq!(na_lista, &json!({ "quando": hoje, "como": "eutanasia" }));
    assert_eq!(
        ve(&b, R, "/tutores?busca=helena").await["itens"][0]["animais"][0]["obito"]["quando"],
        json!(hoje)
    );
    // Ninguém chama o tutor, e nada novo entra.
    assert_eq!(ve(&b, R, "/prevencoes/vencendo").await["itens"], json!([]));
    assert_eq!(erro(&b, E, "POST", &prev, vermifugo.clone()).await, (409, "paciente_faleceu".into()));
    assert_eq!(
        erro(&b, P, "POST", &format!("/pacientes/{a}/cirurgias"), json!({ "procedimento": "Castração" }))
            .await,
        (409, "paciente_faleceu".into())
    );
    assert!(sqlx::query("update compromissos set situacao = 'marcado'").execute(&b.dono).await.is_err());

    // Um dos dois horários já é de outra pessoa: o que está livre volta, e o outro a tela mostra.
    let ocupa = "insert into compromissos (clinica_id, id, profissional_id, tipo_id, paciente_id, inicio, fim, situacao, criado_por) \
                 select clinica_id, gen_random_uuid(), profissional_id, tipo_id, $1, inicio, fim, 'marcado', criado_por from compromissos order by inicio limit 1";
    sqlx::query(ocupa).bind(b.casas[0].paciente).execute(&b.dono).await.unwrap();
    let passo: Uuid =
        sqlx::query_scalar("select id from passos where acao = 'registrou_obito' order by id desc limit 1")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    let previa = b.pede(0, P, "GET", &format!("/passos/{passo}/desfazer"), None).await.1;
    assert_eq!(previa["pode"], json!(false));
    assert!(previa.to_string().contains("Volte pela ficha"), "{previa}");
    let volta = format!("{r}/voltar");
    assert_eq!(erro(&b, P, "POST", &volta, json!({ "versao": 9 })).await, (409, "versao_antiga".into()));
    b.vai_e_volta(P, "POST", &volta, json!({ "versao": 1 })).await;
    let v = versao(&b, "select versao from obitos").await;
    let v = faz(&b, P, "POST", &volta, json!({ "versao": v })).await;
    assert_eq!(
        (v["voltaram"].as_array().unwrap().len(), v["nao_voltaram"].as_array().unwrap().len()),
        (1, 1),
        "{v}"
    );
    assert_eq!(ve(&b, P, &ficha).await["obito"], Value::Null);
    assert_eq!(ve(&b, R, "/prevencoes/vencendo").await["itens"].as_array().unwrap().len(), 1);
    assert_eq!(erro(&b, P, "POST", &volta, json!({ "versao": 1 })).await.0, 404);
    let mut outra = vermifugo;
    outra["outra"] = json!(true);
    faz(&b, E, "POST", &prev, outra).await;
}

/// O que a casa mais anota vira botão na tela: só o nome, e só o desta clínica.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn usados_sao_so_nomes(dono: PgPool) {
    let b = banca(dono).await;
    let a = thor(&b).await;
    let usados = "/cirurgias/usados";
    assert_eq!(ve(&b, P, usados).await, json!({ "remedios": [], "eventos": [] }));
    assert_eq!(b.pede(0, R, "GET", usados, None).await.0, S::FORBIDDEN);
    for n in 0..2 {
        let c =
            faz(&b, P, "POST", &format!("/pacientes/{a}/cirurgias"), json!({ "procedimento": "Castração" }))
                .await;
        let linha = format!("/cirurgias/{}/linha", c["id"].as_str().unwrap());
        for p in [
            json!({ "tipo": "remedio", "remedio": if n == 0 { "Analgesico Exemplo" } else { "Analgésico Exemplo" }, "dose": "0,3 ml" }),
            json!({ "tipo": "evento", "nota": "Tubo no lugar" }),
            json!({ "tipo": "evento", "nota": format!("Helena ligou {n}") }),
        ] {
            faz(&b, E, "POST", &linha, p).await;
        }
        if n == 1 {
            faz(&b, E, "POST", &linha, json!({ "tipo": "remedio", "remedio": "Sedativo Exemplo" })).await;
        }
    }
    let lidos = "select count(distinct (usuario_id, alvo_id)) from auditoria where acao = 'leu_prontuario'";
    let antes: i64 = sqlx::query_scalar(lidos).fetch_one(&b.dono).await.unwrap();
    assert_eq!(
        ve(&b, P, usados).await,
        json!({ "remedios": ["Analgésico Exemplo", "Sedativo Exemplo"], "eventos": ["Tubo no lugar"] }),
        "o evento de uma cirurgia só pode ter nome de gente"
    );
    let depois: i64 = sqlx::query_scalar(lidos).fetch_one(&b.dono).await.unwrap();
    assert_eq!(antes, depois);
    assert_eq!(b.pede(1, P, "GET", usados, None).await.1, json!({ "remedios": [], "eventos": [] }));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn achado_no_pe(dono: PgPool) {
    let b = banca(dono).await;
    vira(&b, "podologia").await;
    let r = format!("/pacientes/{}/pes", b.casas[0].paciente);
    let novo = json!({ "lado": "esquerdo", "vista": "planta", "x": 0.42, "y": 0.9, "tipo": "fissura", "tamanho_mm": 12, "nota": " Calcanhar " });
    b.vai_e_volta(P, "POST", &r, novo.clone()).await;
    for (campo, valor) in [
        ("lado", json!("meio")),
        ("vista", json!("lado")),
        ("x", json!(1.2)),
        ("tipo", json!("gota")),
        ("tamanho_mm", json!(0)),
    ] {
        let mut v = novo.clone();
        v[campo] = valor;
        assert_eq!(erro(&b, P, "POST", &r, v).await, (422, "achado_invalido".into()), "{campo}");
    }
    let mut com_id = novo.clone();
    com_id["id"] = json!(Uuid::now_v7());
    let a = faz(&b, P, "POST", &r, com_id.clone()).await;
    assert_eq!(
        (&a["nota"], &a["situacao"], &a["pode_mudar"]),
        (&json!("Calcanhar"), &json!("aberto"), &json!(true))
    );
    assert_eq!(b.pede(0, P, "POST", &r, Some(com_id)).await.0, S::OK);
    let mut de_outro = novo.clone();
    de_outro["atendimento_id"] = json!(Uuid::now_v7());
    assert_eq!(erro(&b, P, "POST", &r, de_outro).await.0, 404);

    let um = format!("/pes/{}", a["id"].as_str().unwrap());
    b.vai_e_volta(P, "PATCH", &um, json!({ "versao": 1, "tamanho_mm": 8, "nota": null })).await;
    roda(&b, "alter table pes_achados disable trigger user").await;
    roda(&b, "update pes_achados set criada_em = now() - interval '3 days'").await;
    roda(&b, "alter table pes_achados enable trigger user").await;
    let v = async || versao(&b, "select versao from pes_achados").await;
    assert_eq!(
        erro(&b, P, "PATCH", &um, json!({ "versao": v().await, "tamanho_mm": 8 })).await,
        (409, "passou_um_dia".into())
    );
    // Dizer que sarou vale em qualquer dia.
    b.vai_e_volta(P, "PATCH", &um, json!({ "versao": v().await, "situacao": "resolvido" })).await;
    let v = faz(&b, P, "PATCH", &um, json!({ "versao": v().await, "situacao": "resolvido" })).await;
    assert!(v["resolvido_em"].is_string() && v["pode_mudar"] == json!(false), "{v}");
    assert_eq!(
        erro(&b, P, "PATCH", &um, json!({ "versao": 1, "situacao": "aberto" })).await,
        (409, "versao_antiga".into())
    );
    faz(&b, P, "POST", &r, novo).await;
    let l = ve(&b, E, &r).await;
    assert_eq!(
        (&l["itens"][0]["situacao"], &l["itens"][1]["situacao"]),
        (&json!("aberto"), &json!("resolvido"))
    );
}

/// O que foi escrito na ficha errada sai do desenho do pé, como o atendimento sai da linha do tempo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn achado_do_prontuario_errado_sai_do_pe(dono: PgPool) {
    let b = banca(dono).await;
    vira(&b, "podologia").await;
    let (c, p, a) = (&b.casas[0], b.casas[0].paciente, Uuid::now_v7());
    sqlx::query(
        "insert into atendimentos (clinica_id, id, paciente_id, profissional_id, texto) values ($1, $2, $3, $4, 'Texto')",
    )
    .bind(c.id)
    .bind(a)
    .bind(p)
    .bind(c.profissional)
    .execute(&b.dono)
    .await
    .unwrap();
    let r = format!("/pacientes/{p}/pes");
    let achado = json!({ "lado": "direito", "vista": "planta", "x": 0.5, "y": 0.2, "tipo": "ferida", "atendimento_id": a });
    faz(&b, P, "POST", &r, achado).await;
    assert_eq!(ve(&b, E, &r).await["itens"].as_array().unwrap().len(), 1);
    sqlx::query(
        "update atendimentos set situacao = 'encerrado', encerrado_em = now(), encerrado_por = $2, resumo_hash = '\\x00', \
             enganado_em = now(), enganado_por = $2, enganado_motivo = 'Era de outra pessoa' where id = $1",
    )
    .bind(a)
    .bind(c.pessoas[&P].id)
    .execute(&b.dono)
    .await
    .unwrap();
    assert_eq!(ve(&b, E, &r).await["itens"], json!([]));
}

/// O peso e os sinais se comparam com a espécie e com o último peso. O estranho pergunta, o que não existe não entra.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn numero_estranho_pergunta_e_impossivel_nao_entra(dono: PgPool) {
    let b = banca(dono).await;
    let a = thor(&b).await;
    let r = format!("/pacientes/{a}/prevencoes");
    let hoje = dia(&b, 0).await;
    let nova = |peso: f64| json!({ "tipo": "vermifugo", "produto": "Vermífugo Exemplo", "dado_em": hoje, "peso_kg": peso });
    assert_eq!(erro(&b, E, "POST", &r, nova(336.0)).await, (422, "medida_impossivel".into()));
    let mut certo = nova(336.0);
    certo["conferido"] = json!(true);
    assert_eq!(erro(&b, E, "POST", &r, certo).await.0, 422, "confirmar não cria um cão de 336 kg");
    let mut grande = nova(99.0);
    assert_eq!(erro(&b, E, "POST", &r, grande.clone()).await, (409, "confira_medida".into()));
    grande["conferido"] = json!(true);
    faz(&b, E, "POST", &r, grande).await;

    let c = faz(&b, P, "POST", &format!("/pacientes/{a}/cirurgias"), json!({ "procedimento": "Castração" }))
        .await;
    let rota = format!("/cirurgias/{}", c["id"].as_str().unwrap());
    assert_eq!(ve(&b, E, &rota).await["faixas"]["fc"]["max"], json!(400.0));
    let linha = format!("{rota}/linha");
    let ponto = |fc: i32, certo: bool| json!({ "tipo": "medida", "fc": fc, "conferido": certo });
    assert_eq!(erro(&b, E, "POST", &linha, ponto(999, true)).await.0, 422);
    assert_eq!(erro(&b, E, "POST", &linha, ponto(300, false)).await, (409, "confira_medida".into()));
    faz(&b, E, "POST", &linha, ponto(300, true)).await;
    faz(&b, E, "POST", &linha, ponto(0, false)).await;
}

/// "Foi pesado hoje" só se marca com o peso de hoje na ficha.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn foi_pesado_hoje_pede_o_peso(dono: PgPool) {
    let b = banca(dono).await;
    let a = thor(&b).await;
    let c = faz(&b, P, "POST", &format!("/pacientes/{a}/cirurgias"), json!({ "procedimento": "Castração" }))
        .await;
    let r = format!("/cirurgias/{}", c["id"].as_str().unwrap());
    let marca = json!({ "versao": 1, "checagem": { "antes": ["jejum", "peso"] } });
    assert_eq!(erro(&b, E, "PATCH", &r, marca.clone()).await, (409, "falta_o_peso".into()));
    let pesa = |ha: &'static str| {
        let b = &b;
        let a = a.clone();
        async move {
            sqlx::query(
                "insert into avaliacoes (clinica_id, id, paciente_id, ficha, quando, valores, feita_por) \
                 select clinica_id, gen_random_uuid(), $1::uuid, 'sinais_animal', now() - $2::interval, '{\"peso\": 33.6}', id \
                 from usuarios where clinica_id = $3 limit 1",
            )
            .bind(a)
            .bind(ha)
            .bind(b.casas[0].id)
            .execute(&b.dono)
            .await
            .unwrap();
        }
    };
    pesa("3 days").await;
    assert_eq!(erro(&b, E, "PATCH", &r, marca.clone()).await.0, 409, "o de três dias atrás não é o de hoje");
    pesa("1 hour").await;
    let c = faz(&b, E, "PATCH", &r, marca).await;
    assert_eq!(c["checagem"]["antes"], json!(["jejum", "peso"]));
    // Desmarcar o resto não pergunta de novo.
    roda(&b, "delete from avaliacoes").await;
    faz(&b, E, "PATCH", &r, json!({ "versao": c["versao"], "checagem": { "antes": ["peso"] } })).await;
}

/// Nada se dá antes de nascer, e a mesma dose no mesmo dia pergunta se é outra.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn prevencao_nao_repete_nem_vem_antes_de_nascer(dono: PgPool) {
    let b = banca(dono).await;
    let a = thor(&b).await;
    let r = format!("/pacientes/{a}/prevencoes");
    let nova = |produto: &str, em: &str| json!({ "id": Uuid::now_v7(), "tipo": "pulgas", "produto": produto, "dado_em": em });
    assert_eq!(
        erro(&b, E, "POST", &r, nova("Coleira", "2020-04-30")).await,
        (422, "antes_do_nascimento".into())
    );
    faz(&b, E, "POST", &r, nova("Coleira", "2020-05-01")).await;
    let hoje = dia(&b, 0).await;
    let uma = nova("Coleira", &hoje);
    faz(&b, E, "POST", &r, uma.clone()).await;
    faz(&b, E, "POST", &r, uma).await;
    let mut outra = nova("COLEIRA", &hoje);
    let (st, v) = b.pede(0, P, "POST", &r, Some(outra.clone())).await;
    assert_eq!((st.as_u16(), &v["erro"]["codigo"]), (409, &json!("ja_anotada")), "{v}");
    assert!(v["erro"]["mensagem"].as_str().unwrap().contains("anotado por Enfermagem"), "{v}");
    outra["outra"] = json!(true);
    faz(&b, P, "POST", &r, outra).await;
    assert_eq!(ve(&b, P, &r).await["itens"].as_array().unwrap().len(), 3);
}
