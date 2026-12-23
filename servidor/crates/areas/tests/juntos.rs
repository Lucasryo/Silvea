//! O que cruza com outra área: voltar a escolha com os módulos junto, e juntar dois cadastros da mesma pessoa.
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
async fn voltar_a_escolha_desliga_o_que_ela_ligou(dono: PgPool) {
    let b = casa_inteira(dono).await;
    let rota = format!("/pacientes/{}/tratamentos", b.casas[0].paciente);
    recusa(&b, "GET", &rota, json!({}), (403, "modulo_desligado")).await;
    let corpo = json!({ "areas": ["fisioterapia"], "versao": 0 });
    let (_, previa) = b.vai_e_volta(Gerencia, "PUT", "/areas", corpo).await;
    assert!(previa["volta"].as_array().unwrap().len() >= 2, "a escolha e o módulo: {previa}");
    // A volta vale na hora, sem esperar a memória do servidor.
    recusa(&b, "GET", &rota, json!({}), (403, "modulo_desligado")).await;

    let rota = format!("/profissionais/{}/area", b.casas[0].profissional);
    let (_, previa) = b.vai_e_volta(Gerencia, "PUT", &rota, json!({ "area": "podologia" })).await;
    assert!(!previa["volta"].to_string().contains('_'), "{previa}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn juntar_cadastros_leva_tudo_e_a_sigilosa_continua_do_autor(dono: PgPool) {
    let b = casa_inteira(dono).await;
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
    certo(&b, "POST", &de(sai, "tratamentos"), json!({ "nome": "Ombro", "total": 5 })).await;
    let mapa = json!({ "desenho": "corpo", "atendimento_id": a,
        "pontos": [{ "id": "a", "x": 0.5, "y": 0.2, "produto": "Toxina", "quantidade": 4, "unidade": "U" }] });
    certo(&b, "POST", &de(sai, "aplicacoes"), mapa).await;
    let nota = id(&certo(&b, "POST", &de(sai, "sigilosas"), json!({ "texto": "Só eu leio" })).await);
    // Já encerrado: juntar é a única coisa que ainda troca de quem é.
    encerra(&b, a).await;

    let sim = json!({ "versao_sai": 1, "versao_fica": 1, "motivo": "a mesma pessoa duas vezes", "pin": PIN });
    let (st, j) = b.pede(0, Gerencia, "POST", &format!("/pacientes/{sai}/juntar/{fica}"), Some(sim)).await;
    assert_eq!(st, S::CREATED, "{j}");
    for o in ["avaliacoes", "vacinas", "tratamentos", "aplicacoes", "sigilosas"] {
        let l = certo(&b, "GET", &de(fica, o), json!({})).await;
        assert_eq!(l["itens"].as_array().unwrap().len(), 1, "{o}: {l}");
    }
    let aberta: Value = certo(&b, "GET", &format!("/sigilosas/{nota}"), json!({})).await;
    assert_eq!(aberta["texto"], "Só eu leio");
}
