#![allow(clippy::unwrap_used, clippy::expect_used)]
use apoio::Banca;
use axum::http::StatusCode;
use nucleo::{Cargo, senha};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn entra_com_senha_certa_e_prende_depois_de_cinco_erros(dono: PgPool) {
    let b =
        Banca::com_motor(dono, identidade::rotas().merge(identidade::rota_de_entrar()), identidade::area())
            .await;
    let h = senha::embaralha("senha certa".into()).await.unwrap();
    sqlx::query("update usuarios set senha_hash = $1").bind(h).execute(&b.dono).await.unwrap();
    let tenta = async |s: &str| {
        let c = json!({ "email": " Recepcao@lumiar.exemplo ", "senha": s });
        b.pede_com("lumiar", None, "POST", "/entrar", Some(c)).await
    };
    assert_eq!(tenta("senha certa").await.0, StatusCode::NO_CONTENT);
    for _ in 0..5 {
        assert_eq!(tenta("errada").await.1["erro"]["codigo"], "entrada_errada");
    }
    assert_eq!(tenta("senha certa").await.0, StatusCode::TOO_MANY_REQUESTS);
    // Na outra clínica, o mesmo e-mail não está preso.
    let c = json!({ "email": "recepcao@aroeira.exemplo", "senha": "senha certa" });
    assert_eq!(b.pede_com("aroeira", None, "POST", "/entrar", Some(c)).await.0, StatusCode::NO_CONTENT);
    let n: i64 = sqlx::query_scalar("select count(*) from auditoria where acao = 'entrou'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(n, 2);
}

/// Se só e-mail com cadastro fosse preso, bastariam seis tentativas para saber quem trabalha na clínica.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn email_que_nao_existe_responde_igual(dono: PgPool) {
    let b =
        Banca::com_motor(dono, identidade::rotas().merge(identidade::rota_de_entrar()), identidade::area())
            .await;
    let h = senha::embaralha("senha certa".into()).await.unwrap();
    sqlx::query("update usuarios set senha_hash = $1").bind(h).execute(&b.dono).await.unwrap();
    let mut respostas = Vec::new();
    for email in ["recepcao@lumiar.exemplo", "ninguem@lumiar.exemplo"] {
        let mut r = Vec::new();
        for _ in 0..6 {
            let c = json!({ "email": email, "senha": "errada" });
            let (st, corpo) = b.pede_com("lumiar", None, "POST", "/entrar", Some(c)).await;
            r.push((st, corpo["erro"]["codigo"].clone()));
        }
        respostas.push(r);
    }
    assert_eq!(respostas[0], respostas[1]);
    assert_eq!(respostas[0][5].0, StatusCode::TOO_MANY_REQUESTS);
}

