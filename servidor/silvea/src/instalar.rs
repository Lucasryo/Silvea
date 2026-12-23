//! `/app.webmanifest`: o cartão que o navegador lê para instalar a Silvea no aparelho. Sai do servidor, e não de um
//! arquivo, porque cada clínica tem o seu endereço: quem trabalha em duas instala as duas e sabe qual é qual.
//! O navegador pede sem a sessão da pessoa, então aqui só entra o que a tela de entrar já mostra.

use axum::{
    Json,
    extract::{FromRequestParts, Request, State},
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use nucleo::{App, Resposta, clinica::DoEndereco};
use serde_json::{Value, json};

fn cartao(nome: &str, inicio: &str, atalhos: &Value) -> Value {
    json!({
        "id": inicio, "start_url": inicio, "scope": "/",
        "name": nome, "short_name": "Silvea", "lang": "pt-BR", "dir": "ltr",
        "display": "standalone",
        "background_color": "#FFFFFF", "theme_color": "#FFFFFF",
        "categories": ["medical", "business"],
        "icons": [
            { "src": "/app/icone-192.png", "sizes": "192x192", "type": "image/png" },
            { "src": "/app/icone-512.png", "sizes": "512x512", "type": "image/png" },
            { "src": "/app/mascara-512.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable" },
        ],
        "shortcuts": atalhos,
    })
}

pub async fn manifesto(State(app): State<App>, p: Request) -> Resposta<Response> {
    let c = if app.no_painel(p.headers()) {
        cartao("Silvea, painel da equipe", "/plataforma/", &json!([]))
    } else {
        let (mut partes, _) = p.into_parts();
        let DoEndereco(c) = DoEndereco::from_request_parts(&mut partes, &app).await?;
        // Segurar o dedo no ícone. Só telas que existem em toda profissão: quem não alcança cai na primeira dela.
        let atalhos = json!([{ "name": "Hoje", "url": "/hoje" }, { "name": "Agenda", "url": "/agenda" }]);
        cartao(&format!("Silvea, {}", c.nome), "/", &atalhos)
    };
    let mut r = Json(c).into_response();
    r.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/manifest+json; charset=utf-8"));
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    Ok(r)
}
