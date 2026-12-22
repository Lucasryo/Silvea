#![allow(clippy::unwrap_used)]
use apoio::{Banca, CARGOS};
use axum::http::StatusCode as S;
use nucleo::Cargo;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn banca(dono: PgPool) -> Banca {
    Banca::nova(dono, identidade::rotas().merge(identidade::rota_de_entrar())).await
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
         insert into entradas (clinica_id, chave, erros) values ('{c}', sha256('financeiro@lumiar.exemplo'), 3), ('{c}', sha256('ninguem@lumiar.exemplo'), 1)"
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

fn marca(versao: i32) -> Value {
    json!({ "versao": versao, "nome": "Lumiar Clínica", "subtitulo": "Dermatologia", "cor": "#0f6478", "suave": "#E7F1F3",
        "logo": r##"<svg viewBox="0 0 4 4" onload="alert(1)"><script>alert(1)</script><path d="M0 0h4v4z" fill="#0F6478"/></svg>"##,
        "selo": false, "endereco": "", "cnpj": "11.222.333/0001-81", "cnes": "1234567" })
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn marca_limpa_e_legivel(dono: PgPool) {
    let b = banca(dono).await;
    let g = Cargo::Gerencia;
    let grava = async |casa, c, m: Value| b.pede(casa, c, "PUT", "/marca", Some(m)).await;
    let antes = b.pede(1, g, "GET", "/marca", None).await.1;
    for c in CARGOS.into_iter().filter(|c| *c != g) {
        assert_eq!(b.pede(0, c, "GET", "/marca", None).await.0, S::FORBIDDEN);
        assert_eq!(grava(0, c, marca(1)).await.0, S::FORBIDDEN);
    }
    b.pede(0, g, "GET", "/clinica", None).await;
    let (st, m) = grava(0, g, marca(1)).await;
    assert_eq!(
        (st, &m["versao"], &m["cnpj"], &m["endereco"]),
        (S::OK, &json!(2), &json!("11222333000181"), &Value::Null),
        "{m}"
    );
    assert_eq!((&m["tirado"], &m["cor"]), (&json!(["onload", "script"]), &json!("#0F6478")));
    let logo = m["logo"].as_str().unwrap();
    assert!(
        logo.starts_with("data:image/svg+xml,%3Csvg") && !logo.contains("alert") && !logo.contains("script")
    );
    let c = b.pede(0, g, "GET", "/clinica", None).await.1;
    assert_eq!((&c["nome"], &c["logo"]), (&json!("Lumiar Clínica"), &m["logo"]), "a memória foi trocada");
    assert_eq!(codigo(&grava(0, g, marca(1)).await.1), "versao_antiga");
    // O que a tela leu, ela manda de volta.
    assert_eq!(grava(0, g, m.clone()).await.1["logo"], m["logo"]);

    for (campo, valor, cod) in [
        ("cor", json!("#F9B52B"), "contraste_baixo"),
        ("suave", json!("#5E9AA8"), "contraste_baixo"),
        ("cor", json!("red"), "cor_invalida"),
        ("cor", json!("#0F647é"), "cor_invalida"),
        ("logo", json!("<svg><foreignObject/></svg>"), "logo_invalida"),
        ("logo", json!("https://mal.exemplo/x.svg"), "logo_invalida"),
        ("cnpj", json!("11222333000182"), "cnpj_invalido"),
        ("cnes", json!("12"), "cnes_invalido"),
        ("nome", json!(" "), "nome_invalido"),
        ("subtitulo", json!("x".repeat(81)), "texto_longo"),
    ] {
        let mut m = marca(3);
        m[campo] = valor;
        let (st, r) = grava(0, g, m).await;
        assert_eq!((st, codigo(&r)), (S::UNPROCESSABLE_ENTITY, cod), "{campo}");
    }
    assert_eq!(b.pede(1, g, "GET", "/marca", None).await.1, antes, "a vizinha não muda");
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
    assert_eq!(b.pede(0, g, "GET", "/clinica", None).await.1["suspensa"], true);
    assert_eq!(b.pede(0, g, "GET", "/eu", None).await.1["clinica"]["suspensa"], true);
    assert_eq!(codigo(&b.pede(0, g, "PUT", "/marca", Some(marca(1))).await.1), "clinica_suspensa");
    assert_eq!(
        b.pede(0, g, "POST", "/acessos/encerrar", Some(json!({ "todos_menos_eu": true }))).await.0,
        S::OK
    );
    let erra = json!({ "email": "a@b", "senha": "x" });
    assert_eq!(codigo(&b.pede_com("lumiar", None, "POST", "/entrar", Some(erra)).await.1), "entrada_errada");
    assert_eq!(b.pede(0, g, "POST", "/sair", None).await.0, S::NO_CONTENT);
}
