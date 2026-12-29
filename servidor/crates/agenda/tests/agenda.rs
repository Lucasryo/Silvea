#![allow(clippy::unwrap_used)]
mod comum;

use std::sync::Arc;

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use comum::{DEZ, codigo, com, palco};
use nucleo::{Cargo, eventos, novo_id, sessao::COOKIE};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn marca_e_aparece_na_agenda(dono: PgPool) {
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    sqlx::query(
        "insert into profissionais_ficha (clinica_id, profissional_id, conselho, numero, uf, especialidades) \
         select clinica_id, id, 'CRM', '1', 'SP', '[{\"nome\":\"Cardiologia\",\"rqe\":\"1\"},{\"nome\":\"Clínica médica\"}]' \
         from profissionais where id = $1",
    )
    .bind(casa.profissional)
    .execute(&p.b.dono)
    .await
    .unwrap();
    let c = p.marcado(DEZ).await;
    assert_eq!(c["paciente"], json!({ "id": casa.paciente, "nome": "Nair Coelho" }));
    assert_eq!(c["fim"], "2026-12-21T13:30:00Z", "duração do tipo");
    assert_eq!(c["sala_id"], json!(casa.sala), "sala do profissional");
    assert_eq!((&c["situacao"], &c["versao"], &c["encaixe"]), (&json!("marcado"), &json!(1), &json!(false)));
    for quem in apoio::CARGOS {
        let (st, a) = p.b.pede(0, quem, "GET", "/agenda?de=2026-12-21&ate=2026-12-21", None).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(a["compromissos"], json!([c]));
        assert_eq!(a["profissionais"][0]["tipos"], json!([{ "id": p.tipos[0], "duracao_min": 30 }]));
        assert_eq!(a["profissionais"][1]["curto"], "Dr. Davi");
        assert_eq!(a["profissionais"][0]["especialidades"], json!(["Cardiologia", "Clínica médica"]));
        assert_eq!(a["profissionais"][1]["especialidades"], json!([]), "sem ficha, lista vazia");
        assert_eq!((a["salas"].as_array().unwrap().len(), a["bloqueios"].as_array().unwrap().len()), (2, 0));
        assert!(a["agora"].is_string());
    }
    let rota = format!("/agenda/compromissos/{}", c["id"].as_str().unwrap());
    assert_eq!(p.b.pede(0, Cargo::Enfermagem, "GET", &rota, None).await.1, c);
    let n: i64 =
        sqlx::query_scalar("select count(*) from auditoria where acao = 'marcou' and usuario_id = $1")
            .bind(casa.pessoas[&Cargo::Recepcao].id)
            .fetch_one(&p.b.dono)
            .await
            .unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn repetir_o_pedido_devolve_o_mesmo(dono: PgPool) {
    let p = palco(dono).await;
    let pedido = com(p.pedido(DEZ), json!({ "id": novo_id() }));
    let (um, dois) = tokio::join!(p.marca(pedido.clone()), p.marca(pedido.clone()));
    assert_eq!((um.0, dois.0), (StatusCode::CREATED, StatusCode::CREATED));
    assert_eq!(um.1, dois.1);
    // Mesmo com um bloqueio que veio depois.
    let b = json!({ "inicio": DEZ, "fim": "2026-12-21T14:00:00Z", "motivo": "Reunião", "manter": true });
    assert_eq!(
        p.b.pede(0, Cargo::Gerencia, "POST", "/agenda/bloqueios", Some(b)).await.0,
        StatusCode::CREATED
    );
    assert_eq!(p.marca(pedido).await, um);
    let n: i64 = sqlx::query_scalar("select count(*) from compromissos").fetch_one(&p.b.dono).await.unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn duas_pessoas_no_mesmo_horario_so_uma_consegue(dono: PgPool) {
    let p = Arc::new(palco(dono).await);
    let antes = std::time::Instant::now();
    for hora in 0..5 {
        let inicio = format!("2026-12-22T1{hora}:00:00Z");
        let juntas = (0..4).map(|_| {
            let (p, pedido) = (p.clone(), p.pedido(&inicio));
            tokio::spawn(async move { p.marca(pedido).await })
        });
        let juntas: Vec<_> = juntas.collect();
        let mut certas = 0;
        for j in juntas {
            let r = j.await.unwrap();
            if r.0 == StatusCode::CREATED {
                certas += 1;
            } else {
                assert_eq!((r.0, codigo(&r)), (StatusCode::CONFLICT, "horario_ocupado"));
            }
        }
        assert_eq!(certas, 1);
    }
    // Sem a fila, o banco espera 1 segundo para desfazer cada trava cruzada.
    assert!(antes.elapsed().as_millis() < 1000, "{:?}", antes.elapsed());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sala_ocupada_e_encaixe(dono: PgPool) {
    let p = palco(dono).await;
    p.marcado(DEZ).await;
    let davi = com(p.pedido(DEZ), json!({ "profissional_id": p.davi }));
    let na_mesma_sala = com(davi.clone(), json!({ "sala_id": p.b.casas[0].sala }));
    assert_eq!(codigo(&p.marca(na_mesma_sala.clone()).await), "sala_ocupada");
    assert_eq!(p.marca(davi).await.1["sala_id"], json!(p.sala2));
    let encaixe = com(na_mesma_sala, json!({ "encaixe": true, "sala_id": null }));
    let (st, c) = p.marca(encaixe).await;
    assert_eq!((st, &c["sala_id"]), (StatusCode::CREATED, &Value::Null));
    let encaixe = com(p.pedido(DEZ), json!({ "encaixe": true }));
    assert_eq!(p.marca(encaixe).await.0, StatusCode::CREATED);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn bloqueio_barra_ate_encaixe_e_avisa_quando_ha_gente(dono: PgPool) {
    let p = palco(dono).await;
    let c = p.marcado(DEZ).await;
    let bloqueia = async |b: Value| p.b.pede(0, Cargo::Recepcao, "POST", "/agenda/bloqueios", Some(b)).await;
    let b = json!({ "profissional_id": p.b.casas[0].profissional, "inicio": "2026-12-21T12:00:00Z",
        "fim": "2026-12-21T15:00:00Z", "motivo": "Congresso" });
    assert_eq!(codigo(&bloqueia(b.clone()).await), "tem_compromisso");
    let (st, feito) = bloqueia(com(b, json!({ "manter": true }))).await;
    assert_eq!((st, &feito["motivo"]), (StatusCode::CREATED, &json!("Congresso")));
    assert_eq!(codigo(&p.marca(p.pedido("2026-12-21T14:00:00Z")).await), "bloqueado");
    let encaixe = com(p.pedido("2026-12-21T14:00:00Z"), json!({ "encaixe": true }));
    assert_eq!(codigo(&p.marca(encaixe).await), "bloqueado");
    // Quem já estava lá continua andando, mas não muda para outro ponto do bloqueio.
    assert_eq!(
        p.anda(&c, Cargo::Enfermagem, json!({ "versao": 1, "para": "chegou" })).await.0,
        StatusCode::OK
    );
    let r = p.move_(&c, json!({ "versao": 2, "inicio": "2026-12-21T14:00:00Z" })).await;
    assert_eq!(codigo(&r), "bloqueado");
    // O bloqueio é da pessoa: o colega atende.
    let davi = com(p.pedido("2026-12-21T14:00:00Z"), json!({ "profissional_id": p.davi }));
    assert_eq!(p.marca(davi).await.0, StatusCode::CREATED);
    let rota = format!("/agenda/bloqueios/{}", feito["id"].as_str().unwrap());
    assert_eq!(p.b.pede(1, Cargo::Gerencia, "DELETE", &rota, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(p.b.pede(0, Cargo::Recepcao, "DELETE", &rota, None).await.0, StatusCode::NO_CONTENT);
    p.marcado("2026-12-21T14:00:00Z").await;
}

/// Marcar e bloquear ao mesmo tempo: ou o bloqueio vê a pessoa, ou a pessoa vê o bloqueio. Nunca os dois passam.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn bloquear_e_marcar_juntos_nao_passam_os_dois(dono: PgPool) {
    let p = Arc::new(palco(dono).await);
    for minuto in 0..20 {
        let inicio = format!("2026-12-22T{:02}:00:00Z", minuto % 24);
        let fim = format!("2026-12-22T{:02}:30:00Z", minuto % 24);
        let b = json!({ "inicio": inicio, "fim": fim, "motivo": "Reunião" });
        let (p1, p2, pedido) = (p.clone(), p.clone(), p.pedido(&inicio));
        let marca = tokio::spawn(async move { p1.marca(pedido).await });
        let bloqueia =
            tokio::spawn(
                async move { p2.b.pede(0, Cargo::Gerencia, "POST", "/agenda/bloqueios", Some(b)).await },
            );
        let (m, b) = (marca.await.unwrap(), bloqueia.await.unwrap());
        let certo = [m.0, b.0].iter().filter(|s| **s == StatusCode::CREATED).count();
        assert_eq!(certo, 1, "{m:?} {b:?}");
        assert!(matches!((codigo(&m), codigo(&b)), ("bloqueado", "nenhum") | ("nenhum", "tem_compromisso")));
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn muda_de_lugar_e_recusa_versao_antiga(dono: PgPool) {
    let p = palco(dono).await;
    let c = p.marcado(DEZ).await;
    let (st, m) = p
        .move_(&c, json!({ "versao": 1, "inicio": "2026-12-21T16:00:00Z", "profissional_id": p.davi }))
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!((&m["fim"], &m["versao"]), (&json!("2026-12-21T16:30:00Z"), &json!(2)));
    assert_eq!(m["sala_id"], json!(p.sala2), "vai para a sala do Davi");
    let r = p.move_(&c, json!({ "versao": 1, "duracao_min": 60 })).await;
    assert_eq!((r.0, codigo(&r)), (StatusCode::CONFLICT, "versao_antiga"));
    let (_, m) =
        p.move_(&c, json!({ "versao": 2, "duracao_min": 60, "nota": "Traz exame", "sala_id": null })).await;
    assert_eq!(
        (&m["fim"], &m["nota"], &m["sala_id"]),
        (&json!("2026-12-21T17:00:00Z"), &json!("Traz exame"), &Value::Null)
    );
    let (_, m) = p.move_(&c, json!({ "versao": 3, "nota": null })).await;
    assert_eq!((&m["nota"], &m["fim"]), (&Value::Null, &json!("2026-12-21T17:00:00Z")));
    p.marcado(DEZ).await;
    let r = p
        .move_(&c, json!({ "versao": 4, "inicio": DEZ, "profissional_id": p.b.casas[0].profissional }))
        .await;
    assert_eq!(codigo(&r), "horario_ocupado");
    let r = p.move_(&c, json!({ "versao": 4, "duracao_min": 2 })).await;
    assert_eq!((r.0, codigo(&r)), (StatusCode::UNPROCESSABLE_ENTITY, "duracao_invalida"));
}

/// Chegou, e a consulta passou para outro dia: a pessoa não pode aparecer amanhã como quem já espera na recepção.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_chegou_e_mudou_de_dia_deixa_de_estar_na_recepcao(dono: PgPool) {
    let p = palco(dono).await;
    let c = p.marcado(DEZ).await;
    p.anda(&c, Cargo::Enfermagem, json!({ "versao": 1, "para": "chegou" })).await;
    let (_, m) = p.move_(&c, json!({ "versao": 2, "inicio": "2026-12-21T14:00:00Z" })).await;
    assert_eq!(m["situacao"], "chegou", "outra hora do mesmo dia: continua na recepção");
    let (_, m) = p.move_(&c, json!({ "versao": 3, "inicio": "2026-12-22T14:00:00Z" })).await;
    assert_eq!((&m["situacao"], &m["chegou_em"]), (&json!("marcado"), &Value::Null), "{m}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dia_do_paciente_guarda_as_horas(dono: PgPool) {
    let p = palco(dono).await;
    let c = p.marcado(DEZ).await;
    let vai =
        async |v: i32, para: &str| p.anda(&c, Cargo::Enfermagem, json!({ "versao": v, "para": para })).await;
    assert_eq!(codigo(&vai(1, "finalizado").await), "passo_invalido");
    let (_, m) = vai(1, "chegou").await;
    assert!(m["chegou_em"].is_string() && m["comecou_em"].is_null());
    let (_, m) = vai(2, "confirmado").await;
    assert!(m["chegou_em"].is_null(), "desfez a chegada");
    vai(3, "chegou").await;
    let (_, m) = vai(4, "atendimento").await;
    assert!(m["comecou_em"].is_string() && m["terminou_em"].is_null());
    assert_eq!(codigo(&p.move_(&c, json!({ "versao": 5, "inicio": DEZ })).await), "passo_invalido");
    assert_eq!(codigo(&vai(4, "finalizado").await), "versao_antiga");
    let (_, m) = vai(5, "finalizado").await;
    assert!(m["chegou_em"].is_string() && m["comecou_em"].is_string() && m["terminou_em"].is_string());
    let comecou = m["comecou_em"].clone();
    for para in ["chegou", "marcado", "cancelado"] {
        let r = p.anda(&c, Cargo::Gerencia, json!({ "versao": 6, "para": para, "motivo": "engano" })).await;
        assert_eq!(codigo(&r), "passo_invalido", "{para}");
    }
    // Sem evolução encerrada, volta ao atendimento com a hora em que ele começou.
    let (_, m) = vai(6, "atendimento").await;
    assert_eq!((&m["comecou_em"], &m["terminou_em"]), (&comecou, &Value::Null));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cancelar_pede_motivo_e_libera_o_horario(dono: PgPool) {
    let p = palco(dono).await;
    let c = p.marcado(DEZ).await;
    let cancela = json!({ "versao": 1, "para": "cancelado", "motivo": "Viajou" });
    assert_eq!(p.anda(&c, Cargo::Enfermagem, cancela.clone()).await.0, StatusCode::FORBIDDEN);
    let r = p.anda(&c, Cargo::Recepcao, json!({ "versao": 1, "para": "cancelado", "motivo": " " })).await;
    assert_eq!(codigo(&r), "falta_motivo");
    assert_eq!(p.anda(&c, Cargo::Recepcao, cancela).await.0, StatusCode::OK);
    p.marcado(DEZ).await;
    let r = p.anda(&c, Cargo::Recepcao, json!({ "versao": 2, "para": "marcado" })).await;
    assert_eq!(codigo(&r), "horario_ocupado", "reabrir confere o horário de novo");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_cargo_so_faz_o_que_pode(dono: PgPool) {
    let p = palco(dono).await;
    let c = p.marcado(DEZ).await;
    let id = c["id"].as_str().unwrap();
    for quem in [Cargo::Profissional, Cargo::Enfermagem, Cargo::Financeiro] {
        for (metodo, rota, corpo) in [
            ("POST", "/agenda/compromissos".to_string(), p.pedido("2026-12-21T15:00:00Z")),
            ("PATCH", format!("/agenda/compromissos/{id}"), json!({ "versao": 1, "encaixe": true })),
            ("POST", "/agenda/bloqueios".into(), json!({ "inicio": DEZ, "fim": DEZ, "motivo": "x" })),
            ("POST", "/agenda/espera".into(), json!({ "paciente_id": id, "tipo_id": id })),
            ("DELETE", format!("/agenda/espera/{id}"), json!({})),
            ("DELETE", format!("/agenda/bloqueios/{id}"), json!({})),
        ] {
            let r = p.b.pede(0, quem, metodo, &rota, Some(corpo)).await;
            assert_eq!((r.0, codigo(&r)), (StatusCode::FORBIDDEN, "sem_acesso"), "{quem:?} {metodo} {rota}");
        }
    }
    let r = p.anda(&c, Cargo::Financeiro, json!({ "versao": 1, "para": "chegou" })).await;
    assert_eq!(r.0, StatusCode::FORBIDDEN);
    sqlx::query("update usuarios set permissoes_menos = 1").execute(&p.b.dono).await.unwrap();
    for rota in ["/agenda?de=2026-12-21&ate=2026-12-21", "/agenda/espera"] {
        assert_eq!(p.b.pede(1, Cargo::Recepcao, "GET", rota, None).await.0, StatusCode::FORBIDDEN);
    }
    assert_eq!(
        p.b.pede_com("lumiar", None, "GET", "/agenda?de=2026-12-21&ate=2026-12-21", None).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn id_do_vizinho_nao_existe(dono: PgPool) {
    let p = palco(dono).await;
    let c = p.marcado(DEZ).await;
    let rota = format!("/agenda/compromissos/{}", c["id"].as_str().unwrap());
    let vizinho = async |metodo: &str, rota: &str, corpo: Option<Value>| {
        p.b.pede(1, Cargo::Gerencia, metodo, rota, corpo).await.0
    };
    assert_eq!(vizinho("GET", &rota, None).await, StatusCode::NOT_FOUND);
    assert_eq!(
        vizinho("PATCH", &rota, Some(json!({ "versao": 1, "nota": "oi" }))).await,
        StatusCode::NOT_FOUND
    );
    let s = Some(json!({ "versao": 1, "para": "chegou" }));
    assert_eq!(vizinho("POST", &format!("{rota}/situacao"), s).await, StatusCode::NOT_FOUND);
    // Cada peça do pedido, uma por vez, vinda da outra clínica.
    let (eu, outra) = (&p.b.casas[1], &p.b.casas[0]);
    let certo = json!({ "paciente_id": eu.paciente, "profissional_id": eu.profissional, "tipo_id": p.tipos[1], "inicio": DEZ });
    for troca in [
        json!({ "paciente_id": outra.paciente }),
        json!({ "profissional_id": outra.profissional }),
        json!({ "tipo_id": p.tipos[0] }),
        json!({ "sala_id": outra.sala }),
        json!({ "espera_id": novo_id() }),
    ] {
        let r = vizinho("POST", "/agenda/compromissos", Some(com(certo.clone(), troca.clone()))).await;
        assert_eq!(r, StatusCode::NOT_FOUND, "{troca}");
    }
    assert_eq!(vizinho("POST", "/agenda/compromissos", Some(certo)).await, StatusCode::CREATED);
    let b = json!({ "sala_id": outra.sala, "inicio": DEZ, "fim": "2026-12-21T14:00:00Z", "motivo": "x" });
    assert_eq!(vizinho("POST", "/agenda/bloqueios", Some(b)).await, StatusCode::NOT_FOUND);
    let e = json!({ "paciente_id": outra.paciente, "tipo_id": p.tipos[1] });
    assert_eq!(vizinho("POST", "/agenda/espera", Some(e)).await, StatusCode::NOT_FOUND);
    let a = p.b.pede(1, Cargo::Gerencia, "GET", "/agenda?de=2026-12-21&ate=2026-12-21", None).await.1;
    assert_eq!(a["compromissos"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lista_de_espera_entra_marca_e_sai(dono: PgPool) {
    let p = palco(dono).await;
    let entra = json!({ "id": novo_id(), "paciente_id": p.b.casas[0].paciente, "tipo_id": p.tipos[0], "preferencia": "De manhã" });
    let (st, e) = p.b.pede(0, Cargo::Recepcao, "POST", "/agenda/espera", Some(entra.clone())).await;
    assert_eq!((st, &e["preferencia"]), (StatusCode::CREATED, &json!("De manhã")));
    assert_eq!(p.b.pede(0, Cargo::Recepcao, "POST", "/agenda/espera", Some(entra.clone())).await.1, e);
    // A mesma pessoa, para o mesmo serviço, não entra duas vezes: marcar tiraria só uma.
    let outra_vez = com(entra.clone(), json!({ "id": novo_id() }));
    let (st, x) = p.b.pede(0, Cargo::Recepcao, "POST", "/agenda/espera", Some(outra_vez)).await;
    assert_eq!((st, &x["erro"]["codigo"]), (StatusCode::CONFLICT, &json!("ja_espera")));
    let lista = async |n| p.b.pede(n, Cargo::Recepcao, "GET", "/agenda/espera", None).await.1;
    assert_eq!(lista(0).await, json!({ "itens": [e], "cursor": null }));
    assert_eq!(lista(1).await["itens"], json!([]));
    let rota = format!("/agenda/espera/{}", e["id"].as_str().unwrap());
    assert_eq!(p.b.pede(1, Cargo::Recepcao, "DELETE", &rota, None).await.0, StatusCode::NOT_FOUND);
    // Aceitou a vaga na hora: já entra confirmado.
    let marca = com(p.pedido(DEZ), json!({ "espera_id": e["id"], "confirmado": true }));
    let (st, c) = p.marca(marca).await;
    assert_eq!((st, &c["situacao"]), (StatusCode::CREATED, &json!("confirmado")));
    assert_eq!(lista(0).await["itens"], json!([]));
    // Outra pessoa tentou marcar o mesmo paciente da lista logo depois.
    let de_novo = com(p.pedido("2026-12-21T16:00:00Z"), json!({ "espera_id": e["id"] }));
    assert_eq!(p.marca(de_novo).await.0, StatusCode::NOT_FOUND);
    p.marcado("2026-12-21T16:00:00Z").await;
    let entra = com(entra, json!({ "id": novo_id() }));
    let (_, e) = p.b.pede(0, Cargo::Recepcao, "POST", "/agenda/espera", Some(entra)).await;
    let rota = format!("/agenda/espera/{}", e["id"].as_str().unwrap());
    assert_eq!(p.b.pede(0, Cargo::Recepcao, "DELETE", &rota, None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(p.b.pede(0, Cargo::Recepcao, "DELETE", &rota, None).await.0, StatusCode::NOT_FOUND);
}

/// Período na hora da clínica: 23h30 do dia 21 em São Paulo já é dia 22 em Londres.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dia_da_agenda_e_o_da_clinica(dono: PgPool) {
    let p = palco(dono).await;
    let c = p.marcado("2026-12-22T02:45:00Z").await;
    let tem = async |dia: &str| {
        let (_, a) = p.b.pede(0, Cargo::Recepcao, "GET", &format!("/agenda?de={dia}&ate={dia}"), None).await;
        a["compromissos"].as_array().unwrap().iter().any(|x| x["id"] == c["id"])
    };
    assert!(tem("2026-12-21").await);
    assert!(tem("2026-12-22").await, "começa 23h45 e acaba 0h15: está nos dois dias");
    assert!(!tem("2026-12-20").await && !tem("2026-12-23").await);
    for ruim in ["de=2026-12-21&ate=2026-12-20", "de=2026-12-01&ate=2027-01-12", "de=ontem&ate=hoje", ""] {
        assert_eq!(
            p.b.pede(0, Cargo::Recepcao, "GET", &format!("/agenda?{ruim}"), None).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
}

/// Um segundo servidor, com memória própria, olhando para o mesmo banco.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn etag_da_304_ate_algo_mudar_em_qualquer_servidor(dono: PgPool) {
    let p = palco(dono).await;
    tokio::spawn(eventos::ouve(p.b.app.clone()));
    let outro = agenda::rotas().with_state(p.b.app.clone());
    let token = &p.b.casas[0].pessoas[&Cargo::Recepcao].token;
    let pede = async |etag: Option<&str>| {
        let mut r = Request::builder()
            .uri("/agenda?de=2026-12-21&ate=2026-12-27")
            .header(header::HOST, "lumiar.localhost")
            .header(header::COOKIE, format!("{COOKIE}={token}"));
        if let Some(e) = etag {
            r = r.header(header::IF_NONE_MATCH, e);
        }
        let r = outro.clone().oneshot(r.body(Body::empty()).unwrap()).await.unwrap();
        let (st, etag) = (r.status(), r.headers()[header::ETAG].to_str().unwrap().to_owned());
        (st, etag, to_bytes(r.into_body(), 1 << 20).await.unwrap())
    };
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let (st, um, corpo) = pede(None).await;
    assert_eq!(st, StatusCode::OK);
    serde_json::from_slice::<Value>(&corpo).unwrap();
    let (st, _, corpo) = pede(Some(&um)).await;
    assert_eq!((st, corpo.len()), (StatusCode::NOT_MODIFIED, 0));
    // A mudança entra pelo primeiro servidor. O segundo só fica sabendo pelo aviso.
    p.marcado(DEZ).await;
    let mut etag = um.clone();
    for _ in 0..50 {
        let r = pede(Some(&um)).await;
        if r.0 == StatusCode::OK {
            etag = r.1;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_ne!(etag, um, "a memória do outro servidor foi limpa pelo aviso");
}

/// Escreve e lê sem parar, com muitas telas pedindo juntas: quem acabou de mudar nunca lê o de antes.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn memoria_nunca_devolve_o_de_antes(dono: PgPool) {
    let p = Arc::new(palco(dono).await);
    tokio::spawn(eventos::ouve(p.b.app.clone()));
    let c = p.marcado(DEZ).await;
    let rota = "/agenda?de=2026-12-21&ate=2026-12-21";
    let telas: Vec<_> = (0..3)
        .map(|_| {
            let p = p.clone();
            tokio::spawn(async move {
                loop {
                    p.b.pede(0, Cargo::Enfermagem, "GET", rota, None).await;
                    // Resposta de memória não espera nada: sem isto a tela não devolve a vez.
                    tokio::task::yield_now().await;
                }
            })
        })
        .collect();
    for v in 1..=60 {
        let (st, m) = p.move_(&c, json!({ "versao": v, "nota": format!("nota {v}") })).await;
        assert_eq!(st, StatusCode::OK, "{m}");
        let (_, a) = p.b.pede(0, Cargo::Recepcao, "GET", rota, None).await;
        assert_eq!(a["compromissos"][0]["versao"], v + 1);
    }
    telas.iter().for_each(tokio::task::JoinHandle::abort);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_saiu_da_clinica_aparece_enquanto_tem_gente_marcada(dono: PgPool) {
    let p = palco(dono).await;
    let davi = com(p.pedido(DEZ), json!({ "profissional_id": p.davi }));
    assert_eq!(p.marca(davi).await.0, StatusCode::CREATED);
    sqlx::query("update profissionais set ativo = false where id = $1")
        .bind(p.davi)
        .execute(&p.b.dono)
        .await
        .unwrap();
    let quantos = async |dia: &str| {
        let (_, a) = p.b.pede(0, Cargo::Recepcao, "GET", &format!("/agenda?de={dia}&ate={dia}"), None).await;
        a["profissionais"].as_array().unwrap().len()
    };
    assert_eq!((quantos("2026-12-21").await, quantos("2026-12-22").await), (2, 1));
    let davi = com(p.pedido("2026-12-21T16:00:00Z"), json!({ "profissional_id": p.davi }));
    assert_eq!(p.marca(davi).await.0, StatusCode::NOT_FOUND, "não recebe gente nova");
}

/// O expediente é na hora da parede. Em Nova York, 8/3/2037 é domingo e às 2h o relógio pula para 3h.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vagas_na_hora_da_clinica(dono: PgPool) {
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    sqlx::query("update clinicas set fuso = 'America/New_York' where id = $1")
        .bind(casa.id)
        .execute(&p.b.dono)
        .await
        .unwrap();
    for (dia, de, ate) in [(0, 0, 240), (1, 480, 540), (1, 1380, 1440)] {
        sqlx::query("insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) values ($1, $2, $3, $4, $5, $6)")
            .bind(casa.id).bind(novo_id()).bind(casa.profissional).bind(dia).bind(de).bind(ate)
            .execute(&p.b.dono).await.unwrap();
    }
    let vagas = async |resto: &str| {
        let r = p
            .b
            .pede(0, Cargo::Recepcao, "GET", &format!("/agenda/vagas?tipo_id={}&{resto}", p.tipos[0]), None)
            .await;
        assert_eq!(r.0, StatusCode::OK, "{}", r.1);
        r.1["itens"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["inicio"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    // Domingo da mudança: 0h às 4h na parede são 3 horas de verdade.
    assert_eq!(vagas("de=2037-03-08&dias=1").await.len(), 6);
    // Segunda, já em horário de verão (UTC-4): 8h é 12h UTC, e 23h às 24h cai no dia seguinte em UTC.
    let segunda =
        ["2037-03-09T12:00:00Z", "2037-03-09T12:30:00Z", "2037-03-10T03:00:00Z", "2037-03-10T03:30:00Z"];
    assert_eq!(vagas("de=2037-03-09&dias=1").await, segunda);
    // Uma semana antes, ainda em horário normal (UTC-5).
    assert_eq!(vagas("de=2037-03-02&dias=1").await[0], "2037-03-02T13:00:00Z");
    // A hora exata que alguém pediu vale mesmo fora da fila de meia em meia hora.
    assert_eq!(vagas("de=2037-03-09&dias=1&minuto=490").await, ["2037-03-09T12:10:00Z"]);
    assert_eq!(vagas("de=2037-03-09&dias=1&minuto=520").await.len(), 0, "passa do fim do turno");
    let feito = p.marcado(segunda[0]).await;
    assert_eq!(vagas("de=2037-03-09&dias=1&minuto=490").await.len(), 0, "ocupada");
    // Quem está mudando de lugar não ocupa o próprio lugar.
    let menos = format!("de=2037-03-09&dias=1&minuto=490&menos={}", feito["id"].as_str().unwrap());
    assert_eq!(vagas(&menos).await.len(), 1);
    let b = json!({ "inicio": segunda[2], "fim": segunda[3], "motivo": "Limpeza" });
    assert_eq!(
        p.b.pede(0, Cargo::Recepcao, "POST", "/agenda/bloqueios", Some(b)).await.0,
        StatusCode::CREATED
    );
    assert_eq!(vagas("de=2037-03-09&dias=1").await, [segunda[1], segunda[3]]);
    assert_eq!(vagas(&format!("de=2037-03-09&dias=1&profissional_id={}", p.davi)).await.len(), 0);
    assert_eq!(vagas("de=2037-03-01&dias=42").await.len(), 60);
    // Ano que o banco não soma não vira erro interno.
    let longe = format!("/agenda/vagas?tipo_id={}&de=9999-12-31", p.tipos[0]);
    assert_eq!(p.b.pede(0, Cargo::Recepcao, "GET", &longe, None).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let r =
        p.b.pede(
            0,
            Cargo::Recepcao,
            "GET",
            &format!("/agenda/vagas?tipo_id={}&de=2037-03-09&dias=43", p.tipos[0]),
            None,
        )
        .await;
    assert_eq!(r.0, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn agenda_no_papel(dono: PgPool) {
    use Cargo::{Financeiro, Gerencia, Profissional, Recepcao};
    let p = palco(dono).await;
    let (b, casa) = (&p.b, &p.b.casas[0]);
    let c = p.marcado(DEZ).await;
    p.move_(&c, json!({ "versao": 1, "nota": "Assunto delicado" })).await;
    let sai = p.marcado("2026-12-21T14:00:00Z").await;
    p.anda(&sai, Recepcao, json!({ "versao": 1, "para": "cancelado", "motivo": "Viajou" })).await;
    sqlx::query("insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) values ($1, gen_random_uuid(), $2, 1, 540, 720)")
        .bind(casa.id).bind(casa.profissional).execute(&b.dono).await.unwrap();

    let dia = "/agenda/papel?de=2026-12-21";
    let (st, t) = b.papel(0, Recepcao, dia).await;
    assert_eq!(st, StatusCode::OK, "{t}");
    for tem in ["Dra. Marina Falcão", "10:00", "Nair Coelho", "Consulta", "A confirmar"] {
        assert!(t.contains(tem), "falta {tem}: {t}");
    }
    assert!(!t.contains("Assunto delicado"), "a nota é de quem trabalha aqui: {t}");
    assert_eq!(t.matches("Nair Coelho").count(), 1, "cancelado não sai: {t}");
    assert!(!t.contains("Davi"), "quem não atende no dia não gasta folha: {t}");
    assert!(b.papel(0, Recepcao, &format!("{dia}&profissional_id={}", p.davi)).await.1.contains("Davi"));

    let (st, t) = b.papel(0, Profissional, &format!("{dia}&dias=7")).await;
    assert_eq!(st, StatusCode::OK, "{t}");
    assert!(t.contains("Nair Coelho") && !t.contains("Horário livre"), "{t}");
    assert_eq!(b.impressos(0, "agenda").await, 3);
    // A observação só sai quando quem imprime pede, no dia e na semana.
    for q in ["&notas=true", "&notas=true&dias=7"] {
        let (st, t) = b.papel(0, Recepcao, &format!("{dia}{q}")).await;
        assert!(st == StatusCode::OK && t.contains("Assunto delicado"), "{t}");
        assert!(!b.papel(1, Gerencia, &format!("{dia}{q}")).await.1.contains("Assunto"));
    }

    for q in ["&dias=0", "&dias=8"] {
        assert_eq!(b.papel(0, Recepcao, &format!("{dia}{q}")).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }
    // O vizinho recebe a folha dele, sem ninguém daqui, e não alcança a agenda de quem atende aqui.
    let (st, t) = b.papel(1, Gerencia, dia).await;
    assert!(st == StatusCode::OK && !t.contains("Nair"), "{t}");
    b.papel_do_vizinho(&format!("{dia}&profissional_id={}", casa.profissional)).await;
    let ve = casa.pessoas.contains_key(&Financeiro) && b.papel(0, Financeiro, dia).await.0 == StatusCode::OK;
    let tela = b.pede(0, Financeiro, "GET", "/agenda?de=2026-12-21&ate=2026-12-21", None).await.0;
    assert_eq!(ve, tela == StatusCode::OK, "o papel abre para quem abre a tela");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn comprovante_de_agendamento_e_de_presenca(dono: PgPool) {
    use Cargo::{Enfermagem, Recepcao};
    let p = palco(dono).await;
    let c = p.marcado(DEZ).await;
    let rota = format!("/compromissos/{}/comprovante", c["id"].as_str().unwrap());
    let presenca = format!("{rota}?de=comparecimento");
    for r in [rota.clone(), format!("{rota}?papel=bobina")] {
        let (st, t) = p.b.papel(0, Recepcao, &r).await;
        assert_eq!(st, StatusCode::OK, "{t}");
        for tem in ["Nair Coelho", "21 de dezembro de 2026", "10:00", "Dra. Marina Falcão"] {
            assert!(t.contains(tem), "falta {tem}: {t}");
        }
    }
    let (st, t) = p.b.papel(0, Recepcao, &presenca).await;
    assert!(st == StatusCode::CONFLICT && t.contains("sem_chegada"), "{t}");
    for (v, para) in [(1, "chegou"), (2, "atendimento"), (3, "finalizado")] {
        assert_eq!(p.anda(&c, Enfermagem, json!({ "versao": v, "para": para })).await.0, StatusCode::OK);
    }
    for r in [presenca.clone(), format!("{presenca}&papel=bobina")] {
        let (st, t) = p.b.papel(0, Recepcao, &r).await;
        assert_eq!(st, StatusCode::OK, "{t}");
        assert!(t.to_lowercase().contains("comparecimento") && t.contains("Nair Coelho"), "{t}");
        assert!(!t.contains("Marina"), "não diz com quem foi: {t}");
    }
    assert_eq!(p.b.impressos(0, "compromisso").await, 4);
    p.b.papel_do_vizinho(&rota).await;
    p.b.papel_do_vizinho(&presenca).await;

    let c = p.marcado("2026-12-21T14:00:00Z").await;
    p.anda(&c, Recepcao, json!({ "versao": 1, "para": "cancelado", "motivo": "Viajou" })).await;
    let rota = format!("/compromissos/{}/comprovante", c["id"].as_str().unwrap());
    let (st, t) = p.b.papel(0, Recepcao, &rota).await;
    assert!(st == StatusCode::CONFLICT && t.contains("horario_cancelado"), "{t}");
}

/// Confirmou para um dia, e a consulta foi para outro: a confirmação era daquele dia, e a clínica pergunta de novo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_confirmou_e_mudou_de_dia_volta_a_marcado(dono: PgPool) {
    let p = palco(dono).await;
    let c = p.marcado(DEZ).await;
    p.anda(&c, Cargo::Recepcao, json!({ "versao": 1, "para": "confirmado" })).await;
    let (_, m) = p.move_(&c, json!({ "versao": 2, "inicio": "2026-12-21T14:00:00Z" })).await;
    assert_eq!(m["situacao"], "confirmado", "outra hora do mesmo dia: continua confirmado");
    let (_, m) = p.move_(&c, json!({ "versao": 3, "inicio": "2026-12-22T14:00:00Z" })).await;
    assert_eq!(m["situacao"], "marcado", "{m}");
}
