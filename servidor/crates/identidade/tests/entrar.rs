#![allow(clippy::unwrap_used)]
use apoio::Banca;
use axum::http::StatusCode;
use nucleo::{Cargo, senha};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn entra_com_senha_certa_e_prende_depois_de_cinco_erros(dono: PgPool) {
    let b = Banca::nova(dono, identidade::rotas()).await;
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
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sessao_de_uma_clinica_nao_abre_a_outra(dono: PgPool) {
    let b = Banca::nova(dono, identidade::rotas()).await;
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
    let b = Banca::nova(dono, identidade::rotas()).await;
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.0, StatusCode::OK);
    assert_eq!(b.pede(0, Cargo::Recepcao, "POST", "/sair", None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.0, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pin_errado_cinco_vezes_prende_ate_o_certo(dono: PgPool) {
    let b = Banca::nova(dono, identidade::rotas()).await;
    let c = &b.casas[0];
    let s = nucleo::Sessao {
        clinica: std::sync::Arc::new(nucleo::clinica::Clinica {
            id: c.id,
            slug: String::new(),
            nome: String::new(),
            cor: String::new(),
            suave: String::new(),
            logo: None,
            fuso: String::new(),
        }),
        usuario: c.pessoas[&Cargo::Profissional].id,
        nome: String::new(),
        email: String::new(),
        cargo: Cargo::Profissional,
        profissional: None,
        permissoes: Cargo::Profissional.padrao(),
        resumo_token: [0; 32],
    };
    assert!(b.app.exige_pin(&s, apoio::PIN).await.is_ok());
    for _ in 0..5 {
        assert!(matches!(
            b.app.exige_pin(&s, "0000").await,
            Err(nucleo::Erro::Invalido { codigo: "pin_errado", .. })
        ));
    }
    assert!(matches!(b.app.exige_pin(&s, apoio::PIN).await, Err(nucleo::Erro::MuitasTentativas { .. })));
}
