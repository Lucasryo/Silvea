//! O laço que pergunta aos bancos, nos dias ruins: banco lento, dois servidores, servidor cortado e lista pela metade. É
//! dinheiro do paciente, e em todos cada Pix entra uma vez, sem resto nem crédito em dobro.
use std::time::{Duration, Instant};

use nucleo::{App, Cargo::Gerencia, banco::conecta, novo_id};
use serde_json::json;
use sqlx::PgPool;
use tokio::{sync::watch, task::JoinHandle};
use uuid::Uuid;

use crate::{
    banco::{BancoFalso, codigo, conta, do_caixa, ligada, pergunta, sobe},
    comum::{Palco, rota},
};

/// Confere de perto até acontecer. O limite só existe para o teste não ficar preso.
async fn ate(que: &str, mut foi: impl AsyncFnMut() -> bool) {
    let t = Instant::now();
    while !foi().await {
        assert!(t.elapsed().as_secs() < 10, "não aconteceu em dez segundos: {que}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

struct Laco {
    /// `true` manda parar. `false` só acorda da pausa entre duas voltas.
    avisa: watch::Sender<bool>,
    roda: JoinHandle<()>,
}
fn laco(app: &App) -> Laco {
    let (avisa, parou) = watch::channel(false);
    Laco { avisa, roda: tokio::spawn(financeiro::pergunta_ao_banco(app.clone(), parou)) }
}

/// Outro servidor no mesmo banco de dados, com as conexões dele.
async fn outro_servidor(p: &Palco) -> App {
    let banco = conecta((*p.b.dono.connect_options()).clone(), 5).await.unwrap();
    App::novo(p.b.app.config.clone(), banco)
}

/// Chegou a vez desta clínica. No meio de uma conversa, é a vez dela que venceu.
async fn vez(p: &Palco, casa: usize) {
    sqlx::query("update pix_banco set proxima_em = now() where clinica_id = $1")
        .bind(p.b.casas[casa].id)
        .execute(&p.b.dono)
        .await
        .unwrap();
}
async fn baixas(p: &Palco, casa: usize) -> i64 {
    sqlx::query_scalar("select count(*) from pix_entrou where clinica_id = $1 and situacao = 'baixou'")
        .bind(p.b.casas[casa].id)
        .fetch_one(&p.b.dono)
        .await
        .unwrap()
}
/// Quantas baixas estão paradas no meio, esperando uma conta que alguém segura.
async fn no_meio(p: &Palco) -> i64 {
    p.conta("select count(*) from pg_stat_activity where datname = current_database() and wait_event_type = 'Lock'")
        .await
}
/// Ligar também pergunta, para provar: a conta das perguntas começa aqui.
fn prende(b: &BancoFalso) {
    let mut d = b.d.lock().unwrap();
    (d.preso, d.perguntas) = (true, 0);
}
fn solta(b: &BancoFalso) {
    b.d.lock().unwrap().preso = false;
}
fn perguntas(b: &BancoFalso) -> usize {
    b.d.lock().unwrap().perguntas
}

/// Cinco Pix em quatro contas: um certo, um a menos, um a mais, e um a menos com o resto e um real pagos depois.
async fn caem(p: &Palco, b: &BancoFalso) -> Vec<Uuid> {
    let mut contas = vec![];
    for (valor, pagos) in [
        (40_000, &["400.00"][..]),
        (40_000, &["150.00"]),
        (20_000, &["250.00"]),
        (40_000, &["150.00", "251.00"]),
    ] {
        let l = conta(p, valor).await;
        let marca = codigo(p, &l).await["marca"].clone();
        for v in pagos {
            b.cai(&novo_id().simple().to_string(), &marca, v);
        }
        contas.push(l["id"].as_str().unwrap().parse().unwrap());
    }
    contas
}
/// O que `caem` trouxe, tantas vezes, entrou uma vez cada.
async fn confere(p: &Palco, vezes: i64) {
    let r: (i64, i64, i64, i64, i64) = sqlx::query_as(
        "select (select count(*) from pix_entrou), (select count(*) from pix_entrou where situacao = 'baixou'), \
           (select count(*) from lancamentos where resto_de is not null), (select count(*) from lancamentos where credito_de is not null), \
           (select count(*) from auditoria where acao = 'confirmou' and detalhe ->> 'por' = 'banco')",
    )
    .fetch_one(&p.b.dono)
    .await
    .unwrap();
    assert_eq!(
        r,
        (5 * vezes, 5 * vezes, 2 * vezes, 2 * vezes, 5 * vezes),
        "Pix, baixas, restos, créditos e histórico"
    );
    assert_eq!(do_caixa(p).await, (120_100 * vezes, 25_000 * vezes));
}

/// O número que vai no código desta conta.
fn marca(id: Uuid) -> String {
    let (mut n, mut v) = (id.as_u128(), String::new());
    while n > 0 {
        v.insert(0, char::from_digit(u32::try_from(n % 36).unwrap(), 36).unwrap());
        n /= 36;
    }
    v
}

/// Mais clínicas, cada uma com o seu banco, uma conta de 400 reais e o Pix dela já caído. As `lentas` primeiras não
/// respondem, e estão na frente da fila.
async fn clinicas(p: &Palco, quantas: usize, lentas: usize) -> Vec<(Uuid, BancoFalso)> {
    let casa = p.b.casas[0].id;
    let cofre = p.b.app.cofre().unwrap();
    let fechado: Vec<u8> = sqlx::query_scalar("select segredos from pix_banco where clinica_id = $1")
        .bind(casa)
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    let aberto = cofre.abre(&format!("pix_banco/{casa}"), &fechado).unwrap();
    let mut s: serde_json::Value = serde_json::from_slice(&aberto).unwrap();
    let mut todas = vec![];
    for n in 0..quantas {
        let (b, id, quem, l) = (sobe().await, novo_id(), novo_id(), novo_id());
        s["endereco"] = json!(format!("{}/v2/", b.base));
        s["entrada"] = json!(format!("{}/entra", b.base));
        let fechado = cofre.fecha(&format!("pix_banco/{id}"), s.to_string().as_bytes()).unwrap();
        sqlx::query(
            "with c as (insert into clinicas (id, slug, nome) values ($1, $4, 'Casa')), \
               u as (insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash) \
                 values ($1, $2, 'Sofia Lins', 'g@casa.exemplo', 'Gerencia', 'x')), \
               l as (insert into lancamentos (clinica_id, id, tipo, descricao, valor, vence_em, dia, criado_por) \
                 values ($1, $3, 'entrada', 'Consulta', 40000, current_date, current_date, $2)) \
             insert into pix_banco (clinica_id, ligada, segredos, ligada_por, lido_ate, proxima_em) \
               values ($1, true, $5, $2, now(), now() - make_interval(mins => $6))",
        )
        .bind(id)
        .bind(quem)
        .bind(l)
        .bind(format!("casa{n}"))
        .bind(&fechado)
        .bind(if n < lentas { 2 } else { 1 })
        .execute(&p.b.dono)
        .await
        .unwrap();
        b.cai("E1", &json!(marca(l)), "400.00");
        b.d.lock().unwrap().preso = n < lentas;
        todas.push((id, b));
    }
    todas
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn banco_lento_de_uma_clinica_nao_segura_a_baixa_da_outra(dono: PgPool) {
    let (p, lento) = ligada(dono).await;
    let l = conta(&p, 40_000).await;
    lento.cai("E1", &codigo(&p, &l).await["marca"], "400.00");

    let ligeiro = sobe().await;
    let la = async |metodo: &str, rota: &str, corpo: Option<serde_json::Value>| {
        let (st, v) = p.b.pede(1, Gerencia, metodo, rota, corpo).await;
        assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
        v
    };
    let chave = json!({ "versao": 0, "tipo": "email", "chave": "caixa@outra.exemplo", "nome": "Outra", "cidade": "Sao Paulo", "pin": apoio::PIN });
    la("PUT", "/pix", Some(chave)).await;
    la("PUT", "/pix/banco", Some(ligeiro.liga(0))).await;
    p.sql("update pix_banco set proxima_em = now() + interval '1 hour'").await;
    let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 30_000, "vence_em": p.hoje.to_string(), "paciente_id": p.b.casas[1].paciente });
    let m = la("POST", "/caixa", Some(c)).await["itens"][0].clone();
    ligeiro.cai("E1", &la("GET", &rota("/caixa/{}/pix", &m), None).await["marca"], "300.00");

    p.sql("update pix_banco set proxima_em = now() + interval '1 hour'").await;
    prende(&lento);
    vez(&p, 0).await;
    let laco = laco(&p.b.app);
    ate("a primeira conversa", async || perguntas(&lento) == 1).await;

    // Uma conversa aberta, sem resposta. A vez dela vence no meio, e chega a hora da outra clínica.
    vez(&p, 0).await;
    vez(&p, 1).await;
    laco.avisa.send(false).unwrap();
    ate("a baixa da outra clínica", async || baixas(&p, 1).await == 1).await;
    assert_eq!((perguntas(&lento), baixas(&p, 0).await), (1, 0), "a mesma clínica não abre outra conversa");

    // Mandou parar no meio: a conversa aberta termina, e o Pix dela entra. A volta seguinte relê a mesma hora e nada muda.
    laco.avisa.send(true).unwrap();
    solta(&lento);
    laco.roda.await.unwrap();
    assert_eq!((baixas(&p, 0).await, baixas(&p, 1).await), (1, 1));
    pergunta_de_novo(&p).await;
    assert_eq!(p.conta("select count(*) from pix_entrou").await, 2);
}

/// Todas de novo: o banco conta os mesmos Pix.
async fn pergunta_de_novo(p: &Palco) {
    p.sql("update pix_banco set proxima_em = now()").await;
    assert!(financeiro::pergunta_uma_vez(&p.b.app).await.unwrap() > 0);
}

/// Sete das oito vagas presas em banco que não responde: as outras treze clínicas passam pela que sobrou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sete_bancos_lentos_e_as_outras_clinicas_seguem(dono: PgPool) {
    let (p, _b) = ligada(dono).await;
    p.sql("update pix_banco set proxima_em = now() + interval '1 hour'").await;
    let todas = clinicas(&p, 20, 7).await;
    let laco = laco(&p.b.app);
    ate("as treze baixas", async || {
        p.conta("select count(*) from pix_entrou where situacao = 'baixou'").await == 13
    })
    .await;
    assert!(todas[..7].iter().all(|(_, b)| perguntas(b) == 1), "cada banco lento ocupa uma vaga só");
    todas.iter().for_each(|(_, b)| solta(b));
    laco.avisa.send(true).unwrap();
    laco.roda.await.unwrap();
    assert_eq!(p.conta("select count(*) from pix_entrou where situacao = 'baixou'").await, 20);
    assert_eq!(p.conta("select count(*) from pix_entrou").await, 20);
}

/// A conversa passou da vez, e o outro servidor pegou a mesma clínica. Os dois recebem a mesma lista e disputam a mesma
/// conta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_servidores_na_mesma_clinica_dao_uma_baixa_so(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    let outro = outro_servidor(&p).await;
    let contas = caem(&p, &b).await;
    prende(&b);
    vez(&p, 0).await;
    let um = laco(&p.b.app);
    ate("a conversa do primeiro", async || perguntas(&b) == 1).await;
    vez(&p, 0).await;
    let dois = laco(&outro);
    ate("a conversa do segundo", async || perguntas(&b) == 2).await;

    let mut segura = p.b.dono.begin().await.unwrap();
    sqlx::query("select 1 from lancamentos where id = $1 for update")
        .bind(contas[0])
        .execute(&mut *segura)
        .await
        .unwrap();
    solta(&b);
    ate("os dois na mesma conta", async || no_meio(&p).await == 2).await;
    segura.commit().await.unwrap();
    for l in [um, dois] {
        l.avisa.send(true).unwrap();
        l.roda.await.unwrap();
    }
    confere(&p, 1).await;
}

