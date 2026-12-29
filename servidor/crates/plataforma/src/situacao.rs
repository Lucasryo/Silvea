//! `/situacao`: a página que a clínica abre quando desconfia do sistema. Sai pronta do servidor, sem depender da tela,
//! e diz a verdade mesmo quando ninguém escreveu nada ainda. O que aparece de incidente é o que a equipe publicou.

use std::{fmt::Write as _, sync::Arc, time::Instant};

use axum::{
    extract::State,
    http::{HeaderValue, header},
    response::{Html, IntoResponse, Response},
};
use nucleo::{Resposta, seguro};
use time::{OffsetDateTime, UtcOffset};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::{Casa, medidas};

/// A página é a mesma para todo mundo, e num dia ruim todo mundo abre ao mesmo tempo.
const GUARDA_S: u64 = 30;

#[derive(Clone)]
pub struct Pagina {
    pub casa: Casa,
    pub pronta: Arc<Mutex<Option<(Instant, String)>>>,
}

const ESTILO: &str = "*{box-sizing:border-box}body{margin:0;background:#fff;color:#17181A;font:16px/1.5 Inter,system-ui,-apple-system,'Segoe UI',sans-serif}\
main{max-width:720px;margin:0 auto;padding:28px 20px 72px}header{display:flex;align-items:center;gap:8px;font-weight:600;font-size:22px;letter-spacing:-.035em}header svg{width:26px;height:26px}\
h1{font-size:clamp(34px,8vw,52px);line-height:1.04;letter-spacing:-.045em;font-weight:600;margin:56px 0 12px}h1.mal{color:#BD2130}h1.olhar{color:#A5430B}.fino{color:#54565A;margin:0}\
h2{font-size:17px;margin:56px 0 4px;letter-spacing:-.01em}.dias{display:flex;gap:2px;height:44px;margin:18px 0 8px}.dias i{flex:1;border-radius:2px;background:#D5D5D2;min-width:1px}.dias .bom{background:#45474B}.dias .meio{background:#D98A5B}.dias .ruim{background:#BD2130}\
.pontas{display:flex;justify-content:space-between;color:#6C6E72;font-size:14px}article{border-top:1px solid #DCDCD9;padding:20px 0}article h3{margin:0;font-size:16px}article time,article small{color:#6C6E72;font-size:14px}\
ol{list-style:none;margin:14px 0 0;padding:0 0 0 18px;border-left:2px solid #ECECEA}li{position:relative;padding:0 0 14px}li:before{content:'';position:absolute;left:-23px;top:8px;width:8px;height:8px;border-radius:50%;background:#45474B}li:last-child{padding:0}li b{display:block;font-size:14px}\
footer{color:#6C6E72;font-size:14px;margin-top:56px;border-top:1px solid #DCDCD9;padding-top:18px}";

/// A mesma de `web/src/pecas/Gota.svelte`.
const GOTA: &str = "<svg viewBox=\"3 6.4 40 40\" aria-hidden=\"true\"><g transform=\"rotate(42 24 26)\"><path d=\"M24 2C24 2 41 17.5 41 29.5A17 17 0 0 1 7 29.5C7 17.5 24 2 24 2Z\" fill=\"#F9B52B\"/><path d=\"M24 0C24 11 14.5 14 16 22.5S31 29 31.5 37C31.8 41.5 28 45 25 48\" fill=\"none\" stroke=\"#fff\" stroke-width=\"4.4\"/></g></svg>";

fn hora(t: OffsetDateTime) -> String {
    let t = t.to_offset(UtcOffset::from_hms(-3, 0, 0).unwrap_or(UtcOffset::UTC));
    format!("{:02}/{:02} às {:02}:{:02}", t.day(), u8::from(t.month()), t.hour(), t.minute())
}
/// 99,98: duas casas, sem arredondar para cem o que não foi cem.
fn por_cento(b: f64) -> String {
    let v = (b * 10_000.0 + 1e-6).floor() / 100.0;
    let t = format!("{v:.2}").replace('.', ",");
    t.strip_suffix(",00").map_or(t.clone(), str::to_owned)
}
fn situacao(s: &str) -> &'static str {
    match s {
        "identificado" => "Causa encontrada",
        "acompanhando" => "Corrigido, de olho",
        "resolvido" => "Resolvido",
        _ => "Investigando",
    }
}

#[derive(sqlx::FromRow)]
struct Incidente {
    id: Uuid,
    titulo: String,
    nivel: String,
    abriu_em: OffsetDateTime,
    fechou_em: Option<OffsetDateTime>,
}

