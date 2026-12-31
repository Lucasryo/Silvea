//! O site da Silvea, no domínio principal: endereço limpo (`/planos/`), mapa, `robots.txt` e o resumo para quem
//! responde com IA. As páginas saem de `web/ferramentas/site.mjs`. Aqui entram o domínio, que se conhece ao instalar, e o que
//! o painel manda: plano, preço e frase, nos lugares que a página deixa marcados (`vitrine`). O painel mudou, a visita
//! seguinte já vê. O que não existe responde que não existe.
//!
//! Nos outros endereços, os das clínicas, o do painel e o de abrir, toda resposta pede para ficar fora da busca: link de
//! paciente que escapa não pode virar resultado. Lá o robô pode entrar de propósito, senão ele nunca lê o pedido.

use std::{
    borrow::Cow,
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use axum::{
    body::{Body, Bytes},
    extract::{Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use nucleo::App;
use plataforma::{DoSite, Vitrine};

use crate::vitrine::{Moldes, Pedacos, entre_aspas, texto};

/// O domínio que `site.mjs` escreve no lugar do nosso.
const MARCA: &str = "https://silvea.invalid";
const NAO_ACHEI: &str = "/nao-achei/";
/// Uma linha por desvio, de onde e para onde. Sai de `web/ferramentas/site-desvios.mjs` e não se entrega a ninguém.
const DESVIOS: &str = "/desvios.txt";
/// O desenho de cada pedaço que vem do painel. Também só para o servidor.
const MOLDES: &str = "moldes.json";
/// A única página que o programa escreve e que também vale no domínio principal.
const SITUACAO: &str = "/situacao";
const FORA_DA_BUSCA: &str = "noindex, nofollow";
/// Com um destes no pedido, a resposta pode ser um "não mudou" ou um pedaço sem dizer do que é. No domínio principal, a
/// tela do sistema passaria por arquivo que existe.
const EM_PARTE: [HeaderName; 6] = [
    header::IF_MODIFIED_SINCE,
    header::IF_NONE_MATCH,
    header::IF_UNMODIFIED_SINCE,
    header::IF_MATCH,
    header::RANGE,
    header::IF_RANGE,
];
/// Ninguém pede câmera nem som para ler o site.
const SEM_APARELHO: &str = "camera=(), display-capture=(), geolocation=(), microphone=()";

#[derive(Clone)]
struct Pagina {
    corpo: Bytes,
    tipo: &'static str,
    selo: HeaderValue,
    /// Os lugares que o painel manda, na ordem. Sem nenhum, a página é sempre a mesma.
    marcas: Vec<Marca>,
    /// Pergunta que já tem resposta em outra página: o endereço só leva até lá.
    vai: Option<String>,
}

/// `{{nome|o que aparece sem o painel|}}`, com `html:`, `cru:` ou `json:` antes do nome. Quem escreve é `site-planos.mjs`.
#[derive(Clone)]
struct Marca {
    /// Onde começa e onde termina, com as chaves.
    de: usize,
    ate: usize,
    nome: String,
    como: Como,
    reserva: (usize, usize),
}

/// Como o valor entra na página.
#[derive(Clone, Copy)]
enum Como {
    /// Frase no meio do HTML ou de um atributo.
    Texto,
    /// Pedaço pronto, ou arquivo de texto: entra como está.
    Pronto,
    /// Dentro de aspas, num `<script>`.
    Aspas,
}

fn marcas(t: &str) -> Vec<Marca> {
    let mut l = vec![];
    let mut de = 0;
    while let Some(i) = t[de..].find("{{").map(|i| i + de) {
        let dentro = i + 2;
        let Some(meio) = t[dentro..].find('|').map(|m| m + dentro) else { break };
        let nome = &t[dentro..meio];
        let certo = !nome.is_empty()
            && nome.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b':'));
        let fim = t[meio + 1..].find("|}}").map(|f| f + meio + 1);
        let (true, Some(fim)) = (certo, fim) else {
            de = dentro;
            continue;
        };
        let (como, nome) = match nome.split_once(':') {
            Some(("json", n)) => (Como::Aspas, n),
            Some((_, n)) => (Como::Pronto, n),
            None => (Como::Texto, nome),
        };
        l.push(Marca { de: i, ate: fim + 3, nome: nome.to_owned(), como, reserva: (meio + 1, fim) });
        de = fim + 3;
    }
    l
}

fn selo(t: &[u8]) -> Option<HeaderValue> {
    let mut h = DefaultHasher::new();
    t.hash(&mut h);
    HeaderValue::from_str(&format!("W/\"{:x}\"", h.finish())).ok()
}

impl Pagina {
    /// A página com o que o painel diz agora. Pedaço que não veio fica com o texto de reserva, e marca nenhuma sobra.
    fn com(&self, p: Option<&Pedacos>) -> Cow<'_, Self> {
        if self.marcas.is_empty() {
            return Cow::Borrowed(self);
        }
        let t = &self.corpo;
        let mut fica: Vec<u8> = Vec::with_capacity(t.len() + 1024);
        let mut foi = 0;
        for m in &self.marcas {
            fica.extend_from_slice(&t[foi..m.de]);
            match p.and_then(|p| p.get(m.nome.as_str())) {
                None => fica.extend_from_slice(&t[m.reserva.0..m.reserva.1]),
                Some(v) => match m.como {
                    Como::Texto => fica.extend_from_slice(texto(v).as_bytes()),
                    Como::Pronto => fica.extend_from_slice(v.as_bytes()),
                    Como::Aspas => fica.extend_from_slice(entre_aspas(v).as_bytes()),
                },
            }
            foi = m.ate;
        }
        fica.extend_from_slice(&t[foi..]);
        let selo = selo(&fica).unwrap_or_else(|| self.selo.clone());
        Cow::Owned(Self { corpo: Bytes::from(fica), tipo: self.tipo, selo, marcas: vec![], vai: None })
    }
}

