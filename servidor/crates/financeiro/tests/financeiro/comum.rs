use apoio::Banca;
use axum::http::StatusCode;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Date;
use uuid::Uuid;

pub type R = (StatusCode, Value);

/// Duas clínicas, com um procedimento e um convênio em cada uma.
pub struct Palco {
    pub b: Banca,
    pub consulta: Uuid,
    pub cedro: Uuid,
    /// Outro profissional da primeira clínica.
    pub davi: Uuid,
    /// Hoje, na hora da clínica.
    pub hoje: Date,
}

pub async fn palco(dono: PgPool) -> Palco {
    let b =
        Banca::com_motor(dono, financeiro::rotas().merge(financeiro::rotas_de_arquivo()), financeiro::area())
            .await;
    let c = b.casas[0].id;
    let (consulta, cedro, davi) = (novo_id(), novo_id(), novo_id());
    for (id, nome, preco) in [(consulta, "Consulta", 40_000_i64), (novo_id(), "Infiltração", 60_000)] {
        sqlx::query("insert into procedimentos (clinica_id, id, nome, preco) values ($1, $2, $3, $4)")
            .bind(c)
            .bind(id)
            .bind(nome)
            .bind(preco)
            .execute(&b.dono)
            .await
            .unwrap();
    }
    sqlx::query("insert into convenios (clinica_id, id, nome) values ($1, $2, 'Cedro Saúde')")
        .bind(c)
        .bind(cedro)
        .execute(&b.dono)
        .await
        .unwrap();
    // O Cedro paga o preço da tabela: a clínica disse isso, com a linha de preço vazio.
    sqlx::query(
        "insert into convenio_precos (clinica_id, id, convenio_id, procedimento_id, de, criado_por) \
         select clinica_id, gen_random_uuid(), $2, id, '2020-01-01', gen_random_uuid() from procedimentos where clinica_id = $1",
    )
    .bind(c)
    .bind(cedro)
    .execute(&b.dono)
    .await
    .unwrap();
    sqlx::query(
        "insert into profissionais (clinica_id, id, nome, curto, ordem) values ($1, $2, 'Dr. Davi Arantes', 'Dr. Davi', 2)",
    )
    .bind(c)
    .bind(davi)
    .execute(&b.dono)
    .await
    .unwrap();
    let hoje = sqlx::query_scalar("select (now() at time zone 'America/Sao_Paulo')::date")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    Palco { b, consulta, cedro, davi, hoje }
}

