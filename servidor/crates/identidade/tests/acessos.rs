#![allow(clippy::unwrap_used)]
use apoio::{Banca, CARGOS};
use axum::http::StatusCode as S;
use nucleo::Cargo;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn banca(dono: PgPool) -> Banca {
    Banca::com_motor(dono, identidade::rotas().merge(identidade::rota_de_entrar()), identidade::area()).await
}
fn codigo(v: &Value) -> &str {
    v["erro"]["codigo"].as_str().unwrap_or("")
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ve_quem_esta_dentro_e_tira(dono: PgPool) {
    use Cargo::{Enfermagem, Financeiro, Gerencia, Recepcao};
    let b = banca(dono).await;
    let (nico, c) = (b.casas[0].pessoas[&Financeiro].id, b.casas[0].id);
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "update sessoes set criada_em = date_trunc('day', now() at time zone 'America/Sao_Paulo') at time zone 'America/Sao_Paulo' - interval '14 hours'; \
         update sessoes set agente = 'Mozilla (iPhone) Safari', criada_em = criada_em + interval '13 hours' where usuario_id = '{nico}'; \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, quando, detalhe) \
           values ('{c}', gen_random_uuid(), '{nico}', 'entrou', 'usuario', now() - interval '10 days', '{{\"aparelho\":\"Chrome no Windows\"}}'); \
         insert into entradas (clinica_id, chave, conta, erros) values ('{c}', sha256('rede um'), sha256('financeiro@lumiar.exemplo'), 1), \
           ('{c}', sha256('rede dois'), sha256('financeiro@lumiar.exemplo'), 2), ('{c}', sha256('rede tres'), sha256('ninguem@lumiar.exemplo'), 1)"
    )))
    .execute(&b.dono)
    .await
    .unwrap();
    let (st, l) = b.pede(0, Gerencia, "GET", "/acessos", None).await;
    assert_eq!((st, l["sessoes"].as_array().unwrap().len()), (S::OK, 5), "{l}");
    let do_nico =
        l["sessoes"].as_array().unwrap().iter().find(|x| x["pessoa"]["id"] == json!(nico)).unwrap().clone();
    let sinais: Vec<&str> =
        do_nico["sinais"].as_array().unwrap().iter().map(|s| s["id"].as_str().unwrap()).collect();
    assert_eq!(
        (&do_nico["aparelho"]["tipo"], sinais),
        (&json!("cel"), vec!["aparelho_novo", "hora"]),
        "{do_nico}"
    );
    let minha: Vec<&Value> = l["sessoes"].as_array().unwrap().iter().filter(|x| x["minha"] == true).collect();
    assert_eq!((minha.len(), &minha[0]["sinais"]), (1, &json!([])));
    let recusas = l["recusadas"].as_array().unwrap();
    assert!(recusas.len() == 2 && recusas.iter().any(|r| r["pessoa"].is_null()));
    assert!(recusas.iter().any(|r| r["pessoa"]["id"] == json!(nico) && r["tentativas"] == 3));
    assert!(!l.to_string().contains("@"), "e-mail tentado não sai: {l}");

    for c in CARGOS.into_iter().filter(|c| *c != Gerencia) {
        assert_eq!(b.pede(0, c, "GET", "/acessos", None).await.0, S::FORBIDDEN);
        assert_eq!(
            b.pede(0, c, "POST", "/acessos/encerrar", Some(json!({ "todos_menos_eu": true }))).await.0,
            S::FORBIDDEN
        );
    }
    let encerra = async |casa, v: Value| b.pede(casa, Gerencia, "POST", "/acessos/encerrar", Some(v)).await;
    assert_eq!(encerra(1, json!({ "usuario_id": nico })).await.0, S::NOT_FOUND);
    assert_eq!(encerra(1, json!({ "sessao_id": do_nico["id"] })).await.0, S::NOT_FOUND);
    assert_eq!(encerra(0, json!({})).await.0, S::UNPROCESSABLE_ENTITY);
    assert_eq!(b.pede(0, Financeiro, "GET", "/eu", None).await.0, S::OK);
    assert_eq!(encerra(0, json!({ "sessao_id": do_nico["id"] })).await.1["encerradas"], 1);
    assert_eq!(b.pede(0, Financeiro, "GET", "/eu", None).await.0, S::UNAUTHORIZED, "cai na hora");
    assert_eq!(encerra(0, json!({ "usuario_id": b.casas[0].pessoas[&Recepcao].id })).await.0, S::OK);
    assert_eq!(b.pede(0, Recepcao, "GET", "/eu", None).await.0, S::UNAUTHORIZED);
    assert_eq!(encerra(0, json!({ "todos_menos_eu": true })).await.1["encerradas"], 2);
    assert_eq!(b.pede(0, Enfermagem, "GET", "/eu", None).await.0, S::UNAUTHORIZED);
    assert_eq!(b.pede(0, Gerencia, "GET", "/eu", None).await.0, S::OK, "quem pediu continua");
    assert_eq!(b.pede(1, Recepcao, "GET", "/eu", None).await.0, S::OK, "a vizinha nem percebe");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn servidor_so_alcanca_a_propria_clinica(dono: PgPool) {
    let b = banca(dono).await;
    // O papel do servidor não alcança o endereço, a situação nem a linha da vizinha.
    for sql in [
        "update clinicas set slug = 'outra'",
        "update clinicas set suspensa = false",
        "update clinicas set dominio = 'x.exemplo'",
    ] {
        let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
        assert!(sqlx::query(sql).execute(&mut *tx).await.is_err(), "{sql}");
    }
    let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
    let n = sqlx::query("update clinicas set nome = 'x' where id = $1")
        .bind(b.casas[1].id)
        .execute(&mut *tx)
        .await
        .unwrap();
    assert_eq!(n.rows_affected(), 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn suspensa_so_cuida_do_proprio_acesso(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::query("insert into contratos (clinica_id, plano_id, situacao, aviso, responsavel) values ($1, 'clinica', 'suspensa', 'Falta o pagamento.', 'Sofia Lins')")
        .bind(b.casas[0].id).execute(&b.dono).await.unwrap();
    let g = Cargo::Gerencia;
    assert_eq!(
        b.pede_com("lumiar", None, "GET", "/clinica", None).await.1.get("suspensa"),
        None,
        "é da equipe"
    );
    let (_, v) = b.pede_com("lumiar", None, "PUT", "/acessos/fator", Some(json!({ "exigido": true }))).await;
    assert_eq!(codigo(&v), "sem_sessao", "quem não entrou não sabe que ela parou");
    assert_eq!(b.pede(0, g, "GET", "/eu", None).await.1["clinica"]["suspensa"], true);
    assert_eq!(
        codigo(&b.pede(0, g, "PUT", "/acessos/fator", Some(json!({ "exigido": true }))).await.1),
        "clinica_suspensa"
    );
    // A tela que travou se destrava: sem isto, quem só lê fica do lado de fora do que é dele.
    let (_, v) = b.pede(0, g, "POST", "/eu/conferir", Some(json!({ "pin": "0000" }))).await;
    assert_ne!(codigo(&v), "clinica_suspensa", "{v}");
    assert_eq!(
        b.pede(0, g, "POST", "/acessos/encerrar", Some(json!({ "todos_menos_eu": true }))).await.0,
        S::OK
    );
    let erra = json!({ "email": "a@b", "senha": "x" });
    assert_eq!(codigo(&b.pede_com("lumiar", None, "POST", "/entrar", Some(erra)).await.1), "entrada_errada");
    assert_eq!(b.pede(0, g, "POST", "/sair", None).await.0, S::NO_CONTENT);
}
