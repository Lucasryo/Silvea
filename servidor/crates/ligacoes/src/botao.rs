//! O botão para o site da clínica e a página que ele abre. Quem chega pelo site diz quem é, ganha uma ficha nova e segue
//! para o agendamento pelo link, o mesmo que a recepção manda. Módulo `agendamento_online`.
//!
//! A ficha é sempre nova, mesmo que o nome e o telefone já existam: dizer "você já é paciente", ou mostrar o que ela tem
//! marcado, contaria a um estranho quem se trata ali. A equipe junta as duas depois.

use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, HeaderName, StatusCode, Uri, header},
    response::{Html, IntoResponse, Redirect, Response},
};
use nucleo::{
    App, Erro, Resposta,
    auditoria::registra_de,
    clinica::{Clinica, DoEndereco},
    novo_id, seguro,
    sessao::{Quem, novo_token},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::{
    aberta::pacientes::arruma,
    comum::{MODULO, endereco, entra, ligado},
};

const ONLINE: &str = "agendamento_online";
/// Fichas que o site cria por hora. Passou disto não é gente: a página manda ligar.
const POR_HORA: i64 = 30;

pub async fn trecho(State(app): State<App>, Quem(s): Quem, h: HeaderMap) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    app.exige_modulo(&s, ONLINE).await?;
    let aqui = endereco(&app, &h)?;
    Ok(Json(json!({
        "codigo": format!("<script src=\"{aqui}/botao.js\" data-texto=\"Marcar consulta\"></script>"),
        "endereco": format!("{aqui}/marcar"),
    })))
}

pub async fn arquivo(_: DoEndereco) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
            // É o único arquivo nosso feito para rodar na página dos outros.
            (HeaderName::from_static("cross-origin-resource-policy"), "cross-origin"),
        ],
        include_str!("botao.js"),
    )
}

