use apoio::{Banca, Ouvinte};
use axum::{
    Router,
    body::BodyDataStream,
    http::{StatusCode, header::HOST},
    routing::get,
};
use futures_util::StreamExt;
use nucleo::{Cargo, eventos, sessao::COOKIE};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

use super::*;

const PRAZO: Duration = Duration::from_secs(5);

struct Aberta(BodyDataStream);

impl Aberta {
    /// O próximo evento com nome, pulando sinal de vida. `None` quando a conexão fechou.
    async fn evento(&mut self) -> Option<(String, Value)> {
        loop {
            let b = tokio::time::timeout(PRAZO, self.0.next()).await.expect("nada chegou")?.unwrap();
            let t = String::from_utf8(b.to_vec()).unwrap();
            let campo = |c: &str| t.lines().find_map(|l| l.strip_prefix(c)).map(str::to_owned);
            if let Some(nome) = campo("event: ").filter(|n| n != "vivo") {
                return Some((nome, serde_json::from_str(&campo("data: ").unwrap()).unwrap()));
            }
        }
    }
    async fn so(&mut self, nome: &str) -> Value {
        loop {
            let (n, v) = self.evento().await.expect("fechou");
            if n == nome {
                return v;
            }
        }
    }
    async fn quieta(&mut self) -> bool {
        tokio::time::timeout(Duration::from_millis(300), self.evento()).await.is_err()
    }
}

struct Palco {
    _ouve: Ouvinte,
    b: Banca,
    vivo: Router,
    prontos: Arc<Prontos>,
    tipo: Uuid,
}

async fn palco(dono: PgPool, sinal: Duration) -> Palco {
    let b = Banca::nova(dono, crate::rotas()).await;
    let prontos = Arc::new(Prontos::com_sinal(sinal));
    let vivo = Router::new()
        .route("/ao-vivo", get(ao_vivo))
        .layer(Extension(prontos.clone()))
        .with_state(b.app.clone());
    let tipo = novo_id();
    sqlx::query(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Consulta', 30)",
    )
    .bind(b.casas[0].id)
    .bind(tipo)
    .execute(&b.dono)
    .await
    .unwrap();
    Palco { _ouve: b.ouve(), b, vivo, prontos, tipo }
}

