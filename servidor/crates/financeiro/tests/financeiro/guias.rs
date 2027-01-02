//! O imposto que o convênio retém, e a guia que sai preenchida.
use nucleo::{
    Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::comum::{Palco, com, e, palco};

fn r(p: &Palco, fim: &str) -> String {
    format!("/convenios/{}{fim}", p.cedro)
}
async fn do_cedro(p: &Palco, mais: Value) -> Value {
    p.atende(com(json!({ "convenio_id": p.cedro, "valor": 21_000 }), mais)).await
}
/// O que está no caixa, na ordem em que nasceu: tipo, categoria, valor e situação.
async fn caixa(p: &Palco) -> Vec<(String, String, i64, String)> {
    sqlx::query_as(
        "select tipo, categoria, valor, situacao from lancamentos order by tipo, parte_de is not null, valor desc",
    )
    .fetch_all(&p.b.dono)
    .await
    .unwrap()
}
fn l(tipo: &str, categoria: &str, valor: i64, situacao: &str) -> (String, String, i64, String) {
    (tipo.into(), categoria.into(), valor, situacao.into())
}

/// Uma guia de 210 reais com 6,15% retidos: caem 197,08. Não é recusa, e quem atendeu recebe sobre os 210.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn imposto_retido_nao_vira_recusa_nem_baixa_o_repasse(dono: PgPool) {
    let p = palco(dono).await;
    p.regra(json!({})).await;
    let feito = do_cedro(&p, json!({})).await;
    let paga = json!({ "id": novo_id(), "linhas": [{ "id": feito["id"], "pago": 21_000 }],
        "retidos": [{ "nome": "ISS", "valor": 420 }, { "nome": "Impostos federais", "valor": 872 }] });
    let v = p.certo(Gerencia, "POST", &r(&p, "/receber"), paga).await;
    assert_eq!(
        (&v["valor"], &v["retido"], &v["caiu"], &v["a_menos"]),
        (&json!(21_000), &json!(1292), &json!(19_708), &json!(0))
    );
    let pago = vec![
        l("entrada", "atendimentos", 19_708, "confirmado"),
        l("entrada", "atendimentos", 872, "confirmado"),
        l("entrada", "atendimentos", 420, "confirmado"),
        l("saida", "impostos", 872, "confirmado"),
        l("saida", "impostos", 420, "confirmado"),
    ];
    assert_eq!(caixa(&p).await, pago);
    assert_eq!(p.conta("select count(*) from glosas").await, 0);
    assert_eq!(
        p.conta("select desconto + abatido + taxa from producao where situacao = 'recebido'").await,
        0
    );
    assert_eq!(p.repasses(&p.mes()).await["total"], 10_500, "metade dos 210, e não dos 197,08");

    // Desfazer tira as cinco linhas, e a guia volta a esperar. Refazer traz tudo.
    let fez = p.b.passo(0).await;
    let (st, x) = p.b.volta(0, Gerencia, fez, "desfazer").await;
    assert_eq!(st.as_u16(), 200, "{x}");
    assert!(caixa(&p).await.iter().all(|l| l.3 == "cancelado"));
    assert_eq!(p.conta("select count(*) from producao where situacao = 'aguarda'").await, 1);
    let (st, x) = p.b.volta(0, Gerencia, fez, "refazer").await;
    assert_eq!(st.as_u16(), 200, "{x}");
    assert_eq!(caixa(&p).await, pago);

    // O imposto sozinho não se cancela: levaria o pagamento inteiro, ou deixaria o saldo diferente do banco.
    for (id, versao) in
        sqlx::query_as::<_, (Uuid, i32)>("select id, versao from lancamentos where valor in (420, 872)")
            .fetch_all(&p.b.dono)
            .await
            .unwrap()
    {
        let so_ele = json!({ "versao": versao, "motivo": "Imposto errado", "pin": apoio::PIN });
        let (st, v) = p.pede(Financeiro, "POST", &format!("/caixa/{id}/cancelar"), so_ele).await;
        assert_eq!((st.as_u16(), v["erro"]["codigo"].as_str()), (409, Some("imposto_retido")), "{v}");
        assert!(v["erro"]["mensagem"].as_str().unwrap().contains("R$ 210"), "{v}");
    }
    assert_eq!(caixa(&p).await, pago);

    // Cancelar pelo caixa leva o imposto junto: a clínica não fica com um imposto de um dinheiro que não entrou.
    let (id, versao): (Uuid, i32) =
        sqlx::query_as("select id, versao from lancamentos where tipo = 'entrada' and parte_de is null")
            .fetch_one(&p.b.dono)
            .await
            .unwrap();
    let cancela = json!({ "versao": versao, "motivo": "Depósito de outra clínica", "pin": apoio::PIN });
    p.certo(Financeiro, "POST", &format!("/caixa/{id}/cancelar"), cancela).await;
    assert!(caixa(&p).await.iter().all(|l| l.3 == "cancelado"));
    assert_eq!(p.conta("select count(*) from producao where situacao = 'aguarda'").await, 1);
}

