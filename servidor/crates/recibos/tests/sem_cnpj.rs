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
    async fn versao(&self, l: &Value) -> i32 {
        sqlx::query_scalar("select versao from lancamentos where id = $1::uuid")
            .bind(s(&l["id"]))
            .fetch_one(&self.b.dono)
            .await
            .unwrap()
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

    let davi = p.outro_medico().await;

    // Os outros papéis de dinheiro saem sem ele.
    let orc = json!({ "paciente_id": p.b.casas[0].paciente, "profissional_id": davi, "titulo": "Plano",
        "itens": [{ "procedimento_id": p.consulta, "descricao": "Consulta", "quantidade": 1, "valor": 40_000 }] });
    let orc = p.certo(Gerencia, "POST", "/orcamentos", orc).await;
    let (st, t) = p.b.papel(0, Gerencia, &format!("/orcamentos/{}/papel", s(&orc["id"]))).await;
    assert!(st.is_success() && !t.contains(NO_PAPEL), "{st} {t}");

    // Trocou para o CNPJ sem dizer desde quando, como correção: vale para o que se lê agora.
    p.sql(&format!("update clinicas set cnpj = '12345678000195' where id = '{}'", p.b.casas[0].id)).await;
    let (_, t) = p.b.papel(0, Recepcao, &anual).await;
    assert!(!t.contains(NO_PAPEL) && t.contains("CNPJ 12.345.678/0001-95"), "{t}");
}

const DO_DAVI: &str = "39053344705";
const DO_DAVI_NO_PAPEL: &str = "390.533.447-05";

