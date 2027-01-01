use nucleo::Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;

use crate::comum::{Palco, e, palco, rota};

const FORA: [nucleo::Cargo; 3] = [Recepcao, Enfermagem, Profissional];

async fn lanca(p: &Palco, tipo: &str, nome: &str, valor: i64, daqui: i64, mais: Value) -> Value {
    let corpo = json!({ "tipo": tipo, "descricao": nome, "valor": valor,
        "vence_em": (p.hoje + Duration::days(daqui)).to_string() });
    p.certo(Financeiro, "POST", "/caixa", crate::comum::com(corpo, mais)).await["itens"][0].clone()
}
async fn ve(p: &Palco) -> Value {
    p.certo(Financeiro, "GET", "/caixa/frente", Value::Null).await
}
fn dia(p: &Palco, daqui: i64) -> Value {
    json!((p.hoje + Duration::days(daqui)).to_string())
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_saldo_nao_inventa_e_com_saldo_diz_o_dia_que_falta(dono: PgPool) {
    let p = palco(dono).await;
    p.barrados(&FORA, "GET", "/caixa/frente", Value::Null).await;
    p.barrados(&FORA, "POST", "/caixa/saldo", json!({ "valor": 1 })).await;
    lanca(&p, "saida", "Aluguel", 450_000, 15, json!({})).await;
    lanca(&p, "entrada", "Parcela", 100_000, 10, json!({ "paciente_id": p.paciente() })).await;
    lanca(&p, "entrada", "Parcela", 200_000, 20, json!({ "paciente_id": p.paciente() })).await;
    // O que já devia ter entrado não segura conta nenhuma: aparece à parte.
    lanca(&p, "entrada", "Sessão", 30_000, -5, json!({ "paciente_id": p.paciente() })).await;
    // E a conta vencida há dois meses, que ninguém confirmou, também não.
    lanca(&p, "saida", "Conta velha", 70_000, -60, json!({})).await;
    lanca(&p, "saida", "Luz", 20_000, -3, json!({})).await;

    let v = ve(&p).await;
    assert_eq!((&v["saldo"], &v["falta"], &v["costume"]), (&Value::Null, &Value::Null, &Value::Null), "{v}");
    assert_eq!(v["itens"].as_array().unwrap().len(), 4);
    assert_eq!((&v["devem"]["soma"], &v["devem"]["quantas"]), (&json!(30_000), &json!(1)));
    assert_eq!(v["esquecidas"], json!({ "quantas": 1, "soma": 70_000 }));
    let luz = &v["itens"][0];
    assert_eq!((&luz["nome"], &luz["dia"], &luz["era"]), (&json!("Luz"), &dia(&p, 0), &dia(&p, -3)));

    p.certo(Financeiro, "POST", "/caixa/saldo", json!({ "valor": 300_000 })).await;
    let passo = p.b.passo(0).await;
    let v = ve(&p).await;
    // 3.000 menos a luz e mais uma parcela: faltam 700 no dia do aluguel, até a outra parcela.
    let f = &v["falta"];
    assert_eq!((&f["dia"], &f["fica"], &f["volta"]), (&dia(&p, 15), &json!(-70_000), &dia(&p, 20)), "{v}");
    assert_eq!(v["falta"], v["falta_certa"]);
    // O que se confirma depois entra por cima do saldo dito, menos a venda no cartão.
    for (forma, soma) in [("pix", 325_000), ("credito", 325_000)] {
        let l = lanca(&p, "entrada", "Avulsa", 25_000, 0, json!({})).await;
        p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &l), json!({ "versao": 1, "forma": forma }))
            .await;
        let v = ve(&p).await;
        assert_eq!(v["saldo"]["valor"], soma, "{forma}");
        if forma == "credito" {
            // Devolver no crédito tira do que ia cair, e não da conta.
            let cai = v["cartao_sem_dia"].as_i64().unwrap();
            let d = json!({ "versao": 2, "valor": 10_000, "forma": "credito", "pin": "2468", "motivo": "Desistiu" });
            p.certo(Financeiro, "POST", &rota("/caixa/{}/devolver", &l), d).await;
            let v = ve(&p).await;
            assert_eq!((&v["cartao_sem_dia"], &v["saldo"]["valor"]), (&json!(cai - 10_000), &json!(soma)));
        }
    }
    // Plano sem a previsão: os 90 dias não abrem, e o extrato segue sem ela.
    let casa = p.b.casas[0].id;
    p.b.recurso(casa, "previsao_caixa", "fora").await;
    assert_eq!(p.erro(Financeiro, "GET", "/caixa/frente", Value::Null).await.1, "modulo_desligado");
    assert_eq!(p.certo(Financeiro, "GET", "/extrato", Value::Null).await["previsao"], Value::Null);
    p.b.recurso(casa, "previsao_caixa", "ligado").await;
    // A outra clínica não vê saldo nem conta.
    let (_, v) = p.b.pede(1, Gerencia, "GET", "/caixa/frente", None).await;
    assert_eq!((&v["saldo"], &v["itens"]), (&Value::Null, &json!([])));
    let r = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(r.0.is_success(), "{r:?}");
    assert_eq!(ve(&p).await["saldo"], Value::Null);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn adiar_muda_o_dia_e_lembra_quando_vencia(dono: PgPool) {
    let p = palco(dono).await;
    let l = lanca(&p, "saida", "Aluguel", 450_000, 5, json!({})).await;
    let r = rota("/caixa/{}/adiar", &l);
    let pede = json!({ "versao": 1, "para": dia(&p, 12) });
    p.barrados(&FORA, "POST", &r, pede.clone()).await;
    p.vizinho("POST", &r, pede.clone()).await;
    let ontem = json!({ "versao": 1, "para": dia(&p, -1) });
    assert_eq!(p.erro(Financeiro, "POST", &r, ontem).await, e(422, "dia_invalido"));
    let a = p.certo(Financeiro, "POST", &r, pede.clone()).await;
    assert_eq!((&a["vence_em"], &a["dia"], &a["adiado_de"]), (&dia(&p, 12), &dia(&p, 12), &dia(&p, 5)));
    let passo = p.b.passo(0).await;
    // Dois cliques dão no mesmo, e quem tem a tela velha não passa por cima.
    assert_eq!(p.certo(Financeiro, "POST", &r, pede).await["versao"], 2);
    let velha = json!({ "versao": 1, "para": dia(&p, 20) });
    assert_eq!(p.erro(Financeiro, "POST", &r, velha).await.0, 409);
    let v = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(v.0.is_success(), "{v:?}");
    let v = ve(&p).await;
    assert_eq!((&v["itens"][0]["dia"], &v["itens"][0]["era"]), (&dia(&p, 5), &Value::Null));
    // Dinheiro que já saiu não muda de dia.
    p.confirma(&json!({ "id": l["id"], "versao": v["itens"][0]["versao"] }), 0).await;
    let depois = json!({ "versao": 4, "para": dia(&p, 20) });
    assert_eq!(p.erro(Financeiro, "POST", &r, depois).await, e(409, "passo_invalido"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_volta_todo_mes_e_o_costume_entram_com_o_porque(dono: PgPool) {
    let p = palco(dono).await;
    // Doze semanas de caixa: todo dia entram 100, e o aluguel sai uma vez por mês.
    sqlx::query(
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, criado_por) \
         select $1, gen_random_uuid(), x.tipo, 'confirmado', x.nome, 'outros', x.valor, 'pix', d, d, now() - interval '1 day', $2, $2 \
         from generate_series($3::date - 100, $3::date - 1, interval '1 day') d \
         join (values ('entrada', 'Atendimentos', 10000), ('saida', 'Aluguel da sala', 90000)) x(tipo, nome, valor) \
           on x.tipo = 'entrada' or extract(day from d) = 10",
    )
    .bind(p.b.casas[0].id)
    .bind(p.b.casas[0].pessoas[&Financeiro].id)
    .bind(p.hoje)
    .execute(&p.b.dono)
    .await
    .unwrap();
    let v = ve(&p).await;
    assert_eq!((&v["costume"]["fonte"], &v["costume"]["semanas"]), (&json!("caixa"), &json!(12)));
    let entra: Vec<i64> =
        v["costume"]["entra"].as_array().unwrap().iter().map(|x| x.as_i64().unwrap()).collect();
    assert_eq!((entra.len(), entra[0]), (91, 0));
    assert!(entra[1..].iter().all(|x| *x == 10_000), "{entra:?}");
    let aluguel: Vec<&Value> =
        v["itens"].as_array().unwrap().iter().filter(|i| i["nome"] == "Aluguel da sala").collect();
    assert!(
        aluguel.len() >= 2 && aluguel.iter().all(|i| i["fonte"] == "costuma" && i["valor"] == -90_000),
        "{v}"
    );
    // Escrever a mesma conta no caixa não a conta duas vezes.
    let corpo = json!({ "tipo": "saida", "descricao": "Imobiliária", "valor": 90_000, "vence_em": aluguel[0]["dia"] });
    p.certo(Gerencia, "POST", "/caixa", corpo).await;
    let v = ve(&p).await;
    let quantos = v["itens"].as_array().unwrap().iter().filter(|i| i["valor"] == -90_000).count();
    assert_eq!(quantos, aluguel.len());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn compra_grande_nao_apaga_o_gasto_de_sempre(dono: PgPool) {
    let p = palco(dono).await;
    sqlx::query(
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, criado_por) \
         select $1, gen_random_uuid(), 'saida', 'confirmado', 'Material', 'material', 1000, 'pix', d, d, now() - interval '1 day', $2, $2 \
         from generate_series($3::date - 100, $3::date - 1, interval '1 day') d",
    )
    .bind(p.b.casas[0].id)
    .bind(p.b.casas[0].pessoas[&Financeiro].id)
    .bind(p.hoje)
    .execute(&p.b.dono)
    .await
    .unwrap();
    let mes = async || -> i64 {
        ve(&p).await["costume"]["sai"].as_array().unwrap()[1..29].iter().map(|x| x.as_i64().unwrap()).sum()
    };
    assert_eq!(mes().await, 28_000);
    lanca(&p, "saida", "Material", 5_000, 5, json!({})).await;
    assert_eq!(mes().await, 23_000, "o que já está combinado é o mesmo gasto");
    lanca(&p, "saida", "Autoclave", 200_000, 6, json!({})).await;
    assert_eq!(mes().await, 23_000, "a compra que não se repete vem por cima");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn convenio_que_atrasa_entra_no_dia_em_que_costuma_pagar(dono: PgPool) {
    let p = palco(dono).await;
    for n in [40, 60, 80] {
        let l = lanca(&p, "entrada", "Lote", 50_000, -n, json!({ "convenio_id": p.cedro })).await;
        p.confirma(&l, 0).await;
    }
    // Pago doze dias depois: o caixa não deixa mudar o que já fechou, e aqui o passado se escreve por baixo.
    p.sql("alter table lancamentos disable trigger lancamento_fechado").await;
    p.sql("update lancamentos set dia = vence_em + 12").await;
    p.sql("alter table lancamentos enable trigger lancamento_fechado").await;
    lanca(&p, "entrada", "Lote de agora", 80_000, 3, json!({ "convenio_id": p.cedro })).await;
    let v = ve(&p).await;
    let i = &v["itens"][0];
    assert_eq!((&i["dia"], &i["era"]), (&dia(&p, 15), &dia(&p, 3)), "{v}");
    assert_eq!(i["porque"], "Cedro Saúde costuma pagar 12 dias depois do vencimento");
}

/// Sem relatório da maquininha, o débito cai no próximo dia útil, e a tela diz que é previsão. O que já devia ter caído
/// está no saldo. Com o relatório, vale o dia que ele dá.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn debito_sem_relatorio_entra_no_dia_provavel(dono: PgPool) {
    apoio::poe_relogio(&dono).await;
    let p = palco(dono).await;
    // Sexta-feira, com feriado na segunda.
    p.b.acerta("2026-12-18 10:00").await;
    p.sql(
        "insert into feriados (clinica_id, dia, nome) select id, '2026-12-21', 'Dia da cidade' from clinicas",
    )
    .await;
    p.certo(Financeiro, "POST", "/caixa/saldo", json!({ "valor": 100_000 })).await;
    let corpo =
        json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "vence_em": "2026-12-18" });
    let l = p.certo(Financeiro, "POST", "/caixa", corpo).await["itens"][0].clone();
    let corpo = json!({ "versao": 1, "forma": "debito", "taxa": 600 });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &l), corpo).await;
    let v = ve(&p).await;
    let i = &v["itens"][0];
    assert_eq!(
        (&i["dia"], &i["valor"], &i["nome"]),
        (&json!("2026-12-22"), &json!(39_400), &json!("Débito, 1 venda")),
        "{v}"
    );
    assert!(i["porque"].as_str().unwrap().starts_with("Previsão"), "{i}");
    assert_eq!(v["saldo"]["valor"], 100_000);
    p.b.acerta("2026-12-22 10:00").await;
    let v = ve(&p).await;
    assert_eq!((&v["itens"], &v["saldo"]["valor"]), (&json!([]), &json!(139_400)), "{v}");

    p.b.acerta("2026-12-18 11:00").await;
    p.sql(
        "with c as (insert into extrato_cargas (clinica_id, id, nome, de, ate, linhas, novas) \
           select id, gen_random_uuid(), 'maquininha.csv', '2026-12-18', '2026-12-18', 1, 1 from clinicas returning clinica_id, id) \
         insert into maquininha_vendas (clinica_id, id, carga_id, vendida_em, recebe_em, bruto, taxa, forma, parcela, parcelas, n) \
         select clinica_id, gen_random_uuid(), id, '2026-12-18', '2026-12-23', 40000, 600, 'debito', 1, 1, 1 from c",
    )
    .await;
    let v = ve(&p).await;
    assert_eq!(
        (v["itens"].as_array().unwrap().len(), &v["itens"][0]["dia"]),
        (1, &json!("2026-12-23")),
        "{v}"
    );
}
