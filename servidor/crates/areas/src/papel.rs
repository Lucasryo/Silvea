//! A carteira de vacinas em papel, com o que foi aplicado aqui e o que veio de outro lugar.

use assinatura::{Casa, dados, papeis};
use axum::{extract::State, response::Response};
use nucleo::{App, Permissao, Resposta, auditoria, erro::Caminho, sessao::Quem};
use papel::{Celula, Coluna, Formato, Par, Peca, Quadro, Relatorio, Tipo, escrita::em_data};
use serde_json::json;
use time::Date;
use uuid::Uuid;

use crate::{comum::leu, vacinas::MODULO};

/// Mais do que cabe na vida de uma pessoa: protege o papel, não corta ninguém.
const NO_PAPEL: usize = 300;

#[derive(sqlx::FromRow)]
struct Dose {
    vacina: String,
    dose: Option<String>,
    aplicada_em: Date,
    lote: Option<String>,
    fabricante: Option<String>,
    local: Option<String>,
    fora: bool,
    por: Option<String>,
    proxima_em: Option<Date>,
}

fn celula(t: Option<String>) -> Celula {
    t.map_or(Celula::Vazio, Celula::Texto)
}

pub async fn carteira(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
) -> Resposta<Response> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    leu(&mut tx, &s, paciente).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?.em(Formato::A4Deitado);
    let quem = dados::paciente(&mut tx, paciente, casa.hoje()).await?.papel;
    let doses: Vec<Dose> = sqlx::query_as(
        "select v.vacina, v.dose, v.aplicada_em, v.lote, v.fabricante, v.local, v.fora, v.proxima_em, \
             (select u.nome from usuarios u where u.clinica_id = v.clinica_id and u.id = v.registrada_por) as por \
         from vacinas v where v.paciente_id = $1 order by v.aplicada_em, v.id limit 301",
    )
    .bind(paciente)
    .fetch_all(&mut *tx)
    .await?;
    auditoria::registra(
        &mut tx,
        &s,
        "imprimiu",
        "paciente",
        Some(paciente),
        Some(json!({ "modelo": "vacinas" })),
    )
    .await?;
    tx.commit().await?;

    let cortou = doses.len() > NO_PAPEL;
    let mut filtros = vec![Par::novo("Nome", &quem.nome)];
    if let Some(n) = quem.nascimento {
        filtros.push(Par::novo("Nascimento", em_data(n)));
    }
    let linhas = doses
        .into_iter()
        .take(NO_PAPEL)
        .map(|d| {
            vec![
                Celula::Texto(d.vacina),
                celula(d.dose),
                Celula::Data(d.aplicada_em),
                celula(d.lote),
                celula(d.fabricante),
                celula(d.local),
                if d.fora { Celula::Texto("Em outro lugar".into()) } else { celula(d.por) },
                d.proxima_em.map_or(Celula::Vazio, Celula::Data),
            ]
        })
        .collect();
    let peca = Relatorio {
        titulo: "Carteira de vacinas".into(),
        periodo: None,
        filtros,
        numeros: vec![],
        quadros: vec![Quadro {
            titulo: None,
            nota: cortou.then(|| format!("Saíram as {NO_PAPEL} primeiras. As outras estão no sistema.")),
            colunas: vec![
                Coluna::nova("Vacina", Tipo::Texto),
                Coluna::nova("Dose", Tipo::Texto),
                Coluna::nova("Data", Tipo::Quando),
                Coluna::nova("Lote", Tipo::Texto),
                Coluna::nova("Fabricante", Tipo::Texto),
                Coluna::nova("Local", Tipo::Texto),
                Coluna::nova("Quem aplicou", Tipo::Texto),
                Coluna::nova("Próxima", Tipo::Quando),
            ],
            linhas,
            total: None,
        }],
        definicoes: vec![],
        por: Some(s.nome.clone()),
    };
    Ok(papeis::resposta(casa.imprime(Peca::Relatorio(peca)).await?, &format!("vacinas de {}", quem.nome)))
}