/// Sem CNPJ, quem recebeu é quem atendeu, com o CPF dele: no recibo, na segunda via, no do ano, no estorno, na lista e no
/// arquivo. Sem o CPF, o papel espera; nunca sai com o de outro.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn com_dois_medicos_recebe_quem_atendeu(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let (c, marina) = (p.b.casas[0].id, p.b.casas[0].profissional);
    let davi = p.outro_medico().await;
    let linha = p.atende(davi, 20_002).await;
    let l = p.pago(20_002, json!({ "producao": [linha] })).await;
    let emite = |l: &Value| json!({ "lancamentos": [l["id"]] });
    let anual = format!("/pacientes/{}/recibo-anual?ano={}", p.b.casas[0].paciente, &p.hoje[..4]);

    // Falta o CPF de quem atendeu. O da clínica é da dona, e não serve.
    let (st, v) = p.b.pede(0, Recepcao, "POST", "/recibos", Some(emite(&l))).await;
    assert_eq!((st.as_u16(), v["erro"]["codigo"].as_str()), (409, Some("falta_cpf_de_quem_atendeu")), "{v}");
    assert!(v["erro"]["mensagem"].as_str().unwrap().contains("Dr. Davi Arantes"), "{v}");
    assert_eq!(p.b.papel(0, Recepcao, &anual).await.0.as_u16(), 409);
    p.sql(&format!("insert into profissionais_ficha (clinica_id, profissional_id, cpf) values ('{c}', '{davi}', '{DO_DAVI}'), ('{c}', '{marina}', '{CPF}')")).await;

    let r = p.certo(Recepcao, "POST", "/recibos", emite(&l)).await;
    assert_eq!(r["recebeu_outro"], Value::Null);
    let d = p.devolve(&l, 1_002).await;
    let e = p.certo(Recepcao, "POST", "/recibos", emite(&d["devolucao"])).await;
    let do_recibo = format!("/recibos/{}/pdf", s(&r["id"]));
    for rota in [
        do_recibo.clone(),
        format!("{do_recibo}?via=2"),
        format!("/recibos/{}/pdf", s(&e["id"])),
        anual.clone(),
    ] {
        let (st, t) = p.b.papel(0, Recepcao, &rota).await;
        assert!(st.is_success(), "{rota}: {t}");
        assert!(
            t.contains(DO_DAVI_NO_PAPEL) && t.contains("CRM 654321 SP") && !t.contains(NO_PAPEL),
            "{rota}: {t}"
        );
    }
    let ano = &p.hoje[..4];
    let v = p.do_pagamento(&l).await;
    assert_eq!(v[0]["profissional_id"], json!(davi), "{v}");
    let a = p
        .certo(
            Financeiro,
            "GET",
            &format!("/receita-saude/arquivo?ano={ano}&profissional_id={davi}"),
            Value::Null,
        )
        .await;
    assert!(a["texto"].as_str().unwrap().contains(DO_DAVI), "{a}");

    // Os dois atenderam no mesmo pagamento: o papel diz quanto foi de cada um, e a soma é a mesma.
    let linhas = [p.atende(marina, 20_001).await, p.atende(davi, 10_000).await];
    let junto = p.pago(30_001, json!({ "producao": linhas })).await;
    let r = p.certo(Recepcao, "POST", "/recibos", emite(&junto)).await;
    let (_, t) = p.b.papel(0, Recepcao, &format!("/recibos/{}/pdf", s(&r["id"]))).await;
    for tem in [NO_PAPEL, DO_DAVI_NO_PAPEL, "200,01", "100,00"] {
        assert!(t.contains(tem), "sem {tem}: {t}");
    }
    // O do ano sai em duas partes, uma por pessoa, cada uma com a sua soma.
    let (_, t) = p.b.papel(0, Recepcao, &anual).await;
    for tem in [NO_PAPEL, DO_DAVI_NO_PAPEL, "200,01", "290,00", "Parte 1 de 2", "Parte 2 de 2"] {
        assert!(t.contains(tem), "sem {tem}: {t}");
    }

    // Pago sem atendimento, horário nem orçamento: com dois na casa, alguém diz de quem foi.
    let solto = p.pago(5_000, json!({})).await;
    assert_eq!(p.erro(Recepcao, "POST", "/recibos", emite(&solto)).await, (409, "falta_quem_atendeu".into()));
    let a = p
        .certo(
            Financeiro,
            "GET",
            &format!("/receita-saude/arquivo?ano={ano}&profissional_id={davi}"),
            Value::Null,
        )
        .await;
    assert!(
        a["fora"].as_array().unwrap().contains(&json!({ "porque": "quem_atendeu", "quantos": 1 })),
        "{a}"
    );
    let diz = format!("/pagamentos/{}/quem-atendeu", s(&solto["id"]));
    let quem = json!({ "profissional_id": davi });
    assert_eq!(p.erro(Enfermagem, "PUT", &diz, quem.clone()).await.0, 403);
    assert_eq!(
        p.b.pede(1, Gerencia, "PUT", &diz, Some(quem.clone())).await.0.as_u16(),
        404,
        "o vizinho disse"
    );
    let do_vizinho = json!({ "profissional_id": p.b.casas[1].profissional });
    assert_eq!(p.erro(Recepcao, "PUT", &diz, do_vizinho).await.0, 404);
    p.b.vai_e_volta(Recepcao, "PUT", &diz, quem.clone()).await;
    let v = p.certo(Recepcao, "PUT", &diz, quem.clone()).await;
    assert_eq!(
        (&v["recebeu"][0]["nome"], &v["recebeu"][0]["falta_cpf"]),
        (&json!("Dr. Davi Arantes"), &json!(false)),
        "{v}"
    );
    p.certo(Recepcao, "POST", "/recibos", emite(&solto)).await;
    assert_eq!(p.do_pagamento(&solto).await[0]["profissional_id"], json!(davi));
    // Dinheiro que entrou sem dizer de qual paciente também tem quem recebeu: o contador pergunta.
    let sem_nome = p.pago(3_000, json!({ "paciente_id": null })).await;
    let v = p
        .certo(Financeiro, "PUT", &format!("/pagamentos/{}/quem-atendeu", s(&sem_nome["id"])), quem.clone())
        .await;
    assert_eq!(v["recebeu"][0]["profissional_id"], json!(davi), "{v}");
    // O que o atendimento já diz não se escreve por cima.
    let ja = format!("/pagamentos/{}/quem-atendeu", s(&l["id"]));
    assert_eq!(p.erro(Recepcao, "PUT", &ja, quem).await, (409, "ja_se_sabe".into()));
}

