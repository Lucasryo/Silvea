use nucleo::{
    Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::comum::{codigo, com, e, palco, rota};

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_o_que_entrou_e_cada_linha_mostra_a_conta(dono: PgPool) {
    let p = palco(dono).await;
    p.regra(Value::Null).await;
    p.regra(json!({ "procedimento_id": p.consulta, "convenio_id": p.cedro, "valor": 4000 })).await;
    let a = p.atende(Value::Null).await;
    let b = p.atende(json!({ "convenio_id": p.cedro, "valor": 20_000 })).await;
    let c = p.atende(json!({ "convenio_id": p.cedro })).await;
    p.paga(&[&a], 40_000, 1200).await;
    p.paga(&[&b], 20_000, 0).await;
    let r = p.repasses(&p.mes()).await;
    let m = &r["itens"][0];
    for (campo, valor) in [
        ("produzido", 100_000),
        ("nao_entrou", 40_000),
        ("retido", 16_000),
        ("descontos", 1200),
        ("base", 58_800),
        ("repasse", 27_400),
        ("fica", 31_400),
        ("a_receber", 27_400),
        ("linhas", 3),
    ] {
        assert_eq!(m[campo], valor, "{campo}");
    }
    assert_eq!((&r["total"], &r["fechado"]), (&json!(27_400), &Value::Null));
    let linhas = format!("/repasses/{}/linhas?mes={}", p.marina(), p.mes());
    let l = p.certo(Financeiro, "GET", &linhas, Value::Null).await;
    let acha =
        |x: &Value| l["itens"].as_array().unwrap().iter().find(|i| i["id"] == x["id"]).unwrap().clone();
    assert_eq!(acha(&a)["conta"], "50% de R$ 388 (R$ 400 menos R$ 12) dá R$ 194");
    assert_eq!(
        (&acha(&a)["regra"]["nome"], &acha(&b)["regra"]["nome"]),
        (&json!("Todo o resto"), &json!("Consulta, Cedro Saúde"))
    );
    assert_eq!((&acha(&b)["repasse"], &acha(&b)["paciente"]["nome"]), (&json!(8000), &json!("Nair Coelho")));
    assert_eq!(
        (&acha(&c)["retido"], &acha(&c)["repasse"], &acha(&c)["entrou"]),
        (&json!(16_000), &json!(0), &json!(false))
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_um_ve_o_seu(dono: PgPool) {
    let p = palco(dono).await;
    p.regra(Value::Null).await;
    p.regra(json!({ "profissional_id": p.davi })).await;
    let a = p.atende(Value::Null).await;
    let b = p.atende(json!({ "profissional_id": p.davi })).await;
    p.paga(&[&a, &b], 80_000, 0).await;
    let mes = p.mes();
    let resumo = format!("/repasses?mes={mes}");
    let dela = format!("/repasses/{}/linhas?mes={mes}", p.marina());
    let dele = format!("/repasses/{}/linhas?mes={mes}", p.davi);
    assert_eq!(p.repasses(&mes).await["itens"].as_array().unwrap().len(), 2);
    let so = p.certo(Profissional, "GET", &resumo, Value::Null).await;
    assert_eq!((so["itens"].as_array().unwrap().len(), &so["total"]), (1, &json!(20_000)), "só o próprio");
    assert_eq!(so["itens"][0]["profissional"]["id"], json!(p.marina()));
    p.certo(Profissional, "GET", &dela, Value::Null).await;
    p.barrados(&[Profissional], "GET", &dele, Value::Null).await;
    // Recepção e enfermagem não veem repasse nenhum.
    p.barrados(&[Recepcao, Enfermagem], "GET", &resumo, Value::Null).await;
    p.barrados(&[Recepcao, Enfermagem], "GET", &dela, Value::Null).await;
    p.vizinho("GET", &dela, Value::Null).await;
    let (_, vizinho) = p.b.pede(1, Gerencia, "GET", &resumo, None).await;
    assert_eq!((&vizinho["itens"], &vizinho["total"]), (&json!([]), &json!(0)));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_o_modulo_ninguem_ve_repasse(dono: PgPool) {
    let p = palco(dono).await;
    p.sql("insert into modulos_clinica (clinica_id, modulo, estado) select id, 'repasses', 'desligado' from clinicas").await;
    let mes = p.mes();
    let regra = json!({ "profissional_id": p.marina(), "tipo": "fixo", "valor": 1, "de": "2026-01-01" });
    let ajuste =
        json!({ "profissional_id": p.marina(), "mes": mes, "valor": 1, "motivo": "Cobriu o plantão" });
    for (metodo, r, corpo) in [
        ("GET", format!("/repasses?mes={mes}"), Value::Null),
        ("GET", format!("/repasses/{}/linhas?mes={mes}", p.marina()), Value::Null),
        ("GET", "/repasses/regras".into(), Value::Null),
        ("POST", "/repasses/regras".into(), regra),
        ("POST", "/repasses/ajustes".into(), ajuste),
        ("POST", "/repasses/fechar".into(), json!({ "mes": mes, "pin": apoio::PIN, "conferido": 0 })),
        ("POST", "/repasses/contar".into(), json!({ "mes": mes })),
    ] {
        assert_eq!(p.erro(Gerencia, metodo, &r, corpo).await.1, "modulo_desligado", "{metodo} {r}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn regra_nasce_encerra_e_nao_se_cruza(dono: PgPool) {
    let p = palco(dono).await;
    let id = novo_id();
    let r = p.regra(json!({ "id": id })).await;
    assert_eq!(p.regra(json!({ "id": id })).await, r);
    let corpo =
        json!({ "profissional_id": p.marina(), "tipo": "percentual", "valor": 6000, "de": "2026-01-01" });
    let cria = |mais: Value| com(corpo.clone(), mais);
    assert_eq!(p.erro(Financeiro, "POST", "/repasses/regras", corpo.clone()).await, e(409, "regra_repetida"));
    p.regra(json!({ "particular": true, "valor": 7000 })).await;
    for (mais, erro) in [
        (json!({ "valor": 10_001 }), "valor_invalido"),
        (json!({ "tipo": "metade" }), "tipo_invalido"),
        (json!({ "ate": "2025-01-01" }), "periodo_invalido"),
        (json!({ "particular": true, "convenio_id": p.cedro }), "regra_invalida"),
    ] {
        assert_eq!(p.erro(Financeiro, "POST", "/repasses/regras", cria(mais)).await, e(422, erro));
    }
    let fim = rota("/repasses/regras/{}/encerrar", &r);
    let ate = json!({ "ate": "2025-12-31" });
    p.barrados(&[Recepcao, Profissional, Enfermagem], "POST", &fim, ate.clone()).await;
    p.vizinho("POST", &fim, ate.clone()).await;
    assert_eq!(
        p.erro(Financeiro, "POST", &fim, json!({ "ate": "2019-01-01" })).await,
        e(422, "periodo_invalido")
    );
    let x = p.certo(Financeiro, "POST", &fim, ate.clone()).await;
    assert_eq!(p.certo(Financeiro, "POST", &fim, ate).await, x);
    assert_eq!(
        p.erro(Financeiro, "POST", &fim, json!({ "ate": "2026-01-31" })).await,
        e(409, "ja_encerrada")
    );
    p.regra(cria(Value::Null)).await;
    let lista = p.certo(Financeiro, "GET", "/repasses/regras", Value::Null).await;
    assert_eq!(lista["itens"].as_array().unwrap().len(), 2);
    let todas = format!("/repasses/regras?encerradas=true&profissional_id={}", p.marina());
    assert_eq!(p.certo(Financeiro, "GET", &todas, Value::Null).await["itens"].as_array().unwrap().len(), 3);
    p.barrados(&[Recepcao, Profissional, Enfermagem], "GET", "/repasses/regras", Value::Null).await;
    p.barrados(&[Recepcao, Profissional], "POST", "/repasses/regras", corpo.clone()).await;
    p.vizinho("POST", "/repasses/regras", corpo).await;
    let (_, dele) = p.b.pede(1, Gerencia, "GET", "/repasses/regras", None).await;
    assert_eq!(dele["itens"], json!([]));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn fechar_o_mes(dono: PgPool) {
    let p = palco(dono).await;
    let mes = p.mes();
    assert_eq!(codigo(&p.fecha(&mes, &json!(0)).await), "nada_a_fechar");
    let a = p.atende(Value::Null).await;
    let espera = p.atende(json!({ "valor": 10_000 })).await;
    let l = p.paga(&[&a], 40_000, 0).await;
    let r = p.repasses(&mes).await;
    let sem = &r["itens"][0]["sem_regra"];
    assert_eq!(
        (sem.as_array().unwrap().len(), &sem[0]["procedimento"], &sem[0]["paciente"]),
        (2, &json!("Consulta"), &json!("Nair Coelho"))
    );
    assert_eq!(codigo(&p.fecha(&mes, &r["total"]).await), "sem_regra");
    p.regra(Value::Null).await;
    let ajuste = json!({ "id": novo_id(), "profissional_id": p.marina(), "mes": mes, "valor": 6000, "motivo": "Cobriu o plantão" });
    let feito = p.certo(Financeiro, "POST", "/repasses/ajustes", ajuste.clone()).await;
    assert_eq!(p.certo(Financeiro, "POST", "/repasses/ajustes", ajuste.clone()).await, feito);
    let aberto = p.repasses(&mes).await;
    assert_eq!((&aberto["total"], &aberto["itens"][0]["ajuste"]), (&json!(26_000), &json!(6000)));

    // Quem confere outro número, erra o PIN ou não pode, não fecha.
    assert_eq!(codigo(&p.fecha(&mes, &json!(25_999)).await), "total_mudou");
    let corpo = |pin: &str| json!({ "mes": mes, "pin": pin, "conferido": 26_000 });
    assert_eq!(p.erro(Financeiro, "POST", "/repasses/fechar", corpo("1111")).await, e(422, "pin_errado"));
    p.barrados(&[Recepcao, Profissional, Enfermagem], "POST", "/repasses/fechar", corpo(apoio::PIN)).await;
    assert_eq!(codigo(&p.fecha(&p.outro_mes(), &json!(0)).await), "mes_invalido");
    let (_, dele) = p.b.pede(1, Gerencia, "POST", "/repasses/fechar", Some(corpo(apoio::PIN))).await;
    assert_eq!(dele["erro"]["codigo"], "nada_a_fechar", "o vizinho não fecha o mês daqui");

    // Dois cliques juntos: um fechamento, um conjunto de lançamentos, a mesma resposta.
    let conferido = json!(26_000);
    let (x, y) = tokio::join!(p.fecha(&mes, &conferido), p.fecha(&mes, &conferido));
    assert_eq!((x.0.as_u16(), y.0.as_u16()), (200, 200), "{} {}", x.1, y.1);
    assert_eq!(x.1, y.1);
    assert_eq!(p.conta("select count(*) from repasse_fechamentos").await, 1);
    assert_eq!(p.conta("select count(*) from repasse_linhas").await, 2);
    assert_eq!(p.conta("select valor from lancamentos where categoria = 'repasses'").await, 26_000);
    assert_eq!(codigo(&p.fecha(&mes, &json!(1)).await), "mes_fechado");

    // Fechado não muda: nem linha, nem ajuste, nem regra nova.
    let fechado = p.repasses(&mes).await;
    assert_eq!((&fechado, &fechado["fechado"]["por"]), (&x.1, &json!("Financeiro")));
    let v = p.conta("select versao::bigint from producao where fechamento_id is not null").await;
    let muda = json!({ "versao": v, "desconto": 100 });
    assert_eq!(p.erro(Financeiro, "PATCH", &rota("/producao/{}", &a), muda).await, e(409, "mes_fechado"));
    let outro = com(ajuste.clone(), json!({ "id": novo_id() }));
    assert_eq!(p.erro(Financeiro, "POST", "/repasses/ajustes", outro).await, e(409, "mes_fechado"));
    assert_eq!(
        p.certo(Financeiro, "POST", "/repasses/ajustes", ajuste).await,
        feito,
        "o pedido repetido acha o ajuste"
    );
    p.regra(json!({ "procedimento_id": p.consulta, "valor": 9000 })).await;
    assert_eq!(p.repasses(&mes).await, fechado);
    let linhas = |mes: &str| format!("/repasses/{}/linhas?mes={mes}", p.marina());
    let li = p.certo(Profissional, "GET", &linhas(&mes), Value::Null).await;
    assert_eq!(li["itens"].as_array().unwrap().len(), 2);
    assert_eq!(
        li["itens"][0]["repasse"].as_i64().unwrap() + li["itens"][1]["repasse"].as_i64().unwrap(),
        20_000
    );

    // Estorno depois de fechar vira ajuste no mês seguinte.
    let cancela = json!({ "versao": 2, "motivo": "Cartão contestado", "pin": apoio::PIN });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/cancelar", &l), cancela).await;
    assert_eq!(p.repasses(&mes).await, fechado);
    let depois = p.repasses(&p.outro_mes()).await;
    assert_eq!((&depois["total"], &depois["itens"][0]["ajuste"]), (&json!(-20_000), &json!(-20_000)));
    assert_eq!(depois["itens"][0]["ajustes"][0]["motivo"], "Pagamento estornado: Cartão contestado");

    // O que esperava e entrou depois conta no mês seguinte, com a regra do dia do atendimento.
    p.paga(&[&espera], 10_000, 0).await;
    let depois = p.repasses(&p.outro_mes()).await;
    assert_eq!((&depois["itens"][0]["repasse"], &depois["total"]), (&json!(9000), &json!(-11_000)));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn saldo_negativo_passa_para_o_mes_seguinte(dono: PgPool) {
    let p = palco(dono).await;
    let ajuste = json!({ "profissional_id": p.marina(), "mes": p.mes(), "valor": -5000, "motivo": "Adiantamento de novembro" });
    p.barrados(&[Recepcao, Profissional], "POST", "/repasses/ajustes", ajuste.clone()).await;
    p.vizinho("POST", "/repasses/ajustes", ajuste.clone()).await;
    assert_eq!(
        p.erro(Financeiro, "POST", "/repasses/ajustes", com(ajuste.clone(), json!({ "valor": 0 }))).await,
        e(422, "valor_invalido")
    );
    p.certo(Financeiro, "POST", "/repasses/ajustes", ajuste).await;
    assert_eq!(p.fecha(&p.mes(), &json!(-5000)).await.0.as_u16(), 200);
    assert_eq!(p.conta("select count(*) from lancamentos").await, 0, "não se paga valor negativo");
    assert_eq!(p.repasses(&p.outro_mes()).await["total"], -5000);
}

/// Fechar o mês e confirmar um pagamento ao mesmo tempo: a linha cai de um lado ou do outro, nunca some.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pagamento_no_meio_do_fechamento_nao_se_perde(dono: PgPool) {
    let p = palco(dono).await;
    p.regra(Value::Null).await;
    let a = p.atende(Value::Null).await;
    p.paga(&[&a], 40_000, 0).await;
    let b = p.atende(Value::Null).await;
    let l = p
        .certo(
            Financeiro,
            "POST",
            "/caixa",
            json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000,
            "vence_em": p.hoje.to_string(), "producao": [b["id"]] }),
        )
        .await["itens"][0]
        .clone();
    let conferido = json!(20_000);
    let mes = p.mes();
    let (f, _) = tokio::join!(p.fecha(&mes, &conferido), p.confirma(&l, 0));
    let nos_dois = |f: &Value, d: &Value| f["total"].as_i64().unwrap() + d["total"].as_i64().unwrap();
    if f.0.is_success() {
        let depois = p.repasses(&p.outro_mes()).await;
        assert_eq!(nos_dois(&f.1, &depois), 40_000);
    } else {
        assert_eq!(codigo(&f), "total_mudou");
        assert_eq!(p.repasses(&mes).await["total"], 40_000);
    }
}

/// Valor fixo é pelo atendimento feito: conta no mês dele, entre ou não o dinheiro, e uma vez só.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn valor_fixo_nao_espera_o_dinheiro(dono: PgPool) {
    let p = palco(dono).await;
    let mes = p.mes();
    p.regra(json!({ "tipo": "fixo", "valor": 4500 })).await;
    p.regra(json!({ "convenio_id": p.cedro })).await;
    let muda =
        |l: &Value, mais: Value| (rota("/producao/{}", l), com(json!({ "versao": l["versao"] }), mais));
    let espera = p.atende(Value::Null).await;
    let glosada = p.atende(Value::Null).await;
    let cancelada = p.atende(Value::Null).await;
    let paga = p.atende(Value::Null).await;
    let percentual = p.atende(json!({ "convenio_id": p.cedro })).await;
    for (l, situacao) in [(&glosada, "glosa"), (&cancelada, "cancelado")] {
        let (r, corpo) = muda(l, json!({ "situacao": situacao, "explicacao": "Faltou o laudo." }));
        p.certo(Financeiro, "PATCH", &r, corpo).await;
    }
    // Um pagamento só para uma linha de cada regra.
    let l = p.paga(&[&paga, &percentual], 80_000, 0).await;
    let aberto = p.repasses(&mes).await;
    let m = &aberto["itens"][0];
    for (campo, valor) in [
        ("linhas", 4),
        ("produzido", 160_000),
        ("nao_entrou", 80_000),
        ("retido", 0),
        ("base", 80_000),
        ("repasse", 3 * 4500 + 20_000),
        ("fica", 80_000 - 33_500),
    ] {
        assert_eq!(m[campo], valor, "{campo}");
    }
    let linhas = |mes: &str| format!("/repasses/{}/linhas?mes={mes}", p.marina());
    let li = p.certo(Financeiro, "GET", &linhas(&mes), Value::Null).await;
    let da_glosa = li["itens"].as_array().unwrap().iter().find(|i| i["id"] == glosada["id"]).unwrap();
    assert_eq!((&da_glosa["repasse"], &da_glosa["entrou"]), (&json!(4500), &json!(false)));
    assert_eq!(
        da_glosa["conta"],
        "R$ 45 por atendimento feito. O que ainda não entrou não muda o valor fixo."
    );
    assert_eq!(p.fecha(&mes, &aberto["total"]).await.0.as_u16(), 200);
    let fechado = p.repasses(&mes).await;
    let linhas_fechadas = p.certo(Financeiro, "GET", &linhas(&mes), Value::Null).await;
    assert_eq!(linhas_fechadas["itens"].as_array().unwrap().len(), 4);

    // O dinheiro entra depois do mês fechado: a baixa funciona e nada volta para o repasse.
    let pago = p.paga(&[&espera, &glosada], 80_000, 1000).await;
    assert_eq!(
        p.conta("select count(*) from producao where situacao = 'recebido' and repasse_fixo").await,
        3,
        "as três de valor fixo estão pagas"
    );
    let vazio = |r: &Value| assert_eq!((&r["itens"], &r["total"]), (&json!([]), &json!(0)));
    vazio(&p.repasses(&p.outro_mes()).await);
    let li = p.certo(Financeiro, "GET", &linhas(&p.outro_mes()), Value::Null).await;
    assert_eq!(li["itens"], json!([]));

    // Estorno e glosa depois de fechar não geram ajuste para valor fixo.
    let cancela = json!({ "versao": pago["versao"], "motivo": "Cartão contestado", "pin": apoio::PIN });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/cancelar", &pago), cancela).await;
    let li = p.certo(Financeiro, "GET", &linhas(&mes), Value::Null).await;
    let agora = li["itens"].as_array().unwrap().iter().find(|i| i["id"] == espera["id"]).unwrap();
    let (r, corpo) = muda(agora, json!({ "situacao": "glosa", "explicacao": "Convênio negou a guia." }));
    p.barrados(&[Profissional], "PATCH", &r, corpo.clone()).await;
    p.vizinho("PATCH", &r, corpo.clone()).await;
    let glosada = p.certo(Financeiro, "PATCH", &r, corpo).await;
    assert_eq!(
        (&glosada["situacao"], &glosada["fechado"], &glosada["repasse_fixo"]),
        (&json!("glosa"), &json!(true), &json!(true))
    );
    assert_eq!(p.conta("select count(*) from repasse_ajustes").await, 0);
    // O que é do atendimento continua preso.
    for mais in [
        json!({ "valor": 1 }),
        json!({ "desconto": 1 }),
        json!({ "profissional_id": p.davi }),
        json!({ "situacao": "cancelado", "explicacao": "Não aconteceu." }),
    ] {
        let (r, corpo) = muda(&glosada, mais.clone());
        assert_eq!(p.erro(Financeiro, "PATCH", &r, corpo).await, e(409, "mes_fechado"), "{mais}");
    }
    // E pode ser paga de novo.
    p.paga(&[&espera], 40_000, 0).await;
    vazio(&p.repasses(&p.outro_mes()).await);

    // No pagamento que cobria as duas regras, só a de percentual vira ajuste.
    let cancela = json!({ "versao": l["versao"], "motivo": "Cartão contestado", "pin": apoio::PIN });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/cancelar", &l), cancela).await;
    let depois = p.repasses(&p.outro_mes()).await;
    assert_eq!((&depois["total"], &depois["itens"][0]["linhas"]), (&json!(-20_000), &json!(1)));
    assert_eq!(
        depois["itens"][0]["retido"], 20_000,
        "volta a esperar o pagamento, e rende de novo quando entrar"
    );
    assert_eq!(p.repasses(&mes).await, fechado);
    assert_eq!(
        p.certo(Financeiro, "GET", &linhas(&mes), Value::Null).await["itens"][0]["repasse"],
        linhas_fechadas["itens"][0]["repasse"]
    );
}

/// Feito no mês passado e pago neste, com o mês passado ainda aberto e depois fechado.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn valor_fixo_pago_no_mes_seguinte_conta_uma_vez(dono: PgPool) {
    let p = palco(dono).await;
    let antes = p.mes_passado().to_string();
    p.regra(json!({ "tipo": "fixo", "valor": 4500 })).await;
    let a = p.atende(json!({ "dia": antes })).await;
    p.paga(&[&a], 40_000, 0).await;
    let passado = p.repasses(&antes[..7]).await;
    let m = &passado["itens"][0];
    assert_eq!((&m["repasse"], &m["base"], &m["retido"]), (&json!(4500), &json!(0), &json!(0)));
    let linhas = |mes: &str| format!("/repasses/{}/linhas?mes={mes}", p.marina());
    let li = p.certo(Financeiro, "GET", &linhas(&antes[..7]), Value::Null).await;
    assert_eq!((&li["itens"][0]["repasse"], &li["itens"][0]["conta_em"]), (&json!(4500), &Value::Null));
    for fechou in [false, true] {
        if fechou {
            assert_eq!(p.fecha(&antes[..7], &json!(4500)).await.0.as_u16(), 200);
        }
        assert_eq!(p.repasses(&p.mes()).await["itens"], json!([]), "fechou: {fechou}");
        let li = p.certo(Financeiro, "GET", &linhas(&p.mes()), Value::Null).await;
        assert_eq!(li["itens"], json!([]), "fechou: {fechou}");
    }
    assert_eq!(codigo(&p.fecha(&p.mes(), &json!(0)).await), "nada_a_fechar");
    assert_eq!(p.conta("select sum(repasse)::bigint from repasse_linhas").await, 4500);
}

/// A regra trocou entre o atendimento e o pagamento, com o mês fechado no meio: vale a do dia do atendimento.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn regra_que_muda_de_tipo_vale_a_do_dia(dono: PgPool) {
    let p = palco(dono).await;
    let antes = p.mes_passado().to_string();
    let primeiro = p.hoje.replace_day(1).unwrap().to_string();
    let troca = async |pessoa: uuid::Uuid, de: (&str, i64), para: (&str, i64)| {
        for (tipo, valor, inicio, ate) in
            [(de.0, de.1, "2020-01-01", Some(&antes)), (para.0, para.1, primeiro.as_str(), None)]
        {
            p.regra(
                json!({ "profissional_id": pessoa, "tipo": tipo, "valor": valor, "de": inicio, "ate": ate }),
            )
            .await;
        }
    };
    troca(p.marina(), ("fixo", 4500), ("percentual", 5000)).await;
    troca(p.davi, ("percentual", 5000), ("fixo", 4500)).await;
    let dela = p.atende(json!({ "dia": antes })).await;
    let dele = p.atende(json!({ "dia": antes, "profissional_id": p.davi })).await;
    let passado = p.repasses(&antes[..7]).await;
    assert_eq!(
        (&passado["total"], &passado["itens"][1]["retido"]),
        (&json!(4500), &json!(20_000)),
        "o fixo dela conta, o percentual dele espera"
    );
    assert_eq!(p.fecha(&antes[..7], &json!(4500)).await.0.as_u16(), 200);
    p.paga(&[&dela, &dele], 80_000, 0).await;
    let agora = p.repasses(&p.mes()).await;
    assert_eq!((agora["itens"].as_array().unwrap().len(), &agora["total"]), (1, &json!(20_000)));
    assert_eq!(agora["itens"][0]["profissional"]["id"], json!(p.davi));
}

/// Uma regra fixa criada depois de o mês fechar alcança a linha que ainda esperava: ela não some nem dobra.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn regra_fixa_que_nasce_depois_de_fechar(dono: PgPool) {
    let p = palco(dono).await;
    let antes = p.mes_passado().to_string();
    p.regra(Value::Null).await;
    let a = p.atende(json!({ "dia": antes })).await;
    let paga_antes = p.atende(json!({ "dia": antes })).await;
    p.paga(&[&paga_antes], 40_000, 0).await;
    assert_eq!(p.fecha(&antes[..7], &json!(0)).await.0.as_u16(), 200);
    p.regra(json!({ "procedimento_id": p.consulta, "tipo": "fixo", "valor": 4500 })).await;
    p.paga(&[&a], 40_000, 0).await;
    let agora = p.repasses(&p.mes()).await;
    assert_eq!((&agora["total"], &agora["itens"][0]["linhas"]), (&json!(9000), &json!(2)));
    assert_eq!(p.fecha(&p.mes(), &json!(9000)).await.0.as_u16(), 200);
    assert_eq!(p.repasses(&p.outro_mes()).await["itens"], json!([]));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn demonstrativo_no_papel(dono: PgPool) {
    let p = palco(dono).await;
    let mes = p.mes();
    let r = format!("/repasses/{}/papel?mes={mes}", p.marina());
    let (st, t) = p.b.papel(0, Financeiro, &r).await;
    assert!(st == 200 && t.contains("Nada neste mês"), "{t}");
    p.regra(Value::Null).await;
    let a = p.atende(Value::Null).await;
    p.paga(&[&a], 40_000, 0).await;
    let ajuste =
        json!({ "profissional_id": p.marina(), "mes": mes, "valor": 6000, "motivo": "Cobriu o plantão" });
    p.certo(Financeiro, "POST", "/repasses/ajustes", ajuste).await;
    let tela = p.repasses(&mes).await;
    assert_eq!(tela["total"], 26_000);
    let (st, t) = p.b.papel(0, Financeiro, &r).await;
    assert_eq!(st, 200, "{t}");
    for tem in
        ["Dra. Marina Falcão", "Nair Coelho", "Consulta", "Cobriu o plantão", "R$ 260,00", "Mês aberto"]
    {
        assert!(t.contains(tem), "falta {tem}: {t}");
    }
    assert_eq!(p.fecha(&mes, &tela["total"]).await.0, 200);
    let (_, t) = p.b.papel(0, Profissional, &r).await;
    assert!(t.contains("Mês fechado em") && t.contains("R$ 260,00"), "quem recebe tira o seu: {t}");
    p.barrados(&[Profissional], "GET", &format!("/repasses/{}/papel?mes={mes}", p.davi), Value::Null).await;
    p.barrados(&[Recepcao, Enfermagem], "GET", &r, Value::Null).await;
    assert_eq!(p.b.impressos(0, "repasse").await, 3);
    p.b.papel_do_vizinho(&r).await;
}

/// Pagamento que volta depois do repasse e entra de novo: o mês fechado não muda, o que saiu volta como ajuste, e a parte
/// nova conta no mês aberto. Vale para o cancelado e para o devolvido inteiro.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_cancelado_que_entrou_de_novo_rende_de_novo(dono: PgPool) {
    volta_e_entra(dono, "cancelar").await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_devolvido_que_entrou_de_novo_rende_de_novo(dono: PgPool) {
    volta_e_entra(dono, "devolver").await;
}

async fn volta_e_entra(dono: PgPool, caminho: &str) {
    let p = palco(dono).await;
    p.regra(Value::Null).await;
    let a = p.atende(Value::Null).await;
    let l = p.paga(&[&a], 40_000, 0).await;
    assert_eq!(p.fecha(&p.mes(), &json!(20_000)).await.0.as_u16(), 200);
    let fechado = p.repasses(&p.mes()).await;
    let corpo =
        json!({ "versao": l["versao"], "motivo": "Cartão contestado", "pin": apoio::PIN, "forma": "pix" });
    p.certo(Financeiro, "POST", &format!("/caixa/{}/{caminho}", l["id"].as_str().unwrap()), corpo).await;
    let depois = p.repasses(&p.outro_mes()).await;
    assert_eq!(depois["total"], -20_000, "{caminho}");
    let ajuste = &depois["itens"][0]["ajustes"][0];
    assert_eq!(ajuste["sozinho"], true, "nasceu do pagamento, e não de alguém: {ajuste}");
    // A dívida continua na ficha, no lugar certo: a que foi cancelada se cobra, e a devolvida só se alguém quiser.
    let rota = format!("/balcao/paciente/{}", p.paciente());
    let v = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    let lista = if caminho == "cancelar" { "feitos" } else { "devolvidos" };
    assert_eq!(v[lista][0]["id"], a["id"], "{caminho}: {v}");
    let corpo = json!({ "id": novo_id(), "valor": 40_000, "forma": "pix", "feitos": [a["id"]] });
    p.certo(Financeiro, "POST", &rota, corpo).await;
    assert_eq!(p.repasses(&p.outro_mes()).await["total"], 0, "{caminho}: a parte nova cobre o ajuste");
    assert_eq!(p.repasses(&p.mes()).await, fechado, "o mês fechado não muda");
    let ajuste = json!({ "profissional_id": p.marina(), "mes": p.outro_mes(), "valor": 100, "motivo": "Plantão de sábado" });
    p.certo(Financeiro, "POST", "/repasses/ajustes", ajuste).await;
    let v = p.repasses(&p.outro_mes()).await;
    let a_mao =
        v["itens"][0]["ajustes"].as_array().unwrap().iter().find(|x| x["valor"] == 100).unwrap().clone();
    assert_eq!(a_mao["sozinho"], false);
}

/// O que voltou inteiro não espera pagamento no repasse de ninguém.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn devolvido_inteiro_sai_do_repasse(dono: PgPool) {
    let p = palco(dono).await;
    p.regra(Value::Null).await;
    let a = p.atende(Value::Null).await;
    let l = p.paga(&[&a], 40_000, 0).await;
    let corpo = json!({ "versao": l["versao"], "motivo": "Desistiu", "pin": apoio::PIN, "forma": "pix" });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/devolver", &l), corpo).await;
    let v = p.repasses(&p.mes()).await;
    assert_eq!((&v["itens"], &v["total"]), (&json!([]), &json!(0)), "{v}");
    let li = p
        .certo(Financeiro, "GET", &format!("/repasses/{}/linhas?mes={}", p.marina(), p.mes()), Value::Null)
        .await;
    assert_eq!(li["itens"], json!([]));
}

/// Pagou uma parte e o resto foi perdoado: o atendimento passa a valer o que entrou. Não espera mais nada no repasse, e o
/// balcão não cobra de novo. Desfazer o perdão volta a dívida.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_resto_perdoado_nao_se_cobra_mais(dono: PgPool) {
    let p = palco(dono).await;
    p.regra(Value::Null).await;
    let a = p.atende(Value::Null).await;
    let balcao = format!("/balcao/paciente/{}", p.paciente());
    let corpo = json!({ "id": novo_id(), "valor": 25_000, "forma": "pix", "feitos": [a["id"]] });
    p.certo(Financeiro, "POST", &balcao, corpo).await;
    let resto: Value = sqlx::query_scalar(
        "select to_jsonb(l) from lancamentos l where resto_de is not null and situacao = 'previsto'",
    )
    .fetch_one(&p.b.dono)
    .await
    .unwrap();
    assert_eq!(resto["valor"], 15_000);
    let perdoa = json!({ "versao": resto["versao"], "motivo": "Perdoado pela gerência" });
    p.b.vai_e_volta(Financeiro, "POST", &rota("/caixa/{}/cancelar", &resto), perdoa.clone()).await;
    let versao: i32 = sqlx::query_scalar("select versao from lancamentos where resto_de is not null")
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    p.certo(
        Financeiro,
        "POST",
        &rota("/caixa/{}/cancelar", &resto),
        com(perdoa, json!({ "versao": versao })),
    )
    .await;
    let v = p.repasses(&p.mes()).await;
    let i = &v["itens"][0];
    assert_eq!(
        (&i["repasse"], &i["nao_entrou"], &i["retido"]),
        (&json!(12_500), &json!(0), &json!(0)),
        "{i}"
    );
    let v = p.certo(Financeiro, "GET", &balcao, Value::Null).await;
    for k in ["abertas", "feitos", "devolvidos"] {
        assert_eq!(v[k], json!([]), "{k}");
    }
    assert_eq!(p.conta("select count(*) from producao where situacao = 'aguarda'").await, 0);
}
