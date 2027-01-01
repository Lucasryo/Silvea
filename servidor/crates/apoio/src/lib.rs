//! Apoio dos testes: duas clínicas, uma pessoa de cada cargo e um jeito curto de fazer pedidos.
//! O pedido passa pelo caminho de verdade: endereço, cookie, papel do banco e segurança por linha.
#![allow(clippy::unwrap_used, clippy::panic, clippy::missing_panics_doc, clippy::must_use_candidate)]

use std::collections::HashMap;

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, HeaderName, Request, StatusCode, header},
    middleware::from_fn_with_state,
    response::Response,
};
use futures_util::StreamExt as _;
use nucleo::{
    App, Cargo, Config,
    banco::conecta,
    desfazer::{self, Area, Motor},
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
    // O código anterior só vale até a virada: em cima dela, ele envelhece antes de o servidor conferir.
    let agora = || time::OffsetDateTime::now_utc().unix_timestamp();
    while passos < 0 && agora() % 30 >= 27 {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    nucleo::fator::codigo_de(&s, agora() + passos * 30)
}

/// O ouvinte segura o banco do teste: ligado no fim, o Postgres espera cinco segundos e desiste de apagar.
pub struct Ouvinte(tokio::task::JoinHandle<()>);

impl Drop for Ouvinte {
    fn drop(&mut self) {
        self.0.abort();
    }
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
    pub rotas: Router,
    /// Conexão de dono, que enxerga tudo. Só para preparar e conferir.
    pub dono: PgPool,
    /// `casas[0]` é a Lumiar e `casas[1]` é a Aroeira.
    pub casas: [Casa; 2],
}

/// Um relógio que o teste acerta: `now()` sem esquema acha primeiro este, em toda conexão que nasce depois. Chame antes
/// de montar a `Banca`, e acerte com [`Banca::acerta`]. `current_date` e o padrão das colunas seguem na hora real.
pub async fn poe_relogio(dono: &PgPool) {
    sqlx::raw_sql(
        "create schema relogio; create table relogio.desvio (quanto interval not null); \
         insert into relogio.desvio values ('0'); \
         create function relogio.now() returns timestamptz language sql stable \
             as $$ select pg_catalog.now() + (select quanto from relogio.desvio) $$; \
         grant usage on schema relogio to public; grant select on relogio.desvio to public; \
         do $$ begin \
             execute format('alter database %I set search_path = relogio, public, pg_catalog', current_database()); \
         end $$",
    )
    .execute(dono)
    .await
    .unwrap();
}

impl Banca {
    /// Para o banco, passa a ser esta hora de Brasília, como `2027-03-03 23:30`. Pede [`poe_relogio`] antes. Quem estava
    /// dentro continua dentro.
    pub async fn acerta(&self, quando: &str) {
        let mut tx = self.dono.begin().await.unwrap();
        for sql in [
            "update relogio.desvio set quanto = ($1 || '-03')::timestamptz - pg_catalog.now()",
            "update sessoes set expira_em = ($1 || '-03')::timestamptz + interval '1 hour' where expira_em > pg_catalog.now()",
            "update plataforma_sessoes set expira_em = ($1 || '-03')::timestamptz + interval '1 hour' where expira_em > pg_catalog.now()",
        ] {
            sqlx::query(sql).bind(quando).execute(&mut *tx).await.unwrap();
        }
        tx.commit().await.unwrap();
    }

    /// Chame de um `#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]` que recebe `PgPool`.
    pub async fn nova(dono: PgPool, rotas: Router<App>) -> Self {
        Self::nova_com(dono, |app| rotas.with_state(app)).await
    }

    /// Com o motor de desfazer ligado por fora, como no programa.
    pub async fn com_motor(dono: PgPool, rotas: Router<App>, area: Area) -> Self {
        Self::nova_com(dono, |app| {
            let motor = Motor::novo(vec![area]);
            let por_fora = from_fn_with_state((app.clone(), motor.clone()), desfazer::camada);
            rotas.merge(desfazer::rotas(motor)).layer(por_fora).with_state(app)
        })
        .await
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

    /// A profissão das duas casas. Módulo que não é dela não funciona nem ligado.
    pub async fn atende(&self, areas: &[&str]) {
        sqlx::query(
            "insert into clinica_areas (clinica_id, areas) select id, $1 from clinicas \
             on conflict (clinica_id) do update set areas = excluded.areas",
        )
        .bind(areas)
        .execute(&self.dono)
        .await
        .unwrap();
        for c in &self.casas {
            self.app.esquece_modulos(c.id).await;
        }
    }

    /// A Silvea dá (`ligado`) ou tira (`fora`) um recurso de uma clínica, como a exceção que se faz no painel.
    pub async fn recurso(&self, clinica: Uuid, modulo: &str, estado: &str) {
        sqlx::query(
            "insert into recursos_clinica (clinica_id, modulo, estado) values ($1, $2, $3) \
             on conflict (clinica_id, modulo) do update set estado = excluded.estado",
        )
        .bind(clinica)
        .bind(modulo)
        .bind(estado)
        .execute(&self.dono)
        .await
        .unwrap();
        self.app.esquece_modulos(clinica).await;
    }

    /// A casa 0 com duas profissões: a de quem já atende nela e a de uma colega nova. Devolve o id e o token da colega.
    pub async fn duas_profissoes(&self, minha: &str, dela: &str) -> (Uuid, String) {
        self.atende(&[minha, dela]).await;
        let (u, p) = (novo_id(), novo_id());
        let (token, resumo) = novo_token().unwrap();
        sqlx::query(
            "with m as (update profissionais set area = $5 where id = $7), \
             u as (insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash, pin_hash) \
                 select clinica_id, $2, 'Lia Prado', 'lia@lumiar.exemplo', cargo, 'x', pin_hash from usuarios \
                 where clinica_id = $1 and cargo = 'Profissional'), \
             p as (insert into profissionais (clinica_id, id, usuario_id, nome, curto, area, conselho) values ($1, $3, $2, 'Lia Prado', 'Lia', $6, 'CRN 12345 SP')) \
             insert into sessoes (clinica_id, token_hash, usuario_id, expira_em) values ($1, $4, $2, now() + interval '1 hour')",
        )
        .bind(self.casas[0].id)
        .bind(u)
        .bind(p)
        .bind(resumo.as_slice())
        .bind(minha)
        .bind(dela)
        .bind(self.casas[0].profissional)
        .execute(&self.dono)
        .await
        .unwrap();
        self.app.esquece(self.casas[0].id).await;
        (p, token)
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

    /// Liga o ouvinte do banco enquanto o que volta daqui viver.
    #[must_use]
    pub fn ouve(&self) -> Ouvinte {
        Ouvinte(tokio::spawn(nucleo::eventos::ouve(self.app.clone())))
    }

    /// Tudo o que o desfazer promete repor, linha por linha, sem a `versao`, que só anda para a frente.
    pub async fn foto(&self, n: usize) -> Value {
        let tabelas: Vec<(String, String)> =
            sqlx::query_as("select tabela, clinica from passo_tabelas order by tabela")
                .fetch_all(&self.dono)
                .await
                .unwrap();
        // Uma ida só: são mais de cem tabelas, e cada ação tira seis fotos.
        let mut partes = vec![];
        for (tabela, clinica) in tabelas {
            // O que não vale mais fica guardado, e não conta: a volta não apaga, ela anula.
            let vale = match tabela.as_str() {
                "lancamentos" | "producao" | "orcamentos" => "situacao <> 'cancelado'",
                "autorizacoes" => "situacao <> 'cancelada'",
                "extrato_cargas" => "desfeita_em is null",
                "extrato_fixas" => "repete is not null",
                "orcamento_contatos" | "repasse_ajustes" | "extrato_fechamentos" => "desfeito_em is null",
                "repasse_fechamentos" => "reaberto_em is null",
                "recados" => "apagado_em is null",
                "alergias" => "retirada_em is null",
                "rdo_anotacoes" => "tirada_em is null",
                "chamadas" => "tirada_em is null",
                "usuarios" => "ativo",
                // Nasce do cancelamento e some sozinha quando alguém volta ao lugar: só conta a que alguém pegou ou fechou.
                "vagas_abertas" => "dono is not null or situacao = 'fechada'",
                "arcadas" => "dentes <> '{}' or plano <> '[]'",
                _ => "true",
            };
            let sql = if tabela == "estoque_movimentos" {
                // Aqui a volta é um movimento contrário: o que importa é a soma.
                "select coalesce(jsonb_agg(to_jsonb(x) order by to_jsonb(x)::text), '[]') from ( \
                   select item_id, lote_id, tipo, destino, sum(quantidade) as soma from estoque_movimentos \
                   where clinica_id = $1 group by 1, 2, 3, 4 having sum(quantidade) <> 0) x"
                    .to_owned()
            } else {
                format!(
                    "select coalesce(jsonb_agg(to_jsonb(t) - '{{versao,lido_ate,pin_erros,pin_preso_ate}}'::text[] order by (to_jsonb(t) - '{{versao,lido_ate,pin_erros,pin_preso_ate}}'::text[])::text), '[]') \
                     from {tabela} t where {clinica} = $1 and {vale}"
                )
            };
            partes.push(format!("select '{tabela}', ({sql})"));
        }
        let foto: Vec<(String, Value)> = sqlx::query_as(sqlx::AssertSqlSafe(partes.join(" union all ")))
            .bind(self.casas[n].id)
            .fetch_all(&self.dono)
            .await
            .unwrap();
        Value::Object(foto.into_iter().collect())
    }

    /// O último passo gravado na casa.
    pub async fn passo(&self, n: usize) -> Uuid {
        sqlx::query_scalar("select id from passos where clinica_id = $1 order by id desc limit 1")
            .bind(self.casas[n].id)
            .fetch_one(&self.dono)
            .await
            .unwrap()
    }

    /// Lê a prévia e diz sim. `ida` é `desfazer` ou `refazer`. Motivo e PIN vão só quando a prévia pede.
    pub async fn volta(&self, n: usize, c: Cargo, passo: Uuid, ida: &str) -> (StatusCode, Value) {
        let rota = format!("/passos/{passo}/{ida}");
        let (st, p) = self.pede(n, c, "GET", &rota, None).await;
        if st != StatusCode::OK || p["pode"] != Value::Bool(true) {
            return (st, p);
        }
        let mut sim = serde_json::json!({ "versao": p["versao"] });
        if p["pede"]["motivo"] == Value::Bool(true) {
            sim["motivo"] = "Foi engano no balcão".into();
        }
        if p["pede"]["pin"] == Value::Bool(true) {
            sim["pin"] = PIN.into();
        }
        self.pede(n, c, "POST", &rota, Some(sim)).await
    }

    /// Faz, desfaz, refaz e desfaz de novo, conferindo o banco inteiro a cada parada. Devolve o que a ação
    /// respondeu, a prévia, e deixa o banco como estava antes dela.
    pub async fn vai_e_volta(&self, c: Cargo, metodo: &str, rota: &str, corpo: Value) -> (Value, Value) {
        let antes = self.foto(0).await;
        let (st, feito) = self.pede(0, c, metodo, rota, Some(corpo)).await;
        assert!(st.is_success(), "{metodo} {rota}: {st} {feito}");
        let passo = self.passo(0).await;
        let depois = self.foto(0).await;
        let (st, previa) = self.pede(0, c, "GET", &format!("/passos/{passo}/desfazer"), None).await;
        assert_eq!((st, &previa["pode"]), (StatusCode::OK, &Value::Bool(true)), "{rota}: {previa}");
        assert!(!previa["volta"].as_array().unwrap().is_empty(), "{rota} sem frase: {previa}");
        assert_eq!(self.foto(0).await, depois, "a prévia mexeu no banco");
        for (ida, certa) in [("desfazer", &antes), ("refazer", &depois), ("desfazer", &antes)] {
            let (st, r) = self.volta(0, c, passo, ida).await;
            assert_eq!(st, StatusCode::OK, "{ida} {rota}: {r}");
            assert!(r["passo"].is_string(), "{ida} {rota}: {r}");
            igual(&self.foto(0).await, certa, &format!("{ida} {rota}"));
        }
        (feito, previa)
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
        le(self.abre(n, c, metodo, rota, corpo, mais).await).await
    }

    /// Manda o pedido e devolve a resposta sem ler o corpo: serve para fazer de conta que a rede de quem baixa é lenta.
    pub async fn abre(
        &self,
        n: usize,
        c: Cargo,
        metodo: &str,
        rota: &str,
        corpo: Vec<u8>,
        mais: &[(HeaderName, &str)],
    ) -> Response {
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
        self.rotas.clone().oneshot(p.body(Body::from(corpo)).unwrap()).await.unwrap()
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

    /// Um pedido como ele é, para quem precisa escolher o endereço ou um cabeçalho.
    pub async fn manda(&self, p: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
        le(self.rotas.clone().oneshot(p).await.unwrap()).await
    }
}

async fn le(r: Response) -> (StatusCode, HeaderMap, Vec<u8>) {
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

/// Compara duas fotos e mostra só a tabela que mudou.
pub fn igual(a: &Value, b: &Value, onde: &str) {
    for (t, v) in a.as_object().unwrap() {
        assert_eq!(v, &b[t], "{onde}: {t}");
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
                "insert into profissionais (clinica_id, id, usuario_id, nome, curto, sala_id, conselho) \
                 values ($1, $2, $3, 'Dra. Marina Falcão', 'Dra. Marina', $4, 'CRM 123456 SP')",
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
