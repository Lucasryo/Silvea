//! As ligações com a agenda de verdade, o motor de desfazer e um servidor falso neste computador do outro lado.
#![allow(clippy::unwrap_used, clippy::panic, clippy::expect_used)]

mod aberta;
mod avisos;
mod de_fora;
mod entrada;
mod ia;
mod whatsapp;

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use agenda::vagas::procura;
use apoio::{Banca, PIN};
use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    extract::Request,
    http::{HeaderMap, StatusCode, header},
    middleware::from_fn_with_state,
    response::{IntoResponse, Response},
};
use ligacoes::{Futuro, Livre, Procura};
use nucleo::{
    Cargo,
    banco::Tx,
    desfazer::{self, Motor},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use tower::ServiceExt;
use uuid::Uuid;

pub const TUDO: [&str; 7] = [
    "agenda.ler",
    "agenda.marcar",
    "pacientes.ler",
    "pacientes.gravar",
    "contatos.gravar",
    "dinheiro.ler",
    "opinioes.ler",
];

/// O que o programa faz em `online.rs`, sem os prazos.
fn vagas<'a>(tx: &'a mut Tx, fuso: &'a str, p: Procura) -> Futuro<'a, Vec<Livre>> {
    Box::pin(async move {
        let p = agenda::vagas::Procura {
            profissional_id: p.profissional_id,
            tipo_id: p.tipo_id,
            de: agenda::Dia(p.de),
            dias: p.dias,
            duracao_min: None,
            online: true,
            minuto: None,
            menos: None,
            maximo: p.maximo,
        };
        let l = procura(tx, fuso, p, OffsetDateTime::now_utc()).await?;
        Ok(l.iter()
            .map(|v| Livre {
                profissional_id: v.profissional_id,
                sala_id: v.sala_id,
                inicio: v.inicio.0,
                fim: v.fim.0,
            })
            .collect())
    })
}

pub struct Mesa {
    pub b: Banca,
    pub tipo: Uuid,
}

impl Mesa {
    pub async fn nova(dono: PgPool) -> Self {
        let b = Banca::nova_com(dono, |app| {
            let motor = Motor::novo(vec![agenda::area(), ligacoes::area()]);
            agenda::rotas()
                .merge(ligacoes::rotas(vagas))
                .merge(desfazer::rotas(motor.clone()))
                .layer(from_fn_with_state((app.clone(), motor), desfazer::camada))
                .merge(ligacoes::rotas_publicas(vagas))
                .with_state(app)
        })
        .await;
        let tipo = novo_id();
        for (n, c) in b.casas.iter().enumerate() {
            // O mesmo id nas duas: quem confunde clínica, erra aqui.
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "insert into tipos_atendimento (clinica_id, id, nome, duracao_min, online) values ('{0}', '{tipo}', 'Consulta', 60, true); \
                 insert into profissional_tipos (clinica_id, profissional_id, tipo_id) values ('{0}', '{1}', '{tipo}'); \
                 insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) \
                   select '{0}', gen_random_uuid(), '{1}', d, 480, 1080 from generate_series(0, 6) d; \
                 update pacientes set telefone = '(11) 9000{n}-0001', nascimento = '1968-03-02' where clinica_id = '{0}'; \
                 insert into modulos_clinica (clinica_id, modulo, estado) select '{0}', m, 'ligado' \
                   from unnest('{{api,agendamento_online,novos_contatos,ia_ligada}}'::text[]) m",
                c.id, c.profissional
            )))
            .execute(&b.dono)
            .await
            .unwrap();
        }
        Self { b, tipo }
    }

    pub async fn gerencia(&self, metodo: &str, rota: &str, corpo: Value) -> Value {
        let (st, v) =
            self.b.pede(0, Cargo::Gerencia, metodo, rota, (!corpo.is_null()).then_some(corpo)).await;
        assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
        v
    }

    /// Módulo sem linha, desligado ou de outro jeito, com a memória do servidor em dia.
    pub async fn modulo(&self, modulo: &str, estado: &str) {
        sqlx::query("update modulos_clinica set estado = $2 where modulo = $1")
            .bind(modulo)
            .bind(estado)
            .execute(&self.b.dono)
            .await
            .unwrap();
        for c in &self.b.casas {
            self.b.app.esquece_modulos(c.id).await;
        }
    }

    pub async fn chave(&self, n: usize, alcance: &[&str]) -> String {
        let corpo = json!({ "nome": "Robô do site", "alcance": alcance, "dias": 90, "pin": PIN });
        let (st, v) = self.b.pede(n, Cargo::Gerencia, "POST", "/ligacoes/chaves", Some(corpo)).await;
        assert_eq!(st, StatusCode::CREATED, "{v}");
        v["chave"].as_str().unwrap().to_owned()
    }

    /// Como outro sistema pede: sem cookie e sem o cabeçalho da tela.
    pub async fn fora(
        &self,
        slug: &str,
        chave: &str,
        metodo: &str,
        rota: &str,
        corpo: Value,
        mais: &[(&str, &str)],
    ) -> (StatusCode, HeaderMap, Value) {
        let mut mais = mais.to_vec();
        let quem = format!("Bearer {chave}");
        mais.push(("authorization", &quem));
        mais.push(("content-type", "application/json"));
        let corpo = if corpo.is_null() { vec![] } else { corpo.to_string().into_bytes() };
        let (st, h, b) = self.cru(slug, metodo, rota, corpo, &mais).await;
        (st, h, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }

    pub async fn cru(
        &self,
        slug: &str,
        metodo: &str,
        rota: &str,
        corpo: Vec<u8>,
        mais: &[(&str, &str)],
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut p = Request::builder()
            .method(metodo)
            .uri(rota)
            .header(header::HOST, format!("{slug}.localhost:8081"));
        for (n, v) in mais {
            p = p.header(*n, *v);
        }
        let r = self.b.rotas.clone().oneshot(p.body(Body::from(corpo)).unwrap()).await.unwrap();
        let (partes, corpo) = r.into_parts();
        (partes.status, partes.headers, to_bytes(corpo, 32 << 20).await.unwrap().to_vec())
    }

    /// O horário das `h`, daqui a `dias`, em horário de Brasília.
    pub fn as_(&self, dias: i64, h: i64) -> String {
        let d = OffsetDateTime::now_utc().date() + time::Duration::days(dias);
        format!("{d}T{h:02}:00:00-03:00")
    }

    pub async fn marca(&self, dias: i64, h: i64) -> Value {
        let c = &self.b.casas[0];
        let corpo = json!({ "paciente_id": c.paciente, "profissional_id": c.profissional, "tipo_id": self.tipo, "inicio": self.as_(dias, h),
            "nota": "segredo-da-nota dor no peito" });
        let (st, v) = self.b.pede(0, Cargo::Recepcao, "POST", "/agenda/compromissos", Some(corpo)).await;
        assert_eq!(st, StatusCode::CREATED, "{v}");
        v
    }

    pub async fn anda(&self, c: &Value, para: &str) -> Value {
        let mut corpo = json!({ "versao": c["versao"], "para": para });
        if para == "cancelado" {
            corpo["motivo"] = "segredo-do-motivo internada".into();
        }
        let rota = format!("/agenda/compromissos/{}/situacao", c["id"].as_str().unwrap());
        let (st, v) = self.b.pede(0, Cargo::Recepcao, "POST", &rota, Some(corpo)).await;
        assert!(st.is_success(), "{v}");
        v
    }

    pub async fn desfaz(&self) {
        let passo = self.b.passo(0).await;
        let (st, v) = self.b.volta(0, Cargo::Gerencia, passo, "desfazer").await;
        assert_eq!(st, StatusCode::OK, "{v}");
    }

    pub async fn num(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql).fetch_one(&self.b.dono).await.unwrap()
    }
    pub async fn faz(&self, sql: &str) {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(&self.b.dono).await.unwrap();
    }

    /// Passa o tempo de quem espera e dá uma volta na fila.
    pub async fn passa(&self) -> usize {
        self.faz("update ligacoes_entregas set proxima_em = now() where situacao = 'espera'").await;
        ligacoes::uma_volta(&self.b.app).await.unwrap()
    }
}

