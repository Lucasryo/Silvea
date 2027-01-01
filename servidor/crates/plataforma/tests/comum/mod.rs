#![allow(clippy::unwrap_used, dead_code)]
pub mod caixa;
pub mod stripe;

/// A versão dos termos que vale agora, do mesmo arquivo que o site mostra.
pub fn versao_dos_termos() -> String {
    let t: serde_json::Value =
        serde_json::from_str(include_str!("../../../../../web/src/vitrine/termos.json")).unwrap();
    t["versao"].as_str().unwrap().to_owned()
}

use apoio::{Banca, codigo_de};
use axum::http::{HeaderMap, StatusCode as S, header};
use nucleo::novo_id;
use serde_json::{Value, json};
use sqlx::PgPool;

pub const SENHA: &str = "frase de teste da plataforma";

async fn quebra(_: nucleo::sessao::Quem) -> Result<S, nucleo::Erro> {
    Err(nucleo::Erro::Interno("faltou o \"campo\" de \"Nair Coelho\"".into()))
}

/// As rotas daqui junto com as de quem entra na clínica, para provar que uma sessão não vale na outra.
pub async fn banca(dono: PgPool) -> Banca {
    let hash = nucleo::senha::embaralha(SENHA.into()).await.unwrap();
    sqlx::query("insert into plataforma_usuarios (id, nome, email, senha_hash) values ($1, 'Sofia Lins', 'sofia@silvea.exemplo', $2)")
        .bind(novo_id()).bind(hash).execute(&dono).await.unwrap();
    Banca::nova_com(dono, |app| {
        let mede = axum::middleware::from_fn_with_state(app.clone(), nucleo::medidas::mede);
        plataforma::rotas(&app)
            .merge(plataforma::rota_do_tropeco())
            .merge(plataforma::rotas_da_assinatura(&app))
            .merge(plataforma::rotas_da_abertura(&app))
            .merge(plataforma::rota_da_oferta(plataforma::Vitrine::nova(&app)))
            .merge(identidade::rotas())
            .route("/quebra/{id}", axum::routing::get(quebra))
            .merge(identidade::rota_de_entrar())
            .layer(axum::middleware::from_fn_with_state(app.clone(), plataforma::separa))
            .layer(mede)
            .merge(plataforma::rota_publica(&app))
            .with_state(app)
    })
    .await
}
/// As clínicas da banca nascem sem contrato. Aqui elas viram clientes.
pub async fn contrata(b: &Banca) {
    sqlx::query(
        "insert into contratos (clinica_id, plano_id, situacao, passo, responsavel, desde) \
         select id, 'essencial', 'ativa', 5, 'Sofia Lins', (now() at time zone 'America/Sao_Paulo')::date from clinicas",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    diz_da_nota(b).await;
}
/// Toda clínica já disse de quem é a nota da mensalidade.
pub async fn diz_da_nota(b: &Banca) {
    sqlx::query(
        "insert into assinatura_notas (clinica_id, documento, nome, cep, endereco, numero, bairro, cidade, uf) \
         select id, '52998224725', 'Sofia Lins', '01310100', 'Avenida Paulista', '1000', 'Bela Vista', 'São Paulo', 'SP' from clinicas \
         on conflict do nothing",
    )
    .execute(&b.dono)
    .await
    .unwrap();
}
pub async fn senha_certa(b: &Banca) -> Value {
    let c = json!({ "email": " Sofia@silvea.exemplo", "senha": SENHA });
    let (st, h, r) = b.pede_cru("painel", None, "POST", "/plataforma/entrar", Some(c)).await;
    assert_eq!(st, S::OK, "{r}");
    assert!(!h.contains_key(header::SET_COOKIE), "só a senha não abre nada");
    r
}
pub async fn com_codigo(b: &Banca, passe: &Value, codigo: &str) -> (S, HeaderMap, Value) {
    let c = json!({ "passe": passe, "codigo": codigo });
    b.pede_cru("painel", None, "POST", "/plataforma/entrar/codigo", Some(c)).await
}
/// Senha, liga o segundo fator, código.
pub async fn liga(b: &Banca) -> (String, Value, Value) {
    let r = senha_certa(b).await;
    assert_eq!(r["falta"], "ligar");
    let (st, _, l) = b
        .pede_cru("painel", None, "POST", "/plataforma/entrar/ligar", Some(json!({ "passe": r["passe"] })))
        .await;
    assert_eq!(st, S::OK, "{l}");
    let (st, h, e) = com_codigo(b, &r["passe"], &codigo_de(&l["segredo"], 0)).await;
    assert_eq!(st, S::OK, "{e}");
    let c = h[header::SET_COOKIE].to_str().unwrap();
    assert!(
        c.starts_with("silvea_plataforma=") && c.contains("HttpOnly") && c.contains("SameSite=Strict"),
        "{c}"
    );
    (c.split(';').next().unwrap().to_owned(), e, l["segredo"].clone())
}
pub async fn entra(b: &Banca) -> String {
    liga(b).await.0
}
pub fn codigo(v: &Value) -> &str {
    v["erro"]["codigo"].as_str().unwrap_or("")
}
