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
    assert_eq!(put("parecer", liga.clone()).await, (S::CONFLICT, "em_breve".into()));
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

const PROPRIOS: [&str; 5] = ["alergia_interacao", "infusao", "nota_sigilosa", "sessoes_fisio", "nutricao"];

/// Quais dos `PROPRIOS` a pessoa tem, e a área que a tela dela mostra.
async fn os_seus(b: &Banca, c: Cargo) -> (Vec<String>, String) {
    let v = b.pede(0, c, "GET", "/eu", None).await.1;
    let tem = |m: &&&str| v["modulos"].as_array().unwrap().iter().any(|x| x == **m);
    (PROPRIOS.iter().filter(tem).map(ToString::to_string).collect(), v["area"].as_str().unwrap().into())
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_um_usa_o_da_sua_area(dono: PgPool) {
    let b = Banca::com_motor(dono, identidade::rotas(), identidade::area()).await;
    let casa = &b.casas[0];
    for m in PROPRIOS {
        sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) values ($1, $2, 'ligado')")
            .bind(casa.id)
            .bind(m)
            .execute(&b.dono)
            .await
            .unwrap();
    }
    // A enfermeira também atende. A gerência não.
    sqlx::query(
        "insert into profissionais (clinica_id, id, usuario_id, nome, curto, conselho) \
         values ($1, gen_random_uuid(), $2, 'Enf. Paula Reis', 'Enf. Paula', 'COREN 112233 SP')",
    )
    .bind(casa.id)
    .bind(casa.pessoas[&Cargo::Enfermagem].id)
    .execute(&b.dono)
    .await
    .unwrap();
    let conselho = async |c: Option<&str>| {
        sqlx::query("update profissionais set conselho = $2 where id = $1")
            .bind(casa.profissional)
            .bind(c)
            .execute(&b.dono)
            .await
            .unwrap();
        b.app.esquece_pessoa(casa.id, casa.pessoas[&Cargo::Profissional].id).await;
    };
    let da_medica = ["alergia_interacao", "infusao"].map(String::from).to_vec();
    let da_psicologa = ["nota_sigilosa", "sessoes_fisio"].map(String::from).to_vec();
    let todos = [da_medica.clone(), da_psicologa.clone()].concat();

    // Uma área só: todos usam o que a clínica tem, como sempre.
    b.atende(&["medica"]).await;
    conselho(Some("CRP 12345 SP")).await;
    for c in [Cargo::Profissional, Cargo::Enfermagem, Cargo::Gerencia] {
        assert_eq!(os_seus(&b, c).await, (da_medica.clone(), "medica".into()), "{c:?}");
    }

    // Trocar as áreas da clínica já vale para quem está com a tela aberta.
    b.atende(&["psicologia", "medica"]).await;
    assert_eq!(os_seus(&b, Cargo::Profissional).await, (da_psicologa.clone(), "psicologia".into()));
    assert_eq!(os_seus(&b, Cargo::Enfermagem).await, (da_medica.clone(), "medica".into()));
    assert_eq!(os_seus(&b, Cargo::Gerencia).await, (todos, "psicologia".into()));

    conselho(Some("CRM 123456 SP")).await;
    assert_eq!(os_seus(&b, Cargo::Profissional).await, (da_medica, "medica".into()));
    // Sem conselho escrito, servidor e tela ficam com a principal da clínica.
    conselho(None).await;
    assert_eq!(os_seus(&b, Cargo::Profissional).await, (da_psicologa, "psicologia".into()));
}
