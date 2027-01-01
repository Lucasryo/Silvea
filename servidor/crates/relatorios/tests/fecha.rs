//! O mês do caixa fechado: os números e a pasta do contador não mudam mais, e o que vem depois cai no mês aberto.
#![allow(clippy::unwrap_used)]
use std::io::Read as _;

use apoio::{Banca, PIN};
use nucleo::{
    Cargo::{self, Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
    desfazer::Motor,
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const NOV: &str = "2026-11";

struct Palco {
    b: Banca,
    consulta: Uuid,
}

impl Palco {
    /// Hoje é 30 de novembro de 2026.
    async fn novo(dono: PgPool) -> Self {
        apoio::poe_relogio(&dono).await;
        let b = Banca::nova_com(dono, |app| {
            let motor = Motor::novo(vec![financeiro::area(), relatorios::area()]);
            financeiro::rotas()
                .merge(relatorios::rotas())
                .merge(nucleo::desfazer::rotas(motor.clone()))
                .layer(axum::middleware::from_fn_with_state((app.clone(), motor), nucleo::desfazer::camada))
                .with_state(app)
        })
        .await;
        b.acerta("2026-11-30 15:00").await;
        // A sessão parada desde outro dia pede para entrar de novo: quem volta em dezembro passou por aqui.
        for n in [0, 1] {
            let (st, _) = b.pede(n, Gerencia, "GET", "/caixa/mes?mes=2026-11", None).await;
            assert!(st.is_success());
        }
        let consulta = novo_id();
        sqlx::query(
            "insert into procedimentos (clinica_id, id, nome, preco) values ($1, $2, 'Consulta', 40000)",
        )
        .bind(b.casas[0].id)
        .bind(consulta)
        .execute(&b.dono)
        .await
        .unwrap();
        Self { b, consulta }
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
    async fn lanca(&self, tipo: &str, valor: i64, mais: Value) -> Value {
        let mut c =
            json!({ "tipo": tipo, "descricao": "Consulta", "valor": valor, "vence_em": "2026-11-30" });
        c.as_object_mut().unwrap().extend(mais.as_object().unwrap().clone());
        self.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone()
    }
    async fn confirma(&self, l: &Value, forma: &str, taxa: i64) -> Value {
        let corpo = json!({ "versao": l["versao"], "forma": forma, "taxa": taxa });
        self.certo(Financeiro, "POST", &format!("/caixa/{}/confirmar", s(&l["id"])), corpo).await
    }
    async fn pago(&self, valor: i64, mais: Value) -> Value {
        let l = self.lanca("entrada", valor, mais).await;
        self.confirma(&l, "pix", 0).await
    }
    fn do_paciente(&self) -> Value {
        json!({ "paciente_id": self.b.casas[0].paciente })
    }
    async fn cancela(&self, l: &Value) -> (u16, Value) {
        let corpo = json!({ "versao": l["versao"], "pin": PIN, "motivo": "Lançado duas vezes" });
        let (st, v) = self
            .b
            .pede(0, Financeiro, "POST", &format!("/caixa/{}/cancelar", s(&l["id"])), Some(corpo))
            .await;
        (st.as_u16(), v)
    }
    async fn mes(&self, mes: &str) -> Value {
        self.certo(Financeiro, "GET", &format!("/caixa/mes?mes={mes}"), Value::Null).await
    }
    fn fechar(mes: &str, conferido: &Value) -> Value {
        json!({ "mes": mes, "pin": PIN, "conferido": conferido })
    }
    async fn fecha(&self, mes: &str) -> Value {
        let sobra = self.mes(mes).await["sobra"].clone();
        self.certo(Financeiro, "POST", "/caixa/mes/fechar", Self::fechar(mes, &sobra)).await
    }
    /// A entrada e a saída do mês, como a tela do Caixa soma.
    async fn caixa(&self, mes: &str, fim: u8) -> (i64, i64) {
        let v =
            self.certo(Financeiro, "GET", &format!("/caixa?de={mes}-01&ate={mes}-{fim}"), Value::Null).await;
        (v["somas"]["entrou"].as_i64().unwrap(), v["somas"]["saiu"].as_i64().unwrap())
    }
    /// Os arquivos da pasta do contador, menos o PDF, que leva a hora em que saiu.
    async fn pasta(&self, mes: &str) -> Vec<(String, String)> {
        let corpo = json!({ "mes": mes, "pin": PIN }).to_string().into_bytes();
        let (st, _, bytes) = self.b.pede_arquivo(0, Financeiro, "POST", "/contador", corpo).await;
        assert!(st.is_success(), "{}", String::from_utf8_lossy(&bytes));
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut v = vec![];
        for i in 0..z.len() {
            let mut a = z.by_index(i).unwrap();
            if !a.name().unwrap().ends_with(".pdf") {
                let (nome, mut t) = (a.name().unwrap().into_owned(), String::new());
                a.read_to_string(&mut t).unwrap();
                v.push((nome, t));
            }
        }
        v
    }
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn fecha_com_pin_e_reabre_com_motivo(dono: PgPool) {
    let p = Palco::novo(dono).await;
    p.pago(30_000, p.do_paciente()).await;
    let corpo = Palco::fechar(NOV, &json!(30_000));
    for c in [Recepcao, Enfermagem, Profissional] {
        assert_eq!(p.erro(c, "GET", "/caixa/mes?mes=2026-11", Value::Null).await.0, 403, "{c:?}");
        assert_eq!(p.erro(c, "POST", "/caixa/mes/fechar", corpo.clone()).await.0, 403, "{c:?}");
        let abre = json!({ "mes": NOV, "pin": PIN, "motivo": "Errei" });
        assert_eq!(p.erro(c, "POST", "/caixa/mes/reabrir", abre).await.0, 403, "{c:?}");
    }
    assert_eq!(p.mes(NOV).await["corre"], true);
    assert_eq!(
        p.erro(Financeiro, "POST", "/caixa/mes/fechar", corpo.clone()).await,
        (422, "mes_invalido".into())
    );
    p.b.acerta("2026-12-02 09:00").await;
    let mal = json!({ "mes": NOV, "pin": "1111", "conferido": 30_000 });
    assert!(p.erro(Financeiro, "POST", "/caixa/mes/fechar", mal).await.0 >= 400);
    let outro = Palco::fechar(NOV, &json!(29_999));
    assert_eq!(p.erro(Financeiro, "POST", "/caixa/mes/fechar", outro).await, (409, "total_mudou".into()));

    let v = p.certo(Financeiro, "POST", "/caixa/mes/fechar", corpo.clone()).await;
    assert_eq!((&v["entrou"], &v["sobra"], &v["corre"]), (&json!(30_000), &json!(30_000), &json!(false)));
    assert!(v["fechado"]["id"].is_string(), "{v}");
    // Dois cliques, um fechamento.
    let de_novo = p.certo(Financeiro, "POST", "/caixa/mes/fechar", corpo.clone()).await;
    assert_eq!(de_novo["fechado"], v["fechado"]);
    // O vizinho não vê nem reabre o mês dos outros.
    let (_, n) = p.b.pede(1, Gerencia, "GET", "/caixa/mes?mes=2026-11", None).await;
    assert_eq!((&n["fechado"], &n["entrou"]), (&Value::Null, &json!(0)), "{n}");
    let abre = json!({ "mes": NOV, "pin": PIN, "motivo": "Faltou uma conta" });
    let (st, n) = p.b.pede(1, Gerencia, "POST", "/caixa/mes/reabrir", Some(abre.clone())).await;
    assert_eq!((st.as_u16(), &n["erro"]["codigo"]), (409, &json!("mes_aberto")));
    assert!(p.mes(NOV).await["fechado"].is_object());

    let sem = json!({ "mes": NOV, "pin": PIN });
    assert_eq!(p.erro(Financeiro, "POST", "/caixa/mes/reabrir", sem).await, (422, "falta_motivo".into()));
    let v = p.certo(Financeiro, "POST", "/caixa/mes/reabrir", abre).await;
    assert_eq!((&v["fechado"], &v["reabertos"][0]["motivo"]), (&Value::Null, &json!("Faltou uma conta")));
    // Reaberto não volta a fechar sozinho: a conta pode ser outra.
    let (_, previa) = p.b.volta(0, Gerencia, p.b.passo(0).await, "desfazer").await;
    assert_eq!(
        (&previa["pode"], &previa["no_lugar"]["acao"]),
        (&json!(false), &json!("fechar_caixa")),
        "{previa}"
    );

    // Desfazer o fechamento é reabrir, com PIN e motivo; refazer pede para fechar de novo.
    p.certo(Financeiro, "POST", "/caixa/mes/fechar", corpo).await;
    let passo = p.b.passo(0).await;
    let (_, previa) = p.b.pede(0, Gerencia, "GET", &format!("/passos/{passo}/desfazer"), None).await;
    assert_eq!((&previa["pede"]["pin"], &previa["pede"]["motivo"]), (&json!(true), &json!(true)), "{previa}");
    assert!(p.b.volta(0, Gerencia, passo, "desfazer").await.0.is_success());
    let v = p.mes(NOV).await;
    assert_eq!((&v["fechado"], v["reabertos"].as_array().unwrap().len()), (&Value::Null, 2), "{v}");
    let (_, previa) = p.b.volta(0, Gerencia, passo, "refazer").await;
    assert_eq!(previa["pode"], false, "{previa}");
}

/// Cancelar em dezembro um pagamento de novembro: novembro continua igual, no caixa e na pasta, e o dinheiro sai em
/// dezembro.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cancelar_pagamento_de_mes_fechado_acerta_no_mes_aberto(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let marina = p.b.casas[0].profissional;
    let atende = json!({ "profissional_id": marina, "paciente_id": p.b.casas[0].paciente, "procedimento_id": p.consulta });
    let feito = p.certo(Gerencia, "POST", "/producao", atende).await;
    let mut mais = p.do_paciente();
    mais["producao"] = json!([feito["id"]]);
    let l = p.pago(40_000, mais).await;
    let outra = p.pago(10_000, p.do_paciente()).await;
    let luz = p.lanca("saida", 5_000, json!({ "descricao": "Luz" })).await;
    let luz = p.confirma(&luz, "pix", 0).await;
    let espera = p.lanca("entrada", 7_000, p.do_paciente()).await;
    p.b.acerta("2026-12-02 09:00").await;
    p.fecha(NOV).await;
    let (numeros, pasta, caixa) = (p.mes(NOV).await, p.pasta(NOV).await, p.caixa(NOV, 30).await);
    assert_eq!(caixa, (50_000, 5_000));
    assert!(pasta.iter().any(|(n, t)| n == "LEIA-ME.txt" && t.contains("Mês fechado em ")));

    let (st, v) = p.cancela(&l).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!((&v["situacao"], &v["devolvido"]), (&json!("confirmado"), &json!(40_000)));
    assert_eq!((&v["acerto"]["dia"], &v["acerto"]["valor"]), (&json!("2026-12-02"), &json!(40_000)));
    let (_, de_novo) = p.cancela(&l).await;
    assert_eq!(de_novo["acerto"], v["acerto"], "dois cliques, um acerto");
    assert_eq!(p.caixa("2026-12", 31).await, (0, 40_000));
    // O atendimento volta a esperar pagamento, como em qualquer cancelamento.
    let volta: String = sqlx::query_scalar("select situacao from producao where id = $1")
        .bind(s(&feito["id"]).parse::<Uuid>().unwrap())
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    assert_eq!(volta, "aguarda");
    // Uma saída de mês fechado não tem devolução: a tela diz o caminho.
    let (st, v) = p.cancela(&luz).await;
    assert_eq!((st, &v["erro"]["codigo"]), (409, &json!("caixa_fechado")));
    // O que ainda não entrou pode mudar de dia, e entra no mês aberto.
    p.confirma(&espera, "pix", 0).await;
    assert_eq!(p.caixa("2026-12", 31).await, (7_000, 40_000));

    assert_eq!(p.caixa(NOV, 30).await, caixa);
    assert_eq!(p.mes(NOV).await, numeros);
    assert_eq!(p.pasta(NOV).await, pasta);

    // Trocar a forma mudaria o que o contador levou.
    let troca = json!({ "versao": outra["versao"], "forma": "credito", "taxa": 300, "motivo": "Era cartão" });
    let rota = format!("/caixa/{}/forma", s(&outra["id"]));
    assert_eq!(p.erro(Financeiro, "POST", &rota, troca).await, (409, "caixa_fechado".into()));

    // O acerto se desfaz, e o pagamento volta a valer inteiro.
    let (st, _) = p.cancela(&outra).await;
    assert_eq!(st, 200);
    let passo = p.b.passo(0).await;
    assert!(p.b.volta(0, Gerencia, passo, "desfazer").await.0.is_success());
    assert_eq!(p.caixa("2026-12", 31).await, (7_000, 40_000));
}

/// Pago em duas formas, volta cada uma pela sua; o que já tinha voltado não volta de novo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_acerto_do_mes_fechado_segue_as_formas_e_o_que_ja_voltou(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let l = p.pago(10_000, p.do_paciente()).await;
    let corpo = json!({ "versao": l["versao"], "motivo": "Metade no cartão",
        "partes": [{ "forma": "pix", "valor": 4_000 }, { "forma": "credito", "valor": 6_000, "taxa": 200 }] });
    let v = p.certo(Financeiro, "POST", &format!("/caixa/{}/dividir", s(&l["id"])), corpo).await;
    let cartao = v["itens"][1].clone();
    let corpo = json!({ "versao": cartao["versao"], "valor": 1_000, "forma": "credito", "pin": PIN, "motivo": "Parte" });
    let d = p.certo(Financeiro, "POST", &format!("/caixa/{}/devolver", s(&cartao["id"])), corpo).await;
    p.b.acerta("2026-12-02 09:00").await;
    p.fecha(NOV).await;
    let (st, v) = p.cancela(&d["pagamento"]).await;
    assert_eq!(st, 200, "{v}");
    let voltou: Vec<(String, i64)> = sqlx::query_as(
        "select forma, sum(valor)::bigint from lancamentos where estorno_de is not null and dia = '2026-12-02' group by 1 order by 1",
    )
    .fetch_all(&p.b.dono)
    .await
    .unwrap();
    assert_eq!(voltou, [("credito".into(), 5_000), ("pix".into(), 4_000)]);
}

/// Com imposto retido junto, o acerto seria maior do que o dinheiro que voltou: pede para reabrir.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn imposto_retido_de_mes_fechado_pede_para_reabrir(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let l = p.pago(21_000, json!({})).await;
    sqlx::query(
        "with v as (select * from lancamentos where id = $1), \
         saiu as (insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, criado_por) \
           select clinica_id, $2, 'saida', 'confirmado', 'ISS retido', 'impostos', 1000, 'convenio', dia, dia, confirmado_em, criado_por, criado_por from v) \
         insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, criado_por, parte_de, retido_em) \
           select clinica_id, $3, 'entrada', 'confirmado', 'ISS retido', categoria, 1000, 'convenio', dia, dia, confirmado_em, criado_por, criado_por, id, $2 from v",
    )
    .bind(s(&l["id"]).parse::<Uuid>().unwrap())
    .bind(novo_id())
    .bind(novo_id())
    .execute(&p.b.dono)
    .await
    .unwrap();
    p.b.acerta("2026-12-02 09:00").await;
    p.fecha(NOV).await;
    let (st, v) = p.cancela(&l).await;
    assert_eq!((st, &v["erro"]["codigo"]), (409, &json!("caixa_fechado")), "{v}");
    assert!(s(&v["erro"]["mensagem"]).contains("reabra o mês"), "{v}");
}

/// O crédito de novembro que paga uma conta em dezembro é o mesmo dinheiro: novembro não muda, e a pessoa não perde o
/// crédito por causa do mês fechado.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn credito_de_mes_fechado_ainda_paga_conta(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let l = p.lanca("entrada", 10_000, p.do_paciente()).await;
    let corpo = json!({ "versao": l["versao"], "forma": "pix", "valor": 16_000 });
    p.certo(Financeiro, "POST", &format!("/caixa/{}/confirmar", s(&l["id"])), corpo).await;
    p.b.acerta("2026-12-02 09:00").await;
    p.fecha(NOV).await;
    let caixa = p.caixa(NOV, 30).await;
    let conta = p.lanca("entrada", 5_000, p.do_paciente()).await;
    let rota = format!("/caixa/{}/credito", s(&conta["id"]));
    p.b.vai_e_volta(Gerencia, "POST", &rota, json!({ "versao": conta["versao"] })).await;
    let conta = p.certo(Financeiro, "GET", "/caixa?de=2026-11-30&ate=2026-12-31", Value::Null).await;
    let aberta =
        conta["itens"].as_array().unwrap().iter().find(|l| l["situacao"] == "previsto").unwrap().clone();
    p.certo(Financeiro, "POST", &rota, json!({ "versao": aberta["versao"] })).await;
    assert_eq!(p.caixa(NOV, 30).await, caixa);
}