type Paginas = HashMap<String, Pagina>;

/// O que o build da web deixou.
#[derive(Default)]
struct Pasta {
    paginas: Paginas,
    moldes: Option<Moldes>,
}

pub struct Site {
    app: App,
    pasta: PathBuf,
    lida: Arc<Pasta>,
    vitrine: Vitrine,
    /// Os pedaços da última leitura do painel: só se escrevem de novo quando ela muda.
    prontos: Mutex<Option<(Arc<DoSite>, Arc<Pedacos>)>>,
}

/// `vitrine/planos/index.html` responde em `/planos/`, e `vitrine/sitemap.xml` em `/sitemap.xml`.
fn junta(pasta: &Path, onde: &str, origem: &str, para: &mut Paginas) {
    let Ok(itens) = std::fs::read_dir(pasta) else { return };
    for i in itens.flatten() {
        let (caminho, nome) = (i.path(), i.file_name().to_string_lossy().into_owned());
        if caminho.is_dir() {
            junta(&caminho, &format!("{onde}{nome}/"), origem, para);
            continue;
        }
        let tipo = match caminho.extension().and_then(|e| e.to_str()) {
            Some("html") => "text/html; charset=utf-8",
            Some("xml") => "application/xml; charset=utf-8",
            Some("txt") => "text/plain; charset=utf-8",
            _ => continue,
        };
        let Ok(texto) = std::fs::read_to_string(&caminho) else { continue };
        let texto = texto.replace(MARCA, origem);
        let Some(selo) = selo(texto.as_bytes()) else { continue };
        let marcas = marcas(&texto);
        let endereco = if nome == "index.html" { onde.to_owned() } else { format!("{onde}{nome}") };
        para.insert(endereco, Pagina { corpo: Bytes::from(texto), tipo, selo, marcas, vai: None });
    }
}

/// Só vale o desvio que chega a uma página que existe, e nunca no lugar de uma.
fn desvia(p: &mut Paginas) {
    let Some(lista) = p.remove(DESVIOS) else { return };
    for l in String::from_utf8_lossy(&lista.corpo).lines() {
        let Some((de, para)) = l.split_once(' ') else { continue };
        if p.contains_key(de) || p.get(para).is_none_or(|x| x.vai.is_some()) {
            continue;
        }
        let (tipo, selo) = ("text/html; charset=utf-8", HeaderValue::from_static(""));
        let vai = Some(para.to_owned());
        p.insert(de.to_owned(), Pagina { corpo: Bytes::new(), tipo, selo, marcas: vec![], vai });
    }
}

fn le(pasta: &Path, origem: &str) -> Pasta {
    let mut paginas = Paginas::new();
    junta(pasta, "/", origem, &mut paginas);
    desvia(&mut paginas);
    let moldes = std::fs::read(pasta.join(MOLDES)).ok().and_then(|b| {
        serde_json::from_slice(&b)
            .inspect_err(
                |e| tracing::error!(erro = %e, "o site ficou sem os moldes e mostra os planos de reserva"),
            )
            .ok()
    });
    Pasta { paginas, moldes }
}

impl Site {
    pub fn novo(app: App, web: &str, vitrine: Vitrine) -> Arc<Self> {
        let pasta = Path::new(web).join("vitrine");
        let lida = Arc::new(le(&pasta, &origem(&app)));
        Arc::new(Self { app, pasta, lida, vitrine, prontos: Mutex::default() })
    }

    /// O que o painel diz agora, já escrito em pedaços. Nada é a página com o texto de reserva.
    async fn pedacos(&self, pasta: &Pasta) -> Option<Arc<Pedacos>> {
        let moldes = pasta.moldes.as_ref()?;
        let site = self.vitrine.agora().await?;
        // Em desenvolvimento o molde também muda com o programa no ar.
        let guarda = self.app.config.cookie_seguro;
        let mut prontos = self.prontos.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((de, p)) = prontos.as_ref()
            && guarda
            && Arc::ptr_eq(de, &site)
        {
            return Some(p.clone());
        }
        let p = Arc::new(moldes.pedacos(&site));
        *prontos = Some((site, p.clone()));
        Some(p)
    }

