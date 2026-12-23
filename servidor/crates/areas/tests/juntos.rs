//! O que cruza com outra área: voltar a área de uma pessoa, e juntar dois cadastros da mesma pessoa.
#![allow(clippy::unwrap_used, clippy::panic)]
mod comum;
use apoio::{Banca, PIN};
use axum::middleware::from_fn_with_state;
use comum::*;
use nucleo::desfazer::{self, Motor};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn casa_inteira(dono: PgPool) -> Banca {
    Banca::nova_com(dono, |app| {
        let motor = Motor::novo(vec![agenda::area(), identidade::area(), areas::area()]);
        let por_fora = from_fn_with_state((app.clone(), motor.clone()), desfazer::camada);
        areas::rotas().merge(cadastro::rotas()).merge(desfazer::rotas(motor)).layer(por_fora).with_state(app)
    })
    .await
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn voltar_a_area_da_pessoa_diz_a_frase(dono: PgPool) {
    let b = casa_inteira(dono).await;
    areas_da(&b, b.casas[0].id, &["fisioterapia", "podologia"]).await;
    let rota = format!("/profissionais/{}/area", b.casas[0].profissional);
    let (_, previa) = b.vai_e_volta(Gerencia, "PUT", &rota, json!({ "area": "podologia" })).await;
    assert!(!previa["volta"].to_string().contains('_'), "{previa}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn juntar_cadastros_leva_tudo_e_a_sigilosa_continua_do_autor(dono: PgPool) {
    let b = casa_inteira(dono).await;
    b.atende(&[
        "medica",
        "nutricao",
        "psicologia",
        "fisioterapia",
        "fono",
        "terapia_ocupacional",
        "estetica",
        "podologia",
    ])
    .await;
    for m in MODULOS {
        modulo(&b, b.casas[0].id, m, "ligado").await;
    }
    let (fica, sai) = (b.casas[0].paciente, outra_pessoa(&b).await);
    let de = |p: uuid::Uuid, o: &str| format!("/pacientes/{p}/{o}");
    let a = atendimento(&b, sai).await;
    let ficha = json!({ "ficha": "antropometria", "valores": { "peso": 70 }, "atendimento_id": a });
    certo(&b, "POST", &de(sai, "avaliacoes"), ficha).await;
    let hoje = dia(&b, 0).await;
    certo(&b, "POST", &de(sai, "vacinas"), json!({ "vacina": "Tétano", "aplicada_em": hoje })).await;
    let t = id(&certo(&b, "POST", &de(sai, "tratamentos"), json!({ "nome": "Ombro", "total": 5 })).await);
    let meta =
        certo(&b, "POST", &format!("/tratamentos/{t}/metas"), json!({ "nome": "Subir", "alvo": 9 })).await;
    let medida = json!({ "valor": 4, "atendimento_id": a });
    certo(&b, "POST", &format!("/tratamentos/metas/{}/passos", id(&meta)), medida).await;
    let casa = json!({ "nome": "Em casa", "itens": [{ "tipo": "fazer", "nome": "Pêndulo" }] });
    certo(&b, "POST", &de(sai, "para-casa"), casa).await;
    let mapa = json!({ "desenho": "corpo", "atendimento_id": a,
        "pontos": [{ "id": "a", "x": 0.5, "y": 0.2, "produto": "Toxina", "quantidade": 4, "unidade": "U" }] });
    certo(&b, "POST", &de(sai, "aplicacoes"), mapa).await;
    let boca = json!({ "lugar": "epiglote", "tipo": "movimento", "atendimento_id": a });
    certo(&b, "POST", &de(sai, "mapas/garganta"), boca).await;
    certo(&b, "POST", &de(sai, "degluticoes"), json!({ "nivel": 3, "libera": "sim", "atendimento_id": a }))
        .await;
    let nota = id(&certo(&b, "POST", &de(sai, "sigilosas"), json!({ "texto": "Só eu leio" })).await);
    for (p, x) in [(fica, "Um"), (sai, "Outro")] {
        let mapa = json!({ "versao": 0, "lacos": [], "pessoas": [{ "id": "a", "nome": x, "geracao": 0, "x": 0, "y": 1 }] });
        certo(&b, "PUT", &de(p, "relacoes"), mapa).await;
    }
    // Já encerrado: juntar é a única coisa que ainda troca de quem é.
    encerra(&b, a).await;

    let sim = json!({ "versao_sai": 1, "versao_fica": 1, "motivo": "a mesma pessoa duas vezes", "pin": PIN });
    let (st, j) = b.pede(0, Gerencia, "POST", &format!("/pacientes/{sai}/juntar/{fica}"), Some(sim)).await;
    assert_eq!(st, S::CREATED, "{j}");
    for o in ["avaliacoes", "vacinas", "tratamentos", "aplicacoes", "sigilosas", "para-casa"] {
        let l = certo(&b, "GET", &de(fica, o), json!({})).await;
        assert_eq!(l["itens"].as_array().unwrap().len(), 1, "{o}: {l}");
    }
    let metas = certo(&b, "GET", &format!("/tratamentos/{t}/metas"), json!({})).await;
    assert_eq!(
        metas["itens"][0]["passos"][0]["atendimento_id"],
        json!(a),
        "a medida continua no atendimento"
    );
    let aberta: Value = certo(&b, "GET", &format!("/sigilosas/{nota}"), json!({})).await;
    assert_eq!(aberta["texto"], "Só eu leio");
    // Ficam os dois mapas, cada um abre pelo id, e sem id vem o mexido por último.
    let m = certo(&b, "GET", &de(fica, "relacoes"), json!({})).await;
    assert_eq!((m["mapas"].as_array().unwrap().len(), &m["pessoas"][0]["nome"]), (2, &json!("Outro")), "{m}");
    let outro = format!("{}?mapa={}", de(fica, "relacoes"), id(&m["mapas"][1]));
    assert_eq!(certo(&b, "GET", &outro, json!({})).await["pessoas"][0]["nome"], "Um");
}
