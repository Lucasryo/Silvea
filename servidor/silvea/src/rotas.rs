use std::{collections::HashMap, sync::Arc, time::Duration};

use axum::{
    Json, Router,
    body::Body,
    extract::{MatchedPath, Query, State},
    http::{HeaderName, HeaderValue, Request, StatusCode, header},
    middleware::{Next, from_fn, from_fn_with_state},
    response::{IntoResponse, Response},
    routing::get,
};
use ia::Ia;
use nucleo::{
    App, Erro,
    desfazer::{self, Motor},
    limites::admite,
    medidas::{mede, visita},
    vigia::vigia,
};
use serde_json::{Value, json};
use tower::{ServiceBuilder, util::MapRequestLayer};
use tower_http::{
    catch_panic::CatchPanicLayer,
    classify::ServerErrorsFailureClass,
    compression::{
        CompressionLayer, CompressionLevel, DefaultPredicate, Predicate as _, predicate::NotForContentType,
    },
    limit::RequestBodyLimitLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    services::{ServeDir, ServeFile, fs::ServeFileSystemResponseBody},
    set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};

use crate::{comercio, distancia, fichas, online, site};

const CSP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
    frame-src 'self' blob:; worker-src 'self' blob:; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// Como cada área volta atrás. Área nova entra aqui, e o teste em `cobertura` cobra o que faltar.
pub fn motor() -> Arc<Motor> {
    Motor::novo(vec![
        agenda::area(),
        clinico::area(),
        financeiro::area(),
        operacao::area(),
        documentos::area(),
        identidade::area(),
        relatorios::area(),
        recibos::area(),
        fichas::area(),
        comercio::area(),
        online::area(),
        areas::area(),
        ligacoes::area(),
        nutricao::area(),
        veterinaria::area(),
        vigilancia::area(),
        imagens::area(),
        video::area(),
        distancia::area(),
    ])
}

/// Quem emite as notas de serviço. O de verdade entra aqui quando houver certificado para provar.
pub fn emissor() -> recibos::Porta {
    Arc::new(recibos::Desligado)
}

/// A página vai sempre inteira. Pela data, a de uma versão mais antiga parece que não mudou: depois de voltar atrás, o
/// navegador ficaria com a página da versão que saiu, que pede peça que não existe mais, e a tela não abriria.
fn sem_data(mut p: Request<Body>) -> Request<Body> {
    p.headers_mut().remove(header::IF_MODIFIED_SINCE);
    p
}

