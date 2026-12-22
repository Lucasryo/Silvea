//! Qual clínica é, pelo endereço: `lumiar.silvea.app` ou o domínio próprio dela.

use std::sync::Arc;

use axum::{extract::FromRequestParts, http::request::Parts};
use serde::Serialize;
use uuid::Uuid;

use crate::{App, Erro, Resposta};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Clinica {
    pub id: Uuid,
    pub slug: String,
    pub nome: String,
    pub cor: String,
    pub suave: String,
    pub logo: Option<String>,
    pub fuso: String,
}

/// Extrator para rotas sem sessão, como a tela de entrar.
pub struct DoEndereco(pub Arc<Clinica>);

impl FromRequestParts<App> for DoEndereco {
    type Rejection = Erro;
    async fn from_request_parts(p: &mut Parts, app: &App) -> Resposta<Self> {
        let endereco = p
            .headers
            .get(axum::http::header::HOST)
            .and_then(|h| h.to_str().ok())
            .map(|h| h.rsplit_once(':').map_or(h, |(nome, _)| nome).to_ascii_lowercase())
            .ok_or(Erro::NaoEncontrado)?;
        app.clinica_do_endereco(endereco).await?.map(Self).ok_or(Erro::NaoEncontrado)
    }
}

impl App {
    async fn clinica_do_endereco(&self, endereco: String) -> Resposta<Option<Arc<Clinica>>> {
        if let Some(c) = self.clinicas.get(&endereco).await {
            return Ok(c);
        }
        let slug = endereco.strip_suffix(self.config.dominio_base.as_str()).and_then(|s| s.strip_suffix('.'));
        let achada: Option<Arc<Clinica>> = sqlx::query_as::<_, Clinica>(
            "select id, slug, nome, cor, suave, logo, fuso from clinica_por_endereco($1, $2)",
        )
        .bind(slug)
        .bind(&endereco)
        .fetch_optional(&self.banco)
        .await?
        .map(Arc::new);
        // Guarda também o "não existe": endereço inventado não pode virar carga no banco.
        self.clinicas.insert(endereco, achada.clone()).await;
        Ok(achada)
    }
}
