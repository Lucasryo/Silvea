use nucleo::Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;

use crate::comum::{Palco, e, palco};

const FORA: [nucleo::Cargo; 3] = [Recepcao, Enfermagem, Profissional];

async fn deve(p: &Palco, valor: i64, ha: i64) -> Value {
    let c = json!({ "tipo": "entrada", "descricao": "Sessão", "valor": valor, "paciente_id": p.b.casas[0].paciente,
        "vence_em": (p.hoje - Duration::days(ha)).to_string() });
    p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone()
}
async fn fila(p: &Palco) -> Value {
    p.certo(Financeiro, "GET", "/devedores", Value::Null).await
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_fila_guarda_o_que_foi_dito_e_o_prometido(dono: PgPool) {
    let p = palco(dono).await;
    p.barrados(&FORA, "GET", "/devedores", Value::Null).await;
    deve(&p, 10_000, 12).await;
    deve(&p, 5_000, 40).await;
    let v = fila(&p).await;
    let d = &v["itens"][0];
    assert_eq!((&v["soma"], &d["dias"], &d["passo"]), (&json!(15_000), &json!(40), &json!("falar")), "{v}");
    let r = format!("/devedores/{}/conversas", p.b.casas[0].paciente);
    p.barrados(&FORA, "POST", &r, json!({ "como": "falou" })).await;
    p.vizinho("POST", &r, json!({ "como": "falou" })).await;
    p.certo(Financeiro, "POST", &r, json!({ "como": "sem_resposta" })).await;
    let d = fila(&p).await["itens"][0].clone();
    assert_eq!(
        (&d["passo"], &d["hoje"], &d["ditos"][0]["como"]),
        (&json!("esperar"), &json!(true), &json!("sem_resposta"))
    );
    // Promessa sem dia, ou dia sem promessa, não entra.
    for ruim in [json!({ "como": "prometeu" }), json!({ "como": "falou", "promete": p.hoje.to_string() })] {
        assert_eq!(p.erro(Financeiro, "POST", &r, ruim).await, e(422, "dia_invalido"));
    }
    let dia = (p.hoje + Duration::days(5)).to_string();
    p.certo(Financeiro, "POST", &r, json!({ "como": "prometeu", "promete": dia, "texto": "Recebe dia 5" }))
        .await;
    let v = fila(&p).await;
    assert_eq!((&v["prometido"], &v["itens"][0]["passo"]), (&json!(15_000), &json!("prometeu")));
    let passo = p.b.passo(0).await;
    let x = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(x.0.is_success(), "{x:?}");
    assert_eq!(fila(&p).await["itens"][0]["passo"], "esperar");
    let (_, w) = p.b.pede(1, Gerencia, "GET", "/devedores", None).await;
    assert_eq!(w["itens"], json!([]));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn parcelar_troca_as_contas_sem_mudar_o_total(dono: PgPool) {
    let p = palco(dono).await;
    let (a, b) = (deve(&p, 10_000, 12).await, deve(&p, 5_001, 40).await);
    let r = format!("/devedores/{}/parcelar", p.b.casas[0].paciente);
    let contas = json!([{ "id": a["id"], "versao": 1 }, { "id": b["id"], "versao": 1 }]);
    let pede = json!({ "id": uuid::Uuid::now_v7(), "contas": contas, "parcelas": 3, "vence_em": (p.hoje + Duration::days(10)).to_string() });
    p.barrados(&FORA, "POST", &r, pede.clone()).await;
    p.vizinho("POST", &r, pede.clone()).await;
    let velha =
        json!({ "contas": [{ "id": a["id"], "versao": 9 }], "parcelas": 2, "vence_em": p.hoje.to_string() });
    assert_eq!(p.erro(Financeiro, "POST", &r, velha).await.0, 409);
    p.certo(Financeiro, "POST", &r, pede.clone()).await;
    let passo = p.b.passo(0).await;
    p.certo(Financeiro, "POST", &r, pede).await;
    assert_eq!(fila(&p).await["itens"], json!([]), "o combinado ainda não venceu");
    let abertas = "select coalesce(sum(valor), 0)::bigint * 100 + count(*) from lancamentos where situacao = 'previsto'";
    assert_eq!(p.conta(abertas).await, 15_001 * 100 + 3);
    let x = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(x.0.is_success(), "{x:?}");
    assert_eq!(p.conta(abertas).await, 15_001 * 100 + 2);
    assert_eq!(fila(&p).await["soma"], 15_001);
}
