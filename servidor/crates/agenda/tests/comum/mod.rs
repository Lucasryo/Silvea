#![allow(clippy::unwrap_used, clippy::needless_pass_by_value, dead_code)]
use apoio::Banca;
use axum::http::StatusCode;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Segunda, 21/12/2026, 10h em São Paulo.
pub const DEZ: &str = "2026-12-21T13:00:00Z";

pub struct Palco {
    pub b: Banca,
    /// Consulta de 30 minutos, uma em cada clínica.
    pub tipos: [Uuid; 2],
    /// Outro profissional da primeira clínica, na sala dele.
    pub davi: Uuid,
    pub sala2: Uuid,
}

pub async fn palco(dono: PgPool) -> Palco {
    let b = Banca::com_motor(dono, agenda::rotas(), agenda::area()).await;
    let tipos = [novo_id(), novo_id()];
    let (davi, sala2) = (novo_id(), novo_id());
    for (i, tipo) in tipos.into_iter().enumerate() {
        let c = &b.casas[i];
        sqlx::query("insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Consulta', 30)")
            .bind(c.id).bind(tipo).execute(&b.dono).await.unwrap();
        sqlx::query(
            "insert into profissional_tipos (clinica_id, profissional_id, tipo_id) values ($1, $2, $3)",
        )
        .bind(c.id)
        .bind(c.profissional)
        .bind(tipo)
        .execute(&b.dono)
        .await
        .unwrap();
    }
    let casa = b.casas[0].id;
    sqlx::query("insert into salas (clinica_id, id, nome, ordem) values ($1, $2, 'Consultório 2', 2)")
        .bind(casa)
        .bind(sala2)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("insert into profissionais (clinica_id, id, nome, curto, sala_id, ordem) values ($1, $2, 'Dr. Davi Arantes', 'Dr. Davi', $3, 2)")
        .bind(casa).bind(davi).bind(sala2).execute(&b.dono).await.unwrap();
    Palco { b, tipos, davi, sala2 }
}

/// Daqui a tantos minutos, no dia de hoje. Peça `meio_dia` antes, para o dia não virar no meio.
pub fn daqui(min: i64) -> String {
    let i = time::OffsetDateTime::now_utc() + time::Duration::minutes(min);
    let (d, h) = (i.date(), i.time());
    format!("{d}T{:02}:{:02}:00Z", h.hour(), h.minute())
}

impl Palco {
    /// Põe as clínicas num fuso em que agora é meio-dia: o teste vale a qualquer hora.
    pub async fn meio_dia(&self) {
        sqlx::query(
            "update clinicas set fuso = 'Etc/GMT' || case when h > 12 then '+' || h - 12 else '-' || 12 - h end \
             from (select extract(hour from now() at time zone 'UTC')::int h) x",
        )
        .execute(&self.b.dono)
        .await
        .unwrap();
        for c in &self.b.casas {
            self.b.app.esquece(c.id).await;
        }
    }
    /// Quem atende na primeira clínica, todo dia da semana, neste pedaço do dia.
    pub async fn expediente(&self, de_min: i32, ate_min: i32) {
        let c = &self.b.casas[0];
        sqlx::query(
            "insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) \
                     select $1, gen_random_uuid(), $2, d, $3, $4 from generate_series(0, 6) d",
        )
        .bind(c.id)
        .bind(c.profissional)
        .bind(de_min)
        .bind(ate_min)
        .execute(&self.b.dono)
        .await
        .unwrap();
    }
    pub fn pedido(&self, inicio: &str) -> Value {
        let c = &self.b.casas[0];
        json!({ "paciente_id": c.paciente, "profissional_id": c.profissional, "tipo_id": self.tipos[0], "inicio": inicio })
    }
    pub async fn marca(&self, corpo: Value) -> (StatusCode, Value) {
        self.b.pede(0, Cargo::Recepcao, "POST", "/agenda/compromissos", Some(corpo)).await
    }
    pub async fn marcado(&self, inicio: &str) -> Value {
        let (st, c) = self.marca(self.pedido(inicio)).await;
        assert_eq!(st, StatusCode::CREATED, "{c}");
        c
    }
    pub async fn anda(&self, c: &Value, quem: Cargo, corpo: Value) -> (StatusCode, Value) {
        let rota = format!("/agenda/compromissos/{}/situacao", c["id"].as_str().unwrap());
        self.b.pede(0, quem, "POST", &rota, Some(corpo)).await
    }
    pub async fn move_(&self, c: &Value, corpo: Value) -> (StatusCode, Value) {
        let rota = format!("/agenda/compromissos/{}", c["id"].as_str().unwrap());
        self.b.pede(0, Cargo::Recepcao, "PATCH", &rota, Some(corpo)).await
    }
}

/// Junta campos a um pedido.
pub fn com(mut a: Value, b: Value) -> Value {
    a.as_object_mut().unwrap().extend(b.as_object().unwrap().clone());
    a
}

pub fn codigo(r: &(StatusCode, Value)) -> &str {
    r.1["erro"]["codigo"].as_str().unwrap_or("nenhum")
}