/// O que veio a menos além do imposto continua sendo pergunta, e só isso.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn imposto_e_recusa_nao_se_misturam(dono: PgPool) {
    let p = palco(dono).await;
    let feito = do_cedro(&p, json!({})).await;
    let de = |pago: i64, retido: i64| json!({ "linhas": [{ "id": feito["id"], "pago": pago }], "retidos": [{ "nome": "ISS", "valor": retido }] });
    for (pago, retido) in [(20_000, 20_000), (20_000, 0), (20_000, -5)] {
        assert_eq!(
            p.erro(Gerencia, "POST", &r(&p, "/receber"), de(pago, retido)).await.0,
            422,
            "{pago} {retido}"
        );
    }
    p.vizinho("POST", &r(&p, "/receber"), de(20_000, 1000)).await;
    let v = p.certo(Gerencia, "POST", &r(&p, "/receber"), de(20_000, 1000)).await;
    assert_eq!((&v["caiu"], &v["a_menos"]), (&json!(19_000), &json!(1)));
    assert_eq!(p.conta("select valor from glosas").await, 1000);
    assert_eq!(p.conta("select abatido from producao").await, 1000);
}

/// A clínica diz quanto cada convênio retém. Ninguém supõe o regime dela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn percentual_de_retencao_fica_na_ficha(dono: PgPool) {
    let p = palco(dono).await;
    let ficha = json!({ "versao": 1, "registro_ans": "123456", "codigo_na_operadora": "0099", "tipo_consulta": "2",
        "retencoes": [{ "nome": "ISS", "por": 200 }] });
    let v = p.certo(Gerencia, "PUT", &r(&p, "/ficha"), ficha.clone()).await;
    assert_eq!(
        (&v["registro_ans"], &v["codigo_na_operadora"], &v["tipo_consulta"], &v["retencoes"]),
        (&json!("123456"), &json!("0099"), &json!("2"), &json!([{ "nome": "ISS", "por": 200 }]))
    );
    for ruim in [
        json!({ "registro_ans": "12" }),
        json!({ "codigo_na_operadora": "123456789012345" }),
        json!({ "tipo_consulta": "9" }),
        json!({ "retencoes": [{ "nome": "", "por": 200 }] }),
        json!({ "retencoes": [{ "nome": "ISS", "por": 0 }] }),
        json!({ "retencoes": [{ "nome": "ISS", "por": 6000 }, { "nome": "IR", "por": 5000 }] }),
    ] {
        let x = com(com(ficha.clone(), json!({ "versao": 2 })), ruim.clone());
        assert_eq!(p.erro(Gerencia, "PUT", &r(&p, "/ficha"), x).await.0, 422, "{ruim}");
    }
}

