use nucleo::Cargo::{Enfermagem, Gerencia, Profissional, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;
use uuid::Uuid;

use crate::comum::{Palco, e, palco};

pub async fn liga(p: &Palco) {
    p.b.atende(&["fisioterapia"]).await;
    p.sql("insert into tipos_atendimento (clinica_id, id, nome, duracao_min) select id, gen_random_uuid(), 'Sessão', 60 from clinicas").await;
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select id, 'pacotes', 'ligado' from clinicas")
        .execute(&p.b.dono)
        .await
        .unwrap();
}
async fn tipo(p: &Palco) -> Uuid {
    sqlx::query_scalar("select id from tipos_atendimento where clinica_id = $1 order by id limit 1")
        .bind(p.b.casas[0].id)
        .fetch_one(&p.b.dono)
        .await
        .unwrap()
}
/// Um horário de hoje, com a sala ocupada só por ele.
pub async fn marca(p: &Palco, hora: i32) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, criado_por) \
         values ($1, $2, $3, $4, $5, ($6::date + make_interval(hours => $7)) at time zone 'America/Sao_Paulo', \
                 ($6::date + make_interval(hours => $7 + 1)) at time zone 'America/Sao_Paulo', 'atendimento', true, $8)",
    )
    .bind(p.b.casas[0].id)
    .bind(id)
    .bind(p.b.casas[0].paciente)
    .bind(p.b.casas[0].profissional)
    .bind(tipo(p).await)
    .bind(p.hoje)
    .bind(hora)
    .bind(p.b.casas[0].pessoas[&Recepcao].id)
    .execute(&p.b.dono)
    .await
    .unwrap();
    id
}
pub async fn poe(p: &Palco, c: Uuid, situacao: &str) {
    sqlx::query("update compromissos set situacao = $2 where id = $1")
        .bind(c)
        .bind(situacao)
        .execute(&p.b.dono)
        .await
        .unwrap();
}
fn venda(p: &Palco) -> Value {
    json!({ "paciente_id": p.b.casas[0].paciente, "nome": "Três sessões", "total": 3, "preco": 100_000, "parcelas": 2,
        "validade": (p.hoje + Duration::days(90)).to_string() })
}

