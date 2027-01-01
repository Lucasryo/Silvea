//! Quem atende e recebe no CPF: o papel que diz quem recebeu, e o que falta lançar no Receita Saúde.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use apoio::{Banca, PIN};
use nucleo::{
    Cargo::{self, Enfermagem, Financeiro, Gerencia, Recepcao},
    desfazer::Motor,
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const CPF: &str = "52998224725";
const NO_PAPEL: &str = "529.982.247-25";

struct Palco {
    b: Banca,
    hoje: String,
    consulta: Uuid,
}

impl Palco {
    async fn novo(dono: PgPool) -> Self {
        let b = Banca::nova_com(dono, |app| {
            let motor = Motor::novo(vec![financeiro::area(), recibos::area()]);
            financeiro::rotas()
                .merge(recibos::rotas(Arc::new(recibos::Desligado)))
                .merge(assinatura::rotas())
                .merge(nucleo::desfazer::rotas(motor.clone()))
                .layer(axum::middleware::from_fn_with_state((app.clone(), motor), nucleo::desfazer::camada))
                .with_state(app)
        })
        .await;
        b.atende(&["medica"]).await;
        let c = b.casas[0].id;
        let consulta = novo_id();
        let hoje = sqlx::query_scalar("select to_char(now() at time zone 'America/Sao_Paulo', 'YYYY-MM-DD')")
            .fetch_one(&b.dono)
            .await
            .unwrap();
        let p = Self { b, hoje, consulta };
        p.sql(&format!(
            "update clinicas set cnpj = null where id = '{c}'; \
             insert into clinica_ficha (clinica_id, cpf) values ('{c}', '{CPF}') on conflict (clinica_id) do update set cpf = '{CPF}'; \
             update profissionais set conselho = 'CRM 123456 SP' where clinica_id = '{c}'; \
             update pacientes set cpf = '11144477735', nascimento = '1968-03-04' where clinica_id = '{c}'; \
             insert into procedimentos (clinica_id, id, nome, preco) values ('{c}', '{consulta}', 'Consulta', 40000)"
        ))
        .await;
        p
    }
    async fn sql(&self, sql: &str) {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_owned())).execute(&self.b.dono).await.unwrap();
    }
    async fn certo(&self, c: Cargo, metodo: &str, rota: &str, corpo: Value) -> Value {
        let (st, v) = self.b.pede(0, c, metodo, rota, (!corpo.is_null()).then_some(corpo)).await;
        assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
        v
    }
    async fn erro(&self, c: Cargo, metodo: &str, rota: &str, corpo: Value) -> (u16, String) {
        let (st, v) = self.b.pede(0, c, metodo, rota, (!corpo.is_null()).then_some(corpo)).await;
        (st.as_u16(), v["erro"]["codigo"].as_str().unwrap_or("nenhum").to_owned())
    }
    async fn previsto(&self, valor: i64, mais: Value) -> Value {
        let mut c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": valor, "vence_em": self.hoje,
            "paciente_id": self.b.casas[0].paciente });
        c.as_object_mut().unwrap().extend(mais.as_object().unwrap().clone());
        self.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone()
    }
    async fn pago(&self, valor: i64, mais: Value) -> Value {
        let l = self.previsto(valor, mais).await;
        let corpo = json!({ "versao": l["versao"], "forma": "pix" });
        self.certo(Financeiro, "POST", &format!("/caixa/{}/confirmar", s(&l["id"])), corpo).await
    }
    async fn devolve(&self, l: &Value, valor: i64) -> Value {
        let corpo = json!({ "versao": l["versao"], "valor": valor, "forma": "pix", "pin": PIN, "motivo": "Desistiu" });
        self.certo(Financeiro, "POST", &format!("/caixa/{}/devolver", s(&l["id"])), corpo).await
    }
    async fn atende(&self, profissional: Uuid, valor: i64) -> Uuid {
        let corpo = json!({ "profissional_id": profissional, "paciente_id": self.b.casas[0].paciente,
            "procedimento_id": self.consulta, "valor": valor });
        s(&self.certo(Gerencia, "POST", "/producao", corpo).await["id"]).parse().unwrap()
    }
    async fn falta(&self) -> (i64, i64, i64) {
        let v = self.certo(Financeiro, "GET", "/receita-saude/aviso", Value::Null).await;
        let n = |c: &str| v[c].as_i64().unwrap();
        (n("falta"), n("valor"), n("mudou"))
    }
    async fn do_pagamento(&self, l: &Value) -> Value {
        self.certo(Recepcao, "GET", &format!("/receita-saude?lancamento_id={}", s(&l["id"])), Value::Null)
            .await["itens"]
            .clone()
    }
    async fn outro_medico(&self) -> Uuid {
        let id = novo_id();
        self.sql(&format!(
            "insert into profissionais (clinica_id, id, nome, curto, ordem, conselho) \
             values ('{}', '{id}', 'Dr. Davi Arantes', 'Dr. Davi', 2, 'CRM 654321 SP')",
            self.b.casas[0].id
        ))
        .await;
        id
    }
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}

