//! O que o site mostra e muda sem publicar versão: os preços dos planos, a tira no alto e a janela de quem chega. O preço
//! mora em Planos, e o desconto no cupom: aqui só se escolhe o que anunciar.

use std::{sync::Arc, time::Instant};

use axum::{
    Json,
    extract::State,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use time::Date;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::{
    Casa,
    abertura::{self, DO_SITE},
    assinatura::cupons,
    clinicas::{historia, medido},
    quem::{Manda, Quem},
    recursos::{dia, hoje},
};

#[derive(FromRow)]
struct Banner {
    lugar: String,
    titulo: String,
    texto: Option<String>,
    botao: String,
    cupom_id: Option<Uuid>,
    ate: Option<Date>,
}

/// Muitos visitantes ao mesmo tempo, uma leitura do banco. O painel muda, e o site mostra em até um minuto e pouco.
const GUARDA_S: u64 = 20;

#[derive(Clone)]
pub struct Oferta {
    pub casa: Casa,
    pub pronta: Arc<Mutex<Option<(Instant, Value)>>>,
}

/// `GET /oferta`: público, sem sessão. O que sai aqui qualquer visitante do site já vê.
pub async fn oferta(State(o): State<Oferta>) -> Resposta<Response> {
    let mut pronta = o.pronta.lock().await;
    let v = match pronta.as_ref() {
        Some((t, v)) if t.elapsed().as_secs() < GUARDA_S => v.clone(),
        _ => {
            let v = monta(&o.casa).await?;
            *pronta = Some((Instant::now(), v.clone()));
            v
        }
    };
    drop(pronta);
    let mut r = Json(v).into_response();
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=60"));
    Ok(r)
}

async fn monta(casa: &Casa) -> Resposta<Value> {
    let mut tx = casa.tx().await?;
    let mut planos = abertura::oferta(&mut tx, DO_SITE.first().copied().unwrap_or_default()).await?;
    planos.retain(|p| p.preco > 0);
    let banners: Vec<Banner> = sqlx::query_as(
        "select lugar, titulo, texto, botao, cupom_id, ate from site_banners \
         where ligado and coalesce(de, $1) <= $1 and coalesce(ate, $1) >= $1",
    )
    .bind(hoje())
    .fetch_all(&mut *tx)
    .await?;
    let ids: Vec<Uuid> = banners.iter().filter_map(|b| b.cupom_id).collect();
    let valem = cupons::que_valem(&mut tx, &ids).await?;
    let aberta = abertura::compra_sozinho(&mut tx).await?;
    tx.commit().await?;
    let mut v = json!({ "planos": planos, "aberta": aberta, "faixa": null, "entrada": null });
    for b in banners {
        let cupom = match b.cupom_id {
            None => None,
            // Anunciar desconto que não vale mais é pior que não anunciar nada.
            Some(id) => match valem.iter().find(|c| c.id == id) {
                Some(c) => Some(cupons::com_precos(c, planos.iter().map(|p| (p.id.as_str(), p.preco)))),
                None => continue,
            },
        };
        v[b.lugar] = json!({ "titulo": b.titulo, "texto": b.texto, "botao": b.botao, "cupom": cupom,
            "ate": b.ate.map(|d| d.to_string()) });
    }
    Ok(v)
}

async fn le(tx: &mut Tx, so: Option<&str>) -> Resposta<Vec<J<Value>>> {
    Ok(sqlx::query_scalar(
        "select to_jsonb(x) from (select b.lugar, b.ligado, b.titulo, b.texto, b.botao, b.cupom_id, c.codigo as cupom, b.de, b.ate, b.versao, \
             case when not b.ligado then 'desligado' when b.ate < $1 then 'acabou' when b.de > $1 then 'marcado' \
               when c.id is not null and (c.cortado_em is not null or c.vale_ate < $1 \
                 or c.usos_ate <= (select count(*) from cupom_usos u where u.cupom_id = c.id)) then 'sem_cupom' else 'no_ar' end as estado \
           from site_banners b left join cupons c on c.id = b.cupom_id where $2::text is null or b.lugar = $2 order by b.lugar desc) x",
    )
    .bind(hoje())
    .bind(so)
    .fetch_all(&mut **tx)
    .await?)
}

/// `GET /plataforma/banners`: a tira e a janela, nesta ordem.
pub async fn lista(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let itens = le(&mut tx, None).await?;
    let porta: String = sqlx::query_scalar("select porta from abertura_porta").fetch_one(&mut *tx).await?;
    let aberta = abertura::compra_sozinho(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens, "porta": porta, "aberta": aberta })))
}

#[derive(Deserialize)]
pub struct Muda {
    versao: i32,
    ligado: bool,
    titulo: String,
    texto: Option<String>,
    botao: String,
    cupom_id: Option<Uuid>,
    de: Option<String>,
    ate: Option<String>,
}

/// `PUT /plataforma/banners/{lugar}`: `faixa` ou `entrada`.
pub async fn muda(
    State(casa): State<Casa>,
    Manda(q): Manda,
    Caminho(lugar): Caminho<String>,
    Corpo(m): Corpo<Muda>,
) -> Resposta<Json<Value>> {
    let vazio = |t: &Option<String>| t.as_deref().is_none_or(|t| t.trim().is_empty());
    let titulo = medido(&m.titulo, if m.ligado { 3 } else { 0 }, 80, "Título")?;
    let texto = if vazio(&m.texto) {
        None
    } else {
        Some(medido(m.texto.as_deref().unwrap_or_default(), 1, 200, "Texto")?)
    };
    let botao = medido(&m.botao, 2, 30, "Botão")?;
    let quando = |t: Option<String>| t.filter(|d| !d.is_empty()).map(|d| dia(&d)).transpose();
    let (de, ate) = (quando(m.de)?, quando(m.ate)?);
    if de.zip(ate).is_some_and(|(de, ate)| de > ate) {
        return Err(Erro::invalido("dia_invalido", "O último dia vem depois do primeiro."));
    }
    let mut tx = casa.tx().await?;
    if le(&mut tx, Some(&lugar)).await?.is_empty() {
        return Err(Erro::NaoEncontrado);
    }
    let mudou = sqlx::query(
        "update site_banners set ligado = $3, titulo = $4, texto = $5, botao = $6, cupom_id = $7, de = $8, ate = $9, versao = versao + 1 \
         where lugar = $1 and versao = $2",
    )
    .bind(&lugar)
    .bind(m.versao)
    .bind(m.ligado)
    .bind(&titulo)
    .bind(&texto)
    .bind(&botao)
    .bind(m.cupom_id)
    .bind(de)
    .bind(ate)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        let e = Erro::from(e);
        if e.regra() == Some("site_banners_cupom_id_fkey") {
            Erro::invalido("cupom_desconhecido", "Escolha um cupom da lista.")
        } else {
            e
        }
    })?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    historia(
        &mut tx,
        &q,
        "mudou_banner",
        None,
        json!({ "lugar": lugar, "ligado": m.ligado, "titulo": titulo }),
    )
    .await?;
    let v = le(&mut tx, Some(&lugar)).await?.pop().ok_or(Erro::NaoEncontrado)?.0;
    tx.commit().await?;
    Ok(Json(v))
}
