use std::time::Duration;

use axum::{
    Json, Router,
    body::Body,
    extract::{MatchedPath, State},
    http::{HeaderName, HeaderValue, Request, StatusCode, header},
    middleware::from_fn_with_state,
    response::IntoResponse,
    routing::get,
};
use ia::Ia;
use nucleo::{App, Erro, limites::admite, vigia::vigia};
use serde_json::{Value, json};
use tower::{ServiceBuilder, util::MapRequestLayer};
use tower_http::{
    catch_panic::CatchPanicLayer,
    classify::ServerErrorsFailureClass,
    compression::{CompressionLayer, CompressionLevel},
    limit::RequestBodyLimitLayer,
    request_id::{MakeRequestUuid, SetRequestIdLayer},
    services::{ServeDir, ServeFile, fs::ServeFileSystemResponseBody},
    set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};

const CSP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
    frame-src 'self' blob:; worker-src 'self' blob:; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

pub fn todas(app: App, web: &str, ia: Ia) -> Router {
    let api = Router::new()
        .merge(identidade::rotas())
        .merge(agenda::rotas())
        .merge(clinico::rotas())
        .merge(financeiro::rotas())
        .merge(operacao::rotas())
        .merge(documentos::rotas())
        .merge(relatorios::rotas())
        .merge(comercial::rotas())
        .merge(sala::rotas())
        .merge(ia::rotas(ia))
        .merge(plataforma::rotas(&app))
        .fallback(async || Erro::NaoEncontrado)
        .layer(from_fn_with_state(app.clone(), admite))
        // Fora da conta de simultâneos: entrar tem fila própria, e a tela ao vivo fica aberta o dia inteiro.
        .merge(identidade::rota_de_entrar())
        .merge(agenda::rotas_ao_vivo().layer(from_fn_with_state(app.clone(), vigia)))
        // No endereço `painel` só a plataforma responde, e só lá ela responde.
        .layer(from_fn_with_state(app.clone(), plataforma::separa))
        .layer(RequestBodyLimitLayer::new(512 * 1024))
        // Resposta da API pode ter dado de saúde: ninguém no caminho guarda.
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ));

    // A página inicial aponta para as peças: guardada velha, abriria uma versão que já saiu do ar.
    let telas =
        ServiceBuilder::new()
            .layer(SetResponseHeaderLayer::if_not_present(
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-cache"),
            ))
            .service(ServeDir::new(web).precompressed_br().precompressed_gzip().fallback(
                ServeFile::new(format!("{web}/index.html")).precompressed_br().precompressed_gzip(),
            ));
    // O nome do arquivo muda quando o conteúdo muda, então o navegador guarda para sempre. Só o que existe:
    // na troca de versão, um "não achei" guardado por um ano deixaria a tela quebrada para a pessoa.
    let pecas = ServiceBuilder::new()
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            |r: &axum::http::Response<ServeFileSystemResponseBody>| {
                Some(HeaderValue::from_static(match r.status() {
                    StatusCode::OK | StatusCode::PARTIAL_CONTENT | StatusCode::NOT_MODIFIED => {
                        "public, max-age=31536000, immutable"
                    }
                    _ => "no-store",
                }))
            },
        ))
        .service(ServeDir::new(format!("{web}/pecas")).precompressed_br().precompressed_gzip());

    let fixo = |nome: HeaderName, v: &'static str| {
        SetResponseHeaderLayer::overriding(nome, HeaderValue::from_static(v))
    };
    let seguro = app.config.cookie_seguro;
    let recusas = app.clone();
    Router::new()
        .route("/saude", get(async || "ok"))
        .route("/pronto", get(pronto))
        .nest("/api/v1", api)
        .nest_service("/pecas", pecas)
        .fallback_service(telas)
        .with_state(app)
        .layer(CompressionLayer::new().quality(CompressionLevel::Fastest))
        // Tropeço num pedido vira resposta de erro, sem derrubar a conexão de quem está junto.
        .layer(CatchPanicLayer::custom(|_: Box<dyn std::any::Any + Send>| {
            Erro::Interno("tropeço no código".into()).into_response()
        }))
        .layer(fixo(header::CONTENT_SECURITY_POLICY, CSP))
        .layer(fixo(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(fixo(header::REFERRER_POLICY, "same-origin"))
        .layer(fixo(HeaderName::from_static("cross-origin-opener-policy"), "same-origin"))
        .layer(fixo(HeaderName::from_static("cross-origin-resource-policy"), "same-origin"))
        .layer(fixo(
            HeaderName::from_static("permissions-policy"),
            "camera=(), geolocation=(), microphone=(self)",
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::STRICT_TRANSPORT_SECURITY,
            seguro.then(|| HeaderValue::from_static("max-age=31536000; includeSubDomains")),
        ))
        .layer(
            TraceLayer::new_for_http()
                // Sem o endereço que veio: a busca leva nome de paciente, e endereço digitado leva qualquer
                // coisa. Vai o desenho da rota.
                .make_span_with(|p: &Request<_>| {
                    let rota = p.extensions().get::<MatchedPath>().map_or("tela", MatchedPath::as_str);
                    let id = p.headers().get("x-request-id").and_then(|v| v.to_str().ok()).unwrap_or("");
                    tracing::info_span!("pedido", metodo = %p.method(), rota, id)
                })
                // Recusa por lotação é resposta esperada e vem aos milhares: conta, e o aviso sai resumido.
                .on_failure(
                    move |f: ServerErrorsFailureClass, demora: Duration, _: &tracing::Span| match f {
                        ServerErrorsFailureClass::StatusCode(StatusCode::SERVICE_UNAVAILABLE) => {
                            recusas.limites.conta_recusa();
                        }
                        f => tracing::error!(falha = %f, demora_ms = demora.as_millis(), "pedido falhou"),
                    },
                ),
        )
        // O número do pedido é sempre nosso: o que vem de fora poderia ser qualquer texto.
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(MapRequestLayer::new(|mut p: Request<Body>| {
            p.headers_mut().remove("x-request-id");
            p
        }))
}

/// Diz ao balanceador se este servidor pode receber gente.
async fn pronto(State(app): State<App>) -> Result<Json<Value>, Erro> {
    sqlx::query("select 1").execute(&app.banco).await?;
    Ok(Json(json!({
        "vagas_livres": app.limites.livres(),
        "entrando": app.limites.entrando(),
        "recusas": app.limites.recusas(),
        "memoria_mb": memoria_mb().await,
        "telas_abertas": app.eventos.telas(),
        "conexoes": app.banco.size(),
        "conexoes_livres": app.banco.num_idle(),
    })))
}

/// Memória do programa agora, como o Linux conta. `null` onde não houver `/proc`.
async fn memoria_mb() -> Option<u64> {
    let t = tokio::fs::read_to_string("/proc/self/status").await.ok()?;
    let kb: u64 =
        t.lines().find_map(|l| l.strip_prefix("VmRSS:"))?.split_whitespace().next()?.parse().ok()?;
    Some(kb / 1024)
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use std::time::Instant;

    use apoio::Banca;
    use nucleo::{Cargo, eventos};
    use sqlx::PgPool;

    use super::*;

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn fila_da_senha_lotada_nao_atrasa_quem_ja_entrou(dono: PgPool) {
        let b = std::sync::Arc::new(
            Banca::nova_com(dono, |app| todas(app, "/nao-existe", Ia::nova(None, None))).await,
        );
        let entradas: Vec<_> = (0..400)
            .map(|i| {
                let b = b.clone();
                tokio::spawn(async move {
                    let c = json!({ "email": format!("p{i}@lumiar.exemplo"), "senha": "qualquer uma" });
                    b.pede_com("lumiar", None, "POST", "/api/v1/entrar", Some(c)).await.0
                })
            })
            .collect();
        while b.app.limites.entrando() < 50 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        for _ in 0..10 {
            let t = Instant::now();
            let (st, _) = b.pede(0, Cargo::Recepcao, "GET", "/api/v1/eu", None).await;
            assert_eq!(st, StatusCode::OK);
            assert!(t.elapsed() < Duration::from_millis(400), "{:?}", t.elapsed());
        }
        assert!(b.app.limites.entrando() > 20, "a fila precisa estar cheia durante a medida");
        let mut contas = std::collections::HashMap::new();
        for e in entradas {
            *contas.entry(e.await.unwrap().as_u16()).or_insert(0) += 1;
        }
        assert!(contas.keys().all(|c| matches!(c, 422 | 503)), "{contas:?}");
        assert!(contas[&422] > 100, "{contas:?}");
        assert_eq!(b.app.limites.entrando(), 0, "todo lugar volta para a fila");
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn painel_e_clinica_nao_se_misturam(dono: PgPool) {
        let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", Ia::nova(None, None))).await;
        let entra = json!({ "email": "a@b", "senha": "x" });
        for (rota, corpo) in
            [("/api/v1/plataforma/eu", None), ("/api/v1/plataforma/entrar", Some(entra.clone()))]
        {
            let metodo = if corpo.is_some() { "POST" } else { "GET" };
            let r = b.pede(0, Cargo::Gerencia, metodo, rota, corpo.clone()).await;
            assert_eq!(r.0, StatusCode::NOT_FOUND, "na clínica a plataforma não existe: {rota}");
            let token = &b.casas[0].pessoas[&Cargo::Gerencia].token;
            let r = b.pede_com("painel", Some(token), metodo, rota, corpo).await;
            assert!(matches!(r.0.as_u16(), 401 | 422), "sessão de clínica não vale aqui: {rota} {}", r.0);
        }
        let token = &b.casas[0].pessoas[&Cargo::Gerencia].token;
        for rota in
            ["clinica", "eu", "agenda?dia=2026-12-21", "pacientes", "painel", "ao-vivo", "orcamentos", "nada"]
        {
            let r = b.pede_com("painel", Some(token), "GET", &format!("/api/v1/{rota}"), None).await;
            assert_eq!(r.0, StatusCode::NOT_FOUND, "{rota}");
        }
        assert_eq!(
            b.pede_com("painel", None, "POST", "/api/v1/entrar", Some(entra)).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(b.pede(0, Cargo::Gerencia, "GET", "/api/v1/painel", None).await.0, StatusCode::OK);
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn tela_ao_vivo_fecha_quando_o_acesso_acaba(dono: PgPool) {
        let teste = Router::new().route(
            "/ao-vivo",
            get(
                async || Body::from_stream(futures_util::stream::pending::<Result<String, std::io::Error>>()),
            ),
        );
        let b =
            Banca::nova_com(dono, |app| teste.layer(from_fn_with_state(app.clone(), vigia)).with_state(app))
                .await;
        let ouvinte = tokio::spawn(eventos::ouve(b.app.clone()));
        let tela = async |c| {
            tokio::time::timeout(Duration::from_secs(8), b.pede(0, c, "GET", "/ao-vivo", None)).await
        };
        let corta = async {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let p = b.casas[0].pessoas[&Cargo::Recepcao].id;
            sqlx::query("delete from sessoes where usuario_id = $1").bind(p).execute(&b.dono).await.unwrap();
            // Como se outro servidor tivesse cortado: só o aviso do banco chega aqui.
            let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
            eventos::publica(&mut tx, b.casas[0].id, "sessao", p, 0).await.unwrap();
            tx.commit().await.unwrap();
        };
        let (cortada, outra, ()) = tokio::join!(tela(Cargo::Recepcao), tela(Cargo::Profissional), corta);
        assert!(cortada.is_ok(), "a tela de quem saiu precisa fechar");
        assert!(outra.is_err(), "a tela dos outros continua");
        ouvinte.abort();
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn peca_que_nao_existe_nao_fica_guardada(dono: PgPool) {
        use tower::ServiceExt;
        let mut guardada = None;
        let b = Banca::nova_com(dono, |app| {
            let r = todas(app, "/nao-existe", Ia::nova(None, None));
            guardada = Some(r.clone());
            r
        })
        .await;
        let r = guardada
            .unwrap()
            .oneshot(
                Request::get("/pecas/velha.js")
                    .header("host", "lumiar.localhost")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::NOT_FOUND);
        assert_eq!(r.headers()[header::CACHE_CONTROL], "no-store");
        assert!(!r.headers().contains_key(header::STRICT_TRANSPORT_SECURITY), "sem https no teste");
        drop(b);
    }
}