/// Recibo, segunda via, recibo anual e estorno levam nome, CPF e registro. Orçamento e repasse, não.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_recibo_diz_quem_recebeu_e_os_outros_papeis_nao_levam_o_cpf(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let medica: String = sqlx::query_scalar("select nome from profissionais where id = $1")
        .bind(p.b.casas[0].profissional)
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    let l = p.pago(50_000, json!({})).await;
    let r = p.certo(Recepcao, "POST", "/recibos", json!({ "lancamentos": [l["id"]] })).await;
    let d = p.devolve(&l, 10_000).await;
    let e = p.certo(Recepcao, "POST", "/recibos", json!({ "lancamentos": [d["devolucao"]["id"]] })).await;
    let (recibo, estorno) =
        (format!("/recibos/{}/pdf", s(&r["id"])), format!("/recibos/{}/pdf", s(&e["id"])));
    let anual = format!("/pacientes/{}/recibo-anual?ano={}", p.b.casas[0].paciente, &p.hoje[..4]);
    for rota in [recibo.clone(), format!("{recibo}?via=2"), estorno, anual.clone()] {
        let (st, t) = p.b.papel(0, Recepcao, &rota).await;
        assert!(st.is_success(), "{rota}: {t}");
        for tem in [NO_PAPEL, "CRM 123456 SP", &medica] {
            assert!(t.contains(tem), "{rota} sem {tem}: {t}");
        }
    }

    // Com equipe, o CPF é do dono dele, e não de quem atendeu.
    let davi = p.outro_medico().await;
    p.sql(&format!(
        "insert into profissionais_ficha (clinica_id, profissional_id, cpf) values ('{}', '{davi}', '{CPF}') \
         on conflict (clinica_id, profissional_id) do update set cpf = '{CPF}'",
        p.b.casas[0].id
    ))
    .await;
    let (_, t) = p.b.papel(0, Recepcao, &anual).await;
    assert!(t.contains("Dr. Davi Arantes") && t.contains("CRM 654321 SP"), "{t}");
    // O que já saiu continua dizendo quem recebeu naquele dia.
    assert!(p.b.papel(0, Recepcao, &recibo).await.1.contains("CRM 123456 SP"));

    // Os outros papéis de dinheiro saem sem ele.
    let orc = json!({ "paciente_id": p.b.casas[0].paciente, "profissional_id": davi, "titulo": "Plano",
        "itens": [{ "procedimento_id": p.consulta, "descricao": "Consulta", "quantidade": 1, "valor": 40_000 }] });
    let orc = p.certo(Gerencia, "POST", "/orcamentos", orc).await;
    let (st, t) = p.b.papel(0, Gerencia, &format!("/orcamentos/{}/papel", s(&orc["id"]))).await;
    assert!(st.is_success() && !t.contains(NO_PAPEL), "{st} {t}");

    // Com CNPJ, o recibo volta a ser da empresa.
    p.sql(&format!("update clinicas set cnpj = '12345678000195' where id = '{}'", p.b.casas[0].id)).await;
    let (_, t) = p.b.papel(0, Recepcao, &anual).await;
    assert!(!t.contains(NO_PAPEL) && t.contains("CNPJ 12.345.678/0001-95"), "{t}");
}

