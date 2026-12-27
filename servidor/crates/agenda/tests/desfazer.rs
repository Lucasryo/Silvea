#![allow(clippy::unwrap_used)]
mod comum;

use axum::http::StatusCode;
use comum::{Palco, codigo, com, daqui, palco};
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Um dia que ainda não chegou, para o desfazer não dizer que passou.
fn amanha(hora: u8) -> String {
    let d = (time::OffsetDateTime::now_utc() + time::Duration::DAY).date();
    format!("{}-{:02}-{:02}T{hora:02}:00:00Z", d.year(), u8::from(d.month()), d.day())
}

fn rota(c: &Value, fim: &str) -> String {
    format!("/agenda/compromissos/{}{fim}", c["id"].as_str().unwrap())
}

async fn previa(p: &Palco, quem: Cargo, passo: Uuid) -> Value {
    let (st, v) = p.b.pede(0, quem, "GET", &format!("/passos/{passo}/desfazer"), None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    v
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_acao_da_agenda_vai_volta_e_vai_de_novo(dono: PgPool) {
    use Cargo::{Gerencia, Recepcao};
    let p = palco(dono).await;
    p.meio_dia().await;
    let casa = &p.b.casas[0];
    liga(&p, "painel_chamada").await;
    let (_, v) =
        p.b.vai_e_volta(
            Recepcao,
            "POST",
            "/agenda/compromissos",
            com(p.pedido(&amanha(13)), json!({ "id": novo_id() })),
        )
        .await;
    assert!(v["volta"][0].as_str().unwrap().starts_with("O horário de Nair Coelho em "), "{v}");
    assert_eq!((&v["titulo"], &v["peso"]), (&json!("Horário marcado, Nair Coelho"), &json!("leve")));

    let c = p.marcado(&amanha(13)).await;
    for (corpo, frase) in [
        (json!({ "inicio": amanha(14) }), "volta para"),
        (json!({ "profissional_id": p.davi }), "com Dra. Marina"),
        (json!({ "sala_id": null }), "A sala de Nair Coelho volta de nada para Consultório 1."),
        (json!({ "duracao_min": 60 }), "duração de antes"),
        (json!({ "encaixe": true }), "o encaixe volta de sim para não"),
        (json!({ "nota": "Vem de cadeira de rodas" }), "a nota volta de Vem de cadeira de rodas para nada"),
    ] {
        let v =
            p.b.vai_e_volta(
                Recepcao,
                "PATCH",
                &rota(&c, ""),
                com(corpo, json!({ "versao": versao(&p, &c).await })),
            )
            .await
            .1;
        assert!(v["volta"][0].as_str().unwrap().contains(frase), "{v}");
    }
    let motivo = novo_id();
    let m = json!({ "versao": 0, "uso": "falta", "nome": "Não atendeu o telefone" });
    p.b.pede(0, Gerencia, "PUT", &format!("/agenda/motivos/{motivo}"), Some(m)).await;
    let depois_de = [
        (
            vec![],
            vec![
                ("confirmado", ""),
                ("chegou", ""),
                ("atendimento", ""),
                ("faltou", ""),
                ("cancelado", "pediu"),
            ],
        ),
        (vec!["chegou"], vec![("marcado", ""), ("atendimento", "")]),
        (vec!["chegou", "atendimento"], vec![("chegou", ""), ("finalizado", "")]),
        (vec!["chegou", "atendimento", "finalizado"], vec![("atendimento", "")]),
        (vec!["cancelado"], vec![("marcado", "")]),
        (vec!["faltou"], vec![("marcado", "")]),
    ];
    for (n, (caminho, saidas)) in depois_de.into_iter().enumerate() {
        // Chegar e faltar são do dia: a hora já passou, e o dia é hoje.
        let c = p.marcado(&daqui(-90 + i64::try_from(n).unwrap())).await;
        // Encaixe para seis cabem no mesmo horário.
        let (_, c) = p.move_(&c, json!({ "versao": 1, "encaixe": true })).await;
        for para in caminho {
            let r = p
                .anda(
                    &c,
                    Recepcao,
                    json!({ "versao": versao(&p, &c).await, "para": para, "motivo": "ok, pediu" }),
                )
                .await;
            assert_eq!(r.0, StatusCode::OK, "{r:?}");
        }
        for (para, motivo) in saidas {
            let corpo = json!({ "versao": versao(&p, &c).await, "para": para, "motivo": (!motivo.is_empty()).then_some(motivo) });
            p.b.vai_e_volta(Recepcao, "POST", &rota(&c, "/situacao"), corpo).await;
        }
    }

    let espera = json!({ "id": novo_id(), "paciente_id": casa.paciente, "tipo_id": p.tipos[0] });
    p.b.vai_e_volta(Recepcao, "POST", "/agenda/espera", espera).await;
    let bloqueio = json!({ "id": novo_id(), "profissional_id": p.davi, "inicio": amanha(15), "fim": amanha(16), "motivo": "Reunião" });
    let v = p.b.vai_e_volta(Recepcao, "POST", "/agenda/bloqueios", bloqueio.clone()).await.1;
    assert!(v["volta"][0].as_str().unwrap().contains("Reunião, sai da agenda"), "{v}");
    let ficha = json!({ "id": novo_id(), "nome": "Raul Pimenta", "telefone": "11 90000-0001" });
    p.b.vai_e_volta(Recepcao, "POST", "/pacientes", ficha).await;
    let v =
        p.b.vai_e_volta(
            Recepcao,
            "PATCH",
            &format!("/pacientes/{}", casa.paciente),
            json!({ "versao": 1, "telefone": "11 90000-0002" }),
        )
        .await
        .1;
    assert_eq!(v["volta"][0], "O cadastro Nair Coelho: o telefone volta de 11 90000-0002 para nada.");

    for (o, corpo) in [
        ("salas", json!({ "nome": "Sala azul" })),
        ("equipamentos", json!({ "nome": "Ultrassom" })),
        ("motivos", json!({ "uso": "falta", "nome": "Esqueceu" })),
        (
            "tipos",
            json!({ "nome": "Retorno", "duracao_min": 20, "cor": "#0F6478", "retorno_dias": 30,
            "profissionais": [{ "id": casa.profissional, "preco": 20000 }] }),
        ),
    ] {
        let rota = format!("/agenda/{o}/{}", novo_id());
        p.b.vai_e_volta(Gerencia, "PUT", &rota, com(corpo.clone(), json!({ "versao": 0 }))).await;
        let rota = format!("/agenda/{o}/{}", novo_id());
        let (st, r) =
            p.b.pede(0, Gerencia, "PUT", &rota, Some(com(corpo.clone(), json!({ "versao": 0 })))).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        p.b.vai_e_volta(Gerencia, "PUT", &rota, com(corpo, json!({ "versao": 1, "nome": "Outro nome" })))
            .await;
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn tipo_por_video_se_liga_se_le_e_volta(dono: PgPool) {
    use Cargo::{Gerencia, Recepcao};
    let p = palco(dono).await;
    let id = novo_id();
    let rota = format!("/agenda/tipos/{id}");
    let ficha = |versao: &Value, mais: Value| {
        com(json!({ "versao": versao, "nome": "Sessão a distância", "duracao_min": 50 }), mais)
    };
    let le = async || {
        let hoje = &amanha(9).to_string()[..10];
        let (st, dia) = p.b.pede(0, Recepcao, "GET", &format!("/agenda?de={hoje}&ate={hoje}"), None).await;
        assert_eq!(st, StatusCode::OK, "{dia}");
        let tudo = p.b.pede(0, Recepcao, "GET", "/agenda/catalogo", None).await.1;
        let [a, b] = [&dia, &tudo].map(|v| {
            let l = v["tipos"].as_array().unwrap();
            l.iter().find(|t| t["id"] == json!(id)).unwrap()["por_video"].clone()
        });
        assert_eq!(a, b, "o dia e o catálogo dizem o mesmo");
        a
    };
    // Quem não fala do assunto cria na clínica.
    let (st, v) = p.b.pede(0, Gerencia, "PUT", &rota, Some(ficha(&json!(0), json!({})))).await;
    assert_eq!((st, &v["por_video"]), (StatusCode::OK, &json!(false)), "{v}");
    assert_eq!(le().await, false);
    let liga = ficha(&v["versao"], json!({ "por_video": true }));
    let (feito, previa) = p.b.vai_e_volta(Gerencia, "PUT", &rota, liga).await;
    assert_eq!(feito["por_video"], true);
    assert!(previa["volta"][0].as_str().unwrap().contains("por vídeo"), "{previa}");
    let agora = p.b.pede(0, Recepcao, "GET", "/agenda/catalogo", None).await.1;
    let versao =
        agora["tipos"].as_array().unwrap().iter().find(|t| t["id"] == json!(id)).unwrap()["versao"].clone();
    let (_, v) =
        p.b.pede(0, Gerencia, "PUT", &rota, Some(ficha(&versao, json!({ "por_video": true })))).await;
    // Tela antiga, que não manda o campo, não desliga.
    let (st, v) = p.b.pede(0, Gerencia, "PUT", &rota, Some(ficha(&v["versao"], json!({ "ordem": 3 })))).await;
    assert_eq!((st, &v["por_video"], &v["ordem"]), (StatusCode::OK, &json!(true), &json!(3)), "{v}");
    assert_eq!(le().await, true);
    let (_, v) =
        p.b.pede(0, Gerencia, "PUT", &rota, Some(ficha(&v["versao"], json!({ "por_video": false })))).await;
    assert_eq!(v["por_video"], false, "{v}");
    // Quem marca não configura.
    let r =
        p.b.pede(0, Recepcao, "PUT", &rota, Some(ficha(&v["versao"], json!({ "por_video": true })))).await;
    assert_eq!(r.0, StatusCode::FORBIDDEN);
    // A clínica ao lado tem o tipo dela, com o mesmo id, e não mexe neste.
    let r =
        p.b.pede(1, Gerencia, "PUT", &rota, Some(ficha(&v["versao"], json!({ "por_video": true })))).await;
    assert_ne!(r.0, StatusCode::OK, "{}", r.1);
    assert_eq!(le().await, false);
}

async fn versao(p: &Palco, c: &Value) -> i64 {
    p.b.pede(0, Cargo::Recepcao, "GET", &rota(c, ""), None).await.1["versao"].as_i64().unwrap()
}

async fn liga(p: &Palco, modulo: &str) {
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) values ($1, $2, 'ligado') on conflict do nothing")
        .bind(p.b.casas[0].id).bind(modulo).execute(&p.b.dono).await.unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn serie_e_troca_voltam_inteiras(dono: PgPool) {
    use Cargo::Recepcao;
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    let ver = json!({ "profissional_id": casa.profissional, "tipo_id": p.tipos[0], "inicio": amanha(13), "cada_dias": 7, "vezes": 4 });
    let (st, v) = p.b.pede(0, Recepcao, "POST", "/agenda/series/ver", Some(ver)).await;
    assert_eq!((st, v["itens"].as_array().unwrap().len()), (StatusCode::OK, 4), "{v}");
    let inicios: Vec<&Value> = v["itens"].as_array().unwrap().iter().map(|i| &i["inicio"]).collect();
    let id = novo_id();
    let nova =
        com(p.pedido(""), json!({ "id": id, "inicios": inicios, "nome": "Fisioterapia", "por_video": true }));
    p.b.vai_e_volta(Recepcao, "POST", "/agenda/series", nova.clone()).await;
    let (st, r) =
        p.b.pede(0, Recepcao, "POST", "/agenda/series", Some(com(nova, json!({ "id": novo_id() })))).await;
    assert_eq!(st, StatusCode::CREATED, "{r}");
    let (serie, seg) = (r["id"].as_str().unwrap(), &r["itens"][1]);
    assert_eq!((&seg["serie_n"], r["itens"].as_array().unwrap().len()), (&json!(2), 4));
    assert!(
        r["itens"].as_array().unwrap().iter().all(|i| i["por_video"] == true),
        "todas as datas por vídeo"
    );
    // Uma semana adiante: cada um cai no lugar do seguinte.
    // Quem já tinha confirmado volta a marcado: a confirmação era da outra semana.
    sqlx::query("update compromissos set situacao = 'confirmado' where serie_n = 2")
        .execute(&p.b.dono)
        .await
        .unwrap();
    let muda = json!({ "a_partir": seg["id"], "versao": 1, "inicio": r["itens"][2]["inicio"] });
    let (m, _) = p.b.vai_e_volta(Recepcao, "PATCH", &format!("/agenda/series/{serie}"), muda).await;
    assert_eq!(m["itens"][1]["inicio"], r["itens"][2]["inicio"]);
    assert_eq!(m["itens"][1]["situacao"], "marcado");
    assert_eq!(m["itens"][0]["inicio"], r["itens"][0]["inicio"]);
    let cancela = json!({ "a_partir": r["itens"][2]["id"], "motivo": "Terminou antes" });
    let (c, _) =
        p.b.vai_e_volta(Recepcao, "POST", &format!("/agenda/series/{serie}/cancelar"), cancela).await;
    let como: Vec<&str> =
        c["itens"].as_array().unwrap().iter().map(|i| i["situacao"].as_str().unwrap()).collect();
    assert_eq!(como, ["marcado", "confirmado", "cancelado", "cancelado"], "desfazer devolve a confirmação");

    let (a, b) = (&r["itens"][0], &r["itens"][3]);
    let troca = json!({ "a": { "id": a["id"], "versao": versao(&p, a).await }, "b": { "id": b["id"], "versao": versao(&p, b).await } });
    let (t, v) = p.b.vai_e_volta(Recepcao, "POST", "/agenda/trocar", troca).await;
    assert_eq!(t["itens"][0]["id"], b["id"]);
    assert_eq!(v["volta"].as_array().unwrap().len(), 2, "{v}");
}

/// A data que passou e ninguém fechou é história: quem veio ou faltou se resolve nela, não ao parar a série.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn parar_a_serie_nao_mexe_no_que_ja_passou(dono: PgPool) {
    use Cargo::Recepcao;
    let p = palco(dono).await;
    let dia = |n: i64| {
        let d = time::OffsetDateTime::now_utc().date() + time::Duration::days(n);
        format!("{d}T14:00:00Z")
    };
    let nova = com(p.pedido(""), json!({ "inicios": [dia(-10), dia(-3), dia(4), dia(11)] }));
    let (st, r) = p.b.pede(0, Recepcao, "POST", "/agenda/series", Some(nova)).await;
    assert_eq!(st, StatusCode::CREATED, "{r}");
    let serie = r["id"].as_str().unwrap();
    // Quem ficou para trás anda sozinho, e os que ainda vêm andam com ele. O do meio, que também passou, fica.
    let muda = json!({ "a_partir": r["itens"][0]["id"], "versao": 1, "inicio": dia(-9) });
    let (st, m) = p.b.pede(0, Recepcao, "PATCH", &format!("/agenda/series/{serie}"), Some(muda)).await;
    assert_eq!(st, StatusCode::OK, "{m}");
    let horas: Vec<&str> =
        m["itens"].as_array().unwrap().iter().map(|i| i["inicio"].as_str().unwrap()).collect();
    assert_eq!(horas, [dia(-9), dia(-3), dia(5), dia(12)]);
    let (st, c) =
        p.b.pede(
            0,
            Recepcao,
            "POST",
            &format!("/agenda/series/{serie}/cancelar"),
            Some(json!({ "motivo": "Terminou antes" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{c}");
    let como: Vec<&str> =
        c["itens"].as_array().unwrap().iter().map(|i| i["situacao"].as_str().unwrap()).collect();
    assert_eq!(como, ["marcado", "marcado", "cancelado", "cancelado"]);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn serie_com_datas_escolhidas_uma_a_uma(dono: PgPool) {
    use Cargo::{Enfermagem, Recepcao};
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    sqlx::query("insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) select $1, gen_random_uuid(), $2, d, 480, 1080 from generate_series(0, 6) d")
        .bind(casa.id).bind(casa.profissional).execute(&p.b.dono).await.unwrap();
    let dia = |n: i64, h: u8| {
        let d = time::OffsetDateTime::now_utc().date() + time::Duration::days(n);
        format!("{d}T{h:02}:00:00Z")
    };
    // Uma data com gente e outra com a clínica fechada, e o motivo escrito aparece.
    p.marcado(&dia(9, 14)).await;
    let fecha =
        json!({ "inicio": dia(16, 3), "fim": dia(17, 3), "motivo": "Aniversário da cidade", "manter": true });
    assert_eq!(p.b.pede(0, Recepcao, "POST", "/agenda/bloqueios", Some(fecha)).await.0, StatusCode::CREATED);
    let quer = json!({ "profissional_id": casa.profissional, "tipo_id": p.tipos[0], "inicios": [dia(2, 14), dia(9, 14), dia(16, 14), dia(23, 14)] });
    let (st, v) = p.b.pede(0, Recepcao, "POST", "/agenda/series/ver", Some(quer.clone())).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let porque: Vec<&Value> = v["itens"].as_array().unwrap().iter().map(|i| &i["por_que"]).collect();
    assert_eq!(porque, [&Value::Null, &json!("ocupado"), &json!("bloqueado"), &Value::Null], "{v}");
    assert_eq!(v["itens"][2]["motivo"], "Aniversário da cidade");
    assert_eq!(v["itens"][1]["perto"].as_array().unwrap().len(), 4);
    assert_eq!(
        p.b.pede(0, Enfermagem, "POST", "/agenda/series/ver", Some(quer)).await.0,
        StatusCode::FORBIDDEN
    );
    let falta = json!({ "profissional_id": casa.profissional, "tipo_id": p.tipos[0] });
    let r = p.b.pede(0, Recepcao, "POST", "/agenda/series/ver", Some(falta)).await;
    assert_eq!(codigo(&r), "serie_invalida");

    // Quem esperava sai da lista junto com a série, e volta para ela se a série se desfaz.
    let e = json!({ "paciente_id": casa.paciente, "tipo_id": p.tipos[0] });
    let (_, e) = p.b.pede(0, Recepcao, "POST", "/agenda/espera", Some(e)).await;
    let nova = com(
        p.pedido(""),
        json!({ "id": novo_id(), "espera_id": e["id"], "inicios": [dia(2, 14), dia(9, 15), dia(23, 14)] }),
    );
    let (st, r) = p.b.pede(0, Recepcao, "POST", "/agenda/series", Some(nova)).await;
    assert_eq!(st, StatusCode::CREATED, "{r}");
    let passo = p.b.passo(0).await;
    let espera = || p.b.pede(0, Recepcao, "GET", "/agenda/espera", None);
    assert_eq!(espera().await.1["itens"].as_array().unwrap().len(), 0);

    // Todas passam para as 15h, menos a do meio, que vai para as 16h.
    let (serie, um, dois) = (r["id"].as_str().unwrap(), &r["itens"][0], &r["itens"][1]);
    let quer = json!({ "profissional_id": casa.profissional, "tipo_id": p.tipos[0], "a_partir": um["id"], "inicios": [dia(2, 14), dia(9, 14)] });
    let (_, v) = p.b.pede(0, Recepcao, "POST", "/agenda/series/ver", Some(quer)).await;
    // O horário da própria série não atrapalha; o de outra pessoa, sim.
    assert_eq!((&v["itens"][0]["livre"], &v["itens"][1]["livre"]), (&json!(true), &json!(false)));
    let muda = json!({ "a_partir": um["id"], "versao": 1, "inicio": dia(2, 15), "trocas": [{ "id": dois["id"], "inicio": dia(9, 17) }] });
    let rota = format!("/agenda/series/{serie}");
    let (st, m) = p.b.pede(0, Recepcao, "PATCH", &rota, Some(muda.clone())).await;
    assert_eq!(st, StatusCode::OK, "{m}");
    let horas: Vec<&str> =
        m["itens"].as_array().unwrap().iter().map(|i| &i["inicio"].as_str().unwrap()[11..13]).collect();
    assert_eq!(horas, ["15", "17", "15"], "{m}");
    assert_eq!(p.b.pede(1, Recepcao, "PATCH", &rota, Some(muda)).await.0, StatusCode::NOT_FOUND);

    let ultimo = p.b.passo(0).await;
    p.b.volta(0, Recepcao, ultimo, "desfazer").await;
    p.b.volta(0, Recepcao, passo, "desfazer").await;
    assert_eq!(espera().await.1["itens"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lugar_ocupado_oferece_os_livres_mais_perto(dono: PgPool) {
    use Cargo::Recepcao;
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    sqlx::query("insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) select $1, gen_random_uuid(), $2, d, 480, 1080 from generate_series(0, 6) d")
        .bind(casa.id).bind(casa.profissional).execute(&p.b.dono).await.unwrap();
    let c = p.marcado(&amanha(13)).await;
    let (st, _) =
        p.anda(&c, Recepcao, json!({ "versao": 1, "para": "cancelado", "motivo": "Vai viajar" })).await;
    assert_eq!(st, StatusCode::OK);
    let passo = p.b.passo(0).await;
    p.marcado(&amanha(13)).await;
    let v = previa(&p, Recepcao, passo).await;
    assert_eq!((&v["pode"], &v["no_lugar"]["acao"]), (&json!(false), &json!("escolher_lugar")), "{v}");
    assert_eq!(v["por_que_nao"], "O horário de Nair Coelho já tem outra pessoa.");
    let o = &v["no_lugar"]["opcoes"][0];
    assert_eq!(v["no_lugar"]["opcoes"].as_array().unwrap().len(), 6);

    // Com o lugar escolhido volta de uma vez. Coluna que não é lugar não passa.
    let mut em = o["em"].clone();
    em["compromissos"][c["id"].as_str().unwrap()]["nota"] = json!("intruso");
    em["usuarios"] = json!({ "x": { "cargo": "Gerencia" } });
    let sim = json!({ "versao": v["versao"], "motivo": "Desistiu da viagem", "em": em });
    let (st, r) =
        p.b.pede(0, Recepcao, "POST", &format!("/passos/{passo}/desfazer"), Some(sim.clone())).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (_, agora) = p.b.pede(0, Recepcao, "GET", &rota(&c, ""), None).await;
    assert_eq!((&agora["situacao"], &agora["nota"]), (&json!("marcado"), &Value::Null));
    assert_eq!(agora["inicio"], o["em"]["compromissos"][c["id"].as_str().unwrap()]["inicio"]);
    // O segundo clique no mesmo botão conta o mesmo.
    let (st, de_novo) = p.b.pede(0, Recepcao, "POST", &format!("/passos/{passo}/desfazer"), Some(sim)).await;
    assert_eq!((st, &de_novo["passo"], &de_novo["repetido"]), (StatusCode::OK, &r["passo"], &json!(true)));
    let torto = json!({ "versao": "x", "motivo": "teste", "em": { "compromissos": { c["id"].as_str().unwrap(): { "inicio": "ontem" } } } });
    let r = p.b.pede(0, Recepcao, "POST", &format!("/passos/{passo}/desfazer"), Some(torto)).await;
    assert!(r.0.is_client_error(), "{r:?}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn passo_no_meio_leva_os_que_vieram_depois(dono: PgPool) {
    use Cargo::Recepcao;
    let p = palco(dono).await;
    p.meio_dia().await;
    let antes = p.b.foto(0).await;
    let c = p.marcado(&daqui(60)).await;
    let marcou = p.b.passo(0).await;
    let so_marcado = p.b.foto(0).await;
    p.anda(&c, Recepcao, json!({ "versao": 1, "para": "confirmado" })).await;
    let confirmou = p.b.passo(0).await;
    p.anda(&c, Recepcao, json!({ "versao": 2, "para": "chegou" })).await;
    let chegou = p.b.passo(0).await;
    let tudo = p.b.foto(0).await;
    let v = previa(&p, Recepcao, confirmou).await;
    assert_eq!(v["junto"][0]["id"], json!(chegou));
    assert_eq!((&v["junto"][0]["obrigatorio"], v["junto"].as_array().unwrap().len()), (&json!(true), 1));
    let frase = v["junto"][0]["frase"].as_str().unwrap();
    assert!(frase.starts_with("Chegada, em ") && frase.ends_with("por Recepcao"), "{frase}");
    assert_eq!(p.b.volta(0, Recepcao, confirmou, "desfazer").await.0, StatusCode::OK);
    apoio::igual(&p.b.foto(0).await, &so_marcado, "voltouu ao marcado");
    // Refazer o que foi pedido traz os dois de volta.
    assert_eq!(p.b.volta(0, Recepcao, confirmou, "refazer").await.0, StatusCode::OK);
    apoio::igual(&p.b.foto(0).await, &tudo, "refez os dois");
    assert_eq!(p.b.volta(0, Recepcao, marcou, "desfazer").await.0, StatusCode::OK);
    apoio::igual(&p.b.foto(0).await, &antes, "voltouu ao começo");
    let v = previa(&p, Recepcao, chegou).await;
    assert_eq!((&v["pode"], &v["no_lugar"]["acao"]), (&json!(false), &json!("refazer")), "{v}");

    // A história conta tudo, e nada foi apagado dela.
    let alvo = c["id"].as_str().unwrap();
    let (_, l) = p.b.pede(0, Recepcao, "GET", &format!("/passos?compromisso_id={alvo}"), None).await;
    let titulos: Vec<&str> =
        l["itens"].as_array().unwrap().iter().map(|i| i["titulo"].as_str().unwrap()).collect();
    assert_eq!(titulos.len(), 6, "{titulos:?}");
    assert_eq!(titulos[0], "Desfez: Horário marcado, Nair Coelho");
    let (_, meus) = p.b.pede(0, Recepcao, "GET", "/passos?meus=true", None).await;
    assert_eq!(meus["itens"], l["itens"]);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn previa_velha_nao_executa_e_dois_ao_mesmo_tempo_fazem_uma_vez(dono: PgPool) {
    use Cargo::Recepcao;
    let p = palco(dono).await;
    p.meio_dia().await;
    let c = p.marcado(&daqui(60)).await;
    p.anda(&c, Recepcao, json!({ "versao": 1, "para": "chegou" })).await;
    let passo = p.b.passo(0).await;
    let v = previa(&p, Recepcao, passo).await;
    p.move_(&c, json!({ "versao": 2, "nota": "Chegou com a filha" })).await;
    let rota_do_passo = format!("/passos/{passo}/desfazer");
    let r = p.b.pede(0, Recepcao, "POST", &rota_do_passo, Some(json!({ "versao": v["versao"] }))).await;
    assert_eq!((r.0, codigo(&r)), (StatusCode::CONFLICT, "previa_velha"), "{r:?}");
    assert_eq!(r.1["previa"]["pode"], true);
    let sim = json!({ "versao": r.1["previa"]["versao"] });
    let pede = || p.b.pede(0, Recepcao, "POST", &rota_do_passo, Some(sim.clone()));
    let (a, b, c2) = tokio::join!(pede(), pede(), pede());
    for r in [&a, &b, &c2] {
        assert_eq!((r.0, &r.1["passo"]), (StatusCode::OK, &a.1["passo"]), "{r:?}");
    }
    let n: i64 = sqlx::query_scalar("select count(*) from passos where desfaz = $1")
        .bind(passo)
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    assert_eq!(n, 1);
    // Refazer passaria por cima de quem mexeu depois.
    p.anda(&c, Recepcao, json!({ "versao": versao(&p, &c).await, "para": "faltou", "antes_da_hora": true }))
        .await;
    let (_, v) = p.b.pede(0, Recepcao, "GET", &format!("/passos/{passo}/refazer"), None).await;
    assert_eq!(v["pode"], false, "{v}");
    assert!(v["por_que_nao"].as_str().unwrap().contains("Alguém mexeu depois"), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_pode_desfazer(dono: PgPool) {
    use Cargo::{Enfermagem, Financeiro, Gerencia, Recepcao};
    let p = palco(dono).await;
    p.meio_dia().await;
    let c = p.marcado(&daqui(60)).await;
    p.anda(&c, Recepcao, json!({ "versao": 1, "para": "chegou" })).await;
    let passo = p.b.passo(0).await;
    let v = previa(&p, Enfermagem, passo).await;
    assert_eq!((&v["pode"], &v["no_lugar"]["acao"]), (&json!(false), &json!("pedir")), "{v}");
    assert!(v["por_que_nao"].as_str().unwrap().starts_with("Isto foi feito por Recepcao em "), "{v}");
    let r = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert_eq!((r.0, codigo(&r)), (StatusCode::FORBIDDEN, "sem_acesso"));
    // O vizinho não vê, não desfaz e não sabe que existe.
    for (metodo, corpo) in [("GET", None), ("POST", Some(json!({ "versao": v["versao"] })))] {
        let r = p.b.pede(1, Gerencia, metodo, &format!("/passos/{passo}/desfazer"), corpo).await;
        assert_eq!(r.0, StatusCode::NOT_FOUND, "{r:?}");
    }
    let (_, l) =
        p.b.pede(1, Gerencia, "GET", &format!("/passos?alvo_id={}", c["id"].as_str().unwrap()), None).await;
    assert_eq!(l["itens"], json!([]));
    // A lista da clínica toda é de quem desfaz passo dos outros, e para na porta da casa.
    let todos = |casa, c| p.b.pede(casa, c, "GET", "/passos?todos=true", None);
    let (_, l) = todos(0, Gerencia).await;
    assert!(l["itens"].as_array().unwrap().iter().any(|i| i["id"] == json!(passo)), "{l}");
    assert_eq!(todos(0, Recepcao).await.0, StatusCode::FORBIDDEN);
    assert_eq!(todos(1, Gerencia).await.1["itens"], json!([]));
    // De ontem, nem quem fez. A gerência volta.
    sqlx::query("update passos set quando = quando - interval '2 days' where id = $1")
        .bind(passo)
        .execute(&p.b.dono)
        .await
        .unwrap();
    assert_eq!(previa(&p, Recepcao, passo).await["pode"], false);
    assert_eq!(p.b.volta(0, Gerencia, passo, "desfazer").await.0, StatusCode::OK);

    let r = p
        .anda(&c, Recepcao, json!({ "versao": versao(&p, &c).await, "para": "cancelado", "motivo": "Pediu" }))
        .await;
    assert_eq!(r.0, StatusCode::OK);
    let passo = p.b.passo(0).await;
    let v = previa(&p, Recepcao, passo).await;
    assert_eq!(v["pede"], json!({ "motivo": true, "pin": false }));
    let r =
        p.b.pede(
            0,
            Recepcao,
            "POST",
            &format!("/passos/{passo}/desfazer"),
            Some(json!({ "versao": v["versao"] })),
        )
        .await;
    assert_eq!((r.0, codigo(&r)), (StatusCode::UNPROCESSABLE_ENTITY, "falta_motivo"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn evolucao_encerrada_segura_o_finalizado(dono: PgPool) {
    use Cargo::Recepcao;
    let p = palco(dono).await;
    p.meio_dia().await;
    let casa = &p.b.casas[0];
    let c = p.marcado(&daqui(60)).await;
    for (v, para) in [(1, "chegou"), (2, "atendimento"), (3, "finalizado")] {
        p.anda(&c, Recepcao, json!({ "versao": v, "para": para })).await;
    }
    let passo = p.b.passo(0).await;
    sqlx::query(
        "insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id, situacao, encerrado_em, \
             encerrado_por, resumo_hash) values ($1, gen_random_uuid(), $2, $3, $4, 'encerrado', now(), $3, '\\x00')",
    )
    .bind(casa.id)
    .bind(casa.paciente)
    .bind(casa.profissional)
    .bind(c["id"].as_str().unwrap().parse::<Uuid>().unwrap())
    .execute(&p.b.dono)
    .await
    .unwrap();
    let v = previa(&p, Recepcao, passo).await;
    assert_eq!((&v["pode"], &v["no_lugar"]["acao"]), (&json!(false), &json!("adendo")), "{v}");
    let r = p.anda(&c, Recepcao, json!({ "versao": 4, "para": "atendimento" })).await;
    assert_eq!((r.0, codigo(&r)), (StatusCode::CONFLICT, "tem_evolucao"));
}
