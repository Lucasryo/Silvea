//! O código que nasce no banco da clínica: um banco de mentira com API própria e outro no padrão do Banco Central.
use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    extract::Request,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use nucleo::Cargo::{Financeiro, Gerencia, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    banco::{codigo, como_esta, conta, pergunta},
    comum::{Palco, e, palco, rota},
};

#[derive(Default)]
struct Dentro {
    /// O número, a nossa marca, o valor e como está.
    ordens: Vec<(String, String, String, String)>,
    chave: &'static str,
    recusa: Option<(u16, &'static str)>,
    nao_le: bool,
    /// Quantas perguntas até o código ficar pronto.
    demora: usize,
    pedidos: Vec<(String, Value)>,
}
#[derive(Clone)]
struct Falso {
    base: String,
    d: Arc<Mutex<Dentro>>,
}

const COPIA: &str = "00020101021226360014br.gov.bcb.pix2514banco.exemplo/";

/// O Mercado Pago, pelo que a documentação dele diz.
fn ordem(o: &(String, String, String, String)) -> Value {
    json!({ "id": o.0, "type": "online", "external_reference": o.1, "total_amount": o.2, "status": o.3,
        "total_paid_amount": if o.3 == "processed" { &*o.2 } else { "0.00" },
        "status_detail": if o.3 == "processed" { "accredited" } else { "waiting_transfer" },
        "last_updated_date": time::OffsetDateTime::now_utc().format(&time::format_description::well_known::Rfc3339).unwrap(),
        "transactions": { "payments": [{ "id": format!("PAY{}", o.0), "amount": o.2, "status": o.3,
            "payment_method": { "id": "pix", "type": "bank_transfer", "qr_code": format!("{COPIA}{}", o.0) } }] } })
}

async fn mercado_pago(d: Arc<Mutex<Dentro>>, r: Request) -> Response {
    let (p, corpo) = r.into_parts();
    let corpo = axum::body::to_bytes(corpo, 1 << 20).await.unwrap();
    let corpo: Value = if corpo.is_empty() { Value::Null } else { serde_json::from_slice(&corpo).unwrap() };
    let mut d = d.lock().unwrap();
    if p.method == "GET" {
        d.demora = d.demora.saturating_sub(1);
    }
    let fazendo = d.demora > 0;
    let ordem = |o: &(String, String, String, String)| {
        let mut v = ordem(o);
        if fazendo {
            v["transactions"]["payments"][0]["payment_method"].as_object_mut().unwrap().remove("qr_code");
            if o.3 == "action_required" {
                v["status"] = json!("processing");
                v["status_detail"] = json!("in_process");
            }
        }
        v
    };
    d.pedidos.push((format!("{} {}", p.method, p.uri.path()), corpo.clone()));
    let cabeca = |k: &str| p.headers.get(k).map(|v| v.to_str().unwrap().to_owned()).unwrap_or_default();
    if cabeca("authorization") != format!("Bearer {}", d.chave) || (p.method == "GET" && d.nao_le) {
        return (StatusCode::UNAUTHORIZED, "{}").into_response();
    }
    if let Some((s, t)) = d.recusa {
        return (StatusCode::from_u16(s).unwrap(), t).into_response();
    }
    let resto = p.uri.path().strip_prefix("/v1/orders").unwrap().trim_start_matches('/').to_owned();
    if resto.is_empty() {
        assert_eq!(p.method, "POST");
        let marca = corpo["external_reference"].as_str().unwrap().to_owned();
        assert!(marca.len() <= 64 && marca.bytes().all(|b| b.is_ascii_alphanumeric()));
        assert_eq!(cabeca("x-idempotency-key"), marca);
        let paga = &corpo["transactions"]["payments"][0];
        assert_eq!(paga["amount"], corpo["total_amount"]);
        assert_eq!(paga["payment_method"], json!({ "id": "pix", "type": "bank_transfer" }));
        if let Some(o) = d.ordens.iter().find(|o| o.1 == marca) {
            return (StatusCode::CREATED, Json(ordem(o))).into_response();
        }
        let n = format!("ORD{}", d.ordens.len());
        d.ordens.push((
            n,
            marca,
            corpo["total_amount"].as_str().unwrap().to_owned(),
            "action_required".into(),
        ));
        return (StatusCode::CREATED, Json(ordem(d.ordens.last().unwrap()))).into_response();
    }
    let (n, fim) = resto.split_once('/').unwrap_or((&resto, ""));
    let Some(o) = d.ordens.iter_mut().find(|o| o.0 == n) else {
        return (StatusCode::NOT_FOUND, "{}").into_response();
    };
    if fim == "cancel" {
        assert!(!cabeca("x-idempotency-key").is_empty());
        if o.3 != "action_required" {
            return (StatusCode::CONFLICT, r#"{"code":"cannot_cancel_order"}"#).into_response();
        }
        o.3 = "canceled".into();
    }
    Json(ordem(o)).into_response()
}

/// O padrão do Banco Central, com a cobrança criada lá.
async fn padrao(d: Arc<Mutex<Dentro>>, r: Request) -> Response {
    let (p, corpo) = r.into_parts();
    let corpo = axum::body::to_bytes(corpo, 1 << 20).await.unwrap();
    let mut d = d.lock().unwrap();
    if p.uri.path() == "/entra" {
        assert!(String::from_utf8_lossy(&corpo).contains("scope=cob.write+cob.read+pix.read"));
        return Json(json!({ "access_token": "passe", "expires_in": 3600 })).into_response();
    }
    let corpo: Value = if corpo.is_empty() { Value::Null } else { serde_json::from_slice(&corpo).unwrap() };
    d.pedidos.push((format!("{} {}", p.method, p.uri.path()), corpo.clone()));
    if let Some((s, t)) = d.recusa {
        return (StatusCode::from_u16(s).unwrap(), t).into_response();
    }
    if let Some(n) = p.uri.path().strip_prefix("/v2/cob/") {
        assert!((26..=35).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric()), "{n}");
        if p.method == "PUT" {
            assert_eq!(corpo["chave"], "caixa@lumiar.exemplo");
            d.ordens.push((
                n.to_owned(),
                n.to_owned(),
                corpo["valor"]["original"].as_str().unwrap().into(),
                "ATIVA".into(),
            ));
        }
        let o = d.ordens.iter_mut().find(|o| o.0 == n).unwrap();
        if p.method == "PATCH" {
            corpo["status"].as_str().unwrap().clone_into(&mut o.3);
        }
        // Este banco não manda o copia e cola: só o lugar da cobrança.
        return Json(json!({ "txid": n, "status": o.3, "location": format!("banco.exemplo/qr/{n}") }))
            .into_response();
    }
    let agora =
        time::OffsetDateTime::now_utc().format(&time::format_description::well_known::Rfc3339).unwrap();
    let pix: Vec<Value> = d
        .ordens
        .iter()
        .filter(|o| o.3 == "CONCLUIDA")
        .map(|o| json!({ "endToEndId": format!("E{}", &o.0[..20]), "txId": o.1, "valor": o.2, "horario": agora }))
        .collect();
    Json(json!({ "parametros": { "paginacao": { "paginaAtual": 0, "quantidadeDePaginas": 1 } }, "pix": pix }))
        .into_response()
}

async fn sobe(proprio: bool) -> Falso {
    let d = Arc::new(Mutex::new(Dentro { chave: "APP_USR-chave-da-casa", ..Dentro::default() }));
    let porta = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", porta.local_addr().unwrap());
    let la = d.clone();
    let rotas = Router::new().fallback(move |r: Request| {
        let la = la.clone();
        async move { if proprio { mercado_pago(la, r).await } else { padrao(la, r).await } }
    });
    tokio::spawn(async move { axum::serve(porta, rotas).await.unwrap() });
    Falso { base, d }
}

impl Falso {
    fn liga(&self, versao: i32) -> Value {
        json!({ "versao": versao, "banco": "mercado_pago", "endereco": self.base, "segredo": "APP_USR-chave-da-casa",
            "email": "caixa@lumiar.exemplo", "pin": apoio::PIN })
    }
    fn como(&self, marca: &Value) -> String {
        let marca = marca.as_str().unwrap();
        self.d.lock().unwrap().ordens.iter().find(|o| o.1 == marca).unwrap().3.clone()
    }
    fn paga(&self, marca: &Value, como: &str) {
        let marca = marca.as_str().unwrap();
        como.clone_into(&mut self.d.lock().unwrap().ordens.iter_mut().find(|o| o.1 == marca).unwrap().3);
    }
    fn criadas(&self) -> usize {
        self.d.lock().unwrap().ordens.len()
    }
}

async fn com_chave(dono: PgPool) -> Palco {
    let p = palco(dono).await;
    let chave = json!({ "versao": 0, "tipo": "email", "chave": "caixa@lumiar.exemplo", "nome": "Lumiar", "cidade": "Sao Paulo", "pin": apoio::PIN });
    p.certo(Gerencia, "PUT", "/pix", chave).await;
    p
}
async fn ligada(dono: PgPool) -> (Palco, Falso) {
    let (p, b) = (com_chave(dono).await, sobe(true).await);
    let r = p.certo(Gerencia, "PUT", "/pix/banco", b.liga(0)).await;
    assert_eq!(
        (&r["estado"], &r["mostra"]["cria"], &r["mostra"]["nome"]),
        (&json!("certa"), &json!(true), &json!("Mercado Pago"))
    );
    (p, b)
}
async fn volta(p: &Palco) {
    p.sql("update pix_codigos set proxima_em = now()").await;
    pergunta(p).await;
}
fn recebe(forma: &str) -> Value {
    json!({ "versao": 1, "forma": forma })
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_codigo_nasce_no_banco_e_fecha_a_conta(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    assert_eq!((b.criadas(), &*b.d.lock().unwrap().ordens[0].3), (1, "canceled"), "a prova não fica aberta");
    let (l, outra) = (conta(&p, 40_000).await, conta(&p, 40_000).await);
    let k = codigo(&p, &l).await;
    assert_eq!((&k["sozinho"], &k["valor"], &k["porque"]), (&json!(true), &json!(40_000), &Value::Null));
    assert!(k["codigo"].as_str().unwrap().starts_with(COPIA), "{k}");
    assert_eq!(codigo(&p, &l).await["marca"], k["marca"], "abrir de novo mostra o mesmo");
    assert_eq!(b.criadas(), 2);
    // Do paciente não vai nada.
    let foi = b.d.lock().unwrap().pedidos.iter().rfind(|x| x.0 == "POST /v1/orders").unwrap().1.clone();
    assert_eq!(
        (&foi["total_amount"], &foi["payer"]),
        (&json!("400.00"), &json!({ "email": "caixa@lumiar.exemplo" }))
    );
    assert_eq!(foi["description"], "Pagamento para Lumiar");

    volta(&p).await;
    assert_eq!(como_esta(&p, &l).await["situacao"], "previsto", "ninguém pagou ainda");
    b.paga(&k["marca"], "processed");
    volta(&p).await;
    let v = como_esta(&p, &l).await;
    assert_eq!(
        (&v["situacao"], &v["forma"], &v["pelo_banco"]),
        (&json!("confirmado"), &json!("pix"), &json!(true))
    );
    assert_eq!(como_esta(&p, &outra).await["situacao"], "previsto");
    assert_eq!(p.conta("select count(*) from pix_codigos where situacao = 'fechado'").await, 1);
    volta(&p).await;
    assert_eq!(p.conta("select count(*) from pix_entrou").await, 1, "uma vez só");
    p.vizinho("GET", &rota("/caixa/{}/pix", &outra), Value::Null).await;
    // Este banco não conta o Pix que veio direto pela chave, e a tela sabe. O que caiu pelo código aparece.
    let r = p.certo(Financeiro, "GET", "/pix/ultimos", Value::Null).await;
    assert_eq!((&r["nao_conta"], r["itens"].as_array().unwrap().len()), (&json!(true), 1));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn paga_de_outro_jeito_o_codigo_morre_no_banco(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    let (l, mudou) = (conta(&p, 20_000).await, conta(&p, 10_000).await);
    let (k, m) = (codigo(&p, &l).await["marca"].clone(), codigo(&p, &mudou).await["marca"].clone());
    p.sql("update pix_codigos set proxima_em = now() + interval '1 hour'").await;
    p.sql("update pix_banco set proxima_em = now() + interval '1 hour'").await;
    p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &l), recebe("dinheiro")).await;
    // Sem esperar a hora: a próxima pergunta já é agora.
    assert_eq!(financeiro::pergunta_uma_vez(&p.b.app).await.unwrap(), 1);
    assert_eq!((&*b.como(&k), &*b.como(&m)), ("canceled", "action_required"));

    p.sql("update lancamentos set valor = 12000 where valor = 10000").await;
    let novo = codigo(&p, &mudou).await;
    assert_eq!((&novo["valor"], novo["marca"] == m), (&json!(12_000), false));
    pergunta(&p).await;
    assert_eq!((&*b.como(&m), &*b.como(&novo["marca"])), ("canceled", "action_required"));

    // Pagou nos dois ao mesmo tempo: o banco não cancela o que já entrou, e uma pessoa resolve.
    p.sql("update pix_codigos set proxima_em = now() + interval '1 hour'").await;
    b.paga(&novo["marca"], "processed");
    p.certo(
        Financeiro,
        "POST",
        &rota("/caixa/{}/confirmar", &mudou),
        json!({ "versao": 1, "forma": "dinheiro" }),
    )
    .await;
    pergunta(&p).await;
    assert_eq!(
        p.conta("select count(*) from pix_entrou where situacao = 'conferir' and porque = 'ja_paga'").await,
        1
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn banco_que_nao_cria_nao_impede_de_receber(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    let l = conta(&p, 5_000).await;
    b.d.lock().unwrap().recusa = Some((503, "fora"));
    let k = codigo(&p, &l).await;
    assert_eq!((&k["sozinho"], &k["porque"]), (&json!(false), &json!("O Mercado Pago está fora do ar.")));
    assert!(k["codigo"].as_str().unwrap().contains("caixa@lumiar.exemplo"), "o da chave da clínica: {k}");
    // Voltou: não insiste na hora, e depois nasce com o mesmo número.
    b.d.lock().unwrap().recusa = None;
    assert_eq!((codigo(&p, &l).await["sozinho"].clone(), b.criadas()), (json!(false), 1));
    p.sql("update pix_codigos set falhou_em = now() - interval '1 minute'").await;
    assert_eq!(codigo(&p, &l).await["sozinho"], true);
    assert_eq!(p.conta("select count(*) from pix_codigos").await, 1);

    // Recusou a cobrança em si: a próxima tentativa vai com outro número.
    let outra = conta(&p, 6_000).await;
    b.d.lock().unwrap().recusa = Some((400, "{}"));
    assert_eq!(codigo(&p, &outra).await["sozinho"], false);
    b.d.lock().unwrap().recusa = None;
    p.sql("update pix_codigos set falhou_em = now() - interval '1 minute' where falhou_em is not null").await;
    assert_eq!(codigo(&p, &outra).await["sozinho"], true);
    assert_eq!(
        p.conta("select count(*) from pix_codigos where valor = 6000 and situacao = 'fechado'").await,
        1
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ligar_prova_antes_e_trocar_nao_mistura_chaves(dono: PgPool) {
    let (p, b) = (com_chave(dono).await, sobe(true).await);
    let com = |k: &str, v: Value| {
        let mut c = b.liga(0);
        c[k] = v;
        c
    };
    for (k, v, codigo) in [
        ("banco", json!("banco-que-nao-ha"), "falta_banco"),
        ("segredo", json!(""), "falta_banco"),
        ("email", json!("sem arroba"), "falta_banco"),
    ] {
        assert_eq!(p.erro(Gerencia, "PUT", "/pix/banco", com(k, v)).await, e(422, codigo), "{k}");
    }
    let errada = com("segredo", json!("APP_USR-outra"));
    assert_eq!(p.erro(Gerencia, "PUT", "/pix/banco", errada).await, e(409, "banco_recusou"));
    b.d.lock().unwrap().nao_le = true;
    let r = p.pede(Gerencia, "PUT", "/pix/banco", b.liga(0)).await.1;
    assert!(r.to_string().contains("conta de teste"), "cria e não lê: {r}");
    b.d.lock().unwrap().nao_le = false;
    b.d.lock().unwrap().recusa = Some((400, r#"{"errors":[{"code":"invalid_email_for_sandbox"}]}"#));
    let r = p.pede(Gerencia, "PUT", "/pix/banco", b.liga(0)).await.1;
    assert!(r.to_string().contains("e-mail"), "{r}");
    // O e-mail da própria conta dele: não é a chave que está errada.
    b.d.lock().unwrap().recusa = Some((403, r#"{"message":"Payer email forbidden"}"#));
    let r = p.pede(Gerencia, "PUT", "/pix/banco", b.liga(0)).await.1;
    assert!(r.to_string().contains("e-mail"), "{r}");
    b.d.lock().unwrap().recusa = None;
    assert_eq!(p.conta("select count(*) from pix_banco").await, 0, "sem prova nada se guarda");

    let r = p.certo(Gerencia, "PUT", "/pix/banco", b.liga(0)).await;
    assert!(!r.to_string().contains("APP_USR"), "{r}");
    let k = codigo(&p, &conta(&p, 5_000).await).await["marca"].clone();
    // Trocou de banco sem mandar o segredo novo: o do Mercado Pago não vai para o outro.
    let outro = sobe(false).await;
    let mut c = json!({ "versao": 1, "banco": "outro", "endereco": format!("{}/v2", outro.base),
        "entrada": format!("{}/entra", outro.base), "identificacao": "casa", "pin": apoio::PIN });
    assert_eq!(p.erro(Gerencia, "PUT", "/pix/banco", c.clone()).await, e(422, "falta_banco"));
    assert_eq!(outro.criadas(), 0);
    c["segredo"] = json!("segredo-do-banco");
    assert_eq!(p.certo(Gerencia, "PUT", "/pix/banco", c).await["mostra"]["nome"], "Outro banco");
    assert_eq!(b.como(&k), "canceled", "o código do banco antigo não fica valendo");
    assert_eq!(p.conta("select count(*) from pix_codigos where situacao = 'aberto'").await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desligar_recebe_o_que_ja_entrou_e_cancela_o_resto(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    let (l, aberta) = (conta(&p, 5_000).await, conta(&p, 6_000).await);
    let (k, a) = (codigo(&p, &l).await["marca"].clone(), codigo(&p, &aberta).await["marca"].clone());
    b.paga(&k, "processed");
    p.certo(Gerencia, "POST", "/pix/banco/desligar", json!({ "versao": 1 })).await;
    assert_eq!(como_esta(&p, &l).await["pelo_banco"], true);
    assert_eq!(
        (&*b.como(&a), p.conta("select count(*) from pix_codigos where situacao <> 'fechado'").await),
        ("canceled", 0)
    );
    let r = codigo(&p, &aberta).await;
    assert_eq!(
        (&r["sozinho"], r["codigo"].as_str().unwrap().contains("caixa@lumiar.exemplo")),
        (&json!(false), true)
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn no_padrao_do_banco_central_o_codigo_tambem_nasce_la(dono: PgPool) {
    let (p, b) = (com_chave(dono).await, sobe(false).await);
    let liga = json!({ "versao": 0, "banco": "outro", "endereco": format!("{}/v2", b.base), "entrada": format!("{}/entra", b.base),
        "identificacao": "casa", "segredo": "segredo-do-banco", "pin": apoio::PIN });
    let r = p.certo(Gerencia, "PUT", "/pix/banco", liga).await;
    assert_eq!((&r["mostra"]["cria"], &r["mostra"]["lista"]), (&json!(true), &json!(true)));
    let (l, outra) = (conta(&p, 40_000).await, conta(&p, 7_000).await);
    let (k, o) = (codigo(&p, &l).await, codigo(&p, &outra).await["marca"].clone());
    let c = k["codigo"].as_str().unwrap();
    assert!(c.contains(&format!("banco.exemplo/qr/{}", k["marca"].as_str().unwrap())), "{c}");
    assert!(!c.contains("400.00"), "o valor mora no banco");
    b.paga(&k["marca"], "CONCLUIDA");
    p.certo(Recepcao, "POST", &rota("/caixa/{}/confirmar", &outra), recebe("dinheiro")).await;
    pergunta(&p).await;
    assert_eq!(como_esta(&p, &l).await["pelo_banco"], true);
    assert_eq!(b.como(&o), "REMOVIDA_PELO_USUARIO_RECEBEDOR");
    assert_eq!(p.conta("select count(*) from pix_codigos where situacao = 'aberto'").await, 0);
    assert!(Uuid::parse_str(k["marca"].as_str().unwrap()).is_ok());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn banco_que_aceita_e_entrega_o_codigo_depois(dono: PgPool) {
    let (p, b) = (com_chave(dono).await, sobe(true).await);
    let demora = |n: usize| b.d.lock().unwrap().demora = n;
    // Aceitou e lê, mas o código não veio: liga do mesmo jeito, e a tela conta.
    demora(99);
    let r = p.certo(Gerencia, "PUT", "/pix/banco", b.liga(0)).await;
    assert_eq!((&r["estado"], &r["mostra"]["cria"]), (&json!("certa"), &json!(true)));
    assert!(r["mostra"]["sem_codigo"].as_str().unwrap().contains("ainda não entregou"), "{r}");

    // Demorou pouco: quem pediu espera e já recebe o do banco.
    demora(2);
    let k = codigo(&p, &conta(&p, 3_000).await).await;
    assert_eq!((&k["sozinho"], &k["porque"]), (&json!(true), &Value::Null), "{k}");

    // Demorou muito: sai o da chave, e o do banco aparece quando fica pronto, sem criar outra cobrança.
    demora(99);
    let l = conta(&p, 7_000).await;
    let k = codigo(&p, &l).await;
    assert_eq!(k["sozinho"], false);
    assert!(k["porque"].as_str().unwrap().contains("ainda não entregou"), "{k}");
    assert!(k["codigo"].as_str().unwrap().contains("caixa@lumiar.exemplo"), "{k}");
    let criadas = b.criadas();
    assert_eq!(codigo(&p, &l).await["porque"], k["porque"], "não insiste na hora");
    volta(&p).await;
    demora(0);
    volta(&p).await;
    let k = codigo(&p, &l).await;
    assert_eq!((&k["sozinho"], b.criadas()), (&json!(true), criadas));
    assert!(k["codigo"].as_str().unwrap().starts_with(COPIA), "{k}");

    // Paga antes de o código aparecer aqui: a conta fecha igual.
    demora(99);
    let direto = conta(&p, 8_000).await;
    codigo(&p, &direto).await;
    let marca = json!(b.d.lock().unwrap().ordens.last().unwrap().1);
    b.paga(&marca, "processed");
    volta(&p).await;
    assert_eq!(como_esta(&p, &direto).await["situacao"], "confirmado");

    // Recebida em dinheiro enquanto o código não vinha: a cobrança morre lá também.
    let outra = conta(&p, 9_000).await;
    codigo(&p, &outra).await;
    let marca = json!(b.d.lock().unwrap().ordens.last().unwrap().1);
    p.sql("update pix_codigos set proxima_em = now() + interval '1 hour'").await;
    p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &outra), recebe("dinheiro")).await;
    pergunta(&p).await;
    assert_eq!(b.como(&marca), "canceled");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desfazer_o_lancamento_de_um_pix_que_ja_caiu(dono: PgPool) {
    let (p, b) = (com_chave(dono).await, sobe(true).await);
    p.certo(Gerencia, "PUT", "/pix/banco", b.liga(0)).await;
    let l = conta(&p, 100).await;
    let passo = p.b.passo(0).await;
    let k = codigo(&p, &l).await;
    b.paga(&k["marca"], "processed");
    volta(&p).await;
    assert_eq!(como_esta(&p, &l).await["situacao"], "confirmado");
    // Aparece em Últimos Pix com o valor e de quem é, só na clínica dela.
    let r = p.certo(Financeiro, "GET", "/pix/ultimos?dias=1", Value::Null).await;
    let i = &r["itens"][0];
    assert_eq!(
        (&r["nao_conta"], &i["valor"], &i["conta"]["id"]),
        (&json!(true), &json!(100), &l["id"]),
        "{r}"
    );
    assert_eq!((&i["conta"]["desfeita"], &i["conta"]["conferir"]), (&json!(false), &json!(false)));
    assert_eq!(p.b.pede(1, Gerencia, "GET", "/pix/ultimos", None).await.0, 409);
    // Pede PIN e motivo, diz que foi o banco e que o dinheiro não volta com o clique.
    let v = p.certo(Financeiro, "GET", &format!("/passos/{passo}/desfazer"), Value::Null).await;
    assert_eq!(v["pede"], json!({ "motivo": true, "pin": true }));
    assert!(v["junto"][0]["frase"].as_str().unwrap().ends_with("por Banco da clínica"), "{v}");
    assert!(
        v["fica"][0].as_str().unwrap().starts_with("O Pix de R$ 1,00 continua na conta da clínica"),
        "{v}"
    );
    assert!(p.b.volta(0, Financeiro, passo, "desfazer").await.0.is_success());
    volta(&p).await;
    assert_eq!(como_esta(&p, &l).await["situacao"], "cancelado", "o mesmo Pix não fecha outra vez");
    let r = p.certo(Financeiro, "GET", "/pix/ultimos?dias=1", Value::Null).await;
    assert_eq!(r["itens"][0]["conta"]["desfeita"], true, "o dinheiro ficou no banco, e a lista conta");
    let r = p.certo(Financeiro, "GET", "/pix/conferir", Value::Null).await;
    let x = r["itens"][0].clone();
    assert_eq!(
        (&x["porque"], &x["valor"], &x["lancamento_id"]),
        (&json!("desfeita"), &json!(100), &l["id"]),
        "{r}"
    );
    // Não vira saída: a conta fica cancelada. Quem desfez por engano refaz, e ela volta a contar.
    assert_eq!(p.conta("select count(*) from lancamentos where tipo = 'saida'").await, 0);
    let v = p.b.volta(0, Financeiro, passo, "refazer").await;
    assert!(v.0.is_success(), "{v:?}");
    let c = como_esta(&p, &l).await;
    assert_eq!((&c["situacao"], &c["forma"]), (&json!("confirmado"), &json!("pix")), "{c}");
    let r = p.certo(Financeiro, "GET", "/pix/conferir", Value::Null).await;
    assert_eq!(r["itens"], json!([]), "refeita, não há o que conferir");
    // Desfeita outra vez e devolvida pelo aplicativo do banco: alguém diz que já conferiu.
    assert!(p.b.volta(0, Financeiro, passo, "desfazer").await.0.is_success());
    let rota = format!("/pix/conferir/{}", x["id"].as_str().unwrap());
    p.barrados(&[Recepcao], "POST", &rota, json!({ "versao": x["versao"] })).await;
    p.certo(Financeiro, "POST", &rota, json!({ "versao": x["versao"] })).await;
    let r = p.certo(Financeiro, "GET", "/pix/conferir", Value::Null).await;
    assert_eq!(r["itens"], json!([]));
}