pub fn todas(app: App, web: &str, ia: Ia) -> Router {
    let motor = motor();
    let vitrine = plataforma::Vitrine::nova(&app);
    let api = Router::new()
        .merge(identidade::rotas())
        .merge(agenda::rotas())
        .merge(clinico::rotas())
        .merge(financeiro::rotas())
        .merge(operacao::rotas())
        .merge(documentos::rotas())
        .merge(assinatura::rotas())
        .merge(relatorios::rotas())
        .merge(recibos::rotas(emissor()))
        .merge(comercial::rotas())
        .merge(sala::rotas())
        .merge(cadastro::rotas())
        .merge(ia::rotas(ia))
        .merge(online::rotas())
        .merge(areas::rotas())
        .merge(ligacoes::rotas(online::vagas_livres))
        .merge(nutricao::rotas())
        .merge(veterinaria::rotas())
        .merge(vigilancia::rotas())
        .merge(imagens::rotas())
        .merge(video::rotas())
        .merge(distancia::rotas())
        .merge(desfazer::rotas(motor.clone()))
        .merge(plataforma::rotas(&app))
        .merge(plataforma::rota_do_tropeco())
        .merge(plataforma::rotas_da_assinatura(&app))
        .merge(plataforma::rotas_da_abertura(&app))
        .merge(plataforma::rota_da_oferta(vitrine.clone()))
        .fallback(async || Erro::NaoEncontrado)
        .layer(from_fn_with_state((app.clone(), motor.clone()), desfazer::camada))
        .layer(from_fn_with_state(app.clone(), admite))
        // Fora da conta de simultâneos: entrar tem fila própria, e a tela ao vivo fica aberta o dia inteiro.
        .merge(identidade::rota_de_entrar())
        .merge(agenda::rotas_ao_vivo().layer(from_fn_with_state(app.clone(), vigia)))
        .layer(RequestBodyLimitLayer::new(512 * 1024))
        // Arquivo passa dos 512 KB e demora: cada rota destas tem o próprio teto e a própria fila.
        .merge(cadastro::rotas_de_arquivo())
        // O extrato é arquivo e também tem volta.
        .merge(
            financeiro::rotas_de_arquivo().layer(from_fn_with_state((app.clone(), motor), desfazer::camada)),
        )
        .merge(imagens::rotas_de_arquivo())
        // No endereço `painel` só a plataforma responde, e só lá ela responde.
        .layer(from_fn_with_state(app.clone(), plataforma::separa))
        // Por fora de tudo o que é nosso: conta também o que foi recusado antes de chegar à rota.
        .layer(from_fn_with_state(app.clone(), mede))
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
            .map_request(sem_data)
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
        // Quem está com a tela aberta desde antes da troca ainda pede as peças da versão que saiu: o `troca.sh` guarda ao lado.
        .service(
            ServeDir::new(format!("{web}/pecas"))
                .precompressed_br()
                .precompressed_gzip()
                .fallback(ServeDir::new(format!("{web}-antes")).precompressed_br().precompressed_gzip()),
        );

    // As imagens dos e-mails: abrem sem entrar e dentro do correio de quem recebeu, que é outro site. O arquivo é o mesmo
    // para todos, e carta antiga continua pedindo o dela: troca de capa ganha nome novo, e o de antes fica.
    let correio = ServiceBuilder::new()
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            |r: &axum::http::Response<ServeFileSystemResponseBody>| {
                let guarda = r.status().is_success() || r.status() == StatusCode::NOT_MODIFIED;
                Some(HeaderValue::from_static(if guarda { "public, max-age=2592000" } else { "no-store" }))
            },
        ))
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("cross-origin-resource-policy"),
            HeaderValue::from_static("cross-origin"),
        ))
        .service(ServeDir::new(format!("{web}/correio")));

    let abridor = HeaderName::from_static("cross-origin-opener-policy");
    let ligar_ia = ServiceBuilder::new()
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-cache"),
        ))
        .layer(SetResponseHeaderLayer::overriding(abridor.clone(), HeaderValue::from_static("unsafe-none")))
        .map_request(sem_data)
        .service(ServeFile::new(format!("{web}/index.html")).precompressed_br().precompressed_gzip());

    let fixo = |nome: HeaderName, v: &'static str| {
        SetResponseHeaderLayer::overriding(nome, HeaderValue::from_static(v))
    };
    let seguro = app.config.cookie_seguro;
    let paginas = from_fn_with_state(app.clone(), visita);
    let site = site::Site::novo(app.clone(), web, vitrine);
    Router::new()
        .route("/saude", get(async || "ok"))
        .route("/pronto", get(pronto))
        .route("/atende", get(atende))
        .nest("/api/v1", api)
        // O que o QR do papel abre: quem confere não tem sessão, então fica fora da API e da tela.
        .merge(assinatura::rotas_publicas().layer(from_fn_with_state(app.clone(), admite)))
        .merge(plataforma::rota_publica(&app).layer(from_fn_with_state(app.clone(), admite)))
        // Calendário, notícia do WhatsApp e o botão do site: outro programa, sem sessão. O corpo tem teto na própria rota.
        .merge(ligacoes::rotas_publicas(online::vagas_livres).layer(from_fn_with_state(app.clone(), admite)))
        .route(
            "/app.webmanifest",
            get(crate::instalar::manifesto).layer(from_fn_with_state(app.clone(), admite)),
        )
        // O consentimento abre em janela de outro programa, que precisa saber quando ela termina. Só esta tela.
        .route_service("/ligar-ia", ligar_ia)
        .nest_service("/pecas", pecas)
        .nest_service("/correio", correio)
        .fallback_service(telas)
        .with_state(app)
        .layer(from_fn_with_state(site, site::camada))
        .layer(paginas)
        // PDF e zip já vêm apertados: apertar de novo só gasta máquina e esconde o tamanho de quem baixa.
        .layer(
            CompressionLayer::new().quality(CompressionLevel::Fastest).compress_when(
                DefaultPredicate::new()
                    .and(NotForContentType::const_new("application/pdf"))
                    .and(NotForContentType::const_new("application/zip"))
                    .and(NotForContentType::const_new("application/dicom")),
            ),
        )
        // Tropeço num pedido vira resposta de erro, sem derrubar a conexão de quem está junto.
        .layer(CatchPanicLayer::custom(|_: Box<dyn std::any::Any + Send>| {
            Erro::Interno("tropeço no código".into()).into_response()
        }))
        // Arquivo de paciente traz a própria regra, mais dura que esta.
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CSP),
        ))
        .layer(fixo(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(fixo(header::REFERRER_POLICY, "same-origin"))
        .layer(SetResponseHeaderLayer::if_not_present(abridor, HeaderValue::from_static("same-origin")))
        // O botão que roda no site da clínica e as imagens dos e-mails dizem a própria regra. São os únicos.
        .layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("cross-origin-resource-policy"),
            HeaderValue::from_static("same-origin"),
        ))
        .layer(from_fn(aparelhos))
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
                // Recusa por lotação é resposta esperada e vem aos milhares: `medidas` conta, e o aviso sai resumido.
                .on_failure(|f: ServerErrorsFailureClass, demora: Duration, _: &tracing::Span| match f {
                    ServerErrorsFailureClass::StatusCode(StatusCode::SERVICE_UNAVAILABLE) => {}
                    f => tracing::error!(falha = %f, demora_ms = demora.as_millis(), "pedido falhou"),
                }),
        )
        // Volta na resposta: é o código que a pessoa lê para a equipe quando algo falha.
        .layer(PropagateRequestIdLayer::x_request_id())
        // O número do pedido é sempre nosso: o que vem de fora poderia ser qualquer texto.
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(MapRequestLayer::new(|mut p: Request<Body>| {
            p.headers_mut().remove("x-request-id");
            p
        }))
}