async fn aberto(app: &App, c: &Clinica) -> Resposta<bool> {
    if !ligado(app, c.id, MODULO).await? || !ligado(app, c.id, ONLINE).await? {
        return Ok(false);
    }
    let parou: bool =
        sqlx::query_scalar("select exists (select 1 from ligacoes_paradas where ligacao = 'botao_no_site')")
            .fetch_one(&app.banco)
            .await?;
    Ok(!parou)
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Veio {
    nome: String,
    telefone: String,
    nascimento: String,
    /// Fica escondido: gente não vê, programa que preenche tudo preenche.
    site: String,
}

fn pagina(c: &Clinica, v: &Veio, recado: Option<&str>, status: StatusCode) -> Response {
    let recado =
        recado.map(|r| format!("<p class=\"erro\" role=\"alert\">{}</p>", seguro(r))).unwrap_or_default();
    let html = format!(
        "<!doctype html><html lang=\"pt-BR\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\">\
<meta name=\"robots\" content=\"noindex\"><title>Marcar, {nome}</title><style>\
*{{box-sizing:border-box}}body{{margin:0;font:17px/1.5 Inter,system-ui,sans-serif;color:#17181A;background:#fff}}\
main{{max-width:480px;margin:0 auto;padding:32px 24px}}h1{{font-size:30px;line-height:1.15;margin:0 0 8px}}p{{margin:0 0 20px;color:#54565A}}\
label{{display:block;margin:0 0 16px;font-size:15px;color:#54565A}}input{{display:block;width:100%;min-height:48px;margin-top:6px;padding:0 14px;border:1px solid #DCDCD9;border-radius:9px;font:inherit;color:#17181A;background:#fff}}\
input:focus-visible,button:focus-visible{{outline:3px solid #F9B52B;outline-offset:2px}}\
button{{width:100%;min-height:52px;margin-top:8px;border:0;border-radius:9px;background:#F9B52B;color:#1D1608;font:600 17px/1 inherit;font-family:inherit;cursor:pointer}}\
.erro{{padding:12px 14px;border-radius:9px;background:#FBEDEE;color:#BD2130}}.x{{position:absolute;left:-9999px}}small{{display:block;margin-top:20px;color:#6C6E72}}\
</style></head><body><main><h1>Marcar em {nome}</h1><p>Diga quem vem. Na tela seguinte você escolhe o dia e a hora.</p>{recado}\
<form method=\"post\" action=\"/marcar\"><label>Nome inteiro<input name=\"nome\" autocomplete=\"name\" required minlength=\"2\" maxlength=\"160\" value=\"{quem}\"></label>\
<label>Telefone com DDD<input name=\"telefone\" type=\"tel\" autocomplete=\"tel\" required maxlength=\"30\" value=\"{fone}\"></label>\
<label>Data de nascimento<input name=\"nascimento\" type=\"date\" autocomplete=\"bday\" required value=\"{nasceu}\"></label>\
<label class=\"x\" aria-hidden=\"true\">Site<input name=\"site\" tabindex=\"-1\" autocomplete=\"off\"></label>\
<button>Continuar</button></form><small>Seus dados vão só para a clínica, para marcar o horário.</small></main></body></html>",
        nome = seguro(&c.nome),
        quem = seguro(&v.nome),
        fone = seguro(&v.telefone),
        nasceu = seguro(&v.nascimento),
    );
    (status, [(header::CACHE_CONTROL, "no-store")], Html(html)).into_response()
}

fn fechada(c: &Clinica) -> Response {
    let html = format!(
        "<!doctype html><html lang=\"pt-BR\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{n}</title></head>\
<body style=\"font:17px/1.5 Inter,system-ui,sans-serif;color:#17181A;max-width:480px;margin:0 auto;padding:32px 24px\"><h1 style=\"font-size:26px\">{n}</h1>\
<p>Por aqui não dá para marcar agora. Fale com a clínica.</p></body></html>",
        n = seguro(&c.nome)
    );
    (StatusCode::NOT_FOUND, [(header::CACHE_CONTROL, "no-store")], Html(html)).into_response()
}

pub async fn mostra(State(app): State<App>, DoEndereco(c): DoEndereco) -> Resposta<Response> {
    Ok(if aberto(&app, &c).await? { pagina(&c, &Veio::default(), None, StatusCode::OK) } else { fechada(&c) })
}

pub async fn comeca(State(app): State<App>, DoEndereco(c): DoEndereco, corpo: String) -> Resposta<Response> {
    if !aberto(&app, &c).await? {
        return Ok(fechada(&c));
    }
    // Formulário vem escrito como o que segue o `?` de um endereço, e há quem o leia assim aqui dentro.
    let v: Veio = Some(corpo)
        .filter(|t| t.len() <= 4096)
        .and_then(|t| format!("/?{t}").parse::<Uri>().ok())
        .and_then(|u| Query::try_from_uri(&u).ok())
        .map(|Query(v)| v)
        .unwrap_or_default();
    match entra_pelo_site(&app, &c, &v).await {
        Ok(segredo) => Ok(Redirect::to(&format!("/p#{segredo}")).into_response()),
        Err(Erro::Invalido { mensagem, .. } | Erro::Conflito { mensagem, .. }) => {
            Ok(pagina(&c, &v, Some(&mensagem), StatusCode::UNPROCESSABLE_ENTITY))
        }
        Err(e) => Err(e),
    }
}

async fn entra_pelo_site(app: &App, c: &Clinica, v: &Veio) -> Resposta<String> {
    if !v.site.is_empty() {
        return Err(Erro::invalido("nao_deu", "Não deu para continuar. Fale com a clínica."));
    }
    if v.nascimento.trim().is_empty() || v.telefone.trim().is_empty() {
        return Err(Erro::invalido("falta", "Preencha o telefone e a data de nascimento."));
    }
    let campos = arruma(
        json!({ "nome": v.nome, "telefone": v.telefone, "nascimento": v.nascimento })
            .as_object()
            .unwrap_or(&Map::new()),
    )?;
    let (segredo, resumo) = novo_token()?;
    let mut tx = app.tx_do_paciente(c.id).await?;
    // Quem voltou e preencheu de novo hoje cai na ficha que ele mesmo criou, e só nela.
    let (na_hora, dele, dono): (i64, Option<Uuid>, Option<Uuid>) = sqlx::query_as(
        "with u as (select a.alvo_id, a.quando from auditoria a where a.acao = 'criou_pelo_site' and a.id > $1 order by a.id desc limit 500) \
         select (select count(*) from u where quando > now() - interval '1 hour'), \
                (select p.id from u join pacientes p on p.id = u.alvo_id and p.junto_de is null \
                  where p.nome = $2 and p.telefone = $3 and p.nascimento = $4::date order by u.quando desc limit 1), \
                (select g.id from usuarios g where g.cargo = 'Gerencia' and g.ativo order by g.criado_em, g.id limit 1)",
    )
    .bind(ontem())
    .bind(campos["nome"].as_str())
    .bind(campos["telefone"].as_str())
    .bind(campos["nascimento"].as_str())
    .fetch_one(&mut *tx)
    .await?;
    let dono =
        dono.ok_or_else(|| Erro::conflito("nao_deu", "Não deu para continuar. Fale com a clínica."))?;
    let paciente = if let Some(id) = dele {
        id
    } else {
        if na_hora >= POR_HORA {
            return Err(Erro::conflito("muita_gente", "Muita gente marcando agora. Fale com a clínica."));
        }
        let id = novo_id();
        registra_de(&mut tx, c.id, None, "criou_pelo_site", "paciente", Some(id), None).await?;
        sqlx::query(
            "insert into pacientes (clinica_id, id, nome, telefone, nascimento) \
             select $1, $2, r.nome, r.telefone, r.nascimento from jsonb_populate_record(null::pacientes, $3) r",
        )
        .bind(c.id)
        .bind(id)
        .bind(Value::Object(campos))
        .execute(&mut *tx)
        .await?;
        id
    };
    sqlx::query("update links set encerrado_em = now() where assunto = 'agendar' and assunto_id = $1 and encerrado_em is null and not por_email")
        .bind(paciente)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "with c as (select conta_ligacao('botao_no_site', true)) \
         insert into links (clinica_id, token_hash, paciente_id, assunto, assunto_id, expira_em, criado_por) \
         select $1, $2, $3, 'agendar', $3, now() + interval '2 hours', $4 from c",
    )
    .bind(c.id)
    .bind(resumo.as_slice())
    .bind(paciente)
    .bind(dono)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(segredo)
}

fn ontem() -> Uuid {
    let ms = (time::OffsetDateTime::now_utc() - time::Duration::DAY).unix_timestamp_nanos() / 1_000_000;
    Uuid::from_u128(u128::try_from(ms).unwrap_or(0) << 80)
}