impl Palco {
    async fn resposta(&self, casa: usize, c: Cargo, volta: bool) -> Response {
        let casa = &self.b.casas[casa];
        let mut p = Request::builder()
            .uri("/ao-vivo")
            .header(HOST, format!("{}.localhost", casa.slug))
            .header(header::COOKIE, format!("{COOKIE}={}", casa.pessoas[&c].token));
        if volta {
            p = p.header("last-event-id", "1");
        }
        self.vivo.clone().oneshot(p.body(Body::empty()).unwrap()).await.unwrap()
    }
    async fn abre(&self, casa: usize, c: Cargo) -> Aberta {
        let r = self.resposta(casa, c, false).await;
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()[header::CONTENT_TYPE], "text/event-stream");
        Aberta(r.into_body().into_data_stream())
    }
    /// Espera o ouvinte do banco ligar: ele manda `recarregue` quando começa a ouvir.
    async fn ouvindo(&self, telas: &mut [Aberta]) {
        for _ in 0..50 {
            let mut tx = self.b.app.tx_da_clinica(self.b.casas[0].id).await.unwrap();
            let id = novo_id();
            eventos::publica(&mut tx, self.b.casas[0].id, "espera", id, 0).await.unwrap();
            tx.commit().await.unwrap();
            if tokio::time::timeout(Duration::from_millis(200), telas[0].so("espera")).await.is_ok() {
                for t in telas.iter_mut() {
                    while !t.quieta().await {}
                }
                return;
            }
        }
        panic!("ninguém ouviu");
    }
    fn pedido(&self) -> Value {
        json!({ "paciente_id": self.b.casas[0].paciente, "profissional_id": self.b.casas[0].profissional,
            "tipo_id": self.tipo, "inicio": "2026-12-21T13:00:00Z" })
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn compromisso_chega_inteiro_a_todas_as_telas_da_clinica_com_uma_leitura(dono: PgPool) {
    let p = palco(dono, SINAL).await;
    let mut telas = vec![];
    for i in 0..20 {
        telas.push(p.abre(0, apoio::CARGOS[i % 5]).await);
    }
    let mut vizinha = p.abre(1, Cargo::Gerencia).await;
    p.ouvindo(&mut telas).await;
    while !vizinha.quieta().await {}
    let (st, c) = p.b.pede(0, Cargo::Recepcao, "POST", "/agenda/compromissos", Some(p.pedido())).await;
    assert_eq!(st, StatusCode::CREATED);
    for t in &mut telas {
        assert_eq!(t.so("compromisso").await, c);
    }
    assert_eq!(p.prontos.leituras.load(Ordering::Relaxed), 1, "uma leitura para vinte telas");
    assert!(vizinha.quieta().await, "a clínica do lado não fica sabendo");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn aviso_so_sai_depois_que_a_mudanca_fecha(dono: PgPool) {
    let p = palco(dono, SINAL).await;
    let mut telas = [p.abre(0, Cargo::Recepcao).await];
    p.ouvindo(&mut telas).await;
    let id = novo_id();
    let casa = p.b.casas[0].id;
    let mut tx = p.b.app.tx_da_clinica(casa).await.unwrap();
    eventos::publica(&mut tx, casa, "atendimento", id, 3).await.unwrap();
    assert!(telas[0].quieta().await, "transação aberta não avisa");
    tx.commit().await.unwrap();
    assert_eq!(telas[0].so("atendimento").await, json!({ "id": id, "versao": 3 }));
    let mut tx = p.b.app.tx_da_clinica(casa).await.unwrap();
    eventos::publica(&mut tx, casa, "atendimento", id, 4).await.unwrap();
    tx.rollback().await.unwrap();
    assert!(telas[0].quieta().await, "desistiu, ninguém fica sabendo");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn bloqueio_e_nome_novo_pedem_para_recarregar(dono: PgPool) {
    let p = palco(dono, SINAL).await;
    let mut telas = [p.abre(0, Cargo::Recepcao).await];
    p.ouvindo(&mut telas).await;
    let b = json!({ "inicio": "2026-12-25T03:00:00Z", "fim": "2026-12-26T03:00:00Z", "motivo": "Natal" });
    assert_eq!(
        p.b.pede(0, Cargo::Recepcao, "POST", "/agenda/bloqueios", Some(b)).await.0,
        StatusCode::CREATED
    );
    assert_eq!(telas[0].so("recarregue").await, json!({}), "o colega vê o bloqueio na hora");
    let rota = format!("/pacientes/{}", p.b.casas[0].paciente);
    let m = json!({ "versao": 1, "nome_social": "Nair" });
    assert_eq!(p.b.pede(0, Cargo::Recepcao, "PATCH", &rota, Some(m)).await.0, StatusCode::OK);
    assert_eq!(telas[0].so("recarregue").await, json!({}));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_perde_o_acesso_e_desligado(dono: PgPool) {
    let p = palco(dono, Duration::from_millis(100)).await;
    let mut sessao = p.abre(0, Cargo::Recepcao).await;
    let mut pessoa = p.abre(0, Cargo::Enfermagem).await;
    let mut permissao = p.abre(0, Cargo::Financeiro).await;
    let mut fica = p.abre(0, Cargo::Gerencia).await;
    // Direto no banco, sem aviso nenhum: é o pior caso. Só a permissão espera a memória da sessão mudar.
    let quem = |c: Cargo| p.b.casas[0].pessoas[&c].id;
    for (sql, u) in [
        ("delete from sessoes where usuario_id = $1", quem(Cargo::Recepcao)),
        ("update usuarios set ativo = false where id = $1", quem(Cargo::Enfermagem)),
        ("update usuarios set permissoes_menos = 1 where id = $1", quem(Cargo::Financeiro)),
    ] {
        sqlx::query(sql).bind(u).execute(&p.b.dono).await.unwrap();
    }
    p.b.app.esquece_pessoa(p.b.casas[0].id, quem(Cargo::Financeiro)).await;
    for t in [&mut sessao, &mut pessoa, &mut permissao] {
        while t.evento().await.is_some() {}
    }
    while !fica.quieta().await {}
    assert!(fica.quieta().await, "quem não mudou continua, com sinal de vida");
    assert_eq!(p.resposta(0, Cargo::Financeiro, false).await.status(), StatusCode::FORBIDDEN);
    assert_eq!(p.b.app.eventos.telas(), 1, "conexão fechada não deixa resto");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_volta_ou_atrasa_recebe_recarregue(dono: PgPool) {
    let p = palco(dono, SINAL).await;
    let mut volta = Aberta(p.resposta(0, Cargo::Recepcao, true).await.into_body().into_data_stream());
    assert_eq!(volta.evento().await.unwrap().0, "recarregue");
    let mut telas = [p.abre(0, Cargo::Recepcao).await];
    p.ouvindo(&mut telas).await;
    let casa = p.b.casas[0].id;
    let mut tx = p.b.app.tx_da_clinica(casa).await.unwrap();
    for i in 1..=400 {
        eventos::publica(&mut tx, casa, "atendimento", novo_id(), i).await.unwrap();
    }
    tx.commit().await.unwrap();
    // A tela não lê nada enquanto a fila enche.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(telas[0].evento().await.unwrap().0, "recarregue");
    assert!(telas[0].quieta().await, "a fila velha é jogada fora");
}

/// O banco derruba só a conexão que ouve. A tela é chamada uma vez, e já com o servidor ouvindo de novo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn queda_do_banco_pede_uma_busca_so(dono: PgPool) {
    let p = palco(dono, SINAL).await;
    let mut telas = [p.abre(0, Cargo::Recepcao).await];
    p.ouvindo(&mut telas).await;
    let sql = "select pg_terminate_backend(pid) from pg_stat_activity \
               where datname = current_database() and query ilike 'listen%'";
    assert_eq!(sqlx::query(sql).execute(&p.b.dono).await.unwrap().rows_affected(), 1);
    let (nome, dado) = telas[0].evento().await.unwrap();
    assert!(nome == "recarregue" && dado["espalha"].as_u64() > Some(0), "{nome} {dado}");
    let casa = p.b.casas[0].id;
    let mut tx = p.b.app.tx_da_clinica(casa).await.unwrap();
    eventos::publica(&mut tx, casa, "espera", novo_id(), 0).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(telas[0].evento().await.unwrap().0, "espera", "o que muda depois da busca chega");
}

#[test]
fn tela_aberta_cabe_em_pouca_memoria() {
    assert!(size_of::<Tela>() < 1024, "{}", size_of::<Tela>());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn outras_areas_chegam_so_como_endereco(dono: PgPool) {
    let p = palco(dono, SINAL).await;
    let mut telas = vec![p.abre(0, Cargo::Recepcao).await];
    let mut vizinha = p.abre(1, Cargo::Gerencia).await;
    p.ouvindo(&mut telas).await;
    while !vizinha.quieta().await {}
    let (escondido, id) = (novo_id(), novo_id());
    let mut tx = p.b.app.tx_da_clinica(p.b.casas[0].id).await.unwrap();
    eventos::publica(&mut tx, p.b.casas[0].id, "coisa_nova", escondido, 1).await.unwrap();
    eventos::publica(&mut tx, p.b.casas[0].id, "documento", id, 3).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(telas[0].so("mudou").await, json!({ "tipo": "documento", "id": id, "versao": 3 }));
    // O pedido de uma IA chega ao sino e à fila na hora, sem dizer o que ela pediu. A sessão tirada do pacote à mão não
    // passa pelo caixa nem pela agenda: sem o aviso dela, o que falta receber ficaria velho na tela.
    for tipo in ["pedido_ia", "pacote_vendido"] {
        let mut tx = p.b.app.tx_da_clinica(p.b.casas[0].id).await.unwrap();
        eventos::publica(&mut tx, p.b.casas[0].id, tipo, id, 1).await.unwrap();
        tx.commit().await.unwrap();
        assert_eq!(telas[0].so("mudou").await, json!({ "tipo": tipo, "id": id, "versao": 1 }));
    }
    assert!(telas[0].quieta().await, "tipo fora da lista não sai");
    assert!(vizinha.quieta().await);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn recado_da_silvea_chega_a_todas_as_clinicas(dono: PgPool) {
    let p = palco(dono, SINAL).await;
    let mut telas = vec![p.abre(0, Cargo::Recepcao).await];
    let mut vizinha = p.abre(1, Cargo::Gerencia).await;
    p.ouvindo(&mut telas).await;
    while !vizinha.quieta().await {}
    let mut tx = p.b.app.tx_da_clinica(p.b.casas[0].id).await.unwrap();
    eventos::publica(&mut tx, uuid::Uuid::nil(), "comunicado", novo_id(), 1).await.unwrap();
    tx.commit().await.unwrap();
    telas[0].so("comunicado").await;
    vizinha.so("comunicado").await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn resposta_do_pedido_de_ajuda_so_chega_a_clinica_que_pediu(dono: PgPool) {
    let p = palco(dono, SINAL).await;
    let mut telas = vec![p.abre(0, Cargo::Recepcao).await];
    let mut vizinha = p.abre(1, Cargo::Gerencia).await;
    p.ouvindo(&mut telas).await;
    while !vizinha.quieta().await {}
    let mut tx = p.b.app.tx_da_clinica(p.b.casas[0].id).await.unwrap();
    eventos::publica(&mut tx, p.b.casas[0].id, "ajuda", novo_id(), 1).await.unwrap();
    tx.commit().await.unwrap();
    telas[0].so("ajuda").await;
    assert!(vizinha.quieta().await);
}

/// Rota só deste teste, fora da lista do servidor.
const PARADA: &str = "/parada";

/// A clínica paga com a tela já aberta. A conferência da conexão não pode devolver à memória a clínica de antes.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn tela_aberta_nao_devolve_a_clinica_velha(dono: PgPool) {
    let p = palco(dono, SINAL).await;
    let (app, dono) = (&p.b.app, &p.b.dono);
    let (casa, quem) = (&p.b.casas[0], &p.b.casas[0].pessoas[&Cargo::Gerencia]);
    let rotas = Router::new()
        .route("/ao-vivo", get(ao_vivo))
        .route_layer(axum::middleware::from_fn_with_state(app.clone(), nucleo::vigia::vigia))
        .route(PARADA, get(|Quem(s): Quem| async move { s.clinica.suspensa.to_string() }))
        .layer(Extension(p.prontos.clone()))
        .with_state(app.clone());
    let pede = |rota: &'static str| {
        let pedido = Request::builder()
            .uri(rota)
            .header(HOST, format!("{}.localhost", casa.slug))
            .header(header::COOKIE, format!("{COOKIE}={}", quem.token));
        rotas.clone().oneshot(pedido.body(Body::empty()).unwrap())
    };
    let parada = || async {
        axum::body::to_bytes(pede(PARADA).await.unwrap().into_body(), 10).await.unwrap() == "true"
    };
    let muda = |sim: bool| async move {
        let sql = "update clinicas set suspensa = $2 where id = $1";
        sqlx::query(sql).bind(casa.id).bind(sim).execute(dono).await.unwrap();
        app.esquece(casa.id).await;
    };
    muda(true).await;
    let mut telas = [Aberta(pede("/ao-vivo").await.unwrap().into_body().into_data_stream())];
    // Quem ouve o banco limpa a memória inteira ao ligar: antes disso, a clínica velha sumiria por acaso.
    p.ouvindo(&mut telas).await;
    assert!(parada().await);
    muda(false).await;
    app.esquece_pessoa(casa.id, quem.id).await;
    // A conexão só anda quando alguém lê: dá a ela tempo de sobra para conferir a sessão antes de qualquer pedido.
    let le = async { while telas[0].0.next().await.is_some() {} };
    assert!(tokio::time::timeout(Duration::from_secs(3), le).await.is_err(), "a tela continua aberta");
    assert!(!parada().await, "a clínica paga continuou parada na memória");
}

/// O navegador não conta comentário à tela. Com nome, ela percebe o fio que parou sem cair.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_sinal_de_vida_chega_a_tela(dono: PgPool) {
    let p = palco(dono, Duration::from_millis(50)).await;
    let mut t = p.abre(0, Cargo::Recepcao).await;
    loop {
        let b = tokio::time::timeout(PRAZO, t.0.next()).await.expect("nada chegou").unwrap().unwrap();
        if b.starts_with(b"event: vivo\ndata: {}\n\n") {
            return;
        }
        assert!(!b.starts_with(b": vivo"), "sinal sem nome não chega à tela");
    }
}
