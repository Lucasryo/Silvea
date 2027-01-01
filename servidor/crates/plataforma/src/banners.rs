//! Os anúncios do site: a tira no alto e a janela de quem chega. O preço mora em Planos, e o desconto no cupom: aqui só se
//! escolhe o que anunciar. Quem leva ao site é `vitrine`.

use axum::{Json, extract::State};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use crate::{
    Casa, abertura,
    clinicas::{historia, medido},
    quem::{Manda, Quem},
    recursos::{dia, hoje},
};

async fn le(tx: &mut Tx, so: Option<&str>) -> Resposta<Vec<J<Value>>> {
    Ok(sqlx::query_scalar(
        "select to_jsonb(x) from (select b.lugar, b.ligado, b.titulo, b.texto, b.botao, b.cupom_id, c.codigo as cupom, b.de, b.ate, b.versao, \
             case when not b.ligado then 'desligado' when b.ate < $1 then 'acabou' when b.de > $1 then 'marcado' \
               when c.id is not null and (c.cortado_em is not null or c.vale_ate < $1 \
                 or c.usos_ate <= cupom_tomadas(c.id)) then 'sem_cupom' else 'no_ar' end as estado \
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
    let aberta = abertura::porta(&mut tx, false).await?.porta == "aberta";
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
