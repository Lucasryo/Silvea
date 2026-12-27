#![allow(clippy::unwrap_used)]
//! O que só acontece no dia do horário, o pedido repetido e o encaixe que deixa de ser.
mod comum;

use axum::http::StatusCode;
use comum::{codigo, com, daqui, palco};
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn chegar_faltar_e_atender_sao_do_dia(dono: PgPool) {
    use Cargo::Recepcao;
    let p = palco(dono).await;
    p.meio_dia().await;
    let amanha = p.marcado(&daqui(24 * 60)).await;
    for para in ["chegou", "atendimento", "faltou"] {
        let corpo = json!({ "versao": 1, "para": para, "antes_da_hora": true });
        let r = p.anda(&amanha, Recepcao, corpo).await;
        assert_eq!((r.0, codigo(&r)), (StatusCode::CONFLICT, "ainda_nao"), "{para}");
    }
    let (st, c) = p.anda(&amanha, Recepcao, json!({ "versao": 1, "para": "confirmado" })).await;
    assert_eq!(st, StatusCode::OK, "confirmar é antes mesmo: {c}");
    // Quem ficou como atendido num dia que não veio ainda se corrige.
    sqlx::query("update compromissos set situacao = 'finalizado' where id = $1::uuid")
        .bind(c["id"].as_str().unwrap())
        .execute(&p.b.dono)
        .await
        .unwrap();
    let mut c = c;
    for para in ["atendimento", "chegou", "marcado"] {
        let (st, r) = p.anda(&c, Recepcao, json!({ "versao": c["versao"], "para": para })).await;
        assert_eq!(st, StatusCode::OK, "{para}: {r}");
        c = r;
    }

    // Hoje, mais tarde: pode chegar cedo, e a falta antes da hora pergunta.
    let hoje = p.marcado(&daqui(120)).await;
    let falta = json!({ "versao": 1, "para": "faltou" });
    assert_eq!(codigo(&p.anda(&hoje, Recepcao, falta.clone()).await), "falta_cedo");
    let (st, r) = p.anda(&hoje, Recepcao, com(falta.clone(), json!({ "antes_da_hora": true }))).await;
    assert_eq!((st, &r["situacao"]), (StatusCode::OK, &json!("faltou")), "{r}");
    let (st, r) = p.anda(&hoje, Recepcao, json!({ "versao": 2, "para": "chegou" })).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let passou = p.marcado(&daqui(-60)).await;
    assert_eq!(p.anda(&passou, Recepcao, falta).await.0, StatusCode::OK, "a hora passou, não pergunta");
}

/// Desfazer não é um caminho para marcar chegada em dia que não veio.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desfazer_nao_poe_chegada_no_futuro(dono: PgPool) {
    use Cargo::Recepcao;
    let p = palco(dono).await;
    p.meio_dia().await;
    let c = p.marcado(&daqui(-30)).await;
    p.anda(&c, Recepcao, json!({ "versao": 1, "para": "chegou" })).await;
    let (st, r) = p.anda(&c, Recepcao, json!({ "versao": 2, "para": "marcado" })).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let voltou = p.b.passo(0).await;
    // Outra pessoa mudou o horário para daqui a dois dias.
    let (st, r) = p.move_(&c, json!({ "versao": 3, "inicio": daqui(48 * 60) })).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, v) = p.b.pede(0, Recepcao, "GET", &format!("/passos/{voltou}/desfazer"), None).await;
    assert_eq!((st, &v["pode"]), (StatusCode::OK, &json!(false)), "{v}");
    assert!(v.to_string().contains("ainda não veio"), "{v}");
}

/// Dois toques no mesmo botão mandam o mesmo id: é um horário só, encaixe ou não.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_mesmo_pedido_duas_vezes_e_um_horario(dono: PgPool) {
    let p = palco(dono).await;
    for encaixe in [false, true] {
        let corpo = com(
            p.pedido(&daqui(60 * 24 * 3 + i64::from(encaixe))),
            json!({ "id": novo_id(), "encaixe": encaixe }),
        );
        let (a, b, c) = tokio::join!(p.marca(corpo.clone()), p.marca(corpo.clone()), p.marca(corpo.clone()));
        for r in [&a, &b, &c] {
            assert_eq!((r.0, &r.1["id"]), (StatusCode::CREATED, &corpo["id"]), "{r:?}");
        }
        let n: i64 = sqlx::query_scalar("select count(*) from compromissos where encaixe = $1")
            .bind(encaixe)
            .fetch_one(&p.b.dono)
            .await
            .unwrap();
        assert_eq!(n, 1, "encaixe: {encaixe}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn encaixe_que_vai_para_hora_livre_deixa_de_ser(dono: PgPool) {
    let p = palco(dono).await;
    p.marcado(&daqui(24 * 60)).await;
    let c = p.marca(com(p.pedido(&daqui(24 * 60 + 10)), json!({ "encaixe": true }))).await.1;
    // Ainda em cima do outro, continua encaixe. A nota não mexe nisso.
    let (_, c) = p.move_(&c, json!({ "versao": 1, "inicio": daqui(24 * 60 + 15) })).await;
    assert_eq!(c["encaixe"], true, "{c}");
    let (_, c) = p.move_(&c, json!({ "versao": 2, "nota": "Trouxe o exame" })).await;
    assert_eq!(c["encaixe"], true, "{c}");
    let (_, c) = p.move_(&c, json!({ "versao": 3, "inicio": daqui(26 * 60) })).await;
    assert_eq!(c["encaixe"], false, "{c}");
    let (st, c) = p.move_(&c, json!({ "versao": 4, "inicio": daqui(24 * 60 + 10) })).await;
    assert_eq!(st, StatusCode::CONFLICT, "e volta a respeitar quem está lá: {c}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_agenda_diz_quando_a_clinica_abre(dono: PgPool) {
    let p = palco(dono).await;
    let le = async || {
        let d = &daqui(0)[..10];
        p.b.pede(0, Cargo::Recepcao, "GET", &format!("/agenda?de={d}&ate={d}"), None).await.1["aberto"]
            .clone()
    };
    assert_eq!(le().await, Value::Null, "quem não disse o horário não limita ninguém");
    sqlx::query("insert into horarios_clinica (clinica_id, dia, de_min, ate_min) values ($1, 1, 480, 1080)")
        .bind(p.b.casas[0].id)
        .execute(&p.b.dono)
        .await
        .unwrap();
    p.marcado(&daqui(60)).await;
    assert_eq!(le().await, json!([{ "dia": 1, "de_min": 480, "ate_min": 1080 }]));
}
