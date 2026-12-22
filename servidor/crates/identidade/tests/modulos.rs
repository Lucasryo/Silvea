#![allow(clippy::unwrap_used)]
use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::Cargo;
use serde_json::{Value, json};
use sqlx::PgPool;

fn codigo(v: &Value) -> &str {
    v["erro"]["codigo"].as_str().unwrap_or("")
}
fn acha<'a>(l: &'a Value, id: &str) -> &'a Value {
    l["itens"].as_array().unwrap().iter().find(|m| m["id"] == id).unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn liga_por_cargo_e_a_tela_ve_na_hora(dono: PgPool) {
    let b = Banca::com_motor(dono, identidade::rotas(), identidade::area()).await;
    let tem = async |c| {
        b.pede(0, c, "GET", "/eu", None).await.1["modulos"].as_array().unwrap().contains(&json!("infusao"))
    };
    assert!(!tem(Cargo::Enfermagem).await);
    let (st, l) = b.pede(0, Cargo::Gerencia, "GET", "/modulos", None).await;
    assert_eq!(st, S::OK);
    let m = acha(&l, "infusao");
    assert_eq!(
        (m["estado"].as_str(), m["versao"].as_i64(), m["padrao"].as_str()),
        (Some("desligado"), Some(0), Some("desligado"))
    );
    assert_eq!(acha(&l, "agenda")["estado"], "ligado");

    let c = json!({ "estado": "ligado", "cargos": ["Enfermagem"], "usuarios": [], "porcentagem": 100, "versao": 0 });
    let (st, m) = b.pede(0, Cargo::Gerencia, "PUT", "/modulos/infusao", Some(c.clone())).await;
    assert_eq!((st, m["versao"].as_i64(), m["cargos"].clone()), (S::OK, Some(1), json!(["Enfermagem"])));
    assert!(tem(Cargo::Enfermagem).await && !tem(Cargo::Recepcao).await);
    // A vizinha não mudou.
    let l = b.pede(1, Cargo::Gerencia, "GET", "/modulos", None).await.1;
    assert_eq!(acha(&l, "infusao")["estado"], "desligado");
    // Quem ainda tem a versão 0 na tela não passa por cima.
    let (st, e) = b.pede(0, Cargo::Gerencia, "PUT", "/modulos/infusao", Some(c)).await;
    assert_eq!((st, codigo(&e)), (S::CONFLICT, "versao_antiga"));
    let c = json!({ "estado": "desligado", "versao": 1 });
    assert_eq!(b.pede(0, Cargo::Gerencia, "PUT", "/modulos/infusao", Some(c)).await.1["versao"], 2);
    assert!(!tem(Cargo::Enfermagem).await);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn regras_e_permissao(dono: PgPool) {
    let b = Banca::com_motor(dono, identidade::rotas(), identidade::area()).await;
    let liga = json!({ "estado": "ligado", "versao": 0 });
    for c in [Cargo::Recepcao, Cargo::Profissional, Cargo::Enfermagem, Cargo::Financeiro] {
        assert_eq!(b.pede(0, c, "GET", "/modulos", None).await.0, S::FORBIDDEN);
        assert_eq!(b.pede(0, c, "PUT", "/modulos/infusao", Some(liga.clone())).await.0, S::FORBIDDEN);
    }
    let put = async |id: &str, c: Value| {
        let (st, v) = b.pede(0, Cargo::Gerencia, "PUT", &format!("/modulos/{id}"), Some(c)).await;
        (st, codigo(&v).to_owned())
    };
    assert_eq!(put("nada", liga.clone()).await.0, S::NOT_FOUND);
    assert_eq!(put("agenda", liga.clone()).await, (S::CONFLICT, "fixo".into()));
    assert_eq!(put("telemedicina", liga.clone()).await, (S::CONFLICT, "em_breve".into()));
    assert_eq!(put("pix", json!({ "estado": "desligado", "versao": 0 })).await.0, S::OK);
    assert_eq!(put("planos", liga.clone()).await, (S::CONFLICT, "depende".into()));
    assert_eq!(
        put("infusao", json!({ "estado": "teste", "porcentagem": 101, "versao": 0 })).await.0,
        S::UNPROCESSABLE_ENTITY
    );
    // Pessoa da outra clínica não entra na lista de teste.
    let vizinha = b.casas[1].pessoas[&Cargo::Recepcao].id;
    let c = json!({ "estado": "teste", "usuarios": [vizinha], "porcentagem": 0, "versao": 0 });
    assert_eq!(put("infusao", c).await, (S::UNPROCESSABLE_ENTITY, "pessoa_desconhecida".into()));
}
