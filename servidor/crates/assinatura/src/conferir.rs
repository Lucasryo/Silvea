//! A página que o QR abre, `/c/{codigo}`, sem sessão. Com o código, diz se o papel vale, quem emitiu e quando. Com o
//! segredo escrito no papel, mostra de quem é e entrega o arquivo. É também por aqui que o validador do ITI
//! (`validar.iti.gov.br`) busca a receita assinada.
//!
//! Funciona sem JavaScript: na farmácia, o navegador é o que tiver.

use std::{
    collections::HashMap,
    fmt::Write as _,
    sync::{
        Arc, LazyLock,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::Duration,
};

use axum::{
    Form, Json,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use moka::future::Cache;
use nucleo::{
    App, Erro, Resposta,
    clinica::{Clinica, DoEndereco},
    erro::{Caminho, Corpo},
    sessao::resume,
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{dados::endereco_publico, papeis::resposta};

const VALIDADOR: HeaderValue = HeaderValue::from_static("https://validar.iti.gov.br");
/// Segredos errados até esperar, por papel e por origem.
const ERROS: u32 = 10;
const JANELA: Duration = Duration::from_secs(600);
type Contas = Cache<(Uuid, String), Arc<AtomicU32>>;
static CONTAS: LazyLock<Contas> =
    LazyLock::new(|| Cache::builder().max_capacity(50_000).time_to_live(JANELA).build());

#[derive(sqlx::FromRow)]
struct Achado {
    id: Uuid,
    codigo: String,
    tipo: String,
    titulo: String,
    paciente: Option<String>,
    emissor: String,
    emitido_em: OffsetDateTime,
    cancelado_em: Option<OffsetDateTime>,
    segredo_hash: Vec<u8>,
    hash: String,
    /// De quem é o certificado que assinou.
    titular: Option<String>,
    dominio: Option<String>,
    fuso: i32,
}

/// Só o nome do papel que não conta nada do tratamento.
fn nome_do_tipo(t: &str) -> &'static str {
    match t {
        "receita" | "antimicrobiano" | "controle_especial" => "Receita",
        "atestado" => "Atestado",
        "exame" => "Pedido de exame",
        "encaminhamento" => "Encaminhamento",
        "termo" => "Termo",
        "declaracao" => "Declaração",
        "recibo" => "Recibo",
        "orcamento" => "Orçamento",
        _ => "Documento",
    }
}

impl Achado {
    async fn busca(app: &App, c: &Clinica, codigo: &str) -> Resposta<Option<Self>> {
        let codigo = codigo.trim().to_uppercase();
        if codigo.len() != 8 || !codigo.is_ascii() {
            return Ok(None);
        }
        let mut tx = app.tx_da_clinica(c.id).await?;
        let a = sqlx::query_as(
            "select p.id, p.codigo, p.tipo, p.titulo, p.paciente, p.emissor, p.emitido_em, p.cancelado_em, p.segredo_hash, \
                 encode(p.hash, 'hex') as hash, k.titular, c.dominio, \
                 extract(epoch from (p.emitido_em at time zone c.fuso) - (p.emitido_em at time zone 'UTC'))::int as fuso \
             from papeis p join clinicas c on c.id = p.clinica_id left join certificados k on k.id = p.certificado_id \
             where p.codigo = $1",
        )
        .bind(codigo)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(a)
    }

    fn em(&self, t: OffsetDateTime) -> String {
        let l = time::UtcOffset::from_whole_seconds(self.fuso).unwrap_or(time::UtcOffset::UTC);
        papel::escrita::em_momento(t.to_offset(l))
    }

    /// Conta antes e devolve se acertar: tentativas mandadas juntas não passam todas pela mesma folga.
    async fn confere(&self, c: &Clinica, h: &HeaderMap, segredo: &str) -> Resposta<bool> {
        let origem = h.get("x-real-ip").and_then(|v| v.to_str().ok()).map(|v| v.chars().take(45).collect());
        let mut contas = vec![CONTAS.get_with((c.id, self.id.to_string()), async { Arc::default() }).await];
        if let Some(o) = origem {
            contas.push(CONTAS.get_with((c.id, o), async { Arc::default() }).await);
        }
        let antes: Vec<u32> = contas.iter().map(|k| k.fetch_add(1, Relaxed)).collect();
        let devolve = || {
            for k in &contas {
                k.fetch_sub(1, Relaxed);
            }
        };
        if antes.iter().any(|n| *n >= ERROS) {
            devolve();
            return Err(Erro::MuitasTentativas { segundos: 600 });
        }
        // Compara resumos, e todos os bytes: o tempo não conta o quanto chegou perto.
        let certo =
            resume(&limpo(segredo)).iter().zip(&self.segredo_hash).fold(0, |a, (x, y)| a | (x ^ y)) == 0;
        if certo {
            devolve();
        }
        Ok(certo)
    }

    fn json(&self, aberto: bool) -> Value {
        let iso = |t: OffsetDateTime| t.format(&time::format_description::well_known::Rfc3339).ok();
        let mut v = json!({
            "documento": nome_do_tipo(&self.tipo),
            "vale": self.cancelado_em.is_none(),
            "emissor": self.emissor,
            "emitido_em": iso(self.emitido_em),
            "cancelado_em": self.cancelado_em.and_then(iso),
            "assinado_por": self.titular,
        });
        if aberto {
            v["titulo"] = json!(self.titulo);
            v["paciente"] = json!(self.paciente);
            v["sha256"] = json!(self.hash);
        }
        v
    }
}

/// `GET /api/v1/c/{codigo}`
pub async fn ve(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    Caminho(codigo): Caminho<String>,
) -> Resposta<Json<Value>> {
    let a = Achado::busca(&app, &c, &codigo).await?.ok_or(Erro::NaoEncontrado)?;
    Ok(Json(a.json(false)))
}

#[derive(Deserialize)]
pub struct Segredo {
    segredo: String,
}

/// `POST /api/v1/c/{codigo}`
pub async fn abre(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    Caminho(codigo): Caminho<String>,
    h: HeaderMap,
    Corpo(e): Corpo<Segredo>,
) -> Resposta<Json<Value>> {
    let a = Achado::busca(&app, &c, &codigo).await?.ok_or(Erro::NaoEncontrado)?;
    if a.confere(&c, &h, &e.segredo).await? {
        Ok(Json(a.json(true)))
    } else {
        Err(Erro::invalido("segredo_errado", "O código não confere. Olhe de novo no papel."))
    }
}

type Pergunta = Query<HashMap<String, String>>;

/// `GET /c/{codigo}`: a página, ou a resposta que o validador do ITI espera quando é ele quem pergunta.
pub async fn pagina(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    Caminho(codigo): Caminho<String>,
    h: HeaderMap,
    Query(q): Pergunta,
) -> Resposta<Response> {
    let a = Achado::busca(&app, &c, &codigo).await?;
    if q.get("_format").is_some_and(|f| f.contains("validador-iti")) {
        return do_validador(&app, &c, a, &h, q.get("_secretCode").map_or("", String::as_str)).await;
    }
    Ok(match a {
        Some(a) => html(&c, StatusCode::OK, &mostra(&a, &Fase::Fechada)),
        None => html(&c, StatusCode::NOT_FOUND, NAO_ACHEI),
    })
}

/// `POST /c/{codigo}`: o formulário da página.
pub async fn pagina_aberta(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    Caminho(codigo): Caminho<String>,
    h: HeaderMap,
    Form(e): Form<Segredo>,
) -> Resposta<Response> {
    let Some(a) = Achado::busca(&app, &c, &codigo).await? else {
        return Ok(html(&c, StatusCode::NOT_FOUND, NAO_ACHEI));
    };
    Ok(match a.confere(&c, &h, &e.segredo).await {
        Ok(true) => html(&c, StatusCode::OK, &mostra(&a, &Fase::Aberta(limpo(&e.segredo)))),
        Ok(false) => html(&c, StatusCode::UNPROCESSABLE_ENTITY, &mostra(&a, &Fase::Errou)),
        Err(Erro::MuitasTentativas { .. }) => {
            html(&c, StatusCode::TOO_MANY_REQUESTS, &mostra(&a, &Fase::Espera))
        }
        Err(e) => return Err(e),
    })
}

/// `GET /c/{codigo}/arquivo?_secretCode=`: o PDF, para a pessoa e para o validador.
pub async fn arquivo(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    Caminho(codigo): Caminho<String>,
    h: HeaderMap,
    Query(q): Pergunta,
) -> Resposta<Response> {
    let Some(a) = Achado::busca(&app, &c, &codigo).await? else {
        return Ok(html(&c, StatusCode::NOT_FOUND, NAO_ACHEI));
    };
    if !a.confere(&c, &h, q.get("_secretCode").map_or("", String::as_str)).await? {
        return Ok(html(&c, StatusCode::UNAUTHORIZED, &mostra(&a, &Fase::Errou)));
    }
    let mut tx = app.tx_da_clinica(c.id).await?;
    let bytes: Vec<u8> = sqlx::query_scalar("select bytes from papel_bytes where papel_id = $1")
        .bind(a.id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    let mut r = resposta(bytes, &format!("{}-{}", nome_do_tipo(&a.tipo), a.codigo));
    deixa_o_validador(&mut r);
    Ok(r)
}

async fn do_validador(
    app: &App,
    c: &Clinica,
    a: Option<Achado>,
    h: &HeaderMap,
    segredo: &str,
) -> Resposta<Response> {
    // Cancelado ou sem assinatura digital também é "não existe": o validador só olha a assinatura, e diria que vale.
    let a = a.filter(|a| a.cancelado_em.is_none() && a.titular.is_some());
    let mut r = match a {
        None => StatusCode::NOT_FOUND.into_response(),
        Some(a) => match a.confere(c, h, segredo).await {
            Ok(true) => {
                let base = endereco_publico(app, &c.slug, a.dominio.as_deref());
                let url = format!("{base}/c/{}/arquivo?_secretCode={}", a.codigo, limpo(segredo));
                Json(json!({ "version": "1.0.0", "prescription": { "signatureFiles": [{ "url": url }] } }))
                    .into_response()
            }
            Ok(false) => StatusCode::UNAUTHORIZED.into_response(),
            Err(e) => e.into_response(),
        },
    };
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    deixa_o_validador(&mut r);
    Ok(r)
}

/// O validador pergunta pelo navegador de quem confere. Só a página dele lê a resposta.
fn deixa_o_validador(r: &mut Response) {
    r.headers_mut().insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, VALIDADOR);
    r.headers_mut().insert(header::VARY, HeaderValue::from_static("origin"));
}

fn limpo(segredo: &str) -> String {
    segredo.chars().filter(char::is_ascii_alphanumeric).take(64).collect::<String>().to_uppercase()
}

enum Fase {
    Fechada,
    Errou,
    Espera,
    Aberta(String),
}

/// Todo texto que alguém escreveu passa por aqui antes de entrar na página.
fn seguro(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            '\'' => s.push_str("&#39;"),
            c => s.push(c),
        }
    }
    s
}

