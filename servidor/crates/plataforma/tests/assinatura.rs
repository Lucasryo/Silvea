#![allow(clippy::unwrap_used)]
//! A clínica assina, paga, atrasa, para e volta, contra um fornecedor de mentira que fala como o de verdade.

mod comum;

use apoio::Banca;
use axum::{
    body::Body,
    http::{Request, StatusCode as S},
};
use comum::{banca, codigo, contrata, entra, stripe::Stripe};
use nucleo::Cargo::{Gerencia, Profissional, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;

/// Duas clínicas clientes, os planos com preço e a cobrança ligada.
async fn cena(dono: PgPool) -> (Banca, Stripe) {
    let b = banca(dono).await;
    contrata(&b).await;
    roda(&b, "update planos set usuarios_ate = 200, preco = case id when 'essencial' then 100 when 'clinica' then 200 else 300 end")
        .await;
    let s = Stripe::liga().await;
    s.guarda(&b).await;
    (b, s)
}
/// A mesma, com as duas em teste por mais `dias`.
async fn em_teste(dono: PgPool, dias: i32) -> (Banca, Stripe) {
    let c = cena(dono).await;
    sqlx::query(
        "update contratos set situacao = 'implantacao', passo = 1, nasceu_em_teste = true, \
           teste_ate = (now() at time zone 'America/Sao_Paulo')::date + $1",
    )
    .bind(dias)
    .execute(&c.0.dono)
    .await
    .unwrap();
    c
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
async fn le(b: &Banca, n: usize) -> Value {
    let (st, v) = b.pede(n, Gerencia, "GET", "/assinatura", None).await;
    assert_eq!(st, S::OK, "{v}");
    v
}
async fn termos(b: &Banca) -> String {
    le(b, 0).await["termos"]["versao"].as_str().unwrap().to_owned()
}
async fn tenta(b: &Banca, n: usize, plano: &str) -> (S, Value) {
    let c = json!({ "plano": plano, "termos": termos(b).await });
    b.pede(n, Gerencia, "POST", "/assinatura/pagar", Some(c)).await
}
/// Abre a página e devolve o número dela lá fora.
async fn abre(b: &Banca, n: usize, plano: &str) -> String {
    let (st, v) = tenta(b, n, plano).await;
    assert_eq!(st, S::OK, "{v}");
    v["ir"].as_str().unwrap().rsplit('/').next().unwrap().to_owned()
}
/// Todo mundo volta para a fila e é conferido agora.
async fn confere(b: &Banca) {
    roda(b, "update assinaturas set proxima_em = now()").await;
    plataforma::cobra_ja(&b.app).await.unwrap();
}
/// Assina e o primeiro pagamento entra, sem aviso nenhum.
async fn assina(b: &Banca, s: &Stripe, n: usize, plano: &str) -> String {
    let a = s.paga(&abre(b, n, plano).await);
    confere(b).await;
    a
}
async fn contrato(b: &Banca) -> (String, String, bool) {
    sqlx::query_as("select situacao, plano_id, por_cobranca from contratos where clinica_id = $1")
        .bind(b.casas[0].id)
        .fetch_one(&b.dono)
        .await
        .unwrap()
}
fn fica(situacao: &str, plano: &str, por_cobranca: bool) -> (String, String, bool) {
    (situacao.into(), plano.into(), por_cobranca)
}
/// Uma escrita qualquer da equipe. Parada, a clínica recusa.
async fn escreve(b: &Banca) -> bool {
    let (st, v) = b.pede(0, Gerencia, "POST", "/teste/visto", None).await;
    assert!(st == S::NO_CONTENT || codigo(&v) == "clinica_suspensa", "{st} {v}");
    st == S::NO_CONTENT
}
async fn avisa(b: &Banca, onde: &str, corpo: Vec<u8>, assinado: &str) -> S {
    let p = Request::post("/chega/cobranca/stripe")
        .header("host", format!("{onde}.{}", b.app.config.dominio_base))
        .header("content-type", "application/json")
        .header("stripe-signature", assinado)
        .body(Body::from(corpo))
        .unwrap();
    b.manda(p).await.0
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn paga_sem_aviso_nenhum_e_fica_ativa(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let v = le(&b, 0).await;
    assert_eq!((&v["ligada"], &v["assinatura"], &v["comeca_em"]), (&json!(true), &Value::Null, &Value::Null));
    assert_eq!(v["plano"], json!({ "id": "essencial", "nome": "Essencial" }));
    let ids: Vec<&str> = v["planos"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["essencial", "clinica", "rede"]);

    let pagina = abre(&b, 0, "clinica").await;
    assert_eq!(le(&b, 0).await["abertas"], true);
    // Voltar para a tela não libera nada: só perguntar.
    confere(&b).await;
    assert_eq!(contrato(&b).await, fica("ativa", "essencial", false));
    s.paga(&pagina);
    confere(&b).await;
    assert_eq!(contrato(&b).await, fica("ativa", "clinica", false));
    let v = le(&b, 0).await;
    let a = &v["assinatura"];
    assert_eq!(
        (&a["situacao"], &a["valor"], &a["plano"]["id"]),
        (&json!("ativa"), &json!(200), &json!("clinica"))
    );
    assert_eq!((&a["como"], &a["final"], &v["abertas"]), (&json!("cartao"), &json!("4242"), &json!(false)));
    assert_eq!((&v["faturas"][0]["situacao"], &v["faturas"][0]["valor"]), (&json!("paga"), &json!(200)));
    let (como, valor): (String, i64) = sqlx::query_as(
        "select como, valor from plataforma_faturas where clinica_id = $1 and situacao = 'paga'",
    )
    .bind(b.casas[0].id)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!((como.as_str(), valor), ("Cartão", 200));

    // Perguntar de novo não muda nada: nem versão, nem histórico.
    let conta = "select a.versao::bigint * 1000000 + k.versao * 1000 + (select count(*) from plataforma_historico h \
        where h.clinica_id = k.clinica_id) from contratos k join assinaturas a using (clinica_id) where clinica_id = $1";
    let antes: i64 = um(&b, conta).await;
    confere(&b).await;
    confere(&b).await;
    assert_eq!(um::<i64>(&b, conta).await, antes);
    // Ao fornecedor vai o nome da clínica e o número interno, e nada além.
    let criou = s.chegou().into_iter().find(|c| c.caminho == "/v1/customers").unwrap();
    let campos: Vec<&str> = criou.campos.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(campos, ["name", "metadata[clinica]"]);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn aviso_so_apressa(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let a = s.paga(&abre(&b, 0, "clinica").await);
    let (corpo, certo) = s.aviso("invoice.paid", &a);
    let perto = "select count(*) from assinaturas where clinica_id = $1 and proxima_em <= now()";
    roda(&b, "update assinaturas set proxima_em = now() + interval '1 day'").await;

    // De mentira, no endereço errado, ou de outro corpo: nada anda.
    assert_eq!(avisa(&b, "abrir", corpo.clone(), "t=1,v1=00").await, S::BAD_REQUEST);
    assert_eq!(avisa(&b, "abrir", b"{}".to_vec(), &certo).await, S::BAD_REQUEST);
    for onde in ["lumiar", "painel"] {
        assert_eq!(avisa(&b, onde, corpo.clone(), &certo).await, S::NOT_FOUND, "{onde}");
    }
    assert_eq!(um::<i64>(&b, perto).await, 0);

    assert_eq!(avisa(&b, "abrir", corpo.clone(), &certo).await, S::OK);
    assert_eq!(um::<i64>(&b, perto).await, 1);
    assert_eq!(contrato(&b).await.1, "essencial", "o aviso não decide nada");
    assert_eq!(plataforma::cobra_ja(&b.app).await.unwrap(), 1);
    assert_eq!(contrato(&b).await, fica("ativa", "clinica", false));

    // Repetido não apressa outra vez.
    assert_eq!(avisa(&b, "abrir", corpo, &certo).await, S::OK);
    assert_eq!(um::<i64>(&b, perto).await, 0);
    // Fora de ordem: "terminou" chega depois, mas lá fora ela está paga.
    let (corpo, certo) = s.aviso("customer.subscription.deleted", &a);
    assert_eq!(avisa(&b, "abrir", corpo, &certo).await, S::OK);
    plataforma::cobra_ja(&b.app).await.unwrap();
    assert_eq!(le(&b, 0).await["assinatura"]["situacao"], "ativa");
    // De um cliente que a Silvea não conhece: aceita e nada muda.
    roda(&b, "update assinaturas set cliente = 'cus_outro', proxima_em = now() + interval '1 day'").await;
    let (corpo, certo) = s.aviso("invoice.paid", &a);
    assert_eq!(avisa(&b, "abrir", corpo, &certo).await, S::OK);
    assert_eq!(um::<i64>(&b, perto).await, 0);
    // Os velhos saem sozinhos, e desligada a porta some.
    roda(&b, "update assinatura_avisos set chegou_em = now() - interval '31 days'").await;
    roda(&b, "update plataforma_provedores set ligado = false").await;
    plataforma::cobra_ja(&b.app).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("select count(*) from assinatura_avisos")
            .fetch_one(&b.dono)
            .await
            .unwrap(),
        0
    );
    let (corpo, certo) = s.aviso("invoice.paid", &a);
    assert_eq!(avisa(&b, "abrir", corpo, &certo).await, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_cliques_uma_pagina_so(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let t = termos(&b).await;
    let c = || Some(json!({ "plano": "clinica", "termos": t }));
    let vai = || b.pede(0, Gerencia, "POST", "/assinatura/pagar", c());
    let (x, y, z) = tokio::join!(vai(), vai(), vai());
    for r in [&x, &y, &z] {
        assert_eq!(r.0, S::OK, "{}", r.1);
        assert_eq!(r.1["ir"], x.1["ir"]);
    }
    assert_eq!(um::<i64>(&b, "select count(*) from assinatura_tentativas where clinica_id = $1").await, 1);
    let quem = "select count(*) from auditoria where clinica_id = $1 and acao = 'foi_pagar_plano'";
    assert_eq!(um::<i64>(&b, quem).await, 1);

    // De outro plano: a de antes fecha lá fora, e fica uma aberta só.
    let primeira = x.1["ir"].as_str().unwrap().rsplit('/').next().unwrap().to_owned();
    let outra = abre(&b, 0, "rede").await;
    assert_ne!(primeira, outra);
    assert_eq!(s.assinatura(&primeira)["status"], "expired");
    // Já pagou aquela, e a tela pede outro plano: não abre a segunda cobrança.
    s.paga(&outra);
    let (st, v) = tenta(&b, 0, "clinica").await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "ja_assina"), "{v}");
    assert_eq!(contrato(&b).await, fica("ativa", "rede", false));
    let (st, v) = tenta(&b, 0, "rede").await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "ja_assina"));
    let paginas = s.chegou().iter().filter(|c| c.caminho == "/v1/checkout/sessions").count();
    assert!(paginas >= 2);
    assert_eq!(um::<i64>(&b, "select count(*) from assinatura_tentativas where clinica_id = $1").await, 2);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn queda_no_meio_recupera_a_mesma_pagina(dono: PgPool) {
    let (b, _s) = cena(dono).await;
    let uma = abre(&b, 0, "clinica").await;
    // A página nasceu lá fora, e o servidor caiu antes de gravar.
    roda(&b, "update assinatura_tentativas set fora = null, ir = null").await;
    confere(&b).await;
    assert_eq!(le(&b, 0).await["abertas"], false);
    assert_eq!(abre(&b, 0, "clinica").await, uma);
    // Ninguém voltou a pedir: depois de uma hora ela não segura mais ninguém.
    roda(
        &b,
        "update assinatura_tentativas set fora = null, ir = null, expira_em = now() - interval '1 minute'",
    )
    .await;
    confere(&b).await;
    assert_ne!(abre(&b, 0, "clinica").await, uma);
}

/// Um aparelho grava a página enquanto o outro ainda tenta abrir a dele. Os dois passam pelas mesmas duas tabelas.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_aparelhos_nao_se_trancam(dono: PgPool) {
    let (b, _s) = cena(dono).await;
    let uma = abre(&b, 0, "clinica").await;
    roda(&b, "update assinatura_tentativas set fora = null, ir = null").await;
    // O segundo aparelho, no meio de `nova`: já segura a assinatura.
    let mut outro = b.dono.begin().await.unwrap();
    let casa = b.casas[0].id;
    sqlx::query("select 1 from assinaturas where clinica_id = $1 for share")
        .bind(casa)
        .execute(&mut *outro)
        .await
        .unwrap();
    let espera = async {
        for _ in 0..100 {
            let presos: i64 = sqlx::query_scalar(
                "select count(*) from pg_stat_activity where datname = current_database() and wait_event_type = 'Lock'",
            )
            .fetch_one(&b.dono)
            .await
            .unwrap();
            if presos > 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        let entrou = sqlx::query(
            "insert into assinatura_tentativas (id, clinica_id, plano_id, valor, usuario_id, termos, termos_resumo, expira_em) \
             select $1, clinica_id, plano_id, valor, usuario_id, termos, termos_resumo, now() + interval '1 hour' \
               from assinatura_tentativas where clinica_id = $2 \
             on conflict (clinica_id) where situacao = 'aberta' do nothing",
        )
        .bind(nucleo::novo_id())
        .bind(casa)
        .execute(&mut *outro)
        .await
        .unwrap()
        .rows_affected();
        outro.commit().await.unwrap();
        entrou
    };
    let (pagina, entrou) = tokio::join!(abre(&b, 0, "clinica"), espera);
    assert_eq!((pagina, entrou), (uma, 0));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn atrasa_para_e_volta_sozinha(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let a = assina(&b, &s, 0, "essencial").await;
    s.falha_a_proxima(&a);
    s.avanca_mes(&a);
    confere(&b).await;
    assert_eq!(contrato(&b).await, fica("atencao", "essencial", true));
    let v = le(&b, 0).await["assinatura"].clone();
    assert_eq!(v["situacao"], "atrasada");
    assert!(v["atrasada_desde"].is_string());
    assert!(escreve(&b).await, "atrasada trabalha normalmente");
    let eu = b.pede(0, Gerencia, "GET", "/eu", None).await.1;
    assert_eq!(eu["assinatura"]["situacao"], "atrasada");
    assert_eq!(b.pede(0, Profissional, "GET", "/eu", None).await.1["assinatura"], Value::Null);

    // Ninguém é parado sozinho, por mais que passe o tempo.
    roda(&b, "update assinaturas set atrasada_desde = atrasada_desde - 90").await;
    confere(&b).await;
    assert_eq!(contrato(&b).await.0, "atencao");

    // Uma pessoa marcou. Fora do ar na hora, adia: pode ter pago.
    let marca = "update assinaturas set leitura_em = now() - interval '1 minute', leitura_aviso = 'A mensalidade está aberta.'";
    roda(&b, marca).await;
    s.fora_do_ar(true);
    confere(&b).await;
    assert_eq!(contrato(&b).await.0, "atencao");
    assert_eq!(um::<i16>(&b, "select falhas from assinaturas where clinica_id = $1").await, 1);
    let porque = "select falhou_porque from assinaturas where clinica_id = $1";
    assert_eq!(um::<Option<String>>(&b, porque).await.as_deref(), Some("o Stripe está com problema agora"));
    s.fora_do_ar(false);
    confere(&b).await;
    assert_eq!(contrato(&b).await, fica("suspensa", "essencial", true));
    assert_eq!(
        um::<String>(&b, "select aviso from contratos where clinica_id = $1").await,
        "A mensalidade está aberta."
    );
    assert_eq!(um::<i16>(&b, "select falhas from assinaturas where clinica_id = $1").await, 0);
    assert_eq!(um::<Option<String>>(&b, porque).await, None, "deu certo, o motivo sai");
    assert!(!escreve(&b).await);

    // Só para leitura: lê, confere e chega à página de pagar.
    let v = le(&b, 0).await;
    assert_eq!((&v["so_leitura"], &v["assinatura"]["leitura_em"]), (&json!(true), &Value::Null));
    let (st, v) = b.pede(0, Gerencia, "POST", "/assinatura/portal", None).await;
    assert_eq!(st, S::OK, "{v}");
    assert!(v["ir"].as_str().unwrap().starts_with("https://portal.exemplo/"));
    // Quem cancela lá e volta não lê a tela de antes: ela pergunta ao chegar.
    let chegou = s.chegou();
    let volta = chegou.iter().find_map(|c| c.campo("return_url")).unwrap();
    assert!(volta.ends_with("/meu-plano?conferir=1"), "{volta}");
    s.paga_o_atraso(&a);
    let (st, v) = b.pede(0, Gerencia, "POST", "/assinatura/conferir", None).await;
    assert_eq!((st, &v["so_leitura"], &v["assinatura"]["situacao"]), (S::OK, &json!(false), &json!("ativa")));
    assert_eq!(contrato(&b).await, fica("ativa", "essencial", false));
    assert!(escreve(&b).await, "voltou sozinha, na hora");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn parada_por_outro_motivo_nao_volta_pagando(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let a = assina(&b, &s, 0, "essencial").await;
    s.falha_a_proxima(&a);
    s.avanca_mes(&a);
    confere(&b).await;
    roda(&b, "update contratos set situacao = 'suspensa', aviso = 'Outro motivo.', por_cobranca = false")
        .await;
    s.paga_o_atraso(&a);
    confere(&b).await;
    assert_eq!(contrato(&b).await, fica("suspensa", "essencial", false));
    assert_eq!(le(&b, 0).await["assinatura"]["situacao"], "ativa");
    // Encerrada também não.
    roda(&b, "update contratos set situacao = 'encerrada', por_cobranca = true").await;
    s.avanca_mes(&a);
    confere(&b).await;
    assert_eq!(contrato(&b).await.0, "encerrada");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_vizinha_nao_ve_nem_mexe(dono: PgPool) {
    let (b, s) = cena(dono).await;
    assina(&b, &s, 0, "clinica").await;
    let v = le(&b, 1).await;
    assert_eq!((&v["assinatura"], &v["faturas"], &v["abertas"]), (&Value::Null, &json!([]), &json!(false)));
    let (st, v) = b.pede(1, Gerencia, "POST", "/assinatura/portal", None).await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "sem_assinatura"));
    // Um campo com a clínica dela não muda de quem é o pedido.
    let c = json!({ "plano": "rede", "termos": termos(&b).await, "clinica": b.casas[0].id, "clinica_id": b.casas[0].id });
    let (st, v) = b.pede(1, Gerencia, "POST", "/assinatura/pagar", Some(c)).await;
    assert!(st == S::OK || st == S::UNPROCESSABLE_ENTITY, "{v}");
    let da_primeira: i64 =
        um(&b, "select count(*) from assinatura_tentativas where clinica_id = $1 and plano_id = 'rede'")
            .await;
    assert_eq!(da_primeira, 0);
    // Sessão de uma no endereço da outra não entra.
    let token = &b.casas[1].pessoas[&Gerencia].token;
    for (m, rota) in [
        ("GET", "/assinatura"),
        ("POST", "/assinatura/pagar"),
        ("POST", "/assinatura/conferir"),
        ("POST", "/assinatura/portal"),
    ] {
        let corpo = (m == "POST").then(|| json!({ "plano": "rede", "termos": "2026-01-01" }));
        let r = b.pede_com(b.casas[0].slug, Some(token), m, rota, corpo.clone()).await;
        assert_eq!(r.0, S::UNAUTHORIZED, "{rota}");
        // Quem não cuida do sistema leva recusa.
        for cargo in [Recepcao, Profissional] {
            assert_eq!(b.pede(0, cargo, m, rota, corpo.clone()).await.0, S::FORBIDDEN, "{rota}");
        }
        let r = b.pede_com("painel", Some(token), m, rota, corpo).await;
        assert_eq!(r.0, S::NOT_FOUND, "{rota}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn fora_do_ar_nao_derruba_nada(dono: PgPool) {
    let (b, s) = cena(dono).await;
    s.fora_do_ar(true);
    let (st, v) = tenta(&b, 0, "clinica").await;
    assert_eq!((st, codigo(&v)), (S::SERVICE_UNAVAILABLE, "cobranca_fora"));
    assert!(!v.to_string().contains("Stripe"), "{v}");
    let erro: Option<String> =
        sqlx::query_scalar("select ultimo_erro from plataforma_provedores where id = 'cobranca'")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert!(erro.is_some());
    s.fora_do_ar(false);
    assina(&b, &s, 0, "clinica").await;
    s.fora_do_ar(true);
    let (st, v) = b.pede(0, Gerencia, "POST", "/assinatura/conferir", None).await;
    assert_eq!((st, &v["assinatura"]["situacao"]), (S::OK, &json!("ativa")));
    let (st, v) = b.pede(0, Gerencia, "POST", "/assinatura/portal", None).await;
    assert_eq!((st, codigo(&v)), (S::SERVICE_UNAVAILABLE, "cobranca_fora"));
    // Cada falha espera mais que a anterior, até uma hora.
    let espera =
        "select extract(epoch from proxima_em - now())::float8 from assinaturas where clinica_id = $1";
    let mut antes = 0.0;
    for n in 0..9 {
        confere(&b).await;
        let agora: f64 = um(&b, espera).await;
        assert!(agora > antes || agora > 3500.0, "volta {n}: {agora}");
        assert!(agora <= 3600.0);
        antes = agora;
    }
    // Sem conta ligada, a tela sabe, e pagar não vai a lugar nenhum.
    roda(&b, "update plataforma_provedores set ligado = false").await;
    assert_eq!(le(&b, 1).await["ligada"], false);
    let (st, v) = tenta(&b, 1, "clinica").await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "cobranca_desligada"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn assina_no_teste_com_a_cobranca_adiante(dono: PgPool) {
    let (b, s) = em_teste(dono, 14).await;
    let v = le(&b, 0).await;
    assert_eq!(v["teste"]["dias"], 14);
    let comeca = v["comeca_em"].as_str().unwrap().to_owned();
    let dia: String = um(&b, "select (teste_ate + 1)::text from contratos where clinica_id = $1").await;
    assert_eq!(comeca, dia, "o dia seguinte ao último do teste");
    let a = assina(&b, &s, 0, "clinica").await;
    assert_eq!(contrato(&b).await, fica("implantacao", "clinica", false));
    let v = le(&b, 0).await;
    assert_eq!(
        (&v["assinatura"]["situacao"], &v["assinatura"]["cobra_em"]),
        (&json!("marcada"), &json!(comeca))
    );
    assert_eq!((&v["faturas"], &v["assinatura"]["valor"]), (&json!([]), &json!(200)));
    let eu = b.pede(0, Gerencia, "GET", "/eu", None).await.1;
    assert_eq!((&eu["teste"], &eu["assinatura"]["situacao"]), (&Value::Null, &json!("marcada")));
    // A vizinha segue no teste, com o recado dela.
    assert_eq!(b.pede(1, Gerencia, "GET", "/eu", None).await.1["teste"]["dias"], 14);
    // O teste acaba e a cobrança entra.
    s.avanca_mes(&a);
    confere(&b).await;
    assert_eq!(contrato(&b).await, fica("ativa", "clinica", false));
    assert!(um::<bool>(&b, "select teste_ate is null from contratos where clinica_id = $1").await);
    assert_eq!(le(&b, 0).await["comeca_em"], Value::Null);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn no_fim_do_teste_cobra_na_hora(dono: PgPool) {
    let (b, s) = em_teste(dono, 1).await;
    assert_eq!(le(&b, 0).await["comeca_em"], Value::Null);
    assina(&b, &s, 0, "essencial").await;
    assert_eq!(contrato(&b).await, fica("ativa", "essencial", false));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cancela_e_assina_de_novo(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let a = assina(&b, &s, 0, "clinica").await;
    s.cancela_no_fim(&a);
    confere(&b).await;
    let v = le(&b, 0).await["assinatura"].clone();
    assert_eq!(v["situacao"], "ativa", "vale até o fim do que pagou");
    assert!(v["cancela_em"].is_string() && v["cobra_em"].is_null(), "{v}");
    s.avanca_mes(&a);
    confere(&b).await;
    assert_eq!(contrato(&b).await, fica("atencao", "clinica", true));
    let v = le(&b, 0).await["assinatura"].clone();
    assert_eq!(v["situacao"], "cancelada");
    assert!(v["atrasada_desde"].is_string(), "{v}");
    assert!(escreve(&b).await);

    let cliente: String = um(&b, "select cliente from assinaturas where clinica_id = $1").await;
    let nova = assina(&b, &s, 0, "rede").await;
    assert_ne!(nova, a);
    assert_eq!(contrato(&b).await, fica("ativa", "rede", false));
    let v = le(&b, 0).await["assinatura"].clone();
    assert_eq!(
        (&v["situacao"], &v["cancela_em"], &v["atrasada_desde"]),
        (&json!("ativa"), &Value::Null, &Value::Null)
    );
    assert_eq!(um::<String>(&b, "select cliente from assinaturas where clinica_id = $1").await, cliente);
    assert_eq!(um::<String>(&b, "select fora from assinaturas where clinica_id = $1").await, nova);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn boleto_emitido_nao_abre_outra_cobranca(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let a = s.emite_boleto(&abre(&b, 0, "clinica").await);
    confere(&b).await;
    let v = le(&b, 0).await;
    assert_eq!(v["assinatura"], Value::Null);
    assert_eq!(v["faturas"][0]["situacao"], "aberta");
    assert!(v["faturas"][0]["ver"].as_str().unwrap().starts_with("https://"));
    assert_eq!(contrato(&b).await, fica("ativa", "essencial", false), "sem pagar, nada muda");
    let (st, v) = tenta(&b, 0, "rede").await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "ja_assina"));
    assert_eq!(v["erro"]["mensagem"], "Há um pagamento esperando. Veja em Meu plano.");
    s.paga_o_atraso(&a);
    confere(&b).await;
    assert_eq!(contrato(&b).await, fica("ativa", "clinica", false));
    let como: String = um(&b, "select como from plataforma_faturas where clinica_id = $1").await;
    assert_eq!(como, "Boleto");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_combinado_e_o_que_uma_pessoa_decidiu_ficam(dono: PgPool) {
    let (b, s) = cena(dono).await;
    // No plano dela vale o combinado com o desconto; nos outros, o preço do plano.
    roda(
        &b,
        "update contratos set valor = 90, desconto = 15, desconto_motivo = 'Primeira turma', desconto_ate = current_date + 40",
    )
    .await;
    let valor = |v: &Value, i: usize| v["planos"][i]["valor"].clone();
    let v = le(&b, 0).await;
    assert_eq!((valor(&v, 0), valor(&v, 1)), (json!(75), json!(200)));
    // O mês já foi perdoado à mão: o pagamento não passa por cima.
    sqlx::query(
        "insert into plataforma_faturas (clinica_id, mes, situacao, valor) \
         values ($1, date_trunc('month', (now() at time zone 'America/Sao_Paulo'))::date, 'perdoada', 1)",
    )
    .bind(b.casas[0].id)
    .execute(&b.dono)
    .await
    .unwrap();
    let a = assina(&b, &s, 0, "essencial").await;
    assert_eq!(le(&b, 0).await["assinatura"]["valor"], 75);
    assert_eq!(
        um::<i64>(&b, "select valor from contratos where clinica_id = $1").await,
        90,
        "mesmo plano, mesmo combinado"
    );
    let f = "select situacao || ' ' || valor from plataforma_faturas where clinica_id = $1";
    assert_eq!(um::<String>(&b, f).await, "perdoada 1");
    // Uma pessoa mudou o plano no painel: a próxima pergunta não o traz de volta.
    roda(&b, "update contratos set plano_id = 'rede', valor = null, desconto = null, desconto_ate = null, desconto_motivo = null")
        .await;
    s.avanca_mes(&a);
    confere(&b).await;
    assert_eq!(contrato(&b).await.1, "rede");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn recusas_dizem_o_que_fazer(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let c = json!({ "plano": "clinica", "termos": "2020-01-01" });
    let (st, v) = b.pede(0, Gerencia, "POST", "/assinatura/pagar", Some(c)).await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "termos_mudaram"));
    let (st, v) = tenta(&b, 0, "ouro").await;
    assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "plano_desconhecido"));
    roda(&b, "update planos set usuarios_ate = 1 where id = 'essencial'").await;
    let (st, v) = tenta(&b, 0, "essencial").await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "plano_nao_cabe"));
    let v = le(&b, 0).await;
    assert_eq!((&v["planos"][0]["id"], &v["planos"][0]["cabe"]), (&json!("essencial"), &json!(false)));
    // Plano sem preço não está à venda.
    roda(&b, "update planos set preco = 0 where id = 'rede'").await;
    assert_eq!(codigo(&tenta(&b, 0, "rede").await.1), "plano_desconhecido");
    assert!(s.chegou().is_empty(), "nenhuma recusa daqui foi até o fornecedor");
    // Conferir em laço espera.
    let mut ultimo = S::OK;
    for _ in 0..45 {
        ultimo = b.pede(0, Gerencia, "POST", "/assinatura/conferir", None).await.0;
        if ultimo != S::OK {
            break;
        }
    }
    assert_eq!(ultimo, S::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn aviso_no_meio_da_pergunta_nao_se_perde(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let a = assina(&b, &s, 0, "clinica").await;
    // Resposta velha: foi pedida antes da que já valeu.
    roda(&b, "update assinaturas set visto_em = now() + interval '1 minute'").await;
    s.cancela(&a);
    confere(&b).await;
    assert_eq!(le(&b, 0).await["assinatura"]["situacao"], "ativa");
    roda(&b, "update assinaturas set visto_em = now() - interval '1 minute'").await;
    confere(&b).await;
    assert_eq!(le(&b, 0).await["assinatura"]["situacao"], "cancelada");
    // Depois de trinta dias, ninguém pergunta mais.
    let longe = "select proxima_em > now() + interval '1 year' from assinaturas where clinica_id = $1";
    assert!(!um::<bool>(&b, longe).await);
    s.escreve(&a, "ended_at", json!(s.agora().unix_timestamp() - 40 * 86_400));
    confere(&b).await;
    assert!(um::<bool>(&b, longe).await);
    assert_eq!(plataforma::cobra_ja(&b.app).await.unwrap(), 0);
    // Só o dia que uma pessoa marcou.
    roda(&b, "update assinaturas set leitura_em = now() - interval '1 minute', leitura_aviso = 'A assinatura terminou.'")
        .await;
    assert_eq!(plataforma::cobra_ja(&b.app).await.unwrap(), 1);
    assert_eq!(contrato(&b).await, fica("suspensa", "clinica", true));
    assert_eq!(plataforma::cobra_ja(&b.app).await.unwrap(), 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn fornecedor_mudo_nao_segura_o_banco(dono: PgPool) {
    let (b, s) = cena(dono).await;
    assina(&b, &s, 0, "clinica").await;
    // Atende a ligação e nunca responde.
    let mudo = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let onde = json!({ "endereco": format!("http://{}", mudo.local_addr().unwrap()) });
    sqlx::query("update plataforma_provedores set campos = $1 where id = 'cobranca'")
        .bind(onde)
        .execute(&b.dono)
        .await
        .unwrap();
    let t = termos(&b).await;
    let olha = async {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let presas: i64 = sqlx::query_scalar(
            "select count(*) from pg_stat_activity where datname = current_database() and state like 'idle in transaction%'",
        )
        .fetch_one(&b.dono)
        .await
        .unwrap();
        assert_eq!(presas, 0, "transação aberta esperando a rede");
        // As linhas estão livres para quem precisar delas.
        let livres = "select count(*) from (select 1 from assinaturas join contratos using (clinica_id) for update nowait) x";
        assert_eq!(sqlx::query_scalar::<_, i64>(livres).fetch_one(&b.dono).await.unwrap(), 1);
    };
    let ((), confere, paga) = tokio::join!(
        olha,
        b.pede(0, Gerencia, "POST", "/assinatura/conferir", None),
        b.pede(1, Gerencia, "POST", "/assinatura/pagar", Some(json!({ "plano": "rede", "termos": t }))),
    );
    assert_eq!((confere.0, &confere.1["assinatura"]["situacao"]), (S::OK, &json!("ativa")));
    assert_eq!((paga.0, codigo(&paga.1)), (S::SERVICE_UNAVAILABLE, "cobranca_fora"));
    // Voltou: o mesmo toque continua de onde parou.
    s.guarda(&b).await;
    abre(&b, 1, "rede").await;
}

/// O que o painel diz que entrou neste mês: situação, valor e se tem dia.
async fn do_mes(b: &Banca) -> (String, i64, bool) {
    sqlx::query_as(
        "select situacao, valor, em is not null from plataforma_faturas where clinica_id = $1 order by mes desc limit 1",
    )
    .bind(b.casas[0].id)
    .fetch_one(&b.dono)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dinheiro_que_volta_sai_do_recebido(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let a = assina(&b, &s, 0, "clinica").await;
    let f = s.faturas(&a)[0].clone();
    assert_eq!(do_mes(&b).await, ("paga".into(), 200, true));
    // Contestada no banco, o mês fica em aberto. Ganhou, volta uma vez só.
    s.contesta(&f, "needs_response");
    confere(&b).await;
    confere(&b).await;
    assert_eq!(do_mes(&b).await, ("aberta".into(), 200, false));
    s.contesta(&f, "won");
    confere(&b).await;
    confere(&b).await;
    assert_eq!(do_mes(&b).await, ("paga".into(), 200, true));
    // Devolvida, ninguém deve nada.
    s.devolve(&f);
    confere(&b).await;
    assert_eq!(do_mes(&b).await, ("perdoada".into(), 200, false));
    // Devolvida a única, a assinatura parou junto. Assinou de novo no mesmo mês: conta só o que ficou.
    assert_eq!(s.assinatura(&a)["status"], "canceled");
    assina(&b, &s, 0, "rede").await;
    assert_eq!(do_mes(&b).await, ("paga".into(), 300, true));
}

/// O mês pago por fora, antes de assinar. A forma não diz de onde veio: "Cartão" também se escreve à mão.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn devolver_o_cartao_nao_tira_o_que_se_anotou_a_mao(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let painel = entra(&b).await;
    let anota = async |valor: i64, como: &str| {
        let mes: String = um(
            &b,
            "select to_char(now() at time zone 'America/Sao_Paulo', 'YYYY-MM') from clinicas where id = $1",
        )
        .await;
        let r = format!("/plataforma/cobranca/{}/{mes}", b.casas[0].id);
        let versao: i32 =
            um(&b, "select coalesce(max(versao), 0) from plataforma_faturas where clinica_id = $1").await;
        let corpo = json!({ "situacao": "paga", "valor": valor, "como": como, "versao": versao });
        let (st, _, v) = b.pede_cru("painel", Some(&painel), "PUT", &r, Some(corpo)).await;
        assert_eq!(st, S::OK, "{v}");
    };
    for como in ["Pix", "Cartão"] {
        anota(150, como).await;
        let a = assina(&b, &s, 0, "clinica").await;
        let f = s.faturas(&a)[0].clone();
        s.contesta(&f, "needs_response");
        confere(&b).await;
        assert_eq!(do_mes(&b).await, ("paga".into(), 150, true), "{como}: contestou o cartão");
        s.contesta(&f, "won");
        confere(&b).await;
        s.devolve(&f);
        confere(&b).await;
        assert_eq!(do_mes(&b).await, ("paga".into(), 150, true), "{como}: devolveu o cartão");
        assert_eq!(um::<String>(&b, "select como from plataforma_faturas where clinica_id = $1").await, como);
        assert_eq!(s.assinatura(&a)["status"], "canceled", "e a cobrança parou");
    }
}

/// O que já estava gravado antes da marca: o mês que a cobrança pagou, o que uma pessoa pagou à mão, e o que a migração de
/// antes perdoou por engano.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_marca_chega_ao_que_ja_estava_gravado(dono: PgPool) {
    let (b, _) = cena(dono).await;
    roda(
        &b,
        "insert into plataforma_faturas (clinica_id, mes, situacao, valor, em, como) select id, m::date, s, v, e::date, c \
         from clinicas, (values ('2026-05-01', 'paga', 200, '2026-05-03', 'Cartão'), ('2026-06-01', 'paga', 150, '2026-06-02', 'Pix'), \
           ('2026-07-01', 'perdoada', 150, null, null), ('2026-08-01', 'perdoada', 200, null, null)) x(m, s, v, e, c)",
    )
    .await;
    roda(
        &b,
        "insert into assinatura_faturas (clinica_id, fora, valor, situacao, de, ate, paga_em) select id, 'in_' || x.de, 200, s, \
           x.de::date, x.de::date + 30, x.de::date from clinicas, (values ('2026-05-03', 'paga'), ('2026-06-03', 'paga'), ('2026-07-03', 'devolvida'), \
           ('2026-08-03', 'devolvida')) x(de, s)",
    )
    .await;
    roda(
        &b,
        "insert into plataforma_historico (id, usuario_id, acao, clinica_id, quando, detalhe) \
         select gen_random_uuid(), (select id from plataforma_usuarios limit 1), 'marcou_mensalidade', c.id, (m || ' 15:00Z')::timestamptz, \
           jsonb_build_object('mes', left(m, 8) || '01', 'situacao', s, 'valor', 150, 'como', f) \
         from clinicas c, (values ('2026-05-01', 'aberta', null), ('2026-06-02', 'paga', 'Pix'), ('2026-07-02', 'paga', 'Cartão')) x(m, s, f)",
    )
    .await;
    let (_, gravado) = include_str!("../../../../banco/migracoes/0168_dinheiro_do_fornecedor.sql")
        .split_once("-- 2. ")
        .unwrap();
    let tudo = "select string_agg(concat_ws(' ', to_char(mes, 'MM'), situacao, valor, pela_cobranca, to_char(em, 'DD'), como), '; ' order by mes) \
        from plataforma_faturas where clinica_id = $1";
    // A segunda vez não acha mais nada para acertar.
    for _ in 0..2 {
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("-- {gravado}"))).execute(&b.dono).await.unwrap();
        assert_eq!(
            um::<String>(&b, tudo).await,
            "05 paga 200 200 03 Cartão; 06 paga 150 0 02 Pix; 07 paga 150 0 02 Cartão; 08 perdoada 200 0"
        );
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn duas_assinaturas_no_mesmo_mes_somam(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let a = assina(&b, &s, 0, "clinica").await;
    s.cancela(&a);
    confere(&b).await;
    assina(&b, &s, 0, "rede").await;
    confere(&b).await;
    assert_eq!(do_mes(&b).await, ("paga".into(), 500, true));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn chave_de_outra_conta_nao_tranca_quem_ia_assinar(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let velha = abre(&b, 0, "clinica").await;
    let antes: String = um(&b, "select cliente from assinaturas where clinica_id = $1").await;
    // Saiu a chave de teste e entrou a de verdade: nem o cliente nem a página de antes existem na conta nova.
    s.outra_conta();
    let nova = abre(&b, 0, "clinica").await;
    assert_ne!(nova, velha);
    assert_ne!(um::<String>(&b, "select cliente from assinaturas where clinica_id = $1").await, antes);
    s.paga(&nova);
    confere(&b).await;
    assert_eq!(contrato(&b).await, fica("ativa", "clinica", false));
}

/// A página abriu num preço, o plano piorou antes de o pagamento entrar, e vale o que ela aceitou. Quando assina de novo por
/// menos, o preço velho não fica no contrato.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vale_o_preco_que_a_clinica_aceitou(dono: PgPool) {
    let (b, s) = cena(dono).await;
    let guardado = async || {
        um::<Value>(
            &b,
            "select jsonb_build_array(plano_id, valor, valor_de_antes, limites_de_antes, leva_de_antes) from contratos where clinica_id = $1",
        )
        .await
    };
    let receita = async || {
        um::<i64>(&b, "select para from plataforma_receita where clinica_id = $1 order by n desc limit 1")
            .await
    };
    let boleto = s.emite_boleto(&abre(&b, 0, "clinica").await);
    confere(&b).await;
    roda(
        &b,
        "update planos set preco = 350, usuarios_ate = 50, fora = fora || '{estoque}' where id = 'clinica'",
    )
    .await;
    s.paga_o_atraso(&boleto);
    confere(&b).await;
    assert_eq!(guardado().await, json!(["clinica", 200, true, { "pessoas": 200 }, ["estoque"]]));
    assert_eq!(receita().await, 200);

    // Ela assina, e o plano barateia: o cartão segue nos 200, e o contrato também.
    roda(&b, "update planos set preco = 150 where id = 'clinica'").await;
    assert_eq!((guardado().await[1].clone(), receita().await), (json!(200), 200));

    // Cancelou: o que ela deve por fora do cartão é o preço de agora, e não o que tinha assinado.
    s.cancela_no_fim(&boleto);
    s.avanca_mes(&boleto);
    confere(&b).await;
    assert_eq!(
        (guardado().await[1].clone(), guardado().await[2].clone(), receita().await),
        (Value::Null, json!(false), 150)
    );
    assert_eq!(le(&b, 0).await["planos"][1]["valor"], 150);
    assina(&b, &s, 0, "clinica").await;
    assert_eq!(le(&b, 0).await["assinatura"]["valor"], 150);
    let g = guardado().await;
    assert_eq!((&g[1], &g[2], receita().await), (&Value::Null, &json!(false), 150), "{g}");

    // Com o plano mais caro do que ela assinou, cancelar não tira o preço que ela tem.
    roda(&b, "update planos set preco = 350 where id = 'clinica'").await;
    let nova: String = um(&b, "select fora from assinaturas where clinica_id = $1").await;
    s.cancela_no_fim(&nova);
    s.avanca_mes(&nova);
    confere(&b).await;
    assert_eq!(le(&b, 0).await["assinatura"]["situacao"], "cancelada");
    let g = guardado().await;
    assert_eq!((&g[1], &g[2], receita().await), (&json!(150), &json!(true), 150), "{g}");
}