/// O programa sai sem esperar o laço. Corta com o banco calado e depois no meio da baixa de cada conta, sempre com um laço
/// novo em seguida.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn servidor_cortado_no_meio_nao_perde_nem_repete_baixa(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    let contas = caem(&p, &b).await;
    prende(&b);
    vez(&p, 0).await;
    let l = laco(&p.b.app);
    ate("a conversa", async || perguntas(&b) == 1).await;
    l.roda.abort();
    assert!(l.roda.await.unwrap_err().is_cancelled());
    solta(&b);
    assert_eq!(baixas(&p, 0).await, 0);

    for (n, c) in contas.iter().enumerate() {
        let app = outro_servidor(&p).await;
        let mut segura = p.b.dono.begin().await.unwrap();
        sqlx::query("select 1 from lancamentos where id = $1 for update")
            .bind(c)
            .execute(&mut *segura)
            .await
            .unwrap();
        vez(&p, 0).await;
        let l = laco(&app);
        ate("a baixa parada no meio", async || no_meio(&p).await == 1).await;
        l.roda.abort();
        assert!(l.roda.await.unwrap_err().is_cancelled());
        // Programa que morre larga a conexão: o banco de dados desfaz o que ficou no meio.
        p.sql("select pg_terminate_backend(pid) from pg_stat_activity where datname = current_database() and wait_event_type = 'Lock'")
            .await;
        ate("a conexão cair", async || no_meio(&p).await == 0).await;
        segura.commit().await.unwrap();
        assert_eq!(baixas(&p, 0).await, i64::try_from(n).unwrap(), "o que já tinha entrado fica");
    }
    vez(&p, 0).await;
    let l = laco(&outro_servidor(&p).await);
    ate("o resto entrar", async || baixas(&p, 0).await == 5).await;
    l.avisa.send(true).unwrap();
    l.roda.await.unwrap();
    confere(&p, 1).await;
}

/// O banco entrega três páginas de cinco e falha. Nada entra pela metade, a tela sabe, e a hora lida não anda: quando ele
/// volta, tudo entra.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lista_pela_metade_nao_perde_nem_repete_baixa(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    caem(&p, &b).await;
    let lido = "select (extract(epoch from lido_ate) * 1000000)::bigint from pix_banco";
    let antes = p.conta(lido).await;
    for (n, quebra) in
        [(3, 503, "{}"), (3, 429, "{}"), (3, 200, r#"{"parametros":{"paginacao":{"quantidadeDePagi"#)]
            .into_iter()
            .enumerate()
    {
        b.d.lock().unwrap().quebra = Some(quebra);
        pergunta(&p).await;
        assert_eq!(p.conta("select count(*) from pix_entrou").await, 0);
        assert_eq!(
            p.conta("select falhas::bigint from pix_banco where erro is not null").await,
            i64::try_from(n).unwrap() + 1
        );
        assert_eq!(p.conta(lido).await, antes);
    }
    b.d.lock().unwrap().quebra = None;
    pergunta(&p).await;
    confere(&p, 1).await;
    pergunta(&p).await;
    confere(&p, 1).await;
}
