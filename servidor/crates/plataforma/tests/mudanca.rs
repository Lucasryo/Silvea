#![allow(clippy::unwrap_used)]
//! A clínica muda de plano e compra pessoas a mais, contra um fornecedor de mentira que fala como o de verdade.

mod comum;

use apoio::Banca;
use axum::http::StatusCode as S;
use comum::{banca, codigo, contrata, entra, stripe::Stripe};
use nucleo::Cargo::{Gerencia, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;

/// A Lumiar assina o Essencial por 1.000. Clínica custa 3.000 e Rede 6.000, e a pessoa a mais custa 500, 400 e 300. Cabem
/// 6, 8 e 10 pessoas, e a casa tem 5.
async fn cena(dono: PgPool) -> (Banca, Stripe, String) {
    cena_ha(dono, 0).await
}
/// A mesma cena, com a assinatura paga há tantos dias. A fatura já chega assim: o período de uma fatura paga não muda.
async fn cena_ha(dono: PgPool, dias: i64) -> (Banca, Stripe, String) {
    let b = banca(dono).await;
    contrata(&b).await;
    roda(
        &b,
        "update planos set usuarios_ate = case id when 'essencial' then 6 when 'clinica' then 8 else 10 end, \
           preco = case id when 'essencial' then 1000 when 'clinica' then 3000 else 6000 end, \
           pessoa_a_mais = case id when 'essencial' then 500 when 'clinica' then 400 else 300 end",
    )
    .await;
    let s = Stripe::liga().await;
    s.guarda(&b).await;
    let a = assina(&b, &s, "essencial", dias).await;
    (b, s, a)
}
async fn roda(b: &Banca, sql: &'static str) -> u64 {
    sqlx::query(sql).execute(&b.dono).await.unwrap().rows_affected()
}
async fn um<T>(b: &Banca, sql: &'static str) -> T
where
    T: Send + Unpin + sqlx::Type<sqlx::Postgres> + for<'r> sqlx::Decode<'r, sqlx::Postgres>,
{
    sqlx::query_scalar(sql).bind(b.casas[0].id).fetch_one(&b.dono).await.unwrap()
}
async fn le(b: &Banca) -> Value {
    let (st, v) = b.pede(0, Gerencia, "GET", "/assinatura", None).await;
    assert_eq!(st, S::OK, "{v}");
    v
}
async fn confere(b: &Banca) {
    roda(b, "update assinaturas set proxima_em = now()").await;
    plataforma::cobra_ja(&b.app).await.unwrap();
}
async fn assina(b: &Banca, s: &Stripe, plano: &str, dias: i64) -> String {
    let termos = le(b).await["termos"]["versao"].clone();
    let c = json!({ "plano": plano, "termos": termos });
    let (st, v) = b.pede(0, Gerencia, "POST", "/assinatura/pagar", Some(c)).await;
    assert_eq!(st, S::OK, "{v}");
    let a = s.paga(v["ir"].as_str().unwrap().rsplit('/').next().unwrap());
    s.faz_tempo(&a, dias);
    confere(b).await;
    a
}
async fn conta(b: &Banca, plano: &str, a_mais: i32) -> (S, Value) {
    let c = json!({ "plano": plano, "a_mais": a_mais });
    b.pede(0, Gerencia, "POST", "/assinatura/mudar/conta", Some(c)).await
}
/// Lê a conta e confirma o que leu.
async fn muda(b: &Banca, plano: &str, a_mais: i32) -> (S, Value) {
    let (st, v) = conta(b, plano, a_mais).await;
    assert_eq!(st, S::OK, "{v}");
    b.pede(0, Gerencia, "POST", "/assinatura/mudar", Some(confirma(b, plano, a_mais, &v).await)).await
}
async fn confirma(b: &Banca, plano: &str, a_mais: i32, v: &Value) -> Value {
    json!({ "plano": plano, "a_mais": a_mais, "em": v["em"], "agora": v["agora"], "por_mes": v["por_mes"],
        "termos": le(b).await["termos"]["versao"] })
}
/// Plano, pessoas a mais, quanto elas somam e o teto de pessoas.
async fn contrato(b: &Banca) -> (String, i32, i64, Option<i32>) {
    sqlx::query_as("select plano_id, a_mais, a_mais_valor, teto_do_limite(clinica_id, 'pessoas') from contratos where clinica_id = $1")
        .bind(b.casas[0].id)
        .fetch_one(&b.dono)
        .await
        .unwrap()
}
fn fica(plano: &str, a_mais: i32, valor: i64, teto: i32) -> (String, i32, i64, Option<i32>) {
    (plano.into(), a_mais, valor, Some(teto))
}
fn preco_la(s: &Stripe, a: &str) -> i64 {
    s.assinatura(a)["items"]["data"][0]["price"]["unit_amount"].as_i64().unwrap()
}
async fn receita(b: &Banca) -> i64 {
    um(b, "select para from plataforma_receita where clinica_id = $1 order by n desc limit 1").await
}
async fn entra_gente(b: &Banca, n: i32) -> (S, Value) {
    let c = json!({ "id": nucleo::novo_id(), "nome": format!("Pessoa {n}"), "email": format!("pessoa{n}@lumiar.exemplo"),
        "cargo": "Recepcao", "senha": "uma frase comprida de teste" });
    b.pede(0, Gerencia, "POST", "/equipe", Some(c)).await
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn subir_cobra_so_a_diferenca_e_vale_na_hora(dono: PgPool) {
    // Quinze dias dentro do mês.
    let (b, s, a) = cena_ha(dono, 15).await;
    let v = le(&b).await;
    assert_eq!((&v["muda"], &v["mudando"], &v["troca"]), (&json!(true), &json!(false), &Value::Null));
    assert_eq!(v["a_mais"], json!({ "tem": 0, "ate": 6 }));
    assert_eq!((&v["planos"][1]["so_plano"], &v["planos"][1]["pessoa"]), (&json!(3000), &json!(400)));

    let (st, v) = conta(&b, "clinica", 2).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!((&v["por_mes"], &v["cheio"], &v["ate"]), (&json!(3800), &json!(3800), &json!(10)));
    assert_eq!(v["quando"], Value::Null);
    let agora = v["agora"].as_i64().unwrap();
    assert!((1200..1600).contains(&agora), "metade de 2.800, conforme o tamanho do mês: {agora}");
    assert_eq!(contrato(&b).await, fica("essencial", 0, 0, 6), "ver a conta não muda nada");

    let c = confirma(&b, "clinica", 2, &v).await;
    let (st, v) = b.pede(0, Gerencia, "POST", "/assinatura/mudar", Some(c)).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(contrato(&b).await, fica("clinica", 2, 800, 10));
    assert_eq!(
        (&v["assinatura"]["plano"]["id"], &v["assinatura"]["valor"]),
        (&json!("clinica"), &json!(3800))
    );
    assert_eq!((&v["muda"], &v["a_mais"]), (&json!(true), &json!({ "tem": 2, "ate": 8 })));
    assert_eq!((&v["faturas"][0]["valor"], &v["faturas"][0]["situacao"]), (&json!(agora), &json!("paga")));
    let produto = s.assinatura(&a)["items"]["data"][0]["price"]["product"].as_str().unwrap().to_owned();
    assert_eq!(s.assinatura(&produto)["name"], "Silvea, plano Clínica, com 2 pessoas a mais");
    assert_eq!((preco_la(&s, &a), receita(&b).await), (3800, 3800));

    // O acerto entra no mês da mensalidade que ele acerta, uma vez só. Do dia 1 ao 15, é o mês que passou.
    let brasilia = time::UtcOffset::from_hms(-3, 0, 0).unwrap();
    let comecou = (s.agora() - time::Duration::days(15)).to_offset(brasilia).date().replace_day(1).unwrap();
    for _ in 0..2 {
        confere(&b).await;
        let entrou: Value = um(
            &b,
            "select jsonb_agg(jsonb_build_array(mes, valor)) from plataforma_faturas where clinica_id = $1 and situacao = 'paga'",
        )
        .await;
        assert_eq!(entrou, json!([[comecou.to_string(), 1000 + agora]]));
    }
    let historico: i64 =
        um(&b, "select count(*) from plataforma_historico where clinica_id = $1 and acao = 'trocou_plano'")
            .await;
    assert_eq!(historico, 1);
    // Os 7 dias são de cada compra: passaram os da primeira mensalidade, e os da diferença ainda valem.
    let (painel, ..) = comum::liga(&b).await;
    roda(&b, "update assinatura_faturas set paga_em = paga_em - 10 where not acerto").await;
    let l = b.pede_cru("painel", Some(&painel), "GET", "/plataforma/assinaturas", None).await.2;
    let prazo: Vec<(i64, bool)> = l["itens"][0]["devolver"]["pagas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["valor"].as_i64().unwrap(), p["no_prazo"] == true))
        .collect();
    assert_eq!(prazo, [(agora, true), (1000, false)]);
    roda(&b, "update assinatura_faturas set acerto = false").await;
    let l = b.pede_cru("painel", Some(&painel), "GET", "/plataforma/assinaturas", None).await.2;
    assert_eq!(
        l["itens"][0]["devolver"]["pagas"][0]["no_prazo"], false,
        "a renovação do mês não abre outro prazo"
    );
    confere(&b).await;
    // O mês seguinte sai no valor novo, e não acusa diferença no painel.
    s.avanca_mes(&a);
    confere(&b).await;
    assert_eq!(le(&b).await["faturas"][0]["valor"], 3800);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_vaga_abre_quando_o_pagamento_passa(dono: PgPool) {
    let (b, s, a) = cena(dono).await;
    assert_eq!(entra_gente(&b, 1).await.0, S::CREATED);
    let (st, v) = entra_gente(&b, 2).await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "limite_do_plano"), "{v}");
    assert!(v.to_string().contains("Meu plano"), "{v}");

    // O cartão não passa: nada muda, aqui nem lá.
    s.falha_a_proxima(&a);
    let (st, v) = muda(&b, "essencial", 1).await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "cartao_recusou"), "{v}");
    confere(&b).await;
    assert_eq!((contrato(&b).await, preco_la(&s, &a)), (fica("essencial", 0, 0, 6), 1000));
    let v = le(&b).await;
    assert_eq!((&v["assinatura"]["situacao"], &v["muda"]), (&json!("ativa"), &json!(true)));
    assert_eq!(entra_gente(&b, 2).await.0, S::CONFLICT);

    let (st, v) = muda(&b, "essencial", 1).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(contrato(&b).await, fica("essencial", 1, 500, 7));
    assert_eq!(entra_gente(&b, 2).await.0, S::CREATED);
    assert_eq!(entra_gente(&b, 3).await.0, S::CONFLICT);

    // O preço subiu no painel: quem já tem segue no preço de antes, e só a nova entra no de hoje.
    roda(&b, "update planos set pessoa_a_mais = 900 where id = 'essencial'").await;
    // E o preço novo do plano não entra de carona.
    roda(&b, "update planos set preco = 1200 where id = 'essencial'").await;
    let (_, v) = conta(&b, "essencial", 2).await;
    assert_eq!(v["por_mes"], 1000 + 500 + 900);
    assert_eq!(le(&b).await["planos"][0]["so_plano"], 1000);
    // Parou de vender: quem tem continua, e ninguém compra outra.
    roda(&b, "update planos set pessoa_a_mais = null where id = 'essencial'").await;
    assert_eq!(codigo(&conta(&b, "essencial", 2).await.1), "sem_pessoa_a_mais");
    assert_eq!(codigo(&conta(&b, "essencial", 0).await.1), "plano_nao_cabe", "são sete pessoas");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn descer_vale_no_mes_que_vem_e_da_para_desistir(dono: PgPool) {
    let (b, s, a) = cena(dono).await;
    assert_eq!(muda(&b, "rede", 0).await.0, S::OK);
    let faturas = s.faturas(&a).len();

    let (st, v) = muda(&b, "clinica", 0).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(
        (&v["troca"]["plano"]["id"], &v["troca"]["valor"], &v["troca"]["ate"]),
        (&json!("clinica"), &json!(3000), &json!(8))
    );
    assert_eq!(v["troca"]["em"], v["assinatura"]["cobra_em"]);
    assert_eq!((&v["muda"], &v["assinatura"]["valor"]), (&json!(false), &json!(6000)));
    assert_eq!((s.faturas(&a).len(), preco_la(&s, &a)), (faturas, 3000), "nada sai agora");
    // Até o dia, o plano é o de antes. Só não entra mais gente do que cabe no próximo.
    assert_eq!(contrato(&b).await, fica("rede", 0, 0, 8));
    assert_eq!(receita(&b).await, 6000);
    assert_eq!(codigo(&conta(&b, "essencial", 0).await.1), "ja_marcada");
    confere(&b).await;
    assert_eq!(contrato(&b).await.0, "rede");

    let (st, v) = b.pede(0, Gerencia, "DELETE", "/assinatura/mudar", None).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(
        (&v["troca"], &v["muda"], &v["assinatura"]["valor"]),
        (&Value::Null, &json!(true), &json!(6000))
    );
    assert_eq!((preco_la(&s, &a), contrato(&b).await), (6000, fica("rede", 0, 0, 10)));
    assert_eq!(codigo(&b.pede(0, Gerencia, "DELETE", "/assinatura/mudar", None).await.1), "nada_marcado");

    // De novo, e agora o mês vira.
    assert_eq!(muda(&b, "essencial", 0).await.0, S::OK);
    s.avanca_mes(&a);
    confere(&b).await;
    assert_eq!(contrato(&b).await, fica("essencial", 0, 0, 6));
    let v = le(&b).await;
    assert_eq!((&v["troca"], &v["assinatura"]["plano"]["id"]), (&Value::Null, &json!("essencial")));
    assert_eq!((&v["faturas"][0]["valor"], receita(&b).await), (&json!(1000), 1000));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_resposta_perdida_se_acerta_sozinha(dono: PgPool) {
    let (b, s, a) = cena(dono).await;
    s.engole_a_proxima();
    let (st, v) = muda(&b, "clinica", 0).await;
    assert_eq!((st, codigo(&v)), (S::SERVICE_UNAVAILABLE, "cobranca_fora"), "{v}");
    let v = le(&b).await;
    assert_eq!((&v["mudando"], &v["muda"]), (&json!(true), &json!(false)));
    assert_eq!(codigo(&conta(&b, "rede", 0).await.1), "conferindo", "não compra duas vezes");
    let pagas = s.faturas(&a).len();
    confere(&b).await;
    assert_eq!(contrato(&b).await, fica("clinica", 0, 0, 8));
    assert_eq!((s.faturas(&a).len(), &le(&b).await["mudando"]), (pagas, &json!(false)));

    // E a que nunca chegou lá: espera um pouco, e depois deixa de existir.
    s.tropeca(1);
    let (_, v) = conta(&b, "rede", 0).await;
    assert_eq!(codigo(&v), "cobranca_fora", "a prévia também é um pedido");
    let pedido = {
        let (_, v) = conta(&b, "rede", 0).await;
        confirma(&b, "rede", 0, &v).await
    };
    s.fora_do_ar(true);
    assert_eq!(
        b.pede(0, Gerencia, "POST", "/assinatura/mudar", Some(pedido)).await.0,
        S::SERVICE_UNAVAILABLE
    );
    s.fora_do_ar(false);
    let m = "insert into assinatura_mudancas (id, clinica_id, usuario_id, de_plano, de_a_mais, de_valor, plano_id, a_mais, a_mais_valor, \
        cheio, valor, agora, termos, termos_resumo) select gen_random_uuid(), clinica_id, usuario_id, 'clinica', 0, 3000, 'rede', 0, 0, \
        6000, 6000, 3000, termos, termos_resumo from assinatura_mudancas limit 1";
    roda(&b, m).await;
    confere(&b).await;
    assert_eq!(le(&b).await["mudando"], true);
    roda(
        &b,
        "update assinatura_mudancas set criada_em = now() - interval '11 minutes' where situacao = 'aberta'",
    )
    .await;
    confere(&b).await;
    let v = le(&b).await;
    assert_eq!(
        (&v["mudando"], &v["muda"], contrato(&b).await.0),
        (&json!(false), &json!(true), "clinica".into())
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_vale_a_conta_que_a_pessoa_leu(dono: PgPool) {
    let (b, s, _a) = cena(dono).await;
    let (_, v) = conta(&b, "clinica", 0).await;
    let c = confirma(&b, "clinica", 0, &v).await;
    let com = |k: &str, x: Value| {
        let mut c = c.clone();
        c[k] = x;
        c
    };
    let n = s.chegou().iter().filter(|c| c.metodo == "POST" && c.caminho.contains("/subscriptions/")).count();
    for (c, erro) in [
        (com("agora", json!(1)), "conta_mudou"),
        (com("por_mes", json!(1)), "conta_mudou"),
        (com("em", json!(v["em"].as_i64().unwrap() - 3600)), "conta_mudou"),
        (com("em", json!(v["em"].as_i64().unwrap() + 3600)), "conta_mudou"),
        (com("termos", json!("2020-01-01")), "termos_mudaram"),
        (com("plano", json!("nenhum")), "plano_desconhecido"),
        (com("plano", json!("essencial")), "nada_mudou"),
        (com("a_mais", json!(-1)), "sem_pessoa_a_mais"),
        (com("a_mais", json!(501)), "sem_pessoa_a_mais"),
    ] {
        let (_, v) = b.pede(0, Gerencia, "POST", "/assinatura/mudar", Some(c)).await;
        assert_eq!(codigo(&v), erro, "{v}");
    }
    // O preço mudou no painel depois da conta.
    roda(&b, "update planos set preco = 3500 where id = 'clinica'").await;
    assert_eq!(
        codigo(&b.pede(0, Gerencia, "POST", "/assinatura/mudar", Some(c.clone())).await.1),
        "conta_mudou"
    );
    let depois =
        s.chegou().iter().filter(|c| c.metodo == "POST" && c.caminho.contains("/subscriptions/")).count();
    assert_eq!(n, depois, "nada foi pedido lá");
    assert_eq!(b.pede(0, Recepcao, "POST", "/assinatura/mudar", Some(c.clone())).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(0, Recepcao, "DELETE", "/assinatura/mudar", None).await.0, S::FORBIDDEN);
    // A outra clínica não assina, e não vê nada desta.
    let c = json!({ "plano": "clinica", "a_mais": 0 });
    let (_, v) = b.pede(1, Gerencia, "POST", "/assinatura/mudar/conta", Some(c)).await;
    assert_eq!(codigo(&v), "sem_assinatura");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_desconto_vai_junto_e_acaba_no_dia_dele(dono: PgPool) {
    let (b, s, a) = cena(dono).await;
    // Quem deu o desconto foi uma pessoa, no painel: 200 por mês, por uns dois meses.
    roda(&b, "update contratos set desconto = 200, desconto_ate = current_date + 70, desconto_motivo = 'Combinado'").await;
    roda(&b, "update assinaturas set volta_para = 1000, volta_em = current_date + 70, valor = 800 where fora is not null").await;
    {
        let mut item = s.assinatura(&a)["items"].clone();
        item["data"][0]["price"]["unit_amount"] = json!(800);
        s.escreve(&a, "items", item);
    }
    let (st, v) = muda(&b, "clinica", 1).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!((preco_la(&s, &a), &v["assinatura"]["volta"]["valor"]), (3200, &json!(3400)));
    assert_eq!(receita(&b).await, 3200);
    let desconto: i64 = um(&b, "select desconto from contratos where clinica_id = $1").await;
    assert_eq!(desconto, 200);
    // Marca a descida, desiste, e a volta ao cheio é a de antes.
    assert_eq!(muda(&b, "essencial", 0).await.0, S::OK);
    assert_eq!(um::<i64>(&b, "select volta_para from assinaturas where clinica_id = $1").await, 1000);
    assert_eq!(b.pede(0, Gerencia, "DELETE", "/assinatura/mudar", None).await.0, S::OK);
    assert_eq!(um::<i64>(&b, "select volta_para from assinaturas where clinica_id = $1").await, 3400);
    for _ in 0..3 {
        s.avanca_mes(&a);
        confere(&b).await;
    }
    assert_eq!(preco_la(&s, &a), 3400, "o desconto acabou");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_nao_esta_em_dia_acerta_antes(dono: PgPool) {
    let (b, s, a) = cena(dono).await;
    s.cancela_no_fim(&a);
    confere(&b).await;
    assert_eq!(le(&b).await["muda"], false);
    assert_eq!(codigo(&conta(&b, "clinica", 0).await.1), "vai_acabar");
    s.escreve(&a, "cancel_at_period_end", json!(false));
    s.escreve(&a, "cancel_at", Value::Null);
    s.falha_a_proxima(&a);
    s.avanca_mes(&a);
    confere(&b).await;
    assert_eq!(le(&b).await["muda"], false);
    assert_eq!(codigo(&conta(&b, "clinica", 0).await.1), "atrasada");
    s.paga_o_atraso(&a);
    confere(&b).await;
    roda(&b, "update contratos set situacao = 'suspensa', aviso = 'Parada por outro motivo'").await;
    assert_eq!(codigo(&conta(&b, "clinica", 0).await.1), "clinica_suspensa");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_foi_combinado_a_parte_vale_na_troca(dono: PgPool) {
    let (b, _s, _a) = cena(dono).await;
    // Vinte e cinco pessoas, combinadas com esta clínica.
    sqlx::query("insert into limites_clinica (clinica_id, limites) values ($1, $2)")
        .bind(b.casas[0].id)
        .bind(json!({ "pessoas": { "teto": 25, "ate": null, "motivo": "Combinado na venda" } }))
        .execute(&b.dono)
        .await
        .unwrap();
    let (st, v) = conta(&b, "essencial", 1).await;
    assert_eq!((st, &v["ate"]), (S::OK, &json!(26)), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_toques_juntos_sao_uma_compra(dono: PgPool) {
    let (b, s, a) = cena(dono).await;
    let (_, v) = conta(&b, "clinica", 0).await;
    let c = confirma(&b, "clinica", 0, &v).await;
    let pede = || b.pede(0, Gerencia, "POST", "/assinatura/mudar", Some(c.clone()));
    let (x, y, z) = tokio::join!(pede(), pede(), pede());
    let deram = [&x, &y, &z].iter().filter(|r| r.0 == S::OK).count();
    assert_eq!(deram, 1, "{x:?} {y:?} {z:?}");
    assert_eq!(s.faturas(&a).len(), 2, "a mensalidade e um acerto só");
    assert_eq!(contrato(&b).await, fica("clinica", 0, 0, 8));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nos_dias_gratis_muda_na_hora_sem_cobrar(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    roda(&b, "update planos set usuarios_ate = 9, pessoa_a_mais = 500, preco = case id when 'essencial' then 1000 else 3000 end").await;
    roda(&b, "update contratos set situacao = 'implantacao', passo = 1, nasceu_em_teste = true, teste_ate = current_date + 10").await;
    let s = Stripe::liga().await;
    s.guarda(&b).await;
    let a = assina(&b, &s, "clinica", 0).await;
    let faturas = s.faturas(&a).len();
    let (st, v) = conta(&b, "essencial", 1).await;
    assert_eq!(
        (st, &v["agora"], &v["quando"], &v["por_mes"]),
        (S::OK, &json!(0), &Value::Null, &json!(1500)),
        "{v}"
    );
    let (st, v) = muda(&b, "essencial", 1).await;
    assert_eq!((st, &v["assinatura"]["situacao"]), (S::OK, &json!("marcada")), "{v}");
    assert_eq!((contrato(&b).await, preco_la(&s, &a)), (fica("essencial", 1, 500, 10), 1500));
    assert_eq!(s.faturas(&a).len(), faturas);
    s.avanca_mes(&a);
    confere(&b).await;
    assert_eq!(le(&b).await["faturas"][0]["valor"], 1500);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_painel_ve_a_troca_e_espera_por_ela(dono: PgPool) {
    let (b, _s, _a) = cena(dono).await;
    let c = entra(&b).await;
    let pede = async |m: &str, r: &str, v: Option<Value>| {
        let (st, _, r) = b.pede_cru("painel", Some(&c), m, r, v).await;
        (st, r)
    };
    let rota = format!("/plataforma/clinicas/{}", b.casas[0].id);
    let item = async || pede("GET", "/plataforma/assinaturas", None).await.1["itens"][0].clone();
    let da_lista = async || {
        let l = pede("GET", "/plataforma/clinicas", None).await.1;
        l["itens"].as_array().unwrap().iter().find(|x| x["slug"] == "lumiar").unwrap().clone()
    };
    assert_eq!(muda(&b, "clinica", 1).await.0, S::OK);
    let i = item().await;
    assert_eq!(
        (&i["a_mais"], &i["valor"], &i["valor_contrato"]),
        (&json!(1), &json!(3400), &json!(3400)),
        "{i}"
    );
    let k = da_lista().await;
    assert_eq!((&k["a_mais"], &k["a_mais_valor"], &k["valor"]), (&json!(1), &json!(400), &Value::Null));

    // Marcada, a diferença do valor não é engano, e o painel espera.
    assert_eq!(muda(&b, "essencial", 0).await.0, S::OK);
    let i = item().await;
    assert_eq!(
        (&i["valor"], &i["valor_contrato"], &i["troca"]["valor"]),
        (&json!(1000), &json!(1000), &json!(1000)),
        "{i}"
    );
    assert_eq!((&i["troca"]["plano"], &i["plano"]), (&json!("Essencial"), &json!("Clínica")));
    let versao = da_lista().await["versao"].clone();
    let (st, r) = pede("PATCH", &rota, Some(json!({ "versao": versao, "plano": "rede" }))).await;
    assert_eq!((st, codigo(&r)), (S::CONFLICT, "troca_marcada"), "{r}");
    // O que não mexe em plano nem em valor continua igual, mesmo que a tela mande o plano de antes junto.
    let (st, r) =
        pede("PATCH", &rota, Some(json!({ "versao": versao, "plano": "clinica", "telefone": "1130000000" })))
            .await;
    assert_eq!(st, S::OK, "{r}");

    // O preço da pessoa a mais se define no plano. Sem limite de pessoas, não há o que vender.
    let l = pede("GET", "/plataforma/planos", None).await.1;
    let p = l["itens"].as_array().unwrap().iter().find(|p| p["id"] == "clinica").unwrap().clone();
    assert_eq!(p["pessoa_a_mais"], 400);
    let com = |ate: Value, mais: Value, versao: &Value| {
        Some(
            json!({ "versao": versao, "nome": p["nome"], "preco": p["preco"], "usuarios_ate": ate, "pessoa_a_mais": mais, "fora": p["fora"] }),
        )
    };
    let (st, r) = pede("PUT", "/plataforma/planos/clinica", com(json!(8), json!(450), &p["versao"])).await;
    assert_eq!((st, &r["pessoa_a_mais"]), (S::OK, &json!(450)), "{r}");
    let (_, e) = pede("PUT", "/plataforma/planos/clinica", com(json!(8), json!(0), &r["versao"])).await;
    assert_eq!(codigo(&e), "plano_invalido");
    let (_, r) = pede("PUT", "/plataforma/planos/clinica", com(Value::Null, json!(450), &r["versao"])).await;
    assert_eq!(r["pessoa_a_mais"], Value::Null);
}

/// Põe na assinatura e no contrato um desconto por alguns meses, como se a clínica já pagasse com ele.
async fn com_desconto(b: &Banca, s: &Stripe, a: &str, cheio: i64, valor: i64) {
    sqlx::query("update contratos set desconto = $2, desconto_ate = current_date + 70, desconto_motivo = 'Combinado' where clinica_id = $1")
        .bind(b.casas[0].id)
        .bind(cheio - valor)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("update assinaturas set volta_para = $2, volta_em = current_date + 70, valor = $3 where clinica_id = $1")
        .bind(b.casas[0].id)
        .bind(cheio)
        .bind(valor)
        .execute(&b.dono)
        .await
        .unwrap();
    let mut item = s.assinatura(a)["items"].clone();
    item["data"][0]["price"]["unit_amount"] = json!(valor);
    s.escreve(a, "items", item);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desistir_volta_ao_preco_que_vale_hoje(dono: PgPool) {
    let (b, s, a) = cena(dono).await;
    let c = entra(&b).await;
    let pelo_painel = async || {
        let versao: i32 = um(&b, "select versao from assinaturas where clinica_id = $1").await;
        let rota = format!("/plataforma/clinicas/{}/assinatura", b.casas[0].id);
        let (st, _, r) = b
            .pede_cru("painel", Some(&c), "POST", &rota, Some(json!({ "versao": versao, "faz": "valor" })))
            .await;
        assert_eq!(st, S::OK, "{r}");
    };
    let desiste =
        async || assert_eq!(b.pede(0, Gerencia, "DELETE", "/assinatura/mudar", None).await.0, S::OK);
    let volta =
        async || -> Option<i64> { um(&b, "select volta_para from assinaturas where clinica_id = $1").await };
    assert_eq!(muda(&b, "rede", 0).await.0, S::OK);

    // O painel dá um desconto enquanto a descida espera.
    assert_eq!(muda(&b, "clinica", 0).await.0, S::OK);
    roda(&b, "update contratos set desconto = 500, desconto_ate = current_date + 70, desconto_motivo = 'Combinado' where a_mais = 0 and plano_id = 'rede'").await;
    pelo_painel().await;
    assert_eq!((preco_la(&s, &a), volta().await), (2500, Some(3000)));
    desiste().await;
    assert_eq!((preco_la(&s, &a), volta().await), (5500, Some(6000)));

    // E tira, com outra esperando. Tirar antes da hora é preço que sobe: no cartão, só depois dos trinta dias do aviso.
    assert_eq!(muda(&b, "clinica", 0).await.0, S::OK);
    roda(&b, "update contratos set desconto = null, desconto_ate = null, desconto_motivo = null where desconto is not null").await;
    pelo_painel().await;
    desiste().await;
    assert_eq!((preco_la(&s, &a), volta().await), (5500, Some(6000)));
}

/// A volta de sempre mexe na assinatura enquanto o fornecedor responde ao painel: o preço já mudou lá, e fica escrito aqui.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_o_painel_mudou_la_fica_escrito_aqui(dono: PgPool) {
    let (b, s, a) = cena(dono).await;
    let c = entra(&b).await;
    roda(&b, "update contratos set valor = 900 where plano_id = 'essencial'").await;
    let versao: i32 = um(&b, "select versao from assinaturas where clinica_id = $1").await;
    let rota = format!("/plataforma/clinicas/{}/assinatura", b.casas[0].id);
    let pede =
        b.pede_cru("painel", Some(&c), "POST", &rota, Some(json!({ "versao": versao, "faz": "valor" })));
    let no_meio = async {
        for _ in 0..500 {
            if preco_la(&s, &a) == 900 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        }
        roda(&b, "update assinaturas set versao = versao + 1 where fora is not null").await;
    };
    let ((st, _, r), ()) = tokio::join!(pede, no_meio);
    assert_eq!((st, &r["valor"], preco_la(&s, &a)), (S::OK, &json!(900), 900), "{r}");
    let anotou =
        "select count(*) from plataforma_historico where clinica_id = $1 and acao = 'mexeu_assinatura'";
    assert_eq!(um::<i64>(&b, anotou).await, 1);
}

/// O painel troca o plano e acerta o cartão: Meu plano e Assinaturas dizem o plano novo, e não o de quando ela assinou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn acertar_o_valor_leva_o_plano_que_o_painel_trocou(dono: PgPool) {
    let (b, s, a) = cena(dono).await;
    let c = entra(&b).await;
    let nome = |v: &Value| v["assinatura"]["plano"].clone();
    let antes = b.pede(0, Gerencia, "GET", "/assinatura", None).await.1;
    // O plano novo sai por menos: o que sobe espera os trinta dias do aviso.
    roda(&b, "update planos set preco = 800 where id = 'rede'").await;
    roda(&b, "update contratos set plano_id = 'rede' where plano_id = 'essencial'").await;
    let versao: i32 = um(&b, "select versao from assinaturas where clinica_id = $1").await;
    let rota = format!("/plataforma/clinicas/{}/assinatura", b.casas[0].id);
    let (st, _, r) = b
        .pede_cru("painel", Some(&c), "POST", &rota, Some(json!({ "versao": versao, "faz": "valor" })))
        .await;
    assert_eq!((st, preco_la(&s, &a)), (S::OK, 800), "{r}");
    let rede: String = um(&b, "select p.nome from planos p where p.id = 'rede' and $1 is not null").await;
    assert_eq!(r["plano"], json!(rede), "{r}");
    let depois = b.pede(0, Gerencia, "GET", "/assinatura", None).await.1;
    assert_ne!(nome(&antes), nome(&depois));
    // O plano novo encarece para todas: ela segue no que o cartão cobra, e o painel não oferece cobrar mais.
    let mut tx = b.dono.begin().await.unwrap();
    sqlx::query("select set_config('app.quem_ja_esta', 'muda', true)").execute(&mut *tx).await.unwrap();
    sqlx::query("update planos set preco = 9000 where id = 'rede'").execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let l = b.pede_cru("painel", Some(&c), "GET", "/plataforma/assinaturas", None).await.2;
    assert_eq!(
        (&l["itens"][0]["valor"], &l["itens"][0]["valor_contrato"]),
        (&json!(800), &json!(800)),
        "{l}"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn trocar_o_cartao_nao_desfaz_a_troca(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    roda(&b, "update planos set usuarios_ate = 9, preco = case id when 'essencial' then 1000 else 6000 end")
        .await;
    roda(&b, "update contratos set situacao = 'implantacao', passo = 1, nasceu_em_teste = true, teste_ate = current_date + 10").await;
    let s = Stripe::liga().await;
    s.guarda(&b).await;
    let a = assina(&b, &s, "essencial", 0).await;
    roda(&b, "update assinatura_tentativas set cheio = 1000, valor = 500, desconto_ate = current_date + 70 where situacao = 'paga'").await;
    com_desconto(&b, &s, &a, 1000, 500).await;
    assert_eq!(muda(&b, "rede", 0).await.0, S::OK);
    let volta = "select volta_para from assinaturas where clinica_id = $1";
    assert_eq!((preco_la(&s, &a), um::<i64>(&b, volta).await), (5500, 6000));

    let cliente = s.assinatura(&a)["customer"].as_str().unwrap().to_owned();
    let (meio, padrao) = (
        s.assinatura(&a)["default_payment_method"].clone(),
        s.assinatura(&cliente)["invoice_settings"].clone(),
    );
    s.escreve(&a, "default_payment_method", Value::Null);
    s.escreve(&cliente, "invoice_settings", json!({ "default_payment_method": null }));
    confere(&b).await;
    let situacao = "select situacao from assinaturas where clinica_id = $1";
    assert_eq!(um::<String>(&b, situacao).await, "espera");
    s.escreve(&a, "default_payment_method", meio);
    s.escreve(&cliente, "invoice_settings", padrao);
    confere(&b).await;
    assert_eq!(um::<String>(&b, situacao).await, "marcada");
    assert_eq!((um::<i64>(&b, volta).await, contrato(&b).await.0), (6000, "rede".into()));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn com_limite_combinado_a_conta_e_a_mesma(dono: PgPool) {
    let (b, _s, _a) = cena(dono).await;
    let combina = async |teto: Value| {
        sqlx::query("insert into limites_clinica (clinica_id, limites) values ($1, $2) on conflict (clinica_id) do update set limites = excluded.limites")
            .bind(b.casas[0].id)
            .bind(json!({ "pessoas": { "teto": teto, "ate": null, "motivo": "Combinado na venda" } }))
            .execute(&b.dono)
            .await
            .unwrap();
    };
    combina(json!(6)).await;
    assert_eq!(muda(&b, "clinica", 5).await.0, S::OK);
    assert_eq!(contrato(&b).await, fica("clinica", 5, 2000, 11));
    let v = le(&b).await;
    assert_eq!((&v["a_mais"], &v["planos"][1]["ate"]), (&json!({ "tem": 5, "ate": 6 }), &json!(11)));
    // Marcou menos gente: até o dia, ninguém entra além do que vai caber.
    let (st, v) = muda(&b, "clinica", 0).await;
    assert_eq!((st, &v["troca"]["ate"]), (S::OK, &json!(6)), "{v}");
    assert_eq!(contrato(&b).await, fica("clinica", 5, 2000, 6));

    // Sem limite nenhum, não há pessoa a mais para vender. Tirar as que tem continua podendo.
    assert_eq!(b.pede(0, Gerencia, "DELETE", "/assinatura/mudar", None).await.0, S::OK);
    combina(Value::Null).await;
    assert_eq!(codigo(&conta(&b, "clinica", 6).await.1), "sem_pessoa_a_mais");
    let v = le(&b).await;
    assert_eq!((&v["planos"][1]["pessoa"], &v["planos"][0]["ate"]), (&Value::Null, &Value::Null));
    assert_eq!(conta(&b, "clinica", 0).await.0, S::OK);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn na_virada_do_mes_espera(dono: PgPool) {
    let (b, s, a) = cena(dono).await;
    let outro_dia = s.assinatura(&a)["items"].clone();
    // Falta um minuto para a fatura nova.
    let mut item = outro_dia.clone();
    item["data"][0]["current_period_end"] =
        json!((time::OffsetDateTime::now_utc() + time::Duration::MINUTE).unix_timestamp());
    s.escreve(&a, "items", item);
    assert_eq!(codigo(&conta(&b, "clinica", 0).await.1), "conferindo");
    s.escreve(&a, "items", outro_dia);
    assert_eq!(conta(&b, "clinica", 0).await.0, S::OK);
    // O desconto acabou, e o preço ainda não voltou ao cheio.
    roda(&b, "update assinaturas set volta_para = 1200, volta_em = cobra_em - 1 where fora is not null")
        .await;
    assert_eq!(codigo(&conta(&b, "clinica", 0).await.1), "conferindo");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_entra_durante_a_troca_le_o_teto_que_ficou(dono: PgPool) {
    let (b, _s, _a) = cena(dono).await;
    roda(&b, "update contratos set plano_id = 'rede' where a_mais = 0").await;
    let pessoas: i64 = um(&b, "select count(*) from usuarios where clinica_id = $1 and ativo").await;
    let mut tx = b.dono.begin().await.unwrap();
    sqlx::query("select pg_advisory_xact_lock(hashtextextended('limite/pessoas/' || $1::uuid, 0))")
        .bind(b.casas[0].id)
        .execute(&mut *tx)
        .await
        .unwrap();
    let aperta = async {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        sqlx::query("update planos set usuarios_ate = $1 where id = 'rede'")
            .bind(i32::try_from(pessoas).unwrap())
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    };
    let ((st, v), ()) = tokio::join!(entra_gente(&b, 90), aperta);
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "limite_do_plano"), "{v}");
}

/// Entre marcar a descida e ela valer, o plano piorou em tudo. A clínica fica com o que leu e aceitou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_troca_marcada_vale_como_foi_aceita(dono: PgPool) {
    let (b, s, a) = cena(dono).await;
    assert_eq!(muda(&b, "rede", 0).await.0, S::OK);
    assert_eq!(muda(&b, "clinica", 1).await.0, S::OK);
    assert_eq!(contrato(&b).await, fica("rede", 0, 0, 9));
    roda(
        &b,
        "update planos set preco = 4500, usuarios_ate = 2, fora = fora || '{estoque}' where id = 'clinica'",
    )
    .await;
    assert_eq!(contrato(&b).await, fica("rede", 0, 0, 9), "o teto não cai para quem ainda está no maior");
    assert_eq!(le(&b).await["troca"]["ate"], 9);

    s.avanca_mes(&a);
    confere(&b).await;
    assert_eq!(contrato(&b).await, fica("clinica", 1, 400, 9));
    let ficou: Value = um(
        &b,
        "select jsonb_build_array(valor, valor_de_antes, limites_de_antes, leva_de_antes) from contratos where clinica_id = $1",
    )
    .await;
    assert_eq!(ficou, json!([3000, true, { "pessoas": 8 }, ["estoque"]]));
    assert_eq!((preco_la(&s, &a), receita(&b).await), (3400, 3400));
    let linhas: Value = um(
        &b,
        "select jsonb_agg(para order by n) from plataforma_receita where clinica_id = $1 and quando >= (select min(criada_em) from assinatura_mudancas where clinica_id = $1)",
    )
    .await;
    assert_eq!(linhas, json!([6000, 3400]), "a receita não anota um preço que ninguém pagou");
    let c = entra(&b).await;
    let (_, _, v) = b.pede_cru("painel", Some(&c), "GET", "/plataforma/assinaturas", None).await;
    assert_eq!((&v["itens"][0]["valor"], &v["itens"][0]["valor_contrato"]), (&json!(3400), &json!(3400)));

    // Sem piorar, a troca não deixa nada guardado, e o que havia do plano de antes não vai junto.
    assert_eq!(muda(&b, "essencial", 0).await.0, S::OK);
    s.avanca_mes(&a);
    confere(&b).await;
    assert_eq!(contrato(&b).await, fica("essencial", 0, 0, 6));
    let limpo: bool = um(
        &b,
        "select valor is null and not valor_de_antes and limites_de_antes = '{}' and leva_de_antes = '{}' from contratos where clinica_id = $1",
    )
    .await;
    assert!(limpo);
}
