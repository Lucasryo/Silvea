//! Apoio dos testes: duas clínicas, uma pessoa de cada cargo e um jeito curto de fazer pedidos.
//! O pedido passa pelo caminho de verdade: endereço, cookie, papel do banco e segurança por linha.
#![allow(clippy::unwrap_used, clippy::panic, clippy::missing_panics_doc, clippy::must_use_candidate)]

use std::collections::HashMap;

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, HeaderName, Request, StatusCode, header},
};
use futures_util::StreamExt as _;
use nucleo::{
    App, Cargo, Config,
    banco::conecta,
    novo_id,
    sessao::{COOKIE, novo_token},
};
use serde_json::Value;
use sqlx::{PgPool, postgres::PgConnectOptions};
use time::Duration;
use tower::ServiceExt;
use uuid::Uuid;

/// PIN de toda pessoa da `Banca`: 2468.
pub const PIN: &str = "2468";
const PIN_HASH: &str =
    "$argon2id$v=19$m=19456,t=2,p=1$mKRErtOrqV54Q/rpwCyZJw$TDQ9TIgrAyha1CSVP5JfKUAP+qNJ4HO1/oxXH5tj9jo";

pub const CARGOS: [Cargo; 5] =
    [Cargo::Recepcao, Cargo::Profissional, Cargo::Enfermagem, Cargo::Financeiro, Cargo::Gerencia];

/// O que o aplicativo de códigos mostraria daqui a `passos` de 30 segundos. O segredo vem em base32, como a tela dá.
pub fn codigo_de(segredo: &Value, passos: i64) -> String {
    let (mut bits, mut n, mut s) = (0u32, 0, vec![]);
    for c in segredo.as_str().unwrap().bytes() {
        bits = (bits << 5) | u32::from(if c.is_ascii_digit() { c - b'2' + 26 } else { c - b'A' });
        n += 5;
        if n >= 8 {
            n -= 8;
            s.push(u8::try_from(bits >> n).unwrap());
            bits &= (1 << n) - 1;
        }
    }
    nucleo::fator::codigo_de(&s, time::OffsetDateTime::now_utc().unix_timestamp() + passos * 30)
}

pub struct Pessoa {
    pub id: Uuid,
    pub token: String,
}

pub struct Casa {
    pub id: Uuid,
    pub slug: &'static str,
    pub pessoas: HashMap<Cargo, Pessoa>,
    /// Dono da agenda e do prontuário: é a pessoa de cargo Profissional.
    pub profissional: Uuid,
    pub sala: Uuid,
    pub paciente: Uuid,
}

pub struct Banca {
    pub app: App,
    rotas: Router,
    /// Conexão de dono, que enxerga tudo. Só para preparar e conferir.
    pub dono: PgPool,
    /// `casas[0]` é a Lumiar e `casas[1]` é a Aroeira.
    pub casas: [Casa; 2],
}

impl Banca {
    /// Chame de um `#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]` que recebe `PgPool`.
    pub async fn nova(dono: PgPool, rotas: Router<App>) -> Self {
        Self::nova_com(dono, |app| rotas.with_state(app)).await
    }

    /// Para montar as rotas com o `App` na mão, como o programa inteiro faz.
    pub async fn nova_com(dono: PgPool, rotas: impl FnOnce(App) -> Router) -> Self {
        let opcoes: PgConnectOptions = (*dono.connect_options()).clone();
        let url = format!(
            "postgres://silvea_admin:dev@{}:{}/{}",
            opcoes.get_host(),
            opcoes.get_port(),
            opcoes.get_database().unwrap()
        );
        let banco = conecta(opcoes, 5).await.unwrap();
        let app = App::novo(Config::de_teste(url), banco);
        let casas = [casa(&dono, "lumiar").await, casa(&dono, "aroeira").await];
        Self { rotas: rotas(app.clone()), app, dono, casas }
    }

