#![allow(clippy::unwrap_used)]
//! A agenda que responde: vaga que não se perde, confirmação com memória, teto de encaixes, quem é a pessoa e onde vaza.
mod comum;

use axum::http::StatusCode;
use comum::{Palco, codigo, com, daqui, palco};
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::{Executor, PgPool};

fn dia(n: i64, h: u8) -> String {
    let d = time::OffsetDateTime::now_utc().date() + time::Duration::days(n);
    format!("{d}T{h:02}:00:00Z")
}

async fn cancela(p: &Palco, c: &Value) {
    let (st, r) = p
        .anda(
            c,
            Cargo::Recepcao,
            json!({ "versao": c["versao"], "para": "cancelado", "motivo": "Vai viajar" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{r}");
}

async fn abertas(p: &Palco) -> Vec<Value> {
    let (st, r) = p.b.pede(0, Cargo::Recepcao, "GET", "/agenda/abertas", None).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["itens"].as_array().unwrap().clone()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_vaga_fica_ate_alguem_fechar(dono: PgPool) {
    use Cargo::{Enfermagem, Recepcao};
    let p = palco(dono).await;
    p.expediente(0, 1440).await;
    let casa = &p.b.casas[0];
    let c = p.marcado(&dia(2, 14)).await;
    let longe = p.marcado(&dia(30, 14)).await;
    cancela(&p, &longe).await;
    assert!(abertas(&p).await.is_empty(), "a vaga de daqui a um mês se preenche sozinha");
    cancela(&p, &c).await;
    let cancelamento = p.b.passo(0).await;
    let v = abertas(&p).await;
    assert_eq!((v.len(), &v[0]["de"]["nome"], &v[0]["dono"]), (1, &json!("Nair Coelho"), &Value::Null));
    let id = v[0]["id"].as_str().unwrap();
    let rota = format!("/agenda/abertas/{id}");

    // Pegar, com a outra recepção clicando junto: só uma fica com ela.
    let pega = json!({ "versao": v[0]["versao"], "faz": "pega" });
    let (a, b) = tokio::join!(
        p.b.pede(0, Recepcao, "POST", &rota, Some(pega.clone())),
        p.b.pede(0, Recepcao, "POST", &rota, Some(pega.clone()))
    );
    let certos = [a.0, b.0].iter().filter(|s| **s == StatusCode::OK).count();
    assert_eq!(certos, 1, "{a:?} {b:?}");
    assert_eq!(p.b.pede(0, Enfermagem, "POST", &rota, Some(pega.clone())).await.0, StatusCode::FORBIDDEN);
    assert_eq!(p.b.pede(1, Recepcao, "POST", &rota, Some(pega)).await.0, StatusCode::NOT_FOUND);

    // Chamar com prazo, e a mesma pessoa não é chamada duas vezes.
    let chama = json!({ "id": novo_id(), "paciente_id": casa.paciente, "por": "ligacao", "minutos": 60 });
    let chamados = format!("{rota}/chamados");
    let (r, _) = p.b.vai_e_volta(Recepcao, "POST", &chamados, chama.clone()).await;
    assert_eq!(r["chamados"].as_array().unwrap().len(), 1, "{r}");
    let r = p.b.pede(0, Recepcao, "POST", &chamados, Some(chama.clone())).await;
    assert_eq!(r.0, StatusCode::CREATED, "{r:?}");
    assert_eq!(p.b.pede(1, Recepcao, "POST", &chamados, Some(chama.clone())).await.0, StatusCode::NOT_FOUND);
    let outra = p.b.pede(0, Recepcao, "POST", &chamados, Some(com(chama, json!({ "id": novo_id() })))).await;
    assert_eq!(codigo(&outra), "ja_chamado");
    // Duas fichas chamadas para a mesma vaga não se juntam antes de uma delas responder.
    let gemea = novo_id();
    let impede: Option<String> = {
        let mut tx = p.b.dono.begin().await.unwrap();
        sqlx::query("select set_config('app.clinica', $1, true)")
            .bind(casa.id.to_string())
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Nair C.')")
            .bind(casa.id)
            .bind(gemea)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query(
            "insert into vaga_chamados (clinica_id, id, vaga_id, paciente_id, usuario_id, responder_ate, por) \
             select clinica_id, $1, vaga_id, $2, usuario_id, responder_ate, por from vaga_chamados",
        )
        .bind(novo_id())
        .bind(gemea)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query_scalar("select impede_juntar($1, $2)")
            .bind(gemea)
            .bind(casa.paciente)
            .fetch_one(&mut *tx)
            .await
            .unwrap()
    };
    assert_eq!(impede.as_deref(), Some("mesma_vaga"));
    let chamado = &abertas(&p).await[0]["chamados"][0];
    let responde = format!("/agenda/chamados/{}", chamado["id"].as_str().unwrap());
    let nao = json!({ "versao": chamado["versao"], "resposta": "recusou" });
    let (r, _) = p.b.vai_e_volta(Recepcao, "PATCH", &responde, nao.clone()).await;
    assert_eq!(r["chamados"][0]["resposta"], "recusou");
    assert_eq!(p.b.pede(1, Recepcao, "PATCH", &responde, Some(nao)).await.0, StatusCode::NOT_FOUND);

    // Alguém entrou no lugar: a vaga some sozinha. Saiu de novo: ela volta do começo, sem os chamados de antes.
    let novo = p.marcado(&dia(2, 14)).await;
    assert!(abertas(&p).await.is_empty());
    let r =
        p.b.pede(
            0,
            Recepcao,
            "POST",
            &chamados,
            Some(json!({ "paciente_id": casa.paciente, "por": "ligacao", "minutos": 60 })),
        )
        .await;
    assert_eq!(codigo(&r), "vaga_preenchida");
    cancela(&p, &novo).await;
    let v = abertas(&p).await;
    assert_eq!((v.len(), &v[0]["dono"], v[0]["chamados"].as_array().unwrap().len()), (1, &Value::Null, 0));

    // Quem foi chamado na rodada de antes e não respondeu pode ser chamado nesta.
    let chama = json!({ "paciente_id": casa.paciente, "por": "ligacao", "minutos": 60 });
    p.b.dono.execute("update vaga_chamados set resposta = null").await.unwrap();
    let r = p.b.vai_e_volta(Recepcao, "POST", &chamados, chama.clone()).await.0;
    assert_eq!(r["chamados"].as_array().unwrap().len(), 1, "{r}");
    let r = p.b.pede(0, Recepcao, "POST", &chamados, Some(chama.clone())).await;
    assert_eq!(r.0, StatusCode::CREATED, "{r:?}");
    assert_eq!(codigo(&p.b.pede(0, Recepcao, "POST", &chamados, Some(chama)).await), "ja_chamado");
    let v = abertas(&p).await;

    // Fechar sem preencher, e desfazer.
    let fecha = json!({ "versao": v[0]["versao"], "faz": "fecha", "motivo": "Vai estudar" });
    p.b.vai_e_volta(Recepcao, "POST", &rota, fecha.clone()).await;
    let fecha = com(fecha, json!({ "versao": abertas(&p).await[0]["versao"] }));
    assert_eq!(p.b.pede(0, Recepcao, "POST", &rota, Some(fecha)).await.0, StatusCode::OK);
    assert!(abertas(&p).await.is_empty());
    // O primeiro cancelamento ainda se desfaz, mesmo com tanta coisa depois da vaga.
    let (st, r) = p.b.volta(0, Recepcao, cancelamento, "desfazer").await;
    assert_eq!(st, StatusCode::OK, "{r}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mudar_de_dia_abre_vaga_e_mudar_de_hora_nao(dono: PgPool) {
    let p = palco(dono).await;
    p.expediente(0, 1440).await;
    let c = p.marcado(&dia(2, 14)).await;
    let (st, c) = p.move_(&c, json!({ "versao": 1, "nota": "Vem de cadeira de rodas" })).await;
    assert_eq!((st, abertas(&p).await.len()), (StatusCode::OK, 0));
    let (_, c) = p.move_(&c, json!({ "versao": c["versao"], "duracao_min": 60 })).await;
    assert_eq!(abertas(&p).await.len(), 0);
    let (st, _) = p.move_(&c, json!({ "versao": c["versao"], "inicio": dia(4, 14) })).await;
    assert_eq!((st, abertas(&p).await.len()), (StatusCode::OK, 1));
    let passo = p.b.passo(0).await;
    p.b.volta(0, Cargo::Recepcao, passo, "desfazer").await;
    assert_eq!(abertas(&p).await.len(), 0, "a pessoa voltou para o lugar");
}

/// A hora limite vale para quem marcou antes dela. Quem marcou agora há pouco acabou de dizer que vem.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn horario_marcado_depois_do_limite_nao_nasce_vencido(dono: PgPool) {
    let p = palco(dono).await;
    let c = p.marcado(&dia(2, 14)).await;
    let poe = async |marcou: &str| {
        p.b.dono
            .execute(sqlx::AssertSqlSafe(format!(
                "update compromissos set inicio = now() + interval '20 minutes', fim = now() + interval '50 minutes', \
                   criado_em = now() - interval '{marcou}'"
            )))
            .await
            .unwrap();
        // Das 21h à meia-noite daqui, o dia de Londres já é amanhã, e o horário de daqui a pouco ainda é de hoje.
        let rota = format!("/agenda/confirmacoes?de={}&ate={}", &dia(-1, 0)[..10], &dia(5, 0)[..10]);
        let (st, r) = p.b.pede(0, Cargo::Recepcao, "GET", &rota, None).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        r["itens"][0].clone()
    };
    let f = poe("1 minute").await;
    assert_eq!(
        (&f["compromisso_id"], &f["passou"], &f["ate"]),
        (&c["id"], &json!(false), &f["inicio"]),
        "{f}"
    );
    assert_eq!(
        poe("20 days").await["passou"],
        true,
        "quem marcou antes do limite e não respondeu continua vencido"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_confirmacao_tem_memoria(dono: PgPool) {
    use Cargo::{Financeiro, Recepcao};
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    let c = p.marcado(&dia(2, 14)).await;
    let fila = || async {
        let rota = format!("/agenda/confirmacoes?de={}&ate={}", &dia(0, 0)[..10], &dia(5, 0)[..10]);
        let (st, r) = p.b.pede(0, Recepcao, "GET", &rota, None).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        r["itens"].as_array().unwrap().clone()
    };
    let f = fila().await;
    assert_eq!((f.len(), &f[0]["ultimo"], &f[0]["aceita_mensagem"]), (1, &Value::Null, &json!(true)));
    let rota = format!("/agenda/compromissos/{}/pedido", c["id"].as_str().unwrap());
    let pede = json!({ "id": novo_id(), "por": "mensagem" });
    p.b.vai_e_volta(Recepcao, "POST", &rota, pede.clone()).await;
    assert_eq!(p.b.pede(0, Recepcao, "POST", &rota, Some(pede.clone())).await.0, StatusCode::CREATED);
    let f = fila().await;
    assert_eq!((&f[0]["ultimo"]["por"], &f[0]["quantos"]), (&json!("mensagem"), &json!(1)), "{f:?}");
    assert!(f[0]["ultimo"]["quem"].is_string());
    assert_eq!(p.b.pede(1, Recepcao, "POST", &rota, Some(pede.clone())).await.0, StatusCode::NOT_FOUND);
    assert_eq!(p.b.pede(0, Financeiro, "POST", &rota, Some(pede)).await.0, StatusCode::FORBIDDEN);

    // O pedido que saiu pela fila de mensagens conta igual.
    sqlx::query("insert into mensagens (clinica_id, id, paciente_id, texto, situacao, assunto, assunto_id, enviada_em, criada_em) \
                 values ($1, gen_random_uuid(), $2, 'Confirma?', 'enviada', 'confirmacao', $3::uuid, now() + interval '1 minute', now())")
        .bind(casa.id).bind(casa.paciente).bind(c["id"].as_str().unwrap()).execute(&p.b.dono).await.unwrap();
    let f = fila().await;
    assert_eq!((&f[0]["quantos"], &f[0]["ultimo"]["quem"]), (&json!(2), &Value::Null), "{f:?}");

    // Mudou de hora: o que se perguntou foi a hora antiga, por qualquer caminho.
    let d = p.marcado(&dia(3, 14)).await;
    sqlx::query("insert into mensagens (clinica_id, id, paciente_id, texto, situacao, assunto, assunto_id, enviada_em, criada_em) \
                 values ($1, gen_random_uuid(), $2, 'Confirma?', 'enviada', 'confirmacao', $3::uuid, now(), now())")
        .bind(casa.id).bind(casa.paciente).bind(d["id"].as_str().unwrap()).execute(&p.b.dono).await.unwrap();
    assert_eq!(fila().await[1]["quantos"], 1);
    p.move_(&d, json!({ "versao": 1, "inicio": dia(4, 14) })).await;
    let f = fila().await;
    assert_eq!((&f[1]["quantos"], &f[1]["ultimo"]), (&json!(0), &Value::Null), "{f:?}");
    p.b.dono
        .execute("delete from mensagens where texto = 'Confirma?' and enviada_em = criada_em")
        .await
        .unwrap();
    let (_, d) =
        p.b.pede(0, Recepcao, "GET", &format!("/agenda/compromissos/{}", d["id"].as_str().unwrap()), None)
            .await;
    cancela(&p, &d).await;

    // Quem disse que não quer mensagem: o servidor recusa, e ligar continua podendo.
    sqlx::query("insert into consentimentos (clinica_id, id, paciente_id, finalidade, aceita, origem) values ($1, gen_random_uuid(), $2, 'mensagens', false, 'balcão')")
        .bind(casa.id).bind(casa.paciente).execute(&p.b.dono).await.unwrap();
    let r = p.b.pede(0, Recepcao, "POST", &rota, Some(json!({ "por": "mensagem" }))).await;
    assert_eq!(codigo(&r), "paciente_nao_quer");
    let r =
        p.b.pede(0, Recepcao, "POST", &rota, Some(json!({ "por": "ligacao", "resposta": "nao_atendeu" })))
            .await;
    assert_eq!(r.0, StatusCode::CREATED);
    assert_eq!(fila().await[0]["aceita_mensagem"], false);

    // Confirmou: sai da fila, e não há mais o que pedir.
    p.anda(&c, Recepcao, json!({ "versao": 1, "para": "confirmado" })).await;
    assert!(fila().await.is_empty());
    let r = p.b.pede(0, Recepcao, "POST", &rota, Some(json!({ "por": "ligacao" }))).await;
    assert_eq!(codigo(&r), "passo_invalido");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_teto_de_encaixes_segura_duas_recepcoes(dono: PgPool) {
    use Cargo::{Gerencia, Recepcao};
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    sqlx::query("update profissionais set encaixes_dia = 1 where id = $1")
        .bind(casa.profissional)
        .execute(&p.b.dono)
        .await
        .unwrap();
    p.marcado(&dia(2, 14)).await;
    let encaixe = com(p.pedido(&dia(2, 14)), json!({ "encaixe": true }));
    let (a, b) = tokio::join!(p.marca(encaixe.clone()), p.marca(encaixe.clone()));
    let certos = [a.0, b.0].iter().filter(|s| **s == StatusCode::CREATED).count();
    assert_eq!(certos, 1, "{a:?} {b:?}");
    let recusado = if a.0 == StatusCode::CREATED { &b } else { &a };
    assert_eq!(codigo(recusado), "teto_de_encaixe");
    let q = format!(
        "/agenda/encaixe?profissional_id={}&tipo_id={}&inicio={}",
        casa.profissional,
        p.tipos[0],
        dia(2, 14)
    );
    let (st, r) = p.b.pede(0, Recepcao, "GET", &q, None).await;
    assert_eq!((st, &r["teto"], &r["encaixes"]), (StatusCode::OK, &json!(1), &json!(1)), "{r}");
    // Outro dia tem a conta dele, e só a gerência passa do limite.
    assert_eq!(p.marca(com(p.pedido(&dia(3, 14)), json!({ "encaixe": true }))).await.0, StatusCode::CREATED);
    let acima = com(encaixe, json!({ "acima_do_teto": true }));
    assert_eq!(p.marca(acima.clone()).await.0, StatusCode::FORBIDDEN);
    let (st, r) = p.b.pede(0, Gerencia, "POST", "/agenda/compromissos", Some(acima)).await;
    assert_eq!(st, StatusCode::CREATED, "{r}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_espera_guarda_quando_a_pessoa_pode(dono: PgPool) {
    use Cargo::{Enfermagem, Recepcao};
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    let e = json!({ "paciente_id": casa.paciente, "tipo_id": p.tipos[0], "dias": [4, 2, 2], "periodos": ["tarde"], "aviso_min": 120 });
    let (st, e) = p.b.pede(0, Recepcao, "POST", "/agenda/espera", Some(e)).await;
    assert_eq!(
        (st, &e["dias"], &e["periodos"], &e["aviso_min"]),
        (StatusCode::CREATED, &json!([2, 4]), &json!(["tarde"]), &json!(120))
    );
    let rota = format!("/agenda/espera/{}", e["id"].as_str().unwrap());
    let muda =
        json!({ "versao": 1, "dias": [0, 1, 2, 3, 4, 5, 6], "periodos": ["manha"], "aviso_min": 1440 });
    let (m, _) = p.b.vai_e_volta(Recepcao, "PATCH", &rota, muda.clone()).await;
    assert_eq!((&m["dias"], &m["periodos"]), (&Value::Null, &json!(["manha"])));
    assert_eq!(p.b.pede(1, Recepcao, "PATCH", &rota, Some(muda.clone())).await.0, StatusCode::NOT_FOUND);
    assert_eq!(p.b.pede(0, Enfermagem, "PATCH", &rota, Some(muda.clone())).await.0, StatusCode::FORBIDDEN);
    assert_eq!(codigo(&p.b.pede(0, Recepcao, "PATCH", &rota, Some(muda)).await), "versao_antiga");
    let ruim = json!({ "versao": 9, "dias": [9] });
    assert_eq!(codigo(&p.b.pede(0, Recepcao, "PATCH", &rota, Some(ruim)).await), "quando_invalido");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn diz_quem_e_sem_barrar_ninguem(dono: PgPool) {
    use Cargo::Recepcao;
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    for (atras, como) in [(40, "finalizado"), (20, "faltou"), (400, "faltou")] {
        let c = p.marcado(&dia(-atras, 14)).await;
        sqlx::query("update compromissos set situacao = $2 where id = $1::uuid")
            .bind(c["id"].as_str().unwrap())
            .bind(como)
            .execute(&p.b.dono)
            .await
            .unwrap();
    }
    p.marcado(&dia(3, 14)).await;
    let rota = format!("/agenda/quem/{}", casa.paciente);
    let (st, r) = p.b.pede(0, Recepcao, "GET", &rota, None).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!((&r["faltas_ano"], &r["ultima_visita"]), (&json!(1), &json!(dia(-40, 14)[..10])));
    assert_eq!(r["proximos"].as_array().unwrap().len(), 1);
    assert_eq!(p.b.pede(1, Recepcao, "GET", &rota, None).await.0, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mostra_onde_a_agenda_vaza(dono: PgPool) {
    use Cargo::{Enfermagem, Gerencia, Recepcao};
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    sqlx::query("insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) select $1, gen_random_uuid(), $2, d, 600, 720 from generate_series(0, 6) d")
        .bind(casa.id).bind(casa.profissional).execute(&p.b.dono).await.unwrap();
    sqlx::query("update tipos_atendimento set preco = 20000 where id = $1")
        .bind(p.tipos[0])
        .execute(&p.b.dono)
        .await
        .unwrap();
    // Há dois dias, das 10h às 12h: veio às 10h, faltou às 11h. Na véspera, desmarcou às 10h em cima da hora.
    for (atras, h, como) in [(2, 13, "finalizado"), (2, 14, "faltou"), (3, 13, "cancelado")] {
        let c = p.marcado(&dia(-atras, h)).await;
        sqlx::query("update compromissos set situacao = $2, cancelado_em = case when $2 = 'cancelado' then inicio - interval '2 hours' end where id = $1::uuid")
            .bind(c["id"].as_str().unwrap()).bind(como).execute(&p.b.dono).await.unwrap();
    }
    sqlx::query(
        "update compromissos set cancelado_em = inicio - interval '2 hours' where situacao = 'cancelado'",
    )
    .execute(&p.b.dono)
    .await
    .unwrap();
    let rota = format!(
        "/agenda/vazamento?de={}&ate={}&profissional_id={}",
        &dia(-3, 0)[..10],
        &dia(-2, 0)[..10],
        casa.profissional
    );
    let (st, r) = p.b.pede(0, Gerencia, "GET", &rota, None).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let soma = |campo: &str| -> i64 {
        r["celulas"].as_array().unwrap().iter().map(|c| c["conta"][campo].as_i64().unwrap()).sum()
    };
    assert_eq!(
        (soma("aberto_min"), soma("usado_min"), soma("falta_min"), soma("desmarcou_min"), soma("vazio_min")),
        (240, 30, 30, 30, 150),
        "{r}"
    );
    // Trinta minutos renderam 200 reais: a hora vale 400.
    assert_eq!(r["hora_vale"], 40000);
    let vazio: i64 =
        r["celulas"].as_array().unwrap().iter().map(|c| c["valor"]["vazio"].as_i64().unwrap()).sum();
    assert_eq!(vazio, 100_000);
    // Quem não vê dinheiro vê os minutos, sem um real.
    let (st, r) = p.b.pede(0, Recepcao, "GET", &rota, None).await;
    assert_eq!((st, &r["hora_vale"]), (StatusCode::OK, &Value::Null));
    assert!(!r.to_string().contains("valor"), "{r}");
    assert_eq!(p.b.pede(0, Enfermagem, "GET", &rota, None).await.0, StatusCode::FORBIDDEN);
    let (_, r) = p.b.pede(1, Gerencia, "GET", &rota, None).await;
    assert_eq!(r["celulas"].as_array().unwrap().len(), 0, "a outra clínica não vê nada desta");
}

/// O encaixe e a presença vão junto na troca, e nenhum dos dois pode enganar o dia de ninguém.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_troca_respeita_o_teto_e_a_chegada(dono: PgPool) {
    let p = palco(dono).await;
    sqlx::query("update profissionais set encaixes_dia = 1 where id = $1")
        .bind(p.b.casas[0].profissional)
        .execute(&p.b.dono)
        .await
        .unwrap();
    // Com estatística, como em todo banco de verdade, a ordem em que o banco mexe nas duas linhas é outra.
    sqlx::raw_sql("vacuum analyze compromissos").execute(&p.b.dono).await.unwrap();
    let normal = p.marcado(&dia(2, 14)).await;
    let (st, encaixe) = p.marca(com(p.pedido(&dia(2, 16)), json!({ "encaixe": true }))).await;
    assert_eq!(st, StatusCode::CREATED, "{encaixe}");
    // O dia já tem o encaixe que cabe, e trocar os dois de lugar não põe mais nenhum.
    for (a, b) in [(&normal, &encaixe), (&encaixe, &normal)] {
        let um = |c: &Value, v: i32| json!({ "id": c["id"], "versao": v });
        let v = if a == &normal { 1 } else { 2 };
        let (st, r) = p
            .b
            .pede(0, Cargo::Recepcao, "POST", "/agenda/trocar", Some(json!({ "a": um(a, v), "b": um(b, v) })))
            .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["itens"].as_array().unwrap().iter().filter(|c| c["encaixe"] == true).count(), 1, "{r}");
    }

    // Um encaixe pelo outro, de dois dias já no teto: cada dia continua com um.
    let (st, outro) = p.marca(com(p.pedido(&dia(3, 16)), json!({ "encaixe": true }))).await;
    assert_eq!(st, StatusCode::CREATED, "{outro}");
    let troca = json!({ "a": { "id": encaixe["id"], "versao": 3 }, "b": { "id": outro["id"], "versao": 1 } });
    let (st, r) = p.b.pede(0, Cargo::Recepcao, "POST", "/agenda/trocar", Some(troca)).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    // E o teto segue valendo para quem chega depois.
    let r = p.marca(com(p.pedido(&dia(3, 18)), json!({ "encaixe": true }))).await;
    assert_eq!(codigo(&r), "teto_de_encaixe");

    // Chegou hoje e trocou com alguém de outro dia: não fica esperando na recepção do dia novo.
    p.meio_dia().await;
    let normal = p.marcado(&daqui(30)).await;
    let (st, chegou) = p.anda(&normal, Cargo::Recepcao, json!({ "versao": 1, "para": "chegou" })).await;
    assert_eq!(st, StatusCode::OK, "{chegou}");
    let longe = p.marcado(&dia(4, 14)).await;
    let troca = json!({ "a": { "id": normal["id"], "versao": 2 }, "b": { "id": longe["id"], "versao": 1 } });
    let (r, _) = p.b.vai_e_volta(Cargo::Recepcao, "POST", "/agenda/trocar", troca).await;
    let c = r["itens"].as_array().unwrap().iter().find(|c| c["id"] == normal["id"]).unwrap();
    assert_eq!((&c["situacao"], &c["chegou_em"]), (&json!("marcado"), &Value::Null), "{r}");
}

/// A vaga que a lista oferece é a que `GET /agenda/vagas` deixaria marcar: dentro do expediente e da clínica aberta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vaga_fora_do_expediente_nao_se_oferece(dono: PgPool) {
    let p = palco(dono).await;
    p.expediente(480, 720).await;
    // Um encaixe de madrugada, um que passa do fim do turno e um no meio da manhã.
    for (h, dentro) in [(6, false), (15, false), (14, true)] {
        let c = p.marcado(&dia(2, h)).await;
        cancela(&p, &c).await;
        assert_eq!(!abertas(&p).await.is_empty(), dentro, "{h}h UTC");
    }
    let v = abertas(&p).await.remove(0);
    sqlx::query("insert into horarios_clinica (clinica_id, dia, de_min, ate_min) select $1, d, 480, 660 from generate_series(0, 6) d")
        .bind(p.b.casas[0].id).execute(&p.b.dono).await.unwrap();
    assert!(abertas(&p).await.is_empty(), "a clínica fecha antes do fim da vaga");
    let chama = json!({ "paciente_id": p.b.casas[0].paciente, "por": "ligacao", "minutos": 60 });
    let rota = format!("/agenda/abertas/{}/chamados", v["id"].as_str().unwrap());
    assert_eq!(codigo(&p.b.pede(0, Cargo::Recepcao, "POST", &rota, Some(chama)).await), "vaga_preenchida");
}