const NAO_ACHEI: &str = "<div class=\"selo cinza\"><b>Não achamos este papel</b>\
    <p>Confira o código impresso embaixo do QR. São 8 letras e números, sem O, I, 0 e 1.</p></div>\
    <p class=\"fino\">Se o código está certo, trate este papel como não confirmado e fale com a clínica.</p>";

fn mostra(a: &Achado, fase: &Fase) -> String {
    let mut t = String::with_capacity(2000);
    let tipo = nome_do_tipo(&a.tipo);
    // Escrever num texto em memória não falha.
    let _ = match a.cancelado_em {
        None => write!(
            t,
            "<div class=\"selo vale\"><div><b>Este papel vale</b><p>{tipo} desta clínica.</p></div></div>"
        ),
        Some(c) => write!(
            t,
            "<div class=\"selo nao\"><div><b>Este papel foi cancelado</b><p>Não vale desde {}.</p></div></div>",
            a.em(c)
        ),
    };
    t.push_str("<dl>");
    let mut linha = |r: &str, v: &str| {
        let _ = write!(t, "<div><dt>{r}</dt><dd>{}</dd></div>", seguro(v));
    };
    linha("Quem emitiu", &a.emissor);
    linha("Quando", &a.em(a.emitido_em));
    match &a.titular {
        Some(n) => linha("Assinatura", &format!("Digital, com o certificado ICP-Brasil de {n}")),
        None => linha("Assinatura", "À mão, no papel"),
    }
    linha("Código", &a.codigo);
    if let Fase::Aberta(segredo) = fase {
        linha("Documento", &a.titulo);
        if let Some(p) = &a.paciente {
            linha("Paciente", p);
        }
        let _ = write!(
            t,
            "</dl><p>Compare com o que está no papel. Se algo não bater, vale o arquivo.</p>\
             <a class=\"botao\" href=\"/c/{0}/arquivo?_secretCode={segredo}\">Abrir o arquivo original</a>",
            a.codigo
        );
        if a.titular.is_some() {
            t.push_str(
                "<p class=\"fino\">Para conferir a assinatura no site do governo, abra o arquivo, salve e envie em \
                 <a href=\"https://validar.iti.gov.br\" rel=\"noreferrer\">validar.iti.gov.br</a>.</p>",
            );
        }
        let _ = write!(t, "<p class=\"fino quebra\">SHA-256 do arquivo: {}</p>", a.hash);
    } else {
        let recado = match fase {
            Fase::Errou => {
                "<p class=\"erro\" role=\"alert\">O código não confere. Olhe de novo no papel.</p>"
            }
            Fase::Espera => {
                "<p class=\"erro\" role=\"alert\">Foram muitas tentativas. Espere dez minutos e tente de novo.</p>"
            }
            _ => "",
        };
        let _ = write!(
            t,
            "</dl><form method=\"post\" action=\"/c/{}\"><label for=\"s\">Para ver o conteúdo, digite o código secreto impresso no papel</label>{recado}\
             <div class=\"junto\"><input id=\"s\" name=\"segredo\" required maxlength=\"20\" autocomplete=\"off\" autocapitalize=\"characters\" spellcheck=\"false\">\
             <button class=\"botao\">Ver</button></div></form>\
             <p class=\"fino\">Sem o código secreto, esta página não mostra nada do paciente.</p>",
            a.codigo
        );
    }
    t
}