async fn monta(casa: &Casa) -> Resposta<String> {
    let mut tx = casa.tx().await?;
    let m = medidas::meta(&mut tx).await?;
    let l: Vec<Incidente> = sqlx::query_as(
        "select id, coalesce(titulo_publico, titulo) as titulo, nivel, abriu_em, fechou_em from plataforma_incidentes \
         where publico and (fechou_em is null or fechou_em > now() - interval '30 days') order by fechou_em is not null, abriu_em desc limit 20",
    )
    .fetch_all(&mut *tx)
    .await?;
    let notas: Vec<(Uuid, OffsetDateTime, String, String)> = sqlx::query_as(
        "select incidente_id, quando, situacao, texto from plataforma_incidentes_notas where publico and incidente_id = any($1) order by quando desc, id desc",
    )
    .bind(l.iter().map(|i| i.id).collect::<Vec<_>>())
    .fetch_all(&mut *tx)
    .await?;
    // O sistema sabe que está mal antes de alguém escrever: dizer "tudo certo" nessa hora seria mentira.
    let sentido: bool = sqlx::query_scalar(
        "select exists (select 1 from plataforma_incidentes where fechou_em is null and regra in ('falhas', 'lotacao', 'lentidao'))",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let aberto = |nivel: &str| l.iter().any(|i| i.fechou_em.is_none() && i.nivel == nivel);
    let (tom, titulo, texto) = if aberto("mal") {
        ("mal", "Temos um problema agora", "A equipe está nele. Veja abaixo o que já se sabe.")
    } else if aberto("olhar") {
        ("olhar", "Funcionando, com um aviso", "Veja abaixo o que está acontecendo.")
    } else if sentido {
        ("olhar", "Mais lento que o normal", "Percebemos agora há pouco e a equipe já foi avisada.")
    } else {
        ("", "Tudo funcionando", "Agenda, atendimento e cadastro respondendo normalmente.")
    };
    let mut s = String::with_capacity(16_000);
    // Escrever num texto em memória não falha.
    let _ = write!(
        s,
        "<!doctype html><html lang=\"pt-BR\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <meta http-equiv=\"refresh\" content=\"60\"><meta name=\"robots\" content=\"noindex\"><title>{titulo}, situação da Silvea</title><style>{ESTILO}</style></head>\
         <body><main><header>{GOTA}silvea</header><h1 class=\"{tom}\">{titulo}</h1><p class=\"fino\">{texto}</p>\
         <p class=\"fino\">Conferido em {}.</p>",
        hora(OffsetDateTime::now_utc())
    );
    let falta = 90usize.saturating_sub(m.dias.len());
    let _ = write!(
        s,
        "<h2>Últimos 90 dias</h2><p class=\"fino\">{}% do tempo atendendo bem, nos últimos 30.</p><div class=\"dias\" role=\"img\" aria-label=\"Um traço por dia\">",
        por_cento(m.bom())
    );
    s.push_str(&"<i title=\"Sem medida\"></i>".repeat(falta));
    for d in &m.dias {
        let cor = match d.perdidos() {
            p if p < 5.0 => "bom",
            p if p < 60.0 => "meio",
            _ => "ruim",
        };
        let _ = write!(
            s,
            "<i class=\"{cor}\" title=\"{:02}/{:02}: {}%\"></i>",
            d.dia.day(),
            u8::from(d.dia.month()),
            por_cento(d.bom())
        );
    }
    s.push_str("</div><div class=\"pontas\"><span>90 dias atrás</span><span>Hoje</span></div><h2>O que aconteceu</h2>");
    if l.is_empty() {
        s.push_str("<p class=\"fino\">Nada para contar nos últimos 30 dias.</p>");
    }
    for i in &l {
        let fim = i
            .fechou_em
            .map_or_else(|| ", ainda aberto".to_owned(), |f| format!(", resolvido em {}", hora(f)));
        let _ = write!(
            s,
            "<article><h3>{}</h3><small>Desde {}{fim}</small><ol>",
            seguro(&i.titulo),
            hora(i.abriu_em)
        );
        for (_, quando, st, texto) in notas.iter().filter(|n| n.0 == i.id) {
            let _ =
                write!(s, "<li><b>{}</b>{} <time>{}</time></li>", situacao(st), seguro(texto), hora(*quando));
        }
        s.push_str("</ol></article>");
    }
    s.push_str("<footer>Esta página se atualiza sozinha a cada minuto. Conta como atendendo bem o tempo no ar em que os pedidos deram certo.</footer></main></body></html>");
    Ok(s)
}

pub async fn pagina(State(p): State<Pagina>) -> Resposta<Response> {
    let mut pronta = p.pronta.lock().await;
    let html = match pronta.as_ref() {
        Some((t, h)) if t.elapsed().as_secs() < GUARDA_S => h.clone(),
        _ => {
            let h = monta(&p.casa).await?;
            *pronta = Some((Instant::now(), h.clone()));
            h
        }
    };
    drop(pronta);
    let mut r = Html(html).into_response();
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=30"));
    Ok(r)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn quase_cem_nao_vira_cem() {
        assert_eq!(por_cento(1.0), "100");
        assert_eq!(por_cento(0.99999), "99,99");
        assert_eq!(por_cento(0.9995), "99,95");
        assert_eq!(por_cento(0.5), "50");
    }
}
