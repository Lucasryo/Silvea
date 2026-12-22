#![allow(clippy::unwrap_used)]
mod comum;
use axum::http::StatusCode;
use comum::*;
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nota_baixa_vira_tarefa_e_a_resposta_nao_muda(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "finalizado", "-1").await;
    let (mut p, v) = b.aberto(Recepcao, "opiniao", c).await;
    assert_eq!((&v["paciente"], &v["opiniao"]["nota"]), (&json!("Nair"), &Value::Null));
    let e = json!({ "nota": 4, "texto": " Esperei muito " });
    let (st, r, _) = b.celular(&mut p, "POST", "/p/opiniao", e.clone()).await;
    assert_eq!((st, &r), (StatusCode::OK, &json!({ "nota": 4, "texto": "Esperei muito" })));
    assert_eq!(b.celular(&mut p, "POST", "/p/opiniao", e).await.0, StatusCode::OK, "o mesmo envio de novo");
    let (st, r, _) = b.celular(&mut p, "POST", "/p/opiniao", json!({ "nota": 10 })).await;
    assert_eq!(codigo(&(st, r)), (409, "ja_respondeu"));
    assert_eq!(b.conta("select count(*) from opinioes where nota = 4").await, 1);
    let t: Vec<String> = sqlx::query_scalar(
        "select texto from tarefas where para_cargo = 'Gerencia' and paciente_id is not null",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(t, ["O paciente deu nota 4. Ligue hoje para ouvir e resolver."], "sem a frase dele");
    // No mesmo mês não pergunta outra vez.
    let outro = b.compromisso(0, "finalizado", "0").await;
    let l = json!({ "assunto": "opiniao", "assunto_id": outro });
    assert_eq!(codigo(&b.pede(0, Recepcao, "POST", "/links", Some(l)).await), (409, "sem_link"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_quem_foi_atendido_opina(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "marcado", "0").await;
    let l = json!({ "assunto": "opiniao", "assunto_id": c });
    assert_eq!(codigo(&b.pede(0, Recepcao, "POST", "/links", Some(l.clone())).await), (409, "sem_link"));
    assert_eq!(b.pede(1, Recepcao, "POST", "/links", Some(l)).await.0, StatusCode::NOT_FOUND);
    let (mut chegada, _) = b.aberto(Recepcao, "chegada", c).await;
    let (st, r, _) = b.celular(&mut chegada, "POST", "/p/opiniao", json!({ "nota": 9 })).await;
    assert_eq!(codigo(&(st, r)), (422, "link_fechado"));
    let c = b.compromisso(0, "finalizado", "0").await;
    let (mut p, _) = b.aberto(Recepcao, "opiniao", c).await;
    let (st, r, _) = b.celular(&mut p, "POST", "/p/opiniao", json!({ "nota": 11 })).await;
    assert_eq!(codigo(&(st, r)), (422, "nota_invalida"));
    let (st, _, _) = b.celular(&mut p, "POST", "/p/opiniao", json!({ "nota": 9 })).await;
    assert_eq!((st, b.conta("select count(*) from tarefas").await), (StatusCode::OK, 0));
}