/// A clínica passou a receber no CNPJ no meio do ano. O que entrou antes continua sendo do CPF: no recibo do ano, no aviso, na
/// lista e no arquivo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_entrou_no_cpf_continua_no_cpf_depois_do_cnpj(dono: PgPool) {
    apoio::poe_relogio(&dono).await;
    let p = Palco::novo(dono).await;
    let c = p.b.casas[0].id;
    let no_dia = async |dia: &str, valor: i64| {
        p.b.acerta(&format!("{dia} 12:00")).await;
        p.pago(valor, json!({ "vence_em": dia })).await
    };
    let antes = no_dia("2027-03-02", 40_000).await;
    let recibo = p.certo(Recepcao, "POST", "/recibos", json!({ "lancamentos": [antes["id"]] })).await;
    let sem_papel = no_dia("2027-06-30", 10_000).await;
    p.sql(&format!(
        "update clinicas set cnpj = '11222333000181' where id = '{c}'; \
         update clinica_ficha set recebe = '[{{\"desde\":null,\"cnpj\":null}},{{\"desde\":\"2027-07-01\",\"cnpj\":\"11222333000181\"}}]' where clinica_id = '{c}'"
    ))
    .await;
    let depois = no_dia("2027-07-01", 7_000).await;
    // Nota é só do que entrou no CNPJ: na lista e no pedido.
    p.sql(&format!(
        "insert into modulos_clinica (clinica_id, modulo, estado) values ('{c}', 'nota_fiscal', 'ligado')"
    ))
    .await;
    p.b.app.esquece_modulos(c).await;
    let v = p.certo(Financeiro, "GET", "/notas/por-fazer?de=2027-03-01&ate=2027-07-31", Value::Null).await;
    let itens = v["itens"].as_array().unwrap();
    assert_eq!((itens.len(), &itens[0]["id"], &v["no_cpf"]), (1, &depois["id"], &json!(2)), "{v}");
    for no_cpf in [json!([sem_papel["id"]]), json!([depois["id"], sem_papel["id"]])] {
        let nota = json!({ "lancamentos": no_cpf });
        assert_eq!(p.erro(Financeiro, "POST", "/notas", nota).await, (409, "entrou_no_cpf".into()));
    }

    assert_eq!(
        p.falta().await,
        (2, 50_000, 0),
        "o do CNPJ não é do Receita Saúde, e os do CPF continuam faltando"
    );
    let a = p
        .certo(
            Financeiro,
            "GET",
            &format!("/receita-saude/arquivo?ano=2027&profissional_id={}", p.b.casas[0].profissional),
            Value::Null,
        )
        .await;
    assert_eq!((&a["quantos"], &a["soma"]), (&json!(2), &json!(50_000)), "{a}");
    assert!(a["texto"].as_str().unwrap().contains(CPF));

    const DA_EMPRESA: &str = "11.222.333/0001-81";
    let (st, t) =
        p.b.papel(0, Recepcao, &format!("/pacientes/{}/recibo-anual?ano=2027", p.b.casas[0].paciente)).await;
    assert!(st.is_success(), "{t}");
    for tem in [NO_PAPEL, DA_EMPRESA, "500,00", "70,00", "570,00", "Parte 1 de 2", "Parte 2 de 2"] {
        assert!(t.contains(tem), "sem {tem}: {t}");
    }
    // O recibo novo de um pagamento antigo diz quem recebeu naquele dia; o de hoje, a empresa.
    let pdf = async |l: &Value| {
        let r = p.certo(Recepcao, "POST", "/recibos", json!({ "lancamentos": [l["id"]] })).await;
        p.b.papel(0, Recepcao, &format!("/recibos/{}/pdf", s(&r["id"]))).await.1
    };
    let t = pdf(&sem_papel).await;
    assert!(t.contains(NO_PAPEL) && !t.contains(DA_EMPRESA), "{t}");
    let t = pdf(&depois).await;
    assert!(!t.contains(NO_PAPEL) && t.contains(DA_EMPRESA), "{t}");
    let (_, t) = p.b.papel(0, Recepcao, &format!("/recibos/{}/pdf?via=2", s(&recibo["id"]))).await;
    assert!(t.contains(NO_PAPEL) && !t.contains(DA_EMPRESA), "{t}");
    // Um papel só não mistura os dois.
    let (um, outro) =
        (no_dia("2027-07-02", 1_000).await, p.pago(2_000, json!({ "vence_em": "2027-07-02" })).await);
    p.certo(Recepcao, "POST", "/recibos", json!({ "lancamentos": [um["id"], outro["id"]] })).await;
    p.sql(&format!("update clinica_ficha set recebe = '[{{\"desde\":null,\"cnpj\":null}},{{\"desde\":\"2027-07-03\",\"cnpj\":\"11222333000181\"}}]' where clinica_id = '{c}'")).await;
    let (a, b) = (no_dia("2027-07-02", 3_000).await, no_dia("2027-07-03", 4_000).await);
    let misto = json!({ "lancamentos": [a["id"], b["id"]] });
    assert_eq!(p.erro(Recepcao, "POST", "/recibos", misto).await, (422, "recebedores_diferentes".into()));
}

