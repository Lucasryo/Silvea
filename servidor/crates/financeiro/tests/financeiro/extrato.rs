use nucleo::{
    Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::comum::{e, palco};

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_extrato_confirma_de_uma_vez_e_volta_num_passo(dono: PgPool) {
    let p = palco(dono).await;
    let hoje = p.hoje.to_string();
    let ontem = p.hoje.previous_day().unwrap().to_string();
    let nome: String = sqlx::query_scalar("select nome from pacientes where id = $1")
        .bind(p.paciente())
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    let feito = p.atende(json!({})).await;
    let conta = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "vence_em": hoje, "paciente_id": p.paciente(), "producao": [feito["id"]] });
    let l = p.certo(Financeiro, "POST", "/caixa", conta).await["itens"][0].clone();
    let linha =
        |id: &str, valor: i64, texto: &str| json!({ "id": id, "dia": ontem, "valor": valor, "texto": texto });
    let extrato = json!({ "itens": [linha("b1", 40_000, &format!("PIX RECEBIDO {nome}")), linha("b2", -1_250, "TARIFA")] });
    p.barrados(&[Recepcao, Enfermagem, Profissional], "POST", "/caixa/extrato", extrato.clone()).await;
    let r = p.certo(Financeiro, "POST", "/caixa/extrato", extrato.clone()).await;
    assert_eq!((&r["itens"][0]["jeito"], &r["itens"][0]["forma"]), (&json!("certo"), &json!("pix")), "{r}");
    assert_eq!((&r["itens"][0]["opcoes"][0]["id"], &r["itens"][1]["jeito"]), (&l["id"], &json!("sem")));
    // A outra clínica não enxerga a conta.
    let (_, v) = p.b.pede(1, Gerencia, "POST", "/caixa/extrato", Some(extrato.clone())).await;
    assert_eq!(v["itens"][0]["jeito"], "sem");

    let certa = json!({ "id": "b1", "dia": ontem, "valor": 40_000, "forma": "pix", "lancamento_id": l["id"], "versao": l["versao"] });
    let nova = json!({ "id": "b2", "dia": ontem, "valor": -1_250, "forma": "transferencia",
        "novo": { "id": novo_id(), "descricao": "Tarifa do banco", "categoria": "outros" } });
    let tudo = json!({ "itens": [certa, nova] });
    p.barrados(&[Recepcao, Enfermagem, Profissional], "POST", "/caixa/extrato/confirmar", tudo.clone()).await;
    p.vizinho("POST", "/caixa/extrato/confirmar", json!({ "itens": [certa] })).await;
    // Uma linha torta, e nada entra.
    let mut torta = certa.clone();
    torta["valor"] = json!(39_999);
    let r = p.erro(Financeiro, "POST", "/caixa/extrato/confirmar", json!({ "itens": [nova, torta] })).await;
    assert_eq!(r, e(409, "valor_diferente"));
    assert_eq!(p.conta("select count(*) from lancamentos where situacao = 'confirmado'").await, 0);

    let r = p.certo(Financeiro, "POST", "/caixa/extrato/confirmar", tudo.clone()).await;
    assert_eq!(r, json!({ "entrou": 40_000, "saiu": 1_250 }));
    let passo = p.b.passo(0).await;
    assert_eq!(
        p.conta("select count(*) from lancamentos where situacao = 'confirmado' and dia = (now() at time zone 'America/Sao_Paulo')::date - 1").await,
        2,
        "conta no dia do banco"
    );
    assert_eq!(p.conta("select count(*) from producao where situacao = 'recebido'").await, 1);
    // O mesmo arquivo de novo não oferece nada.
    let r = p.certo(Financeiro, "POST", "/caixa/extrato", extrato.clone()).await;
    assert!(r["itens"].as_array().unwrap().iter().all(|i| i["jeito"] == "ja"), "{r}");

    let r = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(r.0.is_success(), "{r:?}");
    assert_eq!(p.conta("select count(*) from extrato_linhas").await, 0);
    assert_eq!(p.conta("select count(*) from producao where situacao = 'aguarda'").await, 1);
    let r = p.certo(Financeiro, "POST", "/caixa/extrato", extrato).await;
    assert_eq!((&r["itens"][0]["jeito"], &r["itens"][1]["jeito"]), (&json!("certo"), &json!("sem")));
    assert_eq!(
        p.erro(Financeiro, "POST", "/caixa/extrato", json!({ "itens": [] })).await,
        e(422, "extrato_invalido")
    );
    assert_eq!(p.certo(Financeiro, "GET", "/pix", Value::Null).await, Value::Null);
}
