//! O dia em que o dinheiro entrou, e o que o balcão recusa para ninguém receber duas vezes.

use nucleo::{
    Cargo::{Financeiro, Recepcao},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::comum::{Palco, com, e, palco, rota};

/// Segunda, 21/12/2026, 10:20. O caixa de novembro já foi fechado, e a gaveta de sábado, contada.
async fn segunda(dono: PgPool) -> Palco {
    apoio::poe_relogio(&dono).await;
    let p = palco(dono).await;
    p.b.acerta("2026-12-21 10:20").await;
    let quem = p.b.casas[0].pessoas[&Financeiro].id;
    sqlx::query(
        "with f as (insert into caixa_fechamentos (clinica_id, id, mes, entrou, saiu, taxas, fechado_por) \
             values ($1, $2, '2026-11-01', 0, 0, 0, $3)) \
         insert into rdo_anotacoes (clinica_id, id, dia, texto, de, contado, esperado) values ($1, $2, '2026-12-19', 'Gaveta conferida', $3, 0, 0)",
    )
    .bind(p.b.casas[0].id)
    .bind(novo_id())
    .bind(quem)
    .execute(&p.b.dono)
    .await
    .unwrap();
    p
}

async fn conta(p: &Palco, valor: i64) -> Value {
    let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": valor, "vence_em": "2026-12-21",
        "paciente_id": p.paciente() });
    p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone()
}

async fn entrou(p: &Palco, dia: &str) -> i64 {
    let v = p.certo(Financeiro, "GET", &format!("/caixa?de={dia}&ate={dia}"), Value::Null).await;
    v["somas"]["entrou"].as_i64().unwrap()
}

/// Recebeu no sábado e registra na segunda: o dia é o do dinheiro, na conta, na sobra e em quem atendeu.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_dinheiro_conta_no_dia_em_que_entrou(dono: PgPool) {
    let p = segunda(dono).await;
    let l = conta(&p, 30_000).await;
    let feito = p.atende(json!({ "valor": 30_000 })).await;
    sqlx::query("update producao set lancamento_id = $1::uuid where id = $2::uuid")
        .bind(l["id"].as_str().unwrap())
        .bind(feito["id"].as_str().unwrap())
        .execute(&p.b.dono)
        .await
        .unwrap();
    let confirma = rota("/caixa/{}/confirmar", &l);
    let sabado = json!({ "versao": l["versao"], "forma": "pix", "valor": 35_000, "dia": "2026-12-19" });
    let v = p.certo(Recepcao, "POST", &confirma, sabado.clone()).await;
    assert_eq!((&v["dia"], &v["credito"]), (&json!("2026-12-19"), &json!(5_000)), "{v}");
    assert_eq!((entrou(&p, "2026-12-19").await, entrou(&p, "2026-12-21").await), (35_000, 0));
    assert_eq!(p.conta("select count(*) from producao where recebido_em = '2026-12-19'").await, 1);
    // Dois cliques, um recebimento. Com outro dia, já não é o mesmo clique.
    assert_eq!(p.certo(Recepcao, "POST", &confirma, sabado.clone()).await["id"], l["id"]);
    let outro = com(sabado, json!({ "dia": "2026-12-18" }));
    assert_eq!(p.erro(Recepcao, "POST", &confirma, outro).await.0, 409);

    // No balcão, e numa conta que já nasce paga.
    let balcao = format!("/balcao/paciente/{}", p.paciente());
    let paga = json!({ "valor": 9_000, "forma": "pix", "dia": "2026-12-18", "descricao": "Retorno" });
    p.certo(Recepcao, "POST", &balcao, paga).await;
    assert_eq!(entrou(&p, "2026-12-18").await, 9_000);
    let luz = json!({ "tipo": "saida", "descricao": "Luz", "valor": 700, "vence_em": "2026-12-17", "forma": "pix", "pago": true });
    let v = p.certo(Financeiro, "POST", "/caixa", luz).await;
    assert_eq!(v["itens"][0]["dia"], "2026-12-17");

    // Sem dizer nada, é hoje.
    let l = conta(&p, 1_000).await;
    let v = p
        .certo(Recepcao, "POST", &rota("/caixa/{}/confirmar", &l), json!({ "versao": 1, "forma": "pix" }))
        .await;
    assert_eq!(v["dia"], "2026-12-21");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_dia_nao_e_futuro_nem_de_mes_ou_gaveta_fechados(dono: PgPool) {
    let p = segunda(dono).await;
    let l = conta(&p, 30_000).await;
    let confirma = rota("/caixa/{}/confirmar", &l);
    let balcao = format!("/balcao/paciente/{}", p.paciente());
    for (dia, forma, erro) in [
        ("2026-12-22", "pix", e(422, "dia_futuro")),
        ("2026-11-30", "pix", e(409, "caixa_fechado")),
        ("2026-12-19", "dinheiro", e(409, "gaveta_conferida")),
        ("0026-12-19", "pix", e(422, "dia_invalido")),
    ] {
        let c = json!({ "versao": 1, "forma": forma, "dia": dia });
        assert_eq!(p.erro(Financeiro, "POST", &confirma, c).await, erro, "{dia}");
        let c = json!({ "valor": 1_000, "forma": forma, "dia": dia });
        assert_eq!(p.erro(Recepcao, "POST", &balcao, c).await, erro, "{dia}");
    }
    let c = json!({ "versao": 1, "forma": "pix", "dia": "2026-11-30" });
    let (_, v) = p.pede(Financeiro, "POST", &confirma, c).await;
    assert!(v["erro"]["mensagem"].as_str().unwrap().contains("Reabrir"), "{v}");
    assert_eq!(p.conta("select count(*) from lancamentos where situacao = 'confirmado'").await, 0);
    // O Pix não passa pela gaveta.
    let c = json!({ "versao": 1, "forma": "pix", "dia": "2026-12-19" });
    p.certo(Financeiro, "POST", &confirma, c).await;
}