/// O recibo que já saiu no nome de outro não muda: a lista diz, e cancelar e refazer acerta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn recibo_no_nome_de_outro_aparece_e_se_refaz(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let (c, marina) = (p.b.casas[0].id, p.b.casas[0].profissional);
    let davi = p.outro_medico().await;
    p.sql(&format!("insert into profissionais_ficha (clinica_id, profissional_id, cpf) values ('{c}', '{davi}', '{DO_DAVI}'), ('{c}', '{marina}', '{CPF}')")).await;
    let linha = p.atende(davi, 20_002).await;
    let l = p.pago(20_002, json!({ "producao": [linha] })).await;
    let corpo = json!({ "lancamentos": [l["id"]] });
    let r = p.certo(Recepcao, "POST", "/recibos", corpo.clone()).await;
    // Como os de antes saíam: no nome da dona da clínica.
    p.sql(&format!(
        "set session_replication_role = replica; update recibos set dados = (dados - 'recebedores') || \
           jsonb_build_object('recebeu', jsonb_build_object('nome', 'Dra. Marina Falcão', 'cpf', '{CPF}', 'registro', null)) where id = '{}'; \
         set session_replication_role = origin", s(&r["id"])
    ))
    .await;
    let lista = format!("/recibos?paciente_id={}", p.b.casas[0].paciente);
    let v = p.certo(Recepcao, "GET", &lista, Value::Null).await;
    assert_eq!(
        v["itens"][0]["recebeu_outro"],
        json!({ "diz": "Dra. Marina Falcão", "foi": "Dr. Davi Arantes" }),
        "{v}"
    );
    // Só eles, de qualquer mês, para a gerência acertar de uma vez.
    let certo = p.pago(900, json!({ "producao": [p.atende(marina, 900).await] })).await;
    p.certo(Recepcao, "POST", "/recibos", json!({ "lancamentos": [certo["id"]] })).await;
    let deles = async || {
        let v = p.certo(Gerencia, "GET", "/recibos?outro=true&limite=3000", Value::Null).await;
        v["itens"].as_array().unwrap().iter().map(|i| i["id"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(deles().await, [r["id"].clone()]);
    assert_eq!(p.erro(Recepcao, "GET", "/recibos?outro=true", Value::Null).await.0, 403);
    let v = p.b.pede(1, Gerencia, "GET", "/recibos?outro=true", None).await.1;
    assert_eq!(v["itens"], json!([]), "o vizinho viu");
    let (_, t) = p.b.papel(0, Recepcao, &format!("/recibos/{}/pdf", s(&r["id"]))).await;
    assert!(t.contains(NO_PAPEL) && !t.contains(DO_DAVI_NO_PAPEL), "o papel dado não muda: {t}");
    let c =
        json!({ "motivo": "Saiu no nome de outra pessoa", "pin": PIN, "refazer": {}, "versao": r["versao"] });
    p.certo(Gerencia, "POST", &format!("/recibos/{}/cancelar", s(&r["id"])), c).await;
    let v = p.certo(Recepcao, "GET", &lista, Value::Null).await;
    assert!(v["itens"].as_array().unwrap().iter().all(|i| i["recebeu_outro"].is_null()), "{v}");
    assert!(deles().await.is_empty());
    let vale = v["itens"].as_array().unwrap().iter().find(|i| i["refaz"] == r["id"]).unwrap();
    let (_, t) = p.b.papel(0, Recepcao, &format!("/recibos/{}/pdf", s(&vale["id"]))).await;
    assert!(t.contains(DO_DAVI_NO_PAPEL), "{t}");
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
            t.lines().filter(|l| !l.trim_start().starts_with("//")).any(|l| {
                ["Recebedor", "recebedor:", "recebedores:", ".recebedor"].iter().any(|u| l.contains(u))
            })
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
        assert!(["recibo", "parte-do-ano", "estorno"].contains(&nome), "{nome} leva o CPF de quem recebe");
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
    assert_eq!(p.falta().await, (1, 50_000, 0), "um Pix só, um lançamento só");
    p.certo(Financeiro, "POST", "/receita-saude", json!({ "itens": itens })).await;
    // Usa uma parte, e depois o resto.
    for valor in [5_000, 18_000] {
        let outra = p.previsto(valor, json!({})).await;
        let corpo = json!({ "versao": outra["versao"] });
        p.certo(Financeiro, "POST", &format!("/caixa/{}/credito", s(&outra["id"])), corpo).await;
        assert_eq!(p.falta().await, (0, 0, 0), "{valor}");
        let v = p.certo(Financeiro, "GET", "/receita-saude?ver=lancado", Value::Null).await;
        assert_eq!(v["itens"].as_array().unwrap().len(), 1, "{v}");
    }
}

/// Trazido em aberto e pago aqui conta em tudo. O que já veio pago foi lançado no sistema de antes.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_conta_trazida_e_paga_aqui_entra_no_receita_saude_e_na_nota(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let (la, aqui) = (p.previsto(20_000, json!({})).await, p.previsto(30_000, json!({})).await);
    p.sql(&format!(
        "with i as (insert into importacoes (clinica_id, id, tipo, arquivo, colunas, total, criada_por) \
             values ('{0}', '{1}', 'pacientes', 'contas.csv', '[]', 2, '{2}') returning id) \
         update lancamentos l set trazido_de = i.id, trazida_linha = case when l.id = '{3}' then 1 else 2 end from i where l.id in ('{3}', '{4}'); \
         update lancamentos set situacao = 'confirmado', forma = 'pix', confirmado_por = '{2}', \
             confirmado_em = (dia + time '12:00') at time zone 'America/Sao_Paulo' where id = '{3}'",
        p.b.casas[0].id,
        novo_id(),
        p.b.casas[0].pessoas[&Gerencia].id,
        s(&la["id"]),
        s(&aqui["id"])
    ))
    .await;
    let corpo = json!({ "versao": aqui["versao"], "forma": "pix" });
    p.certo(Financeiro, "POST", &format!("/caixa/{}/confirmar", s(&aqui["id"])), corpo).await;
    assert_eq!(p.falta().await, (1, 30_000, 0));
    let v =
        p.certo(Financeiro, "GET", &format!("/notas/por-fazer?de={0}&ate={0}", p.hoje), Value::Null).await;
    assert_eq!(v["itens"], json!([]), "entrou no CPF, e nota é de empresa");
    p.sql(&format!(
        "update clinicas set cnpj = '11222333000181' where id = '{0}'; \
         update clinica_ficha set recebe = '[{{\"desde\":null,\"cnpj\":\"11222333000181\"}}]' where clinica_id = '{0}'",
        p.b.casas[0].id
    ))
    .await;
    let v =
        p.certo(Financeiro, "GET", &format!("/notas/por-fazer?de={0}&ate={0}", p.hoje), Value::Null).await;
    let valores: Vec<&Value> = v["itens"].as_array().unwrap().iter().map(|i| &i["valor"]).collect();
    assert_eq!(valores, [&json!(30_000)], "{v}");
}

/// Recibo de R$ 500 numa conta de R$ 420: os R$ 80 pagam a volta sem cancelar o recibo, e nenhum papel conta duas vezes.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_credito_com_recibo_paga_a_volta_e_nada_conta_duas_vezes(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let conta = p.previsto(42_000, json!({})).await;
    let corpo = json!({ "versao": conta["versao"], "forma": "pix", "valor": 50_000 });
    p.certo(Financeiro, "POST", &format!("/caixa/{}/confirmar", s(&conta["id"])), corpo).await;
    let sobra: Uuid = sqlx::query_scalar("select id from lancamentos where credito_de is not null")
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    let recibo = p.certo(Recepcao, "POST", "/recibos", json!({ "lancamentos": [conta["id"], sobra] })).await;
    assert_eq!(recibo["valor"], 50_000);

    let volta = p.previsto(9_000, json!({})).await;
    let usa = format!("/caixa/{}/credito", s(&volta["id"]));
    p.b.vai_e_volta(Recepcao, "POST", &usa, json!({ "versao": volta["versao"] })).await;
    let volta = json!({ "id": volta["id"], "versao": p.versao(&volta).await });
    let v = p.certo(Recepcao, "POST", &usa, json!({ "versao": volta["versao"] })).await;
    assert_eq!((&v["usado"], &v["falta"]["valor"]), (&json!(8_000), &json!(1_000)), "{v}");

    // O recibo continua o mesmo, responde pela volta, e ela não ganha outro.
    let do_mesmo = format!("/recibos?lancamento_id={}", s(&volta["id"]));
    let l = p.certo(Recepcao, "GET", &do_mesmo, Value::Null).await;
    assert_eq!((&l["itens"][0]["id"], &l["itens"][0]["cancelado_em"]), (&recibo["id"], &Value::Null), "{l}");
    let outro = json!({ "lancamentos": [volta["id"]] });
    assert_eq!(p.erro(Recepcao, "POST", "/recibos", outro.clone()).await, (409, "ja_tem_recibo".into()));
    let anual = format!("/pacientes/{}/pagamentos?ano={}", p.b.casas[0].paciente, &p.hoje[..4]);
    let v = p.certo(Recepcao, "GET", &anual, Value::Null).await;
    assert_eq!((v["pagadores"].as_array().unwrap().len(), &v["pagadores"][0]["total"]), (1, &json!(50_000)));
    assert!(v["itens"].as_array().unwrap().iter().all(|i| i["recibo"] == recibo["numero"]), "{v}");
    assert_eq!(p.falta().await, (1, 50_000, 0));
    assert_eq!(p.do_pagamento(&volta).await[0]["valor"], 50_000);

    // O dinheiro da volta está no recibo: ela não se cancela antes dele. E o recibo se refaz inteiro.
    let versao = p.versao(&volta).await;
    let corpo = json!({ "versao": versao, "motivo": "Engano", "pin": PIN });
    let cancela = format!("/caixa/{}/cancelar", s(&volta["id"]));
    assert_eq!(p.erro(Financeiro, "POST", &cancela, corpo).await, (409, "tem_recibo".into()));
    let corpo = json!({ "versao": recibo["versao"], "motivo": "Nome errado", "pin": PIN, "refazer": {} });
    let v = p.certo(Financeiro, "POST", &format!("/recibos/{}/cancelar", s(&recibo["id"])), corpo).await;
    assert_eq!(v["novo"]["valor"], 50_000, "{v}");
    assert_eq!(p.erro(Recepcao, "POST", "/recibos", outro).await, (409, "ja_tem_recibo".into()));
}

