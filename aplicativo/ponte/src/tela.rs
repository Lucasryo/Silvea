//! A tela deste computador, em `http://127.0.0.1:11113`. Só atende a própria máquina.
//!
//! Um site aberto no mesmo navegador poderia tentar mandar aqui (CSRF) ou fingir ser este endereço (DNS rebinding).
//! Por isso todo pedido confere o `Host`, e todo pedido que muda algo exige o cabeçalho `x-ponte`, que outro site só
//! mandaria com uma permissão que nunca damos.

use std::io;
use std::net::{Ipv4Addr, TcpListener};
use std::sync::Arc;

use axum::Router;
use axum::extract::{DefaultBodyLimit, Json, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::ponte::Ponte;
use crate::{diagnostico, lugar};

pub const PORTA: u16 = 11113;

#[derive(Clone)]
struct Casa {
    ponte: Arc<Ponte>,
    porta: u16,
}

/// Abre a tela numa linha dela. Volta a porta, que o terminal lê em `tela.json`.
pub fn liga(p: &Arc<Ponte>, porta: u16) -> io::Result<u16> {
    let l = TcpListener::bind((Ipv4Addr::LOCALHOST, porta))?;
    l.set_nonblocking(true)?;
    let porta = l.local_addr()?.port();
    lugar::grava_json(&p.lugar.arquivo("tela.json"), &porta)?;
    let casa = Casa { ponte: Arc::clone(p), porta };
    let motor = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    std::thread::Builder::new().name("tela".into()).spawn(move || {
        motor.block_on(async move {
            let ponte = Arc::clone(&casa.ponte);
            let r = match tokio::net::TcpListener::from_std(l) {
                Ok(l) => axum::serve(l, rotas(casa)).await,
                Err(e) => Err(e),
            };
            if let Err(e) = r {
                ponte.registro.avisa(format!("A tela local fechou: {e}. O resto continua."));
            }
        });
    })?;
    Ok(porta)
}

fn rotas(casa: Casa) -> Router {
    let arquivo = |tipo: &'static str, b: &'static [u8]| {
        get(move || async move { ([(header::CONTENT_TYPE, tipo)], b) })
    };
    Router::new()
        .route("/", arquivo("text/html; charset=utf-8", include_bytes!("../tela/tela.html")))
        .route("/tela.css", arquivo("text/css; charset=utf-8", include_bytes!("../tela/tela.css")))
        .route("/tela.js", arquivo("text/javascript; charset=utf-8", include_bytes!("../tela/tela.js")))
        // A letra e a gota são as mesmas das telas da Silvea.
        .route("/inter.woff2", arquivo("font/woff2", include_bytes!("../../../web/src/fontes/inter.woff2")))
        .route("/gota.svg", arquivo("image/svg+xml", include_bytes!("../../../web/public/gota.svg")))
        .route("/estado", get(estado))
        .route("/parear", post(parear))
        .route("/testar", post(testar))
        .route("/pasta", post(pasta))
        .route("/recusados", post(recusados))
        .layer(DefaultBodyLimit::max(8 << 10))
        .layer(middleware::from_fn_with_state(casa.clone(), porteiro))
        .with_state(casa)
}

fn de_casa(m: &Method, h: &HeaderMap, porta: u16) -> bool {
    let le = |n: header::HeaderName| h.get(n).map(|v| v.to_str().unwrap_or("?").to_lowercase());
    let casas = [format!("127.0.0.1:{porta}"), format!("localhost:{porta}")];
    if le(header::HOST).is_none_or(|c| !casas.contains(&c)) {
        return false;
    }
    if *m == Method::GET || *m == Method::HEAD {
        return true;
    }
    let origem = le(header::ORIGIN)
        .is_none_or(|o| o.strip_prefix("http://").is_some_and(|c| casas.contains(&c.to_owned())));
    let site = h.get("sec-fetch-site").is_none_or(|s| s == "same-origin");
    origem && site && h.get("x-ponte").is_some_and(|v| v == "1")
}

async fn porteiro(State(c): State<Casa>, r: Request, segue: Next) -> Response {
    let mut resposta = if de_casa(r.method(), r.headers(), c.porta) {
        segue.run(r).await
    } else {
        (StatusCode::FORBIDDEN, "Abra por http://127.0.0.1, no próprio computador.").into_response()
    };
    let h = resposta.headers_mut();
    for (nome, valor) in [
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        ),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::CACHE_CONTROL, "no-store"),
        (header::HeaderName::from_static("cross-origin-resource-policy"), "same-origin"),
    ] {
        h.insert(nome, HeaderValue::from_static(valor));
    }
    resposta
}