    /// Pedido de uma pessoa da casa `n`. Devolve o status e o corpo.
    pub async fn pede(
        &self,
        n: usize,
        c: Cargo,
        metodo: &str,
        rota: &str,
        corpo: Option<Value>,
    ) -> (StatusCode, Value) {
        let casa = &self.casas[n];
        self.pede_com(casa.slug, Some(&casa.pessoas[&c].token), metodo, rota, corpo).await
    }

    /// Igual a `pede`, escolhendo o endereço e o token: serve para tentar entrar na casa do vizinho.
    pub async fn pede_com(
        &self,
        slug: &str,
        token: Option<&str>,
        metodo: &str,
        rota: &str,
        corpo: Option<Value>,
    ) -> (StatusCode, Value) {
        let cookie = token.map(|t| format!("{COOKIE}={t}"));
        let (status, _, corpo) = self.pede_cru(slug, cookie.as_deref(), metodo, rota, corpo).await;
        (status, corpo)
    }

    /// O pedido com o cookie escrito inteiro, e os cabeçalhos da resposta: serve para a plataforma, que tem outra
    /// sessão, e para conferir o cookie que volta.
    pub async fn pede_cru(
        &self,
        slug: &str,
        cookie: Option<&str>,
        metodo: &str,
        rota: &str,
        corpo: Option<Value>,
    ) -> (StatusCode, HeaderMap, Value) {
        let mut p = Request::builder()
            .method(metodo)
            .uri(rota)
            .header(header::HOST, format!("{slug}.localhost:8081"))
            .header("x-silvea", "1")
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(c) = cookie {
            p = p.header(header::COOKIE, c);
        }
        let p = p.body(corpo.map_or_else(Body::empty, |c| Body::from(c.to_string()))).unwrap();
        let (status, cabeca, bruto) = self.manda(p).await;
        (status, cabeca, serde_json::from_slice(&bruto).unwrap_or(Value::Null))
    }

    /// Pedido de uma pessoa da casa `n` com qualquer corpo, e a resposta como veio: serve para arquivo.
    pub async fn pede_arquivo(
        &self,
        n: usize,
        c: Cargo,
        metodo: &str,
        rota: &str,
        corpo: Vec<u8>,
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        self.pede_como(n, c, metodo, rota, corpo, &[]).await
    }

    /// Igual a `pede_arquivo`, com mais cabeçalhos: serve para pedir como o navegador pede.
    pub async fn pede_como(
        &self,
        n: usize,
        c: Cargo,
        metodo: &str,
        rota: &str,
        corpo: Vec<u8>,
        mais: &[(HeaderName, &str)],
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let casa = &self.casas[n];
        let mut p = Request::builder()
            .method(metodo)
            .uri(rota)
            .header(header::HOST, format!("{}.localhost:8081", casa.slug))
            .header("x-silvea", "1")
            .header(
                header::CONTENT_TYPE,
                if corpo.starts_with(b"{") { "application/json" } else { "application/octet-stream" },
            )
            .header(header::COOKIE, format!("{COOKIE}={}", casa.pessoas[&c].token));
        for (k, v) in mais {
            p = p.header(k, *v);
        }
        self.manda(p.body(Body::from(corpo)).unwrap()).await
    }

    /// Pede um papel e devolve o que está escrito nele, com um espaço entre as palavras. Quando não vem PDF, devolve o
    /// corpo como veio. Quem lê o PDF é o `pdftotext`, do pacote poppler-utils.
    pub async fn papel(&self, n: usize, c: Cargo, rota: &str) -> (StatusCode, String) {
        let (st, h, b) = self.pede_arquivo(n, c, "GET", rota, vec![]).await;
        if st != StatusCode::OK {
            return (st, String::from_utf8_lossy(&b).into_owned());
        }
        assert_eq!(h[header::CONTENT_TYPE], "application/pdf", "{rota}");
        assert!(b.starts_with(b"%PDF"), "{rota}");
        let f = std::env::temp_dir().join(format!("silvea-{}.pdf", novo_id()));
        std::fs::write(&f, b).unwrap();
        let s = std::process::Command::new("pdftotext").args(["-layout"]).arg(&f).arg("-").output();
        std::fs::remove_file(&f).unwrap();
        let t = String::from_utf8(s.unwrap().stdout).unwrap();
        (st, t.split_whitespace().collect::<Vec<_>>().join(" "))
    }