    /// Só vai ao painel a página que tem lugar marcado.
    async fn com_o_painel<'a>(&self, pasta: &Pasta, x: &'a Pagina) -> Cow<'a, Pagina> {
        if x.marcas.is_empty() {
            return Cow::Borrowed(x);
        }
        x.com(self.pedacos(pasta).await.as_deref())
    }

    async fn nao_achei(&self, pasta: &Pasta, so_topo: bool) -> Response {
        let Some(x) = pasta.paginas.get(NAO_ACHEI) else {
            return esconde(StatusCode::NOT_FOUND.into_response());
        };
        let x = self.com_o_painel(pasta, x).await;
        esconde(mostra(&x, StatusCode::NOT_FOUND, None, so_topo))
    }

    /// Em produção, o que foi lido ao subir. Em desenvolvimento a pasta muda com o programa no ar.
    async fn pasta(&self) -> Arc<Pasta> {
        if self.app.config.cookie_seguro {
            return self.lida.clone();
        }
        let (pasta, origem) = (self.pasta.clone(), origem(&self.app));
        tokio::task::spawn_blocking(move || Arc::new(le(&pasta, &origem)))
            .await
            .unwrap_or_else(|_| self.lida.clone())
    }

    /// `https://<antes><domínio>`. O domínio é sempre o nosso, nunca o que veio no pedido. A porta de quem pediu só vale
    /// em desenvolvimento.
    fn em(&self, antes: &str, h: &HeaderMap) -> String {
        let porta = h
            .get(header::HOST)
            .filter(|_| !self.app.config.cookie_seguro)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit_once(':'))
            .map(|(_, p)| p)
            .filter(|p| !p.is_empty() && p.len() < 6 && p.bytes().all(|b| b.is_ascii_digit()))
            .map(|p| format!(":{p}"))
            .unwrap_or_default();
        format!("{}://{antes}{}{porta}", esquema(&self.app), self.app.config.dominio_base)
    }
}

/// Os endereços de antes das profissões, que passaram a dizer o que a pessoa procura. Levam ao de agora.
const PROFISSOES_DE_ANTES: [(&str, &str); 10] = [
    ("clinica-medica", "sistema-para-clinica-medica"),
    ("odontologia", "sistema-para-clinica-odontologica"),
    ("veterinaria", "sistema-para-clinica-veterinaria"),
    ("nutricao", "sistema-para-nutricionistas"),
    ("psicologia", "sistema-para-psicologos"),
    ("fisioterapia", "sistema-para-fisioterapia"),
    ("fonoaudiologia", "sistema-para-fonoaudiologia"),
    ("terapia-ocupacional", "sistema-para-terapeuta-ocupacional"),
    ("estetica", "sistema-para-clinica-de-estetica"),
    ("podologia", "sistema-para-podologia"),
];

fn esquema(app: &App) -> &'static str {
    if app.config.cookie_seguro { "https" } else { "http" }
}

fn origem(app: &App) -> String {
    format!("{}://{}", esquema(app), app.config.dominio_base)
}

fn muda_para(onde: &str, pergunta: Option<&str>) -> Response {
    let para = pergunta.map_or_else(|| onde.to_owned(), |q| format!("{onde}?{q}"));
    HeaderValue::from_str(&para).map_or_else(
        |_| StatusCode::NOT_FOUND.into_response(),
        |v| (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, v)]).into_response(),
    )
}

/// `so_topo`: quem mandou HEAD recebe os cabeçalhos da página, com o tamanho, e nada embaixo.
fn mostra(p: &Pagina, st: StatusCode, tenho: Option<&HeaderValue>, so_topo: bool) -> Response {
    let igual = st == StatusCode::OK
        && tenho
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.split(',').any(|x| x.trim() == p.selo.to_str().unwrap_or_default()));
    let mut r = if igual {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        let corpo = if so_topo { Body::empty() } else { Body::from(p.corpo.clone()) };
        let tamanho = HeaderValue::from(p.corpo.len());
        let tipo = HeaderValue::from_static(p.tipo);
        (st, [(header::CONTENT_TYPE, tipo), (header::CONTENT_LENGTH, tamanho)], corpo).into_response()
    };
    let h = r.headers_mut();
    h.insert(header::ETAG, p.selo.clone());
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    h.insert(HeaderName::from_static("permissions-policy"), HeaderValue::from_static(SEM_APARELHO));
    r
}

fn esconde(mut r: Response) -> Response {
    r.headers_mut().insert(HeaderName::from_static("x-robots-tag"), HeaderValue::from_static(FORA_DA_BUSCA));
    r
}