/// A devolução que chega depois do repasse fechado não muda o repasse, e sai de Já entrou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn devolucao_depois_do_repasse_sai_do_que_ja_entrou(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let marina = p.b.casas[0].profissional;
    let regra = json!({ "profissional_id": marina, "tipo": "percentual", "valor": 5000, "de": "2020-01-01" });
    p.certo(Financeiro, "POST", "/repasses/regras", regra).await;
    let mut linhas = vec![];
    for valor in [20_001, 10_000] {
        let corpo = json!({ "profissional_id": marina, "paciente_id": p.b.casas[0].paciente, "procedimento_id": p.consulta,
            "valor": valor });
        linhas.push(p.certo(Gerencia, "POST", "/producao", corpo).await["id"].clone());
    }
    let mut mais = p.do_paciente();
    mais["producao"] = json!(linhas);
    let l = p.pago(30_001, mais).await;
    let total = p.certo(Financeiro, "GET", "/repasses?mes=2026-11", Value::Null).await["total"].clone();
    let corpo = json!({ "mes": NOV, "pin": PIN, "conferido": total });
    p.certo(Financeiro, "POST", "/repasses/fechar", corpo).await;
    let entrou = async |id: &str, coluna: usize| {
        let v = p
            .certo(Financeiro, "GET", &format!("/relatorios/{id}?de=2026-11-01&ate=2026-11-30"), Value::Null)
            .await;
        v["total"][coluna].as_i64().unwrap()
    };
    assert_eq!((entrou("producao", 4).await, entrou("convenios", 3).await), (30_001, 30_001));
    let mut l = l;
    for (valor, fica) in [(7_000, 23_001), (23_001, 0)] {
        let corpo = json!({ "versao": l["versao"], "valor": valor, "forma": "pix", "pin": PIN, "motivo": "Desistiu" });
        l = p.certo(Financeiro, "POST", &format!("/caixa/{}/devolver", s(&l["id"])), corpo).await["pagamento"].clone();
        assert_eq!(
            (entrou("producao", 4).await, entrou("convenios", 3).await),
            (fica, fica),
            "voltaram {valor}"
        );
    }
}