/// Cancelar pagamento de mês fechado segue o mês aberto: primeiro o recibo, que diz o valor cheio, depois o dinheiro.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_recibo_de_mes_fechado_sai_antes_do_dinheiro(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let l = p.pago(38_667, json!({})).await;
    p.sql(&format!(
        "set session_replication_role = replica; \
         update lancamentos set dia = (date_trunc('month', '{1}'::date) - interval '1 day')::date where id = '{2}'; \
         set session_replication_role = origin; \
         insert into caixa_fechamentos (clinica_id, id, mes, entrou, saiu, taxas, fechado_por) \
         select '{0}', '{3}', date_trunc('month', dia)::date, 38667, 0, 0, '{4}' from lancamentos where id = '{2}'",
        p.b.casas[0].id,
        p.hoje,
        s(&l["id"]),
        novo_id(),
        p.b.casas[0].pessoas[&Gerencia].id
    ))
    .await;
    let r = p.certo(Recepcao, "POST", "/recibos", json!({ "lancamentos": [l["id"]] })).await;
    let corpo = json!({ "versao": p.versao(&l).await, "motivo": "Lançado errado", "pin": PIN });
    let cancela = format!("/caixa/{}/cancelar", s(&l["id"]));
    assert_eq!(p.erro(Financeiro, "POST", &cancela, corpo.clone()).await, (409, "tem_recibo".into()));
    let tira = json!({ "versao": r["versao"], "motivo": "Lançado errado", "pin": PIN });
    p.certo(Financeiro, "POST", &format!("/recibos/{}/cancelar", s(&r["id"])), tira).await;
    let v = p.certo(Financeiro, "POST", &cancela, corpo).await;
    assert_eq!((&v["devolvido"], &v["acerto"]["valor"]), (&json!(38_667), &json!(38_667)), "{v}");
}

