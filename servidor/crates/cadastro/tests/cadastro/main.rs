#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod arquivos;
mod de_quem_e;
mod fichas;
mod fuso;
mod importar;
mod juntar;
mod levar;
mod mudanca;
mod municipios;
mod nada_se_perde;
mod profissionais;

use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::Cargo;
use serde_json::Value;
use sqlx::PgPool;

pub const R: Cargo = Cargo::Recepcao;
pub const P: Cargo = Cargo::Profissional;
pub const E: Cargo = Cargo::Enfermagem;
pub const F: Cargo = Cargo::Financeiro;
pub const G: Cargo = Cargo::Gerencia;

pub async fn banca(dono: PgPool) -> Banca {
    Banca::nova(dono, cadastro::rotas().merge(cadastro::rotas_de_arquivo())).await
}
pub fn codigo(v: &Value) -> &str {
    v["erro"]["codigo"].as_str().unwrap_or("")
}
/// Status e código do erro, para comparar de uma vez.
pub async fn erro(b: &Banca, c: Cargo, metodo: &str, rota: &str, corpo: Option<Value>) -> (S, String) {
    let (st, v) = b.pede(0, c, metodo, rota, corpo).await;
    (st, codigo(&v).to_owned())
}