/// O extrato trouxe só o que caiu, já sem o imposto: é esse depósito que paga a guia, e não nasce outro.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn deposito_com_imposto_retido_casa_com_o_que_o_extrato_trouxe(dono: PgPool) {
    let p = palco(dono).await;
    let feito = do_cedro(&p, json!({})).await;
    let d = p.hoje - time::Duration::days(3);
    let arquivo = format!(
        "Conta;4455-1\nData;Histórico;Valor;Saldo\n{:02}/{:02}/{};CEDRO SAUDE PGTO PRESTADOR;197,08;1197,08\n",
        d.day(),
        d.month() as u8,
        d.year()
    );
    let rota = "/extrato/arquivos?nome=extrato.csv";
    let (st, _, _) = p.b.pede_arquivo(0, Financeiro, "POST", rota, arquivo.into_bytes()).await;
    assert_eq!(st.as_u16(), 200);
    let prontas = json!({ "quantas": 1, "entrou": 19_708, "saiu": 0 });
    p.certo(Financeiro, "POST", "/extrato/fechar", prontas).await;
    let paga = json!({ "linhas": [{ "id": feito["id"], "pago": 21_000 }], "retidos": [{ "nome": "ISS", "valor": 1292 }] });
    p.certo(Financeiro, "POST", &r(&p, "/receber"), paga).await;
    let no_banco = "select count(*) from lancamentos where tipo = 'entrada' and situacao = 'confirmado' and valor = 19708";
    assert_eq!(p.conta(no_banco).await, 1, "o mesmo depósito não conta duas vezes");
    let saldo = "select sum(case tipo when 'entrada' then valor else -valor end)::bigint from lancamentos where situacao = 'confirmado'";
    assert_eq!(p.conta(saldo).await, 19_708, "o caixa fica igual ao banco");
    assert_eq!(p.conta("select count(*) from glosas").await, 0);
}

