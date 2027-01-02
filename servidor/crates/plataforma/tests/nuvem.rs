//! A credencial da Silvea nos prestadores de certificado em nuvem: entra, não volta, e se prova sem assinar nada.
#![allow(clippy::unwrap_used)]
mod comum;

use std::sync::{Arc, Mutex};

use axum::{
    Router,
    http::StatusCode as S,
    response::{IntoResponse, Response},
    routing::post,
};
use comum::{banca, codigo, entra};
use serde_json::{Value, json};
use sqlx::PgPool;

const SEGREDO: &str = "segredo-da-aplicacao-9Z8Y";

/// Reconhece um segredo só, e recusa o código inventado como o padrão manda. O número troca a resposta toda.
async fn prestador(troca: Arc<Mutex<u16>>) -> String {
    let responde = move |corpo: String| async move {
        let st = *troca.lock().unwrap();
        let erro = |st: S, e: &str| -> Response { (st, json!({ "error": e }).to_string()).into_response() };
        if st != 0 {
            return erro(S::from_u16(st).unwrap(), "outro");
        }
        assert!(
            corpo.contains("grant_type=authorization_code") && corpo.contains("redirect_uri=http"),
            "{corpo}"
        );
        if corpo.contains(&format!("client_secret={SEGREDO}&")) || corpo.ends_with(SEGREDO) {
            erro(S::BAD_REQUEST, "invalid_grant")
        } else {
            erro(S::UNAUTHORIZED, "invalid_client")
        }
    };
    let porta = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v0/oauth", porta.local_addr().unwrap());
    let rotas = Router::new().route("/v0/oauth/token", post(responde));
    tokio::spawn(async move { axum::serve(porta, rotas).await.unwrap() });
    base
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_credencial_entra_se_prova_e_nao_volta(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let pede = async |m: &str, r: &str, v: Value| {
        let v = (!v.is_null()).then_some(v);
        let (st, _, r) =
            b.pede_cru("painel", Some(&c), m, &format!("/plataforma/provedores/nuvem{r}"), v).await;
        (st, r)
    };
    let (_, v) = pede("GET", "", Value::Null).await;
    assert!(v["volta_em"].as_str().unwrap().ends_with("/api/v1/nuvem/volta"), "{v}");
    assert!(!v["volta_em"].as_str().unwrap().contains("painel."), "é o domínio principal: {v}");
    let l = v["itens"].as_array().unwrap();
    assert!(l.len() >= 5 && l.iter().all(|i| i["ligado"] == false && i["versao"] == 0), "{v}");
    assert_eq!(l[0]["id"], "vidaas");

    let troca = Arc::new(Mutex::new(0));
    let base = prestador(troca.clone()).await;
    let liga = |versao: i32, segredo: &str, endereco: &str| json!({ "versao": versao, "ligado": true, "cliente": "silvea-1", "segredo": segredo, "endereco": endereco });
    assert_eq!(pede("PUT", "/outro", liga(0, SEGREDO, &base)).await.0, S::NOT_FOUND);
    assert_eq!(codigo(&pede("POST", "/safeid/provar", json!({})).await.1), "prestador_desligado");
    for (corpo, diz) in [
        (liga(0, "", &base), "falta_segredo"),
        (liga(0, "curto", &base), "segredo_invalido"),
        (liga(0, SEGREDO, "ftp://exemplo.com/v0/oauth"), "endereco_invalido"),
        (liga(0, SEGREDO, &format!("{base}?x=1")), "endereco_invalido"),
        (json!({ "versao": 0, "ligado": true, "segredo": SEGREDO }), "cliente_invalido"),
    ] {
        assert_eq!(codigo(&pede("PUT", "/safeid", corpo).await.1), diz);
    }
    let (st, v) = pede("PUT", "/safeid", liga(0, "outro-segredo-AAAA", &base)).await;
    assert_eq!(st, S::OK, "{v}");
    let (_, v) = pede("POST", "/safeid/provar", json!({})).await;
    assert_eq!(v, json!({ "chegou": false, "erro": "não reconheceu a credencial da Silvea" }));
    let (st, v) = pede("PUT", "/safeid", liga(1, SEGREDO, &format!("{base}/"))).await;
    let i = v["itens"].as_array().unwrap().iter().find(|i| i["id"] == "safeid").unwrap();
    assert_eq!(
        (st, &i["final"], &i["endereco"], &i["versao"]),
        (S::OK, &json!("9Z8Y"), &json!(base), &json!(2))
    );
    assert!(!v.to_string().contains(SEGREDO));
    assert_eq!(pede("POST", "/safeid/provar", json!({})).await.1, json!({ "chegou": true, "erro": null }));
    for (st, diz) in [
        (503, "não respondeu"),
        (404, "respondeu de um jeito que não dá para confirmar"),
        (200, "respondeu de um jeito que não dá para confirmar"),
    ] {
        *troca.lock().unwrap() = st;
        assert_eq!(pede("POST", "/safeid/provar", json!({})).await.1["erro"], diz);
    }
    let guardado: Vec<u8> =
        sqlx::query_scalar("select segredo from plataforma_provedores where id = 'nuvem-safeid'")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert!(!String::from_utf8_lossy(&guardado).contains("9Z8Y"));

    // O segredo de um endereço não vai para outro sem alguém colar de novo. Versão velha não passa por cima.
    assert_eq!(
        codigo(&pede("PUT", "/safeid", liga(2, "", "http://127.0.0.1:9/v0/oauth")).await.1),
        "falta_segredo"
    );
    assert_eq!(pede("PUT", "/safeid", liga(1, SEGREDO, &base)).await.0, S::CONFLICT);
    assert_eq!(pede("PUT", "/safeid", liga(2, "", &base)).await.0, S::OK, "em branco mantém");
    // Desligar apaga.
    let (_, v) = pede("PUT", "/safeid", json!({ "versao": 3, "ligado": false })).await;
    let i = v["itens"].as_array().unwrap().iter().find(|i| i["id"] == "safeid").unwrap();
    assert_eq!((&i["ligado"], &i["final"]), (&json!(false), &Value::Null));
    let fica: bool =
        sqlx::query_scalar("select segredo is not null from plataforma_provedores where id = 'nuvem-safeid'")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert!(!fica);

    // Quem não é dono não vê nem mexe, e a clínica não alcança.
    sqlx::query("update plataforma_usuarios set papel = 'atendimento'").execute(&b.dono).await.unwrap();
    for (m, r, v) in [
        ("GET", "", Value::Null),
        ("PUT", "/safeid", liga(4, SEGREDO, &base)),
        ("POST", "/safeid/provar", json!({})),
    ] {
        assert_eq!(pede(m, r, v).await.0, S::FORBIDDEN, "{m} {r}");
    }
    let (st, _) = b.pede(0, nucleo::Cargo::Gerencia, "GET", "/plataforma/provedores/nuvem", None).await;
    assert_ne!(st, S::OK);
}
