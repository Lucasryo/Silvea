//! A Silvea como empresa: a receita fecha, o desconto acaba sozinho, a clínica pede ajuda, e cada papel mexe no que é dele.
#![allow(clippy::unwrap_used)]
use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

mod comum;
use comum::{banca, codigo, contrata, entra};

async fn pede(b: &Banca, c: &str, metodo: &str, rota: &str, corpo: Option<Value>) -> (S, Value) {
    let (st, _, v) = b.pede_cru("painel", Some(c), metodo, rota, corpo).await;
    (st, v)
}
async fn le(b: &Banca, c: &str, rota: &str) -> Value {
    let (st, v) = pede(b, c, "GET", rota, None).await;
    assert_eq!(st, S::OK, "{rota}: {v}");
    v
}
async fn papel(b: &Banca, p: &str) {
    sqlx::query("update plataforma_usuarios set papel = $1").bind(p).execute(&b.dono).await.unwrap();
}
async fn roda(b: &Banca, sql: &str) {
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_owned())).execute(&b.dono).await.unwrap();
}
async fn numero(b: &Banca, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned())).fetch_one(&b.dono).await.unwrap()
}
async fn versao(b: &Banca, clinica: Uuid) -> i32 {
    sqlx::query_scalar("select versao from contratos where clinica_id = $1")
        .bind(clinica)
        .fetch_one(&b.dono)
        .await
        .unwrap()
}

/// Seis meses de clínicas que chegam, mudam e saem. Cada coluna foi somada à mão.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn receita_de_seis_meses_fecha(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let ids: Vec<Uuid> = (0..5).map(|_| novo_id()).collect();
    for (i, id) in ids.iter().enumerate() {
        sqlx::query("insert into clinicas (id, slug, nome) values ($1, $2, $3)")
            .bind(id)
            .bind(format!("casa-{i}"))
            .bind(format!("Casa {i}"))
            .execute(&b.dono)
            .await
            .unwrap();
        sqlx::query(
            "insert into contratos (clinica_id, plano_id, situacao, valor, responsavel) values ($1, 'essencial', 'implantacao', 1, 'Lia')",
        )
        .bind(id)
        .execute(&b.dono)
        .await
        .unwrap();
    }
    // O gatilho escreve com a hora de agora. Para andar no tempo, a mesma função que ele chama leva o dia.
    roda(&b, "alter table contratos disable trigger na_receita").await;
    let muda = async |quem: usize, meses: i32, dia: &str, set: &str| {
        roda(
            &b,
            &format!(
                "update contratos set {set} where clinica_id = '{0}'; select receita_anota('{0}', 'prova', \
                   ((date_trunc('month', now() at time zone 'America/Sao_Paulo') - interval '{meses} months')::timestamp + interval '{dia}') at time zone 'America/Sao_Paulo')",
                ids[quem]
            ),
        )
        .await;
    };
    let dia = |meses: i32, d: i32| {
        format!(
            "((date_trunc('month', now() at time zone 'America/Sao_Paulo') - interval '{meses} months')::date + {})",
            d - 1
        )
    };
    muda(0, 6, "4 days", "situacao = 'ativa', valor = 100000").await;
    muda(1, 6, "9 days", "situacao = 'ativa', valor = 50000").await;
    muda(3, 5, "0 days", "situacao = 'ativa', valor = 30000").await;
    muda(1, 5, "14 days", "valor = 80000").await;
    let desconto = format!(
        "situacao = 'ativa', valor = 60000, desconto = 20000, desconto_ate = {}, desconto_motivo = 'Primeiros meses'",
        dia(2, 9)
    );
    muda(2, 4, "19 days", &desconto).await;
    muda(1, 3, "7 days", "situacao = 'suspensa', aviso = 'Pediu para parar'").await;
    muda(0, 3, "11 days", "valor = 90000").await;
    // Meia hora antes de virar o mês em Brasília, quando em Londres ele já virou.
    muda(3, 2, "1 month -30 minutes", "situacao = 'encerrada', aviso = 'Fechou as portas'").await;
    muda(0, 1, "1 day", "valor = 120000").await;
    muda(1, 1, "2 days", "situacao = 'ativa', aviso = null").await;
    muda(0, 1, "19 days", "valor = 110000").await;
    // A última nunca saiu da chegada.
    muda(4, 1, "19 days", "passo = 3").await;
    roda(&b, "alter table contratos enable trigger na_receita").await;

    let v = le(&b, &c, "/plataforma/financeiro?meses=7").await;
    let n = |m: &Value, k: &str| m[k].as_i64().unwrap();
    let campos = ["comeco", "nova", "voltou", "cresceu", "encolheu", "perdida", "fim", "clinicas"];
    let espera = [
        [0, 150_000, 0, 0, 0, 0, 150_000, 2],
        [150_000, 30_000, 0, 30_000, 0, 0, 210_000, 3],
        [210_000, 40_000, 0, 0, 0, 0, 250_000, 4],
        [250_000, 0, 0, 0, 10_000, 80_000, 160_000, 3],
        [160_000, 0, 0, 20_000, 0, 30_000, 150_000, 2],
        [150_000, 0, 80_000, 30_000, 10_000, 0, 250_000, 3],
        [250_000, 0, 0, 0, 0, 0, 250_000, 3],
    ];
    let meses = v["meses"].as_array().unwrap();
    assert_eq!(meses.len(), 7);
    for (m, e) in meses.iter().zip(espera) {
        assert_eq!(campos.map(|k| n(m, k)), e, "{m}");
        assert_eq!(
            n(m, "comeco") + n(m, "nova") + n(m, "voltou") + n(m, "cresceu")
                - n(m, "encolheu")
                - n(m, "perdida"),
            n(m, "fim")
        );
        // Por outro caminho: o que cada clínica pagava no último dia do mês.
        let mes = m["mes"].as_str().unwrap();
        let fim = numero(
            &b,
            &format!("select coalesce(sum(receita_vale(clinica_id, ('{mes}'::date + interval '1 month')::date - 1)), 0)::bigint from contratos"),
        )
        .await;
        assert_eq!(fim, n(m, "fim"), "{mes}");
        // E a lista de onde veio cada número soma a coluna.
        let l = le(&b, &c, &format!("/plataforma/financeiro/movimentos?mes={mes}")).await;
        for tipo in ["nova", "voltou", "cresceu", "encolheu", "perdida"] {
            let soma: i64 = l["itens"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|x| x["tipo"] == tipo)
                .map(|x| x["para"].as_i64().unwrap_or(0) - x["de"].as_i64().unwrap_or(0))
                .sum();
            assert_eq!(soma.abs(), n(m, tipo), "{mes} {tipo}: {l}");
        }
    }
    // Uma clínica só: a vida dela inteira, ou um mês. Sem nada pedido, o mês de agora.
    let dela =
        async |q: &str| le(&b, &c, &format!("/plataforma/financeiro/movimentos?clinica={}{q}", ids[1])).await;
    let v1 = dela("").await;
    let tipos: Vec<&str> =
        v1["itens"].as_array().unwrap().iter().map(|m| m["tipo"].as_str().unwrap()).collect();
    assert_eq!((tipos, v1["mes"].is_null()), (vec!["voltou", "perdida", "cresceu", "nova"], true), "{v1}");
    assert!(v1["itens"].as_array().unwrap().iter().all(|m| m["clinica"]["id"] == json!(ids[1])));
    let do_mes = dela(&format!("&mes={}", meses[3]["mes"].as_str().unwrap())).await;
    assert_eq!(
        (do_mes["itens"].as_array().unwrap().len(), do_mes["itens"][0]["tipo"].as_str()),
        (1, Some("perdida"))
    );
    assert_eq!(
        dela(&format!("&cursor={}", v1["itens"][2]["id"].as_str().unwrap())).await["itens"][0]["tipo"],
        "nova"
    );
    assert_eq!(le(&b, &c, "/plataforma/financeiro/movimentos").await["itens"], json!([]));
    // Mais que uma página, sem repetir nem pular.
    for i in 0..55 {
        roda(&b, &format!("update contratos set valor = {} where clinica_id = '{}'", 80_001 + i % 2, ids[1]))
            .await;
    }
    let p1 = dela("").await;
    let p2 = dela(&format!("&cursor={}", p1["cursor"].as_str().unwrap())).await;
    let mut todos: Vec<String> =
        [&p1, &p2].iter().flat_map(|p| p["itens"].as_array().unwrap()).map(|m| m["id"].to_string()).collect();
    assert_eq!((todos.len(), p2["cursor"].is_null()), (59, true));
    todos.sort_unstable();
    todos.dedup();
    assert_eq!(todos.len(), 59);
    roda(&b, &format!("update contratos set valor = 80000 where clinica_id = '{}'", ids[1])).await;
    // Hoje é o que os contratos dizem.
    let hoje = numero(&b, "select sum(valor)::bigint from contratos where situacao = 'ativa'").await;
    assert_eq!((v["hoje"]["recorrente"].as_i64(), hoje), (Some(250_000), 250_000));
    assert_eq!((v["hoje"]["clinicas"].as_i64(), v["hoje"]["media"].as_i64()), (Some(3), Some(83_333)));
    assert_eq!(v["planos"][0]["valor"], 250_000);
    // Do mês -3 para cá: quatro clínicas pagando 250 mil. Uma saiu, uma foi e voltou, uma cresceu e uma perdeu o desconto.
    let r = le(&b, &c, "/plataforma/financeiro?meses=4").await["retencao"].clone();
    assert_eq!(r, json!({ "liquida": 10_000, "bruta": 8_800, "clinicas": 7_500 }));
    let turmas: Vec<(i64, Value)> =
        v["turmas"].as_array().unwrap().iter().map(|t| (n(t, "entraram"), t["ficaram"].clone())).collect();
    assert_eq!(
        turmas,
        [(2, json!([2, 2, 2, 1, 1, 2, 2])), (1, json!([1, 1, 1, 0, 0, 0])), (1, json!([1, 1, 1, 1, 1])),]
    );
    // Os três últimos fechados mudaram -90, -30 e +100 mil. O desconto que acabou já está no certo.
    let p = v["previsao"].as_array().unwrap();
    assert_eq!((p.len(), n(&p[0], "certo"), n(&p[0], "provavel")), (6, 250_000, 243_334));
    assert!(p[1]["conta"].as_str().unwrap().contains("menos 2 vezes"), "{}", p[1]);
    // Mês passado não muda, nem para quem tem a chave do painel.
    for sql in ["update plataforma_receita set para = 0", "delete from plataforma_receita"] {
        assert!(sqlx::raw_sql(sql).execute(&b.dono).await.is_err(), "{sql}");
    }
    assert_eq!(pede(&b, &c, "GET", "/plataforma/financeiro?meses=0", None).await.0, S::UNPROCESSABLE_ENTITY);
    assert_eq!(
        pede(&b, &c, "GET", "/plataforma/financeiro/movimentos?tipo=outro", None).await.0,
        S::UNPROCESSABLE_ENTITY
    );
}

