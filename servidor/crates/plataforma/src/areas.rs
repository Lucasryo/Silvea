//! O tipo de sistema de cada clínica: quais áreas da saúde ela atende. Escolhido na venda, e a clínica só usa.

use axum::{Json, extract::State};
use nucleo::{
    Erro, Resposta,
    areas::{self, AREAS, AreaDaSaude, escolhidas, falta_ligar},
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos::publica,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::{historia, uma},
    quem::{Atende, Quem},
    recursos::Regua,
};

/// As áreas que existem, com o que cada uma liga.
pub async fn lista(_q: Quem) -> Json<Value> {
    let itens: Vec<Value> = AREAS
        .iter()
        .map(|a| json!({ "id": a.id, "nome": a.nome, "texto": a.texto, "modulos": a.modulos }))
        .collect();
    Json(json!({ "itens": itens }))
}

/// Liga os módulos das áreas que a clínica alcança. Devolve os que ligou e os que o plano não leva.
pub async fn liga(
    tx: &mut Tx,
    clinica: Uuid,
    areas: &[&AreaDaSaude],
) -> Resposta<(Vec<&'static str>, Vec<&'static str>)> {
    let c = uma(tx, clinica).await?;
    let ajustes = Regua::le(tx, Some(&[clinica])).await?.ajustes(clinica, &c.plano_id, &c.modulos);
    let (ligou, fora) = falta_ligar(areas, &ajustes);
    if !ligou.is_empty() {
        sqlx::query("select liga_modulos($1, $2)").bind(clinica).bind(&ligou).execute(&mut **tx).await?;
    }
    Ok((ligou, fora))
}

#[derive(Deserialize)]
pub struct Escolha {
    areas: Vec<String>,
    /// Vazio, fica o de antes.
    jeito: Option<String>,
    versao: i32,
}

pub async fn muda(
    State(casa): State<Casa>,
    Atende(q): Atende,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Escolha>,
) -> Resposta<Json<Value>> {
    let novas = escolhidas(&e.areas)?;
    let ids: Vec<&str> = novas.iter().map(|a| a.id).collect();
    let mut tx = casa.tx().await?;
    let antes = uma(&mut tx, id).await?;
    if antes.areas_versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    let jeito = areas::jeito(e.jeito.as_deref().unwrap_or(&antes.jeito))?;
    let mudou = antes.areas != ids || antes.jeito != jeito || e.versao == 0;
    if mudou {
        let gravou = sqlx::query(
            "insert into clinica_areas (clinica_id, areas, jeito) values ($1, $2, $4) \
             on conflict (clinica_id) do update set areas = $2, jeito = $4, versao = clinica_areas.versao + 1 where clinica_areas.versao = $3",
        )
        .bind(id)
        .bind(&ids)
        .bind(e.versao)
        .bind(jeito)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if gravou == 0 {
            return Err(Erro::VersaoAntiga);
        }
    }
    let (ligou, fora) = liga(&mut tx, id, &novas).await?;
    let versao = e.versao + i32::from(mudou);
    if mudou || !ligou.is_empty() {
        let d = json!({ "de": antes.areas, "para": ids, "ligou": ligou, "fora": fora,
            "jeito": jeito, "jeito_de": antes.jeito });
        historia(&mut tx, &q, "mudou_areas", id, d).await?;
        // Quem está com a tela aberta lá troca de menu na hora.
        publica(&mut tx, id, "modulos", id, versao).await?;
    }
    tx.commit().await?;
    casa.app.esquece_modulos(id).await;
    Ok(Json(json!({ "areas": ids, "jeito": jeito, "versao": versao, "ligou": ligou, "fora": fora })))
}
