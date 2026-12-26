#![allow(clippy::unwrap_used, dead_code, unused_imports)]
//! O que a `Banca` não faz: pedido do celular do paciente, com `x-link`, cookie e cabeçalhos da resposta.
use std::sync::{Arc, OnceLock};

use apoio::Banca;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
    middleware::from_fn_with_state,
};
use nucleo::{
    Cargo,
    desfazer::{self, Motor},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

pub use Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};

pub const NASCIMENTO: &str = "1968-03-14";
pub const ATESTADO: &str = "01930000-0000-7000-8000-5113ea000001";
pub const TERMO: &str = "01930000-0000-7000-8000-5113ea000003";
pub const DECLARACAO: &str = "01930000-0000-7000-8000-5113ea000004";

pub struct Prova {
    pub b: Banca,
    rotas: Router,
}

impl std::ops::Deref for Prova {
    type Target = Banca;
    fn deref(&self) -> &Banca {
        &self.b
    }
}

pub async fn banca(dono: PgPool) -> Prova {
    let guarda = Arc::new(OnceLock::new());
    let g = guarda.clone();
    let b = Banca::nova_com(dono, move |app| {
        let motor = Motor::novo(vec![documentos::area()]);
        let por_fora = from_fn_with_state((app.clone(), motor.clone()), desfazer::camada);
        let r = documentos::rotas().merge(desfazer::rotas(motor)).layer(por_fora).with_state(app);
        g.set(r.clone()).unwrap();
        r
    })
    .await;
    sqlx::query("update pacientes set nascimento = '1968-03-14'").execute(&b.dono).await.unwrap();
    let rotas = guarda.get().unwrap().clone();
    Prova { b, rotas }
}

/// O navegador de um paciente: guarda o segredo e o cookie que recebeu.
#[derive(Clone)]
pub struct Celular {
    pub slug: &'static str,
    pub segredo: String,
    pub cookie: Option<String>,
    pub origem: &'static str,
    pub marca: bool,
}

impl Celular {
    pub fn novo(segredo: &str) -> Self {
        Self { slug: "lumiar", segredo: segredo.to_owned(), cookie: None, origem: "10.0.0.1", marca: true }
    }
}

impl Prova {
    pub async fn celular(
        &self,
        c: &mut Celular,
        metodo: &str,
        rota: &str,
        corpo: Value,
    ) -> (StatusCode, Value, HeaderMap) {
        let mut p = Request::builder()
            .method(metodo)
            .uri(rota)
            .header(header::HOST, format!("{}.localhost:8081", c.slug))
            .header("x-link", &c.segredo)
            .header(header::CONTENT_TYPE, "application/json");
        if !c.origem.is_empty() {
            p = p.header("x-real-ip", c.origem);
        }
        if c.marca {
            p = p.header("x-silvea", "1");
        }
        if let Some(k) = &c.cookie {
            p = p.header(header::COOKIE, k);
        }
        let r = self.rotas.clone().oneshot(p.body(Body::from(corpo.to_string())).unwrap()).await.unwrap();
        let (st, h) = (r.status(), r.headers().clone());
        if let Some(k) = h.get(header::SET_COOKIE) {
            c.cookie = Some(k.to_str().unwrap().split(';').next().unwrap().to_owned());
        }
        assert_eq!(h[header::CACHE_CONTROL], "no-store", "{rota}");
        let bruto = to_bytes(r.into_body(), 1 << 20).await.unwrap();
        (st, serde_json::from_slice(&bruto).unwrap_or(Value::Null), h)
    }

    pub async fn abre(&self, c: &mut Celular, nascimento: &str) -> (StatusCode, Value) {
        self.abre_com(c, json!({ "nascimento": nascimento })).await
    }

    pub async fn abre_com(&self, c: &mut Celular, chave: Value) -> (StatusCode, Value) {
        let (st, v, _) = self.celular(c, "POST", "/p/abrir", chave).await;
        (st, v)
    }

    /// Cria o link pela recepção e devolve o segredo.
    pub async fn link(&self, cargo: Cargo, assunto: &str, id: Uuid) -> Celular {
        let (st, l) = self
            .pede(0, cargo, "POST", "/links", Some(json!({ "assunto": assunto, "assunto_id": id })))
            .await;
        assert_eq!(st, StatusCode::CREATED, "{l}");
        let url = l["url"].as_str().unwrap();
        assert!(url.starts_with("http://lumiar.localhost:8081/p#"), "{url}");
        Celular::novo(url.split_once('#').unwrap().1)
    }

    pub async fn aberto(&self, cargo: Cargo, assunto: &str, id: Uuid) -> (Celular, Value) {
        let mut c = self.link(cargo, assunto, id).await;
        let (st, v) = self.abre(&mut c, NASCIMENTO).await;
        assert_eq!(st, StatusCode::OK, "{v}");
        (c, v)
    }