    /// Papel de uma clínica, pedido por outra que pode tudo, não existe.
    pub async fn papel_do_vizinho(&self, rota: &str) {
        let (st, t) = self.papel(1, Cargo::Gerencia, rota).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{rota}: {t}");
    }

    /// Quantas vezes o histórico da casa `n` diz que imprimiram isto.
    pub async fn impressos(&self, n: usize, alvo: &str) -> i64 {
        sqlx::query_scalar(
            "select count(*) from auditoria where clinica_id = $1 and acao = 'imprimiu' and alvo = $2",
        )
        .bind(self.casas[n].id)
        .bind(alvo)
        .fetch_one(&self.dono)
        .await
        .unwrap()
    }

    async fn manda(&self, p: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
        let r = self.rotas.clone().oneshot(p).await.unwrap();
        let (status, cabeca) = (r.status(), r.headers().clone());
        let (mut partes, mut tudo) = (r.into_body().into_data_stream(), vec![]);
        while let Some(p) = partes.next().await {
            tudo.extend_from_slice(&p.unwrap());
            assert!(tudo.len() <= 64 << 20, "resposta sem fim");
        }
        // A compressão lê de novo depois do fim. Resposta que entra em pânico aí chega cortada no navegador.
        assert!(partes.next().await.is_none());
        (status, cabeca, tudo)
    }
}

async fn casa(dono: &PgPool, slug: &'static str) -> Casa {
    let (id, sala, profissional, paciente) = (novo_id(), novo_id(), novo_id(), novo_id());
    sqlx::query("insert into clinicas (id, slug, nome) values ($1, $2, $2)")
        .bind(id)
        .bind(slug)
        .execute(dono)
        .await
        .unwrap();
    sqlx::query("insert into salas (clinica_id, id, nome) values ($1, $2, 'Consultório 1')")
        .bind(id)
        .bind(sala)
        .execute(dono)
        .await
        .unwrap();
    let mut pessoas = HashMap::new();
    for c in CARGOS {
        let (token, resumo) = novo_token().unwrap();
        let u = novo_id();
        sqlx::query(
            "insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash, pin_hash) values ($1, $2, $3, $4, $3, 'x', $5)",
        )
        .bind(id).bind(u).bind(c.nome()).bind(format!("{}@{slug}.exemplo", c.nome().to_lowercase()))
        .bind(PIN_HASH)
        .execute(dono).await.unwrap();
        sqlx::query(
            "insert into sessoes (clinica_id, token_hash, usuario_id, expira_em) values ($1, $2, $3, now() + $4)",
        )
        .bind(id).bind(resumo.as_slice()).bind(u).bind(Duration::hours(1)).execute(dono).await.unwrap();
        if c == Cargo::Profissional {
            sqlx::query(
                "insert into profissionais (clinica_id, id, usuario_id, nome, curto, sala_id) \
                 values ($1, $2, $3, 'Dra. Marina Falcão', 'Dra. Marina', $4)",
            )
            .bind(id)
            .bind(profissional)
            .bind(u)
            .bind(sala)
            .execute(dono)
            .await
            .unwrap();
        }
        pessoas.insert(c, Pessoa { id: u, token });
    }
    sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Nair Coelho')")
        .bind(id)
        .bind(paciente)
        .execute(dono)
        .await
        .unwrap();
    Casa { id, slug, pessoas, profissional, sala, paciente }
}