/// Pelas rotas de verdade, com o gatilho no lugar.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_toque_no_contrato_vira_movimento(dono: PgPool) {
    let b = banca(dono).await;
    roda(&b, "update planos set preco = 40000").await;
    contrata(&b).await;
    let c = entra(&b).await;
    let (a, z) = (b.casas[0].id, b.casas[1].id);
    // Preço de prova: o de verdade não mora no repositório.
    let preco = 40_000;
    let hoje = async |k: &str| le(&b, &c, "/plataforma/financeiro").await["hoje"][k].as_i64().unwrap();
    assert_eq!((hoje("recorrente").await, hoje("clinicas").await), (preco * 2, 2));

    // Desconto: com papel, versão, dia e tamanho certos.
    let rota = format!("/plataforma/clinicas/{a}/desconto");
    let corpo = |v: i32, valor: i64, ate: &str| json!({ "versao": v, "valor": valor, "ate": ate, "motivo": "Indicou outra clínica" });
    let v0 = versao(&b, a).await;
    assert_eq!(
        codigo(&pede(&b, &c, "POST", &rota, Some(corpo(v0, preco + 1, "2099-01-01"))).await.1),
        "dia_invalido"
    );
    let ate: String =
        sqlx::query_scalar("select (current_date + 60)::text").fetch_one(&b.dono).await.unwrap();
    assert_eq!(
        codigo(&pede(&b, &c, "POST", &rota, Some(corpo(v0, preco + 1, &ate))).await.1),
        "desconto_invalido"
    );
    assert_eq!(pede(&b, &c, "POST", &rota, Some(corpo(v0 + 9, 1000, &ate))).await.0, S::CONFLICT);
    let (st, v) = pede(&b, &c, "POST", &rota, Some(corpo(v0, 1000, &ate))).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(
        (v["desconto"]["valor"].as_i64(), v["desconto"]["ate"].as_str()),
        (Some(1000), Some(ate.as_str()))
    );
    assert_eq!(hoje("recorrente").await, preco * 2 - 1000);
    // Mensalidade menor do que o desconto que vale ficaria negativa.
    let curta = json!({ "versao": v["versao"], "valor": 999 });
    let r = pede(&b, &c, "PATCH", &format!("/plataforma/clinicas/{a}"), Some(curta)).await;
    assert_eq!(codigo(&r.1), "desconto_maior");
    // Daqui a três meses ele acabou sozinho, e a previsão já sabe.
    let p = le(&b, &c, "/plataforma/financeiro").await["previsao"].clone();
    assert_eq!((p[0]["certo"].as_i64(), p[5]["certo"].as_i64()), (Some(preco * 2 - 1000), Some(preco * 2)));
    assert_eq!(pede(&b, &c, "DELETE", &format!("{rota}?versao=0"), None).await.0, S::CONFLICT);
    assert_eq!(pede(&b, &c, "DELETE", &rota, None).await.0, S::OK);
    assert_eq!(hoje("recorrente").await, preco * 2);

    // Valor combinado, suspensão e volta, pela tela da clínica.
    let r = format!("/plataforma/clinicas/{z}");
    for corpo in [
        json!({ "valor": preco + 5000 }),
        json!({ "situacao": "suspensa", "aviso": "Combinado por telefone" }),
        json!({ "situacao": "ativa" }),
    ] {
        let mut corpo = corpo;
        corpo["versao"] = json!(versao(&b, z).await);
        let (st, v) = pede(&b, &c, "PATCH", &r, Some(corpo)).await;
        assert_eq!(st, S::OK, "{v}");
    }
    // O que sobe espera os trinta dias do aviso, e só então entra na conta.
    assert_eq!(hoje("recorrente").await, preco * 2);
    roda(&b, "update assinatura_aumentos set vale_em = current_date - 1 where situacao = 'marcado'").await;
    plataforma::cobra_ja(&b.app).await.unwrap();
    assert_eq!(hoje("recorrente").await, preco * 2 + 5000);
    // O preço do plano mexe em quem não tem valor combinado, e só nele.
    roda(&b, "update planos set preco = preco + 700 where id = 'essencial'").await;
    assert_eq!(hoje("recorrente").await, preco * 2 + 5700);
    let l = le(&b, &c, "/plataforma/financeiro/movimentos").await;
    let mut tipos: Vec<&str> =
        l["itens"].as_array().unwrap().iter().map(|m| m["tipo"].as_str().unwrap()).collect();
    tipos.sort_unstable();
    assert_eq!(tipos, ["cresceu", "cresceu", "cresceu", "encolheu", "nova", "nova", "perdida", "voltou"]);
    let caiu = l["itens"].as_array().unwrap().iter().find(|m| m["tipo"] == "perdida").unwrap();
    assert_eq!((caiu["motivo"].as_str(), caiu["para"].is_null()), (Some("Combinado por telefone"), true));
    // Tudo no histórico, com a corrente inteira.
    let h = le(&b, &c, "/plataforma/historico").await.to_string();
    assert!(h.contains("deu_desconto") && h.contains("tirou_desconto"), "{h}");
    let selo = le(&b, &c, "/plataforma/historico/conferir").await;
    assert!(selo["total"].as_i64().unwrap() > 0 && selo["quebrou"].is_null(), "{selo}");
    // Cliente que não existe.
    let r = format!("/plataforma/clinicas/{}/desconto", novo_id());
    assert_eq!(pede(&b, &c, "POST", &r, Some(corpo(1, 10, &ate))).await.0, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn atraso_so_de_quem_o_painel_acompanha(dono: PgPool) {
    let b = banca(dono).await;
    roda(&b, "update planos set preco = 40000").await;
    contrata(&b).await;
    let c = entra(&b).await;
    let a = b.casas[0].id;
    // Preço de prova: o de verdade não mora no repositório.
    let preco = 40_000;
    // Vence dia 28, e a outra não tem nada anotado antes deste mês.
    // A receita nasce hoje; do dia 29 em diante o dia 28 ficaria antes dela e a conta daria zero.
    // Por isso a linha volta ao primeiro dia do mês. A trava de só-acrescentar sai e volta num
    // lote só, que é uma transação: se algo falhar no meio, a trava continua ligada.
    roda(
        &b,
        "alter table plataforma_receita disable trigger plataforma_receita_fixa; \
         update plataforma_receita set quando = date_trunc('month', now() at time zone 'America/Sao_Paulo') at time zone 'America/Sao_Paulo'; \
         alter table plataforma_receita enable trigger plataforma_receita_fixa",
    )
    .await;
    roda(&b, "update contratos set dia_vence = 28").await;
    let antes = le(&b, &c, "/plataforma/financeiro").await;
    assert_eq!(
        antes["hoje"]["a_receber"].as_i64().unwrap() + antes["hoje"]["atrasado"].as_i64().unwrap(),
        preco * 2
    );
    roda(
        &b,
        &format!(
            "insert into plataforma_faturas (clinica_id, mes, valor, situacao, em, como) \
             select '{a}', (date_trunc('month', now() at time zone 'America/Sao_Paulo') - make_interval(months => g))::date, 7000, case g when 2 then 'aberta' else 'paga' end, case when g <> 2 then current_date end, case when g <> 2 then 'pix' end from generate_series(1, 3) g"
        ),
    )
    .await;
    let v = le(&b, &c, "/plataforma/financeiro").await;
    let devendo: i64 = v["atraso"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["faixa"] != "1a7")
        .map(|f| f["valor"].as_i64().unwrap())
        .sum();
    assert_eq!(devendo, 7000, "{v}");
    assert_eq!(
        v["meses"].as_array().unwrap().iter().map(|m| m["recebido"].as_i64().unwrap()).sum::<i64>(),
        14_000
    );
    // Ninguém foi suspenso nem cobrado por isso.
    assert_eq!(numero(&b, "select count(*) from contratos where situacao = 'ativa'").await, 2);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn gasto_que_se_repete_guarda_o_passado(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let mes = async |m: i32| -> String {
        sqlx::query_scalar("select to_char(date_trunc('month', now() at time zone 'America/Sao_Paulo') - make_interval(months => $1), 'YYYY-MM')")
            .bind(m)
            .fetch_one(&b.dono)
            .await
            .unwrap()
    };
    let (velho, passado, agora) = (mes(3).await, mes(1).await, mes(0).await);
    let id = novo_id();
    let g = json!({ "id": id, "nome": "Máquina", "valor": 40_000, "mes": velho, "todo_mes": true, "tipo": "servidor" });
    for _ in 0..2 {
        let (st, v) = pede(&b, &c, "POST", "/plataforma/gastos", Some(g.clone())).await;
        assert_eq!((st, v["valor"].as_i64()), (S::CREATED, Some(40_000)), "{v}");
    }
    let so = json!({ "nome": "Análise da marca", "valor": 90_000, "mes": agora, "tipo": "outro" });
    let so = pede(&b, &c, "POST", "/plataforma/gastos", Some(so)).await.1;
    let total =
        async |m: &str| le(&b, &c, &format!("/plataforma/gastos?mes={m}")).await["total"].as_i64().unwrap();
    assert_eq!((total(&velho).await, total(&passado).await, total(&agora).await), (40_000, 40_000, 130_000));
    // Subiu este mês: o que já passou fica como foi.
    let r = format!("/plataforma/gastos/{id}");
    let (st, novo) = pede(&b, &c, "PATCH", &r, Some(json!({ "versao": 1, "valor": 55_000 }))).await;
    assert_eq!(st, S::OK, "{novo}");
    assert_eq!((total(&passado).await, total(&agora).await), (40_000, 145_000));
    assert_eq!(pede(&b, &c, "PATCH", &r, Some(json!({ "versao": 1, "nome": "Outra" }))).await.0, S::CONFLICT);
    let ruim = json!({ "versao": 2, "ate": "2001-01" });
    assert_eq!(codigo(&pede(&b, &c, "PATCH", &r, Some(ruim)).await.1), "mes_invalido");
    // Tirar o que se repete para daqui para a frente; o de um mês só some.
    for x in [&novo["id"], &so["id"]] {
        let r = format!("/plataforma/gastos/{}", x.as_str().unwrap());
        assert_eq!(pede(&b, &c, "DELETE", &r, None).await.0, S::NO_CONTENT);
    }
    assert_eq!((total(&passado).await, total(&agora).await), (40_000, 0));
    let v = le(&b, &c, "/plataforma/financeiro").await;
    let gasto: Vec<i64> =
        v["meses"].as_array().unwrap().iter().map(|m| m["gasto"].as_i64().unwrap()).collect();
    assert_eq!(&gasto[8..], [40_000, 40_000, 40_000, 0]);
    assert_eq!(
        pede(&b, &c, "DELETE", &format!("/plataforma/gastos/{}", novo_id()), None).await.0,
        S::NOT_FOUND
    );
}

/// Quem pagou pelo site já nasce ativa, e continua em Chegada até o primeiro recebimento, com o passo em que parou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_pagou_pelo_site_aparece_na_chegada_e_avisa_se_parar(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let a = b.casas[0].id;
    let fica = async |dias: i32| {
        roda(&b, &format!(
            "update contratos set situacao = 'ativa', telefone = '(11) 98888-0000' where clinica_id = '{a}'; \
             update primeiros_passos set aberta_em = now() - interval '{dias} days', com = 'sozinho', recebe = 'particular', vem = 'agora' where clinica_id = '{a}'; \
             delete from sessoes where clinica_id = '{a}'; update clinicas set criada_em = now() - interval '{dias} days' where id = '{a}'"
        )).await;
    };
    let item = async || {
        let v = le(&b, &c, "/plataforma/implantacao").await["itens"].clone();
        v.as_array().unwrap().iter().find(|x| x["clinica"]["id"] == json!(a)).cloned()
    };
    let aberto = async || {
        plataforma::confere_ja(&b.app).await.unwrap();
        let v = le(&b, &c, "/plataforma/incidentes").await;
        v["itens"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["regra"] == "clinica_parou" && i["fechou_em"].is_null())
    };
    fica(1).await;
    let x = item().await.expect("quem pagou hoje está chegando");
    assert_eq!((&x["dentro"]["onde"], &x["dentro"]["com"]), (&json!("horario"), &json!("sozinho")), "{x}");
    assert_eq!(x["telefone"], "(11) 98888-0000");
    assert!(!x.to_string().contains("Nair"), "nada de paciente: {x}");
    assert!(!aberto().await, "no primeiro dia ninguém liga");
    fica(5).await;
    assert!(aberto().await, "pagou e parou");
    fica(60).await;
    assert!(item().await.is_none(), "depois de 45 dias sai da Chegada");
    // Ele espera cinco minutos sem ver o motivo, para não abrir e fechar à toa.
    roda(&b, "update plataforma_incidentes set visto_em = now() - interval '6 minutes'").await;
    assert!(!aberto().await, "e o aviso fecha sozinho");
    fica(1).await;
    // Atendeu e só recebe por convênio: a operadora paga semanas depois, e isso não é estar parado.
    roda(&b, &format!(
        "insert into atendimentos (clinica_id, id, paciente_id, profissional_id, situacao, texto, encerrado_em, encerrado_por, resumo_hash) \
         select '{a}', gen_random_uuid(), (select id from pacientes where clinica_id = '{a}' limit 1), p.id, 'encerrado', 'Veio.', now(), p.id, '\\x00' \
         from profissionais p where p.clinica_id = '{a}' limit 1"
    )).await;
    assert_eq!(item().await.unwrap()["dentro"]["onde"], "receber", "particular que atendeu ainda recebe");
    roda(&b, &format!("update primeiros_passos set recebe = 'convenio' where clinica_id = '{a}'")).await;
    assert!(item().await.is_none(), "só convênio e já atendeu: chegou, e sai da lista");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn implantacao_diz_o_que_falta_sem_abrir_nada(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let a = b.casas[0].id;
    roda(&b, &format!("update contratos set situacao = 'implantacao', passo = 1 where clinica_id = '{a}'"))
        .await;
    roda(&b, "update primeiros_passos set aberta_em = now() - interval '60 days'").await;
    roda(&b, &format!("update contratos set passo_desde = now() - interval '9 days', area = 'Clínica médica' where clinica_id = '{a}'")).await;
    let item = async || le(&b, &c, "/plataforma/implantacao").await["itens"].clone();
    let v = item().await;
    assert_eq!(v.as_array().unwrap().len(), 1, "a que já anda não está chegando");
    let x = &v[0];
    assert_eq!((x["etapa"].as_str(), x["dias"].as_i64()), (Some("dados"), Some(9)));
    assert_eq!(
        x["feito"],
        json!({ "area": true, "equipe": true, "pacientes": true, "agenda": false, "primeiro_atendimento": false, "primeiro_recebimento": false })
    );
    assert_eq!(x["trava"], "Há 9 dias na mesma etapa. Falta o primeiro horário na agenda.");
    let r = format!("/plataforma/implantacao/{a}");
    let eu = le(&b, &c, "/plataforma/eu").await["id"].clone();
    let muda = json!({ "versao": x["versao"], "etapa": "equipe", "quem": eu });
    let (st, v) = pede(&b, &c, "PATCH", &r, Some(muda.clone())).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(
        (v["etapa"].as_str(), v["dias"].as_i64(), v["trava"].is_null()),
        (Some("equipe"), Some(0), true)
    );
    assert_eq!(v["quem"]["nome"], "Sofia Lins");
    assert_eq!(pede(&b, &c, "PATCH", &r, Some(muda)).await.0, S::CONFLICT);
    let v = v["versao"].clone();
    let (st, x) = pede(&b, &c, "PATCH", &r, Some(json!({ "versao": v, "quem": null }))).await;
    assert_eq!((st, x["quem"].is_null()), (S::OK, true));
    let ruim = json!({ "versao": x["versao"], "etapa": "festa" });
    assert_eq!(codigo(&pede(&b, &c, "PATCH", &r, Some(ruim)).await.1), "etapa_desconhecida");
    let r = format!("/plataforma/implantacao/{}", b.casas[1].id);
    assert_eq!(
        pede(&b, &c, "PATCH", &r, Some(json!({ "versao": 1 }))).await.0,
        S::NOT_FOUND,
        "já está ativa"
    );
    // Dia da primeira receita: só quando fica ativa.
    assert_eq!(le(&b, &c, "/plataforma/financeiro").await["hoje"]["clinicas"], 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn clinica_pede_ajuda_e_a_silvea_responde(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    // O pedido que falhou, com o código que a pessoa viu na tela.
    b.pede(0, Cargo::Recepcao, "GET", "/quebra/7", None).await;
    plataforma::bate_ja(&b.app).await.unwrap();
    let erro: Uuid = sqlx::query_scalar(
        "select id from plataforma_registros where clinica_id = $1 and erro_id is not null limit 1",
    )
    .bind(b.casas[0].id)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    let t = erro.simple().to_string();
    let codigo_da_tela = format!("{}-{}", &t[..4], &t[4..8]).to_uppercase();
    let id = novo_id();
    let novo = json!({
        "id": id, "assunto": "Não abre a agenda da Nair, CPF 123.456.789-09", "codigo": codigo_da_tela, "tela": "agenda",
        "texto": "Cliquei e parou. Me liga no (11) 98765-4321 ou bia@lumiar.exemplo",
    });
    for _ in 0..2 {
        let (st, v) = b.pede(0, Cargo::Recepcao, "POST", "/ajuda", Some(novo.clone())).await;
        assert_eq!(st, S::CREATED, "{v}");
        assert_eq!(v["mensagens"].as_array().unwrap().len(), 1, "o mesmo pedido não abre dois");
        let t = v.to_string();
        assert!(!t.contains("123.456") && !t.contains("98765") && !t.contains("bia@"), "{t}");
    }
    let ruim = json!({ "assunto": "Oi, tudo", "texto": "x", "codigo": "xyz" });
    assert_eq!(codigo(&b.pede(0, Cargo::Recepcao, "POST", "/ajuda", Some(ruim)).await.1), "codigo_invalido");

    // Colega não lê, gerência lê, vizinho não acha.
    let r = format!("/ajuda/{id}");
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", &r, None).await.0, S::OK);
    assert_eq!(b.pede(0, Cargo::Enfermagem, "GET", &r, None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, Cargo::Gerencia, "GET", &r, None).await.0, S::OK);
    for (m, x, v) in [
        ("GET", r.clone(), None),
        ("POST", format!("{r}/mensagens"), Some(json!({ "texto": "oi" }))),
        ("POST", format!("{r}/resolvido"), Some(json!({}))),
    ] {
        assert_eq!(b.pede(1, Cargo::Gerencia, m, &x, v).await.0, S::NOT_FOUND, "{m} {x}");
    }
    let (st, v) = b.pede(1, Cargo::Gerencia, "POST", "/ajuda", Some(novo)).await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "id_repetido"));
    assert_eq!(b.pede(1, Cargo::Gerencia, "GET", "/ajuda", None).await.1["itens"], json!([]));
    assert_eq!(b.pede(0, Cargo::Enfermagem, "GET", "/ajuda", None).await.1["itens"], json!([]));

    // Do lado da Silvea, o código leva ao registro.
    plataforma::confere_ja(&b.app).await.unwrap();
    let p = format!("/plataforma/chamados/{id}");
    let v = le(&b, &c, &p).await;
    assert_eq!(
        (v["registro"].as_str(), v["erro_id"].is_string()),
        (Some(erro.to_string().as_str()), true),
        "{v}"
    );
    assert_eq!(
        (v["situacao"].as_str(), v["prioridade"].as_str(), v["tela"].as_str()),
        (Some("novo"), Some("normal"), Some("agenda"))
    );
    assert_eq!(v["clinica"]["id"], json!(b.casas[0].id));
    let l = le(&b, &c, "/plataforma/chamados?situacao=abertos&quem=ninguem&busca=nao%20abre").await;
    assert_eq!((l["itens"].as_array().unwrap().len(), l["somas"]["novo"].as_i64()), (1, Some(1)), "{l}");
    for f in ["situacao=resolvido", "busca=outra", "clinica=00000000-0000-0000-0000-000000000000", "cursor=1"]
    {
        assert_eq!(le(&b, &c, &format!("/plataforma/chamados?{f}")).await["itens"], json!([]), "{f}");
    }

    // Na primeira tela: quem ninguém pegou e quem já devia ter resposta.
    let resumo = async || le(&b, &c, "/plataforma/resumo").await["chamados"].clone();
    assert_eq!(resumo().await, json!({ "novos_sem_dono": 1, "passaram_do_prazo": 0 }));
    assert!(le(&b, &c, "/plataforma/resumo").await["chamado_da_vez"].is_string(), "um toque abre a conversa");
    roda(&b, "update ajuda_chamados set prazo_em = now() - interval '1 minute'").await;
    assert_eq!(resumo().await, json!({ "novos_sem_dono": 1, "passaram_do_prazo": 1 }));

    // Peso, nota de dentro e resposta.
    let eu = le(&b, &c, "/plataforma/eu").await["id"].clone();
    let (st, v) = pede(
        &b,
        &c,
        "PATCH",
        &p,
        Some(json!({ "versao": v["versao"], "prioridade": "parou", "situacao": "andando", "dono": eu })),
    )
    .await;
    assert_eq!((st, v["dono"]["nome"].as_str()), (S::OK, Some("Sofia Lins")), "{v}");
    let falta =
        numero(&b, "select extract(epoch from prazo_em - criado_em)::bigint from ajuda_chamados").await;
    assert!((3590..=3610).contains(&falta), "parado vale uma hora: {falta}");
    let fala = format!("{p}/mensagens");
    pede(&b, &c, "POST", &fala, Some(json!({ "texto": "É o caso do 111.222.333-44", "interna": true })))
        .await;
    let (st, v) = pede(&b, &c, "POST", &fala, Some(json!({ "texto": "Arrumamos. Pode testar?" }))).await;
    assert_eq!(
        (st, v["situacao"].as_str(), v["prazo_em"].is_null()),
        (S::CREATED, Some("espera_clinica"), true),
        "{v}"
    );
    assert_eq!(resumo().await, json!({ "novos_sem_dono": 0, "passaram_do_prazo": 0 }), "a vez é da clínica");
    assert!(v["primeira_resposta_min"].is_i64() && !v.to_string().contains("111.222"));
    let (_, v) = b.pede(0, Cargo::Recepcao, "GET", &r, None).await;
    let de: Vec<&str> =
        v["mensagens"].as_array().unwrap().iter().map(|m| m["de"].as_str().unwrap()).collect();
    assert_eq!(de, ["clinica", "silvea"], "a nota de dentro não aparece");
    let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
    let nota: i64 = sqlx::query_scalar("select count(*) from ajuda_mensagens where de = 'nota'")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert_eq!(nota, 0, "nem pelo banco");
    drop(tx);

    // Escreveu de novo, volta para a fila; resolveu, com nota.
    let (_, v) = b
        .pede(0, Cargo::Recepcao, "POST", &format!("{r}/mensagens"), Some(json!({ "texto": "Ainda não" })))
        .await;
    assert_eq!((v["situacao"].as_str(), v["prazo_em"].is_string()), (Some("andando"), true));
    assert_eq!(
        b.pede(0, Cargo::Recepcao, "POST", &format!("{r}/resolvido"), Some(json!({ "nota": 9 }))).await.0,
        S::UNPROCESSABLE_ENTITY
    );
    let (_, v) =
        b.pede(0, Cargo::Recepcao, "POST", &format!("{r}/resolvido"), Some(json!({ "nota": 5 }))).await;
    assert_eq!((v["situacao"].as_str(), v["nota"].as_i64()), (Some("resolvido"), Some(5)));
    let h = le(&b, &c, "/plataforma/historico").await.to_string();
    for a in ["mudou_chamado", "respondeu_chamado", "anotou_chamado"] {
        assert!(h.contains(a), "{a}");
    }
    assert!(!h.contains("Arrumamos"), "o texto fica no chamado");
    let a = numero(&b, "select count(*) from auditoria where alvo = 'ajuda'").await;
    assert_eq!(a, 3, "abriu, escreveu e resolveu");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn clinica_suspensa_ainda_pede_ajuda_e_ninguem_enche(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    roda(
        &b,
        &format!(
            "update contratos set situacao = 'suspensa', aviso = 'Combinado' where clinica_id = '{}'",
            b.casas[0].id
        ),
    )
    .await;
    b.app.esquece(b.casas[0].id).await;
    let pede = async |n: usize| {
        let v = json!({ "assunto": format!("Pedido {n}"), "texto": "Quero voltar" });
        b.pede(0, Cargo::Gerencia, "POST", "/ajuda", Some(v)).await
    };
    let (st, v) = pede(0).await;
    assert_eq!(st, S::CREATED, "{v}");
    let mut cheio = false;
    for n in 1..60 {
        if pede(n).await.0 == S::TOO_MANY_REQUESTS {
            cheio = true;
            break;
        }
    }
    assert!(cheio, "há um teto por hora");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn saude_tem_seis_partes_e_guarda_o_dia(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let a = b.casas[0].id;
    roda(
        &b,
        &format!(
            "update contratos set desde = current_date - 200; \
             insert into plataforma_uso_dias (clinica_id, dia, usuario_id) \
               select '{a}', (now() at time zone 'America/Sao_Paulo')::date - g, u.id from generate_series(0, 11) g, usuarios u where u.clinica_id = '{a}'; \
             insert into plataforma_saude_dias values ('{a}', (now() at time zone 'America/Sao_Paulo')::date - 32, 41)"
        ),
    )
    .await;
    let v = le(&b, &c, "/plataforma/saude-das-clinicas").await;
    let l = v["itens"].as_array().unwrap();
    assert_eq!(l.len(), 2);
    for x in l {
        let p = x["partes"].as_array().unwrap();
        let soma = |k: &str| p.iter().map(|p| p[k].as_i64().unwrap()).sum::<i64>();
        assert_eq!((p.len(), soma("de"), soma("pontos")), (6, 100, x["pontos"].as_i64().unwrap()), "{x}");
    }
    assert_eq!(l[1]["clinica"]["id"], json!(a), "quem vai pior vem primeiro: {v}");
    let pontos = |n: usize, i: usize| l[n]["partes"][i]["pontos"].as_i64().unwrap();
    assert_eq!((pontos(1, 0), pontos(1, 1), l[1]["antes"].as_i64()), (25, 20, Some(41)));
    assert_eq!((pontos(0, 0), pontos(0, 1), l[0]["antes"].is_null()), (0, 0, true));
    plataforma::confere_ja(&b.app).await.unwrap();
    assert_eq!(
        numero(&b, "select count(*) from plataforma_saude_dias where dia = (now() at time zone 'America/Sao_Paulo')::date").await,
        2
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn tarefa_da_equipe_nasce_muda_e_sai(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let eu = le(&b, &c, "/plataforma/eu").await["id"].clone();
    let r = "/plataforma/tarefas-da-equipe";
    let nova = json!({ "id": novo_id(), "texto": "Ligar para a Lumiar", "clinica_id": b.casas[0].id, "para": eu, "ate": "2099-01-02" });
    for _ in 0..2 {
        let (st, v) = pede(&b, &c, "POST", r, Some(nova.clone())).await;
        assert_eq!((st, v["para"]["nome"].as_str()), (S::CREATED, Some("Sofia Lins")), "{v}");
    }
    let l = le(&b, &c, r).await;
    assert_eq!(l["itens"].as_array().unwrap().len(), 1);
    let uma = format!("{r}/{}", l["itens"][0]["id"].as_str().unwrap());
    let (st, v) = pede(&b, &c, "PATCH", &uma, Some(json!({ "versao": 1, "feita": true, "ate": null }))).await;
    assert_eq!((st, v["feita_em"].is_string(), v["ate"].is_null()), (S::OK, true, true), "{v}");
    assert_eq!(v["clinica"]["id"], json!(b.casas[0].id), "o que não veio não muda");
    assert_eq!(
        pede(&b, &c, "PATCH", &uma, Some(json!({ "versao": 1, "feita": false }))).await.0,
        S::CONFLICT
    );
    let (_, v) = pede(&b, &c, "PATCH", &uma, Some(json!({ "versao": 2, "feita": false }))).await;
    assert!(v["feita_em"].is_null());
    let ruim = json!({ "texto": "Ligar", "para": novo_id() });
    assert_eq!(codigo(&pede(&b, &c, "POST", r, Some(ruim)).await.1), "pessoa_desconhecida");
    assert_eq!(pede(&b, &c, "DELETE", &uma, None).await.0, S::NO_CONTENT);
    assert_eq!(pede(&b, &c, "DELETE", &uma, None).await.0, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn provedor_guarda_a_senha_e_nao_devolve(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let r = "/plataforma/provedores/email";
    let v = le(&b, &c, r).await;
    assert_eq!((v["ligado"].as_bool(), v["versao"].as_i64()), (Some(false), Some(0)));
    assert_eq!(pede(&b, &c, "GET", "/plataforma/provedores/banco", None).await.0, S::NOT_FOUND);
    let certo = json!({
        "versao": 0, "ligado": true, "remetente": "avisos@silvea.exemplo", "servidor": "smtp.exemplo.com", "porta": 587,
        "usuario": "avisos", "segredo": "segredo-de-mentira-9Z8Y",
    });
    let sem = |k: &str, v: Value| {
        let mut x = certo.clone();
        x[k] = v;
        x
    };
    for (x, e) in [
        (sem("segredo", Value::Null), "falta_segredo"),
        (sem("remetente", json!("avisos")), "email_invalido"),
        (sem("servidor", json!("http://10.0.0.1/x")), "servidor_invalido"),
        (sem("segredo", json!("curto")), "segredo_invalido"),
    ] {
        assert_eq!(codigo(&pede(&b, &c, "PUT", r, Some(x)).await.1), e);
    }
    let (st, v) = pede(&b, &c, "PUT", r, Some(certo.clone())).await;
    assert_eq!((st, v["final"].as_str(), v["versao"].as_i64()), (S::OK, Some("9Z8Y"), Some(1)), "{v}");
    assert_eq!(pede(&b, &c, "PUT", r, Some(certo)).await.0, S::CONFLICT);
    // Em branco mantém a de antes.
    let (_, v) = pede(
        &b,
        &c,
        "PUT",
        r,
        Some(json!({ "versao": 1, "ligado": true, "usuario": "outro", "segredo": "" })),
    )
    .await;
    assert_eq!(
        (v["final"].as_str(), v["usuario"].as_str(), v["servidor"].as_str()),
        (Some("9Z8Y"), Some("outro"), Some("smtp.exemplo.com"))
    );
    let tudo = format!("{v}{}", le(&b, &c, "/plataforma/historico").await);
    assert!(!tudo.contains("segredo-de-mentira"), "{tudo}");
    let claro: bool =
        sqlx::query_scalar("select position('mentira'::bytea in segredo) > 0 from plataforma_provedores")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert!(!claro, "no banco ela está fechada");
    // Desligar apaga.
    let (_, v) = pede(&b, &c, "PUT", r, Some(json!({ "versao": 2, "ligado": false }))).await;
    assert!(v["final"].is_null() && v["ligado"] == false);
    assert_eq!(numero(&b, "select count(*) from plataforma_provedores where segredo is not null").await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn limite_do_plano_e_combinado_a_parte(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let a = b.casas[0].id;
    let (plano, casa) = ("/plataforma/planos/essencial/limites", format!("/plataforma/clinicas/{a}/limites"));
    let v = le(&b, &c, plano).await;
    let gente =
        numero(&b, &format!("select count(*) from usuarios where clinica_id = '{a}' and ativo")).await;
    let (st, v) = pede(
        &b,
        &c,
        "PUT",
        plano,
        Some(json!({ "versao": v["versao"], "limites": { "pessoas": gente, "ia_mes": null }, "quem_ja_esta": "muda" })),
    )
    .await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!((v["limites"]["pessoas"].as_i64(), v["limites"]["ia_mes"].is_null()), (Some(gente), true));
    for (l, e) in [(json!({ "cafe": 1 }), "limite_desconhecido"), (json!({ "pessoas": -1 }), "teto_invalido")]
    {
        let x = json!({ "versao": v["versao"], "limites": l });
        assert_eq!(codigo(&pede(&b, &c, "PUT", plano, Some(x)).await.1), e);
    }
    let pessoas =
        |v: &Value| v["itens"].as_array().unwrap().iter().find(|i| i["id"] == "pessoas").unwrap().clone();
    let v = le(&b, &c, &casa).await;
    let p = pessoas(&v);
    assert_eq!(
        (p["usado"].as_i64(), p["teto"].as_i64(), p["excecao"].is_null()),
        (Some(gente), Some(gente), true),
        "{p}"
    );
    let perto = async || {
        le(&b, &c, "/plataforma/limites/perto").await["itens"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["id"] == "pessoas")
            .map(|i| i["clinica"]["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(perto().await.len(), 2);
    // Mais folga para uma, com motivo e dia.
    let e = json!({ "versao": 0, "limites": { "pessoas": { "teto": 100, "ate": "2099-01-01", "motivo": "Abriu a segunda unidade" } } });
    let (st, v) = pede(&b, &c, "PUT", &casa, Some(e.clone())).await;
    assert_eq!(st, S::OK, "{v}");
    let p = pessoas(&v);
    assert_eq!(
        (p["teto"].as_i64(), p["do_plano"].as_i64(), p["excecao"]["teto"].as_i64()),
        (Some(100), Some(gente), Some(100)),
        "{p}"
    );
    assert_eq!(perto().await, [b.casas[1].id.to_string()]);
    // A lista, a ficha e o uso dizem o combinado, e não o número do plano.
    let cabem = async |rota: &str| {
        let l = le(&b, &c, rota).await;
        l["itens"].as_array().unwrap().iter().find(|i| i["id"] == json!(a)).unwrap()["cabem"].as_i64()
    };
    assert_eq!((cabem("/plataforma/clinicas").await, cabem("/plataforma/uso").await), (Some(100), Some(100)));
    assert_eq!(pede(&b, &c, "PUT", &casa, Some(e)).await.0, S::CONFLICT);
    let sem = json!({ "versao": v["versao"], "limites": { "pessoas": { "teto": null, "ate": null, "motivo": "Piloto" } } });
    let (_, v) = pede(&b, &c, "PUT", &casa, Some(sem)).await;
    assert!(pessoas(&v)["teto"].is_null() && pessoas(&v)["excecao"]["motivo"] == "Piloto", "{v}");
    let volta = json!({ "versao": v["versao"], "limites": { "pessoas": null } });
    let (_, v) = pede(&b, &c, "PUT", &casa, Some(volta)).await;
    assert!(pessoas(&v)["teto"] == gente && pessoas(&v)["excecao"].is_null(), "{v}");
    let r = format!("/plataforma/clinicas/{}/limites", novo_id());
    assert_eq!(pede(&b, &c, "PUT", &r, Some(json!({ "versao": 0, "limites": {} }))).await.0, S::NOT_FOUND);
    let h = le(&b, &c, "/plataforma/historico").await.to_string();
    assert!(h.contains("mudou_limites_do_plano") && h.contains("mudou_limites_da_clinica"));
}

/// Cada rota de escrita daqui, com o papel que o contrato dá a ela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_papel_mexe_no_que_e_dele(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let (casa, i) = (b.casas[0].id, novo_id());
    let clinica = |r: &str| format!("/plataforma/clinicas/{casa}/{r}");
    let desconto = json!({ "versao": 99, "valor": 1, "ate": "2000-01-01", "motivo": "x" });
    let email = json!({ "versao": 9, "ligado": false });
    let (cobra, atende, opera): (&[&str], &[&str], &[&str]) =
        (&["financeiro"], &["atendimento"], &["operacao"]);
    let os_dois: &[&str] = &["atendimento", "operacao"];
    let todos: &[&str] = &["atendimento", "operacao", "financeiro"];
    let rotas: Vec<(&str, String, Value, &[&str])> = vec![
        (
            "POST",
            "/plataforma/gastos".into(),
            json!({ "nome": "x", "valor": 0, "mes": "2026-01", "tipo": "x" }),
            cobra,
        ),
        ("PATCH", format!("/plataforma/gastos/{i}"), json!({ "versao": 1 }), cobra),
        ("DELETE", format!("/plataforma/gastos/{i}"), Value::Null, cobra),
        ("POST", clinica("desconto"), desconto, cobra),
        ("DELETE", clinica("desconto?versao=99"), Value::Null, cobra),
        ("PUT", "/plataforma/planos/essencial/limites".into(), json!({ "versao": 99, "limites": {} }), cobra),
        ("PUT", clinica("limites"), json!({ "versao": 99, "limites": {} }), &["atendimento", "financeiro"]),
        ("PATCH", format!("/plataforma/implantacao/{casa}"), json!({ "versao": 99 }), atende),
        ("PATCH", format!("/plataforma/chamados/{i}"), json!({ "versao": 1 }), os_dois),
        ("POST", format!("/plataforma/chamados/{i}/mensagens"), json!({ "texto": "x" }), os_dois),
        ("POST", "/plataforma/tarefas-da-equipe".into(), json!({ "texto": "x" }), todos),
        ("PATCH", format!("/plataforma/tarefas-da-equipe/{i}"), json!({ "versao": 1 }), todos),
        ("DELETE", format!("/plataforma/tarefas-da-equipe/{i}"), Value::Null, todos),
        ("PUT", "/plataforma/provedores/email".into(), email, &[]),
        ("POST", "/plataforma/ligacoes/nenhuma/parar".into(), json!({ "motivo": "x" }), opera),
        ("POST", "/plataforma/ligacoes/nenhuma/voltar".into(), Value::Null, opera),
    ];
    for p in ["leitura", "atendimento", "operacao", "financeiro", "dono"] {
        papel(&b, p).await;
        for (m, r, v, de) in &rotas {
            let st = pede(&b, &c, m, r, (!v.is_null()).then(|| v.clone())).await.0;
            let pode = p == "dono" || de.contains(&p);
            assert_eq!(st != S::FORBIDDEN, pode, "{p} {m} {r}: {st}");
            assert_ne!(st, S::INTERNAL_SERVER_ERROR, "{p} {m} {r}");
            assert!(st.is_client_error(), "nada disto podia entrar: {p} {m} {r} {st}");
        }
    }
    // Quem só lê, lê tudo, menos as contas de fora.
    papel(&b, "leitura").await;
    for r in [
        "financeiro",
        "financeiro/movimentos",
        "gastos",
        "implantacao",
        "chamados",
        "saude-das-clinicas",
        "tarefas-da-equipe",
        "limites/perto",
        "estrutura",
        "venda",
    ] {
        le(&b, &c, &format!("/plataforma/{r}")).await;
    }
    assert_eq!(pede(&b, &c, "GET", "/plataforma/provedores/email", None).await.0, S::FORBIDDEN);
    // Do endereço da clínica, nada disto existe.
    let (st, _) = b.pede(0, Cargo::Gerencia, "GET", "/plataforma/financeiro", None).await;
    assert_eq!(st, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn plano_de_uma_pessoa_nasce_cheio_e_nao_pede_ninguem(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    sqlx::raw_sql(
        "update usuarios u set ativo = false where id <> (select id from usuarios x where x.clinica_id = u.clinica_id order by id limit 1); \
         update planos set limites = limites || '{\"pessoas\": 1}'",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    let l = le(&b, &c, "/plataforma/limites/perto").await;
    assert!(l["itens"].as_array().unwrap().iter().all(|i| i["id"] != "pessoas"), "{l}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn estrutura_mostra_a_conta_e_o_que_falta(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    plataforma::bate_ja(&b.app).await.unwrap();
    let v = le(&b, &c, "/plataforma/estrutura").await;
    assert_eq!(
        v["pecas"].as_array().unwrap().iter().filter(|p| p["no_ar"] == true).count(),
        2,
        "servidor e banco: {v}"
    );
    assert!(v["replica"].is_null() && v["copia"]["ultima"].is_null() && v["espaco"]["total"].is_null());
    assert!(
        v["espaco"]["usado"].as_i64().unwrap() > 0
            && v["folga"]["conta"].as_str().unwrap().contains("ainda não foi provada")
    );
    assert!(v["folga"]["cabem_clinicas"].is_null());
    let falta: Vec<&str> =
        v["falta"].as_array().unwrap().iter().map(|f| f["o_que"].as_str().unwrap()).collect();
    for f in ["Segundo servidor", "Banco de reserva", "Cópia fora da máquina", "Tamanho do disco", "E-mail"]
    {
        assert!(falta.contains(&f), "{f}: {falta:?}");
    }
    // Com o que os scripts da máquina escrevem.
    roda(
        &b,
        "insert into plataforma_maquina (nome, numero) values ('disco_usado_mb', 30000), ('disco_total_mb', 50000), ('carga_pedidos_s', 500); \
         insert into plataforma_marcas (nome, certo) values ('copia', true), ('vigia', true); \
         insert into plataforma_dias (dia, pedidos, falhas, recusas, p95_ms, no_ar, esperados, banco_mb) select current_date - g, 1, 0, 0, 1, 1, 1, 5000 - g * 100 from generate_series(1, 10) g on conflict (dia) do update set banco_mb = excluded.banco_mb; \
         create or replace function estado_da_replica() returns table (ligada boolean, atraso_s int, atraso_bytes bigint, desde timestamptz) language sql as 'select true, 3, 2048::bigint, now()'",
    )
    .await;
    let v = le(&b, &c, "/plataforma/estrutura").await;
    assert_eq!(v["replica"], json!({ "ligada": true, "atraso_s": 3, "atraso_bytes": 2048 }));
    assert_eq!(
        (v["espaco"]["cresce_por_dia"].as_f64(), v["espaco"]["cheio_em_dias"].as_i64()),
        (Some(100.0), Some(200)),
        "{v}"
    );
    assert_eq!(
        (v["copia"]["ultima_certa"].as_bool(), v["folga"]["medida"].as_bool()),
        (Some(true), Some(true))
    );
    let nomes: Vec<&str> = v["pecas"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert!(nomes.contains(&"reserva") && nomes.contains(&"vigia"), "{nomes:?}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ligacoes_somam_param_e_nao_contam_segredo(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let (a, z) = (b.casas[0].id, b.casas[1].id);
    let gente = b.casas[0].pessoas[&Cargo::Gerencia].id;
    let vizinha = b.casas[1].pessoas[&Cargo::Gerencia].id;
    for (casa, quem, sit, n) in [(a, gente, "certa", 60), (z, vizinha, "errada", 3)] {
        roda(
            &b,
            &format!(
                "insert into ligacoes_avisos (clinica_id, id, nome, endereco, dica, eventos, segredo, criado_por) \
                   values ('{casa}', '{casa}', 'Nome que não sai', '\\x00', 'https://dica-que-nao-sai.exemplo/...', '{{horario.marcado}}', '\\x00', '{quem}'); \
                 insert into ligacoes_entregas (clinica_id, id, aviso_id, tipo, alvo_id, dados, aconteceu_em, situacao, tentativa, status, ms, erro, terminou_em) \
                   select '{casa}', gen_random_uuid(), '{casa}', 'horario.marcado', gen_random_uuid(), '{{\"corpo\": \"que-nao-sai\"}}', now() - g * interval '1 minute', '{sit}', 1, 200, 80, \
                     case when '{sit}' = 'errada' then 'O outro lado respondeu 503' end, now() from generate_series(1, {n}) g; \
                 insert into ligacoes_contas (clinica_id, ligacao, hora, certas, erradas, ultima_certa, ultimo_erro) select '{casa}', 'avisos', date_trunc('hour', now()), \
                   count(*) filter (where situacao = 'certa'), count(*) filter (where situacao = 'errada'), '{sit}' = 'certa', max(erro) from ligacoes_entregas where clinica_id = '{casa}'"
            ),
        )
        .await;
    }
    roda(&b, &format!(
        "insert into ligacoes_chaves (clinica_id, id, nome, resumo, comeco, alcance, criada_por, expira_em) \
         values ('{a}', gen_random_uuid(), 'Chave da agenda', sha256('x'), 'slc_abcd', '{{agenda.ler}}', '{gente}', now() + interval '30 days')"
    )).await;
    let avisos = async || {
        let v = le(&b, &c, "/plataforma/ligacoes").await;
        v["itens"].as_array().unwrap().iter().find(|l| l["id"] == "avisos").unwrap().clone()
    };
    let v = avisos().await;
    assert_eq!(
        (v["clinicas"].as_i64(), v["certas"].as_i64(), v["erradas"].as_i64()),
        (Some(2), Some(60), Some(3)),
        "{v}"
    );
    assert_eq!(v["com_problema"].as_array().unwrap().len(), 1);
    assert_eq!(
        (&v["com_problema"][0]["clinica"]["id"], v["com_problema"][0]["erro"].as_str()),
        (&json!(z), Some("O outro lado respondeu 503"))
    );
    assert!(v["parada"].is_null());

    // Parar em todas, com o motivo que as clínicas leem, e voltar. As duas podem se repetir.
    let r = "/plataforma/ligacoes/avisos";
    for m in ["Muita falha do outro lado", "Muita falha, já avisamos"] {
        assert_eq!(
            pede(&b, &c, "POST", &format!("{r}/parar"), Some(json!({ "motivo": m }))).await.0,
            S::NO_CONTENT
        );
    }
    let p = avisos().await["parada"].clone();
    assert_eq!(
        (p["motivo"].as_str(), p["quem"].as_str()),
        (Some("Muita falha, já avisamos"), Some("Sofia Lins"))
    );
    assert_eq!(
        pede(&b, &c, "POST", &format!("{r}/parar"), Some(json!({ "motivo": "" }))).await.0,
        S::UNPROCESSABLE_ENTITY
    );
    for _ in 0..2 {
        assert_eq!(pede(&b, &c, "POST", &format!("{r}/voltar"), None).await.0, S::NO_CONTENT);
    }
    assert!(avisos().await["parada"].is_null());
    assert_eq!(
        pede(&b, &c, "POST", "/plataforma/ligacoes/banco/parar", Some(json!({ "motivo": "Teste" }))).await.0,
        S::NOT_FOUND
    );
    let h = numero(
        &b,
        "select count(*) from plataforma_historico where acao in ('parou_ligacao', 'voltou_ligacao')",
    )
    .await;
    assert_eq!(h, 3, "voltar o que já anda não é notícia");

    // Entregas, página por página e por filtro, sem o que passou nem para onde.
    let (mut n, mut cursor, mut vistas) = (0, String::new(), std::collections::HashSet::new());
    loop {
        let v = le(&b, &c, &format!("/plataforma/dev/entregas?{cursor}")).await;
        let t = v.to_string();
        assert!(!t.contains("que-nao-sai") && !t.contains("Nome que"), "{t}");
        for e in v["itens"].as_array().unwrap() {
            n += 1;
            vistas.insert(e["id"].as_str().unwrap().to_owned());
        }
        match v["cursor"].as_str() {
            Some(c) => cursor = format!("cursor={c}"),
            None => break,
        }
    }
    assert_eq!((n, vistas.len()), (63, 63));
    let v = le(&b, &c, &format!("/plataforma/dev/entregas?situacao=errada&clinica={z}")).await;
    assert_eq!(
        (v["itens"].as_array().unwrap().len(), v["itens"][0]["evento"].as_str()),
        (3, Some("horario.marcado"))
    );
    assert_eq!(
        pede(&b, &c, "GET", "/plataforma/dev/entregas?situacao=outra", None).await.0,
        S::UNPROCESSABLE_ENTITY
    );

    plataforma::confere_ja(&b.app).await.unwrap();
    roda(&b, "insert into plataforma_rotas_horas (hora, rota, pedidos, falhas, recusados, soma_ms, faixas) values (date_trunc('hour', now()), 'GET /aberta/agenda', 40, 1, 3, 800, '{0}'), (date_trunc('hour', now()), 'GET /agenda', 900, 0, 0, 900, '{0}')").await;
    let v = le(&b, &c, "/plataforma/dev").await;
    assert_eq!(
        (v["api"]["chamadas_24h"].as_i64(), v["api"]["erradas"].as_i64(), v["api"]["chaves_ativas"].as_i64()),
        (Some(40), Some(4), Some(1)),
        "{v}"
    );
    assert_eq!(
        (v["api"]["por_rota"][0]["rota"].as_str(), v["api"]["por_rota"][0]["ms"].as_i64()),
        (Some("GET /aberta/agenda"), Some(20))
    );
    assert_eq!((v["avisos"]["certos"].as_i64(), v["avisos"]["errados"].as_i64()), (Some(60), Some(3)));
    assert!(
        v["migracoes"][0]["n"].as_i64().unwrap() >= 74 && v["banco"]["conexoes"].as_i64().unwrap() > 0,
        "{v}"
    );
    assert_eq!(v["filas"].as_array().unwrap().len(), 2, "{}", v["filas"]);
}

/// Quem responde pela Silvea se escreve no painel, e o site lê daqui. Só o dono muda.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn os_dados_da_silvea_vao_para_o_site(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let r = "/plataforma/dados";
    let v = le(&b, &c, r).await;
    assert_eq!((&v["versao"], &v["cnpj"], &v["whatsapp"]), (&json!(1), &Value::Null, &Value::Null), "{v}");
    let m = json!({ "versao": 1, "razao_social": " Empresa Inventada Ltda. ", "cnpj": "11222333000181", "endereco": " ",
        "email": "Contato@Silvea.exemplo", "whatsapp": "(11) 98765-4321" });
    let site = plataforma::Vitrine::nova(&b.app);
    assert_eq!(site.agora().await.unwrap().dados, plataforma::Dados::default());
    let (st, v) = pede(&b, &c, "PUT", r, Some(m.clone())).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(
        v,
        json!({ "razao_social": "Empresa Inventada Ltda.", "cnpj": "11.222.333/0001-81", "endereco": null,
            "email": "contato@silvea.exemplo", "encarregado": null, "whatsapp": "5511987654321", "versao": 2 })
    );
    let d = site.agora().await.unwrap().dados.clone();
    assert_eq!(d.cnpj.as_deref(), Some("11.222.333/0001-81"), "a visita seguinte já lê");
    assert_eq!(pede(&b, &c, "PUT", r, Some(m)).await.0, S::CONFLICT);
    for (campo, valor, e) in [
        ("cnpj", "11.222.333/0001-82", "cnpj_invalido"),
        ("email", "sem arroba", "email_invalido"),
        ("whatsapp", "98765-4321", "telefone_invalido"),
    ] {
        let (st, v) = pede(&b, &c, "PUT", r, Some(json!({ "versao": 2, campo: valor }))).await;
        assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, e));
    }
    let h = le(&b, &c, "/plataforma/historico").await.to_string();
    assert!(h.contains("mudou_dados") && h.contains("razao_social"));
    for p in ["financeiro", "operacao", "atendimento", "leitura"] {
        papel(&b, p).await;
        assert_eq!(le(&b, &c, r).await["versao"], 2);
        assert_eq!(pede(&b, &c, "PUT", r, Some(json!({ "versao": 2 }))).await.0, S::FORBIDDEN, "{p}");
    }
    // Do endereço de uma clínica a rota nem existe.
    assert_eq!(b.pede(0, Cargo::Gerencia, "GET", r, None).await.0, S::NOT_FOUND);
}

/// O plano muda, e quem já estava nele não perde limite, recurso nem preço por surpresa. O que melhora vale para todos.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_ja_esta_no_plano_fica_como_estava(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let (a, teste) = (b.casas[0].id, b.casas[1].id);
    roda(&b, "update planos set preco = 10000, usuarios_ate = 3, fora = '{repasses}' where id = 'essencial'")
        .await;
    roda(&b, &format!("update contratos set nasceu_em_teste = true, teste_ate = '2099-01-01' where clinica_id = '{teste}'")).await;
    let muda = async |preco: i64, ate: Option<i32>, fora: &[&str], quem: Option<&str>| {
        let v = numero(&b, "select versao::bigint from planos where id = 'essencial'").await;
        let mut m =
            json!({ "versao": v, "nome": "Essencial", "preco": preco, "usuarios_ate": ate, "fora": fora });
        if let Some(q) = quem {
            m["quem_ja_esta"] = json!(q);
        }
        let (st, v) = pede(&b, &c, "PUT", "/plataforma/planos/essencial", Some(m)).await;
        assert_eq!(st, S::OK, "{v}");
    };
    let ficha = async |id: Uuid| {
        let l = le(&b, &c, "/plataforma/clinicas").await;
        l["itens"].as_array().unwrap().iter().find(|x| x["id"] == json!(id)).unwrap().clone()
    };
    let cabe = async |id: Uuid| {
        let l = le(&b, &c, &format!("/plataforma/clinicas/{id}/limites")).await;
        let p = l["itens"].as_array().unwrap().iter().find(|i| i["id"] == "pessoas").unwrap().clone();
        assert_eq!(p["teto"], p["do_plano"], "{p}");
        p["teto"].as_i64()
    };
    let leva = async |id: Uuid| {
        let l = le(&b, &c, &format!("/plataforma/clinicas/{id}/recursos")).await;
        let l = l["itens"].as_array().unwrap().clone();
        let painel = l.iter().find(|r| r["id"] == "estoque").unwrap()["no_plano"] == true;
        // O que a clínica lê por dentro é a mesma conta.
        let la = numero(
            &b,
            &format!(
                "select count(*) from contratos k join planos p on p.id = k.plano_id \
                 where k.clinica_id = '{id}' and not 'estoque' = any (fora_do_contrato(k, p))"
            ),
        )
        .await;
        assert_eq!(painel, la == 1);
        painel
    };

    // Piorou em tudo: fica quem já estava. Em teste ninguém paga ainda, e o preço é o de quem assinar.
    // Ninguém disse o que fazer com quem já está: não se tira nada.
    muda(15_000, Some(1), &["repasses", "estoque"], None).await;
    let f = ficha(a).await;
    assert_eq!(
        (&f["valor"], &f["de_antes"]),
        (
            &json!(10_000),
            &json!({ "limites": { "pessoas": 3 }, "leva": ["Estoque"], "leva_ids": ["estoque"], "valor": true })
        )
    );
    assert_eq!(f["cabem"], 3, "a lista conta o limite que ela tem, e não o do plano");
    let f = ficha(teste).await;
    assert_eq!((&f["valor"], &f["de_antes"]["valor"]), (&Value::Null, &json!(false)), "{f}");
    assert_eq!((cabe(a).await, cabe(teste).await, leva(a).await), (Some(3), Some(3), true));
    assert_eq!(numero(&b, &format!("select receita_vale('{a}', current_date + 1)")).await, 10_000);
    // Trocou de plano e voltou: agora é o plano como ele está.
    for p in ["clinica", "essencial"] {
        roda(&b, &format!("update contratos set plano_id = '{p}' where clinica_id = '{teste}'")).await;
    }
    assert!(ficha(teste).await["de_antes"].is_null());
    assert_eq!((cabe(teste).await, leva(teste).await), (Some(1), false));

    // Desfazer devolve tudo, sem deixar resto.
    muda(10_000, Some(3), &["repasses"], Some("segue")).await;
    let f = ficha(a).await;
    assert_eq!((&f["valor"], &f["de_antes"]), (&Value::Null, &Value::Null), "{f}");

    // O que melhora vale para todos, também para quem tinha algo guardado.
    muda(10_000, Some(2), &[], Some("fica")).await;
    assert_eq!((cabe(a).await, cabe(teste).await), (Some(3), Some(3)));
    muda(10_000, Some(5), &[], Some("fica")).await;
    assert_eq!((cabe(a).await, ficha(a).await["de_antes"].is_null()), (Some(5), true));
    muda(10_000, None, &[], Some("fica")).await;
    muda(10_000, Some(4), &["estoque"], Some("fica")).await;
    assert_eq!((cabe(a).await, leva(a).await), (None, true), "sem limite também fica");
    // O Desfazer não mexe no que já tinha ficado. Mandar mudar para todas, sim.
    muda(11_000, Some(4), &["estoque"], Some("segue")).await;
    assert_eq!((cabe(a).await, leva(a).await), (None, true));
    assert_eq!(ficha(a).await["valor"], Value::Null, "desfazer não guarda o preço do engano");
    muda(12_000, Some(2), &["estoque"], Some("muda")).await;
    // O limite muda já, e o preço de quem paga, depois dos trinta dias do aviso.
    let f = ficha(a).await;
    assert_eq!(
        (cabe(a).await, &f["valor"], &f["em_dia"]["aumento"]["para"]),
        (Some(2), &json!(11_000), &json!(12_000)),
        "{f}"
    );

    // Quem assina paga o que assinou, suba ou desça, e a receita não inventa outro número.
    roda(&b, &format!("insert into assinaturas (clinica_id, fornecedor, cliente, fora, situacao, plano_id, valor) values ('{a}', 'stripe', 'cus_1', 'sub_1', 'ativa', 'essencial', 12000)")).await;
    muda(8_000, Some(1), &["estoque"], Some("muda")).await;
    muda(9_000, Some(1), &["estoque"], Some("segue")).await;
    let f = ficha(a).await;
    assert_eq!((&f["valor"], &f["de_antes"]["valor"]), (&json!(12_000), &json!(true)), "{f}");
    assert_eq!(numero(&b, &format!("select receita_vale('{a}', current_date + 1)")).await, 12_000);

    // A ficha passa a clínica para o plano de agora. O preço de quem assina não é do painel.
    let casa = format!("/plataforma/clinicas/{a}");
    let segue = async || json!({ "versao": versao(&b, a).await, "segue_o_plano": true });
    papel(&b, "atendimento").await;
    assert_eq!(pede(&b, &c, "PATCH", &casa, Some(segue().await)).await.0, S::FORBIDDEN);
    papel(&b, "financeiro").await;
    muda(9_000, Some(1), &["estoque", "repasses"], Some("fica")).await;
    let (st, v) = pede(&b, &c, "PATCH", &casa, Some(segue().await)).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(v["de_antes"], json!({ "limites": {}, "leva": [], "leva_ids": [], "valor": true }));
    roda(&b, "update assinaturas set situacao = 'cancelada'").await;
    let (_, v) = pede(&b, &c, "PATCH", &casa, Some(segue().await)).await;
    assert_eq!((&v["de_antes"], &v["valor"]), (&Value::Null, &Value::Null), "{v}");
    // Valor combinado à mão é combinado, e não resto do plano.
    let m = json!({ "versao": versao(&b, a).await, "valor": 7_000 });
    assert!(pede(&b, &c, "PATCH", &casa, Some(m)).await.1["de_antes"].is_null());
    muda(20_000, Some(1), &["estoque"], Some("muda")).await;
    assert_eq!(ficha(a).await["valor"], 7_000);

    // O limite que se muda na outra tela segue a mesma regra.
    let r = "/plataforma/planos/essencial/limites";
    let v = le(&b, &c, r).await["versao"].clone();
    let m = json!({ "versao": v, "limites": { "pessoas": 9 }, "quem_ja_esta": "fica" });
    let (_, v) = pede(&b, &c, "PUT", r, Some(m)).await;
    let m = json!({ "versao": v["versao"], "limites": { "pessoas": 1 } });
    assert_eq!(pede(&b, &c, "PUT", r, Some(m)).await.0, S::OK);
    assert_eq!(cabe(a).await, Some(9));
}

/// O que ficou guardado é para proteger, e nunca para prender nem para inventar outro preço.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_guardado_nao_prende_nem_some_calado(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let a = b.casas[0].id;
    roda(&b, "update planos set preco = 10000, usuarios_ate = 3, fora = '{}' where id = 'essencial'").await;
    let muda = async |preco: i64, ate: i32, quem: &str| {
        let v = numero(&b, "select versao::bigint from planos where id = 'essencial'").await;
        let m = json!({ "versao": v, "nome": "Essencial", "preco": preco, "usuarios_ate": ate, "fora": [], "quem_ja_esta": quem });
        let (st, v) = pede(&b, &c, "PUT", "/plataforma/planos/essencial", Some(m)).await;
        assert_eq!(st, S::OK, "{v}");
        v["desfaz"].as_bool().unwrap()
    };
    let ficha = async || {
        let l = le(&b, &c, "/plataforma/clinicas").await;
        l["itens"].as_array().unwrap().iter().find(|x| x["id"] == json!(a)).unwrap().clone()
    };

    // Guardou, e melhorar por engano apaga o guardado: Desfazer não o traria de volta, e por isso não se oferece.
    assert!(muda(10_000, 1, "fica").await, "nada se perdeu: dá para desfazer");
    assert!(muda(10_000, 2, "segue").await, "continua com 3");
    assert!(!muda(10_000, 9, "fica").await);
    assert!(ficha().await["de_antes"].is_null());
    let r = "/plataforma/planos/essencial/limites";
    let limite = async |n: i32| {
        let m = json!({ "versao": le(&b, &c, r).await["versao"], "limites": { "pessoas": n } });
        pede(&b, &c, "PUT", r, Some(m)).await.1["desfaz"].clone()
    };
    assert_eq!((limite(4).await, limite(20).await), (json!(true), json!(false)));

    // A clínica pedindo uma troca aponta para o plano. Guardar o plano não espera por ela, senão os dois se travam.
    let mut tx = b.dono.begin().await.unwrap();
    sqlx::query("select 1 from planos where id = 'essencial' for key share").execute(&mut *tx).await.unwrap();
    let guarda = tokio::time::timeout(std::time::Duration::from_secs(5), muda(10_000, 20, "fica"));
    assert!(guarda.await.is_ok(), "ficou esperando");
    tx.rollback().await.unwrap();

    // Encerrou com algo guardado, e o plano melhorou: quando volta, volta para o plano melhor. E não ganha nada de encerrada.
    muda(10_000, 3, "muda").await;
    muda(12_000, 1, "fica").await;
    roda(
        &b,
        &format!("update contratos set situacao = 'encerrada', aviso = 'Encerrou' where clinica_id = '{a}'"),
    )
    .await;
    muda(9_000, 7, "fica").await;
    muda(9_500, 6, "fica").await;
    roda(&b, &format!("update contratos set situacao = 'ativa', aviso = null where clinica_id = '{a}'"))
        .await;
    let f = ficha().await;
    assert_eq!((&f["cabem"], &f["valor"], &f["de_antes"]), (&json!(6), &Value::Null, &Value::Null), "{f}");

    // Assinou por menos do que o plano custa hoje: o que se guarda é o que ela paga, e não o preço anterior do plano.
    roda(&b, &format!("insert into assinaturas (clinica_id, fornecedor, cliente, fora, situacao, plano_id, valor, volta_para, volta_em) values ('{a}', 'stripe', 'cus_1', 'sub_1', 'ativa', 'essencial', 6000, 8000, current_date + 40)")).await;
    muda(15_000, 6, "fica").await;
    let f = ficha().await;
    assert_eq!(
        (&f["valor"], &f["de_antes"]["valor"]),
        (&json!(8_000), &json!(true)),
        "sem o desconto, que tem volta: {f}"
    );
}
