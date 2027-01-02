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

/// O motivo da recusa é o que de fato há no atendimento: um rascunho não é receita que já saiu.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn recusa_diz_se_ha_rascunho_ou_papel_que_saiu(dono: PgPool) {
    let b = banca(dono).await;
    let c = compromisso(&b, 0, b.casas[0].profissional, "chegou").await;
    let a = certo(&b, "POST", "/atendimentos", json!({ "compromisso_id": c })).await;
    let abriu = b.passo(0).await;
    let remedio = json!({ "medicamento_id": med(2), "nome": "Paracetamol 500 mg", "dose": 1, "unidade": "comprimido",
        "vezes": 3, "dias": 5, "quantidade": 15 });
    let corpo = json!({ "paciente_id": b.casas[0].paciente, "atendimento_id": a["id"], "itens": [remedio] });
    let r = certo(&b, "POST", "/receitas", corpo).await;
    let v = previa(&b, abriu).await;
    assert_eq!(acao(&v), (true, ""), "o rascunho vai junto: {v}");
    assert!(v["junto"][0]["frase"].as_str().unwrap().starts_with("Receita começada"), "{v}");
    assert!(!v.to_string().contains("Já saiu"), "{v}");

    let assina = format!("/receitas/{}/assinar", r["id"].as_str().unwrap());
    certo(&b, "POST", &assina, json!({ "versao": r["versao"], "pin": PIN })).await;
    let v = previa(&b, abriu).await;
    assert_eq!(acao(&v), (false, "cancelar_receita"), "{v}");
    assert!(v["por_que_nao"].as_str().unwrap().contains("Receita assinada"), "{v}");

    // Rascunho sem passo próprio: segura o atendimento, e o motivo diz que é rascunho.
    let a = certo(&b, "POST", "/atendimentos", json!({ "paciente_id": outra_pessoa(&b).await })).await;
    let abriu = b.passo(0).await;
    sqlx::query(
        "insert into receitas (clinica_id, id, paciente_id, profissional_id, atendimento_id) \
         select clinica_id, $2, paciente_id, profissional_id, id from atendimentos where id = $1",
    )
    .bind(a["id"].as_str().unwrap().parse::<Uuid>().unwrap())
    .bind(novo_id())
    .execute(&b.dono)
    .await
    .unwrap();
    let v = previa(&b, abriu).await;
    assert_eq!(acao(&v), (false, "abrir_atendimento"), "{v}");
    let porque = v["por_que_nao"].as_str().unwrap();
    assert!(porque.contains("em rascunho") && !porque.contains("Já saiu"), "{porque}");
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

