//! Trocar serviço, quem atendeu ou quem paga depois de o atendimento acontecer: a conta, a guia e o repasse acompanham, e o
//! que já saiu da clínica fica, dito antes de confirmar.
#![allow(clippy::unwrap_used)]
mod comum;

use apoio::Banca;
use axum::http::StatusCode;
use comum::{codigo, com};
use nucleo::{
    Cargo::{self, Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
    desfazer::{self, Motor},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct Casa {
    b: Banca,
    marina: Uuid,
    davi: Uuid,
    /// Consulta de 400, procedimento de 600 e retorno de 200 no particular.
    tipos: [Uuid; 3],
    cedro: Uuid,
    lirio: Uuid,
    mes: String,
    outro_mes: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pago {
    Nao,
    Sim,
    ComRecibo,
    Parte,
    Devolvido,
}

/// O que o atendimento é agora, para a conta do que se espera.
#[derive(Clone, Copy, Debug)]
struct Como {
    tipo: usize,
    davi: bool,
    /// 0 é particular, 1 é o Cedro, 2 é o Lírio.
    paga: usize,
}

const PRECO: [[i64; 3]; 3] = [[40_000, 30_000, 32_000], [60_000, 50_000, 52_000], [20_000, 10_000, 12_000]];

impl Como {
    fn preco(self) -> i64 {
        PRECO[self.tipo][self.paga]
    }
    /// Metade para Marina, 40% para Davi.
    fn parte(self, entrou: i64) -> i64 {
        entrou * if self.davi { 40 } else { 50 } / 100
    }
}

async fn casa(dono: PgPool) -> Casa {
    let b = Banca::nova_com(dono, |app| {
        let motor = Motor::novo(vec![agenda::area(), financeiro::area()]);
        let por_fora = axum::middleware::from_fn_with_state((app.clone(), motor.clone()), desfazer::camada);
        agenda::rotas()
            .merge(financeiro::rotas())
            .merge(desfazer::rotas(motor))
            .layer(por_fora)
            .with_state(app)
    })
    .await;
    let c = b.casas[0].id;
    let (davi, cedro, lirio) = (novo_id(), novo_id(), novo_id());
    let tipos = [novo_id(), novo_id(), novo_id()];
    let marina = b.casas[0].profissional;
    let mut sql = format!(
        "insert into profissionais (clinica_id, id, nome, curto, ordem) values ('{c}', '{davi}', 'Dr. Davi Arantes', 'Dr. Davi', 2); \
         insert into convenios (clinica_id, id, nome) values ('{c}', '{cedro}', 'Cedro Saúde'), ('{c}', '{lirio}', 'Lírio'); \
         insert into repasse_regras (clinica_id, id, profissional_id, tipo, valor, de, criada_por) \
           select '{c}', gen_random_uuid(), x.p, 'percentual', x.v, '2020-01-01', '{0}' from (values ('{marina}'::uuid, 5000), ('{davi}', 4000)) x(p, v);",
        b.casas[0].pessoas[&Gerencia].id
    );
    for (i, nome) in ["Consulta", "Procedimento", "Retorno"].iter().enumerate() {
        let (t, d) = (tipos[i], novo_id());
        sql += &format!(
            "insert into procedimentos (clinica_id, id, nome, preco) values ('{c}', '{d}', '{nome}', {0}); \
             insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco, procedimento_id) values ('{c}', '{t}', '{nome}', 30, {0}, '{d}'); \
             insert into profissional_tipos (clinica_id, profissional_id, tipo_id) values ('{c}', '{marina}', '{t}'), ('{c}', '{davi}', '{t}'); \
             insert into convenio_precos (clinica_id, id, convenio_id, procedimento_id, preco, de, criado_por) values \
               ('{c}', gen_random_uuid(), '{cedro}', '{d}', {1}, '2020-01-01', gen_random_uuid()), \
               ('{c}', gen_random_uuid(), '{lirio}', '{d}', {2}, '2020-01-01', gen_random_uuid());",
            PRECO[i][0], PRECO[i][1], PRECO[i][2]
        );
    }
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(&b.dono).await.unwrap();
    let (mes, outro_mes) = sqlx::query_as(
        "select to_char(h, 'YYYY-MM'), to_char(h + interval '1 month', 'YYYY-MM') from (select now() at time zone 'America/Sao_Paulo' as h) x",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    Casa { b, marina, davi, tipos, cedro, lirio, mes, outro_mes }
}

impl Casa {
    async fn certo(&self, quem: Cargo, metodo: &str, rota: &str, corpo: Value) -> Value {
        let (st, v) = self.b.pede(0, quem, metodo, rota, (!corpo.is_null()).then_some(corpo)).await;
        assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
        v
    }
    async fn conta(&self, sql: &'static str, id: Uuid) -> i64 {
        sqlx::query_scalar(sql).bind(id).fetch_one(&self.b.dono).await.unwrap()
    }
    async fn sql(&self, sql: &'static str, id: Uuid) {
        sqlx::query(sql).bind(id).execute(&self.b.dono).await.unwrap();
    }
    /// Uma consulta com Marina, de outra pessoa, já feita.
    async fn feita(&self, paga: usize, n: i32) -> Uuid {
        let (c, id, paciente) = (&self.b.casas[0], novo_id(), novo_id());
        sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, $3)")
            .bind(c.id)
            .bind(paciente)
            .bind(format!("Pessoa {n}"))
            .execute(&self.b.dono)
            .await
            .unwrap();
        sqlx::query(
            "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, convenio_id, inicio, fim, situacao, encaixe, criado_por) \
             select $1, $2, $3, $4, $5, $6, i, i + interval '30 minutes', 'atendimento', true, $7 \
             from (select (date_trunc('day', now() at time zone 'America/Sao_Paulo') + make_interval(mins => 480 + $8)) at time zone 'America/Sao_Paulo' as i) x",
        )
        .bind(c.id)
        .bind(id)
        .bind(paciente)
        .bind(c.profissional)
        .bind(self.tipos[0])
        .bind([None, Some(self.cedro), Some(self.lirio)][paga])
        .bind(c.pessoas[&Recepcao].id)
        .bind(n)
        .execute(&self.b.dono)
        .await
        .unwrap();
        self.sql("update compromissos set situacao = 'finalizado' where id = $1", id).await;
        id
    }
    async fn paga(&self, v: Uuid, como: Pago) {
        if como == Pago::Nao {
            return;
        }
        let valor = if como == Pago::Parte { 10_000 } else { 40_000 };
        let vistos = self.certo(Recepcao, "GET", &format!("/balcao/{v}"), Value::Null).await;
        let n = |k: &str| vistos[k].as_array().unwrap().iter().filter(|l| l["daqui"] == true).count();
        let corpo = json!({ "valor": valor, "forma": "pix", "vistos": n("abertas") + n("recebidas") });
        self.certo(Recepcao, "POST", &format!("/balcao/{v}"), corpo).await;
        let (l, versao): (Uuid, i32) = sqlx::query_as(
            "select id, versao from lancamentos where compromisso_id = $1 and situacao = 'confirmado'",
        )
        .bind(v)
        .fetch_one(&self.b.dono)
        .await
        .unwrap();
        if como == Pago::Devolvido {
            let corpo = json!({ "versao": versao, "forma": "pix", "motivo": "Desistiu", "pin": apoio::PIN });
            self.certo(Financeiro, "POST", &format!("/caixa/{l}/devolver"), corpo).await;
        }
        if como == Pago::ComRecibo {
            self.sql(
                "with r as (insert into recibos (clinica_id, id, tipo, ano, numero, paciente_id, pagador, valor, pago_em, dados, emitido_por) \
                   select l.clinica_id, gen_random_uuid(), 'recibo', extract(year from l.dia), 1 + (select count(*) from recibos), l.paciente_id, 'Pessoa', \
                     l.valor, l.dia, '{}', l.criado_por from lancamentos l where l.id = $1 returning *) \
                 insert into recibo_lancamentos (clinica_id, recibo_id, lancamento_id, valor) select clinica_id, id, $1, valor from r",
                l,
            )
            .await;
        }
    }
    async fn versao(&self, v: Uuid) -> i64 {
        self.conta("select versao::bigint from compromissos where id = $1", v).await
    }
    /// Desfazer volta ao que era. Com o mês já fechado, a linha que volta conta no primeiro aberto.
    async fn vai_e_volta(&self, v: Uuid, mais: &Value, fechado: bool, caso: &str) {
        let corpo = com(json!({ "versao": self.versao(v).await }), mais.clone());
        let rota = format!("/agenda/compromissos/{v}");
        if !fechado {
            self.b.vai_e_volta(Gerencia, "PATCH", &rota, corpo).await;
            return;
        }
        let antes = (self.conta(LINHA, v).await, self.conta(DEVE, v).await, self.conta(CREDITO, v).await);
        self.certo(Gerencia, "PATCH", &rota, corpo).await;
        let passo = self.b.passo(0).await;
        for ida in ["desfazer", "refazer", "desfazer"] {
            let (st, r) = self.b.volta(0, Gerencia, passo, ida).await;
            assert!(st.is_success() && r["passo"].is_string(), "{caso}, {ida}: {st} {r}");
        }
        let depois = (self.conta(LINHA, v).await, self.conta(DEVE, v).await, self.conta(CREDITO, v).await);
        assert_eq!(depois, antes, "{caso}: desfeito");
    }
    async fn troca(&self, v: Uuid, mais: Value) -> (StatusCode, Value) {
        let corpo = com(json!({ "versao": self.versao(v).await }), mais);
        self.b.pede(0, Gerencia, "PATCH", &format!("/agenda/compromissos/{v}"), Some(corpo)).await
    }
    fn pedido(&self, antes: Como, depois: Como) -> Value {
        let mut m = json!({});
        if antes.tipo != depois.tipo {
            m["tipo_id"] = json!(self.tipos[depois.tipo]);
        }
        if antes.davi != depois.davi {
            m["profissional_id"] = json!(if depois.davi { self.davi } else { self.marina });
        }
        if antes.paga != depois.paga {
            m["convenio_id"] = json!([None, Some(self.cedro), Some(self.lirio)][depois.paga]);
            m["particular"] = json!(depois.paga == 0);
        }
        m
    }
    /// O que cada um tem a receber, no mês de agora e no seguinte, juntos.
    async fn repasse(&self) -> [i64; 2] {
        let mut soma = [0, 0];
        for mes in [&self.mes, &self.outro_mes] {
            let v = self.certo(Financeiro, "GET", &format!("/repasses?mes={mes}"), Value::Null).await;
            for i in v["itens"].as_array().unwrap() {
                let qual = usize::from(i["profissional"]["id"] == json!(self.davi));
                soma[qual] += i["a_receber"].as_i64().unwrap();
            }
        }
        soma
    }
    async fn fecha(&self) {
        let v = self.certo(Financeiro, "GET", &format!("/repasses?mes={}", self.mes), Value::Null).await;
        let corpo = json!({ "mes": self.mes, "pin": apoio::PIN, "conferido": v["total"] });
        self.certo(Financeiro, "POST", "/repasses/fechar", corpo).await;
    }
}

const PAGO: &str = "select coalesce(sum(l.valor) filter (where l.tipo = 'entrada'), 0)::bigint - coalesce(sum(l.valor) filter (where l.tipo = 'saida'), 0)::bigint \
     from lancamentos l where (l.compromisso_id = $1 or l.estorno_de in (select id from lancamentos where compromisso_id = $1)) \
       and l.situacao = 'confirmado' and l.credito_de is null";
const DEVE: &str = "select coalesce(sum(valor), 0)::bigint from lancamentos where compromisso_id = $1 and situacao = 'previsto' and tipo = 'entrada'";
const CREDITO: &str = "select coalesce(sum(valor), 0)::bigint from lancamentos where credito_de in (select id from lancamentos where compromisso_id = $1) and situacao = 'confirmado'";
const LINHA: &str = "select coalesce(sum(valor), 0)::bigint from producao where compromisso_id = $1 and situacao <> 'cancelado'";

/// Todas as trocas do particular, com o dinheiro em cada estado e o repasse aberto ou fechado. A conta fecha em todas, a
/// pessoa lê antes, e desfazer volta ao que era.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn particular_trocado_depois_de_feito(dono: PgPool) {
    let p = casa(dono).await;
    let antes = Como { tipo: 0, davi: false, paga: 0 };
    let trocas = [
        Como { tipo: 1, ..antes },
        Como { tipo: 2, ..antes },
        Como { davi: true, ..antes },
        Como { tipo: 1, davi: true, ..antes },
        Como { paga: 1, ..antes },
    ];
    let mut n = 0;
    for fechado in [false, true] {
        let mut casos = vec![];
        for pago in [Pago::Nao, Pago::Sim, Pago::Parte, Pago::ComRecibo, Pago::Devolvido] {
            for depois in trocas {
                n += 1;
                let v = p.feita(0, n).await;
                p.paga(v, pago).await;
                casos.push((v, pago, depois));
            }
        }
        if fechado {
            p.fecha().await;
        }
        for (i, (v, pago, depois)) in casos.into_iter().enumerate() {
            let caso = format!("{pago:?}, fechado {fechado}, {depois:?}");
            let era = p.repasse().await;
            let entrou = p.conta(PAGO, v).await;
            let pedido = p.pedido(antes, depois);
            let r = p.troca(v, pedido.clone()).await;
            assert_eq!((r.0, codigo(&r)), (StatusCode::CONFLICT, "confira_a_conta"), "{caso}: {}", r.1);
            assert_eq!(
                (p.repasse().await, p.conta(PAGO, v).await),
                (era, entrou),
                "{caso}: recusar não muda nada"
            );
            let sim = com(pedido, json!({ "conferido": true }));
            if i % 4 == 0 {
                p.vai_e_volta(v, &sim, fechado, &caso).await;
                assert_eq!((p.repasse().await, p.conta(PAGO, v).await), (era, entrou), "{caso}: desfeito");
            }
            let (st, feito) = p.troca(v, sim).await;
            assert_eq!(st, StatusCode::OK, "{caso}: {feito}");
            assert_eq!(
                (&feito["tipo_id"], &feito["profissional_id"], &feito["situacao"]),
                (
                    &json!(p.tipos[depois.tipo]),
                    &json!(if depois.davi { p.davi } else { p.marina }),
                    &json!("finalizado")
                )
            );
            let agora = p.repasse().await;
            let (ficou, credito) = (p.conta(PAGO, v).await, p.conta(CREDITO, v).await);
            assert_eq!(ficou + credito, entrou, "{caso}: nenhum dinheiro some nem aparece");
            assert_eq!(p.conta(LINHA, v).await, depois.preco(), "{caso}");
            // Quem atendeu recebe o combinado sobre o que está de fato pago por este atendimento.
            let (de, para) = (
                antes.parte(entrou),
                if depois.paga == 0 { depois.parte(ficou.min(depois.preco())) } else { 0 },
            );
            let mut certo = era;
            certo[0] -= de;
            certo[usize::from(depois.davi)] += para;
            assert_eq!(agora, certo, "{caso}: entrou {entrou}, ficou {ficou}");
            if pago != Pago::Devolvido && pago != Pago::Nao && depois.paga == 0 {
                assert_eq!(
                    ficou + p.conta(DEVE, v).await,
                    depois.preco().max(ficou),
                    "{caso}: a diferença aparece"
                );
            }
        }
    }
}

/// O mesmo com convênio: a guia ainda na clínica, entregue, paga e recusada.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn convenio_trocado_depois_de_feito(dono: PgPool) {
    let p = casa(dono).await;
    let antes = Como { tipo: 0, davi: false, paga: 1 };
    let trocas = [
        Como { tipo: 1, ..antes },
        Como { davi: true, ..antes },
        Como { tipo: 2, davi: true, ..antes },
        Como { paga: 2, ..antes },
        Como { paga: 0, ..antes },
    ];
    let mut n = 0;
    for fechado in [false, true] {
        let mut casos = vec![];
        for guia in ["aqui", "entregue", "entregue e fica", "paga", "recusada"] {
            for depois in trocas {
                n += 1;
                let v = p.feita(1, n).await;
                let linha: Uuid = sqlx::query_scalar("select id from producao where compromisso_id = $1")
                    .bind(v)
                    .fetch_one(&p.b.dono)
                    .await
                    .unwrap();
                let (fim, corpo) = match guia {
                    "aqui" => ("", Value::Null),
                    "paga" => ("receber", json!({ "linhas": [{ "id": linha, "pago": 30_000 }] })),
                    "recusada" => ("negar", json!({ "producao": [linha], "motivo": "falta_senha" })),
                    _ => ("enviar", json!({ "producao": [linha] })),
                };
                if !fim.is_empty() {
                    p.certo(Gerencia, "POST", &format!("/convenios/{}/{fim}", p.cedro), corpo).await;
                }
                casos.push((v, guia, depois));
            }
        }
        if fechado {
            p.fecha().await;
        }
        for (i, (v, guia, depois)) in casos.into_iter().enumerate() {
            let caso = format!("{guia}, fechado {fechado}, {depois:?}");
            let era = p.repasse().await;
            let pedido = p.pedido(antes, depois);
            let r = p.troca(v, pedido.clone()).await;
            assert_eq!((r.0, codigo(&r)), (StatusCode::CONFLICT, "confira_a_conta"), "{caso}: {}", r.1);
            let mut sim = com(pedido, json!({ "conferido": true }));
            let muda_a_guia = (antes.tipo, antes.paga) != (depois.tipo, depois.paga);
            if guia.starts_with("entregue") && muda_a_guia {
                let r = p.troca(v, sim.clone()).await;
                assert_eq!(codigo(&r), "confira_a_conta", "{caso}: falta dizer o que fazer com a guia");
                sim["guia"] = json!(if guia == "entregue" { "refaz" } else { "fica" });
            }
            if i % 4 == 1 {
                p.vai_e_volta(v, &sim, fechado, &caso).await;
                assert_eq!(p.repasse().await, era, "{caso}: desfeito");
            }
            let (st, feito) = p.troca(v, sim).await;
            assert_eq!(st, StatusCode::OK, "{caso}: {feito}");
            let fica = ["entregue e fica", "paga", "recusada"].contains(&guia) || !muda_a_guia;
            let certo = if fica { antes.preco() } else { depois.preco() };
            let linha: (i64, Option<Uuid>, Uuid, bool) = sqlx::query_as(
                "select valor, convenio_id, profissional_id, entrega_id is null from producao where compromisso_id = $1 and situacao <> 'cancelado'",
            )
            .bind(v)
            .fetch_one(&p.b.dono)
            .await
            .unwrap();
            let paga = [None, Some(p.cedro), Some(p.lirio)][if fica { 1 } else { depois.paga }];
            let quem = if depois.davi { p.davi } else { p.marina };
            assert_eq!((linha.0, linha.1, linha.2), (certo, paga, quem), "{caso}");
            assert_eq!(
                linha.3,
                guia == "aqui" || !fica || guia == "paga" || guia == "recusada",
                "{caso}: entrega"
            );
            let mut conta = era;
            if guia == "paga" && depois.davi {
                conta[0] -= 15_000;
                conta[1] += 12_000;
            }
            assert_eq!(p.repasse().await, conta, "{caso}");
        }
    }
}

/// A prévia diz o que muda, o que fica e a saída, não grava nada, e não atravessa de clínica nem de cargo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_previa_diz_antes_e_nao_grava(dono: PgPool) {
    let p = casa(dono).await;
    let (pago, recibo) = (p.feita(0, 1).await, p.feita(0, 2).await);
    p.paga(pago, Pago::Sim).await;
    p.paga(recibo, Pago::ComRecibo).await;
    let do_cedro = p.feita(1, 3).await;
    let linha: Uuid = sqlx::query_scalar("select id from producao where compromisso_id = $1")
        .bind(do_cedro)
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    p.certo(Gerencia, "POST", &format!("/convenios/{}/enviar", p.cedro), json!({ "producao": [linha] }))
        .await;
    p.fecha().await;
    let antes = p.b.foto(0).await;
    let rota = |v: Uuid, t: usize, mais: &str| {
        format!("/agenda/compromissos/{v}/conta?tipo_id={}{mais}", p.tipos[t])
    };
    let tudo = |v: &Value, k: &str| -> String {
        v[k].as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().or(x["id"].as_str()).unwrap())
            .collect::<Vec<_>>()
            .join(" ")
            .replace('\u{a0}', " ")
    };

    // Mais caro: a diferença fica em aberto, e o repasse fechado volta como ajuste.
    let v = p.certo(Gerencia, "GET", &rota(pago, 1, ""), Value::Null).await;
    let t = tudo(&v, "muda");
    for x in [
        "Consulta, R$ 400, para Procedimento, R$ 600",
        "R$ 200 ficam em aberto",
        "já fechado de Dra. Marina não muda: R$ 200",
    ] {
        assert!(t.contains(x), "sem {x}: {t}");
    }
    // Mais barato: vira crédito, e a saída é devolver. Com recibo, o dinheiro fica no pagamento.
    let v = p.certo(Gerencia, "GET", &rota(pago, 2, ""), Value::Null).await;
    assert!(
        tudo(&v, "muda").contains("R$ 200 pagos a mais viram crédito de Pessoa 1")
            && tudo(&v, "saidas") == "devolver",
        "{v}"
    );
    let v = p.certo(Gerencia, "GET", &rota(recibo, 2, ""), Value::Null).await;
    assert!(
        tudo(&v, "fica").contains("R$ 200 pagos a mais ficam no pagamento, que tem recibo valendo")
            && tudo(&v, "saidas") == "devolver",
        "{v}"
    );
    // Guia entregue: pergunta, e cada resposta tem a sua frase.
    let v = p.certo(Gerencia, "GET", &rota(do_cedro, 1, ""), Value::Null).await;
    assert!(v["escolhe_guia"] == true && tudo(&v, "fica").contains("já foi entregue ao Cedro Saúde"), "{v}");
    let v = p.certo(Gerencia, "GET", &rota(do_cedro, 1, "&guia=fica"), Value::Null).await;
    assert!(
        v["escolhe_guia"] == false
            && tudo(&v, "fica").contains("continua em Consulta")
            && tudo(&v, "saidas") == "corrigir_guia",
        "{v}"
    );
    let v = p.certo(Gerencia, "GET", &rota(do_cedro, 1, "&guia=refaz"), Value::Null).await;
    assert!(tudo(&v, "muda").contains("A guia sai da entrega"), "{v}");
    // A recepção não vê repasse.
    let v = p.certo(Recepcao, "GET", &rota(pago, 1, ""), Value::Null).await;
    assert!(!v.to_string().contains("repasse") && tudo(&v, "muda").contains("R$ 600"), "{v}");
    // O mesmo serviço não muda nada.
    let v = p.certo(Recepcao, "GET", &rota(pago, 0, ""), Value::Null).await;
    assert_eq!(v, json!({ "muda": [], "fica": [], "saidas": [], "escolhe_guia": false }));
    assert_eq!(p.b.foto(0).await, antes, "a prévia não grava");

    for c in [Enfermagem, Profissional, Financeiro] {
        assert_eq!(p.b.pede(0, c, "GET", &rota(pago, 1, ""), None).await.0, StatusCode::FORBIDDEN, "{c:?}");
    }
    assert_eq!(p.b.pede(1, Gerencia, "GET", &rota(pago, 1, ""), None).await.0, StatusCode::NOT_FOUND);
}

/// Quem escreveu a evolução é quem atendeu, e a sala e a hora de um atendimento feito não mudam.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_atendeu_so_muda_sem_evolucao_de_outro(dono: PgPool) {
    let p = casa(dono).await;
    let v = p.feita(0, 1).await;
    let para = json!({ "profissional_id": p.davi, "conferido": true });
    let r = p.troca(v, com(para.clone(), json!({ "duracao_min": 50 }))).await;
    assert_eq!(codigo(&r), "passo_invalido", "{}", r.1);
    sqlx::query("insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id) select clinica_id, gen_random_uuid(), paciente_id, profissional_id, id from compromissos where id = $1")
        .bind(v).execute(&p.b.dono).await.unwrap();
    let r = p.troca(v, para.clone()).await;
    assert_eq!((r.0, codigo(&r)), (StatusCode::CONFLICT, "tem_evolucao"), "{}", r.1);
    p.sql("update atendimentos set enganado_em = now(), enganado_por = gen_random_uuid(), enganado_motivo = 'Foi com outra pessoa' where compromisso_id = $1", v).await;
    assert_eq!(p.troca(v, para).await.0, StatusCode::OK);
}
