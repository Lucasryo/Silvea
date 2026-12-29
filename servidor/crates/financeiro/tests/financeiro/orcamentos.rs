use nucleo::{
    Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::comum::{Palco, com, e, palco, rota};

impl Palco {
    fn pedido(&self) -> Value {
        json!({ "paciente_id": self.paciente(), "titulo": "Fisioterapia", "parcelas": 3,
            "itens": [{ "procedimento_id": self.consulta, "quantidade": 2, "preco": 1 },
                      { "descricao": "Palmilha", "preco": 20_001 }] })
    }
    async fn monta(&self, mais: Value) -> Value {
        self.certo(Recepcao, "POST", "/orcamentos", com(self.pedido(), mais)).await
    }
    async fn enviado(&self) -> Value {
        let o = self.monta(Value::Null).await;
        self.certo(Recepcao, "POST", &rota("/orcamentos/{}/enviar", &o), json!({ "versao": 1 })).await
    }
    async fn responde(&self, o: &Value, corpo: Value) -> Value {
        let corpo = com(json!({ "versao": o["versao"] }), corpo);
        self.certo(Recepcao, "POST", &rota("/orcamentos/{}/resposta", o), corpo).await
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_servidor_soma_e_o_preco_e_o_da_tabela(dono: PgPool) {
    let p = palco(dono).await;
    let id = novo_id();
    let corpo = json!({ "id": id, "desconto": 1, "total": 5 });
    let o = p.monta(corpo.clone()).await;
    assert_eq!((&o["total"], &o["a_pagar"]), (&json!(100_001), &json!(100_000)), "o preço mandado não vale");
    assert_eq!(o["valor_das_parcelas"], json!([33_334, 33_333, 33_333]));
    assert_eq!(o["itens"][0]["descricao"], "Consulta");
    assert_eq!(p.monta(corpo).await, o, "dois cliques, um orçamento");
    let r = rota("/orcamentos/{}", &o);
    assert_eq!(p.certo(Recepcao, "GET", &r, Value::Null).await, o);

    let menos = json!({ "versao": 1, "desconto": 0, "titulo": "Só consulta",
        "itens": [{ "procedimento_id": p.consulta }] });
    let m = p.certo(Recepcao, "PUT", &r, com(p.pedido(), menos.clone())).await;
    assert_eq!(
        (&m["total"], &m["versao"], m["itens"].as_array().unwrap().len()),
        (&json!(40_000), &json!(2), 1)
    );
    assert_eq!(p.erro(Recepcao, "PUT", &r, com(p.pedido(), menos)).await, e(409, "versao_antiga"));

    for (mais, codigo) in [
        (json!({ "desconto": 100_002 }), "desconto_maior"),
        (json!({ "itens": [] }), "itens_invalidos"),
        (json!({ "itens": [{ "descricao": "Sem preço" }] }), "itens_invalidos"),
        (json!({ "itens": [{ "descricao": "Barato", "preco": 2 }] }), "parcelas_demais"),
        (json!({ "parcelas": 25 }), "parcelas_demais"),
        (json!({ "valido_ate": "2020-01-01" }), "validade_vencida"),
    ] {
        assert_eq!(p.erro(Recepcao, "POST", "/orcamentos", com(p.pedido(), mais)).await, e(422, codigo));
    }
    let falso = json!({ "itens": [{ "procedimento_id": novo_id() }] });
    assert_eq!(p.erro(Recepcao, "POST", "/orcamentos", com(p.pedido(), falso)).await.0, 404);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn fechar_cria_as_parcelas_uma_vez_so(dono: PgPool) {
    let p = palco(dono).await;
    let o = p.enviado().await;
    assert_eq!((&o["situacao"], &o["chance"]), (&json!("enviado"), &json!(50)));
    assert!(o["mensagem"].as_str().unwrap().starts_with("Oi, Nair. Segue o orçamento: Fisioterapia."));
    let de_novo = p.certo(Recepcao, "POST", &rota("/orcamentos/{}/enviar", &o), json!({ "versao": 1 })).await;
    assert_eq!((&de_novo["versao"], &de_novo["mensagem"]), (&o["versao"], &o["mensagem"]));
    assert_eq!(p.conta("select count(*) from mensagens").await, 1);

    let pensa = p.responde(&o, json!({ "resposta": "pensando", "texto": "Fala com a filha" })).await;
    assert_eq!(pensa["contatos"][0]["texto"], "Fala com a filha");
    assert_eq!(pensa["chance_motivos"][0], json!({ "sinal": "+", "texto": "Marcou o dia da resposta" }));

    let corpo = json!({ "versao": pensa["versao"], "resposta": "fechou", "primeira_em": "2027-01-31" });
    let r = rota("/orcamentos/{}/resposta", &o);
    let (a, b) = tokio::join!(
        p.pede(Recepcao, "POST", &r, corpo.clone()),
        p.pede(Recepcao, "POST", &r, corpo.clone())
    );
    // Juntos, um vence e o outro ouve que a versão mudou, ou recebe o que o primeiro fez.
    assert!(a.0.is_success() || b.0.is_success());
    let f = p.certo(Recepcao, "POST", &r, corpo).await;
    assert_eq!((&f["situacao"], &f["chance"]), (&json!("fechado"), &Value::Null));
    assert_eq!(p.conta("select count(*) from lancamentos").await, 3);
    assert_eq!(
        p.conta("select sum(valor)::bigint from lancamentos where situacao = 'previsto'").await,
        100_001
    );
    assert_eq!(p.conta("select count(*) from orcamento_contatos").await, 2);
    let caixa = p.certo(Financeiro, "GET", "/caixa?de=2027-01-01&ate=2027-04-30", Value::Null).await;
    let vence: Vec<_> =
        caixa["itens"].as_array().unwrap().iter().map(|l| l["vence_em"].as_str().unwrap()).collect();
    assert_eq!(vence, ["2027-01-31", "2027-02-28", "2027-03-31"]);
    assert_eq!(
        p.erro(
            Recepcao,
            "PUT",
            &rota("/orcamentos/{}", &o),
            com(p.pedido(), json!({ "versao": f["versao"] }))
        )
        .await,
        e(409, "passo_invalido")
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desconto_grande_pede_pin_de_quem_pode(dono: PgPool) {
    let p = palco(dono).await;
    let o = p.monta(json!({ "desconto": 10_000 })).await;
    assert_eq!(o["aprovacao"], Value::Null, "até 10% qualquer pessoa dá");
    let o = p.monta(json!({ "desconto": 10_001 })).await;
    let quem: Vec<_> =
        o["aprovacao"]["quem"].as_array().unwrap().iter().map(|q| q["nome"].as_str().unwrap()).collect();
    assert_eq!(quem, ["Financeiro", "Gerencia"]);
    let r = rota("/orcamentos/{}/enviar", &o);
    let gente = &p.b.casas[0].pessoas;
    let pin = |id, pin: &str| json!({ "versao": 1, "aprovado_por": id, "aprovado_por_pin": pin });
    assert_eq!(p.erro(Recepcao, "POST", &r, json!({ "versao": 1 })).await, e(422, "falta_aprovacao"));
    let proprio = json!({ "versao": 1, "aprovado_por_pin": apoio::PIN });
    assert_eq!(p.erro(Recepcao, "POST", &r, proprio).await.0, 403, "o próprio PIN não serve");
    assert_eq!(p.erro(Recepcao, "POST", &r, pin(gente[&Profissional].id, apoio::PIN)).await.0, 403);
    let de_fora = p.b.casas[1].pessoas[&Gerencia].id;
    assert_eq!(
        p.erro(Recepcao, "POST", &r, pin(de_fora, apoio::PIN)).await.0,
        403,
        "gerência de outra clínica"
    );
    assert_eq!(p.erro(Recepcao, "POST", &r, pin(gente[&Gerencia].id, "1111")).await, e(422, "pin_errado"));
    let v = p.certo(Recepcao, "POST", &r, pin(gente[&Gerencia].id, apoio::PIN)).await;
    assert_eq!((&v["situacao"], &v["aprovacao"]), (&json!("enviado"), &Value::Null));
    assert_eq!(p.conta("select count(*) from orcamentos where desconto_aprovado_por is not null").await, 1);
    // Aprovou, e o papel e a mensagem saem. A conta mudou, e a aprovação cai.
    let o = p.monta(json!({ "desconto": 10_001 })).await;
    let (r, papel) = (rota("/orcamentos/{}/aprovar", &o), rota("/orcamentos/{}/papel", &o));
    assert_eq!((&o["mensagem"], &o["aprovacao"]["so_quem_montou"]), (&Value::Null, &json!(false)));
    let (st, t) = p.b.papel(0, Recepcao, &papel).await;
    assert!(st == 409 && t.contains("falta_aprovacao"), "{st} {t}");
    p.barrados(&[Profissional, Enfermagem], "POST", &r, pin(gente[&Gerencia].id, apoio::PIN)).await;
    p.vizinho("POST", &r, pin(de_fora, apoio::PIN)).await;
    assert_eq!(p.erro(Recepcao, "POST", &r, json!({ "versao": 1 })).await, e(422, "falta_aprovacao"));
    p.b.vai_e_volta(Recepcao, "POST", &r, pin(gente[&Gerencia].id, apoio::PIN)).await;
    let versao = p.certo(Recepcao, "GET", &rota("/orcamentos/{}", &o), Value::Null).await["versao"].clone();
    let aprova = com(pin(gente[&Gerencia].id, apoio::PIN), json!({ "versao": versao }));
    let v = p.certo(Recepcao, "POST", &r, aprova).await;
    assert_eq!((&v["situacao"], &v["aprovacao"]), (&json!("rascunho"), &Value::Null));
    assert!(v["mensagem"].as_str().unwrap().contains("Fisioterapia"));
    assert_eq!(p.b.papel(0, Recepcao, &papel).await.0, 200);
    let muda = com(p.pedido(), json!({ "versao": v["versao"], "desconto": 20_000 }));
    let v = p.certo(Recepcao, "PUT", &rota("/orcamentos/{}", &o), muda).await;
    assert_eq!(v["aprovacao"]["desconto_livre"], 1_000);
    assert_eq!(p.b.papel(0, Recepcao, &papel).await.0, 409);

    // A clínica mudou o limite para 5%.
    p.sql("insert into ajustes (clinica_id, chave, valor) select id, 'desconto_livre', '500' from clinicas where slug = 'lumiar'").await;
    let o = p.monta(json!({ "desconto": 5001 })).await;
    assert_eq!(o["aprovacao"]["desconto_livre"], 500);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quadro_separa_e_soma(dono: PgPool) {
    let p = palco(dono).await;
    let hoje = p.hoje.to_string();
    let a = p.enviado().await;
    let b = p.enviado().await;
    let c = p.enviado().await;
    let d = p.enviado().await;
    p.monta(Value::Null).await;
    p.responde(&a, json!({ "resposta": "sem_resposta", "chamar_em": hoje })).await;
    p.responde(&c, json!({ "resposta": "fechou" })).await;
    let r = rota("/orcamentos/{}/resposta", &d);
    assert_eq!(
        p.erro(Recepcao, "POST", &r, json!({ "versao": 2, "resposta": "recusou" })).await,
        e(422, "falta_motivo")
    );
    let ontem = p.hoje.previous_day().unwrap().to_string();
    let atras = json!({ "versao": 2, "resposta": "pensando", "chamar_em": ontem });
    assert_eq!(p.erro(Recepcao, "POST", &r, atras).await, e(422, "dia_invalido"));
    p.responde(&d, json!({ "resposta": "recusou", "texto": "Preço" })).await;
    let q = p.certo(Recepcao, "GET", "/orcamentos/quadro", Value::Null).await;
    for (coluna, esperado) in [("hoje", &a), ("adiante", &b), ("fecharam", &c), ("recusaram", &d)] {
        assert_eq!(q[coluna].as_array().unwrap().len(), 1, "{coluna}");
        assert_eq!((&q[coluna][0]["id"], &q["somas"][coluna]["valor"]), (&esperado["id"], &json!(100_001)));
    }
    assert_eq!(q["recusaram"][0]["motivo"], "Preço");
    assert_eq!(q["somas"]["adiante"]["esperado"], 50_000);

    // Quem recusou e mudou de ideia fecha sem outro orçamento.
    let volta = p.responde(&q["recusaram"][0], json!({ "resposta": "fechou" })).await;
    assert_eq!((&volta["situacao"], &volta["motivo"]), (&json!("fechado"), &Value::Null));

    let l = p.certo(Recepcao, "GET", "/orcamentos?situacao=rascunho", Value::Null).await;
    assert_eq!(l["itens"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lista_pagina_sem_repetir(dono: PgPool) {
    let p = palco(dono).await;
    for _ in 0..53 {
        p.monta(Value::Null).await;
    }
    let um = p.certo(Recepcao, "GET", "/orcamentos", Value::Null).await;
    assert_eq!(um["itens"].as_array().unwrap().len(), 50);
    let dois = p
        .certo(
            Recepcao,
            "GET",
            &format!("/orcamentos?cursor={}", um["cursor"].as_str().unwrap()),
            Value::Null,
        )
        .await;
    assert_eq!((dois["itens"].as_array().unwrap().len(), &dois["cursor"]), (3, &Value::Null));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn orcamento_tem_dono(dono: PgPool) {
    let p = palco(dono).await;
    let o = p.enviado().await;
    let um = rota("/orcamentos/{}", &o);
    let (envia, resposta) = (format!("{um}/enviar"), format!("{um}/resposta"));
    let fechou = json!({ "versao": 2, "resposta": "fechou" });
    let muda = com(p.pedido(), json!({ "versao": 2 }));
    for (metodo, r, corpo) in [
        ("GET", "/orcamentos", Value::Null),
        ("GET", "/orcamentos/quadro", Value::Null),
        ("GET", um.as_str(), Value::Null),
        ("POST", "/orcamentos", p.pedido()),
        ("PUT", &um, muda),
        ("POST", &envia, json!({ "versao": 2 })),
        ("POST", &resposta, fechou),
    ] {
        p.barrados(&[Profissional, Enfermagem], metodo, r, corpo.clone()).await;
        if r == "/orcamentos/quadro" || (metodo, r) == ("GET", "/orcamentos") {
            let (_, dele) = p.b.pede(1, Gerencia, metodo, r, None).await;
            assert!(dele["itens"].as_array().or(dele["adiante"].as_array()).unwrap().is_empty());
        } else {
            p.vizinho(metodo, r, corpo).await;
        }
    }
    assert_eq!(p.conta("select count(*) from lancamentos").await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn orcamento_no_papel(dono: PgPool) {
    let p = palco(dono).await;
    let o = p.monta(Value::Null).await;
    let r = rota("/orcamentos/{}/papel", &o);
    let (st, t) = p.b.papel(0, Recepcao, &r).await;
    assert_eq!(st, 200, "{t}");
    for tem in [
        "Nair Coelho",
        "Fisioterapia",
        "Palmilha",
        "R$ 200,01",
        "R$ 1.000,01",
        "3 vezes",
        "Impresso para conferir",
    ] {
        assert!(t.contains(tem), "falta {tem}: {t}");
    }
    let env = json!({ "versao": 1 });
    p.certo(Recepcao, "POST", &rota("/orcamentos/{}/enviar", &o), env).await;
    let (st, t) = p.b.papel(0, Recepcao, &r).await;
    assert!(st == 200 && !t.contains("Impresso para conferir"), "{t}");
    assert_eq!(p.b.impressos(0, "orcamento").await, 2);
    p.barrados(&[Enfermagem], "GET", &r, Value::Null).await;
    p.b.papel_do_vizinho(&r).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_orcamento_usa_o_preco_de_quem_vai_fazer(dono: PgPool) {
    let p = palco(dono).await;
    sqlx::query(
        "with t as (insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco, procedimento_id) \
           values ($1, $2, 'Consulta', 30, 40000, $3) returning clinica_id, id) \
         insert into profissional_tipos (clinica_id, profissional_id, tipo_id, preco) \
           select clinica_id, x.p, id, x.preco from t, (values ($4::uuid, null::bigint), ($5, 52000)) x(p, preco)",
    )
    .bind(p.b.casas[0].id)
    .bind(novo_id())
    .bind(p.consulta)
    .bind(p.marina())
    .bind(p.davi)
    .execute(&p.b.dono)
    .await
    .unwrap();
    let so = json!({ "itens": [{ "procedimento_id": p.consulta }] });
    let o = p.monta(so.clone()).await;
    assert_eq!(o["total"], 40_000, "sem dizer quem, o da tabela");
    let com_ele = com(p.pedido(), com(so, json!({ "versao": 1, "profissional_id": p.davi })));
    let r = rota("/orcamentos/{}", &o);
    assert_eq!(p.certo(Recepcao, "PUT", &r, com_ele.clone()).await["total"], 52_000);
    let com_ela = com(com_ele, json!({ "versao": 2, "profissional_id": p.marina() }));
    assert_eq!(
        p.certo(Recepcao, "PUT", &r, com_ela).await["total"],
        40_000,
        "quem não tem preço próprio segue a tabela"
    );
}

/// Havendo outra pessoa que aprova, quem montou não aprova o próprio desconto. Sozinha, aprova, e fica escrito.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_desconto_e_aprovado_por_outra_pessoa(dono: PgPool) {
    let p = palco(dono).await;
    let pedido = com(p.pedido(), json!({ "desconto": 30_000 }));
    let o = p.certo(Gerencia, "POST", "/orcamentos", pedido.clone()).await;
    let quem: Vec<_> = o["aprovacao"]["quem"].as_array().unwrap().iter().map(|q| &q["nome"]).collect();
    assert_eq!(quem, ["Financeiro"]);
    let pin = json!({ "versao": 1, "aprovado_por_pin": apoio::PIN });
    for passo in ["aprovar", "enviar"] {
        let r = rota("/orcamentos/{}/", &o) + passo;
        assert_eq!(p.erro(Gerencia, "POST", &r, pin.clone()).await, e(409, "quem_montou_nao_aprova"));
    }
    p.vizinho("POST", &rota("/orcamentos/{}/aprovar", &o), pin.clone()).await;
    p.barrados(&[Enfermagem], "POST", &rota("/orcamentos/{}/aprovar", &o), pin.clone()).await;
    p.certo(Financeiro, "POST", &rota("/orcamentos/{}/aprovar", &o), pin.clone()).await;

    // Sem mais ninguém que aprove, a mesma pessoa aprova.
    p.sql("update usuarios set ativo = false where cargo = 'Financeiro'").await;
    let o = p.certo(Gerencia, "POST", "/orcamentos", pedido).await;
    assert_eq!(o["aprovacao"]["so_quem_montou"], true);
    p.certo(Gerencia, "POST", &rota("/orcamentos/{}/aprovar", &o), pin).await;
    assert_eq!(p.conta("select count(*) from auditoria where detalhe ->> 'quem_montou' = 'true'").await, 1);
}

/// Quem diz que já mandou não deixa a mensagem na fila de outra pessoa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ja_mandei_nao_deixa_mensagem_por_mandar(dono: PgPool) {
    let p = palco(dono).await;
    let o = p.monta(Value::Null).await;
    assert!(o["mensagem"].is_string(), "a mensagem se copia antes de dizer que mandou");
    let r = rota("/orcamentos/{}/enviar", &o);
    p.certo(Recepcao, "POST", &r, json!({ "versao": 1, "como": "mandei" })).await;
    assert_eq!(
        p.conta("select count(*) from mensagens where situacao = 'enviada' and enviada_em is not null").await,
        1
    );
    let o = p.monta(Value::Null).await;
    p.certo(Recepcao, "POST", &rota("/orcamentos/{}/enviar", &o), json!({ "versao": 1, "como": "celular" }))
        .await;
    assert_eq!(p.conta("select count(*) from mensagens").await, 1);
}