/// Clínica cheia: a tela mostra os primeiros, diz quantos faltam, e o total da casa conta todos.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_soma_da_casa_conta_todos_os_pacotes(dono: PgPool) {
    let p = palco(dono).await;
    liga(&p).await;
    sqlx::query(
        "insert into pacotes (clinica_id, id, paciente_id, nome, total, preco, vendido_em, pago_antes, criado_por) \
         select $1, gen_random_uuid(), $2, 'Dez sessões', 10, 100000, $3, 100000, $4 from generate_series(1, 503)",
    )
    .bind(p.b.casas[0].id)
    .bind(p.b.casas[0].paciente)
    .bind(p.hoje)
    .bind(p.b.casas[0].pessoas[&Recepcao].id)
    .execute(&p.b.dono)
    .await
    .unwrap();
    let v = p.certo(Gerencia, "GET", "/pacotes-vendidos", Value::Null).await;
    assert_eq!((v["itens"].as_array().unwrap().len(), &v["mais"]), (500, &json!(3)));
    assert_eq!((&v["soma"]["sessoes"], &v["soma"]["a_atender"]), (&json!(5030), &json!(50_300_000)));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vende_atende_e_para_com_a_conta_certa(dono: PgPool) {
    let p = palco(dono).await;
    assert_eq!(p.erro(Gerencia, "GET", "/pacotes-vendidos", Value::Null).await.0, 403, "desligado");
    liga(&p).await;
    p.barrados(&[Enfermagem, Profissional], "GET", "/pacotes-vendidos", Value::Null).await;
    p.barrados(&[Enfermagem, Profissional], "POST", "/pacotes-vendidos", venda(&p)).await;
    let v = p.certo(Recepcao, "POST", "/pacotes-vendidos", venda(&p)).await;
    let rota = format!("/pacotes-vendidos/{}", v["id"].as_str().unwrap());
    p.vizinho("GET", &rota, Value::Null).await;
    assert_eq!((&v["a_receber"], &v["pago"], &v["a_atender"]), (&json!(100_000), &json!(0), &json!(0)));

    // Entra a primeira parcela: 500 pagos, nada feito ainda.
    let um = p.certo(Gerencia, "GET", &rota, Value::Null).await;
    assert_eq!(um["parcelas"].as_array().unwrap().len(), 2);
    p.confirma(&json!({ "id": um["parcelas"][0]["id"], "versao": 1 }), 0).await;
    let c = marca(&p, 9).await;
    poe(&p, c, "finalizado").await;
    let v = p.certo(Gerencia, "GET", "/pacotes-vendidos", Value::Null).await;
    let i = &v["itens"][0];
    assert_eq!(
        (&i["feitas"], &i["feito"], &i["a_atender"]),
        (&json!(1), &json!(33_334), &json!(16_666)),
        "{v}"
    );
    assert_eq!((&v["soma"]["a_atender"], &v["soma"]["sessoes"]), (&json!(16_666), &json!(2)));
    // Quem vende e não vê o dinheiro da casa não recebe a soma dela.
    assert_eq!(p.certo(Recepcao, "GET", "/pacotes-vendidos", Value::Null).await["soma"], Value::Null);
    // Reabriu o atendimento: a sessão volta. Finalizou de novo, gasta uma só.
    poe(&p, c, "atendimento").await;
    assert_eq!(p.certo(Gerencia, "GET", "/pacotes-vendidos", Value::Null).await["itens"][0]["feitas"], 0);
    poe(&p, c, "finalizado").await;
    // A segunda foi fora da agenda, e ali a pessoa já fez mais do que pagou.
    let dia = json!({ "id": Uuid::now_v7(), "dia": p.hoje.to_string(), "nota": "Em casa" });
    let r = p.certo(Recepcao, "POST", &format!("{rota}/usos"), dia.clone()).await;
    assert_eq!((&r["feitas"], &r["passou"], &r["a_atender"]), (&json!(2), &json!(16_667), &json!(0)));
    assert_eq!(
        p.certo(Recepcao, "POST", &format!("{rota}/usos"), dia).await["feitas"],
        2,
        "dois cliques contam uma"
    );
    p.vizinho("POST", &format!("{rota}/usos"), json!({ "dia": p.hoje.to_string() })).await;
    let um = p.certo(Gerencia, "GET", &rota, Value::Null).await;
    let uso = um["usos"].as_array().unwrap().iter().find(|u| u["sozinha"] == false).unwrap();
    let tira = format!("{rota}/usos/{}/tirar", uso["id"].as_str().unwrap());
    p.vizinho("POST", &tira, json!({ "versao": 1 })).await;
    assert_eq!(p.certo(Recepcao, "POST", &tira, json!({ "versao": 1 })).await["feitas"], 1);

    // Parar: não devolve mais do que entrou, e a parcela aberta sai do caixa.
    let versao = p.certo(Gerencia, "GET", &rota, Value::Null).await["pacote"]["versao"].clone();
    let para = |quanto: i64| json!({ "versao": versao, "devolver": quanto, "motivo": "Mudou de cidade" });
    let r = format!("{rota}/parar");
    p.barrados(&[Recepcao, Enfermagem, Profissional], "POST", &r, para(0)).await;
    p.vizinho("POST", &r, para(0)).await;
    assert_eq!(p.erro(Gerencia, "POST", &r, para(60_000)).await, e(422, "devolve_demais"));
    let v = p.certo(Gerencia, "POST", &r, para(16_666)).await;
    assert_eq!((&v["a_receber"], &v["devolvido"]), (&json!(0), &json!(16_666)));
    assert_eq!(v["a_devolver"], 16_666);
    let passo = p.b.passo(0).await;
    let sai: Vec<(String, String, i64)> = sqlx::query_as(
        "select tipo, situacao, valor from lancamentos where pacote_id is not null order by tipo, valor, situacao",
    )
    .fetch_all(&p.b.dono)
    .await
    .unwrap();
    assert_eq!(
        sai,
        [("entrada", "cancelado", 50_000), ("entrada", "confirmado", 50_000), ("saida", "previsto", 16_666)]
            .map(|(a, b, c)| (a.to_owned(), b.to_owned(), c))
    );
    // Parado, o atendimento seguinte não gasta nada dele.
    poe(&p, marca(&p, 11).await, "finalizado").await;
    assert_eq!(p.certo(Gerencia, "GET", &rota, Value::Null).await["pacote"]["feitas"], 1);
    let r = p.b.volta(0, Gerencia, passo, "desfazer").await;
    assert!(r.0.is_success(), "{r:?}");
    let v = p.certo(Gerencia, "GET", &rota, Value::Null).await;
    assert_eq!((&v["pacote"]["parado_em"], &v["pacote"]["a_receber"]), (&Value::Null, &json!(50_000)));
    // Paga a devolução, ela deixa de estar "a devolver".
    let de_novo = json!({ "versao": v["pacote"]["versao"], "devolver": 16_666, "motivo": "Mudou de cidade" });
    p.certo(Gerencia, "POST", &format!("{rota}/parar"), de_novo).await;
    p.sql(
        "update lancamentos set situacao = 'confirmado', confirmado_em = now(), confirmado_por = criado_por, forma = 'pix' \
         where tipo = 'saida' and situacao = 'previsto'",
    )
    .await;
    let v = p.certo(Gerencia, "GET", &rota, Value::Null).await;
    assert_eq!((&v["pacote"]["a_devolver"], &v["pacote"]["devolvido"]), (&json!(0), &json!(16_666)));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_baixa_escolhe_o_pacote_que_vence_primeiro(dono: PgPool) {
    let p = palco(dono).await;
    liga(&p).await;
    let vende = async |nome: &str, dias: i64, total: i64, antes: i64| {
        let mut v = venda(&p);
        v["nome"] = json!(nome);
        v["total"] = json!(total);
        v["antes"] = json!(antes);
        v["pago_antes"] = json!(100_000);
        v["validade"] = json!((p.hoje + Duration::days(dias)).to_string());
        p.certo(Recepcao, "POST", "/pacotes-vendidos", v).await["id"].clone()
    };
    let longe = vende("Longe", 200, 5, 0).await;
    let perto = vende("Perto", 20, 5, 4).await;
    let feitas = async |id: &Value| {
        p.certo(Gerencia, "GET", &format!("/pacotes-vendidos/{}", id.as_str().unwrap()), Value::Null).await["pacote"]["feitas"].clone()
    };
    // O que vence antes gasta a última, e só então o outro começa.
    poe(&p, marca(&p, 9).await, "finalizado").await;
    assert_eq!((feitas(&perto).await, feitas(&longe).await), (json!(5), json!(0)));
    poe(&p, marca(&p, 10).await, "finalizado").await;
    assert_eq!((feitas(&perto).await, feitas(&longe).await), (json!(5), json!(1)));
    let r = format!("/pacotes-vendidos/{}/usos", perto.as_str().unwrap());
    assert_eq!(
        p.erro(Recepcao, "POST", &r, json!({ "dia": p.hoje.to_string() })).await,
        e(409, "pacote_acabou")
    );
    // Pago antes da Silvea não vira lançamento.
    assert_eq!(p.conta("select count(*) from lancamentos").await, 0);
    // Vencido não gasta sozinho.
    p.sql("update pacotes set vendido_em = vendido_em - 400, validade = validade - 300").await;
    poe(&p, marca(&p, 11).await, "finalizado").await;
    assert_eq!(feitas(&longe).await, 1);
    let v = p.certo(Gerencia, "GET", "/pacotes-vendidos", Value::Null).await;
    assert!(
        v["itens"].as_array().unwrap().iter().any(|i| i["nome"] == "Longe" && i["venceu"] == true),
        "{v}"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desfazer_a_venda_que_ja_andou(dono: PgPool) {
    let p = palco(dono).await;
    liga(&p).await;
    let v = p.certo(Recepcao, "POST", "/pacotes-vendidos", venda(&p)).await;
    let vendeu = p.b.passo(0).await;
    let r = p.b.volta(0, Gerencia, vendeu, "desfazer").await;
    assert!(r.0.is_success(), "{r:?}");
    assert_eq!(p.certo(Recepcao, "GET", "/pacotes-vendidos", Value::Null).await["itens"], json!([]));
    assert_eq!(p.conta("select count(*) from lancamentos where situacao = 'previsto'").await, 0);
    let r = p.b.volta(0, Gerencia, vendeu, "refazer").await;
    assert!(r.0.is_success(), "{r:?}");

    let usos = format!("/pacotes-vendidos/{}/usos", v["id"].as_str().unwrap());
    assert_eq!(p.conta("select count(*) from lancamentos where situacao = 'previsto'").await, 2);
    p.certo(Recepcao, "POST", &usos, json!({ "dia": p.hoje.to_string() })).await;
    let v = p.certo(Gerencia, "GET", &format!("/passos/{vendeu}/desfazer"), Value::Null).await;
    assert_eq!(v["pode"], json!(false), "{v}");
    // Diz o que impede e o caminho, e não "algo ligado".
    assert!(v["por_que_nao"].as_str().unwrap().contains("já tem sessão feita"), "{v}");
}

async fn um(p: &Palco, id: &Value) -> Value {
    p.certo(Gerencia, "GET", &format!("/pacotes-vendidos/{}", id.as_str().unwrap()), Value::Null).await
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dividir_ou_descontar_a_parcela_nao_muda_a_conta_do_pacote(dono: PgPool) {
    let p = palco(dono).await;
    liga(&p).await;
    let id = p.certo(Recepcao, "POST", "/pacotes-vendidos", venda(&p)).await["id"].clone();
    let parcelas = um(&p, &id).await["parcelas"].clone();
    let a = p.confirma(&json!({ "id": parcelas[0]["id"], "versao": 1 }), 0).await;
    // Metade no Pix, metade no cartão: o pacote continua com os 500 pagos.
    let partes = json!([{ "forma": "pix", "valor": 20_000 }, { "forma": "credito", "valor": 30_000 }]);
    let r = format!("/caixa/{}/dividir", a["id"].as_str().unwrap());
    let motivo = "Pagou de dois jeitos";
    p.certo(Gerencia, "POST", &r, json!({ "versao": a["versao"], "partes": partes, "motivo": motivo })).await;
    assert_eq!(um(&p, &id).await["pacote"]["pago"], 50_000);
    // Cem de desconto na segunda parcela: feitas as três sessões, ninguém deve nada a ninguém.
    let r = format!("/caixa/{}/desconto", parcelas[1]["id"].as_str().unwrap());
    let d = json!({ "versao": 1, "valor": 10_000, "pin": apoio::PIN, "motivo": "Combinado na recepção" });
    let b = p.certo(Gerencia, "POST", &r, d).await;
    p.confirma(&b, 0).await;
    for h in [8, 10, 12] {
        poe(&p, marca(&p, h).await, "finalizado").await;
    }
    let v = um(&p, &id).await["pacote"].clone();
    assert_eq!(
        [&v["pago"], &v["feito"], &v["passou"], &v["a_atender"], &v["a_receber"]],
        [&json!(90_000), &json!(90_000), &json!(0), &json!(0), &json!(0)],
        "{v}"
    );
    // Só tem pacote pago: não está entre quem deve, nem o dinheiro dele volta a ser esperado nos próximos 90 dias.
    assert_eq!(p.certo(Gerencia, "GET", "/devedores", Value::Null).await["itens"], json!([]));
    assert_eq!(p.certo(Gerencia, "GET", "/caixa/frente", Value::Null).await["itens"], json!([]));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_devolucao_do_pacote_sabe_que_pagamento_devolve(dono: PgPool) {
    let p = palco(dono).await;
    liga(&p).await;
    let id = p.certo(Recepcao, "POST", "/pacotes-vendidos", venda(&p)).await["id"].clone();
    let parcela = um(&p, &id).await["parcelas"][0].clone();
    let l = p.confirma(&json!({ "id": parcela["id"], "versao": 1 }), 0).await;
    let v = um(&p, &id).await["pacote"].clone();
    let r = format!("/pacotes-vendidos/{}/parar", id.as_str().unwrap());
    p.certo(
        Gerencia,
        "POST",
        &r,
        json!({ "versao": v["versao"], "devolver": 40_000, "motivo": "Mudou de cidade" }),
    )
    .await;
    // Recibo, nota, declaração do ano e contador olham para isto: sem a ligação, o papel diria 500 pagos.
    let de = "select valor from lancamentos where tipo = 'saida' and estorno_de = (select id from lancamentos where situacao = 'confirmado')";
    assert_eq!(p.conta(de).await, 40_000);
    // E o mesmo dinheiro não volta duas vezes, uma pelo pacote e outra pelo caixa.
    let r = format!("/caixa/{}/devolver", l["id"].as_str().unwrap());
    let d = json!({ "versao": l["versao"], "valor": 50_000, "forma": "pix", "pin": apoio::PIN, "motivo": "Pediu de volta" });
    assert_eq!(p.erro(Gerencia, "POST", &r, d).await, e(422, "estorno_maior"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn visita_do_convenio_mostra_o_preco_mesmo_com_pacote(dono: PgPool) {
    let p = palco(dono).await;
    liga(&p).await;
    p.sql("update tipos_atendimento set preco = 20000").await;
    p.certo(Recepcao, "POST", "/pacotes-vendidos", venda(&p)).await;
    let c = marca(&p, 9).await;
    let r = format!("/balcao/{c}");
    assert_eq!(p.certo(Recepcao, "GET", &r, Value::Null).await["no_pacote"], true);
    sqlx::query("update compromissos set convenio_id = $1").bind(p.cedro).execute(&p.b.dono).await.unwrap();
    // Ela não gasta sessão do pacote: o balcão não pode dizer que gasta.
    assert_eq!(p.certo(Recepcao, "GET", &r, Value::Null).await["no_pacote"], false);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn registro_no_paciente_errado_devolve_a_sessao(dono: PgPool) {
    let p = palco(dono).await;
    liga(&p).await;
    let id = p.certo(Recepcao, "POST", "/pacotes-vendidos", venda(&p)).await["id"].clone();
    let c = marca(&p, 9).await;
    poe(&p, c, "finalizado").await;
    assert_eq!(um(&p, &id).await["pacote"]["feitas"], 1);
    sqlx::query(
        "insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id) select clinica_id, gen_random_uuid(), paciente_id, profissional_id, id \
         from compromissos where id = $1",
    )
    .bind(c)
    .execute(&p.b.dono)
    .await
    .unwrap();
    p.sql("update atendimentos set enganado_em = now(), enganado_por = (select id from usuarios limit 1), enganado_motivo = 'Era a irmã dela'").await;
    assert_eq!(um(&p, &id).await["pacote"]["feitas"], 0, "quem não foi atendido não perde a sessão");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_atendimentos_ao_mesmo_tempo_nao_passam_do_total(dono: PgPool) {
    let p = palco(dono).await;
    liga(&p).await;
    let mut v = venda(&p);
    v["antes"] = json!(2);
    let id = p.certo(Recepcao, "POST", "/pacotes-vendidos", v).await["id"].clone();
    let (a, b) = (marca(&p, 9).await, marca(&p, 11).await);
    let acaba = "update compromissos set situacao = 'finalizado' where id = $1";
    let mut tx = p.b.dono.begin().await.unwrap();
    sqlx::query(acaba).bind(a).execute(&mut *tx).await.unwrap();
    let dono = p.b.dono.clone();
    let outro = tokio::spawn(async move { sqlx::query(acaba).bind(b).execute(&dono).await.unwrap() });
    // Só solta o primeiro quando o segundo já está na fila dele.
    let espera = "select count(*) from pg_stat_activity where datname = current_database() and wait_event_type = 'Lock'";
    for _ in 0..200 {
        if p.conta(espera).await > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    tx.commit().await.unwrap();
    outro.await.unwrap();
    assert_eq!(um(&p, &id).await["pacote"]["feitas"], 3, "eram três, e a quarta não existe");
}

/// O tipo com preço e serviço, e a regra de metade para Marina.
async fn com_repasse(p: &Palco) {
    liga(p).await;
    p.sql("insert into procedimentos (clinica_id, id, nome, preco) select id, gen_random_uuid(), 'Sessão', 20000 from clinicas").await;
    p.sql("update tipos_atendimento set preco = 20000").await;
    p.regra(json!({})).await;
}
async fn do_mes(p: &Palco) -> Value {
    p.repasses(&p.mes()).await["itens"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["profissional"]["id"] == json!(p.marina()))
        .cloned()
        .unwrap_or_default()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_sessao_do_pacote_paga_quem_atendeu_conforme_a_parcela_entra(dono: PgPool) {
    let p = palco(dono).await;
    com_repasse(&p).await;
    let id = p.certo(Recepcao, "POST", "/pacotes-vendidos", venda(&p)).await["id"].clone();
    let parcelas = um(&p, &id).await["parcelas"].clone();
    let a = marca(&p, 8).await;
    poe(&p, a, "finalizado").await;
    // Fez e a parcela ainda não entrou: a metade de 333,34 espera, e o balcão não cobra a sessão de novo.
    let m = do_mes(&p).await;
    assert_eq!((&m["repasse"], &m["retido"], &m["linhas"]), (&json!(0), &json!(16_667), &json!(1)), "{m}");
    let b = p.certo(Recepcao, "GET", &format!("/balcao/{a}"), Value::Null).await;
    assert_eq!((&b["feitos"], &b["preco"], &b["no_pacote"]), (&json!([]), &Value::Null, &json!(true)), "{b}");
    p.confirma(&json!({ "id": parcelas[0]["id"], "versao": 1 }), 0).await;
    assert_eq!(do_mes(&p).await["repasse"], 16_667);
    // As outras duas passam da primeira parcela: esperam a segunda.
    for h in [10, 12] {
        poe(&p, marca(&p, h).await, "finalizado").await;
    }
    let m = do_mes(&p).await;
    assert_eq!(
        (&m["repasse"], &m["retido"], &m["produzido"]),
        (&json!(16_667), &json!(33_334), &json!(100_000)),
        "{m}"
    );
    p.confirma(&json!({ "id": parcelas[1]["id"], "versao": 1 }), 0).await;
    let m = do_mes(&p).await;
    assert_eq!((&m["repasse"], &m["retido"]), (&json!(50_001), &json!(0)), "{m}");
    // Reabriu: a sessão volta para o pacote e o repasse dela sai. Finalizou de novo, conta uma vez só.
    poe(&p, a, "atendimento").await;
    assert_eq!(do_mes(&p).await["linhas"], 2);
    poe(&p, a, "finalizado").await;
    let m = do_mes(&p).await;
    assert_eq!((&m["linhas"], &m["retido"]), (&json!(3), &json!(0)), "{m}");
    // Outra clínica não vê nada disso.
    let (_, v) =
        p.b.pede(1, Gerencia, "GET", &format!("/repasses/{}/linhas?mes={}", p.marina(), p.mes()), None).await;
    assert!(v["itens"].as_array().is_none_or(Vec::is_empty), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pacote_pago_antes_da_silvea_tambem_paga_quem_atendeu(dono: PgPool) {
    let p = palco(dono).await;
    com_repasse(&p).await;
    let mut v = venda(&p);
    v["pago_antes"] = json!(100_000);
    v["antes"] = json!(1);
    p.certo(Recepcao, "POST", "/pacotes-vendidos", v).await;
    poe(&p, marca(&p, 9).await, "finalizado").await;
    let m = do_mes(&p).await;
    assert_eq!((&m["repasse"], &m["linhas"]), (&json!(16_667), &json!(1)), "{m}");
    // Já está pago: mudar o desconto da linha não a põe de volta na espera.
    let (l, versao): (Uuid, i32) =
        sqlx::query_as("select id, versao from producao").fetch_one(&p.b.dono).await.unwrap();
    let d = json!({ "versao": versao, "desconto": 3_333, "desconto_nome": "Material" });
    p.certo(Gerencia, "PATCH", &format!("/producao/{l}"), d).await;
    assert_eq!(do_mes(&p).await["repasse"], 15_000);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn parar_o_pacote_nao_tira_o_que_ja_foi_atendido(dono: PgPool) {
    let p = palco(dono).await;
    com_repasse(&p).await;
    let id = p.certo(Recepcao, "POST", "/pacotes-vendidos", venda(&p)).await["id"].clone();
    let parcela = um(&p, &id).await["parcelas"][0].clone();
    p.confirma(&json!({ "id": parcela["id"], "versao": 1 }), 1_000).await;
    for h in [8, 10] {
        poe(&p, marca(&p, h).await, "finalizado").await;
    }
    // A taxa do cartão se divide pelo que a sessão ocupa da parcela.
    let antes = do_mes(&p).await;
    assert_eq!(
        (&antes["repasse"], &antes["retido"]),
        (&json!((33_334 - 666) / 2), &json!(16_667)),
        "{antes}"
    );
    let v = um(&p, &id).await["pacote"].clone();
    let r = format!("/pacotes-vendidos/{}/parar", id.as_str().unwrap());
    let para = json!({ "versao": v["versao"], "devolver": 10_000, "motivo": "Mudou de cidade" });
    p.b.vai_e_volta(Gerencia, "POST", &r, para.clone()).await;
    let v = um(&p, &id).await["pacote"].clone();
    p.certo(
        Gerencia,
        "POST",
        &r,
        json!({ "versao": v["versao"], "devolver": 10_000, "motivo": "Mudou de cidade" }),
    )
    .await;
    // A sessão paga continua valendo inteira. A que ninguém pagou larga a parcela cancelada.
    assert_eq!(do_mes(&p).await["repasse"], antes["repasse"]);
    let soltas = "select count(*) from producao p join lancamentos l on l.id = p.lancamento_id where l.situacao = 'cancelado'";
    assert_eq!(p.conta(soltas).await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn visita_paga_avulsa_ou_do_plano_nao_gasta_sessao(dono: PgPool) {
    let p = palco(dono).await;
    com_repasse(&p).await;
    let id = p.certo(Recepcao, "POST", "/pacotes-vendidos", venda(&p)).await["id"].clone();
    let feitas = async || um(&p, &id).await["pacote"]["feitas"].clone();
    // Pagou esta no balcão, com o pacote aberto.
    let c = marca(&p, 9).await;
    let r = format!("/balcao/{c}");
    assert_eq!(p.certo(Recepcao, "GET", &r, Value::Null).await["no_pacote"], true);
    p.certo(Recepcao, "POST", &r, json!({ "valor": 20_000, "forma": "pix" })).await;
    assert_eq!(p.certo(Recepcao, "GET", &r, Value::Null).await["no_pacote"], false);
    poe(&p, c, "finalizado").await;
    assert_eq!(feitas().await, 0);
    assert_eq!(do_mes(&p).await["repasse"], 10_000, "a visita avulsa rende pelo que foi pago");
    // O uso do plano, no mesmo dia, também cobre.
    p.sql("alter table clube_usos drop constraint clube_usos_clinica_id_adesao_id_paciente_id_fkey").await;
    p.sql(
        "insert into clube_usos (clinica_id, id, adesao_id, paciente_id, procedimento_id, dia, valor, por) \
         select k.clinica_id, gen_random_uuid(), gen_random_uuid(), k.paciente_id, s.id, (k.inicio at time zone 'America/Sao_Paulo')::date, 0, k.criado_por \
         from compromissos k join procedimentos s on s.clinica_id = k.clinica_id and s.nome = 'Sessão' limit 1",
    )
    .await;
    let c = marca(&p, 11).await;
    assert_eq!(p.certo(Recepcao, "GET", &format!("/balcao/{c}"), Value::Null).await["no_pacote"], false);
    poe(&p, c, "finalizado").await;
    assert_eq!(feitas().await, 0);
    // Sem o plano, volta a gastar.
    p.sql("update clube_usos set desfeito_em = now(), desfeito_por = por").await;
    poe(&p, c, "atendimento").await;
    poe(&p, c, "finalizado").await;
    assert_eq!(feitas().await, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn valor_fixo_da_sessao_de_pacote_conta_no_dia(dono: PgPool) {
    let p = palco(dono).await;
    liga(&p).await;
    p.sql("insert into procedimentos (clinica_id, id, nome, preco) select id, gen_random_uuid(), 'Sessão', 20000 from clinicas").await;
    p.regra(json!({ "tipo": "fixo", "valor": 6_000 })).await;
    p.certo(Recepcao, "POST", "/pacotes-vendidos", venda(&p)).await;
    poe(&p, marca(&p, 9).await, "finalizado").await;
    assert_eq!(do_mes(&p).await["repasse"], 6_000);
}

/// Reabrir e finalizar troca a ordem das sessões, e a soma do que se reparte continua sendo o preço do pacote.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sessao_reaberta_nao_perde_o_centavo_que_sobra(dono: PgPool) {
    let p = palco(dono).await;
    com_repasse(&p).await;
    let mut v = venda(&p);
    v["preco"] = json!(1_000);
    p.certo(Recepcao, "POST", "/pacotes-vendidos", v).await;
    let a = marca(&p, 8).await;
    for c in [a, marca(&p, 10).await] {
        poe(&p, c, "finalizado").await;
    }
    poe(&p, a, "atendimento").await;
    poe(&p, a, "finalizado").await;
    poe(&p, marca(&p, 12).await, "finalizado").await;
    let soma = "select sum(valor)::bigint from producao where situacao <> 'cancelado'";
    assert_eq!(p.conta(soma).await, 1_000);
}

/// O orçamento fechado que vira pacote traz as parcelas dele: o dinheiro é um só, e parar o pacote cancela as mesmas contas.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_orcamento_fechado_vira_pacote_sem_cobrar_de_novo(dono: PgPool) {
    let p = palco(dono).await;
    liga(&p).await;
    let o = json!({ "paciente_id": p.b.casas[0].paciente, "titulo": "Fisioterapia", "parcelas": 2,
        "itens": [{ "descricao": "Sessão", "preco": 10_000, "quantidade": 3 }] });
    let o = p.certo(Recepcao, "POST", "/orcamentos", o).await;
    let r = |x: &str| format!("/orcamentos/{}/{x}", o["id"].as_str().unwrap());
    let e1 = p.certo(Recepcao, "POST", &r("enviar"), json!({ "versao": 1 })).await;
    let de_orcamento = json!({ "id": Uuid::now_v7(), "paciente_id": p.b.casas[0].paciente, "nome": "Três sessões", "total": 3,
        "preco": 1, "orcamento_id": o["id"] });
    assert_eq!(
        p.erro(Recepcao, "POST", "/pacotes-vendidos", de_orcamento.clone()).await.0,
        404,
        "ainda não fechou"
    );
    p.certo(Recepcao, "POST", &r("resposta"), json!({ "versao": e1["versao"], "resposta": "fechou" })).await;

    // Vender o igual avisa. Dito que é outra venda, segue.
    assert_eq!(p.erro(Recepcao, "POST", "/pacotes-vendidos", venda(&p)).await, e(409, "orcamento_fechado"));
    p.vizinho("POST", "/pacotes-vendidos", de_orcamento.clone()).await;
    // A venda que volta solta as parcelas do orçamento, e ele pode virar pacote de novo.
    p.certo(Recepcao, "POST", "/pacotes-vendidos", de_orcamento.clone()).await;
    let vendeu = p.b.passo(0).await;
    assert_eq!(p.b.volta(0, Recepcao, vendeu, "desfazer").await.0, 200);
    assert_eq!(p.conta("select count(*) from lancamentos where pacote_id is null and situacao = 'previsto' and valor = 15000").await, 2);
    let v = p
        .certo(
            Recepcao,
            "POST",
            "/pacotes-vendidos",
            crate::comum::com(de_orcamento.clone(), json!({ "id": Uuid::now_v7() })),
        )
        .await;
    assert_eq!((&v["preco"], &v["a_receber"]), (&json!(30_000), &json!(30_000)));
    assert_eq!(
        p.conta("select sum(valor)::bigint from lancamentos where situacao = 'previsto'").await,
        30_000
    );
    assert_eq!(
        p.certo(Recepcao, "GET", r("").trim_end_matches('/'), Value::Null).await["pacote_id"],
        v["id"]
    );
    let outro = crate::comum::com(de_orcamento, json!({ "id": Uuid::now_v7() }));
    assert_eq!(p.erro(Recepcao, "POST", "/pacotes-vendidos", outro).await, e(409, "orcamento_com_pacote"));
    let a_parte = crate::comum::com(venda(&p), json!({ "a_parte": true }));
    p.certo(Recepcao, "POST", "/pacotes-vendidos", a_parte).await;
    assert_eq!(
        p.conta("select sum(valor)::bigint from lancamentos where situacao = 'previsto'").await,
        130_000
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_validade_nunca_vem_antes_da_venda_e_a_volta_diz_quantas_parcelas(dono: PgPool) {
    let p = palco(dono).await;
    liga(&p).await;
    let v = p.certo(Recepcao, "POST", "/pacotes-vendidos", venda(&p)).await;
    let vendeu = p.b.passo(0).await;
    let r = format!("/pacotes-vendidos/{}", v["id"].as_str().unwrap());
    let ontem = json!({ "versao": 1, "validade": (p.hoje - Duration::days(1)).to_string() });
    assert_eq!(p.erro(Recepcao, "PUT", &r, ontem).await, e(422, "dia_invalido"));
    let previa =
        p.certo(Gerencia, "GET", &format!("/passos/{vendeu}/desfazer"), Value::Null).await.to_string();
    for t in ["parcela 1 de 2", "parcela 2 de 2", "São 2 parcelas, R$ 1.000,00 no total."] {
        assert!(previa.replace('\u{a0}', " ").contains(t), "{t}: {previa}");
    }
}

/// Parou devendo: o já atendido continua a receber, e o repasse dele segue esperando essa parcela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn parar_mantem_a_receber_o_que_ja_foi_atendido(dono: PgPool) {
    let p = palco(dono).await;
    com_repasse(&p).await;
    let mut v = venda(&p);
    v["parcelas"] = json!(4);
    let id = p.certo(Recepcao, "POST", "/pacotes-vendidos", v).await["id"].clone();
    let rota = format!("/pacotes-vendidos/{}", id.as_str().unwrap());
    let parcelas = um(&p, &id).await["parcelas"].clone();
    p.confirma(&json!({ "id": parcelas[0]["id"], "versao": 1 }), 0).await;
    for h in [8, 10] {
        poe(&p, marca(&p, h).await, "finalizado").await;
    }
    let v = um(&p, &id).await["pacote"].clone();
    let (deve, aberto) = (v["passou"].as_i64().unwrap(), v["a_receber"].as_i64().unwrap());
    assert!(deve > 0 && deve < aberto, "{v}");
    let r = format!("{rota}/parar");
    let corpo = |versao: &Value, devolver: i64| json!({ "versao": versao, "devolver": devolver, "motivo": "Mudou de cidade" });
    let v = p.certo(Gerencia, "POST", &r, corpo(&v["versao"], 0)).await;
    assert_eq!((&v["a_receber"], &v["passou"]), (&json!(deve), &json!(deve)), "{v}");
    let passo = p.b.passo(0).await;
    let lista = p.certo(Gerencia, "GET", "/pacotes-vendidos", Value::Null).await;
    assert_eq!(lista["soma"]["a_receber"], json!(deve));
    // Desfazer devolve cada parcela com o valor de antes.
    let volta = p.b.volta(0, Gerencia, passo, "desfazer").await;
    assert!(volta.0.is_success(), "{volta:?}");
    let v = um(&p, &id).await;
    assert_eq!(v["pacote"]["a_receber"], json!(aberto));
    assert_eq!(v["parcelas"][2]["valor"], parcelas[2]["valor"]);
    // Parou de novo e a pessoa pagou: ninguém deve nada, e o repasse das duas sessões sai.
    p.certo(Gerencia, "POST", &r, corpo(&v["pacote"]["versao"], 0)).await;
    let v = um(&p, &id).await;
    // Uma fica inteira, outra só com o que falta, e a última sai.
    let abertas: Vec<(Uuid, i64, i32)> = sqlx::query_as(
        "select id, valor, versao from lancamentos where pacote_id is not null and situacao = 'previsto' order by vence_em, parcela",
    )
    .fetch_all(&p.b.dono)
    .await
    .unwrap();
    assert_eq!(abertas.iter().map(|x| x.1).collect::<Vec<_>>(), [25_000, 16_667], "{v}");
    for (l, _, versao) in abertas {
        p.confirma(&json!({ "id": l, "versao": versao }), 0).await;
    }
    let v = um(&p, &id).await["pacote"].clone();
    assert_eq!((&v["a_receber"], &v["passou"], &v["a_atender"]), (&json!(0), &json!(0), &json!(0)), "{v}");
    let m = do_mes(&p).await;
    assert_eq!((&m["retido"], &m["linhas"]), (&json!(0), &json!(2)), "{m}");
}

/// Quem devolve dinheiro não cobra ao mesmo tempo: as parcelas abertas saem todas.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn parar_devolvendo_tira_todas_as_parcelas(dono: PgPool) {
    let p = palco(dono).await;
    liga(&p).await;
    let id = p.certo(Recepcao, "POST", "/pacotes-vendidos", venda(&p)).await["id"].clone();
    let parcelas = um(&p, &id).await["parcelas"].clone();
    p.confirma(&json!({ "id": parcelas[0]["id"], "versao": 1 }), 0).await;
    for h in [8, 10] {
        poe(&p, marca(&p, h).await, "finalizado").await;
    }
    let v = um(&p, &id).await["pacote"].clone();
    let r = format!("/pacotes-vendidos/{}/parar", id.as_str().unwrap());
    let d = json!({ "versao": v["versao"], "devolver": 5_000, "motivo": "Acordo com a pessoa" });
    assert_eq!(p.certo(Gerencia, "POST", &r, d).await["a_receber"], 0);
}
