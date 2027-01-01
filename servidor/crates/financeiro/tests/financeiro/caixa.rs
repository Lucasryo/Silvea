use nucleo::{
    Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::comum::{Palco, com, e, palco, rota};

impl Palco {
    fn conta_de_luz(&self) -> Value {
        json!({ "tipo": "saida", "descricao": "Conta de luz", "categoria": "contas", "valor": 10_000,
            "vence_em": self.hoje.to_string() })
    }
    async fn lanca(&self, mais: Value) -> Value {
        self.certo(Financeiro, "POST", "/caixa", com(self.conta_de_luz(), mais)).await
    }
    async fn caixa_de_hoje(&self) -> Value {
        self.certo(Financeiro, "GET", &format!("/caixa?de={0}&ate={0}", self.hoje), Value::Null).await
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn previsto_confirmado_e_cancelado(dono: PgPool) {
    let p = palco(dono).await;
    let corpo =
        json!({ "id": novo_id(), "tipo": "entrada", "descricao": "Pacote", "parcelas": 3, "valor": 10_000 });
    let tres = p.lanca(corpo.clone()).await;
    let valores: Vec<_> =
        tres["itens"].as_array().unwrap().iter().map(|l| l["valor"].as_i64().unwrap()).collect();
    assert_eq!(valores, [3334, 3333, 3333]);
    assert_eq!(p.lanca(corpo).await, tres, "dois cliques, três parcelas");
    assert_eq!(p.conta("select count(*) from lancamentos").await, 3);

    let l = &tres["itens"][0];
    let r = rota("/caixa/{}/confirmar", l);
    let paga = json!({ "versao": 1, "forma": "credito", "taxa": 100 });
    let (a, b) = tokio::join!(
        p.pede(Financeiro, "POST", &r, paga.clone()),
        p.pede(Financeiro, "POST", &r, paga.clone())
    );
    assert_eq!((a.0.as_u16(), b.0.as_u16()), (200, 200), "dois cliques juntos: {} {}", a.1, b.1);
    assert_eq!((&a.1, &a.1["situacao"]), (&b.1, &json!("confirmado")));
    assert_eq!(p.conta("select count(*) from auditoria where acao = 'confirmou'").await, 1);
    assert_eq!(p.erro(Gerencia, "POST", &r, paga).await, e(409, "versao_antiga"), "outra pessoa não repete");
    let outra = json!({ "versao": 2, "forma": "pix" });
    assert_eq!(p.erro(Financeiro, "POST", &r, outra).await, e(409, "passo_invalido"));
    let r2 = rota("/caixa/{}/confirmar", &tres["itens"][1]);
    let cara = json!({ "versao": 1, "forma": "pix", "taxa": 3334 });
    assert_eq!(p.erro(Financeiro, "POST", &r2, cara).await, e(422, "taxa_maior"));

    p.lanca(Value::Null).await;
    let c = p.caixa_de_hoje().await;
    assert_eq!(
        c["somas"],
        json!({ "entrou": 3334, "saiu": 0, "a_entrar": 0, "a_sair": 10_000, "taxas": 100 })
    );
    assert_eq!(c["itens"].as_array().unwrap().len(), 2);

    // Cancelar o que já entrou pede motivo e PIN. Previsto pede só o motivo.
    let r = rota("/caixa/{}/cancelar", l);
    for (corpo, erro) in [
        (json!({ "versao": 2 }), "falta_motivo"),
        (json!({ "versao": 2, "motivo": "Lançado em dobro" }), "falta_pin"),
        (json!({ "versao": 2, "motivo": "Lançado em dobro", "pin": "0000" }), "pin_errado"),
    ] {
        assert_eq!(p.erro(Financeiro, "POST", &r, corpo).await, e(422, erro));
    }
    let certo = json!({ "versao": 2, "motivo": "Lançado em dobro", "pin": apoio::PIN });
    let x = p.certo(Financeiro, "POST", &r, certo.clone()).await;
    assert_eq!((&x["situacao"], &x["cancelado_motivo"]), (&json!("cancelado"), &json!("Lançado em dobro")));
    assert_eq!(p.certo(Financeiro, "POST", &r, certo).await, x);
    assert_eq!(p.caixa_de_hoje().await["somas"]["entrou"], 0);
    let r2 = rota("/caixa/{}/cancelar", &tres["itens"][1]);
    p.certo(Financeiro, "POST", &r2, json!({ "versao": 1, "motivo": "Desistiu do pacote" })).await;
    // Nem por fora se mexe no que está fechado.
    let forca =
        sqlx::query("update lancamentos set valor = 1 where situacao = 'cancelado'").execute(&p.b.dono).await;
    assert!(forca.is_err());
}

/// Às onze e meia da noite já é amanhã em Greenwich. O dinheiro é do dia da clínica, e do mês dela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_dia_do_caixa_e_o_da_clinica_tarde_da_noite(dono: PgPool) {
    apoio::poe_relogio(&dono).await;
    let p = palco(dono).await;
    let entrou = async |dia: &str| {
        let c = p.certo(Financeiro, "GET", &format!("/caixa?de={dia}&ate={dia}"), Value::Null).await;
        c["somas"]["entrou"].as_i64().unwrap()
    };
    let recebe = async || {
        let c = json!({ "tipo": "entrada", "descricao": "Consulta", "vence_em": "2027-01-31" });
        let l = p.lanca(c).await["itens"][0].clone();
        let c = json!({ "versao": l["versao"], "forma": "pix" });
        p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &l), c).await["dia"].clone()
    };
    p.b.acerta("2027-01-31 23:30").await;
    assert_eq!(recebe().await, "2027-01-31");
    assert_eq!((entrou("2027-01-31").await, entrou("2027-02-01").await), (10_000, 0));

    // Meia hora depois da meia-noite em Brasília, em Manaus ainda são onze e meia do dia 31.
    let casa = p.b.casas[0].id;
    p.sql("update clinicas set fuso = 'America/Manaus' where slug = 'lumiar'").await;
    p.b.app.esquece(casa).await;
    p.b.acerta("2027-02-01 00:30").await;
    assert_eq!(recebe().await, "2027-01-31");
    assert_eq!((entrou("2027-01-31").await, entrou("2027-02-01").await), (20_000, 0));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_ja_foi_pago_entra_confirmado_num_pedido_so(dono: PgPool) {
    let p = palco(dono).await;
    let luz = json!({ "id": novo_id(), "pago": true, "forma": "pix" });
    let v = p.lanca(luz.clone()).await;
    let l = &v["itens"][0];
    assert_eq!(
        (&l["situacao"], &l["forma"], &l["dia"]),
        (&json!("confirmado"), &json!("pix"), &json!(p.hoje.to_string()))
    );
    assert_eq!(p.lanca(luz).await, v, "dois cliques, uma conta paga");
    assert_eq!(p.caixa_de_hoje().await["somas"]["saiu"], 10_000);
    assert_eq!(p.conta("select count(*) from auditoria where acao = 'lancou'").await, 1);
    assert_eq!(p.conta("select count(*) from auditoria where acao = 'confirmou'").await, 1);

    // Sem a forma, ou parcelado, não dá para dizer que já foi.
    for falta in [json!({ "pago": true }), json!({ "pago": true, "forma": "pix", "parcelas": 2 })] {
        let corpo = com(p.conta_de_luz(), falta);
        assert_eq!(p.erro(Financeiro, "POST", "/caixa", corpo).await, e(422, "pago_sem_forma"));
    }
    let corpo = com(p.conta_de_luz(), json!({ "pago": true, "forma": "pix" }));
    assert_eq!(p.pede(Recepcao, "POST", "/caixa", corpo).await.0.as_u16(), 403);
    assert_eq!(p.conta("select count(*) from lancamentos").await, 1);

    // Um passo só, com o peso de quem confirma dinheiro: desfez, a conta sai do caixa.
    let passo = p.b.passo(0).await;
    let previa = p.certo(Financeiro, "GET", &format!("/passos/{passo}/desfazer"), Value::Null).await;
    assert_eq!(previa["pede"]["pin"], true, "{previa}");
    let (st, r) = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert_eq!(st.as_u16(), 200, "{r}");
    assert_eq!(p.conta("select count(*) from lancamentos where situacao = 'confirmado'").await, 0);
    assert_eq!(p.caixa_de_hoje().await["somas"]["saiu"], 0);
}

/// A conta de luz veio com outro valor: confirma-se o que saiu, sem cancelar nem lançar de novo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_conta_da_clinica_se_paga_no_valor_que_veio(dono: PgPool) {
    let p = palco(dono).await;
    let v = p.lanca(json!({ "parcelas": 2, "valor": 20_000 })).await;
    let conta = rota("/caixa/{}/confirmar", &v["itens"][0]);
    let paga = json!({ "versao": 1, "forma": "pix", "valor": 11_790 });
    p.vizinho("POST", &conta, paga.clone()).await;
    p.barrados(&[Recepcao], "POST", &conta, paga.clone()).await;
    let l = p.certo(Financeiro, "POST", &conta, paga.clone()).await;
    assert_eq!(
        (&l["situacao"], &l["valor"], &l["falta"]),
        (&json!("confirmado"), &json!(11_790), &Value::Null)
    );
    let outra = p.certo(Financeiro, "POST", &conta, paga).await;
    assert_eq!(outra["versao"], l["versao"], "dois cliques, um pagamento");
    assert_eq!(p.caixa_de_hoje().await["somas"]["saiu"], 11_790);
    assert_eq!(
        p.conta("select valor from lancamentos where parcela = 2").await,
        10_000,
        "o mês que vem não muda"
    );

    // Desfez: volta a esperar com o valor que estava previsto.
    let previsto = "select valor from lancamentos where parcela = 1 and situacao = 'previsto'";
    let passo = p.b.passo(0).await;
    let previa =
        p.certo(Financeiro, "GET", &format!("/passos/{passo}/desfazer"), Value::Null).await.to_string();
    assert!(previa.contains("com R$ 100,00 a pagar"), "a prévia diz o valor que volta: {previa}");
    let (st, r) = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert_eq!(st.as_u16(), 200, "{r}");
    assert_eq!(p.conta(previsto).await, 10_000);
    let (st, r) = p.b.volta(0, Financeiro, passo, "refazer").await;
    assert_eq!(st.as_u16(), 200, "{r}");
    assert_eq!(p.caixa_de_hoje().await["somas"]["saiu"], 11_790, "refez: pago pelo que saiu");

    // Veio menor, e a forma já estava dita desde que a conta nasceu: volta igual.
    let v2 = p.lanca(json!({ "valor": 10_000, "forma": "boleto" })).await;
    let menor = json!({ "versao": 1, "forma": "pix", "valor": 9_000 });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &v2["itens"][0]), menor).await;
    let passo = p.b.passo(0).await;
    let previa =
        p.certo(Financeiro, "GET", &format!("/passos/{passo}/desfazer"), Value::Null).await.to_string();
    assert!(previa.contains("com R$ 100,00 a pagar"), "{previa}");
    let (st, r) = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert_eq!(st.as_u16(), 200, "{r}");
    assert_eq!(p.conta(previsto).await, 10_000);

    // O repasse tem conta feita em outro lugar, e só se paga inteiro.
    p.sql("update lancamentos set categoria = 'repasses' where parcela = 2").await;
    let errado = json!({ "versao": 1, "forma": "pix", "valor": 5 });
    let r = rota("/caixa/{}/confirmar", &v["itens"][1]);
    assert_eq!(p.erro(Financeiro, "POST", &r, errado).await, e(409, "conta_inteira"));
}