/// O CPF de quem recebe só tem um caminho até o papel: quem quiser pôr em outro esbarra aqui.
#[test]
fn so_o_recibo_sabe_imprimir_o_cpf_de_quem_recebe() {
    fn arquivos(d: &std::path::Path, v: &mut Vec<std::path::PathBuf>) {
        for a in std::fs::read_dir(d).unwrap().flatten().map(|a| a.path()) {
            if a.is_dir() {
                if !a.ends_with("target") && !a.ends_with("tests") {
                    arquivos(&a, v);
                }
            } else if a.extension().is_some_and(|e| e == "rs" || e == "typ") {
                v.push(a);
            }
        }
    }
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut v = vec![];
    arquivos(crates, &mut v);
    let mut usam: Vec<String> = v
        .iter()
        .filter(|a| {
            let t = std::fs::read_to_string(a).unwrap();
            // Exemplo em comentário não imprime nada.
            t.lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .any(|l| ["Recebedor", "recebedor:", ".recebedor"].iter().any(|u| l.contains(u)))
        })
        .map(|a| a.strip_prefix(crates).unwrap().to_string_lossy().replace('\\', "/"))
        .collect();
    usam.sort();
    assert_eq!(
        usam,
        [
            "papel/modelos/dinheiro.typ",
            "papel/src/dados.rs",
            "papel/src/exemplos.rs",
            "papel/src/mundo.rs",
            "recibos/src/anual.rs",
            "recibos/src/recebe.rs",
            "recibos/src/recibos.rs",
        ]
    );
    let t = std::fs::read_to_string(crates.join("papel/modelos/dinheiro.typ")).unwrap();
    for peca in t.split("\n#let ").filter(|p| p.contains(".recebedor")) {
        let nome = peca.split('(').next().unwrap();
        assert!(["recibo", "recibo-anual", "estorno"].contains(&nome), "{nome} leva o CPF de quem recebe");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn receita_saude_parte_do_que_entrou_menos_o_que_voltou(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let marina = p.b.casas[0].profissional;
    assert_eq!(p.erro(Enfermagem, "GET", "/receita-saude", Value::Null).await.0, 403);
    assert_eq!(p.erro(Recepcao, "GET", "/receita-saude/aviso", Value::Null).await.0, 403);
    // Pago antes de atender, sem nenhum atendimento ligado: já é para lançar, e é de quem atende sozinha.
    let antes = p.pago(30_000, json!({})).await;
    assert_eq!(p.falta().await, (1, 30_000, 0));
    let v = p.do_pagamento(&antes).await;
    assert_eq!(
        (&v[0]["profissional_id"], &v[0]["pagador_cpf"]),
        (&json!(marina), &json!("11144477735")),
        "{v}"
    );
    assert_eq!((&v[0]["falta"], &v[0]["situacao"]), (&json!([]), &json!("falta")));
    let ano: i32 = p.hoje[..4].parse().unwrap();
    assert!(s(&v[0]["ate"]).starts_with(&format!("{}-02-2", ano + 1)), "{v}");

    // Cada parcela é um recibo, no dia dela; a que ainda não entrou não conta.
    let par = p.previsto(60_000, json!({ "parcelas": 3 })).await;
    let corpo = json!({ "versao": par["versao"], "forma": "pix" });
    p.certo(Financeiro, "POST", &format!("/caixa/{}/confirmar", s(&par["id"])), corpo).await;
    let (n, soma, _) = p.falta().await;
    assert_eq!((n, soma), (2, 30_000 + par["valor"].as_i64().unwrap()));

    // Dois profissionais no mesmo pagamento: cada um lança o seu, e a soma não perde centavo.
    let davi = p.outro_medico().await;
    let linhas = [p.atende(marina, 20_001).await, p.atende(davi, 10_000).await];
    let l = p.pago(30_001, json!({ "producao": linhas })).await;
    let v = p.devolve(&l, 1_000).await;
    let v = p.do_pagamento(&v["pagamento"]).await;
    let partes: Vec<i64> = v.as_array().unwrap().iter().map(|x| x["valor"].as_i64().unwrap()).collect();
    assert_eq!((partes.len(), partes.iter().sum::<i64>()), (2, 29_001), "{v}");

    // Em duas formas é um pagamento só.
    let l = p.pago(10_000, json!({})).await;
    let corpo = json!({ "versao": l["versao"], "motivo": "Metade no cartão",
        "partes": [{ "forma": "pix", "valor": 4_000 }, { "forma": "credito", "valor": 6_000 }] });
    let partes = p.certo(Financeiro, "POST", &format!("/caixa/{}/dividir", s(&l["id"])), corpo).await;
    let v = p.do_pagamento(&partes["itens"][1]).await;
    assert_eq!((v.as_array().unwrap().len(), &v[0]["valor"]), (1, &json!(10_000)), "{v}");

    // Menor de idade: quem paga é o responsável, e o aplicativo pede os dois CPFs.
    let paciente = p.b.casas[0].paciente;
    p.sql(&format!(
        "update pacientes set cpf = null, nascimento = (now() - interval '8 years')::date where id = '{paciente}'; \
         insert into pacientes_ficha (clinica_id, paciente_id, responsavel_nome) values ('{}', '{paciente}', 'Raul Pimenta') \
         on conflict (clinica_id, paciente_id) do update set responsavel_nome = 'Raul Pimenta'",
        p.b.casas[0].id
    ))
    .await;
    let v = p.do_pagamento(&antes).await;
    assert_eq!(v[0]["pagador"], "Raul Pimenta");
    // Com dois na casa, pago sem atendimento ligado já não diz quem atendeu.
    assert_eq!(v[0]["falta"], json!(["cpf_de_quem_pagou", "cpf_do_paciente", "quem_atendeu"]), "{v}");

    // A clínica com CNPJ não recebe aviso.
    p.sql(&format!("update clinicas set cnpj = '12345678000195' where id = '{}'", p.b.casas[0].id)).await;
    let v = p.certo(Financeiro, "GET", "/receita-saude/aviso", Value::Null).await;
    assert_eq!((&v["usa"], &v["falta"]), (&json!(false), &json!(0)));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn marcar_como_lancado_e_a_devolucao_que_vem_depois(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let l = p.pago(40_000, json!({})).await;
    let um = |valor: i64| json!({ "itens": [{ "lancamento_id": l["id"], "profissional_id": p.b.casas[0].profissional, "valor": valor }] });
    assert_eq!(p.erro(Enfermagem, "POST", "/receita-saude", um(40_000)).await.0, 403);
    let (st, v) = p.b.pede(1, Gerencia, "POST", "/receita-saude", Some(um(40_000))).await;
    assert_eq!(st.as_u16(), 404, "o vizinho marcou: {v}");
    assert_eq!(p.erro(Recepcao, "POST", "/receita-saude", um(39_000)).await, (409, "valor_mudou".into()));
    let mut cedo = um(40_000);
    cedo["lancado_em"] = json!("2020-01-01");
    assert_eq!(p.erro(Recepcao, "POST", "/receita-saude", cedo).await, (422, "dia_invalido".into()));
    p.b.vai_e_volta(Recepcao, "POST", "/receita-saude", um(40_000)).await;
    let v = p.certo(Recepcao, "POST", "/receita-saude", um(40_000)).await;
    assert_eq!(
        (&v["itens"][0]["situacao"], &v["itens"][0]["lancado_em"]),
        (&json!("lancado"), &json!(p.hoje))
    );
    p.certo(Recepcao, "POST", "/receita-saude", um(40_000)).await;
    assert_eq!(p.falta().await, (0, 0, 0), "dois cliques, uma marca");

    // Devolveu uma parte depois de lançar: a Silvea diz que mudou, e marcar de novo guarda o valor certo.
    let d = p.devolve(&l, 15_000).await;
    assert_eq!(p.falta().await, (0, 0, 1));
    let v = p.certo(Recepcao, "POST", "/receita-saude", um(25_000)).await;
    assert_eq!((&v["itens"][0]["situacao"], &v["itens"][0]["lancado"]), (&json!("lancado"), &json!(25_000)));

    // Voltou inteiro: o pagamento continua na lista até a pessoa dizer que cancelou na Receita.
    p.devolve(&d["pagamento"], 25_000).await;
    let v = p.do_pagamento(&l).await;
    assert_eq!((&v[0]["situacao"], &v[0]["valor"]), (&json!("mudou"), &json!(0)), "{v}");
    let ids = json!({ "ids": [v[0]["marca_id"]] });
    let (st, _) = p.b.pede(1, Gerencia, "POST", "/receita-saude/desmarcar", Some(ids.clone())).await;
    assert_eq!(st.as_u16(), 404);
    p.b.vai_e_volta(Recepcao, "POST", "/receita-saude/desmarcar", ids.clone()).await;
    p.certo(Recepcao, "POST", "/receita-saude/desmarcar", ids).await;
    assert_eq!(p.do_pagamento(&l).await, json!([]));
    assert_eq!(p.falta().await, (0, 0, 0));
}

/// O que sobrou de um pagamento é crédito, e já foi lançado. Quando paga outra conta, não pede lançamento de novo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn credito_lancado_nao_se_lanca_duas_vezes(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let conta = p.previsto(30_000, json!({})).await;
    let corpo = json!({ "versao": conta["versao"], "forma": "pix", "valor": 50_000 });
    p.certo(Financeiro, "POST", &format!("/caixa/{}/confirmar", s(&conta["id"])), corpo).await;
    let v = p.certo(Financeiro, "GET", "/receita-saude", Value::Null).await;
    let itens: Vec<Value> = v["itens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| json!({ "lancamento_id": x["lancamento_id"], "profissional_id": x["profissional_id"], "valor": x["valor"] }))
        .collect();
    assert_eq!(p.falta().await, (2, 50_000, 0));
    p.certo(Financeiro, "POST", "/receita-saude", json!({ "itens": itens })).await;
    // Usa uma parte, e depois o resto.
    for (valor, falta) in [(5_000, 0), (18_000, 3_000)] {
        let outra = p.previsto(valor, json!({})).await;
        let corpo = json!({ "versao": outra["versao"] });
        p.certo(Financeiro, "POST", &format!("/caixa/{}/credito", s(&outra["id"])), corpo).await;
        assert_eq!(p.falta().await, (0, 0, 0), "{valor}");
        if falta > 0 {
            assert_eq!(
                p.certo(Financeiro, "GET", "/receita-saude", Value::Null).await["itens"]
                    .as_array()
                    .unwrap()
                    .len(),
                3
            );
        }
    }
}