/// Vai em volta de tudo o que o servidor responde.
pub async fn camada(State(site): State<Arc<Site>>, mut p: Request, segue: Next) -> Response {
    let raiz = site.app.na_raiz(p.headers());
    let so_topo = *p.method() == Method::HEAD;
    let le = so_topo || *p.method() == Method::GET;
    let caminho = p.uri().path().to_owned();
    let alto = caminho.split('/').nth(1).unwrap_or("");
    if !raiz && le && caminho == "/robots.txt" {
        let texto = "User-agent: *\nAllow: /\n";
        return esconde(([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], texto).into_response());
    }
    // O endereço de antes continua levando ao de agora, de qualquer lugar.
    let de_antes = le && alto == "vitrine";
    if !raiz && !de_antes {
        return esconde(segue.run(p).await);
    }
    // A API e as peças dizem sozinhas o que não existe.
    if !le || matches!(alto, "api" | "pecas") {
        return segue.run(p).await;
    }
    let pasta = site.pasta().await;
    let paginas = &pasta.paginas;
    // Sem o site compilado, como nos testes e em quem só mexe no servidor, tudo segue como antes.
    if paginas.is_empty() {
        let r = segue.run(p).await;
        return if raiz { r } else { esconde(r) };
    }
    let pergunta = p.uri().query().map(str::to_owned);
    if de_antes {
        let resto = caminho.strip_prefix("/vitrine").filter(|r| !r.is_empty()).unwrap_or("/");
        let r = muda_para(&format!("{}{resto}", site.em("", p.headers())), pergunta.as_deref());
        return if raiz { r } else { esconde(r) };
    }
    // Quem abre sem script, e o robô, chegam ao lugar certo de criar a clínica.
    if alto == "abrir" {
        return muda_para(&format!("{}/abrir/", site.em("abrir.", p.headers())), pergunta.as_deref());
    }
    if let Some((_, novo)) = PROFISSOES_DE_ANTES.iter().find(|(velho, _)| caminho.trim_matches('/') == *velho)
    {
        return muda_para(&format!("{}/{novo}/", site.em("", p.headers())), pergunta.as_deref());
    }
    let com_barra = format!("{}/", caminho.trim_end_matches('/'));
    if let Some(para) = paginas.get(&com_barra).and_then(|x| x.vai.as_deref()) {
        return muda_para(&format!("{}{para}", site.em("", p.headers())), pergunta.as_deref());
    }
    if caminho != NAO_ACHEI {
        if let Some(x) = paginas.get(&caminho) {
            let x = site.com_o_painel(&pasta, x).await;
            return mostra(&x, StatusCode::OK, p.headers().get(header::IF_NONE_MATCH), so_topo);
        }
        if paginas.contains_key(&format!("{caminho}/")) {
            return muda_para(&format!("{}{caminho}/", site.em("", p.headers())), pergunta.as_deref());
        }
    }
    // Endereço nosso é simples. Escrito assim, só serve para dar a volta até a pasta de onde o site sai, ainda sem domínio.
    if caminho.contains("//") || alto.contains('%') || alto == "." {
        return site.nao_achei(&pasta, so_topo).await;
    }
    for c in &EM_PARTE {
        p.headers_mut().remove(c);
    }
    let r = segue.run(p).await;
    let pagina =
        r.headers().get(header::CONTENT_TYPE).is_some_and(|v| v.as_bytes().starts_with(b"text/html"));
    // Aqui não mora clínica nenhuma: a tela do sistema, que responde a qualquer endereço, não é resposta.
    let st = r.status();
    if st == StatusCode::NOT_FOUND || st.is_redirection() || (pagina && caminho != SITUACAO) {
        return site.nao_achei(&pasta, so_topo).await;
    }
    r
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use apoio::Banca;
    use axum::{Router, http::Request};
    use ia::Ia;
    use sqlx::PgPool;
    use tower::ServiceExt;

    use super::*;
    use crate::rotas::todas;

    const RAIZ: &str = "localhost:8081";
    const NADA: &str = "Esta página não existe.";
    const APP: &str = "<title>app</title>";

    /// A pasta que o build da web deixa, em miúdo. Some junto com o teste.
    struct Casa(PathBuf);

    impl Casa {
        fn nova() -> Self {
            let w = std::env::temp_dir().join(format!("silvea-site-{}", nucleo::novo_id()));
            let longa =
                format!("<link rel=\"canonical\" href=\"https://silvea.invalid/\" />{}", "a".repeat(400));
            let prova: serde_json::Value = serde_json::from_str(crate::vitrine::testes::PROVA).unwrap();
            let moldes = prova["moldes"].to_string();
            for (onde, texto) in [
                ("index.html", APP),
                ("plataforma/index.html", APP),
                ("abrir/index.html", APP),
                ("tv/index.html", APP),
                ("gota.svg", "<svg/>"),
                ("favicon.ico", "ico"),
                ("compartilhar.jpg", "foto"),
                ("app/icone-192.png", "icone"),
                ("pecas/a.js", "1"),
                ("correio/senha.gif", "capa"),
                ("vitrine/index.html", &longa),
                ("vitrine/sistema-para-clinica-odontologica/index.html", "<a href=\"/planos/\">"),
                ("vitrine/guias/lgpd/index.html", "lgpd"),
                (
                    "vitrine/desvios.txt",
                    "/guias/dados/ /guias/lgpd/\n/guias/perdido/ /guias/nada/\n/guias/lgpd/ /planos/\n",
                ),
                ("vitrine/nao-achei/index.html", NADA),
                (
                    "vitrine/sitemap.xml",
                    "<loc>https://silvea.invalid/sistema-para-clinica-odontologica/</loc>",
                ),
                (
                    "vitrine/planos/index.html",
                    "<h1>{{planos-titulo|Três planos|}}</h1>{{html:cartoes-h2|cartões de reserva|}}<script>{\"a\":\"{{json:planos-cabem|cabem|}}\"}</script>{{html:nao-existe|fica|}}{{html:oferta||}} {{ solta",
                ),
                ("vitrine/moldes.json", &moldes),
                ("vitrine/robots.txt", "Sitemap: https://silvea.invalid/sitemap.xml"),
                ("vitrine/llms.txt", "https://silvea.invalid/"),
                ("vitrine/index.html.br", "apertado"),
            ] {
                let f = w.join(onde);
                std::fs::create_dir_all(f.parent().unwrap()).unwrap();
                std::fs::write(f, texto).unwrap();
            }
            Self(w)
        }
    }

    impl Drop for Casa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    type Veio = (u16, HeaderMap, String);

    async fn pede(b: &Banca, metodo: &str, onde: &str, rota: &str, mais: &[(HeaderName, &str)]) -> Veio {
        let mut p = Request::builder().method(metodo).uri(rota).header(header::HOST, onde);
        for (k, v) in mais {
            p = p.header(k, *v);
        }
        let (st, h, c) = b.manda(p.body(Body::empty()).unwrap()).await;
        (st.as_u16(), h, String::from_utf8_lossy(&c).into_owned())
    }

    async fn le(b: &Banca, onde: &str, rota: &str) -> Veio {
        pede(b, "GET", onde, rota, &[]).await
    }

    async fn no_ar(dono: PgPool, casa: &Casa) -> Banca {
        let web = casa.0.to_str().unwrap().to_owned();
        Banca::nova_com(dono, |app| todas(app, &web, Ia::nova(None, None))).await
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn a_visita_a_pagina_entra_no_registro_de_acesso(dono: PgPool) {
        let casa = Casa::nova();
        let b = no_ar(dono, &casa).await;
        let de = [(HeaderName::from_static("x-real-ip"), "203.0.113.80")];
        for rota in ["/", "/guias/lgpd/", "/pecas/a.js", "/correio/senha.gif"] {
            assert_eq!(pede(&b, "GET", RAIZ, rota, &de).await.0, 200, "{rota}");
        }
        le(&b, RAIZ, "/").await;
        plataforma::bate_ja(&b.app).await.unwrap();
        let l: Vec<(String, bool, i32)> = sqlx::query_as(
            "select host(rede), clinica_id is null and usuario_id is null, vezes from registros_de_acesso",
        )
        .fetch_all(&b.dono)
        .await
        .unwrap();
        assert_eq!(l, [("203.0.113.80".to_owned(), true, 2)]);
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn o_dominio_e_o_site(dono: PgPool) {
        let casa = Casa::nova();
        let b = no_ar(dono, &casa).await;
        let (st, h, c) = le(&b, RAIZ, "/").await;
        assert_eq!(st, 200);
        assert!(c.starts_with("<link rel=\"canonical\" href=\"http://localhost/\" />"), "{c}");
        assert!(!h.contains_key("x-robots-tag"), "o site aparece na busca");
        assert!(!h["permissions-policy"].to_str().unwrap().contains("self"));
        assert!(h.contains_key(header::CONTENT_SECURITY_POLICY));
        assert_eq!(h[header::CACHE_CONTROL], "no-cache");
        let tenho = [(header::IF_NONE_MATCH, h[header::ETAG].to_str().unwrap())];
        let (st, de_novo, c) = pede(&b, "GET", RAIZ, "/", &tenho).await;
        assert_eq!((st, c.as_str(), &de_novo[header::ETAG]), (304, "", &h[header::ETAG]));
        // Quem só pergunta recebe o mesmo cabeçalho, sem a página.
        let (st, so_topo, c) = pede(&b, "HEAD", RAIZ, "/", &[]).await;
        assert_eq!((st, c.as_str()), (200, ""));
        for k in [header::ETAG, header::CONTENT_TYPE, header::CONTENT_LENGTH] {
            assert_eq!(so_topo[&k], h[&k], "{k}");
        }
        let (_, h, _) = pede(&b, "GET", RAIZ, "/", &[(header::ACCEPT_ENCODING, "br")]).await;
        assert_eq!(
            (&h[header::CONTENT_ENCODING], &h[header::VARY]),
            (&"br".parse().unwrap(), &"accept-encoding".parse().unwrap())
        );

        for (rota, tipo, texto) in [
            (
                "/sitemap.xml",
                "application/xml",
                "<loc>http://localhost/sistema-para-clinica-odontologica/</loc>",
            ),
            ("/robots.txt", "text/plain", "Sitemap: http://localhost/sitemap.xml"),
            ("/llms.txt", "text/plain", "http://localhost/"),
            ("/guias/lgpd/", "text/html", "lgpd"),
            ("/saude", "text/plain", "ok"),
            ("/gota.svg", "image/svg+xml", "<svg/>"),
            ("/favicon.ico", "image/", "ico"),
            ("/compartilhar.jpg", "image/jpeg", "foto"),
            ("/app/icone-192.png", "image/png", "icone"),
            ("/pecas/a.js", "text/javascript", "1"),
        ] {
            let (st, h, c) = le(&b, RAIZ, rota).await;
            assert_eq!((st, c.as_str()), (200, texto), "{rota}");
            assert!(h[header::CONTENT_TYPE].to_str().unwrap().starts_with(tipo), "{rota} {h:?}");
        }
        assert_eq!(le(&b, RAIZ, "/pronto").await.0, 200);
        let (st, _, c) = le(&b, RAIZ, "/situacao").await;
        assert!(st == 200 && c.contains("situação da Silvea"), "{st} {c}");
    }

    /// O painel manda na página: o preço de agora já vem escrito, e a mudança aparece na visita seguinte.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn a_pagina_sai_com_o_que_esta_no_painel(dono: PgPool) {
        let casa = Casa::nova();
        sqlx::query("update planos set preco = 19900, nome = 'Só & <eu>' where id = 'essencial'")
            .execute(&dono)
            .await
            .unwrap();
        let b = no_ar(dono, &casa).await;
        let (st, h, c) = le(&b, RAIZ, "/planos/").await;
        assert_eq!(st, 200);
        assert!(c.starts_with("<h1>Três planos. O Assistente vem em todos.</h1>"), "{c}");
        assert!(c.contains("<h2>Só &amp; &lt;eu&gt;</h2>"), "{c}");
        assert!(c.contains("<b>R$\u{a0}199</b> por mês") && c.contains("Até 3 pessoas com acesso"), "{c}");
        assert!(c.contains("{\"a\":\"O plano Só & \\u003ceu> é para 1 pessoa, o Clínica vai até 3 e"), "{c}");
        assert!(c.contains("</script>fica<script type=\"application/json\" id=\"oferta\">{"), "{c}");
        assert!(c.ends_with(" {{ solta") && !c.contains("|}}") && !c.contains("reserva"), "{c}");
        let selo = h[header::ETAG].to_str().unwrap().to_owned();
        let tenho = [(header::IF_NONE_MATCH, selo.as_str())];
        assert_eq!(pede(&b, "GET", RAIZ, "/planos/", &tenho).await.0, 304);

        // Mexeu por fora do painel: vale o que está na memória. Mexeu no painel: a visita seguinte já vê.
        sqlx::query("update planos set usuarios_ate = 7 where id = 'clinica'")
            .execute(&b.dono)
            .await
            .unwrap();
        assert_eq!(pede(&b, "GET", RAIZ, "/planos/", &tenho).await.0, 304);
        b.app.mexeu_no_painel();
        let (st, h, c) = pede(&b, "GET", RAIZ, "/planos/", &tenho).await;
        assert_eq!(st, 200);
        assert!(c.contains("Até 7 pessoas com acesso") && h[header::ETAG] != selo.as_str(), "{c}");
        // Só quem tem lugar marcado muda.
        assert_eq!(le(&b, RAIZ, "/guias/lgpd/").await.2, "lgpd");

        // O banco parou de responder: o site segue com o último que soube.
        sqlx::query("revoke select on planos from silvea_plataforma").execute(&b.dono).await.unwrap();
        b.app.mexeu_no_painel();
        let (st, _, c) = le(&b, RAIZ, "/planos/").await;
        assert!(st == 200 && c.contains("Até 7 pessoas com acesso"), "{st} {c}");
        assert_eq!(le(&b, RAIZ, "/api/v1/oferta").await.0, 200);
        // Quem chega logo depois não espera por ele de novo: a leitura só se repete daqui a pouco, ou se o painel mudar.
        sqlx::raw_sql(
            "grant select on planos to silvea_plataforma; update planos set usuarios_ate = 8 where id = 'clinica'",
        )
        .execute(&b.dono)
        .await
        .unwrap();
        assert!(le(&b, RAIZ, "/planos/").await.2.contains("Até 7 pessoas com acesso"));
        b.app.mexeu_no_painel();
        assert!(le(&b, RAIZ, "/planos/").await.2.contains("Até 8 pessoas com acesso"));
    }

    /// O servidor subiu e o banco não responde: a página se lê inteira, com o texto de reserva.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn sem_o_banco_o_site_continua_inteiro(dono: PgPool) {
        let casa = Casa::nova();
        sqlx::query("revoke select on planos from silvea_plataforma").execute(&dono).await.unwrap();
        let b = no_ar(dono, &casa).await;
        for _ in 0..2 {
            let (st, _, c) = le(&b, RAIZ, "/planos/").await;
            assert_eq!(
                (st, c.as_str()),
                (
                    200,
                    "<h1>Três planos</h1>cartões de reserva<script>{\"a\":\"cabem\"}</script>fica {{ solta"
                )
            );
        }
        // Sem saber de nada, a rota diz que falhou, e a página tenta de novo sozinha.
        assert_eq!(le(&b, RAIZ, "/api/v1/oferta").await.0, 500);
    }

    /// Quem abre o e-mail não entrou em lugar nenhum, e a página em volta é a do correio dele.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn a_imagem_do_email_abre_sem_entrar_e_de_qualquer_correio(dono: PgPool) {
        let casa = Casa::nova();
        let b = no_ar(dono, &casa).await;
        let regra = "cross-origin-resource-policy";
        let (st, h, c) = le(&b, RAIZ, "/correio/senha.gif").await;
        assert_eq!((st, c.as_str()), (200, "capa"));
        assert_eq!(
            (&h[header::CONTENT_TYPE], &h[regra]),
            (&"image/gif".parse().unwrap(), &"cross-origin".parse().unwrap())
        );
        assert!(h[header::CACHE_CONTROL].to_str().unwrap().starts_with("public"));
        assert!(!h.contains_key(header::SET_COOKIE), "a imagem não marca quem abriu");
        for rota in ["/correio/nada.gif", "/correio/", "/correio"] {
            assert_eq!(le(&b, RAIZ, rota).await.0, 404, "{rota}");
        }
        // O resto continua só da casa.
        assert_eq!(le(&b, RAIZ, "/gota.svg").await.1[regra], "same-origin");
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn cada_endereco_leva_ao_limpo_e_nunca_para_fora(dono: PgPool) {
        let casa = Casa::nova();
        let b = no_ar(dono, &casa).await;
        for (onde, rota, para) in [
            (
                RAIZ,
                "/sistema-para-clinica-odontologica",
                "http://localhost:8081/sistema-para-clinica-odontologica/",
            ),
            (
                RAIZ,
                "/vitrine/sistema-para-clinica-odontologica/?de=papel",
                "http://localhost:8081/sistema-para-clinica-odontologica/?de=papel",
            ),
            (RAIZ, "/vitrine", "http://localhost:8081/"),
            (RAIZ, "/odontologia", "http://localhost:8081/sistema-para-clinica-odontologica/"),
            (RAIZ, "/psicologia/?de=papel", "http://localhost:8081/sistema-para-psicologos/?de=papel"),
            // A pergunta repetida chega de uma vez, com ou sem a barra.
            (RAIZ, "/guias/dados/", "http://localhost:8081/guias/lgpd/"),
            (RAIZ, "/guias/dados?de=papel", "http://localhost:8081/guias/lgpd/?de=papel"),
            (RAIZ, "/abrir/?area=odonto", "http://abrir.localhost:8081/abrir/?area=odonto"),
            (RAIZ, "/abrir", "http://abrir.localhost:8081/abrir/"),
            ("lumiar.localhost:8081", "/vitrine/planos/", "http://localhost:8081/planos/"),
            ("painel.localhost", "/vitrine/", "http://localhost/"),
            // Dois traços no começo, arroba e barra ao contrário não levam para fora.
            (RAIZ, "/vitrine//mal.exemplo/", "http://localhost:8081//mal.exemplo/"),
            (RAIZ, "/vitrine/\\mal.exemplo", "http://localhost:8081/\\mal.exemplo"),
            (RAIZ, "/vitrine/@mal.exemplo", "http://localhost:8081/@mal.exemplo"),
            // Endereço inventado no pedido também não.
            ("mal.exemplo", "/vitrine/planos/", "http://localhost/planos/"),
            ("mal.exemplo:80@outro", "/vitrine/planos/", "http://localhost/planos/"),
            (
                "localhost.",
                "/sistema-para-clinica-odontologica",
                "http://localhost/sistema-para-clinica-odontologica/",
            ),
        ] {
            for metodo in ["GET", "HEAD"] {
                let (st, h, _) = pede(&b, metodo, onde, rota, &[]).await;
                assert_eq!((st, h[header::LOCATION].to_str().unwrap()), (301, para), "{metodo} {onde}{rota}");
            }
        }
        for rota in ["//mal.exemplo", "//sistema-para-clinica-odontologica", "/@mal.exemplo", "//tv"] {
            let (st, h, _) = le(&b, RAIZ, rota).await;
            assert!(st == 404 && !h.contains_key(header::LOCATION), "{rota} {st} {h:?}");
        }
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn no_dominio_o_que_nao_existe_diz_que_nao_existe(dono: PgPool) {
        let casa = Casa::nova();
        let b = no_ar(dono, &casa).await;
        for rota in [
            "/hoje",
            "/pacientes/1",
            "/nao-achei/",
            "/index.html",
            "/index.html.br",
            "/sistema-para-clinica-odontologica/nada",
            // A lista de desvios e os moldes são só do servidor, e desvio para o nada não leva a lugar nenhum.
            "/desvios.txt",
            "/moldes.json",
            "/guias/perdido/",
            // Arquivo que não existe também não vira a tela do sistema.
            "/foto.jpg",
            "/gota.svg/",
            // As telas de dentro, com e sem a barra, não são daqui. Nem papel nem pedido de paciente.
            "/plataforma",
            "/plataforma/",
            "/tv/",
            "/app",
            "/c",
            "/c/",
            "/c/ABCD",
            "/c/ABCD/mais/nada",
            "/marcar",
            "/situacao/",
            "/app.webmanifest",
            // A volta até a pasta de onde o site sai.
            "//vitrine/sitemap.xml",
            "/./vitrine/sitemap.xml",
            "/%76itrine/sitemap.xml",
            "/%2e/vitrine/sitemap.xml",
            "/app/../vitrine/sitemap.xml",
        ] {
            // O navegador que guardou a tela, e quem pede um pedaço, ouvem a mesma resposta.
            for mais in [
                &[][..],
                &[(header::IF_MODIFIED_SINCE, "Fri, 01 Jan 2100 00:00:00 GMT")],
                &[(header::RANGE, "bytes=0-3")],
                &[(header::RANGE, "bytes=9999-")],
            ] {
                let (st, h, c) = pede(&b, "GET", RAIZ, rota, mais).await;
                assert_eq!((st, c.as_str()), (404, NADA), "{rota} {mais:?}");
                assert_eq!(h["x-robots-tag"], FORA_DA_BUSCA, "{rota}");
            }
            assert_eq!(pede(&b, "HEAD", RAIZ, rota, &[]).await.0, 404, "HEAD {rota}");
        }
        // Os preços e a promoção o site pede daqui mesmo, sem sessão.
        let (st, h, c) = le(&b, RAIZ, "/api/v1/oferta").await;
        assert!(st == 200 && c.contains("planos"), "{c}");
        assert_eq!(h[header::CACHE_CONTROL], "public, max-age=60");
        // A API fala com programa, e peça que falta não se guarda.
        let (st, _, c) = le(&b, RAIZ, "/api/v1/nada").await;
        assert!(st == 404 && c.contains("nao_encontrado"), "{c}");
        let (st, h, c) = le(&b, RAIZ, "/pecas/velha.js").await;
        assert_eq!(
            (st, c.as_str(), &h[header::CACHE_CONTROL]),
            (404, "", &HeaderValue::from_static("no-store"))
        );
    }

    /// Trocar de versão e voltar, com a tela aberta. A página vem sempre inteira, e a peça da versão de antes ainda chega.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn a_troca_de_versao_nao_deixa_a_tela_em_branco(dono: PgPool) {
        let casa = Casa::nova();
        let antes = PathBuf::from(format!("{}-antes", casa.0.display()));
        std::fs::create_dir_all(&antes).unwrap();
        std::fs::write(antes.join("velha.js"), "a de antes").unwrap();
        let b = no_ar(dono, &casa).await;
        // Voltou atrás: a página daqui é mais antiga do que a que o navegador tem.
        let amanha = [(header::IF_MODIFIED_SINCE, "Fri, 31 Dec 2100 23:59:59 GMT")];
        for onde in ["lumiar.localhost:8081", "painel.localhost:8081"] {
            for rota in ["/", "/hoje", "/plataforma/", "/abrir/", "/ligar-ia"] {
                let (st, _, c) = pede(&b, "GET", onde, rota, &amanha).await;
                assert_eq!((st, c.as_str()), (200, APP), "{onde}{rota}");
            }
        }
        let (st, h, c) = le(&b, "lumiar.localhost:8081", "/pecas/velha.js").await;
        assert_eq!((st, c.as_str()), (200, "a de antes"));
        assert_eq!(h[header::CACHE_CONTROL], "public, max-age=31536000, immutable");
        // A versão de agora vale mais, e o que nunca existiu continua não existindo.
        std::fs::write(antes.join("a.js"), "outra").unwrap();
        assert_eq!(le(&b, "lumiar.localhost:8081", "/pecas/a.js").await.2, "1");
        let (st, h, _) = le(&b, "lumiar.localhost:8081", "/pecas/nunca.js").await;
        assert_eq!((st, &h[header::CACHE_CONTROL]), (404, &HeaderValue::from_static("no-store")));
        std::fs::remove_dir_all(antes).unwrap();
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn o_resto_fica_fora_da_busca(dono: PgPool) {
        let casa = Casa::nova();
        let b = no_ar(dono, &casa).await;
        for onde in ["lumiar.localhost:8081", "painel.localhost:8081", "abrir.localhost:8081", "mal.exemplo"]
        {
            for rota in [
                "/",
                "/p/abc",
                "/c/ABCD",
                "/marcar",
                "/situacao",
                "/foto.jpg",
                "/gota.svg",
                "/favicon.ico",
                "/pecas/a.js",
                "/pecas/velha.js",
                "/api/v1/clinica",
                "/api/v1/nada",
                "/robots.txt",
                "/sitemap.xml",
                "/saude",
                "/vitrine/",
            ] {
                for metodo in ["GET", "HEAD", "POST"] {
                    let (_, h, _) = pede(&b, metodo, onde, rota, &[]).await;
                    assert_eq!(h["x-robots-tag"], FORA_DA_BUSCA, "{metodo} {onde}{rota}");
                }
            }
            // O robô entra para ler o pedido: barrado, ele mostraria só o endereço.
            assert_eq!(le(&b, onde, "/robots.txt").await.2, "User-agent: *\nAllow: /\n");
            for rota in ["/", "/hoje", "/sistema-para-clinica-odontologica/"] {
                let (st, _, c) = le(&b, onde, rota).await;
                assert_eq!((st, c.as_str()), (200, APP), "a tela da clínica é a de sempre: {onde}{rota}");
            }
        }
    }

    /// No ar o endereço é https, sem porta, venha o que vier no pedido.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn no_ar_nao_ha_porta(dono: PgPool) {
        let casa = Casa::nova();
        let web = casa.0.to_str().unwrap().to_owned();
        let mut guardada = None;
        let b = Banca::nova_com(dono, |app| {
            let config = nucleo::Config {
                dominio_base: "silvea.exemplo".into(),
                cookie_seguro: true,
                ..nucleo::Config::de_teste(String::new())
            };
            guardada = Some(todas(App::novo(config, app.banco.clone()), &web, Ia::nova(None, None)));
            Router::new().with_state(app)
        })
        .await;
        let pede = async |onde: &str, rota: &str| {
            let p = Request::get(rota).header(header::HOST, onde).body(Body::empty()).unwrap();
            guardada.clone().unwrap().oneshot(p).await.unwrap()
        };
        let r = pede("silvea.exemplo:6666", "/sistema-para-clinica-odontologica").await;
        assert_eq!(
            r.headers()[header::LOCATION],
            "https://silvea.exemplo/sistema-para-clinica-odontologica/"
        );
        let r = pede("lumiar.silvea.exemplo:6666", "/vitrine/").await;
        assert_eq!(r.headers()[header::LOCATION], "https://silvea.exemplo/");
        let r = pede("silvea.exemplo", "/sitemap.xml").await;
        let c = axum::body::to_bytes(r.into_body(), 1024).await.unwrap();
        assert_eq!(&c[..], b"<loc>https://silvea.exemplo/sistema-para-clinica-odontologica/</loc>");
        drop(b);
    }
}