/// O dia dito no balcão é o do recibo, do ano e da Receita.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_dia_do_dinheiro_vale_no_recibo_e_na_receita(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let ontem: String = sqlx::query_scalar("select to_char($1::date - 1, 'YYYY-MM-DD')")
        .bind(&p.hoje)
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    let l = p.previsto(30_000, json!({})).await;
    let corpo = json!({ "versao": l["versao"], "forma": "pix", "dia": ontem });
    p.certo(Recepcao, "POST", &format!("/caixa/{}/confirmar", s(&l["id"])), corpo).await;
    assert_eq!(p.do_pagamento(&l).await[0]["dia"], json!(ontem));
    let r = p.certo(Recepcao, "POST", "/recibos", json!({ "lancamentos": [l["id"]] })).await;
    assert_eq!(r["pago_em"], json!(ontem));
    let anual = format!("/pacientes/{}/pagamentos?ano={}", p.b.casas[0].paciente, &ontem[..4]);
    assert_eq!(p.certo(Recepcao, "GET", &anual, Value::Null).await["itens"][0]["dia"], json!(ontem));
}

/// O arquivo leva só o que está completo e nunca foi lançado, e diz por que o resto ficou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_arquivo_da_receita_leva_o_que_falta_lancar(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let c = &p.b.casas[0];
    let rota = format!("/receita-saude/arquivo?ano={}&profissional_id={}", &p.hoje[..4], c.profissional);
    let ja = p.pago(11_100, json!({})).await;
    let marca = json!({ "itens": [{ "lancamento_id": ja["id"], "profissional_id": c.profissional, "valor": 11_100 }] });
    p.certo(Recepcao, "POST", "/receita-saude", marca).await;
    p.devolve(&ja, 100).await;
    p.pago(40_050, json!({})).await;
    let sem = novo_id();
    p.sql(&format!("insert into pacientes (clinica_id, id, nome) select clinica_id, '{sem}', 'Sem CPF' from pacientes where id = '{}'", c.paciente)).await;
    p.pago(9_000, json!({ "paciente_id": sem })).await;

    assert_eq!(p.erro(Recepcao, "GET", &rota, Value::Null).await.0, 403);
    let (st, _) = p.b.pede(1, Gerencia, "GET", &rota, None).await;
    assert_eq!(st.as_u16(), 404);
    let v = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    let dia = format!("{}/{}/{}", &p.hoje[8..], &p.hoje[5..7], &p.hoje[..4]);
    assert_eq!(
        v["texto"],
        format!(
            "{dia};R01.001.001;225;400,50;;Atendimento medico;PF;11144477735;11144477735;;;;;S;{CPF};\r\n"
        )
    );
    assert_eq!((&v["quantos"], &v["soma"], &v["restam"]), (&json!(1), &json!(40_050), &json!(0)));
    assert_eq!(
        v["fora"],
        json!([{ "porque": "cpf_de_quem_pagou", "quantos": 1 }, { "porque": "mudou", "quantos": 1 }])
    );
    // O que foi no arquivo se marca com o que ele devolve.
    p.certo(Recepcao, "POST", "/receita-saude", json!({ "itens": v["itens"] })).await;
    assert_eq!(p.certo(Financeiro, "GET", &rota, Value::Null).await["quantos"], 0);

    // Enfermagem atende na casa médica e não é profissão do Receita Saúde: nem o botão, nem linha com ocupação de médico.
    p.pago(5_000, json!({})).await;
    let oferece = async || {
        p.certo(Financeiro, "GET", "/receita-saude?ver=falta", Value::Null).await["arquivos"].clone()
    };
    assert_eq!(oferece().await.as_array().unwrap().len(), 1);
    p.sql(&format!("update profissionais set conselho = 'COREN 112233 SP' where id = '{}'", c.profissional))
        .await;
    assert_eq!(oferece().await, json!([]));
    assert_eq!(p.erro(Financeiro, "GET", &rota, Value::Null).await, (409, "sem_receita_saude".into()));

    // Com dois na casa, o CPF é o da ficha de cada um.
    let davi = p.outro_medico().await;
    let dele = format!("/receita-saude/arquivo?ano={}&profissional_id={davi}", &p.hoje[..4]);
    assert_eq!(p.erro(Financeiro, "GET", &dele, Value::Null).await, (409, "falta_cpf".into()));
    let velho = format!("/receita-saude/arquivo?ano=2024&profissional_id={}", c.profissional);
    assert_eq!(p.erro(Financeiro, "GET", &velho, Value::Null).await, (422, "ano_invalido".into()));
}

