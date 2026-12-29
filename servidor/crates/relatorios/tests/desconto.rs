#![allow(clippy::unwrap_used)]
use apoio::{Banca, PIN};
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const F: Cargo = Cargo::Financeiro;
const PRECO: i64 = 34_790;
const DESCONTO: i64 = 3_479;

/// Uma clínica em que a Consulta custa R$ 347,90, com o caixa de verdade ao lado dos relatórios.
struct Dia {
    b: Banca,
    tipo: Uuid,
    hoje: String,
}

impl Dia {
    async fn novo(dono: PgPool) -> Self {
        let b = Banca::nova(dono, relatorios::rotas().merge(financeiro::rotas())).await;
        let (c, tipo) = (b.casas[0].id, novo_id());
        for sql in [
            "insert into procedimentos (clinica_id, id, nome, preco) values ($1, $2, 'Consulta', $3)",
            "insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco) values ($1, $2, 'Consulta', 30, $3)",
        ] {
            sqlx::query(sql).bind(c).bind(tipo).bind(PRECO).execute(&b.dono).await.unwrap();
        }
        let hoje = sqlx::query_scalar("select (now() at time zone 'America/Sao_Paulo')::date::text")
            .fetch_one(&b.dono)
            .await
            .unwrap();
        Self { b, tipo, hoje }
    }
    async fn certo(&self, metodo: &str, rota: &str, corpo: Option<Value>) -> Value {
        let (st, v) = self.b.pede(0, F, metodo, rota, corpo).await;
        assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
        v
    }
    /// Uma consulta de hoje, na hora dita, ainda em atendimento.
    async fn chega(&self, hora: i32) -> Uuid {
        let (id, c) = (novo_id(), &self.b.casas[0]);
        sqlx::query(
            "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, criado_por) \
             select $1, $2, $3, $4, $5, h, h + interval '30 minutes', 'atendimento', true, $6 \
             from (select ($7::text::date + make_interval(hours => $8)) at time zone 'America/Sao_Paulo' as h) x",
        )
        .bind(c.id)
        .bind(id)
        .bind(c.paciente)
        .bind(c.profissional)
        .bind(self.tipo)
        .bind(c.pessoas[&F].id)
        .bind(&self.hoje)
        .bind(hora)
        .execute(&self.b.dono)
        .await
        .unwrap();
        id
    }
    async fn acaba(&self, visita: Uuid) {
        sqlx::query("update compromissos set situacao = 'finalizado' where id = $1")
            .bind(visita)
            .execute(&self.b.dono)
            .await
            .unwrap();
    }
    /// A conta da consulta no caixa. `feito` é o atendimento que ela cobre, quando ele já acabou.
    async fn conta(&self, visita: Uuid, feito: Option<Uuid>) -> Value {
        let corpo = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": PRECO, "vence_em": self.hoje,
            "paciente_id": self.b.casas[0].paciente, "compromisso_id": visita, "producao": Vec::from_iter(feito) });
        self.certo("POST", "/caixa", Some(corpo)).await["itens"][0].clone()
    }
    async fn desconta(&self, conta: &Value) -> Value {
        let rota = format!("/caixa/{}/desconto", conta["id"].as_str().unwrap());
        let corpo =
            json!({ "versao": conta["versao"], "valor": DESCONTO, "motivo": "Cliente antigo", "pin": PIN });
        self.certo("POST", &rota, Some(corpo)).await
    }
    async fn recebe(&self, conta: &Value) {
        let rota = format!("/caixa/{}/confirmar", conta["id"].as_str().unwrap());
        self.certo("POST", &rota, Some(json!({ "versao": conta["versao"], "forma": "pix" }))).await;
    }
    async fn feito(&self, visita: Uuid) -> Uuid {
        sqlx::query_scalar("select id from producao where compromisso_id = $1")
            .bind(visita)
            .fetch_one(&self.b.dono)
            .await
            .unwrap()
    }
    /// O desconto veio com a consulta já terminada.
    async fn depois(&self, hora: i32) -> Value {
        let v = self.chega(hora).await;
        self.acaba(v).await;
        self.desconta(&self.conta(v, Some(self.feito(v).await)).await).await
    }
    /// O desconto veio antes: a consulta termina com a conta já baixada.
    async fn antes(&self, hora: i32) -> Value {
        let v = self.chega(hora).await;
        let l = self.desconta(&self.conta(v, None).await).await;
        self.acaba(v).await;
        l
    }
    async fn total(&self, id: &str) -> Value {
        self.certo("GET", &format!("/relatorios/{id}?de={0}&ate={0}", self.hoje), None).await["total"].clone()
    }
}

/// O desconto não é dinheiro que entrou nem que falta entrar. Produzido segue no preço cheio, e o que entrou é o do Caixa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn conta_com_desconto_vale_o_que_a_pessoa_paga(dono: PgPool) {
    let d = Dia::novo(dono).await;
    // Sem desconto e paga; depois, com desconto: duas pagas e duas em aberto, uma de cada jeito.
    let v = d.chega(8).await;
    d.acaba(v).await;
    d.recebe(&d.conta(v, Some(d.feito(v).await)).await).await;
    d.recebe(&d.depois(9).await).await;
    let falta = d.antes(10).await;
    d.depois(11).await;
    d.antes(12).await;

    let liquido = PRECO - DESCONTO;
    let confere = async |entrou: i64, aguarda: i64| {
        let t = d.total("producao").await;
        assert_eq!(json!(t.as_array().unwrap()[2..]), json!([5, 5 * PRECO, entrou, aguarda, 0]));
        let r = d.certo("GET", &format!("/rdo?dia={}", d.hoje), None).await;
        assert_eq!(r["tabelas"]["producao"]["total"], t, "a folha do dia repete o relatório");
        let caixa = r["numeros"].as_array().unwrap().iter().find(|n| n["chave"] == "recebido").unwrap();
        assert_eq!(caixa["dia"], entrou, "o que entrou é o que o Caixa recebeu");
        assert_eq!(d.total("convenios").await[3], entrou, "Convênio por convênio");
        assert_eq!(d.total("receita_saude").await[5], entrou, "Receita Saúde");
        let p = d.certo("GET", &format!("/contador?mes={}", &d.hoje[..7]), None).await;
        let aberto = p["falta"].as_array().unwrap().iter().find(|f| f["id"] == "repasse_aberto").unwrap();
        assert_eq!(aberto["valor"], entrou, "a pasta do contador");
    };
    confere(PRECO + liquido, 3 * liquido).await;
    // A que ganhou desconto antes de a consulta terminar entra pelo mesmo valor.
    d.recebe(&falta).await;
    confere(PRECO + 2 * liquido, 2 * liquido).await;
}
