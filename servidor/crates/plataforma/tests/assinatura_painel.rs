//! O lado da Silvea nas assinaturas: quem deixa só para leitura é uma pessoa, e só depois do prazo.
#![allow(clippy::unwrap_used)]
mod comum;
use axum::http::StatusCode as S;
use comum::{banca, codigo, contrata, entra};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn assina(b: &apoio::Banca, casa: usize, situacao: &str, ha: i32) {
    sqlx::query(
        "insert into assinaturas (clinica_id, fornecedor, cliente, fora, situacao, plano_id, valor, atrasada_desde) \
         values ($1, 'stripe', 'cus_' || $1, 'sub_' || $1, $2, 'essencial', 100, \
           case when $2 in ('atrasada', 'cancelada') then (now() at time zone 'America/Sao_Paulo')::date - $3 end)",
    )
    .bind(b.casas[casa].id)
    .bind(situacao)
    .bind(ha)
    .execute(&b.dono)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn leitura_so_depois_de_sete_dias_e_de_madrugada(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let pede = async |m: &str, r: &str, v: Option<Value>| {
        let (st, _, r) = b.pede_cru("painel", Some(&c), m, r, v).await;
        (st, r)
    };
    assina(&b, 0, "atrasada", 6).await;
    assina(&b, 1, "ativa", 0).await;
    let rota = format!("/plataforma/clinicas/{}/assinatura", b.casas[0].id);
    let item = async || pede("GET", "/plataforma/assinaturas", None).await.1["itens"][0].clone();
    let i = item().await;
    assert_eq!(
        (&i["situacao"], &i["dias_atraso"], &i["pode_leitura"]),
        (&json!("atrasada"), &json!(6), &json!(false))
    );
    let marca = json!({ "versao": 1, "faz": "leitura", "aviso": "Falta um pagamento." });
    assert_eq!(codigo(&pede("POST", &rota, Some(marca.clone())).await.1), "cedo_demais");
    sqlx::query("update assinaturas set atrasada_desde = atrasada_desde - 1").execute(&b.dono).await.unwrap();
    assert_eq!(item().await["pode_leitura"], true);
    let (_, r) = pede("POST", &rota, Some(json!({ "versao": 1, "faz": "leitura" }))).await;
    assert_eq!(r["erro"]["codigo"].as_str().map(str::is_empty), Some(false), "sem aviso não vai: {r}");
    let (st, r) = pede("POST", &rota, Some(marca.clone())).await;
    assert_eq!((st, &r["so_leitura"], &r["pode_leitura"]), (S::OK, &json!(false), &json!(false)), "{r}");
    // Três da manhã de amanhã, no relógio da clínica.
    let certo: bool = sqlx::query_scalar(
        "select (a.leitura_em at time zone c.fuso) = (now() at time zone c.fuso)::date + 1 + time '03:00' \
         from assinaturas a join clinicas c on c.id = a.clinica_id where a.clinica_id = $1",
    )
    .bind(b.casas[0].id)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert!(certo);
    assert_eq!(codigo(&pede("POST", &rota, Some(marca)).await.1), "versao_antiga");
    let (st, r) = pede("POST", &rota, Some(json!({ "versao": 2, "faz": "desiste" }))).await;
    assert_eq!((st, &r["leitura_em"], &r["pode_leitura"]), (S::OK, &Value::Null, &json!(true)), "{r}");
    let parada: bool =
        sqlx::query_scalar("select bool_or(suspensa) from clinicas").fetch_one(&b.dono).await.unwrap();
    assert!(!parada, "marcar não para ninguém na hora");
    let mudas: i64 =
        sqlx::query_scalar("select count(*) from plataforma_historico where acao = 'mexeu_assinatura'")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert_eq!(mudas, 2);
    // Quem o fornecedor cobra não é dado como pago à mão, e perdoar continua podendo.
    let mes = format!("/plataforma/cobranca/{}/2026-12", b.casas[1].id);
    let paga = |s: &str| Some(json!({ "versao": 0, "situacao": s, "valor": 100, "em": "2026-12-10" }));
    assert_eq!(codigo(&pede("PUT", &mes, paga("paga")).await.1), "cobra_sozinho");
    assert_eq!(pede("PUT", &mes, paga("perdoada")).await.0, S::OK);
    let l = pede("GET", "/plataforma/cobranca?mes=2026-12", None).await.1;
    assert!(l["itens"].as_array().unwrap().iter().all(|i| i["sozinha"] == true), "{l}");
    // Papel que não cuida de dinheiro só olha.
    sqlx::query("update plataforma_usuarios set papel = 'atendimento'").execute(&b.dono).await.unwrap();
    assert_eq!(pede("POST", &rota, Some(json!({ "versao": 3, "faz": "cancela" }))).await.0, S::FORBIDDEN);
    assert_eq!(pede("GET", "/plataforma/provedores/cobranca", None).await.0, S::FORBIDDEN);
}

/// A clínica com problema aparece com o motivo, e a conferência da venda junta o que falta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_motivo_aparece_e_a_venda_diz_o_que_falta(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let pede = async |r: &str| b.pede_cru("painel", Some(&c), "GET", r, None).await.2;
    let v = pede("/plataforma/venda").await;
    assert_eq!(
        (&v["porta"]["porta"], &v["cobranca"], &v["falhando"]),
        (&json!("fechada"), &Value::Null, &json!([])),
        "{v}"
    );
    let ids: Vec<&str> = v["planos"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 3, "só os do site e o da porta: {v}");
    assina(&b, 0, "ativa", 0).await;
    assina(&b, 1, "ativa", 0).await;
    sqlx::query(
        "update assinaturas set falhas = 3, falhou_porque = 'a chave não serve' where clinica_id = $1",
    )
    .bind(b.casas[0].id)
    .execute(&b.dono)
    .await
    .unwrap();
    // Motivo velho, de quem já voltou a responder, não aparece.
    sqlx::query("update assinaturas set falhou_porque = 'velho' where clinica_id = $1")
        .bind(b.casas[1].id)
        .execute(&b.dono)
        .await
        .unwrap();
    let l = pede("/plataforma/assinaturas").await["itens"].clone();
    let de = |id| {
        l.as_array().unwrap().iter().find(|i| i["clinica"] == json!(id)).unwrap()["falhou_porque"].clone()
    };
    assert_eq!((de(b.casas[0].id), de(b.casas[1].id)), (json!("a chave não serve"), Value::Null));
    let v = pede("/plataforma/venda").await;
    assert_eq!(
        v["falhando"],
        json!([{ "id": b.casas[0].id, "nome": v["falhando"][0]["nome"], "porque": "a chave não serve" }]),
        "{v}"
    );
    // Nada do que fica no cofre passa por aqui.
    sqlx::query("insert into plataforma_provedores (id, ligado, campos, segredo, final) values ('cobranca', true, '{\"teste\": true}', 'segredo-de-mentira', '9Z8Y')")
        .execute(&b.dono)
        .await
        .unwrap();
    let v = pede("/plataforma/venda").await;
    assert_eq!((&v["cobranca"]["ligada"], &v["cobranca"]["teste"]), (&json!(true), &json!(true)), "{v}");
    assert!(!v.to_string().contains("9Z8Y") && !v.to_string().contains("segredo"), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_chave_fica_no_cofre_e_nao_desliga_com_gente_assinando(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let r = "/plataforma/provedores/cobranca";
    let pede = async |m: &str, v: Option<Value>| {
        let (st, _, r) = b.pede_cru("painel", Some(&c), m, r, v).await;
        (st, r)
    };
    let v = pede("GET", None).await.1;
    assert_eq!((&v["ligado"], &v["versao"]), (&json!(false), &json!(0)));
    assert!(v["avisos_em"].as_str().unwrap().contains("//abrir."), "{v}");
    let chave = format!("rk_{}_{}", "test", "a".repeat(20) + "9Z8Y");
    let aviso = format!("whsec_{}", "b".repeat(20));
    let liga = |ch: &str, av: &str, versao: i32| json!({ "versao": versao, "ligado": true, "chave": ch, "aviso": av });
    assert_eq!(
        codigo(&pede("PUT", Some(liga("pk_errada_aaaaaaaaaaaaaa", &aviso, 0))).await.1),
        "chave_invalida"
    );
    assert_eq!(codigo(&pede("PUT", Some(liga(&chave, "", 0))).await.1), "falta_segredo");
    let (st, v) = pede("PUT", Some(liga(&chave, &aviso, 0))).await;
    assert_eq!(
        (st, &v["final"], &v["teste"], &v["versao"]),
        (S::OK, &json!("9Z8Y"), &json!(true), &json!(1)),
        "{v}"
    );
    assert!(!v.to_string().contains(&chave) && !v.to_string().contains(&aviso));
    let cru: Vec<u8> = sqlx::query_scalar("select segredo from plataforma_provedores where id = 'cobranca'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&cru).contains("9Z8Y"));
    // Em branco mantém o que havia.
    assert_eq!(pede("PUT", Some(json!({ "versao": 1, "ligado": true }))).await.1["final"], "9Z8Y");
    assina(&b, 0, "ativa", 0).await;
    let desliga = Some(json!({ "versao": 2, "ligado": false }));
    assert_eq!(codigo(&pede("PUT", desliga.clone()).await.1), "tem_assinatura");
    sqlx::query("update assinaturas set situacao = 'cancelada'").execute(&b.dono).await.unwrap();
    let v = pede("PUT", desliga).await.1;
    assert_eq!((&v["ligado"], &v["final"]), (&json!(false), &Value::Null), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_paga_no_cartao_vence_no_dia_do_cartao(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let vence = async |mes: &str| -> Option<String> {
        sqlx::query_scalar("select mensalidade_vence($1, $2::date)::text")
            .bind(b.casas[0].id)
            .bind(mes)
            .fetch_one(&b.dono)
            .await
            .unwrap()
    };
    let poe = async |sql: &'static str| {
        sqlx::query(sql).bind(b.casas[0].id).execute(&b.dono).await.unwrap();
    };
    // Sem assinatura, o dia combinado.
    assert_eq!(vence("2026-02-01").await.as_deref(), Some("2026-02-10"));
    assina(&b, 0, "ativa", 0).await;
    poe("update assinaturas set pago_ate = '2026-01-31' where clinica_id = $1").await;
    assert_eq!(vence("2025-12-01").await.as_deref(), Some("2025-12-10"), "antes de assinar, o combinado");
    assert_eq!(vence("2026-01-01").await.as_deref(), Some("2026-01-31"));
    assert_eq!(vence("2026-02-01").await.as_deref(), Some("2026-02-28"), "mês mais curto");
    assert_eq!(vence("2026-12-01").await.as_deref(), Some("2026-12-31"));
    // Terminou: vale o dia em que deixou de pagar, e depois o que se combinar.
    poe("update assinaturas set situacao = 'cancelada', atrasada_desde = '2026-01-20' where clinica_id = $1")
        .await;
    assert_eq!(vence("2026-01-01").await.as_deref(), Some("2026-01-20"));
    assert_eq!(vence("2026-02-01").await.as_deref(), Some("2026-02-10"));

    // No painel: o cartão é cobrado amanhã, e o dia combinado já passou.
    poe("update contratos set dia_vence = 1, desde = current_date - 90 where clinica_id = $1").await;
    poe("update assinaturas set situacao = 'ativa', atrasada_desde = null, pago_ate = (now() at time zone 'America/Sao_Paulo')::date + 1 where clinica_id = $1").await;
    let mes: String =
        sqlx::query_scalar("select to_char((now() at time zone 'America/Sao_Paulo')::date + 1, 'YYYY-MM')")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    let (_, _, l) =
        b.pede_cru("painel", Some(&c), "GET", &format!("/plataforma/cobranca?mes={mes}"), None).await;
    let i = l["itens"].as_array().unwrap().iter().find(|i| i["id"] == json!(b.casas[0].id)).unwrap();
    let amanha: String =
        sqlx::query_scalar("select ((now() at time zone 'America/Sao_Paulo')::date + 1)::text")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert_eq!(i["vence"], json!(amanha));

    // O mês que o cartão já pagou venceu no dia em que ele cobrou: quem comprou no dia 15 não pagou com atraso.
    poe("update assinaturas set pago_ate = '2026-02-15', cobra_em = '2026-02-15' where clinica_id = $1")
        .await;
    poe("insert into assinatura_faturas (clinica_id, fora, valor, situacao, de, ate, paga_em) values ($1, 'in_um', 1000, 'paga', '2026-01-15', '2026-02-15', '2026-01-15')").await;
    poe("insert into plataforma_faturas (clinica_id, mes, valor, situacao, em, como) values ($1, '2026-01-01', 1000, 'paga', '2026-01-15', 'cartao')").await;
    let (_, _, l) = b.pede_cru("painel", Some(&c), "GET", "/plataforma/cobranca?mes=2026-01", None).await;
    let i = l["itens"].as_array().unwrap().iter().find(|i| i["id"] == json!(b.casas[0].id)).unwrap();
    assert_eq!(i["vence"], json!("2026-01-15"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nao_encerra_com_o_cartao_sendo_cobrado(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    assina(&b, 0, "ativa", 0).await;
    assina(&b, 1, "cancelada", 3).await;
    let encerra = async |n: usize| {
        let r = format!("/plataforma/clinicas/{}", b.casas[n].id);
        let v = json!({ "versao": 1, "situacao": "encerrada", "aviso": "A pedido." });
        let (st, _, r) = b.pede_cru("painel", Some(&c), "PATCH", &r, Some(v)).await;
        (st, codigo(&r).to_owned())
    };
    assert_eq!(encerra(0).await, (S::CONFLICT, "cobra_sozinho".into()));
    // A vizinha já parou de pagar, e encerra.
    assert_eq!(encerra(1).await.0, S::OK);
}
