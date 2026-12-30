#![allow(clippy::unwrap_used)]
mod comum;
use axum::http::StatusCode as S;
use comum::*;
use nucleo::novo_id;
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn rascunho_volta_e_emitido_diz_o_caminho(dono: PgPool) {
    let b = banca(dono).await;
    let corpo = |id| json!({ "id": id, "paciente_id": b.casas[0].paciente, "modelo_id": TERMO, "campos": { "procedimento": "Infiltração" } });
    b.vai_e_volta(Profissional, "POST", "/documentos", corpo(novo_id())).await;
    let id = novo_id();
    b.pede(0, Profissional, "POST", "/documentos", Some(corpo(id))).await;
    b.vai_e_volta(Profissional, "DELETE", &format!("/documentos/{id}"), Value::Null).await;
    let d = b.pede(0, Profissional, "GET", &format!("/documentos/{id}"), None).await.1;
    let (st, d) = b.emite(Profissional, &d, json!({})).await;
    assert_eq!(st, S::OK, "{d}");
    let v = b.pede(0, Profissional, "GET", &format!("/passos/{}/desfazer", b.passo(0).await), None).await.1;
    assert_eq!((&v["pode"], &v["no_lugar"]["acao"]), (&json!(false), &json!("cancelar_documento")), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn chegada_pelo_celular_a_recepcao_desfaz(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "confirmado", "0").await;
    let antes = b.foto(0).await;
    let (mut cel, _) = b.aberto(Recepcao, "chegada", c).await;
    let (st, v, h) = b.celular(&mut cel, "POST", "/p/chegada", json!({})).await;
    assert_eq!(st, S::OK, "{v}");
    assert!(!h.contains_key("x-passo") || cel.cookie.is_some());
    assert_eq!(b.conta("select count(*) from passos where usuario_id is null and acao = 'chegou'").await, 1);
    // No programa a agenda responde pela frase do horário; aqui basta o banco repor a linha.
    let quem = b.casas[0].pessoas[&Gerencia].id;
    let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
    let r: Value = sqlx::query_scalar("select desfaz_passos(array[$1], $2, 'Engano')")
        .bind(b.passo(0).await)
        .bind(quem)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(r["ok"], true, "{r}");
    apoio::igual(&antes, &b.foto(0).await, "chegada pelo celular");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn modelo_volta(dono: PgPool) {
    let b = banca(dono).await;
    let lista = b.pede(0, Gerencia, "GET", "/documentos/modelos", None).await.1;
    let mut m = lista["itens"].as_array().unwrap().iter().find(|m| m["id"] == ATESTADO).unwrap().clone();
    m["nome"] = json!("Atestado curto");
    b.vai_e_volta(Gerencia, "PUT", &format!("/documentos/modelos/{ATESTADO}"), m).await;
}

/// Emitir deixa o e-mail na fila, só onde a Silvea liberou, e a fila guarda o número da folha e mais nada.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn emitir_avisa_por_email_so_na_clinica_liberada(dono: PgPool) {
    let b = banca(dono).await;
    let na_fila = "select count(*) from correio_avisos where tipo = 'documento' and dados = '{}'";
    b.termo().await;
    assert_eq!(b.conta(na_fila).await, 0, "nasce desligado");
    b.recurso(b.casas[0].id, "email_paciente", "ligado").await;
    b.termo().await;
    assert_eq!(b.conta(na_fila).await, 1);
}