/// Tentativas mandadas todas juntas não podem passar pela trava antes de o primeiro erro ser anotado.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn tentativas_juntas_tambem_prendem(dono: PgPool) {
    let b =
        Banca::com_motor(dono, identidade::rotas().merge(identidade::rota_de_entrar()), identidade::area())
            .await;
    let h = senha::embaralha("senha certa".into()).await.unwrap();
    sqlx::query("update usuarios set senha_hash = $1").bind(h).execute(&b.dono).await.unwrap();
    let r = futures_util::future::join_all((0..20).map(|i| {
        let c = json!({ "email": "recepcao@lumiar.exemplo", "senha": format!("chute {i}") });
        b.pede_com("lumiar", None, "POST", "/entrar", Some(c))
    }))
    .await;
    assert_eq!(r.iter().filter(|(s, _)| *s == StatusCode::UNPROCESSABLE_ENTITY).count(), 5);

    let s = quem_assina(&b);
    let r = futures_util::future::join_all((0..20).map(|_| b.app.exige_pin(&s, "0000"))).await;
    let conferidos = r.iter().filter(|r| matches!(r, Err(nucleo::Erro::Invalido { .. }))).count();
    assert_eq!(conferidos, 5);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sessao_de_uma_clinica_nao_abre_a_outra(dono: PgPool) {
    let b =
        Banca::com_motor(dono, identidade::rotas().merge(identidade::rota_de_entrar()), identidade::area())
            .await;
    let (st, eu) = b.pede(0, Cargo::Profissional, "GET", "/eu", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(eu["clinica"]["slug"], "lumiar");
    assert!(eu["permissoes"].as_array().unwrap().contains(&json!("Prescrever")));
    assert!(!eu["modulos"].as_array().unwrap().contains(&json!("infusao")));
    let token = &b.casas[0].pessoas[&Cargo::Profissional].token;
    assert_eq!(b.pede_com("aroeira", Some(token), "GET", "/eu", None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(b.pede_com("ninguem", Some(token), "GET", "/eu", None).await.0, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sair_encerra_na_hora(dono: PgPool) {
    let b =
        Banca::com_motor(dono, identidade::rotas().merge(identidade::rota_de_entrar()), identidade::area())
            .await;
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.0, StatusCode::OK);
    assert_eq!(b.pede(0, Cargo::Recepcao, "POST", "/sair", None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.0, StatusCode::UNAUTHORIZED);
}

fn quem_assina(b: &Banca) -> nucleo::Sessao {
    let c = &b.casas[0];
    nucleo::Sessao {
        clinica: std::sync::Arc::new(nucleo::clinica::Clinica {
            id: c.id,
            slug: String::new(),
            nome: String::new(),
            fuso: String::new(),
            suspensa: false,
        }),
        usuario: c.pessoas[&Cargo::Profissional].id,
        nome: String::new(),
        email: String::new(),
        cargo: Cargo::Profissional,
        profissional: None,
        area: None,
        permissoes: Cargo::Profissional.padrao(),
        presas: nucleo::permissao::Permissoes::default(),
        resumo_token: [0; 32],
        senha_provisoria: false,
    }
}

/// Pede para entrar de uma rede, com os cookies que o navegador guardou.
async fn de_fora(b: &Banca, rede: &str, cookie: Option<&str>, senha: &str) -> (StatusCode, Vec<String>) {
    let mut p = axum::http::Request::post("/entrar")
        .header("host", "lumiar.localhost")
        .header("x-silvea", "1")
        .header("x-real-ip", rede)
        .header("content-type", "application/json");
    if let Some(c) = cookie {
        p = p.header("cookie", c);
    }
    let corpo = json!({ "email": "profissional@lumiar.exemplo", "senha": senha }).to_string();
    let (s, h, _) = b.manda(p.body(corpo.into()).unwrap()).await;
    let l =
        h.get_all("set-cookie").iter().filter_map(|v| v.to_str().ok()?.split(';').next().map(str::to_owned));
    (s, l.collect())
}

/// Quem só sabe o e-mail não deixa a pessoa de fora, nem de outra rede nem da dela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn um_estranho_com_o_email_nao_tranca_ninguem(dono: PgPool) {
    let b =
        Banca::com_motor(dono, identidade::rotas().merge(identidade::rota_de_entrar()), identidade::area())
            .await;
    let h = senha::embaralha("ponte de madeira".into()).await.unwrap();
    sqlx::query("update usuarios set senha_hash = $1").bind(h).execute(&b.dono).await.unwrap();
    for _ in 0..5 {
        assert_eq!(de_fora(&b, "203.0.113.9", None, "chute").await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }
    assert_eq!(de_fora(&b, "203.0.113.9", None, "chute").await.0, StatusCode::TOO_MANY_REQUESTS);
    let (s, cookies) = de_fora(&b, "198.51.100.7", None, "ponte de madeira").await;
    assert_eq!(s, StatusCode::NO_CONTENT, "de outra rede, entra");
    let conhecido =
        cookies.iter().find(|c| c.starts_with("silvea_visto_")).expect("o navegador fica conhecido").clone();
    // Na mesma rede da pessoa, quem está no aparelho dela passa.
    for _ in 0..6 {
        de_fora(&b, "198.51.100.7", None, "chute").await;
    }
    assert_eq!(de_fora(&b, "198.51.100.7", None, "ponte de madeira").await.0, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        de_fora(&b, "198.51.100.7", Some(&conhecido), "ponte de madeira").await.0,
        StatusCode::NO_CONTENT
    );
    // O cookie inventado não é conhecido, e o aparelho conhecido também tem a própria conta.
    let falso = format!("{}={}", conhecido.split('=').next().unwrap(), "ab".repeat(32));
    assert_eq!(
        de_fora(&b, "198.51.100.7", Some(&falso), "ponte de madeira").await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
    for _ in 0..5 {
        de_fora(&b, "198.51.100.7", Some(&conhecido), "chute").await;
    }
    assert_eq!(de_fora(&b, "198.51.100.7", Some(&conhecido), "chute").await.0, StatusCode::TOO_MANY_REQUESTS);
    // Um aviso por dia, e não um por chute.
    let n: i64 = sqlx::query_scalar("select count(*) from avisos_da_conta where tipo = 'tentativas'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(n, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_espera_da_entrada_cresce(dono: PgPool) {
    let b =
        Banca::com_motor(dono, identidade::rotas().merge(identidade::rota_de_entrar()), identidade::area())
            .await;
    let mut esperas = vec![];
    for _ in 0..3 {
        for _ in 0..5 {
            de_fora(&b, "203.0.113.9", None, "chute").await;
        }
        let s: f64 = sqlx::query_scalar(
            "select extract(epoch from max(presa_ate) - now())::float8 from entradas where presa_ate is not null",
        )
        .fetch_one(&b.dono)
        .await
        .unwrap();
        esperas.push(s);
        sqlx::query(
            "update entradas set presa_ate = now() - interval '1 second' where presa_ate is not null",
        )
        .execute(&b.dono)
        .await
        .unwrap();
    }
    assert!(esperas[0] < 61.0 && esperas[1] > 200.0 && esperas[2] > 800.0, "{esperas:?}");
}

/// Muitas redes, a mesma conta: quem nunca entrou por ali espera, e a rede conhecida da pessoa passa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn de_muitas_redes_a_conta_se_fecha_so_para_estranho(dono: PgPool) {
    let b =
        Banca::com_motor(dono, identidade::rotas().merge(identidade::rota_de_entrar()), identidade::area())
            .await;
    let h = senha::embaralha("ponte de madeira".into()).await.unwrap();
    sqlx::query("update usuarios set senha_hash = $1").bind(h).execute(&b.dono).await.unwrap();
    assert_eq!(de_fora(&b, "198.51.100.7", None, "ponte de madeira").await.0, StatusCode::NO_CONTENT);
    for i in 0..50 {
        de_fora(&b, &format!("203.0.113.{i}"), None, "chute").await;
    }
    assert_eq!(de_fora(&b, "203.0.113.200", None, "ponte de madeira").await.0, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(de_fora(&b, "198.51.100.7", None, "ponte de madeira").await.0, StatusCode::NO_CONTENT);
}