/// O papel, na tela: fio, peso e espaço. Vermelho só quando não vale, sempre com o que ele diz escrito; o âmbar é o botão.
const ESTILO: &str = "*{box-sizing:border-box}body{margin:0;background:#fff;color:#17181A;font:16px/1.5 Inter,system-ui,-apple-system,'Segoe UI',sans-serif}\
main{max-width:560px;margin:0 auto;padding:28px 20px 56px}header{display:flex;align-items:center;gap:8px;font-weight:600;font-size:22px;letter-spacing:-.035em}\
header svg{width:26px;height:26px}h1{font-size:17px;line-height:1.35;font-weight:700;margin:36px 0 0}h1 span{display:block;font-size:14px;font-weight:400;color:#54565A}\
.selo{margin:28px 0 32px;border-top:2px solid #17181A;padding-top:18px}.selo b{display:block;font-size:clamp(34px,10vw,46px);line-height:1.04;letter-spacing:-.04em;font-weight:600}.selo p{margin:12px 0 0;color:#54565A}\
.vale b{color:#17181A}.nao b{color:#BD2130}\
dl{margin:0;border-bottom:1px solid #DCDCD9}dl div{display:flex;flex-wrap:wrap;gap:2px 16px;padding:13px 0;border-top:1px solid #DCDCD9}\
dt{color:#6C6E72;width:120px;font-size:14px;line-height:24px}dd{margin:0;flex:1 1 220px;font-weight:500;overflow-wrap:anywhere}form{margin-top:32px}\
label{display:block;font-weight:600;margin-bottom:12px}.junto{display:flex;gap:10px}input{flex:1;min-width:0;height:52px;border:0;border-bottom:2px solid #17181A;border-radius:0;padding:0;font:inherit;font-size:22px;font-weight:500;letter-spacing:.1em;text-transform:uppercase;background:none}\
.botao{display:inline-flex;align-items:center;justify-content:center;min-height:52px;padding:0 24px;border:0;border-radius:12px;background:#F9B52B;color:#1D1608;font:inherit;font-weight:600;text-decoration:none;cursor:pointer}\
input:focus-visible{outline:0;box-shadow:0 2px 0 #17181A}.botao:focus-visible,a:focus-visible{outline:3px solid #17181A;outline-offset:2px}.fino{color:#54565A;font-size:14px;margin:20px 0}.fino a{color:inherit}\
.quebra{overflow-wrap:anywhere}.erro{color:#BD2130;font-weight:500;margin:0 0 10px}footer{color:#6C6E72;font-size:14px;margin:40px 0 0}";

