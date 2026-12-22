use std::time::Duration;

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderName, HeaderValue, StatusCode, header},
    middleware::from_fn_with_state,
    routing::get,
};
use nucleo::{App, Erro, limites::admite};
use serde_json::{Value, json};
use tower::ServiceBuilder;
use tower_http::{
    compression::{CompressionLayer, CompressionLevel},
    limit::RequestBodyLimitLayer,
    request_id::{MakeRequestUuid, SetRequestIdLayer},
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

const CSP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
    worker-src 'self' blob:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

pub fn todas(app: App, web: &str) -> Router {
    let api = Router::new()
        .merge(identidade::rotas())
        .merge(agenda::rotas())
        .merge(clinico::rotas())
        .fallback(async || Erro::NaoEncontrado)
        .layer(from_fn_with_state(app.clone(), admite))
        .layer(TimeoutLayer::with_status_code(StatusCode::SERVICE_UNAVAILABLE, Duration::from_secs(10)))
        // Fora da conta de simultâneos: ficam abertos o dia inteiro.
        .merge(agenda::rotas_ao_vivo())
        .layer(RequestBodyLimitLayer::new(512 * 1024))
        // Resposta da API pode ter dado de saúde: ninguém no caminho guarda.
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ));

    let telas = ServeDir::new(web)
        .precompressed_br()
        .precompressed_gzip()
        .fallback(ServeFile::new(format!("{web}/index.html")).precompressed_br().precompressed_gzip());
    // O nome do arquivo muda quando o conteúdo muda, então o navegador guarda para sempre.
    let pecas = ServiceBuilder::new()
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        ))
        .service(ServeDir::new(format!("{web}/pecas")).precompressed_br().precompressed_gzip());

    let fixo = |nome: HeaderName, v: &'static str| {
        SetResponseHeaderLayer::overriding(nome, HeaderValue::from_static(v))
    };
    Router::new()
        .route("/saude", get(async || "ok"))
        .route("/pronto", get(pronto))
        .nest("/api/v1", api)
        .nest_service("/pecas", pecas)
        .fallback_service(telas)
        .with_state(app)
        .layer(CompressionLayer::new().quality(CompressionLevel::Fastest))
        .layer(fixo(header::CONTENT_SECURITY_POLICY, CSP))
        .layer(fixo(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(fixo(header::REFERRER_POLICY, "same-origin"))
        .layer(fixo(
            HeaderName::from_static("permissions-policy"),
            "camera=(), geolocation=(), microphone=(self)",
        ))
        // Sem endereço completo no registro: a busca leva nome de paciente.
        .layer(TraceLayer::new_for_http().make_span_with(|p: &axum::http::Request<_>| {
            tracing::info_span!("pedido", metodo = %p.method(), rota = %p.uri().path(),
                id = p.headers().get("x-request-id").and_then(|v| v.to_str().ok()).unwrap_or(""))
        }))
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
}

/// Diz ao balanceador se este servidor pode receber gente.
async fn pronto(State(app): State<App>) -> Result<Json<Value>, Erro> {
    sqlx::query("select 1").execute(&app.banco).await?;
    Ok(Json(json!({
        "vagas_livres": app.limites.livres(),
        "telas_abertas": app.eventos.telas(),
        "conexoes": app.banco.size(),
        "conexoes_livres": app.banco.num_idle(),
    })))
}