/// O que a clínica já sabe, posto na ficha de cada um.
async fn preenche(p: &Palco) {
    for sql in [
        "update pacientes p set convenio_id = v.id, convenio = 'Cedro Saúde' from convenios v where v.clinica_id = p.clinica_id",
        "insert into pacientes_ficha (clinica_id, paciente_id, carteirinha) select clinica_id, id, '000123456' from pacientes \
         on conflict (clinica_id, paciente_id) do update set carteirinha = excluded.carteirinha",
        "insert into profissionais_ficha (clinica_id, profissional_id, conselho, numero, uf, especialidades) \
         select clinica_id, id, 'CRM', (123455 + row_number() over (partition by clinica_id order by ordem, id))::text, 'SP', '[{\"nome\": \"Cardiologia\"}]' from profissionais \
         on conflict (clinica_id, profissional_id) do update set conselho = 'CRM', numero = excluded.numero, uf = 'SP', especialidades = excluded.especialidades",
        "update clinicas set cnpj = '11222333000181' where id in (select clinica_id from convenios)",
    ] {
        p.sql(sql).await;
    }
    let ficha = json!({ "versao": 1, "registro_ans": "123456", "codigo_na_operadora": "0099" });
    p.certo(Gerencia, "PUT", &r(p, "/ficha"), ficha).await;
    let servico = json!({ "itens": [{ "procedimento_id": p.consulta, "codigo": "10101012" }] });
    p.certo(Gerencia, "PUT", &r(p, "/servicos"), servico).await;
}
fn campo(g: &Value, n: &str) -> Value {
    g["secoes"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["linhas"].as_array().unwrap())
        .flat_map(|l| l.as_array().unwrap())
        .find(|c| c["n"] == n)
        .cloned()
        .unwrap_or_default()
}
async fn guias(p: &Palco, c: nucleo::Cargo, busca: &str) -> Value {
    p.certo(c, "GET", &format!("/guias?{busca}"), Value::Null).await
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_guia_sai_preenchida_e_diz_o_que_falta(dono: PgPool) {
    let p = palco(dono).await;
    preenche(&p).await;
    let feito = do_cedro(&p, json!({})).await;
    let de_la = format!("convenio_id={}", p.cedro);
    let v = guias(&p, Recepcao, &de_la).await;
    let g = &v["guias"][0];
    for (n, valor) in [
        ("1", "123456"),
        ("4", "000123456"),
        ("9", "0099"),
        ("13", "06"),
        ("14", "123456"),
        ("15", "SP"),
        ("19", "1"),
        ("21", "10101012"),
        ("22", "210,00"),
    ] {
        assert_eq!(campo(g, n)["valor"], valor, "campo {n}");
    }
    // Só falta a ocupação, e a especialidade da ficha já diz qual parece ser.
    assert_eq!(g["faltam"], json!([{ "nome": "Código CBO", "onde": "profissional" }]));
    assert_eq!(campo(g, "16")["sugere"], "225120");
    let quem = format!("/guias/ocupacao/{}", p.marina());
    p.vizinho("PUT", &quem, json!({ "cbo": "225120" })).await;
    assert_eq!(p.erro(Recepcao, "PUT", &quem, json!({ "cbo": "12" })).await, e(422, "cbo_invalido"));
    p.b.vai_e_volta(Gerencia, "PUT", &quem, json!({ "cbo": "225120" })).await;
    p.certo(Recepcao, "PUT", &quem, json!({ "cbo": "225120" })).await;
    let v = guias(&p, Financeiro, &de_la).await;
    assert_eq!(
        (&v["guias"][0]["faltam"], &v["guias"][0]["numero"]),
        (&json!([]), &g["numero"]),
        "o número não muda"
    );

    // Escrever por cima vale só nesta, e não mexe no valor nem no número.
    let rota = format!("/guias/{}", g["id"].as_str().unwrap());
    let muda = |campos: Value| json!({ "versao": 1, "campos": campos });
    assert_eq!(p.erro(Recepcao, "PUT", &rota, muda(json!({ "22": "1,00" }))).await, e(422, "campo_preso"));
    assert_eq!(p.erro(Recepcao, "PUT", &rota, muda(json!({ "17": "7" }))).await, e(422, "fora_da_lista"));
    p.vizinho("PUT", &rota, muda(json!({ "17": "0" }))).await;
    p.b.vai_e_volta(Gerencia, "PUT", &rota, muda(json!({ "17": "0", "3": "A-77" }))).await;
    let agora = guias(&p, Recepcao, &de_la).await["guias"][0].clone();
    let sim = json!({ "versao": agora["versao"], "digitada": true });
    let x = p.certo(Recepcao, "PUT", &rota, sim.clone()).await;
    assert!(x["digitada_em"].is_string() && x["digitada_por"].is_string());
    let do_cedro = |v: &Value| {
        v["itens"].as_array().unwrap().iter().find(|x| x["id"] == json!(p.cedro)).cloned().unwrap()
    };
    let ha = p.certo(Recepcao, "GET", "/guias/quais", Value::Null).await;
    assert_eq!((&do_cedro(&ha)["n"], &do_cedro(&ha)["digitadas"]), (&json!(1), &json!(1)));
    assert_eq!(p.erro(Recepcao, "PUT", &rota, sim).await.0, 409);
    p.b.volta(0, Gerencia, p.b.passo(0).await, "desfazer").await;
    assert!(guias(&p, Recepcao, &de_la).await["guias"][0]["digitada_em"].is_null());

    // Quem só atende não abre a conta dos outros, e a clínica ao lado não vê nada.
    p.barrados(&[Profissional, Enfermagem], "GET", &format!("/guias?{de_la}"), Value::Null).await;
    p.vizinho("GET", &format!("/guias?{de_la}"), Value::Null).await;
    p.vizinho("GET", &format!("/guias?producao={}", feito["id"].as_str().unwrap()), Value::Null).await;
    p.vizinho("GET", &format!("/guias/papel?{de_la}"), Value::Null).await;
    p.barrados(&[Profissional, Enfermagem], "GET", "/guias/quais", Value::Null).await;
    assert!(
        !p.b.pede(1, Gerencia, "GET", "/guias/quais", None)
            .await
            .1
            .to_string()
            .contains(&p.cedro.to_string())
    );
    // Enviada, sai da lista de digitar, e continua na do dia.
    p.certo(Gerencia, "POST", &r(&p, "/enviar"), json!({ "producao": [feito["id"]] })).await;
    assert_eq!(guias(&p, Recepcao, &de_la).await["guias"], json!([]));
    assert_eq!(guias(&p, Recepcao, &format!("{de_la}&dia={}", p.hoje)).await["guias"][0]["id"], g["id"]);
}

/// Ninguém disse quanto o convênio paga: a conta nasce zerada, a guia acusa, e o preço do particular não entra no lugar. O
/// primeiro valor que se disser acerta o que esperava por ele, de ontem e já enviado também.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn convenio_sem_preco_e_falta_e_nunca_o_do_particular(dono: PgPool) {
    let p = palco(dono).await;
    preenche(&p).await;
    p.sql("delete from convenio_precos").await;
    let feitos = [
        p.atende(json!({ "convenio_id": p.cedro })).await,
        p.atende(json!({ "convenio_id": p.cedro, "dia": (p.hoje - time::Duration::days(3)).to_string() }))
            .await,
    ];
    assert!(feitos.iter().all(|f| f["valor"] == 0), "{feitos:?}");
    let particular = p.atende(json!({})).await;
    assert_eq!(particular["valor"], 40_000, "sem convênio, vale o da clínica");
    let de_la = format!("convenio_id={}", p.cedro);
    let v = guias(&p, Recepcao, &de_la).await;
    for g in v["guias"].as_array().unwrap() {
        assert_eq!((&campo(g, "22")["valor"], &campo(g, "22")["falta"]), (&json!(""), &json!(true)));
        let falta = json!({ "nome": "Valor do procedimento", "onde": "servico" });
        assert!(g["faltam"].as_array().unwrap().contains(&falta), "{}", g["faltam"]);
    }
    let (st, t) = p.b.papel(0, Recepcao, &format!("/guias/papel?{de_la}")).await;
    assert!(st.is_success() && t.contains("Falta") && !t.contains("400,00"), "{st} {t}");

    p.certo(Gerencia, "POST", &r(&p, "/enviar"), json!({ "producao": [feitos[1]["id"]] })).await;
    let preco =
        json!({ "de": p.hoje.to_string(), "itens": [{ "procedimento_id": p.consulta, "preco": 18_000 }] });
    p.b.vai_e_volta(Gerencia, "POST", &r(&p, "/precos"), preco.clone()).await;
    assert_eq!(p.certo(Gerencia, "POST", &r(&p, "/precos"), preco).await["mudaram"], 2);
    assert_eq!(
        p.conta("select sum(valor)::bigint from producao where convenio_id is not null").await,
        36_000
    );
    assert_eq!(p.conta("select valor from producao where convenio_id is null").await, 40_000);
    let g = guias(&p, Recepcao, &de_la).await["guias"][0].clone();
    assert_eq!(campo(&g, "22")["valor"], "180,00");
}