/// Dez por cento no balcão aparecem na folha do dia, na hora em que o dinheiro entra.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desconto_do_balcao_aparece_na_folha_do_dia(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let l = p.lanca("entrada", 42_000, p.do_paciente()).await;
    let corpo = json!({ "versao": l["versao"], "valor": 4_200, "pin": PIN, "motivo": "Combinado" });
    let l = p.certo(Financeiro, "POST", &format!("/caixa/{}/desconto", s(&l["id"])), corpo).await;
    let folha = async |chave: &str| {
        let v = p.certo(Financeiro, "GET", "/rdo?dia=2026-11-30", Value::Null).await;
        v["numeros"].as_array().unwrap().iter().find(|n| n["chave"] == chave).unwrap()["dia"].clone()
    };
    assert_eq!(folha("descontos_balcao").await, 0);
    p.confirma(&l, "dinheiro", 0).await;
    assert_eq!((folha("recebido").await, folha("descontos_balcao").await), (json!(37_800), json!(4_200)));
}

/// Nem o desfazer, que pode mexer no que já foi pago, leva dinheiro de um mês fechado para o aberto, ou ao contrário.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pagamento_nao_troca_de_mes_quando_um_dos_dois_esta_fechado(dono: PgPool) {
    let p = Palco::novo(dono).await;
    let de_novembro = p.pago(10_000, p.do_paciente()).await;
    p.b.acerta("2026-12-02 09:00").await;
    let de_dezembro = p.pago(20_000, p.do_paciente()).await;
    let troca = async |l: &Value, dia: &str| -> Option<String> {
        let mut tx = p.b.dono.begin().await.unwrap();
        sqlx::query("select set_config('app.desfaz', 'sim', true)").execute(&mut *tx).await.unwrap();
        let foi = sqlx::query("update lancamentos set dia = $2::date where id = $1::uuid")
            .bind(s(&l["id"]))
            .bind(dia)
            .execute(&mut *tx)
            .await;
        tx.rollback().await.unwrap();
        foi.err()
            .map(|e| e.as_database_error().and_then(|e| e.constraint()).unwrap_or("outro erro").to_owned())
    };
    assert_eq!(troca(&de_novembro, "2026-12-01").await, None, "com os dois abertos, o desfazer pode");
    p.fecha(NOV).await;
    for (l, dia) in [(&de_novembro, "2026-12-01"), (&de_dezembro, "2026-11-30")] {
        assert_eq!(troca(l, dia).await.as_deref(), Some("caixa_fechado"), "{dia}");
    }
}