/// O pedido que não diz o que a tela mostrava não recebe, e o mesmo atendimento não se paga duas vezes pela ficha.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pedidos_juntos_sem_ver_o_balcao_nao_recebem_em_dobro(dono: PgPool) {
    let p = palco(dono).await;
    let c = &p.b.casas[0];
    let h = novo_id();
    sqlx::query(
        "with t as (insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco) values ($1, $2, 'Consulta', 30, 40000)) \
         insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, criado_por) \
         values ($1, $2, $3, $4, $2, now(), now() + interval '30 min', 'chegou', $5)",
    )
    .bind(c.id)
    .bind(h)
    .bind(c.paciente)
    .bind(c.profissional)
    .bind(c.pessoas[&Recepcao].id)
    .execute(&p.b.dono)
    .await
    .unwrap();
    // Direto na banca: aqui ninguém diz quantos viu.
    let r = format!("/balcao/{h}");
    let paga = || Some(json!({ "id": novo_id(), "valor": 40_000, "forma": "pix" }));
    let juntos = tokio::join!(
        p.b.pede(0, Recepcao, "POST", &r, paga()),
        p.b.pede(0, Recepcao, "POST", &r, paga()),
        p.b.pede(0, Financeiro, "POST", &r, paga()),
    );
    for (st, v) in [juntos.0, juntos.1, juntos.2] {
        assert_eq!((st.as_u16(), &v["erro"]["codigo"]), (422, &json!("falta_vistos")), "{v}");
    }

    let feito = p.atende(json!({ "valor": 25_000 })).await;
    let r = format!("/balcao/paciente/{}", p.paciente());
    let paga = || json!({ "id": novo_id(), "valor": 25_000, "forma": "pix", "feitos": [feito["id"]] });
    p.certo(Recepcao, "POST", &r, paga()).await;
    assert_eq!(p.erro(Recepcao, "POST", &r, paga()).await, e(409, "balcao_mudou"));
    assert_eq!(
        p.conta("select sum(valor)::bigint from lancamentos where situacao = 'confirmado'").await,
        25_000
    );
}

/// A conta paga em parte com crédito não é de quem pagou a menos.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_faltou_diz_se_a_parte_paga_foi_com_credito(dono: PgPool) {
    let p = palco(dono).await;
    let conta = async |valor: i64| {
        let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": valor, "vence_em": p.hoje.to_string(),
            "paciente_id": p.paciente() });
        p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone()
    };
    let confirma = async |l: &Value, valor: i64| {
        let c = json!({ "versao": l["versao"], "forma": "pix", "valor": valor });
        p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", l), c).await
    };
    confirma(&conta(10_000).await, 15_000).await;
    let maior = conta(8_000).await;
    p.certo(Recepcao, "POST", &rota("/caixa/{}/credito", &maior), json!({ "versao": 1 })).await;
    confirma(&conta(9_000).await, 4_000).await;
    let v = p.certo(Financeiro, "GET", "/pix/conferir", Value::Null).await;
    let faltas: Vec<(i64, bool)> = v["faltas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["veio"].as_i64().unwrap(), f["do_credito"] == true))
        .collect();
    assert_eq!(faltas, [(4_000, false), (5_000, true)], "{v}");
}