/// O aluguel que a clínica deixou de ter: esta e as próximas saem juntas, e a conta parecida ao lado fica.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cancelar_esta_e_as_proximas(dono: PgPool) {
    let p = palco(dono).await;
    let v = p.lanca(json!({ "parcelas": 4, "valor": 40_000 })).await;
    let outra = p.lanca(json!({ "parcelas": 4, "valor": 40_000 })).await;
    let segunda = rota("/caixa/{}/cancelar", &v["itens"][1]);
    let c = json!({ "versao": 1, "motivo": "Mudamos de casa", "seguintes": true });
    p.vizinho("POST", &segunda, c.clone()).await;
    p.barrados(&[Recepcao], "POST", &segunda, c.clone()).await;
    p.certo(Financeiro, "POST", &segunda, c.clone()).await;
    p.certo(Financeiro, "POST", &segunda, c).await;
    let canceladas = "select count(*) from lancamentos where situacao = 'cancelado'";
    assert_eq!(p.conta(canceladas).await, 3, "a primeira fica");
    assert_eq!(p.conta("select count(*) from auditoria where acao = 'cancelou'").await, 3);
    assert_eq!(p.conta("select min(parcela)::bigint from lancamentos where situacao = 'cancelado'").await, 2);

    // Um passo só: desfez, as três voltam.
    let passo = p.b.passo(0).await;
    let previa =
        p.certo(Financeiro, "GET", &format!("/passos/{passo}/desfazer"), Value::Null).await.to_string();
    for diz in ["São 3 parcelas, R$ 300,00 no total", "parcela 2 de 4", "parcela 4 de 4"] {
        assert!(previa.contains(diz), "{diz}: {previa}");
    }
    let (st, r) = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert_eq!(st.as_u16(), 200, "{r}");
    assert_eq!(p.conta(canceladas).await, 0);

    // Da primeira em diante, e sem pedir, só ela.
    let so = json!({ "versao": 1, "motivo": "Mudamos de casa" });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/cancelar", &outra["itens"][3]), so).await;
    let todas = json!({ "versao": 1, "motivo": "Mudamos de casa", "seguintes": true });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/cancelar", &outra["itens"][0]), todas).await;
    assert_eq!(p.conta(canceladas).await, 4);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn caixa_confere_o_pedido_e_pagina(dono: PgPool) {
    let p = palco(dono).await;
    for (mais, erro) in [
        (json!({ "valor": 0 }), "valor_invalido"),
        (json!({ "valor": 2, "parcelas": 3 }), "parcelas_demais"),
        (json!({ "tipo": "troca" }), "tipo_invalido"),
        (json!({ "forma": "cheque" }), "forma_invalida"),
        (json!({ "producao": [novo_id()] }), "producao_invalida"),
    ] {
        assert_eq!(p.erro(Financeiro, "POST", "/caixa", com(p.conta_de_luz(), mais)).await, e(422, erro));
    }
    assert_eq!(
        p.erro(Financeiro, "GET", "/caixa?de=2026-01-01&ate=2028-01-01", Value::Null).await,
        e(422, "periodo_invalido")
    );
    p.sql("insert into lancamentos (clinica_id, id, tipo, descricao, valor, vence_em, dia, criado_por) \
           select c.id, gen_random_uuid(), 'entrada', 'Item ' || n, 1, '2026-05-01'::date + n % 7, '2026-05-01'::date + n % 7, \
             (select u.id from usuarios u where u.clinica_id = c.id limit 1) \
           from clinicas c, generate_series(1, 150) n where c.slug = 'lumiar'").await;
    let r = "/caixa?de=2026-05-01&ate=2026-05-31";
    let um = p.certo(Financeiro, "GET", r, Value::Null).await;
    let dois = p
        .certo(Financeiro, "GET", &format!("{r}&cursor={}", um["cursor"].as_str().unwrap()), Value::Null)
        .await;
    let mut ids: Vec<_> = [&um, &dois]
        .iter()
        .flat_map(|l| l["itens"].as_array().unwrap())
        .map(|l| l["id"].to_string())
        .collect();
    assert_eq!((ids.len(), &dois["cursor"], &um["somas"]["a_entrar"]), (150, &Value::Null, &json!(150)));
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 150);
    // A tela do caixa pede o mês inteiro de uma vez: as mesmas linhas, na mesma ordem. Pedido torto não estoura.
    let inteiro = p.certo(Financeiro, "GET", &format!("{r}&limite=3000"), Value::Null).await;
    let em_partes: Vec<_> =
        [&um, &dois].iter().flat_map(|l| l["itens"].as_array().unwrap()).cloned().collect();
    assert_eq!((&inteiro["itens"], &inteiro["cursor"]), (&json!(em_partes), &Value::Null));
    assert_eq!(inteiro["somas"], um["somas"]);
    for (limite, vem) in [(0, 1), (40, 40), (65_535, 150)] {
        let v = p.certo(Financeiro, "GET", &format!("{r}&limite={limite}"), Value::Null).await;
        assert_eq!(v["itens"].as_array().unwrap().len(), vem, "limite {limite}");
    }
    assert_eq!(um["itens"][0]["atrasado"], true);
    let conta = "/caixa/maiores?de=2026-05-01&ate=2026-05-31&tipo=entrada&situacao=previsto";
    let m = p.certo(Financeiro, "GET", conta, Value::Null).await;
    assert_eq!(
        (&m["quantos"], &m["soma"], m["itens"].as_array().unwrap().len()),
        (&json!(150), &json!(150), 5)
    );
    assert_eq!(p.erro(Recepcao, "GET", conta, Value::Null).await, e(403, "sem_acesso"));
    let torta = conta.replace("previsto", "tudo");
    assert_eq!(p.erro(Financeiro, "GET", &torta, Value::Null).await, e(422, "pedido_invalido"));
    let vizinha = p.b.pede(1, Financeiro, "GET", conta, None).await.1;
    assert_eq!(vizinha["quantos"], json!(0), "a vizinha não conta o dinheiro daqui");
    let de_um = p.certo(Financeiro, "GET", &format!("{r}&paciente_id={}", novo_id()), Value::Null).await;
    assert_eq!((&de_um["itens"], &de_um["somas"]["a_entrar"]), (&json!([]), &json!(0)));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn caixa_tem_dono(dono: PgPool) {
    let p = palco(dono).await;
    let l = p.lanca(Value::Null).await["itens"][0].clone();
    let fora = [Recepcao, Profissional, Enfermagem];
    let hoje = format!("/caixa?de={0}&ate={0}", p.hoje);
    p.barrados(&fora, "GET", &hoje, Value::Null).await;
    p.barrados(&fora, "POST", "/caixa", p.conta_de_luz()).await;
    let confirma = json!({ "versao": 1, "forma": "pix" });
    let cancela = json!({ "versao": 1, "motivo": "Não é nossa" });
    for (r, corpo) in [("/caixa/{}/confirmar", confirma), ("/caixa/{}/cancelar", cancela)] {
        p.barrados(&fora, "POST", &rota(r, &l), corpo.clone()).await;
        p.vizinho("POST", &rota(r, &l), corpo).await;
    }
    let (_, dele) = p.b.pede(1, Gerencia, "GET", &hoje, None).await;
    assert_eq!((&dele["itens"], &dele["somas"]["a_sair"]), (&json!([]), &json!(0)));
    let emprestado = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 1, "vence_em": "2026-12-01",
        "paciente_id": p.paciente() });
    p.vizinho("POST", "/caixa", emprestado).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn atendimento_so_conta_quando_o_pagamento_entra(dono: PgPool) {
    let p = palco(dono).await;
    let id = novo_id();
    let a = p.atende(json!({ "id": id })).await;
    assert_eq!(
        (&a["valor"], &a["situacao"], &a["mes"]),
        (&json!(40_000), &json!("aguarda"), &json!(p.mes()))
    );
    assert_eq!(p.atende(json!({ "id": id })).await, a);
    let b = p.atende(json!({ "valor": 20_000, "desconto": 500, "desconto_nome": "Material" })).await;

    // O pagamento precisa cobrir os dois.
    let entrada = json!({ "tipo": "entrada", "descricao": "Duas consultas", "valor": 59_999,
        "vence_em": p.hoje.to_string(), "producao": [a["id"], b["id"]] });
    assert_eq!(p.erro(Financeiro, "POST", "/caixa", entrada).await, e(409, "pagamento_menor"));
    let l = p.paga(&[&a, &b], 60_000, 901).await;
    let lidas: Vec<(String, i64)> = sqlx::query_as("select situacao, taxa from producao order by valor desc")
        .fetch_all(&p.b.dono)
        .await
        .unwrap();
    assert!(lidas.iter().all(|l| l.0 == "recebido"));
    assert_eq!(lidas.iter().map(|l| l.1).sum::<i64>(), 901, "a taxa inteira se divide, sem sobrar centavo");

    let r = rota("/producao/{}", &a);
    let versao = p.conta("select versao::bigint from producao where valor = 40000").await;
    let troca = json!({ "versao": versao, "valor": 30_000 });
    assert_eq!(p.erro(Financeiro, "PATCH", &r, troca).await, e(409, "ja_recebido"));
    p.barrados(&[Recepcao], "PATCH", &r, json!({ "versao": versao, "desconto": 100 })).await;
    let d = p
        .certo(
            Financeiro,
            "PATCH",
            &r,
            json!({ "versao": versao, "desconto": 1200, "desconto_nome": "Luvas" }),
        )
        .await;
    assert_eq!((&d["desconto"], &d["situacao"]), (&json!(1200), &json!("recebido")));

    let mais = p.atende(json!({ "valor": 1 })).await;
    let liga = json!({ "versao": 1, "lancamento_id": l["id"] });
    assert_eq!(
        p.erro(Financeiro, "PATCH", &rota("/producao/{}", &mais), liga).await,
        e(409, "pagamento_menor")
    );

    // Cancelou o pagamento: as duas voltam a esperar, soltas dele.
    let cancela = json!({ "versao": 2, "motivo": "Cartão contestado", "pin": apoio::PIN });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/cancelar", &l), cancela).await;
    assert_eq!(
        p.conta(
            "select count(*) from producao where situacao = 'aguarda' and lancamento_id is null and taxa = 0"
        )
        .await,
        3
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn producao_tem_dono_e_glosa_tem_motivo(dono: PgPool) {
    let p = palco(dono).await;
    let corpo = json!({ "profissional_id": p.marina(), "paciente_id": p.paciente(), "procedimento_id": p.consulta,
        "convenio_id": p.cedro });
    p.barrados(&[Profissional, Enfermagem], "POST", "/producao", corpo.clone()).await;
    p.vizinho("POST", "/producao", corpo.clone()).await;
    let a = p.certo(Recepcao, "POST", "/producao", corpo.clone()).await;
    let r = rota("/producao/{}", &a);
    p.vizinho("PATCH", &r, json!({ "versao": 1, "valor": 1 })).await;
    p.barrados(&[Profissional], "PATCH", &r, json!({ "versao": 1, "valor": 1 })).await;
    let glosa = json!({ "versao": 1, "situacao": "glosa", "explicacao": "O convênio recusou a guia" });
    p.barrados(&[Recepcao], "PATCH", &r, glosa.clone()).await;
    assert_eq!(
        p.erro(Gerencia, "PATCH", &r, json!({ "versao": 1, "situacao": "glosa" })).await,
        e(422, "falta_motivo")
    );
    let recebido = json!({ "versao": 1, "situacao": "recebido" });
    assert_eq!(p.erro(Gerencia, "PATCH", &r, recebido).await, e(422, "situacao_invalida"));
    let g = p.certo(Gerencia, "PATCH", &r, glosa).await;
    assert_eq!((&g["situacao"], &g["explicacao"]), (&json!("glosa"), &json!("O convênio recusou a guia")));
    assert_eq!(
        p.erro(Recepcao, "PATCH", &r, json!({ "versao": 1, "valor": 1 })).await,
        e(409, "versao_antiga")
    );
    let demais = json!({ "versao": 2, "desconto": 40_001 });
    assert_eq!(p.erro(Gerencia, "PATCH", &r, demais).await, e(422, "desconto_maior"));
    // Só quem cuida do dinheiro liga a um pagamento, e pagamento de saída não serve.
    let saida = p.lanca(json!({ "valor": 90_000 })).await["itens"][0].clone();
    let liga = json!({ "versao": 2, "lancamento_id": saida["id"] });
    p.barrados(&[Recepcao], "PATCH", &r, liga.clone()).await;
    p.barrados(&[Recepcao], "POST", "/producao", com(corpo, json!({ "lancamento_id": saida["id"] }))).await;
    assert_eq!(p.erro(Financeiro, "PATCH", &r, liga).await, e(409, "pagamento_invalido"));
    // Ligar a um pagamento já confirmado conta na hora.
    let entrada = json!({ "tipo": "entrada", "descricao": "Cedro", "valor": 40_000 });
    let l = p.lanca(entrada).await["itens"][0].clone();
    p.confirma(&l, 40).await;
    let ok = p.certo(Financeiro, "PATCH", &r, json!({ "versao": 2, "lancamento_id": l["id"] })).await;
    assert_eq!(
        (&ok["situacao"], &ok["taxa"], &ok["recebido_em"]),
        (&json!("recebido"), &json!(40), &json!(p.hoje.to_string()))
    );
    let solta = p.certo(Financeiro, "PATCH", &r, json!({ "versao": 3, "lancamento_id": null })).await;
    // Era recusa paga depois. Sem o pagamento, volta a ser recusa, com o prazo dela na fila.
    assert_eq!((&solta["situacao"], &solta["taxa"]), (&json!("glosa"), &json!(0)));
    let some = json!({ "versao": 4, "situacao": "cancelado", "explicacao": "Lançado na pessoa errada" });
    p.certo(Recepcao, "PATCH", &r, some).await;
    assert_eq!(
        p.erro(Recepcao, "PATCH", &r, json!({ "versao": 5, "valor": 1 })).await,
        e(409, "passo_invalido")
    );
}