fn nao(texto: impl Into<String>) -> Response {
    (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "erro": { "mensagem": texto.into() } }))).into_response()
}

/// O que lê disco ou rede sai da linha da tela, para ela não travar.
async fn fora<T: Serialize + Send + 'static>(
    faz: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Response {
    match tokio::task::spawn_blocking(faz).await {
        Ok(Ok(v)) => Json(v).into_response(),
        Ok(Err(t)) => nao(t),
        Err(_) => nao("Algo tropeçou aqui. Tente de novo."),
    }
}

async fn estado(State(c): State<Casa>) -> Response {
    fora(move || {
        let permitidas = c.ponte.guarda.permitidas();
        let mut r = c.ponte.retrato();
        // A pasta recém-permitida aparece já, sem esperar a próxima volta.
        for p in &mut r.pastas {
            p.permitida = permitidas.contains(&p.caminho);
        }
        Ok(r)
    })
    .await
}

#[derive(Deserialize)]
struct Par {
    endereco: String,
    codigo: String,
}

async fn parear(State(c): State<Casa>, Json(p): Json<Par>) -> Response {
    fora(move || {
        if !c.ponte.precisa_parear() {
            return Err(
                "Esta Ponte já está pareada. Para trocar de clínica, use o terminal: ponte parear.".into()
            );
        }
        c.ponte.pareia(&p.endereco, &p.codigo).map(|clinica| json!({ "clinica": clinica }))
    })
    .await
}

async fn testar(State(c): State<Casa>) -> Response {
    fora(move || Ok(diagnostico::tudo(&c.ponte))).await
}

#[derive(Deserialize)]
struct QualPasta {
    id: String,
    permitir: bool,
}

async fn pasta(State(c): State<Casa>, Json(q): Json<QualPasta>) -> Response {
    fora(move || c.ponte.permite_pasta(&q.id, q.permitir).map(|()| json!({}))).await
}

async fn recusados(State(c): State<Casa>) -> Response {
    fora(move || {
        c.ponte
            .fila
            .tenta_recusados()
            .map(|n| json!({ "voltaram": n }))
            .map_err(|e| format!("A pasta não abriu: {e}"))
    })
    .await
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_a_propria_tela_manda_aqui() {
        let h = |v: &[(&'static str, &str)]| {
            v.iter()
                .map(|(n, x)| (header::HeaderName::from_static(n), x.parse().unwrap()))
                .collect::<HeaderMap>()
        };
        let (g, p) = (Method::GET, Method::POST);
        assert!(de_casa(&g, &h(&[("host", "127.0.0.1:11113")]), 11113));
        assert!(de_casa(&g, &h(&[("host", "localhost:11113")]), 11113));
        assert!(!de_casa(&g, &h(&[]), 11113));
        assert!(!de_casa(&g, &h(&[("host", "maldade.exemplo:11113")]), 11113), "DNS rebinding");
        assert!(!de_casa(&p, &h(&[("host", "127.0.0.1:11113")]), 11113), "formulário de outro site");
        let certo = [("host", "127.0.0.1:11113"), ("x-ponte", "1"), ("origin", "http://127.0.0.1:11113")];
        assert!(de_casa(&p, &h(&certo), 11113));
        let torto = [("host", "127.0.0.1:11113"), ("x-ponte", "1"), ("origin", "https://maldade.exemplo")];
        assert!(!de_casa(&p, &h(&torto), 11113));
        let torto = [("host", "127.0.0.1:11113"), ("x-ponte", "1"), ("sec-fetch-site", "cross-site")];
        assert!(!de_casa(&p, &h(&torto), 11113));
    }

    #[test]
    fn cores_sao_as_da_silvea() {
        let cor = |css: &str, nome: &str| {
            let v = css.split_once(&format!("  {nome}: "))?.1;
            Some(v.split_once(';')?.0.to_owned())
        };
        let (daqui, de_la) = (include_str!("../tela/tela.css"), include_str!("../../../web/src/app.css"));
        for nome in [
            "--tinta",
            "--tinta-2",
            "--tinta-3",
            "--nevoa",
            "--bandeja",
            "--linha",
            "--linha-forte",
            "--cor",
            "--cor-funda",
            "--sobre-cor",
            "--suave",
            "--atencao",
            "--atencao-suave",
            "--curva",
        ] {
            let c = cor(daqui, nome);
            assert!(c.is_some() && c == cor(de_la, nome), "{nome}: {c:?}");
        }
    }
}
