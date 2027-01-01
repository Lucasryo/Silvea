#![allow(clippy::unwrap_used)]
//! O cupom do começo ao fim, a clínica que paga antes de entrar, e o que o site anuncia.

mod comum;

use apoio::Banca;
use axum::http::{StatusCode as S, header};
use comum::{banca, codigo, contrata, entra, stripe::Stripe};
use nucleo::{Cargo::Gerencia, Cargo::Recepcao, sessao::resume};
use serde_json::{Value, json};
use sqlx::PgPool;

const PRECOS: &str = "update planos set preco = case id when 'essencial' then 10000 when 'clinica' then 20000 else 30000 end, usuarios_ate = case id when 'essencial' then 100 when 'clinica' then 200 else 300 end";

/// Duas clínicas clientes, os planos com preço, a cobrança ligada e alguém no painel.
async fn cena(dono: PgPool) -> (Banca, Stripe, String) {
    let b = banca(dono).await;
    contrata(&b).await;
    roda(&b, PRECOS).await;
    let s = Stripe::liga().await;
    s.guarda(&b).await;
    let t = entra(&b).await;
    (b, s, t)
}
async fn roda(b: &Banca, sql: &'static str) {
    sqlx::query(sql).execute(&b.dono).await.unwrap();
}
async fn painel(b: &Banca, t: &str, metodo: &str, rota: &str, c: Option<Value>) -> (S, Value) {
    let (st, _, v) = b.pede_cru("painel", Some(t), metodo, rota, c).await;
    (st, v)
}
async fn cupom(b: &Banca, t: &str, c: Value) -> Value {
    let (st, v) = painel(b, t, "POST", "/plataforma/cupons", Some(c)).await;
    assert_eq!(st, S::CREATED, "{v}");
    v
}
async fn digita(b: &Banca, n: usize, codigo: &str) -> (S, Value) {
    b.pede(n, Gerencia, "POST", "/assinatura/cupom", Some(json!({ "codigo": codigo }))).await
}
async fn le(b: &Banca, n: usize) -> Value {
    b.pede(n, Gerencia, "GET", "/assinatura", None).await.1
}
fn do_plano<'a>(v: &'a Value, id: &str) -> &'a Value {
    v["planos"].as_array().unwrap().iter().find(|p| p["id"] == id).unwrap()
}
async fn abre(b: &Banca, n: usize, plano: &str) -> String {
    let c = json!({ "plano": plano, "termos": le(b, n).await["termos"]["versao"] });
    let (st, v) = b.pede(n, Gerencia, "POST", "/assinatura/pagar", Some(c)).await;
    assert_eq!(st, S::OK, "{v}");
    v["ir"].as_str().unwrap().rsplit('/').next().unwrap().to_owned()
}
async fn confere(b: &Banca) {
    roda(b, "update assinaturas set proxima_em = now()").await;
    plataforma::cobra_ja(&b.app).await.unwrap();
}
type NoContrato = (String, Option<i64>, Option<String>, bool);
async fn contrato(b: &Banca, n: usize) -> NoContrato {
    sqlx::query_as("select plano_id, desconto, desconto_motivo, desconto_ate is not null from contratos where clinica_id = $1")
        .bind(b.casas[n].id)
        .fetch_one(&b.dono)
        .await
        .unwrap()
}
async fn historico(b: &Banca, acao: &str) -> i64 {
    sqlx::query_scalar("select count(*) from plataforma_historico where acao = $1")
        .bind(acao)
        .fetch_one(&b.dono)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn do_codigo_ao_valor_cheio_que_volta_sozinho(dono: PgPool) {
    let (b, s, t) = cena(dono).await;
    let c = cupom(&b, &t, json!({ "codigo": "volta-20", "por_cento": 20, "meses": 2 })).await;
    assert_eq!((&c["codigo"], &c["estado"]), (&json!("VOLTA20"), &json!("vale")));

    assert_eq!(do_plano(&le(&b, 0).await, "clinica")["desconto"], Value::Null);
    let (st, v) = digita(&b, 0, " volta 20 ").await;
    assert_eq!(st, S::OK, "{v}");
    let p = do_plano(&v, "clinica");
    assert_eq!((&p["valor"], &p["cheio"]), (&json!(16_000), &json!(20_000)));
    assert_eq!(p["desconto"], json!({ "vezes": 2, "do_cupom": true }));
    // A vizinha não ganhou nada, e a recepção não mexe nisto.
    assert_eq!(le(&b, 1).await["cupom"], Value::Null);
    let (st, _) =
        b.pede(0, Recepcao, "POST", "/assinatura/cupom", Some(json!({ "codigo": "VOLTA20" }))).await;
    assert_eq!(st, S::FORBIDDEN);
    assert_eq!(b.pede(0, Recepcao, "DELETE", "/assinatura/cupom", None).await.0, S::FORBIDDEN);

    let pagina = abre(&b, 0, "clinica").await;
    let foi = s.chegou().into_iter().rfind(|c| c.caminho == "/v1/checkout/sessions").unwrap();
    assert_eq!(foi.campo("line_items[0][price_data][unit_amount]"), Some("16000"));
    assert_eq!(
        foi.campo("custom_text[submit][message]"),
        Some("Este valor vale nas 2 primeiras cobranças. Depois, R$ 200 por mês.")
    );
    let a = s.paga(&pagina);
    confere(&b).await;
    let espera = ("clinica".to_owned(), Some(4_000), Some("Cupom VOLTA20".to_owned()), true);
    assert_eq!(contrato(&b, 0).await, espera);
    let v = le(&b, 0).await;
    assert_eq!(
        (&v["assinatura"]["valor"], &v["assinatura"]["volta"]["valor"]),
        (&json!(16_000), &json!(20_000))
    );
    assert!(v["assinatura"]["devolve_ate"].is_string(), "sete dias para desistir");
    assert_eq!(v["cupom"], Value::Null, "já virou desconto");
    // No painel, o contrato e o que se cobra batem: ninguém precisa mexer.
    let (_, l) = painel(&b, &t, "GET", "/plataforma/assinaturas", None).await;
    assert_eq!(l["itens"][0]["valor"], l["itens"][0]["valor_contrato"], "{l}");
    let (_, l) = painel(&b, &t, "GET", "/plataforma/cupons", None).await;
    let c = &l["itens"][0];
    assert_eq!((&c["digitaram"], &c["assinaram"]), (&json!(1), &json!(1)));
    assert!(c["clinicas"][0]["usado_em"].is_string());
    // Uma linha de receita só: a clínica entrou pagando o preço com desconto.
    let linhas: Vec<i64> =
        sqlx::query_scalar("select para from plataforma_receita where clinica_id = $1 order by n")
            .bind(b.casas[0].id)
            .fetch_all(&b.dono)
            .await
            .unwrap();
    assert_eq!(linhas.last(), Some(&16_000));

    // A segunda cobrança ainda sai com desconto, e a terceira já sai cheia, sem ninguém tocar em nada.
    s.avanca_mes(&a);
    confere(&b).await;
    confere(&b).await;
    let v = le(&b, 0).await;
    assert_eq!((&v["assinatura"]["valor"], &v["assinatura"]["volta"]), (&json!(20_000), &Value::Null));
    s.avanca_mes(&a);
    confere(&b).await;
    let pagas: Vec<i64> =
        sqlx::query_scalar("select valor from assinatura_faturas where clinica_id = $1 order by de")
            .bind(b.casas[0].id)
            .fetch_all(&b.dono)
            .await
            .unwrap();
    assert_eq!(pagas, [16_000, 16_000, 20_000]);
    assert_eq!(historico(&b, "acabou_desconto").await, 1);
    let (_, l) = painel(&b, &t, "GET", "/plataforma/assinaturas", None).await;
    assert_eq!(l["itens"][0]["valor"], l["itens"][0]["valor_contrato"], "{l}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desconto_que_alguem_esticou_nao_acaba(dono: PgPool) {
    let (b, s, t) = cena(dono).await;
    cupom(&b, &t, json!({ "codigo": "UMMES", "valor": 1000, "meses": 1 })).await;
    digita(&b, 0, "UMMES").await;
    // Lá fora parou logo depois de pagar: a volta espera, e nada se perde.
    let pagina = abre(&b, 0, "essencial").await;
    s.paga(&pagina);
    roda(&b, "update assinaturas set proxima_em = now()").await;
    plataforma::cobra_ja(&b.app).await.unwrap();
    roda(&b, "update contratos set desconto_ate = desconto_ate + 300 where desconto is not null").await;
    confere(&b).await;
    let v = le(&b, 0).await;
    assert_eq!(
        (&v["assinatura"]["valor"], &v["assinatura"]["volta"]["valor"]),
        (&json!(9_000), &json!(10_000))
    );
    assert_eq!(historico(&b, "acabou_desconto").await, 0);
    // Tirou no contrato: acabou.
    roda(&b, "update contratos set desconto = null, desconto_ate = null, desconto_motivo = null").await;
    roda(&b, "update assinaturas set volta_em = current_date").await;
    s.fora_do_ar(true);
    confere(&b).await;
    assert_eq!(le(&b, 0).await["assinatura"]["valor"], 9_000);
    s.fora_do_ar(false);
    confere(&b).await;
    assert_eq!(le(&b, 0).await["assinatura"]["valor"], 10_000);
    assert_eq!(historico(&b, "acabou_desconto").await, 1);
}
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_um_no_seu_limite(dono: PgPool) {
    let (b, s, t) = cena(dono).await;
    for (c, erro) in [
        (json!({ "codigo": "X", "por_cento": 10, "meses": 1 }), "codigo_invalido"),
        (json!({ "codigo": "ABC", "por_cento": 91, "meses": 1 }), "desconto_invalido"),
        (json!({ "codigo": "ABC", "por_cento": 10, "valor": 10, "meses": 1 }), "desconto_invalido"),
        (json!({ "codigo": "ABC", "por_cento": 10, "meses": 37 }), "meses_invalidos"),
        (json!({ "codigo": "ABC", "por_cento": 10, "meses": 1, "vale_ate": "2020-01-01" }), "dia_invalido"),
        (json!({ "codigo": "ABC", "por_cento": 10, "meses": 1, "usos_ate": 0 }), "numero_invalido"),
    ] {
        let (st, v) = painel(&b, &t, "POST", "/plataforma/cupons", Some(c)).await;
        assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, erro), "{v}");
    }
    let c = cupom(&b, &t, json!({ "codigo": "UNICO", "valor": 15_000, "meses": 3, "usos_ate": 1 })).await;
    let de_novo = json!({ "codigo": "unico", "valor": 1, "meses": 3 });
    let (st, v) = painel(&b, &t, "POST", "/plataforma/cupons", Some(de_novo)).await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "codigo_repetido"));

    // Quem digita guarda o lugar. Maior que o preço do Essencial, ali ele não aparece.
    let (_, v) = digita(&b, 0, "UNICO").await;
    assert_eq!(
        (&do_plano(&v, "essencial")["desconto"], &do_plano(&v, "clinica")["valor"]),
        (&Value::Null, &json!(5_000))
    );
    let (st, v) = digita(&b, 1, "UNICO").await;
    assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "cupom_nao_vale"));
    assert_eq!(b.pede(0, Gerencia, "DELETE", "/assinatura/cupom", None).await.1["cupom"], Value::Null);
    assert_eq!(digita(&b, 1, "UNICO").await.0, S::OK, "o lugar voltou");

    // Parado, ninguém mais digita, e quem já tinha continua.
    let muda = |versao: &Value, parado: bool| json!({ "versao": versao, "vale_ate": null, "usos_ate": 5, "parado": parado });
    let rota = format!("/plataforma/cupons/{}", c["id"].as_str().unwrap());
    let (st, p) = painel(&b, &t, "PUT", &rota, Some(muda(&c["versao"], true))).await;
    assert_eq!((st, &p["estado"]), (S::OK, &json!("parado")));
    assert_eq!(
        painel(&b, &t, "PUT", &rota, Some(muda(&c["versao"], false))).await.0,
        S::CONFLICT,
        "versão velha"
    );
    assert_eq!(codigo(&digita(&b, 0, "UNICO").await.1), "cupom_nao_vale");
    let pagina = abre(&b, 1, "clinica").await;
    // Tirou o cupom com a página aberta e pagou assim mesmo: vale o que ela leu lá.
    b.pede(1, Gerencia, "DELETE", "/assinatura/cupom", None).await;
    s.paga(&pagina);
    confere(&b).await;
    assert_eq!(contrato(&b, 1).await.1, Some(15_000));
    let (st, v) = digita(&b, 1, "UNICO").await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "ja_assina"));
    // O desconto que alguém deu não soma com o cupom.
    painel(&b, &t, "PUT", &rota, Some(muda(&p["versao"], false))).await;
    digita(&b, 0, "UNICO").await;
    roda(&b, "update contratos set desconto = 700, desconto_ate = current_date + 90, desconto_motivo = 'Combinado' where desconto is null").await;
    let v = le(&b, 0).await;
    assert_eq!(do_plano(&v, "essencial")["valor"], 9_300);
    assert_eq!(do_plano(&v, "essencial")["desconto"]["do_cupom"], false);
    // Adivinhar código cansa.
    let mut ultimo = S::OK;
    for _ in 0..22 {
        ultimo = digita(&b, 0, "NAOEXISTE").await.0;
    }
    assert_eq!(ultimo, S::TOO_MANY_REQUESTS);
}