impl Palco {
    /// No balcão de um horário, o pedido diz quanto a tela mostrava, como ela faz.
    pub async fn pede(&self, c: Cargo, metodo: &str, rota: &str, mut corpo: Value) -> R {
        let horario = rota.strip_prefix("/balcao/").filter(|r| r.len() == 36);
        if metodo == "POST" && horario.is_some() && corpo.get("vistos").is_none() {
            let (st, v) = self.b.pede(0, c, "GET", rota, None).await;
            if st.is_success() {
                let conta = |k: &str| v[k].as_array().unwrap().iter().filter(|l| l["daqui"] == true).count();
                corpo["vistos"] = json!(conta("abertas") + conta("recebidas"));
            }
        }
        self.b.pede(0, c, metodo, rota, (!corpo.is_null()).then_some(corpo)).await
    }
    /// Pede e confere que deu certo.
    pub async fn certo(&self, c: Cargo, metodo: &str, rota: &str, corpo: Value) -> Value {
        let (st, v) = self.pede(c, metodo, rota, corpo).await;
        assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
        v
    }
    /// Pede e devolve o status e o código do erro.
    pub async fn erro(&self, c: Cargo, metodo: &str, rota: &str, corpo: Value) -> (u16, String) {
        let r = self.pede(c, metodo, rota, corpo).await;
        (r.0.as_u16(), codigo(&r).to_owned())
    }
    /// O mesmo pedido feito por outra clínica, com todas as permissões, não acha nada.
    pub async fn vizinho(&self, metodo: &str, rota: &str, mut corpo: Value) {
        if metodo == "POST" && rota.starts_with("/balcao/") && corpo.is_object() {
            corpo["vistos"] = json!(0);
        }
        let (st, v) =
            self.b.pede(1, Cargo::Gerencia, metodo, rota, (!corpo.is_null()).then_some(corpo)).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{metodo} {rota}: {v}");
    }
    /// Quem não pode recebe 403, antes de qualquer outra conferência.
    pub async fn barrados(&self, cargos: &[Cargo], metodo: &str, rota: &str, corpo: Value) {
        for c in cargos {
            let (st, v) = self.pede(*c, metodo, rota, corpo.clone()).await;
            assert_eq!(st, StatusCode::FORBIDDEN, "{c:?} {metodo} {rota}: {v}");
        }
    }
    pub fn paciente(&self) -> Uuid {
        self.b.casas[0].paciente
    }
    pub fn marina(&self) -> Uuid {
        self.b.casas[0].profissional
    }
    pub fn mes(&self) -> String {
        self.hoje.to_string()[..7].to_owned()
    }
    /// O mês seguinte ao de hoje.
    pub fn outro_mes(&self) -> String {
        let (a, m) = (self.hoje.year(), u8::from(self.hoje.month()));
        if m == 12 { format!("{}-01", a + 1) } else { format!("{a}-{:02}", m + 1) }
    }
    /// O último dia do mês passado.
    pub fn mes_passado(&self) -> Date {
        self.hoje.replace_day(1).unwrap().previous_day().unwrap()
    }
    pub async fn conta(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql).fetch_one(&self.b.dono).await.unwrap()
    }
    pub async fn sql(&self, sql: &'static str) {
        sqlx::query(sql).execute(&self.b.dono).await.unwrap();
    }

    /// Um atendimento de Marina hoje, ainda sem pagamento.
    pub async fn atende(&self, mais: Value) -> Value {
        let corpo = json!({ "profissional_id": self.marina(), "paciente_id": self.paciente(),
            "procedimento_id": self.consulta });
        self.certo(Cargo::Gerencia, "POST", "/producao", com(corpo, mais)).await
    }
    /// Lança e confirma uma entrada que cobre essas linhas.
    pub async fn paga(&self, linhas: &[&Value], valor: i64, taxa: i64) -> Value {
        let ids: Vec<&Value> = linhas.iter().map(|l| &l["id"]).collect();
        let l = self
            .certo(
                Cargo::Financeiro,
                "POST",
                "/caixa",
                json!({ "tipo": "entrada", "descricao": "Atendimento", "valor": valor, "vence_em": self.hoje.to_string(),
                    "producao": ids }),
            )
            .await;
        self.confirma(&l["itens"][0], taxa).await
    }
    pub async fn confirma(&self, l: &Value, taxa: i64) -> Value {
        let corpo = json!({ "versao": l["versao"], "forma": "credito", "taxa": taxa });
        self.certo(Cargo::Financeiro, "POST", &rota("/caixa/{}/confirmar", l), corpo).await
    }
    pub async fn regra(&self, mais: Value) -> Value {
        let corpo = json!({ "profissional_id": self.marina(), "tipo": "percentual", "valor": 5000, "de": "2020-01-01" });
        self.certo(Cargo::Financeiro, "POST", "/repasses/regras", com(corpo, mais)).await
    }
    pub async fn repasses(&self, mes: &str) -> Value {
        self.certo(Cargo::Financeiro, "GET", &format!("/repasses?mes={mes}"), Value::Null).await
    }
    pub async fn fecha(&self, mes: &str, conferido: &Value) -> R {
        let corpo = json!({ "mes": mes, "pin": apoio::PIN, "conferido": conferido });
        self.pede(Cargo::Financeiro, "POST", "/repasses/fechar", corpo).await
    }
}

/// Põe o id da coisa no lugar das chaves.
pub fn rota(modelo: &str, v: &Value) -> String {
    modelo.replace("{}", v["id"].as_str().unwrap())
}

/// Junta campos a um pedido.
pub fn com(mut a: Value, b: Value) -> Value {
    if let Some(b) = b.as_object() {
        a.as_object_mut().unwrap().extend(b.clone());
    }
    a
}

pub fn codigo(r: &R) -> &str {
    r.1["erro"]["codigo"].as_str().unwrap_or("nenhum")
}

pub fn e(status: u16, codigo: &str) -> (u16, String) {
    (status, codigo.to_owned())
}
