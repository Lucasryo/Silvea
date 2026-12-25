//! O prontuário volta atrás sem perder nem vazar texto, e o que é assinado diz o caminho certo.
#![allow(clippy::unwrap_used)]
mod comum;
use apoio::PIN;
use axum::http::StatusCode as S;
use comum::*;
use nucleo::novo_id;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn certo(b: &apoio::Banca, metodo: &str, rota: &str, corpo: Value) -> Value {
    let (st, v) = medica(b, metodo, rota, corpo).await;
    assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
    v
}
async fn previa(b: &apoio::Banca, passo: Uuid) -> Value {
    certo(b, "GET", &format!("/passos/{passo}/desfazer"), json!({})).await
}
fn acao(v: &Value) -> (bool, &str) {
    (v["pode"].as_bool().unwrap(), v["no_lugar"]["acao"].as_str().unwrap_or(""))
}
async fn outra_pessoa(b: &apoio::Banca) -> Uuid {
    let id = novo_id();
    sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Raul Pimenta')")
        .bind(b.casas[0].id)
        .bind(id)
        .execute(&b.dono)
        .await
        .unwrap();
    id
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn aberto_sem_texto_some_e_com_texto_oferece_levar(dono: PgPool) {
    let b = banca(dono).await;
    let c = compromisso(&b, 0, b.casas[0].profissional, "chegou").await;
    sqlx::query("update compromissos set chegou_em = now() - interval '9 minutes'")
        .execute(&b.dono)
        .await
        .unwrap();
    b.vai_e_volta(Profissional, "POST", "/atendimentos", json!({ "id": novo_id(), "compromisso_id": c }))
        .await;

    let a = certo(&b, "POST", "/atendimentos", json!({ "compromisso_id": c })).await;
    let abriu = b.passo(0).await;
    let rota = format!("/atendimentos/{}", a["id"].as_str().unwrap());
    certo(
        &b,
        "PUT",
        &format!("{rota}/rascunho"),
        json!({ "versao": 1, "texto": TEXTO, "marcas": [{ "regiao": "lombar" }] }),
    )
    .await;
    let v = previa(&b, abriu).await;
    assert_eq!(acao(&v), (false, "mover_atendimento"), "{v}");
    assert!(!v.to_string().contains("lombar"), "a prévia não mostra o texto");

    let raul = outra_pessoa(&b).await;
    certo(
        &b,
        "POST",
        "/receitas",
        json!({ "paciente_id": b.casas[0].paciente, "atendimento_id": a["id"], "itens": [] }),
    )
    .await;
    let ve = certo(&b, "GET", &format!("{rota}/mover?paciente_id={raul}"), json!({})).await;
    assert_eq!(ve["pode"], true, "{ve}");
    let v = ve["volta"].to_string();
    for parte in [
        "saem de Nair Coelho e vão para Raul Pimenta",
        "volta a esperar na fila",
        "não tem horário",
        "alergias de Raul",
    ] {
        assert!(v.contains(parte), "falta {parte}: {v}");
    }
    let corpo = json!({ "versao": ve["versao"], "paciente_id": raul, "motivo": "Abri a ficha errada" });
    b.vai_e_volta(Profissional, "POST", &format!("{rota}/mover"), corpo.clone()).await;
    let mut corpo = corpo;
    corpo["versao"] = certo(&b, "GET", &rota, json!({})).await["versao"].clone();
    certo(&b, "POST", &format!("{rota}/mover"), corpo).await;
    let l = certo(&b, "GET", &rota, json!({})).await;
    assert_eq!(
        (&l["paciente"]["id"], &l["texto"], &l["compromisso_id"]),
        (&json!(raul), &json!(TEXTO), &json!(null))
    );
    let s: String = sqlx::query_scalar("select situacao from compromissos").fetch_one(&b.dono).await.unwrap();
    assert_eq!(s, "chegou", "quem não foi atendido volta para a fila");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn levar_entra_no_horario_da_pessoa_certa(dono: PgPool) {
    let b = banca(dono).await;
    let (nair, raul) =
        (compromisso(&b, 0, b.casas[0].profissional, "confirmado").await, outra_pessoa(&b).await);
    let dele = compromisso(&b, 0, b.casas[0].profissional, "chegou").await;
    sqlx::query("update compromissos set paciente_id = $2, chegou_em = now() where id = $1")
        .bind(dele)
        .bind(raul)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("insert into auditoria (clinica_id, id, acao, alvo, alvo_id) values ($1, $2, 'confirmou', 'compromisso', $3)")
        .bind(b.casas[0].id)
        .bind(novo_id())
        .bind(nair)
        .execute(&b.dono)
        .await
        .unwrap();
    let a = certo(&b, "POST", "/atendimentos", json!({ "compromisso_id": nair })).await;
    let rota = format!("/atendimentos/{}/mover", a["id"].as_str().unwrap());
    let m = json!({ "versao": 1, "paciente_id": raul, "motivo": "Ficha errada" });
    b.vai_e_volta(Profissional, "POST", &rota, m).await;
    let v = certo(&b, "GET", rota.trim_end_matches("/mover"), json!({})).await;
    let r = certo(
        &b,
        "POST",
        &rota,
        json!({ "versao": v["versao"], "paciente_id": raul, "motivo": "Ficha errada" }),
    )
    .await;
    assert_eq!(r["compromisso_id"], json!(dele));
    let s: Vec<(Uuid, String)> =
        sqlx::query_as("select id, situacao from compromissos").fetch_all(&b.dono).await.unwrap();
    // Quem tinha confirmado não precisa de outra ligação.
    assert!(s.contains(&(nair, "confirmado".into())) && s.contains(&(dele, "atendimento".into())), "{s:?}");

    // De outro profissional, de outra clínica, ou para ninguém.
    let (_, token) = colega(&b).await;
    let m = json!({ "versao": 9, "paciente_id": b.casas[0].paciente, "motivo": "Ficha errada" });
    assert_eq!(b.pede_com("lumiar", Some(&token), "POST", &rota, Some(m.clone())).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(1, Profissional, "POST", &rota, Some(m)).await.0, S::NOT_FOUND);
    let m = json!({ "versao": 9, "paciente_id": b.casas[1].paciente, "motivo": "Ficha errada" });
    assert_eq!(medica(&b, "POST", &rota, m).await.0, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn encerrado_no_paciente_errado_ganha_marca(dono: PgPool) {
    let b = banca(dono).await;
    let c = compromisso(&b, 0, b.casas[0].profissional, "chegou").await;
    let a = certo(&b, "POST", "/atendimentos", json!({ "compromisso_id": c })).await;
    let id = a["id"].as_str().unwrap();
    certo(&b, "PUT", &format!("/atendimentos/{id}/rascunho"), json!({ "versao": 1, "texto": TEXTO })).await;
    certo(&b, "POST", &format!("/atendimentos/{id}/encerrar"), json!({ "versao": 2, "pin": PIN })).await;
    let encerrou = b.passo(0).await;
    assert_eq!(acao(&previa(&b, encerrou).await), (false, "adendo"));

    let rota = format!("/atendimentos/{id}/engano");
    let corpo = json!({ "versao": 3, "pin": PIN, "motivo": "Era outra pessoa" });
    let mut errado = corpo.clone();
    errado["pin"] = json!("0000");
    assert_eq!(medica(&b, "POST", &rota, errado).await.0, S::UNPROCESSABLE_ENTITY);
    assert_eq!(b.pede(1, Profissional, "POST", &rota, Some(corpo.clone())).await.0, S::NOT_FOUND);
    let (_, token) = colega(&b).await;
    assert_eq!(b.pede_com("lumiar", Some(&token), "POST", &rota, Some(corpo.clone())).await.0, S::FORBIDDEN);
    b.vai_e_volta(Profissional, "POST", &rota, corpo).await;
    let de_novo = certo(&b, "GET", &format!("/atendimentos/{id}"), json!({})).await;
    let corpo = json!({ "versao": de_novo["versao"], "pin": PIN, "motivo": "Era outra pessoa" });
    certo(&b, "POST", &rota, corpo).await;

    let linha = format!("/pacientes/{}/linha", b.casas[0].paciente);
    assert_eq!(certo(&b, "GET", &linha, json!({})).await["itens"], json!([]), "sai da linha do paciente");
    let so = certo(&b, "GET", &format!("{linha}?enganos=true"), json!({})).await;
    assert_eq!(so["itens"][0]["id"], json!(id), "e continua onde se acha: {so}");
    let l = certo(&b, "GET", &format!("/atendimentos/{id}"), json!({})).await;
    assert_eq!(
        (&l["texto"], &l["enganado_motivo"], &l["resumo_hash"]),
        (&json!(TEXTO), &json!("Era outra pessoa"), &de_novo["resumo_hash"])
    );
    let e = pelo_sql(&b, "update atendimentos set texto = 'outro'").await;
    assert!(e.contains("não pode ser alterado"), "{e}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_frase_e_receita(dono: PgPool) {
    let b = banca(dono).await;
    let r = format!("/pacientes/{}/alergias", b.casas[0].paciente);
    let nova = json!({ "id": novo_id(), "substancia": "Dipirona" });
    let v = b.vai_e_volta(Profissional, "POST", &r, nova).await.1;
    assert!(!v.to_string().contains("Dipirona"), "{v}");
    let a = certo(&b, "POST", &r, json!({ "substancia": "Penicilina" })).await;
    let retira = format!("{r}/{}/retirar", a["id"].as_str().unwrap());
    b.vai_e_volta(Profissional, "POST", &retira, json!({ "motivo": "Era outra" })).await;

    b.vai_e_volta(Profissional, "PUT", "/frases/lombar", json!({ "texto": "Dor lombar ___" })).await;
    certo(&b, "PUT", "/frases/lombar", json!({ "texto": "Dor lombar ___" })).await;
    b.vai_e_volta(Profissional, "PUT", "/frases/lombar", json!({ "texto": "Outra" })).await;
    b.vai_e_volta(Profissional, "DELETE", "/frases/lombar", json!({})).await;

    let item = json!({ "medicamento_id": med(2), "dose": 1, "vezes": 3, "dias": 5, "quantidade": 15 });
    let corpo = json!({ "id": novo_id(), "paciente_id": b.casas[0].paciente, "itens": [item] });
    b.vai_e_volta(Profissional, "POST", "/receitas", corpo.clone()).await;
    let mut corpo = corpo;
    corpo["id"] = json!(novo_id());
    let x = certo(&b, "POST", "/receitas", corpo).await;
    let rota = format!("/receitas/{}", x["id"].as_str().unwrap());
    b.vai_e_volta(Profissional, "DELETE", &rota, json!({})).await;
    let x = certo(&b, "GET", &rota, json!({})).await;
    certo(&b, "POST", &format!("{rota}/assinar"), json!({ "versao": x["versao"], "pin": PIN })).await;
    assert_eq!(acao(&previa(&b, b.passo(0).await).await), (false, "cancelar_receita"));
    let x = certo(&b, "GET", &rota, json!({})).await;
    certo(
        &b,
        "POST",
        &format!("{rota}/cancelar"),
        json!({ "versao": x["versao"], "pin": PIN, "motivo": "Dose errada" }),
    )
    .await;
    assert_eq!(acao(&previa(&b, b.passo(0).await).await), (false, "refazer_receita"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn arcada_e_infusao(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select c.id, m, 'ligado' from clinicas c, unnest('{arcada_3d,infusao}'::text[]) m")
        .execute(&b.dono)
        .await
        .unwrap();
    b.atende(&["medica", "odonto"]).await;
    let r = format!("/pacientes/{}/arcada", b.casas[0].paciente);
    veste(&b, 0, &r).await;
    b.vai_e_volta(
        Profissional,
        "PUT",
        &r,
        json!({ "versao": 0, "dentes": { "46": { "f": { "O": "carie" } } }, "plano": [] }),
    )
    .await;
    let v = certo(&b, "GET", &r, json!({})).await["versao"].clone();
    let plano = json!([{ "id": "a", "n": 46, "k": "rest" }]);
    b.vai_e_volta(Profissional, "PUT", &r, json!({ "versao": v, "dentes": {}, "plano": plano })).await;

    let corpo = json!({ "id": novo_id(), "paciente_id": b.casas[0].paciente, "itens": [] });
    veste(&b, 0, "/infusoes").await;
    b.vai_e_volta(Profissional, "POST", "/infusoes", corpo.clone()).await;
    let mut corpo = corpo;
    corpo["id"] = json!(novo_id());
    let rota = format!("/infusoes/{}", corpo["id"].as_str().unwrap());
    certo(&b, "POST", "/infusoes", corpo).await;
    // Assinada pelo banco: aqui interessa a volta do que vem depois.
    sqlx::query("update infusoes set situacao = 'assinada', assinada_em = now(), assinada_por = $1, resumo_hash = '\\x00'")
        .bind(b.casas[0].pessoas[&Profissional].id)
        .execute(&b.dono)
        .await
        .unwrap();
    b.vai_e_volta(Enfermagem, "PUT", &format!("{rota}/poltrona"), json!({ "versao": 1, "poltrona": 3 }))
        .await;
    let v = certo(&b, "GET", &rota, json!({})).await["versao"].clone();
    let corpo = json!({ "versao": v, "pin": PIN, "motivo": "Pressão caiu" });
    b.vai_e_volta(Profissional, "POST", &format!("{rota}/suspender"), corpo).await;
}