/// A mesma de `web/src/pecas/Gota.svelte`.
const GOTA: &str = "<svg viewBox=\"3 6.4 40 40\" aria-hidden=\"true\"><g transform=\"rotate(42 24 26)\"><path d=\"M24 2C24 2 41 17.5 41 29.5A17 17 0 0 1 7 29.5C7 17.5 24 2 24 2Z\" fill=\"#F9B52B\"/><path d=\"M24 0C24 11 14.5 14 16 22.5S31 29 31.5 37C31.8 41.5 28 45 25 48\" fill=\"none\" stroke=\"#fff\" stroke-width=\"4.4\"/></g></svg>";

fn html(c: &Clinica, st: StatusCode, miolo: &str) -> Response {
    let nome = seguro(&c.nome);
    let t = format!(
        "<!doctype html><html lang=\"pt-BR\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <meta name=\"robots\" content=\"noindex\"><title>Conferir papel, {nome}</title><style>{ESTILO}</style></head>\
         <body><main><header>{GOTA}silvea</header><h1>{nome}<span>Conferência de papel</span></h1>{miolo}\
         <footer>Página da {nome} para conferir papéis emitidos por ela.</footer></main></body></html>"
    );
    let mut r = (st, Html(t)).into_response();
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    // O segredo pode estar no endereço: nenhum site de fora fica sabendo dele.
    r.headers_mut().insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    r
}
