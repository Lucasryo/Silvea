use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, header, request::Parts},
};
use nucleo::{
    Erro, Resposta,
    sessao::{exige_marca, resume},
};
use uuid::Uuid;

use crate::Casa;

/// Outro nome e outra tabela: o cookie da clínica não abre a plataforma, nem o contrário.
pub const COOKIE: &str = "silvea_plataforma";

/// Quem trabalha no Silvea. Sem memória no servidor: é pouca gente, e o corte vale no pedido seguinte.
#[derive(sqlx::FromRow)]
pub struct Quem {
    pub id: Uuid,
    pub nome: String,
    pub email: String,
    #[sqlx(skip)]
    pub resumo: [u8; 32],
}

fn token(h: &HeaderMap) -> Option<&str> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, v)| *k == COOKIE && v.len() == 64)
        .map(|(_, v)| v)
}

impl FromRequestParts<Casa> for Quem {
    type Rejection = Erro;
    async fn from_request_parts(p: &mut Parts, casa: &Casa) -> Resposta<Self> {
        no_painel(casa, &p.headers)?;
        exige_marca(&p.method, &p.headers)?;
        let resumo = resume(token(&p.headers).ok_or(Erro::SemSessao)?);
        let q: Option<Self> = sqlx::query_as(
            "select u.id, u.nome, u.email from plataforma_sessoes s \
             join plataforma_usuarios u on u.id = s.usuario_id and u.ativo \
             where s.token_hash = $1 and s.expira_em > now()",
        )
        .bind(resumo.as_slice())
        .fetch_optional(&casa.banco)
        .await?;
        q.map(|q| Self { resumo, ..q }).ok_or(Erro::SemSessao)
    }
}

/// Segunda tranca, para a rota não depender só da camada de fora.
pub fn no_painel(casa: &Casa, h: &HeaderMap) -> Resposta<()> {
    if casa.app.no_painel(h) { Ok(()) } else { Err(Erro::NaoEncontrado) }
}
