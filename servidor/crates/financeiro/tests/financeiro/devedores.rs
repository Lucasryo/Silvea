use nucleo::Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;

use crate::comum::{Palco, e, palco};

const FORA: [nucleo::Cargo; 3] = [Recepcao, Enfermagem, Profissional];

async fn deve(p: &Palco, valor: i64, ha: i64) -> Value {
    let c = json!({ "tipo": "entrada", "descricao": "Sessão", "valor": valor, "paciente_id": p.b.casas[0].paciente,
        "vence_em": (p.hoje - Duration::days(ha)).to_string() });
    p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone()
}
async fn fila(p: &Palco) -> Value {
    p.certo(Financeiro, "GET", "/devedores", Value::Null).await
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_fila_guarda_o_que_foi_dito_e_o_prometido(dono: PgPool) {
    let p = palco(dono).await;
    p.barrados(&FORA, "GET", "/devedores", Value::Null).await;
    // O que ainda não venceu não entra na fila, e a fila vazia não quer dizer que ninguém deve.
    assert_eq!(fila(&p).await["a_vencer"], json!({ "contas": 0, "pessoas": 0, "soma": 0 }));
    deve(&p, 7_000, 0).await;
    deve(&p, 3_000, -20).await;
    let v = fila(&p).await;
    let vence = json!({ "contas": 2, "pessoas": 1, "soma": 10_000 });
    assert_eq!((&v["itens"], &v["a_vencer"]), (&json!([]), &vence));
    deve(&p, 10_000, 12).await;
    deve(&p, 5_000, 40).await;
    let v = fila(&p).await;
    assert_eq!(v["a_vencer"], vence);
    let d = &v["itens"][0];
    assert_eq!((&v["soma"], &d["dias"], &d["passo"]), (&json!(15_000), &json!(40), &json!("falar")), "{v}");
    let r = format!("/devedores/{}/conversas", p.b.casas[0].paciente);
    p.barrados(&FORA, "POST", &r, json!({ "como": "falou" })).await;
    p.vizinho("POST", &r, json!({ "como": "falou" })).await;
    p.certo(Financeiro, "POST", &r, json!({ "como": "sem_resposta" })).await;
    let d = fila(&p).await["itens"][0].clone();
    assert_eq!(
        (&d["passo"], &d["hoje"], &d["ditos"][0]["como"]),
        (&json!("esperar"), &json!(true), &json!("sem_resposta"))
    );
    // Promessa sem dia, ou dia sem promessa, não entra.
    for ruim in [json!({ "como": "prometeu" }), json!({ "como": "falou", "promete": p.hoje.to_string() })] {
        assert_eq!(p.erro(Financeiro, "POST", &r, ruim).await, e(422, "dia_invalido"));
    }
    let dia = (p.hoje + Duration::days(5)).to_string();
    p.certo(Financeiro, "POST", &r, json!({ "como": "prometeu", "promete": dia, "texto": "Recebe dia 5" }))
        .await;
    let v = fila(&p).await;
    assert_eq!((&v["prometido"], &v["itens"][0]["passo"]), (&json!(15_000), &json!("prometeu")));
    let passo = p.b.passo(0).await;
    let x = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(x.0.is_success(), "{x:?}");
    assert_eq!(fila(&p).await["itens"][0]["passo"], "esperar");
    let so = format!("/devedores?paciente={}", p.b.casas[0].paciente);
    let outra = format!("/devedores?paciente={}", nucleo::novo_id());
    assert_eq!(p.certo(Financeiro, "GET", &so, Value::Null).await, fila(&p).await);
    assert_eq!(p.certo(Financeiro, "GET", &outra, Value::Null).await["itens"], json!([]));
    for r in ["/devedores", &so] {
        let dela = p.b.pede(1, Gerencia, "GET", r, None).await.1;
        assert_eq!((&dela["itens"], &dela["a_vencer"]["contas"]), (&json!([]), &json!(0)));
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn parcelar_troca_as_contas_sem_mudar_o_total(dono: PgPool) {
    let p = palco(dono).await;
    let (a, b) = (deve(&p, 10_000, 12).await, deve(&p, 5_001, 40).await);
    let r = format!("/devedores/{}/parcelar", p.b.casas[0].paciente);
    let contas = json!([{ "id": a["id"], "versao": 1 }, { "id": b["id"], "versao": 1 }]);
    let pede = json!({ "id": uuid::Uuid::now_v7(), "contas": contas, "parcelas": 3, "vence_em": (p.hoje + Duration::days(10)).to_string() });
    p.barrados(&FORA, "POST", &r, pede.clone()).await;
    p.vizinho("POST", &r, pede.clone()).await;
    let velha =
        json!({ "contas": [{ "id": a["id"], "versao": 9 }], "parcelas": 2, "vence_em": p.hoje.to_string() });
    assert_eq!(p.erro(Financeiro, "POST", &r, velha).await.0, 409);
    p.certo(Financeiro, "POST", &r, pede.clone()).await;
    let passo = p.b.passo(0).await;
    p.certo(Financeiro, "POST", &r, pede).await;
    assert_eq!(fila(&p).await["itens"], json!([]), "o combinado ainda não venceu");
    let abertas = "select coalesce(sum(valor), 0)::bigint * 100 + count(*) from lancamentos where situacao = 'previsto'";
    assert_eq!(p.conta(abertas).await, 15_001 * 100 + 3);
    let x = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(x.0.is_success(), "{x:?}");
    assert_eq!(p.conta(abertas).await, 15_001 * 100 + 2);
    assert_eq!(fila(&p).await["soma"], 15_001);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn combinar_de_novo_nao_esquece_quem_atendeu(dono: PgPool) {
    let p = palco(dono).await;
    p.regra(json!({})).await;
    let feito = p.atende(json!({})).await;
    let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "paciente_id": p.paciente(),
        "vence_em": (p.hoje - Duration::days(9)).to_string(), "producao": [feito["id"]] });
    let conta = p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone();
    let r = format!("/devedores/{}/parcelar", p.paciente());
    let pede = json!({ "contas": [{ "id": conta["id"], "versao": conta["versao"] }], "parcelas": 1, "vence_em": p.hoje.to_string() });
    p.b.vai_e_volta(Financeiro, "POST", &r, pede).await;
    let versao = p.conta("select versao::bigint from lancamentos where situacao = 'previsto'").await;
    let pede = json!({ "contas": [{ "id": conta["id"], "versao": versao }], "parcelas": 1, "vence_em": p.hoje.to_string() });
    p.certo(Financeiro, "POST", &r, pede).await;
    // A conta nova entrou: a metade de quem atendeu conta, como contaria com a velha.
    let nova: uuid::Uuid = sqlx::query_scalar("select id from lancamentos where situacao = 'previsto'")
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    p.confirma(&json!({ "id": nova, "versao": 1 }), 0).await;
    assert_eq!(p.conta("select count(*) from producao where situacao = 'recebido'").await, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn conta_em_parcelas_paga_quem_atendeu_conforme_entra(dono: PgPool) {
    let p = palco(dono).await;
    p.regra(json!({})).await;
    let feito = p.atende(json!({})).await;
    let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "paciente_id": p.paciente(),
        "vence_em": (p.hoje - Duration::days(9)).to_string(), "producao": [feito["id"]] });
    let conta = p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone();
    let r = format!("/devedores/{}/parcelar", p.paciente());
    let pede = |v: &serde_json::Value, n: i32| json!({ "contas": [{ "id": conta["id"], "versao": v }], "parcelas": n, "vence_em": p.hoje.to_string() });
    p.b.vai_e_volta(Financeiro, "POST", &r, pede(&conta["versao"], 3)).await;
    assert_eq!(p.conta("select count(*) from producao where situacao <> 'cancelado'").await, 1);
    let versao = p.conta("select versao::bigint from lancamentos where situacao = 'previsto'").await;
    p.certo(Financeiro, "POST", &r, pede(&json!(versao), 3)).await;
    let novas: Vec<uuid::Uuid> =
        sqlx::query_scalar("select id from lancamentos where situacao = 'previsto' order by vence_em")
            .fetch_all(&p.b.dono)
            .await
            .unwrap();
    let mes = async || p.repasses(&p.mes()).await["itens"][0].clone();
    let m = mes().await;
    assert_eq!(
        [&m["produzido"], &m["repasse"], &m["retido"]],
        [&json!(40_000), &json!(0), &json!(20_001)],
        "{m}"
    );
    p.confirma(&json!({ "id": novas[0], "versao": 1 }), 0).await;
    let m = mes().await;
    assert_eq!([&m["repasse"], &m["retido"]], [&json!(6_667), &json!(13_334)], "{m}");
    // As duas que faltam viram uma só, e a última entra.
    let contas = json!([{ "id": novas[1], "versao": 1 }, { "id": novas[2], "versao": 1 }]);
    let junta = json!({ "contas": contas, "parcelas": 1, "vence_em": p.hoje.to_string() });
    p.certo(Financeiro, "POST", &r, junta).await;
    let nova: uuid::Uuid = sqlx::query_scalar("select id from lancamentos where situacao = 'previsto'")
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    p.confirma(&json!({ "id": nova, "versao": 1 }), 0).await;
    let m = mes().await;
    assert_eq!([&m["repasse"], &m["retido"]], [&json!(20_001), &json!(0)], "{m}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn valor_fixo_nao_se_multiplica_pelas_parcelas(dono: PgPool) {
    let p = palco(dono).await;
    p.regra(json!({ "tipo": "fixo", "valor": 9_000 })).await;
    let feito = p.atende(json!({})).await;
    let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "paciente_id": p.paciente(),
        "vence_em": p.hoje.to_string(), "producao": [feito["id"]] });
    let conta = p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone();
    let r = format!("/devedores/{}/parcelar", p.paciente());
    let pede = json!({ "contas": [{ "id": conta["id"], "versao": conta["versao"] }], "parcelas": 4, "vence_em": p.hoje.to_string() });
    p.certo(Financeiro, "POST", &r, pede).await;
    assert_eq!(p.repasses(&p.mes()).await["total"], 9_000);
    let (st, v) = p.fecha(&p.mes(), &json!(9_000)).await;
    assert!(st.is_success(), "{v}");
}

/// Valor fixo já repassado em mês fechado: o combinado novo não mexe no que foi pago a quem atendeu.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn parcela_a_divida_de_atendimento_ja_repassado(dono: PgPool) {
    let p = palco(dono).await;
    p.regra(json!({ "tipo": "fixo", "valor": 6_000 })).await;
    let antes = p.mes_passado();
    let feito = p.atende(json!({ "dia": antes.to_string() })).await;
    let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "paciente_id": p.paciente(),
        "vence_em": antes.to_string(), "producao": [feito["id"]] });
    let conta = p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone();
    let mes = antes.to_string()[..7].to_owned();
    let v = p.repasses(&mes).await;
    let r = p.fecha(&mes, &v["total"]).await;
    assert!(r.0.is_success(), "{r:?}");
    let versao = p
        .conta("select versao::bigint from lancamentos where situacao = 'previsto' and tipo = 'entrada'")
        .await;
    let pede = json!({ "contas": [{ "id": conta["id"], "versao": versao }], "parcelas": 3, "vence_em": p.hoje.to_string() });
    p.certo(Financeiro, "POST", &format!("/devedores/{}/parcelar", p.paciente()), pede).await;
    let novas: Vec<uuid::Uuid> = sqlx::query_scalar(
        "select id from lancamentos where situacao = 'previsto' and tipo = 'entrada' order by vence_em",
    )
    .fetch_all(&p.b.dono)
    .await
    .unwrap();
    assert_eq!(novas.len(), 3);
    for id in novas {
        p.confirma(&json!({ "id": id, "versao": 1 }), 0).await;
    }
    // Um atendimento, recebido, com o mesmo valor. E o mês fechado continua com o que tinha.
    let linhas: Vec<(i64, String, bool)> = sqlx::query_as(
        "select valor, situacao, fechamento_id is not null from producao where situacao <> 'cancelado'",
    )
    .fetch_all(&p.b.dono)
    .await
    .unwrap();
    assert_eq!(linhas, [(40_000, "recebido".to_owned(), true)]);
    assert_eq!(p.repasses(&p.mes()).await["itens"].as_array().map(Vec::len), Some(0));
}