/// Na chegada, antes de a consulta começar, a guia já existe. Depois dela, é a mesma.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_guia_da_chegada_e_a_mesma_depois_da_consulta(dono: PgPool) {
    let p = palco(dono).await;
    preenche(&p).await;
    let visita = novo_id();
    sqlx::query(
        "with t as (insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco, por_video) \
             values ($1, $2, 'Consulta', 30, 40000, true) returning id) \
         insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, criado_por) \
         select $1, $2, $3, $4, t.id, now(), now() + interval '30 minutes', 'chegou', true, $5 from t",
    )
    .bind(p.b.casas[0].id)
    .bind(visita)
    .bind(p.paciente())
    .bind(p.marina())
    .bind(p.b.casas[0].pessoas[&Recepcao].id)
    .execute(&p.b.dono)
    .await
    .unwrap();
    let da_visita = format!("visita={visita}");
    let antes = guias(&p, Recepcao, &da_visita).await["guias"][0].clone();
    assert_eq!(
        (&campo(&antes, "28")["valor"], &campo(&antes, "22")["valor"]),
        (&json!("05"), &json!("400,00"))
    );
    assert!(antes["producao_id"].is_null());
    let (st, pdf) = p.b.papel(0, Recepcao, &format!("/guias/papel?{da_visita}")).await;
    assert!(st.as_u16() == 200 && !pdf.is_empty(), "{st}");
    p.sql("update compromissos set situacao = 'atendimento'").await;
    p.sql("update compromissos set situacao = 'finalizado'").await;
    let depois = guias(&p, Recepcao, &da_visita).await["guias"][0].clone();
    assert_eq!((&depois["id"], &depois["numero"]), (&antes["id"], &antes["numero"]));
    assert!(depois["producao_id"].is_string());
    p.vizinho("GET", &format!("/guias?{da_visita}"), Value::Null).await;
    // Particular desta vez não tem guia.
    p.sql("update producao set situacao = 'cancelado'").await;
    p.sql("update compromissos set particular = true").await;
    assert_eq!(
        p.erro(Recepcao, "GET", &format!("/guias?{da_visita}"), Value::Null).await,
        e(409, "sem_convenio")
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_maco_sai_com_a_folha_de_rosto(dono: PgPool) {
    let p = palco(dono).await;
    preenche(&p).await;
    let um = do_cedro(&p, json!({})).await;
    do_cedro(&p, json!({ "valor": 30_000 })).await;
    let (st, pdf) =
        p.b.papel(0, Recepcao, &format!("/guias/papel?convenio_id={}&dia={}", p.cedro, p.hoje)).await;
    assert!(st.as_u16() == 200 && !pdf.is_empty(), "{st}");
    let enviada = p
        .certo(Gerencia, "POST", &r(&p, "/enviar"), json!({ "producao": [um["id"]], "protocolo": "P 1" }))
        .await;
    let (st, _) =
        p.b.papel(0, Recepcao, &format!("/guias/papel?entrega={}", enviada["id"].as_str().unwrap())).await;
    assert_eq!(st.as_u16(), 200);
    p.sql("update producao set situacao = 'cancelado'").await;
    let nada = format!("/guias/papel?convenio_id={}", p.cedro);
    assert_eq!(p.erro(Recepcao, "GET", &nada, Value::Null).await, e(409, "sem_guia"));
}

/// O que falta na guia e mora no cadastro se diz uma vez, na própria guia, e vale em todas. O que já está lá não muda por aqui.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_falta_no_cadastro_se_preenche_pela_guia_uma_vez(dono: PgPool) {
    let p = palco(dono).await;
    preenche(&p).await;
    let ficha = json!({ "versao": 2, "observacao": "Portal novo" });
    p.certo(Gerencia, "PUT", &r(&p, "/ficha"), ficha).await;
    let servico = json!({ "itens": [{ "procedimento_id": p.consulta, "pede_senha": false, "papel": "Pedido médico" }] });
    p.certo(Gerencia, "PUT", &r(&p, "/servicos"), servico).await;
    do_cedro(&p, json!({})).await;
    do_cedro(&p, json!({})).await;
    let de_la = format!("convenio_id={}", p.cedro);
    let g = guias(&p, Recepcao, &de_la).await["guias"][0].clone();
    let nomes: Vec<&str> =
        g["faltam"].as_array().unwrap().iter().map(|f| f["nome"].as_str().unwrap()).collect();
    assert_eq!(
        nomes,
        ["Registro ANS", "Código na operadora", "Código CBO", "Tabela", "Código do procedimento"]
    );
    let rota = format!("/guias/{}/cadastro", g["id"].as_str().unwrap());
    let tudo = json!({ "registro_ans": "123456", "codigo_na_operadora": "0099", "cbo": "225120", "tabela": "22", "codigo": "10101012" });
    for (ruim, erro) in [
        (json!({}), "nada_escolhido"),
        (json!({ "registro_ans": "12" }), "registro_invalido"),
        (json!({ "cbo": "12" }), "cbo_invalido"),
        (json!({ "cbo": "999999" }), "cbo_invalido"),
        (json!({ "tabela": "zz" }), "fora_da_lista"),
    ] {
        assert_eq!(p.erro(Recepcao, "PUT", &rota, ruim).await, e(422, erro));
    }
    p.vizinho("PUT", &rota, tudo.clone()).await;
    p.barrados(&[Profissional, Enfermagem], "PUT", &rota, tudo.clone()).await;
    p.b.vai_e_volta(Gerencia, "PUT", &rota, tudo.clone()).await;
    p.certo(Recepcao, "PUT", &rota, tudo.clone()).await;
    let v = guias(&p, Recepcao, &de_la).await;
    for g in v["guias"].as_array().unwrap() {
        assert_eq!(g["faltam"], json!([]), "{g}");
    }
    let f = p.certo(Gerencia, "GET", &r(&p, ""), Value::Null).await;
    assert_eq!((&f["registro_ans"], &f["observacao"]), (&json!("123456"), &json!("Portal novo")));
    let s =
        f["servicos"].as_array().unwrap().iter().find(|s| s["procedimento_id"] == json!(p.consulta)).unwrap();
    assert_eq!((&s["codigo"], &s["papel"]), (&json!("10101012"), &json!("Pedido médico")));
    // O mesmo de novo passa. Outro valor é mudar o combinado, e isso é de quem configura.
    p.certo(Recepcao, "PUT", &rota, tudo).await;
    let outro = json!({ "registro_ans": "654321" });
    assert_eq!(p.erro(Recepcao, "PUT", &rota, outro).await, e(409, "ja_preenchido"));
}