#[derive(Clone)]
pub struct Chegou {
    pub rota: String,
    pub cabeca: HeaderMap,
    pub corpo: String,
}
impl Chegou {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.corpo).unwrap()
    }
    pub fn h(&self, n: &str) -> &str {
        self.cabeca.get(n).and_then(|v| v.to_str().ok()).unwrap_or_default()
    }
}

#[derive(Clone)]
pub struct Diz {
    pub status: u16,
    pub cabeca: Vec<(&'static str, &'static str)>,
    pub corpo: String,
    pub demora: Duration,
}
pub fn diz(status: u16) -> Diz {
    Diz { status, cabeca: vec![], corpo: String::new(), demora: Duration::ZERO }
}

/// O outro lado. Responde o que estiver na fila de respostas; sem nada nela, 200.
#[derive(Clone)]
pub struct Falso {
    pub url: String,
    veio: Arc<Mutex<Vec<Chegou>>>,
    respostas: Arc<Mutex<VecDeque<Diz>>>,
}
impl Falso {
    pub async fn novo() -> Self {
        let porta = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let f = Self {
            url: format!("http://{}", porta.local_addr().unwrap()),
            veio: Arc::default(),
            respostas: Arc::default(),
        };
        let eu = f.clone();
        let atende = move |p: Request| {
            let eu = eu.clone();
            async move { eu.recebe(p).await }
        };
        tokio::spawn(async move { axum::serve(porta, Router::new().fallback(atende)).await });
        f
    }
    async fn recebe(&self, p: Request) -> Response {
        let (partes, corpo) = p.into_parts();
        let corpo: Bytes = to_bytes(corpo, 1 << 20).await.unwrap();
        self.veio.lock().unwrap().push(Chegou {
            rota: format!("{} {}", partes.method, partes.uri),
            cabeca: partes.headers,
            corpo: String::from_utf8(corpo.to_vec()).unwrap(),
        });
        let d = self.respostas.lock().unwrap().pop_front().unwrap_or_else(|| diz(200));
        tokio::time::sleep(d.demora).await;
        let mut r = (StatusCode::from_u16(d.status).unwrap(), d.corpo).into_response();
        for (n, v) in d.cabeca {
            r.headers_mut().insert(n, v.parse().unwrap());
        }
        r
    }
    pub fn responde(&self, l: impl IntoIterator<Item = Diz>) {
        self.respostas.lock().unwrap().extend(l);
    }
    pub fn tira(&self) -> Vec<Chegou> {
        std::mem::take(&mut *self.veio.lock().unwrap())
    }
}