/// A lista vem em páginas, com a conta do total, e nenhuma linha some nem se repete entre elas.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_lista_do_receita_saude_vem_em_paginas(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let c = &p.b.casas[0];
    p.sql(&format!(
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, \
           confirmado_por, paciente_id, criado_por) select a.clinica_id, gen_random_uuid(), 'entrada', 'confirmado', 'Consulta', 'atendimentos', \
           1000 + n, 'pix', d.dia, d.dia, now(), '{2}', a.id, '{2}' \
         from pacientes a, generate_series(1, 130) n cross join lateral (select '{0}'::date - n / 9 as dia) d where a.id = '{1}'",
        p.hoje, c.paciente, c.pessoas[&Gerencia].id
    ))
    .await;
    let pega = async |rota: &str| p.certo(Financeiro, "GET", rota, Value::Null).await;
    let ids = |v: &Value| -> Vec<(String, String)> {
        let v = v["itens"].as_array().unwrap();
        v.iter().map(|x| (s(&x["dia"]).to_owned(), s(&x["lancamento_id"]).to_owned())).collect()
    };
    let v = pega("/receita-saude?ver=falta").await;
    assert_eq!(
        (v["itens"].as_array().unwrap().len(), &v["falta"], &v["lancados"]),
        (100, &json!(130), &json!(0))
    );
    let do_ano = |v: &Value| {
        v["arquivos"].as_array().unwrap().iter().map(|a| a["quantos"].as_i64().unwrap()).sum::<i64>()
    };
    assert_eq!(do_ano(&v), 130);
    let mut todos = ids(&v);
    let v = pega(&format!("/receita-saude?ver=falta&depois={}", s(&v["proximo"]))).await;
    assert_eq!(
        (v["itens"].as_array().unwrap().len(), &v["proximo"], &v["falta"]),
        (30, &Value::Null, &Value::Null)
    );
    todos.extend(ids(&v));
    let mut em_ordem = todos.clone();
    em_ordem.sort();
    em_ordem.dedup();
    assert_eq!((em_ordem.len(), &em_ordem), (130, &todos), "do mais antigo ao mais novo, sem repetir");
    assert_eq!(p.falta().await, (130, (1001..=1130).sum(), 0));

    // O que já foi lançado vem do mais novo ao mais antigo.
    p.sql(
        "insert into receita_saude_marcas (clinica_id, id, lancamento_id, profissional_id, valor, lancado_em, por) \
           select l.clinica_id, gen_random_uuid(), l.id, p.id, l.valor, l.dia, l.criado_por from lancamentos l \
           join profissionais p on p.clinica_id = l.clinica_id where l.descricao = 'Consulta' and l.valor between 1001 and 1130",
    )
    .await;
    assert_eq!(p.falta().await, (0, 0, 0));
    let v = pega("/receita-saude?ver=lancado&quantos=120").await;
    assert_eq!((&v["falta"], &v["lancados"], &v["arquivos"]), (&json!(0), &json!(130), &json!([])));
    let mut feitos = ids(&v);
    let v = pega(&format!("/receita-saude?ver=lancado&quantos=120&depois={}", s(&v["proximo"]))).await;
    feitos.extend(ids(&v));
    em_ordem.reverse();
    assert_eq!(feitos, em_ordem);
    assert_eq!(
        p.erro(Financeiro, "GET", "/receita-saude?depois=x", Value::Null).await,
        (422, "cursor_invalido".into())
    );
    assert_eq!(
        p.erro(Financeiro, "GET", "/receita-saude?ver=x", Value::Null).await,
        (422, "ver_invalido".into())
    );
    let (_, v) = p.b.pede(1, Gerencia, "GET", "/receita-saude?ver=lancado", None).await;
    assert_eq!((&v["itens"], &v["lancados"]), (&json!([]), &json!(0)), "o vizinho não vê");
}