/// Câmera, som e tela só onde alguém atende ou é atendido. A televisão da sala, o painel e a página de situação
/// não pedem nenhum dos três, e o navegador nem deixa pedir.
async fn aparelhos(p: Request<Body>, segue: Next) -> Response {
    let alto = p.uri().path().split('/').nth(1).unwrap_or("");
    let regra = if matches!(alto, "tv" | "plataforma" | "situacao") {
        "camera=(), display-capture=(), geolocation=(), microphone=()"
    } else {
        "camera=(self), display-capture=(self), geolocation=(), microphone=(self)"
    };
    let mut r = segue.run(p).await;
    // O site já disse a dele.
    r.headers_mut()
        .entry(HeaderName::from_static("permissions-policy"))
        .or_insert(HeaderValue::from_static(regra));
    r
}

/// `/atende?domain=lumiar.silvea.app`: 200 se há clínica, ou a plataforma, neste endereço. Só por dentro da rede: a
/// porta de https pergunta antes de tirar certificado, e endereço inventado não gasta o limite de quem emite.
async fn atende(
    State(app): State<App>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<StatusCode, Erro> {
    let sim = app.atende(q.get("domain").map_or("", String::as_str)).await?;
    Ok(if sim { StatusCode::OK } else { StatusCode::NOT_FOUND })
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
        let mut tempos = vec![];
        for _ in 0..10 {
            let t = Instant::now();
            let (st, _) = b.pede(0, Cargo::Recepcao, "GET", "/api/v1/eu", None).await;
            assert_eq!(st, StatusCode::OK);
            tempos.push(t.elapsed());
        }
        // A do meio: um soluço da máquina que roda o teste não é a fila segurando ninguém.
        tempos.sort();
        assert!(tempos[5] < Duration::from_millis(400), "{tempos:?}");
        assert!(b.app.limites.entrando() > 20, "a fila precisa estar cheia durante a medida");
        let mut contas = std::collections::HashMap::new();
        for e in entradas {
            *contas.entry(e.await.unwrap().as_u16()).or_insert(0) += 1;
        }
        assert!(contas.keys().all(|c| matches!(c, 422 | 503)), "{contas:?}");
        assert!(contas[&422] > 100, "{contas:?}");
        assert_eq!(b.app.limites.entrando(), 0, "todo lugar volta para a fila");
    }

    /// O Stripe fora do ar abria o alerta de lotação, e a página pública dizia que a Silvea estava com problema.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn servico_de_fora_que_nao_responde_nao_conta_como_lotacao(dono: PgPool) {
        use nucleo::Erro;
        let fora = || Erro::Recusa {
            status: StatusCode::SERVICE_UNAVAILABLE,
            codigo: "cobranca_fora",
            mensagem: "Não abriu.".into(),
            espera: None,
        };
        let b = Banca::nova_com(dono, |app| {
            // Sem rota com nome: o muro das rotas lê o código, e cobraria sessão de uma que só existe aqui.
            Router::new()
                .fallback(async move |u: axum::http::Uri| {
                    if u.path() == "/fora" { fora().into_response() } else { Erro::Cheio.into_response() }
                })
                .layer(from_fn_with_state(app, mede))
        })
        .await;
        assert_eq!(b.pede_com("lumiar", None, "GET", "/fora", None).await.0, 503);
        assert_eq!(b.app.limites.recusas(), 0);
        assert_eq!(b.pede_com("lumiar", None, "GET", "/cheio", None).await.0, 503);
        assert_eq!(b.app.limites.recusas(), 1);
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
    async fn certificado_so_para_quem_existe(dono: PgPool) {
        let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", Ia::nova(None, None))).await;
        let base = b.app.config.dominio_base.clone();
        let casa = b.casas[0].slug;
        for (onde, espera) in [
            (format!("{casa}.{base}"), 200),
            (format!("{}.{base}", casa.to_uppercase()), 200),
            (format!("painel.{base}"), 200),
            (base.clone(), 404),
            (format!("nao-existe.{base}"), 404),
            (format!("a.{casa}.{base}"), 404),
            (format!("{casa}.outro.com.br"), 404),
            ("x%0d%0ay".into(), 404),
            (String::new(), 404),
        ] {
            let r = b.pede_com("painel", None, "GET", &format!("/atende?domain={onde}"), None).await;
            assert_eq!(r.0.as_u16(), espera, "{onde}");
        }
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn cada_endereco_instala_o_seu(dono: PgPool) {
        let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", Ia::nova(None, None))).await;
        let pede = async |onde: &str| b.pede_cru(onde, None, "GET", "/app.webmanifest", None).await;
        let mut nomes = vec![];
        for casa in &b.casas[..2] {
            let (st, h, m) = pede(casa.slug).await;
            assert_eq!(st, StatusCode::OK);
            assert_eq!(h[header::CONTENT_TYPE], "application/manifest+json; charset=utf-8");
            assert_eq!((&m["start_url"], &m["short_name"]), (&json!("/"), &json!("Silvea")));
            // Fica gravado no aparelho e sai sem sessão: nada além do nome que a tela de entrar já mostra.
            assert!(!m.to_string().contains(&casa.id.to_string()));
            nomes.push(m["name"].as_str().unwrap().to_owned());
        }
        assert_ne!(nomes[0], nomes[1], "o nome é o da clínica deste endereço, nunca o da vizinha");
        assert_eq!(pede("painel").await.2["start_url"], "/plataforma/");
        assert_eq!(pede("nao-existe").await.0, StatusCode::NOT_FOUND);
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
    async fn camera_so_onde_alguem_atende_ou_e_atendido(dono: PgPool) {
        let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", Ia::nova(None, None))).await;
        for (rota, deixa) in [
            ("/atendimento/1", true),
            ("/p/abc", true),
            ("/tv/abc", false),
            ("/plataforma", false),
            ("/situacao", false),
        ] {
            let (_, h, _) = b.pede_arquivo(0, Cargo::Profissional, "GET", rota, vec![]).await;
            let regra = h["permissions-policy"].to_str().unwrap();
            assert_eq!(regra.contains("camera=(self)"), deixa, "{rota}: {regra}");
            assert_eq!(regra.contains("microphone=(self)"), deixa, "{rota}: {regra}");
        }
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn arquivo_passa_e_o_resto_continua_curto(dono: PgPool) {
        let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", Ia::nova(None, None))).await;
        let nair = b.casas[0].paciente;
        let mut pdf = b"%PDF-1.7\n".to_vec();
        pdf.resize(2 << 20, b'x');
        let rota = format!("/api/v1/pacientes/{nair}/anexos/enviar?tipo=laudo&titulo=Raio%20X");
        let (st, _, r) = b.pede_arquivo(0, Cargo::Profissional, "POST", &rota, pdf.clone()).await;
        assert_eq!(st, StatusCode::CREATED);
        let id = serde_json::from_slice::<Value>(&r).unwrap()["id"].as_str().unwrap().to_owned();
        let rota = format!("/api/v1/anexos/{id}/arquivo");
        let (st, h, r) = b.pede_arquivo(0, Cargo::Profissional, "GET", &rota, vec![]).await;
        assert!(st == StatusCode::OK && r == pdf);
        assert_eq!(h[header::CONTENT_SECURITY_POLICY], "default-src 'none'; sandbox");
        assert_eq!(h[header::CACHE_CONTROL], "no-store");
        // Como o navegador pede: arquivo chega inteiro e com o tamanho, e JSON chega apertado.
        let gzip = [(header::ACCEPT_ENCODING, "gzip, br")];
        let (_, h, r) = b.pede_como(0, Cargo::Profissional, "GET", &rota, vec![], &gzip).await;
        assert!(r == pdf && !h.contains_key(header::CONTENT_ENCODING));
        assert_eq!(h[header::CONTENT_LENGTH], pdf.len().to_string());
        let pin = serde_json::to_vec(&json!({ "pin": apoio::PIN })).unwrap();
        let (st, h, r) = b.pede_como(0, Cargo::Gerencia, "POST", "/api/v1/levar", pin, &gzip).await;
        assert_eq!(
            (st, &h[header::CONTENT_TYPE]),
            (StatusCode::OK, &HeaderValue::from_static("application/zip"))
        );
        // O fim do zip é o índice dele: se veio, veio tudo.
        assert!(r.starts_with(b"PK") && r[r.len() - 22..].starts_with(b"PK\x05\x06"));
        let (_, h, r) =
            b.pede_como(0, Cargo::Gerencia, "GET", "/api/v1/municipios?uf=MG", vec![], &gzip).await;
        assert!(h.contains_key(header::CONTENT_ENCODING) && r.len() < 20_000, "{}", r.len());
        // O mesmo pedido passa curto (404: é uma ficha só) e para no teto quando vem com 600 KB de enchimento.
        let par = |n: usize| Some(json!({ "um": nair, "outro": nair, "enche": "x".repeat(n) }));
        for (n, espera) in [(10, StatusCode::NOT_FOUND), (600 << 10, StatusCode::UNPROCESSABLE_ENTITY)] {
            let r = b.pede(0, Cargo::Gerencia, "POST", "/api/v1/repetidos/recusar", par(n)).await;
            assert_eq!(r.0, espera, "só as rotas de arquivo aceitam corpo grande");
        }
        // No endereço da plataforma nada disto existe.
        let token = &b.casas[0].pessoas[&Cargo::Gerencia].token;
        for r in [rota.as_str(), "/api/v1/importacoes", "/api/v1/repetidos"] {
            assert_eq!(
                b.pede_com("painel", Some(token), "GET", r, None).await.0,
                StatusCode::NOT_FOUND,
                "{r}"
            );
        }
    }

    fn biscoito(h: &axum::http::HeaderMap) -> String {
        h[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_owned()
    }

    /// Uma pessoa da Silvea, com senha e segundo fator. Devolve a sessão dela.
    async fn entra_no_painel(b: &Banca) -> String {
        let hash = nucleo::senha::embaralha("senha só deste teste".into()).await.unwrap();
        sqlx::query("insert into plataforma_usuarios (id, nome, email, senha_hash) values ($1, 'Equipe', 'equipe@silvea.exemplo', $2)")
            .bind(nucleo::novo_id()).bind(hash).execute(&b.dono).await.unwrap();
        let manda = async |onde: &str, cookie: Option<&str>, rota: &str, corpo: Value| {
            b.pede_cru(onde, cookie, "POST", &format!("/api/v1{rota}"), Some(corpo)).await
        };
        let e = json!({ "email": "equipe@silvea.exemplo", "senha": "senha só deste teste" });
        let passe = manda("painel", None, "/plataforma/entrar", e).await.2["passe"].clone();
        let l = manda("painel", None, "/plataforma/entrar/ligar", json!({ "passe": passe })).await.2;
        let c = json!({ "passe": passe, "codigo": apoio::codigo_de(&l["segredo"], 0) });
        biscoito(&manda("painel", None, "/plataforma/entrar/codigo", c).await.1)
    }

    /// Quem atende sozinho: a dona nasce gerência, põe o próprio registro e só então lê prontuário e atende.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn quem_trabalha_sozinho_poe_o_registro_e_atende(dono: PgPool) {
        let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", Ia::nova(None, None))).await;
        let painel = entra_no_painel(&b).await;
        for (slug, area, conselho, primeiro) in [
            ("horta", "nutricao", "CRN", "Primeira consulta"),
            ("ipe", "psicologia", "CRP", "Primeira conversa"),
        ] {
            let nova = json!({ "nome": "Consultório Exemplo", "slug": slug, "plano": "essencial", "areas": [area], "jeito": "sozinho",
                "responsavel": "Lia Fontes", "email": "lia@exemplo.exemplo" });
            let pede =
                async |onde: &str, quem: Option<&str>, metodo: &str, rota: &str, corpo: Option<Value>| {
                    b.pede_cru(onde, quem, metodo, &format!("/api/v1{rota}"), corpo).await
                };
            let r = pede("painel", Some(&painel), "POST", "/plataforma/clinicas", Some(nova)).await.2;
            let e = json!({ "email": "lia@exemplo.exemplo", "senha": r["senha_inicial"] });
            let lia = biscoito(&pede(slug, None, "POST", "/entrar", Some(e)).await.1);
            let t = json!({ "atual": r["senha_inicial"], "nova": "a senha que Lia escolheu 7" });
            assert_eq!(pede(slug, Some(&lia), "PUT", "/eu/senha", Some(t)).await.0, StatusCode::NO_CONTENT);

            let eu = async || pede(slug, Some(&lia), "GET", "/eu", None).await.2;
            let pode = |eu: &Value, p: &str| eu["permissoes"].as_array().unwrap().contains(&json!(p));
            let antes = eu().await;
            assert_eq!((&antes["area"], &antes["jeito"]), (&json!(area), &json!("sozinho")), "{antes}");
            assert!(!pode(&antes, "VerProntuario") && !pode(&antes, "EditarProntuario"), "{antes}");

            // Sem o registro a gerência não vira quem atende: é ele que abre o prontuário.
            let mut p = json!({ "nome": "Lia Fontes", "usuario_id": antes["usuario"]["id"] });
            let (st, _, e) = pede(slug, Some(&lia), "POST", "/profissionais", Some(p.clone())).await;
            assert_eq!(
                (st, &e["erro"]["codigo"]),
                (StatusCode::UNPROCESSABLE_ENTITY, &json!("falta_conselho")),
                "{e}"
            );
            assert!(!pode(&eu().await, "VerProntuario"), "a recusa não deixa nada pela metade");
            for (k, v) in [("conselho", conselho), ("numero", "12345"), ("uf", "SP")] {
                p[k] = json!(v);
            }
            let (st, _, quem) = pede(slug, Some(&lia), "POST", "/profissionais", Some(p)).await;
            assert_eq!(st, StatusCode::CREATED, "{quem}");

            let agora = eu().await;
            assert_eq!(agora["area"], area, "{agora}");
            assert!(
                pode(&agora, "VerProntuario") && pode(&agora, "EditarProntuario"),
                "vale no pedido seguinte: {agora}"
            );

            // Marca na primeira vaga do primeiro atendimento da profissão dela.
            let n = json!({ "nome": "Paciente Exemplo" });
            let nair = pede(slug, Some(&lia), "POST", "/pacientes", Some(n)).await.2;
            let agenda = pede(slug, Some(&lia), "GET", "/agenda/catalogo", None).await.2;
            let tipo = &agenda["tipos"][0];
            assert_eq!((&tipo["nome"], &tipo["preco"]), (&json!(primeiro), &Value::Null), "{agenda}");
            let hoje = time::OffsetDateTime::now_utc().date();
            let rota = format!("/agenda/vagas?tipo_id={}&de={hoje}&dias=14", tipo["id"].as_str().unwrap());
            let vagas = pede(slug, Some(&lia), "GET", &rota, None).await.2;
            assert_eq!(vagas["itens"][0]["profissional_id"], quem["id"], "{vagas}");
            let c = json!({ "paciente_id": nair["id"], "profissional_id": quem["id"], "tipo_id": tipo["id"], "inicio": vagas["itens"][0]["inicio"] });
            let (st, _, c) = pede(slug, Some(&lia), "POST", "/agenda/compromissos", Some(c)).await;
            assert_eq!(st, StatusCode::CREATED, "{c}");
            // Atender é do dia: quem apareceu sem hora marcada entra agora.
            let agora =
                time::OffsetDateTime::now_utc().format(&time::format_description::well_known::Rfc3339);
            let c = json!({ "paciente_id": nair["id"], "profissional_id": quem["id"], "tipo_id": tipo["id"], "inicio": agora.unwrap(), "encaixe": true });
            let (st, _, c) = pede(slug, Some(&lia), "POST", "/agenda/compromissos", Some(c)).await;
            assert_eq!(st, StatusCode::CREATED, "{c}");
            let a = json!({ "compromisso_id": c["id"] });
            let (st, _, a) = pede(slug, Some(&lia), "POST", "/atendimentos", Some(a)).await;
            assert_eq!(st, StatusCode::CREATED, "{a}");
        }
    }

    /// Da Plataforma ao primeiro horário marcado, só pelas rotas, como uma clínica de verdade.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn clinica_nova_chega_ao_primeiro_horario(dono: PgPool) {
        let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", Ia::nova(None, None))).await;
        let painel = entra_no_painel(&b).await;
        let manda = async |onde: &str, cookie: Option<&str>, rota: &str, corpo: Value| {
            b.pede_cru(onde, cookie, "POST", &format!("/api/v1{rota}"), Some(corpo)).await
        };
        let nova = json!({ "nome": "Ipê Fisioterapia", "slug": "ipe", "plano": "clinica", "areas": ["fisioterapia"], "responsavel": "Lia Fontes", "email": "lia@ipe.exemplo" });
        let (st, _, r) = manda("painel", Some(&painel), "/plataforma/clinicas", nova).await;
        assert_eq!(st, StatusCode::CREATED, "{r}");

        let e = json!({ "email": "lia@ipe.exemplo", "senha": r["senha_inicial"] });
        let (st, h, _) = manda("ipe", None, "/entrar", e).await;
        assert_eq!(st, StatusCode::NO_CONTENT);
        let lia = biscoito(&h);
        // A senha da estreia só serve para escolher a própria.
        let (st, _, e) = manda("ipe", Some(&lia), "/pacientes", json!({ "nome": "Paciente Exemplo" })).await;
        assert_eq!((st, &e["erro"]["codigo"]), (StatusCode::FORBIDDEN, &json!("troque_a_senha")));
        let t = json!({ "atual": r["senha_inicial"], "nova": "a senha que Lia escolheu 7" });
        assert_eq!(
            b.pede_cru("ipe", Some(&lia), "PUT", "/api/v1/eu/senha", Some(t)).await.0,
            StatusCode::NO_CONTENT
        );
        let le =
            async |rota: &str| b.pede_cru("ipe", Some(&lia), "GET", &format!("/api/v1{rota}"), None).await.2;
        let p = json!({ "nome": "Dr. Caio Reis", "email": "caio@ipe.exemplo", "cargo": "Profissional", "senha": "outra senha de teste 9" });
        let (st, _, caio) = manda("ipe", Some(&lia), "/equipe", p).await;
        assert_eq!(st, StatusCode::CREATED, "{caio}");
        let (st, _, quem) = manda(
            "ipe",
            Some(&lia),
            "/profissionais",
            json!({ "nome": "Dr. Caio Reis", "usuario_id": caio["id"], "conselho": "CREFITO", "numero": "12345", "uf": "SP" }),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "{quem}");
        let (st, _, nair) =
            manda("ipe", Some(&lia), "/pacientes", json!({ "nome": "Paciente Exemplo" })).await;
        assert_eq!(st, StatusCode::CREATED, "{nair}");
        let d = json!({ "versao": 1, "nome": "Ipê Movimento", "endereco": "Rua dos Ipês, 10" });
        let cru = async |metodo: &str, rota: &str, corpo| {
            b.pede_cru("ipe", Some(&lia), metodo, &format!("/api/v1{rota}"), corpo).await.2
        };
        assert_eq!(cru("GET", "/clinica", None).await["nome"], "Ipê Fisioterapia");
        assert_eq!(cru("PUT", "/clinica/dados", Some(d)).await["versao"], 2);
        let c = b.pede_com("ipe", None, "GET", "/api/v1/clinica", None).await.1;
        assert_eq!(c["nome"], "Ipê Movimento", "a memória foi trocada");
        let mut campos: Vec<_> = c.as_object().unwrap().keys().map(String::as_str).collect();
        campos.sort_unstable();
        // Só isto para quem não entrou: nem marca, nem registro, nem as áreas.
        assert_eq!(campos, ["chave", "fuso", "id", "nome", "recupera", "slug"], "{c}");
        // A primeira vaga já aparece: tipos e horário vieram do que a clínica nasceu tendo.
        let hoje = time::OffsetDateTime::now_utc().date();
        let vagas = le(&format!(
            "/agenda/vagas?tipo_id={}&de={hoje}&dias=14",
            quem["tipos"][0]["id"].as_str().unwrap()
        ))
        .await;
        let vaga = &vagas["itens"][0];
        assert_eq!(vaga["profissional_id"], quem["id"], "{vagas}");
        let c = json!({ "paciente_id": nair["id"], "profissional_id": quem["id"], "tipo_id": quem["tipos"][0]["id"], "inicio": vaga["inicio"] });
        let (st, _, c) = manda("ipe", Some(&lia), "/agenda/compromissos", c).await;
        assert_eq!((st, &c["situacao"]), (StatusCode::CREATED, &json!("marcado")), "{c}");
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