async fn fora(b: &Banca, rota: &str, c: Value) -> (S, Value) {
    let (st, _, v) = b.pede_cru("abrir", None, "POST", rota, Some(c)).await;
    (st, v)
}
fn acha_a_conta(sal: &Value) -> u64 {
    let sal = sal.as_str().unwrap();
    (0u64..)
        .find(|n| {
            let r = resume(&format!("{sal}:{n}"));
            r[0] == 0 && r[1] == 0
        })
        .unwrap()
}

/// Alguém pede para entrar e o painel aprova: o convite que sai daí.
async fn aprovado(b: &Banca, t: &str, sem_cobrar: bool) -> Value {
    roda(b, "update abertura_porta set areas = '{nutricao}'").await;
    let v = fora(b, "/abertura/comeco", json!({})).await.1;
    let n = acha_a_conta(&v["enigma"]["sal"]);
    let p = json!({ "visita": v["visita"], "nome": "Lia Prado", "telefone": "(11) 90000-0000", "clinica": "Horta Dois", "area": "nutricao", "conta": n });
    assert_eq!(fora(b, "/abertura/pedido", p).await.0, S::ACCEPTED);
    let (_, v) = painel(b, t, "GET", "/plataforma/abertura", None).await;
    let rota = format!("/plataforma/abertura/pedidos/{}/aprovar", v["pedidos"][0]["id"].as_str().unwrap());
    if sem_cobrar {
        let (st, r) = painel(b, t, "POST", &rota, Some(json!({}))).await;
        assert_eq!(
            (st, codigo(&r)),
            (S::CONFLICT, "aprova_sem_cobrar"),
            "de graça, só com quem aprova sabendo"
        );
    }
    let (st, c) = painel(b, t, "POST", &rota, Some(json!({ "sem_cobrar": sem_cobrar }))).await;
    assert_eq!(st, S::CREATED, "{c}");
    c
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn compra_no_site_paga_e_so_entao_usa(dono: PgPool) {
    let (b, s, t) = cena(dono).await;
    cupom(&b, &t, json!({ "codigo": "BEMVINDO", "por_cento": 50, "meses": 3 })).await;
    let (_, v) = painel(&b, &t, "GET", "/plataforma/abertura", None).await;
    assert_eq!(v["porta"]["teste_dias"], 0, "sem teste é o padrão");
    let porta = json!({ "porta": "aberta", "plano": "essencial", "teste_dias": 0, "por_dia": 10, "versao": v["porta"]["versao"] });
    assert_eq!(painel(&b, &t, "PUT", "/plataforma/abertura/porta", Some(porta)).await.0, S::NO_CONTENT);

    // Sem como pagar, ninguém entra sozinho: a pessoa deixa o contato.
    roda(&b, "update plataforma_provedores set ligado = false").await;
    assert_eq!(fora(&b, "/abertura/comeco", json!({})).await.1["porta"], "fila");
    // Aprovado assim, a cobrança é combinada à parte; com como pagar, o convite cobra antes de entrar.
    assert_eq!(aprovado(&b, &t, true).await["teste_dias"], Value::Null);
    roda(&b, "update plataforma_provedores set ligado = true where id = 'cobranca'").await;
    assert_eq!(aprovado(&b, &t, false).await["teste_dias"], 0);

    let (_, v) = fora(&b, "/abertura/comeco", json!({})).await;
    assert_eq!(
        (&v["porta"], &v["teste_dias"], &v["planos"][1]["preco"]),
        (&json!("aberta"), &json!(0), &json!(20_000))
    );
    let visita = v["visita"].clone();
    let ve = |c: &str| json!({ "visita": visita, "codigo": c });
    let (st, c) = fora(&b, "/abertura/cupom", ve("bemvindo")).await;
    assert_eq!((st, &c["precos"]["clinica"], &c["meses"]), (S::OK, &json!(10_000), &json!(3)), "{c}");
    assert_eq!(codigo(&fora(&b, "/abertura/cupom", ve("NADA")).await.1), "cupom_nao_vale");

    let termos = v_termos(&b).await;
    let ficha = |cupom: &str| {
        json!({
            "visita": visita, "area": "nutricao", "jeito": "sozinho", "plano": "clinica", "nome": "Clínica Quintal Verde",
            "slug": "quintal-verde", "pessoa": "Lia Prado", "atende": true, "registro": { "conselho": "CRN", "numero": "12345", "uf": "SP" },
            "email": "lia@quintal.exemplo", "senha": "uma frase bem comprida", "pin": "4815", "termos": termos, "cupom": cupom,
            "conta": acha_a_conta(&v["enigma"]["sal"]),
        })
    };
    let (st, r) = fora(&b, "/abertura/criar", ficha("NADA")).await;
    assert_eq!((st, codigo(&r)), (S::UNPROCESSABLE_ENTITY, "cupom_nao_vale"), "a clínica nem nasce");
    let (st, r) = fora(&b, "/abertura/criar", ficha("bemvindo")).await;
    assert_eq!(st, S::CREATED, "{r}");
    let (_, h, _) = b
        .pede_cru("quintal-verde", None, "POST", "/entrar/chegada", Some(json!({ "passe": r["passe"] })))
        .await;
    let cookie = h[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_owned();
    let dentro = async |metodo: &'static str, rota: &'static str, c: Option<Value>| {
        let (st, _, v) = b.pede_cru("quintal-verde", Some(&cookie), metodo, rota, c).await;
        (st, v)
    };
    let (_, eu) = dentro("GET", "/eu", None).await;
    assert_eq!((&eu["a_pagar"], &eu["clinica"]["suspensa"]), (&json!(true), &json!(true)), "{eu}");
    // O painel vê onde parou, e tem por onde chamar.
    let (_, p) = painel(&b, &t, "GET", "/plataforma/abertura", None).await;
    let x = &p["funil"]["visitas"][0];
    assert_eq!(
        (&x["a_pagar"], &x["email"], &x["pessoa"]),
        (&json!(true), &json!("lia@quintal.exemplo"), &json!("Lia Prado"))
    );
    assert_eq!((&p["funil"]["criou"], &p["funil"]["aberta"]), (&json!(1), &json!(0)));
    let (st, r) = dentro("POST", "/teste/visto", None).await;
    assert_eq!((st, codigo(&r)), (S::CONFLICT, "clinica_suspensa"), "sem pagar não se usa");
    let (_, a) = dentro("GET", "/assinatura", None).await;
    assert_eq!(
        (&a["a_pagar"], &a["comeca_em"], &a["cupom"]["codigo"]),
        (&json!(true), &Value::Null, &json!("BEMVINDO"))
    );
    assert_eq!(do_plano(&a, "clinica")["valor"], 10_000);
    comum::diz_da_nota(&b).await;
    let (st, r) =
        dentro("POST", "/assinatura/pagar", Some(json!({ "plano": "clinica", "termos": termos }))).await;
    assert_eq!(st, S::OK, "{r}");
    s.paga(r["ir"].as_str().unwrap().rsplit('/').next().unwrap());
    // A pessoa volta para a tela, que pergunta na hora.
    let (_, a) = dentro("POST", "/assinatura/conferir", None).await;
    assert_eq!(
        (&a["a_pagar"], &a["so_leitura"], &a["assinatura"]["situacao"]),
        (&json!(false), &json!(false), &json!("ativa"))
    );
    let (_, eu) = dentro("GET", "/eu", None).await;
    assert_eq!((&eu["a_pagar"], &eu["clinica"]["suspensa"]), (&json!(false), &json!(false)));
    assert_eq!(dentro("POST", "/teste/visto", None).await.0, S::NO_CONTENT, "pagou, usa");
    let (_, p) = painel(&b, &t, "GET", "/plataforma/abertura", None).await;
    assert_eq!((&p["funil"]["aberta"], &p["funil"]["visitas"][0]["a_pagar"]), (&json!(1), &json!(false)));
    // As outras clínicas não têm nada a pagar para entrar.
    assert_eq!(b.pede(0, Gerencia, "GET", "/eu", None).await.1["a_pagar"], false);
}
async fn v_termos(b: &Banca) -> Value {
    b.pede_cru("abrir", None, "GET", "/abertura/termos", None).await.2["versao"].clone()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_site_anuncia_so_o_que_vale(dono: PgPool) {
    let (b, _s, t) = cena(dono).await;
    let site = async || {
        // Cada servidor guarda a resposta uns segundos: aqui, um novo a cada vez.
        let r = plataforma::rota_da_oferta(plataforma::Vitrine::nova(&b.app)).with_state(b.app.clone());
        let p = axum::http::Request::get("/oferta").body(axum::body::Body::empty()).unwrap();
        let r = tower::ServiceExt::oneshot(r, p).await.unwrap();
        assert_eq!(r.headers()[header::CACHE_CONTROL], "public, max-age=60");
        let c = axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap();
        serde_json::from_slice::<Value>(&c).unwrap()
    };
    let v = site().await;
    assert_eq!((&v["aberta"], &v["faixa"], &v["entrada"]), (&json!(false), &Value::Null, &Value::Null));
    assert_eq!(
        v["planos"][0],
        json!({ "id": "essencial", "nome": "Essencial", "ate": 100, "preco": 10_000 })
    );

    let c = cupom(&b, &t, json!({ "codigo": "ANONOVO", "por_cento": 30, "meses": 6 })).await;
    let muda = |versao: i32, ligado: bool, cupom: &Value, ate: Option<&str>| {
        json!({ "versao": versao, "ligado": ligado, "titulo": "Ano novo, clínica nova", "texto": "", "botao": "Aproveitar",
            "cupom_id": cupom, "de": null, "ate": ate })
    };
    let (st, r) =
        painel(&b, &t, "PUT", "/plataforma/banners/faixa", Some(muda(1, true, &c["id"], None))).await;
    assert_eq!((st, &r["estado"]), (S::OK, &json!("no_ar")), "{r}");
    let (st, r) = painel(
        &b,
        &t,
        "PUT",
        "/plataforma/banners/entrada",
        Some(muda(1, true, &Value::Null, Some("2020-01-01"))),
    )
    .await;
    assert_eq!((st, &r["estado"]), (S::OK, &json!("acabou")));
    assert_eq!(
        painel(&b, &t, "PUT", "/plataforma/banners/teto", Some(muda(1, true, &Value::Null, None))).await.0,
        S::NOT_FOUND
    );
    assert_eq!(
        painel(&b, &t, "PUT", "/plataforma/banners/faixa", Some(muda(1, true, &c["id"], None))).await.0,
        S::CONFLICT
    );
    let v = site().await;
    assert_eq!(v["entrada"], Value::Null);
    assert_eq!(
        v["faixa"],
        json!({ "titulo": "Ano novo, clínica nova", "texto": null, "botao": "Aproveitar", "ate": null,
            "cupom": { "codigo": "ANONOVO", "por_cento": 30, "valor": null, "meses": 6,
                "precos": { "essencial": 7_000, "clinica": 14_000, "rede": 21_000 } } })
    );
    // Parou o cupom, o anúncio sai junto, e o painel diz por quê.
    roda(&b, "update cupons set cortado_em = now()").await;
    assert_eq!(site().await["faixa"], Value::Null);
    let (_, l) = painel(&b, &t, "GET", "/plataforma/banners", None).await;
    assert_eq!((&l["itens"][0]["lugar"], &l["itens"][0]["estado"]), (&json!("faixa"), &json!("sem_cupom")));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_desiste_no_pagamento_devolve_a_vaga_e_nao_deve_nada(dono: PgPool) {
    let (b, _s, t) = cena(dono).await;
    cupom(&b, &t, json!({ "codigo": "SOUM", "por_cento": 10, "meses": 1, "usos_ate": 1 })).await;
    let estado =
        async || painel(&b, &t, "GET", "/plataforma/cupons", None).await.1["itens"][0]["estado"].clone();
    roda(&b, "update contratos set situacao = 'suspensa', aviso = 'Falta pagar', a_pagar = true, por_cobranca = true").await;
    assert_eq!(digita(&b, 0, "SOUM").await.0, S::OK);
    assert_eq!(estado().await, "esgotado");
    assert_eq!(codigo(&digita(&b, 1, "SOUM").await.1), "cupom_nao_vale");

    // Quem nunca pagou não está devendo mês nenhum.
    roda(&b, "update contratos set dia_vence = 1, desde = current_date - 60").await;
    let (_, m) = painel(&b, &t, "GET", "/plataforma/cobranca", None).await;
    assert_eq!(m["itens"], json!([]), "{m}");
    let (_, r) = painel(&b, &t, "GET", "/plataforma/resumo", None).await;
    assert_eq!(r["atrasadas"], 0);
    // E não foi suspensa por ninguém: a primeira tela conta à parte.
    assert_eq!(r["clientes"], json!({ "a_pagar": 2 }));

    // Dias grátis seguram a vaga até o fim deles.
    roda(&b, "update cupom_usos set em = now() - interval '8 days'").await;
    roda(&b, "update contratos set teste_ate = current_date + 3, nasceu_em_teste = true").await;
    assert_eq!(estado().await, "esgotado");
    roda(&b, "update contratos set teste_ate = null, nasceu_em_teste = false").await;
    // Uma semana sem pagar: a vaga volta, e enquanto ninguém a toma o desconto dela continua.
    assert_eq!(estado().await, "vale");
    assert_eq!(le(&b, 0).await["cupom"]["codigo"], "SOUM");
    // Digitou de novo, segura de novo.
    assert_eq!(digita(&b, 0, "SOUM").await.0, S::OK);
    assert_eq!(estado().await, "esgotado");
    roda(&b, "update cupom_usos set em = now() - interval '8 days'").await;
    assert_eq!(digita(&b, 1, "SOUM").await.0, S::OK);
    assert_eq!(le(&b, 0).await["cupom"], Value::Null, "a vaga já é de outra");
    // Contrato encerrado solta na hora.
    roda(&b, "update contratos set situacao = 'encerrada'").await;
    assert_eq!(estado().await, "vale");
    // Quem assinou fica com ela para sempre.
    roda(&b, "update cupom_usos set usado_em = now() - interval '300 days'").await;
    assert_eq!(estado().await, "esgotado");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ninguem_chega_ao_pagamento_sem_ter_o_que_pagar(dono: PgPool) {
    let (b, _s, t) = cena(dono).await;
    roda(
        &b,
        "update abertura_porta set porta = 'aberta', plano_id = 'essencial', teste_dias = 0, por_dia = 9, areas = '{nutricao}'",
    )
    .await;
    let comeco = async || fora(&b, "/abertura/comeco", json!({})).await.1;
    let convida = async |dias: Value| {
        let c = json!({ "para": "Lia, da Horta", "plano": "essencial", "teste_dias": dias });
        painel(&b, &t, "POST", "/plataforma/abertura/convites", Some(c)).await
    };
    let (st, c) = convida(json!(0)).await;
    assert_eq!(st, S::CREATED, "{c}");
    let com_convite = async || fora(&b, "/abertura/comeco", json!({ "convite": c["segredo"] })).await;
    let (st, v) = com_convite().await;
    assert_eq!((st, &v["teste_dias"]), (S::OK, &json!(0)));

    // Plano sem preço não aparece para quem paga antes, nem entra por fora da página.
    roda(&b, "update planos set preco = 0 where id = 'rede'").await;
    let p = comeco().await;
    let ids: Vec<&str> = p["planos"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!((&p["porta"], ids), (&json!("aberta"), vec!["essencial", "clinica"]));
    let ficha = |visita: &Value, plano: &str, conta: Option<u64>| {
        json!({
            "visita": visita, "area": "nutricao", "jeito": "sozinho", "plano": plano, "nome": "Clínica Quintal Verde",
            "slug": "quintal-verde", "pessoa": "Lia Prado", "atende": true, "registro": { "conselho": "CRN", "numero": "12345", "uf": "SP" },
            "email": "lia@quintal.exemplo", "senha": "uma frase bem comprida", "pin": "4815", "termos": comum::versao_dos_termos(), "conta": conta,
        })
    };
    let n = Some(acha_a_conta(&p["enigma"]["sal"]));
    let (st, r) = fora(&b, "/abertura/criar", ficha(&p["visita"], "rede", n)).await;
    assert_eq!((st, codigo(&r)), (S::UNPROCESSABLE_ENTITY, "plano_desconhecido"));

    // O plano da porta e do convite ficou sem preço, ou a cobrança foi desligada: ninguém passa daqui.
    for (tira, volta) in [
        (
            "update planos set preco = 0 where id = 'essencial'",
            "update planos set preco = 10000 where id = 'essencial'",
        ),
        (
            "update plataforma_provedores set ligado = false where id = 'cobranca'",
            "update plataforma_provedores set ligado = true where id = 'cobranca'",
        ),
    ] {
        roda(&b, tira).await;
        assert_eq!(comeco().await["porta"], "fila");
        let (st, r) = convida(json!(0)).await;
        assert_eq!((st, codigo(&r)), (S::UNPROCESSABLE_ENTITY, "falta_como_pagar"));
        assert_eq!(convida(json!(7)).await.0, S::CREATED, "com dias grátis, segue");
        assert_eq!(convida(Value::Null).await.0, S::CREATED, "combinado à parte, também");
        let (st, r) = com_convite().await;
        assert_eq!((st, codigo(&r)), (S::CONFLICT, "cobranca_desligada"));
        let (st, r) = fora(&b, "/abertura/criar", ficha(&v["visita"], "essencial", None)).await;
        assert_eq!((st, codigo(&r)), (S::CONFLICT, "cobranca_desligada"), "a clínica nem nasce");
        roda(&b, volta).await;
    }
    let (st, r) = fora(&b, "/abertura/criar", ficha(&v["visita"], "essencial", None)).await;
    assert_eq!(st, S::CREATED, "{r}");
}