/// O convênio paga à clínica, não é a pessoa que paga: nem o que ele depositou nem o imposto que ele reteve vão à Receita.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pagamento_de_convenio_nao_vai_ao_receita_saude(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let (c, convenio) = (&p.b.casas[0], novo_id());
    p.sql(&format!(
        "insert into convenios (clinica_id, id, nome) values ('{}', '{convenio}', 'Cedro Saúde')",
        c.id
    ))
    .await;
    for (valor, quem, forma) in [(21_000, format!("'{convenio}'"), "pix"), (1_000, "null".into(), "convenio")]
    {
        p.sql(&format!(
            "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, \
               confirmado_por, paciente_id, convenio_id, criado_por) values ('{0}', '{1}', 'entrada', 'confirmado', 'Consulta', 'convenios', \
               {valor}, '{forma}', '{2}', '{2}', now(), '{3}', '{4}', {quem}, '{3}')",
            c.id,
            novo_id(),
            p.hoje,
            c.pessoas[&Gerencia].id,
            c.paciente
        ))
        .await;
    }
    assert_eq!(p.falta().await, (0, 0, 0));
    let v = p.certo(Financeiro, "GET", "/receita-saude", Value::Null).await;
    assert_eq!((&v["itens"], &v["falta"]), (&json!([]), &json!(0)));
    // O que a pessoa pagou do bolso continua indo.
    p.pago(5_000, json!({})).await;
    assert_eq!(p.falta().await, (1, 5_000, 0));
}