async fn liga(b: &apoio::Banca, modulo: &str) {
    sqlx::query(
        "insert into modulos_clinica (clinica_id, modulo, estado) select id, $1, 'ligado' from clinicas",
    )
    .bind(modulo)
    .execute(&b.dono)
    .await
    .unwrap();
}
async fn boca(b: &apoio::Banca, de: Uuid) -> (Value, Value) {
    let v = certo(b, "GET", &format!("/pacientes/{de}/arcada"), json!({})).await;
    (v["dentes"].clone(), v["plano"].clone())
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_boca_vai_com_o_atendimento_para_a_pessoa_certa(dono: PgPool) {
    let b = banca(dono).await;
    liga(&b, "arcada_3d").await;
    b.atende(&["medica", "odonto"]).await;
    let (nair, raul) = (b.casas[0].paciente, outra_pessoa(&b).await);
    let rota = |p: Uuid| format!("/pacientes/{p}/arcada");
    let grava = async |p: Uuid, versao: i32, dentes: Value, plano: Value| {
        certo(&b, "PUT", &rota(p), json!({ "versao": versao, "dentes": dentes, "plano": plano })).await
    };
    // Antes da consulta, cada um já tinha a sua boca.
    let (dela, dele) =
        (json!({ "36": { "f": { "O": "carie" } } }), json!({ "36": { "f": { "M": "rest" } } }));
    grava(nair, 0, dela.clone(), json!([])).await;
    grava(raul, 0, dele.clone(), json!([])).await;

    let abre = async |p: Uuid| certo(&b, "POST", "/atendimentos", json!({ "paciente_id": p })).await;
    let a = abre(nair).await;
    let id = a["id"].as_str().unwrap().to_owned();
    let plano = json!([{ "id": 1, "n": 46, "k": "canal" }]);
    let com = json!({ "36": { "f": { "O": "carie", "D": "carie" } }, "46": { "polpa": 1 } });
    grava(nair, 1, com.clone(), plano.clone()).await;
    let pedido = json!({ "versao": 2 });
    let orc =
        certo(&b, "POST", &format!("{}/orcamento", rota(nair)), pedido).await["orcamento"]["id"].clone();
    certo(&b, "POST", &format!("/pacientes/{nair}/alergias"), json!({ "substancia": "Dipirona" })).await;

    let mover = format!("/atendimentos/{id}/mover");
    let v = certo(&b, "GET", &format!("{mover}?paciente_id={raul}"), json!({})).await;
    let diz = v["volta"].to_string();
    for frase in [
        "A arcada de Nair Coelho fica sem o que foi marcado neste atendimento.",
        "Os dentes 36 e 46 vão para a arcada de Raul Pimenta.",
        "O orçamento em rascunho de Nair Coelho é cancelado",
        "A alergia a Dipirona sai da ficha de Nair Coelho e entra na de Raul Pimenta.",
    ] {
        assert!(diz.contains(frase), "{frase}: {diz}");
    }
    assert_eq!(boca(&b, nair).await, (com.clone(), plano.clone()), "a prévia não muda nada");

    let corpo = json!({ "versao": v["versao"], "paciente_id": raul, "motivo": "Ficha errada" });
    b.vai_e_volta(Profissional, "POST", &mover, corpo).await;
    assert_eq!(boca(&b, nair).await, (com, plano.clone()), "desfeito, a boca volta para quem estava");
    assert_eq!(boca(&b, raul).await.0, dele);
    let v = certo(&b, "GET", &format!("{mover}?paciente_id={raul}"), json!({})).await;
    certo(
        &b,
        "POST",
        &mover,
        json!({ "versao": v["versao"], "paciente_id": raul, "motivo": "Ficha errada" }),
    )
    .await;

    let juntas = json!({ "36": { "f": { "D": "carie", "M": "rest" } }, "46": { "polpa": 1 } });
    assert_eq!(boca(&b, nair).await, (dela.clone(), json!([])), "volta ao que era");
    assert_eq!(boca(&b, raul).await, (juntas, plano), "a dele ganha só o que foi visto");
    let situacao: String = sqlx::query_scalar("select situacao from orcamentos where id = $1::uuid")
        .bind(orc.as_str().unwrap())
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(situacao, "cancelado");
    let alergias =
        async |p: Uuid| certo(&b, "GET", &format!("/pacientes/{p}/alergias"), json!({})).await.to_string();
    assert!(!alergias(nair).await.contains("Dipirona") && alergias(raul).await.contains("Dipirona"));
    // As versões de antes continuam guardadas, dos dois lados.
    let v = certo(&b, "GET", &format!("{}/versoes/2", rota(nair)), json!({})).await;
    assert_eq!(v["dentes"]["46"], json!({ "polpa": 1 }));

    // Era engano de novo: do Raul volta para a Nair, e a boca dele fica como estava antes de tudo.
    let v = certo(&b, "GET", &format!("{mover}?paciente_id={nair}"), json!({})).await;
    certo(&b, "POST", &mover, json!({ "versao": v["versao"], "paciente_id": nair, "motivo": "Era ela" }))
        .await;
    assert_eq!(boca(&b, raul).await, (dele, json!([])));
    assert_eq!(boca(&b, nair).await.0["46"], json!({ "polpa": 1 }));

    // Encerrado, a marca de engano também devolve a boca, e a volta da marca põe de novo.
    let r = format!("/atendimentos/{id}");
    let versao = certo(&b, "GET", &r, json!({})).await["versao"].clone();
    let v = certo(&b, "PUT", &format!("{r}/rascunho"), json!({ "versao": versao, "texto": TEXTO })).await;
    certo(&b, "POST", &format!("{r}/encerrar"), json!({ "versao": v["versao"], "pin": PIN })).await;
    let marca = async || {
        let versao = certo(&b, "GET", &r, json!({})).await["versao"].clone();
        json!({ "versao": versao, "pin": PIN, "motivo": "Era outra pessoa" })
    };
    b.vai_e_volta(Profissional, "POST", &format!("{r}/engano"), marca().await).await;
    let v = certo(&b, "POST", &format!("{r}/engano"), marca().await).await;
    assert!(v["feito"].to_string().contains("A arcada de Nair Coelho fica sem"), "{v}");
    assert_eq!(boca(&b, nair).await, (dela, json!([])));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn boca_marcada_fora_do_atendimento_nao_anda(dono: PgPool) {
    let b = banca(dono).await;
    liga(&b, "arcada_3d").await;
    b.atende(&["medica", "odonto"]).await;
    let (nair, raul) = (b.casas[0].paciente, outra_pessoa(&b).await);
    let r = format!("/pacientes/{nair}/arcada");
    let boca_dela = json!({ "11": { "trinca": 1 } });
    certo(&b, "PUT", &r, json!({ "versao": 0, "dentes": boca_dela, "plano": [] })).await;
    let a = certo(&b, "POST", "/atendimentos", json!({ "paciente_id": nair })).await;
    let mover = format!("/atendimentos/{}/mover", a["id"].as_str().unwrap());
    let v = certo(&b, "GET", &format!("{mover}?paciente_id={raul}"), json!({})).await;
    assert!(!v["volta"].to_string().contains("arcada"), "{v}");
    certo(&b, "POST", &mover, json!({ "versao": 1, "paciente_id": raul, "motivo": "Ficha errada" })).await;
    assert_eq!(boca(&b, nair).await.0, boca_dela);
    assert_eq!(boca(&b, raul).await.0, json!({}));
}

/// Alergia é do prontuário, e a gerência não alcança: a colega lê que só quem fez desfaz, e não é mandada pedir a quem
/// também seria recusada. Abrir o atendimento a gerência volta, e aí o caminho continua.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_prontuario_de_outro_nao_se_pede_a_gerencia(dono: PgPool) {
    let b = banca(dono).await;
    let c = compromisso(&b, 0, b.casas[0].profissional, "chegou").await;
    certo(&b, "POST", "/atendimentos", json!({ "compromisso_id": c })).await;
    let abriu = b.passo(0).await;
    let alergias = format!("/pacientes/{}/alergias", b.casas[0].paciente);
    certo(&b, "POST", &alergias, json!({ "substancia": "Penicilina" })).await;
    let alergia = b.passo(0).await;
    let (_, token) = colega(&b).await;
    for (passo, caminho, diz) in [
        (alergia, "", "Só quem fez desfaz, e no mesmo dia."),
        (abriu, "pedir", "Quem fez desfaz no mesmo dia; depois, a gerência."),
    ] {
        let (st, v) =
            b.pede_com("lumiar", Some(&token), "GET", &format!("/passos/{passo}/desfazer"), None).await;
        assert_eq!(st, S::OK, "{v}");
        assert_eq!(acao(&v), (false, caminho), "{v}");
        assert!(v["por_que_nao"].as_str().unwrap().ends_with(diz), "{v}");
    }
}

/// "Não é dela" volta: a receita pergunta de novo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_resposta_sobre_a_alergia_do_texto_volta(dono: PgPool) {
    let b = banca(dono).await;
    let id = aberto(&b).await;
    let rota = format!("/atendimentos/{id}");
    certo(
        &b,
        "PUT",
        &format!("{rota}/rascunho"),
        json!({ "versao": 1, "texto": "Mãe alérgica. Alergia a dipirona." }),
    )
    .await;
    let falta = async || certo(&b, "GET", &format!("{rota}/relido"), json!({})).await["alergias"].clone();
    assert_eq!(falta().await, json!(["Dipirona"]));
    let corpo = json!({ "substancia": "dipirona" });
    let v = b.vai_e_volta(Profissional, "POST", &format!("{rota}/alergias-de-outro"), corpo.clone()).await.1;
    assert!(v.to_string().contains("volta a perguntar") && !v.to_string().contains("ipirona"), "{v}");
    assert_eq!(falta().await, json!(["Dipirona"]));
    assert_eq!(medica(&b, "POST", &format!("{rota}/alergias-de-outro"), corpo).await.0, 204);
    assert_eq!(falta().await, json!([]));
}

/// "Não é para a receita" volta: a receita pergunta de novo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_resposta_sobre_o_trecho_volta(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/atendimentos/{}", aberto(&b).await);
    let trecho = "Prescrevo dipirona 1 g se dor";
    certo(&b, "PUT", &format!("{rota}/rascunho"), json!({ "versao": 1, "texto": trecho })).await;
    let falta = async || {
        certo(&b, "GET", &format!("{rota}/trechos"), json!({})).await["faltam"].as_array().map(Vec::len)
    };
    assert_eq!(falta().await, Some(1));
    let corpo = json!({ "trechos": [trecho] });
    let v = b.vai_e_volta(Profissional, "POST", &format!("{rota}/trechos"), corpo).await.1;
    assert!(v.to_string().contains("volta a perguntar") && !v.to_string().contains("ipirona"), "{v}");
    assert_eq!(falta().await, Some(1));
}
