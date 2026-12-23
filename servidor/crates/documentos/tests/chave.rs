//! O que abre o link: gente, a data de nascimento; animal, os 4 últimos números do telefone do tutor.
#![allow(clippy::unwrap_used)]
mod comum;

use axum::http::StatusCode;
use comum::*;
use nucleo::{novo_id, sessao::resume};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const FIM: &str = "0001";

fn tel(n: &str) -> Value {
    json!({ "telefone_final": n })
}
/// O código do erro e a chave que ele pede.
fn pede(r: &(StatusCode, Value)) -> (u16, &str, &str) {
    (r.0.as_u16(), codigo(r).1, r.1["erro"]["chave"].as_str().unwrap_or(""))
}

async fn estima(b: &Prova) {
    sqlx::raw_sql("update animais set nascimento_estimado = true").execute(&b.dono).await.unwrap();
}

/// Uma pessoa na casa 0, com o horário dela.
async fn pessoa(b: &Prova) -> Uuid {
    let (p, c) = (novo_id(), b.compromisso(0, "confirmado", "0").await);
    sqlx::query("insert into pacientes (clinica_id, id, nome, nascimento, telefone) values ($1, $2, 'Raul Pimenta', '1985-05-02', '(11) 90000-0777')")
        .bind(b.casas[0].id).bind(p).execute(&b.dono).await.unwrap();
    sqlx::query("update compromissos set paciente_id = $1 where id = $2")
        .bind(p)
        .bind(c)
        .execute(&b.dono)
        .await
        .unwrap();
    c
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn animal_de_idade_estimada_abre_com_o_telefone_do_tutor(dono: PgPool) {
    let b = banca(dono).await;
    vira_animal(&b).await;
    estima(&b).await;
    let c = b.compromisso(0, "confirmado", "0").await;
    let nasceu: String = sqlx::query_scalar("select nascimento::text from pacientes where id = $1")
        .bind(b.casas[0].paciente)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    for assunto in ["chegada", "preconsulta"] {
        let mut cel = b.link(Recepcao, assunto, c).await;
        let r = b.abre_com(&mut cel, json!({})).await;
        assert_eq!(pede(&r), (422, "link_fechado", "telefone"));
        for x in ["Pipoca", "Otto", "0001", "90000"] {
            assert!(!r.1.to_string().contains(x), "{x}: {}", r.1);
        }
        assert_eq!(b.conta("select max(erros)::bigint from links").await, 0, "perguntar não é errar");
        // A data certa do animal não abre, e conta.
        assert_eq!(pede(&b.abre(&mut cel, &nasceu).await), (422, "link_fechado", "telefone"));
        assert_eq!(b.conta("select erros::bigint from links where encerrado_em is null").await, 1);
        for torto in ["001", "00010", "abcd"] {
            assert_eq!(codigo(&b.abre_com(&mut cel, tel(torto)).await), (422, "telefone_invalido"));
        }
        let as_duas = json!({ "nascimento": nasceu, "telefone_final": FIM });
        assert_eq!(codigo(&b.abre_com(&mut cel, as_duas).await), (422, "pedido_invalido"));
        assert_eq!(b.conta("select erros::bigint from links where encerrado_em is null").await, 1);
        // O telefone da casa vizinha não é este, e o link dela não existe lá.
        let mut fora = Celular { slug: "aroeira", ..cel.clone() };
        assert_eq!(pede(&b.abre_com(&mut fora, tel(FIM)).await), (422, "link_fechado", "nascimento"));
        let (st, v) = b.abre_com(&mut cel, tel(FIM)).await;
        assert_eq!((st, &v["paciente"]), (StatusCode::OK, &json!("Pipoca")), "{v}");
        assert_eq!(b.abre_com(&mut cel, json!({})).await.0, StatusCode::OK, "o aparelho reabre sem a chave");
        sqlx::query("update links set encerrado_em = now(), erros = 0").execute(&b.dono).await.unwrap();
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_chave_e_a_mesma_em_todo_assunto(dono: PgPool) {
    let b = banca(dono).await;
    vira_animal(&b).await;
    let c = &b.casas[0];
    for (n, assunto) in [
        "documento",
        "receita",
        "orcamento",
        "preconsulta",
        "chegada",
        "agendar",
        "opiniao",
        "plano_alimentar",
        "para_casa",
    ]
    .into_iter()
    .enumerate()
    {
        let segredo = format!("{n:02}").repeat(32);
        sqlx::query(
            "insert into links (clinica_id, token_hash, paciente_id, assunto, assunto_id, expira_em, criado_por) \
             values ($1, $2, $3, $4, $5, now() + interval '1 hour', $5)",
        )
        .bind(c.id)
        .bind(resume(&segredo).as_slice())
        .bind(c.paciente)
        .bind(assunto)
        .bind(novo_id())
        .execute(&b.dono)
        .await
        .unwrap();
        let mut cel = Celular::novo(&segredo);
        assert_eq!(pede(&b.abre(&mut cel, NASCIMENTO).await), (422, "link_fechado", "telefone"), "{assunto}");
        b.abre_com(&mut cel, tel(FIM)).await;
        // Não há o que mostrar atrás destes links: o que se prova é que a porta contou um erro e abriu uma vez.
        let (erros, abertas): (i16, i64) = sqlx::query_as(
            "select max(erros), count(*) filter (where erros = 1) from links where assunto = $1",
        )
        .bind(assunto)
        .fetch_one(&b.dono)
        .await
        .unwrap();
        assert_eq!((erros, abertas), (1, 1), "{assunto}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cinco_erros_fecham_e_a_resposta_diz(dono: PgPool) {
    let b = banca(dono).await;
    vira_animal(&b).await;
    let c = b.compromisso(0, "confirmado", "0").await;
    let mut cel = b.link(Recepcao, "chegada", c).await;
    for n in ["1111", "2222", "3333"] {
        assert_eq!(pede(&b.abre_com(&mut cel, tel(n)).await), (422, "link_fechado", "telefone"));
    }
    // A chave do outro tipo também gasta, e os últimos vêm juntos.
    let (mut x, mut y, mut z) = (cel.clone(), cel.clone(), cel.clone());
    let r = tokio::join!(
        b.abre(&mut x, NASCIMENTO),
        b.abre_com(&mut y, tel("4444")),
        b.abre_com(&mut z, tel("5555"))
    );
    let mut st = [r.0.0, r.1.0, r.2.0].map(|s| s.as_u16());
    st.sort_unstable();
    assert_eq!(st, [422, 429, 429], "a quarta ainda não fecha, a quinta e a sexta dizem que fechou");
    assert_eq!(b.conta("select erros::bigint from links where encerrado_em is not null").await, 5);
    for corpo in [tel(FIM), json!({})] {
        let r = b.abre_com(&mut cel, corpo).await;
        assert_eq!(pede(&r), (429, "muitas_tentativas", "telefone"));
        assert!(r.1["erro"]["mensagem"].as_str().unwrap().contains("Peça outro à clínica"), "{}", r.1);
    }
    // A clínica manda outro, e ele abre.
    let mut outro = b.link(Recepcao, "chegada", c).await;
    assert_eq!(b.abre_com(&mut outro, tel(FIM)).await.0, StatusCode::OK);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_telefone_do_tutor_o_link_nao_sai(dono: PgPool) {
    let b = banca(dono).await;
    vira_animal(&b).await;
    let c = b.compromisso(0, "confirmado", "0").await;
    let e = json!({ "assunto": "chegada", "assunto_id": c });
    for t in [None, Some("123")] {
        sqlx::query("update tutores set telefone = $1").bind(t).execute(&b.dono).await.unwrap();
        let r = b.pede(0, Recepcao, "POST", "/links", Some(e.clone())).await;
        assert_eq!(codigo(&r), (422, "falta_telefone"), "{}", r.1);
    }
    // Sem nascimento, com telefone: sai.
    sqlx::raw_sql(
        "update tutores set telefone = '+55 11 90000-4321'; update pacientes set nascimento = null",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    let mut cel = b.link(Recepcao, "chegada", c).await;
    assert_eq!(b.abre_com(&mut cel, tel("4321")).await.0, StatusCode::OK);

    // Mudou o telefone: quem já abriu continua, e aparelho novo usa o de agora.
    sqlx::raw_sql("update tutores set telefone = '(11) 90000-9999'").execute(&b.dono).await.unwrap();
    assert_eq!(b.abre_com(&mut cel, json!({})).await.0, StatusCode::OK);
    let mut novo = Celular { cookie: None, ..cel };
    assert_eq!(pede(&b.abre_com(&mut novo, tel("4321")).await), (422, "link_fechado", "telefone"));
    assert_eq!(b.abre_com(&mut novo, tel("9999")).await.0, StatusCode::OK);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn na_clinica_mista_cada_um_tem_a_sua_chave(dono: PgPool) {
    let b = banca(dono).await;
    areas_da(&b, 0, &["medica", "veterinaria"]).await;
    vira_animal(&b).await;
    let bicho = b.compromisso(0, "confirmado", "0").await;
    let gente = pessoa(&b).await;
    let mut dele = b.link(Recepcao, "chegada", bicho).await;
    let mut dela = b.link(Recepcao, "chegada", gente).await;
    assert_eq!(pede(&b.abre_com(&mut dele, json!({})).await).2, "telefone");
    assert_eq!(pede(&b.abre_com(&mut dela, json!({})).await).2, "nascimento");
    // O telefone dela não é chave dela.
    assert_eq!(pede(&b.abre_com(&mut dela, tel("0777")).await), (422, "link_fechado", "nascimento"));
    assert_eq!(b.abre(&mut dela, "1985-05-02").await.1["paciente"], "Raul");
    assert_eq!(b.abre_com(&mut dele, tel(FIM)).await.1["paciente"], "Pipoca");

    // O link que não existe pede a chave da clínica.
    let mut nada = Celular::novo(&"ab".repeat(32));
    assert_eq!(pede(&b.abre_com(&mut nada, json!({})).await), (422, "link_fechado", "nascimento"));
    areas_da(&b, 0, &["veterinaria"]).await;
    for s in ["ab".repeat(32), "curto".into()] {
        let r = b.abre_com(&mut Celular::novo(&s), tel(FIM)).await;
        assert_eq!(pede(&r), (422, "link_fechado", "telefone"));
    }
}