    pub async fn doc(&self, cargo: Cargo, modelo: &str, campos: Value) -> (StatusCode, Value) {
        let corpo = json!({ "paciente_id": self.casas[0].paciente, "modelo_id": modelo, "campos": campos });
        self.pede(0, cargo, "POST", "/documentos", Some(corpo)).await
    }

    /// Termo emitido, esperando o paciente assinar.
    pub async fn termo(&self) -> Value {
        let (st, d) = self.doc(Profissional, TERMO, json!({ "procedimento": "Infiltração" })).await;
        assert_eq!(st, StatusCode::CREATED, "{d}");
        let (st, d) = self.emite(Profissional, &d, json!({})).await;
        assert_eq!(st, StatusCode::OK, "{d}");
        d
    }

    pub async fn emite(&self, cargo: Cargo, d: &Value, mais: Value) -> (StatusCode, Value) {
        let mut corpo = json!({ "versao": d["versao"], "pin": apoio::PIN });
        corpo.as_object_mut().unwrap().extend(mais.as_object().unwrap().clone());
        self.pede(0, cargo, "POST", &format!("/documentos/{}/emitir", d["id"].as_str().unwrap()), Some(corpo))
            .await
    }

    pub async fn compromisso(&self, casa: usize, situacao: &str, daqui: &str) -> Uuid {
        let c = &self.casas[casa];
        let (tipo, id) = (novo_id(), novo_id());
        sqlx::query("insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Consulta', 45)")
            .bind(c.id).bind(tipo).execute(&self.dono).await.unwrap();
        sqlx::query(
            "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, \
                 encaixe, criado_por, chegou_em) \
             values ($1, $2, $3, $4, $5, now() + $7::interval, now() + $7::interval + interval '45 minutes', $6, true, $2, \
                 case when $6 = 'chegou' then now() end)",
        )
        .bind(c.id).bind(id).bind(c.paciente).bind(c.profissional).bind(tipo).bind(situacao)
        .bind(sqlx::postgres::types::PgInterval { months: 0, days: daqui.parse().unwrap(), microseconds: 0 })
        .execute(&self.dono).await.unwrap();
        id
    }

    pub async fn conta(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql).fetch_one(&self.dono).await.unwrap()
    }

    /// Roda como a aplicação, com a segurança por linha, e devolve o erro do banco.
    pub async fn pelo_sql(&self, sql: &'static str) -> Result<u64, String> {
        let mut tx = self.app.tx_da_clinica(self.casas[0].id).await.unwrap();
        sqlx::query(sql).execute(&mut *tx).await.map(|r| r.rows_affected()).map_err(|e| e.to_string())
    }
}

pub fn codigo(v: &(StatusCode, Value)) -> (u16, &str) {
    (v.0.as_u16(), v.1["erro"]["codigo"].as_str().unwrap_or(""))
}

pub fn uuid(v: &Value) -> Uuid {
    v.as_str().unwrap().parse().unwrap()
}

pub async fn areas_da(b: &Prova, casa: usize, areas: &[&str]) {
    sqlx::query(
        "insert into clinica_areas (clinica_id, areas) values ($1, $2) \
         on conflict (clinica_id) do update set areas = excluded.areas",
    )
    .bind(b.casas[casa].id)
    .bind(areas)
    .execute(&b.dono)
    .await
    .unwrap();
}

/// A paciente da casa 0 vira animal, com tutor.
pub async fn vira_animal(b: &Prova) {
    let (c, t) = (&b.casas[0], novo_id());
    sqlx::query("update pacientes set nome = 'Pipoca', cpf = null, nascimento = (now() at time zone 'America/Sao_Paulo')::date - interval '3 years 2 months' where id = $1")
        .bind(c.paciente).execute(&b.dono).await.unwrap();
    sqlx::query("insert into tutores (clinica_id, id, nome, cpf, telefone, endereco) values ($1, $2, 'Otto Lemos', '52998224725', '(11) 90000-0001', 'Rua das Figueiras, 8')")
        .bind(c.id).bind(t).execute(&b.dono).await.unwrap();
    sqlx::query("insert into animais (clinica_id, paciente_id, tutor_id, especie, sexo, castrado) values ($1, $2, $3, 'cao', 'femea', true)")
        .bind(c.id).bind(c.paciente).bind(t).execute(&b.dono).await.unwrap();
    sqlx::query("insert into avaliacoes (clinica_id, id, paciente_id, ficha, quando, valores, feita_por) values ($1, $2, $3, 'sinais_animal', now(), '{\"peso\": 8.4}', $4)")
        .bind(c.id).bind(novo_id()).bind(c.paciente).bind(c.pessoas[&Profissional].id).execute(&b.dono).await.unwrap();
}