/// Dívida de pacote combinada de novo continua sendo dinheiro de pacote, e numerada depois das parcelas que ele já teve.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn combinado_novo_guarda_a_categoria_e_a_conta_das_parcelas(dono: PgPool) {
    let p = palco(dono).await;
    p.b.atende(&["fisioterapia"]).await;
    p.sql("insert into modulos_clinica (clinica_id, modulo, estado) select id, 'pacotes', 'ligado' from clinicas").await;
    let v = json!({ "paciente_id": p.paciente(), "nome": "Dez sessões", "total": 10, "preco": 90_000, "parcelas": 2 });
    p.certo(Recepcao, "POST", "/pacotes-vendidos", v).await;
    p.sql("update lancamentos set vence_em = vence_em - 70, dia = dia - 70").await;
    let contas: Vec<(uuid::Uuid, i32)> =
        sqlx::query_as("select id, versao from lancamentos where situacao = 'previsto'")
            .fetch_all(&p.b.dono)
            .await
            .unwrap();
    let categoria = "select count(*) from lancamentos where categoria = 'pacotes'";
    assert_eq!(p.conta(categoria).await, 2);
    let contas: Vec<Value> = contas.iter().map(|(id, v)| json!({ "id": id, "versao": v })).collect();
    let pede = json!({ "contas": contas, "parcelas": 3, "vence_em": p.hoje.to_string() });
    p.certo(Financeiro, "POST", &format!("/devedores/{}/parcelar", p.paciente()), pede).await;
    let v = fila(&p).await;
    assert_eq!(v["itens"], json!([]), "vence hoje, e ainda não está atrasado");
    let novas: Vec<(String, i16)> = sqlx::query_as(
        "select categoria, parcela from lancamentos where situacao = 'previsto' order by vence_em",
    )
    .fetch_all(&p.b.dono)
    .await
    .unwrap();
    assert_eq!(novas, [3, 4, 5].map(|n| ("pacotes".to_owned(), n)));
}
