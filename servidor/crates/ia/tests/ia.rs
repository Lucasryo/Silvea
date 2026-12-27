//! A IA pelo caminho de verdade, com um fornecedor de mentira. Nenhum teste fala com a internet.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use apoio::{Banca, PIN};
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use futures_util::future::{BoxFuture, FutureExt};
use ia::{
    Ia,
    porta::{Cabeca, Fala, Falha, Ouvido, Pergunta, Respondeu},
};
use nucleo::{Cargo, novo_id, sessao::COOKIE};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

/// Guarda o que recebeu e devolve o que o teste mandar.
struct Boneco {
    ouviu: Mutex<Vec<String>>,
    diz: Mutex<Result<Value, Falha>>,
}
impl Cabeca for Boneco {
    fn responde(&self, p: Pergunta) -> BoxFuture<'_, Result<Respondeu, Falha>> {
        self.ouviu.lock().unwrap().push(p.material);
        let r = self.diz.lock().unwrap().clone().map(|valor| Respondeu { valor, entrada: 1000, saida: 200 });
        async move { r }.boxed()
    }
}
impl Ouvido for Boneco {
    fn ouve(&self, _: Vec<u8>) -> BoxFuture<'_, Result<Vec<Fala>, Falha>> {
        async { Ok(vec![Fala { de: 0, ate: 1500, texto: "Dói o joelho da Paciente.".into() }]) }.boxed()
    }
}

struct Cena {
    b: Banca,
    boneco: Arc<Boneco>,
    atendimento: Uuid,
    /// As mesmas rotas, para mandar som: a `Banca` só manda JSON.
    rotas: Router,
}

async fn cena(dono: PgPool) -> Cena {
    let boneco = Arc::new(Boneco { ouviu: Mutex::default(), diz: Mutex::new(Err(Falha::Fora)) });
    let mut ia = Ia::nova(Some(boneco.clone()), Some(boneco.clone()));
    ia.precos = (3000, 15000);
    let b = Banca::nova(dono, ia::rotas(ia.clone())).await;
    let rotas = ia::rotas(ia).with_state(b.app.clone());
    let atendimento = novo_id();
    for (i, id) in [(0, atendimento), (1, novo_id())] {
        let c = &b.casas[i];
        for m in ["ia_escrita", "consulta_falada", "ia_numeros"] {
            sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) values ($1, $2, 'ligado')")
                .bind(c.id)
                .bind(m)
                .execute(&b.dono)
                .await
                .unwrap();
        }
        sqlx::query(
            "insert into atendimentos (clinica_id, id, paciente_id, profissional_id) values ($1, $2, $3, $4)",
        )
        .bind(c.id)
        .bind(id)
        .bind(c.paciente)
        .bind(c.profissional)
        .execute(&b.dono)
        .await
        .unwrap();
    }
    Cena { b, boneco, atendimento, rotas }
}

impl Cena {
    async fn p(&self, metodo: &str, rota: &str, corpo: Option<Value>) -> (StatusCode, Value) {
        self.b.pede(0, Cargo::Profissional, metodo, rota, corpo).await
    }
    async fn liga(&self, teto: i32) {
        let corpo = json!({ "aceita": true, "teto": teto, "pin": PIN });
        assert_eq!(self.b.pede(0, Cargo::Gerencia, "PUT", "/ia/acordo", Some(corpo)).await.0, StatusCode::OK);
    }
    fn diz(&self, r: Result<Value, Falha>) {
        *self.boneco.diz.lock().unwrap() = r;
    }
    /// Espera o trabalho que corre fora do pedido.
    async fn pronto(&self, id: &Value) -> Value {
        for _ in 0..100 {
            let v = self.p("GET", &format!("/ia/pedidos/{}", id.as_str().unwrap()), None).await.1;
            if v["situacao"] != "indo" {
                return v;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        panic!("não terminou")
    }
    fn organizar(&self) -> String {
        format!("/atendimentos/{}/organizar", self.atendimento)
    }
}

fn sugestao() -> Value {
    json!({ "itens": [
        { "parte": "queixa", "texto": "Dor no joelho há 3 dias.", "fontes": [1] },
        { "parte": "conduta", "texto": "Dipirona 1000 mg.", "fontes": [2] } ],
      "sem_resposta": [], "lembretes": [], "do_profissional": [2] })
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn organiza_sem_mandar_nome_e_marca_o_que_ninguem_disse(dono: PgPool) {
    let c = cena(dono).await;
    let texto = json!({ "texto": "Paciente com dor no joelho há três dias, CPF 123.456.789-09.\nDipirona de quinhentos." });
    let r = c.p("POST", &c.organizar(), Some(texto.clone())).await;
    assert_eq!((r.0, r.1["erro"]["codigo"].as_str()), (StatusCode::CONFLICT, Some("sem_acordo")));
    c.liga(100).await;

    c.diz(Ok(sugestao()));
    let (st, p) = c.p("POST", &c.organizar(), Some(texto)).await;
    assert_eq!((st, p["situacao"].as_str()), (StatusCode::ACCEPTED, Some("indo")), "{p}");
    let p = c.pronto(&p["id"]).await;
    let itens = &p["resultado"]["itens"];
    assert_eq!(itens[0]["alertas"], json!([]), "{p}");
    assert_eq!(itens[1]["alertas"][0], json!({ "tipo": "numero", "o_que": "1000" }));
    let saiu = c.boneco.ouviu.lock().unwrap()[0].clone();
    assert!(!saiu.contains("123.456") && saiu.contains("[número]"), "{saiu}");

    // Quantas entraram fica anotado, e desfazer volta a zero.
    let rota = format!("/ia/pedidos/{}/decidir", p["id"].as_str().unwrap());
    for n in [1, 0] {
        assert_eq!(c.p("POST", &rota, Some(json!({ "aceitos": n }))).await.1["aceitos"], n);
    }
    assert_eq!(c.p("POST", &rota, Some(json!({ "aceitos": 3 }))).await.0, StatusCode::UNPROCESSABLE_ENTITY);

    // Tempo e custo entram na lista, e o texto da consulta não.
    let l = c.b.pede(0, Cargo::Gerencia, "GET", "/ia/pedidos", None).await.1;
    assert_eq!((l["itens"][0]["custo"].as_i64(), l["itens"][0]["total"].as_i64()), (Some(6000), Some(2)));
    assert!(!l.to_string().contains("joelho"), "{l}");
}

/// Aceitou, o prontuário diz. Desfez, não diz mais. Encerrou, fica como está.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_entra_no_texto_fica_escrito_no_prontuario(dono: PgPool) {
    let c = cena(dono).await;
    c.liga(100).await;
    c.diz(Ok(sugestao()));
    let conta = format!("/atendimentos/{}/ajuda-ia", c.atendimento);
    let contei = async |sim: bool| c.p("PUT", &conta, Some(json!({ "contada": sim }))).await;
    let r = contei(true).await;
    assert_eq!(r.1["erro"]["codigo"], "sem_ajuda", "{}", r.1);

    let p = c.p("POST", &c.organizar(), Some(json!({ "texto": "Dor no joelho." }))).await.1;
    let p = c.pronto(&p["id"]).await;
    let decidir = format!("/ia/pedidos/{}/decidir", p["id"].as_str().unwrap());
    let aceita = async |n: i32| c.p("POST", &decidir, Some(json!({ "aceitos": n }))).await;
    let guardado = async || {
        sqlx::query_as::<_, (Value, bool, i32)>(
            "select ajuda_ia, ajuda_ia_contada_em is not null, versao from atendimentos where id = $1",
        )
        .bind(c.atendimento)
        .fetch_one(&c.b.dono)
        .await
        .unwrap()
    };
    // Só pedir não marca nada: o que a pessoa recusou nunca esteve no prontuário.
    assert_eq!(guardado().await, (json!([]), false, 1));
    for n in [1, 2, 2] {
        let r = aceita(n).await.1;
        assert_eq!(
            (r["ajuda_ia"].as_array().unwrap().len(), r["ajuda_ia"][0]["linhas"].as_i64()),
            (1, Some(n.into()))
        );
    }
    let (ajuda, contada, versao) = guardado().await;
    assert_eq!((&ajuda[0]["pedido_id"], &ajuda[0]["de"]), (&p["id"], &json!("notas")));
    assert_eq!((contada, versao), (false, 1), "quem está escrevendo continua salvando sem choque");

    assert!(contei(true).await.1["ajuda_ia_contada_em"].is_string());
    assert!(contei(false).await.1["ajuda_ia_contada_em"].is_null());
    contei(true).await;
    // Tirou o texto: some a marca, e não fica dito que se contou o que não houve.
    assert_eq!(aceita(0).await.1["ajuda_ia"], json!([]));
    assert_eq!(guardado().await, (json!([]), false, 1));
    aceita(1).await;

    // Vizinho, colega sem ser quem atende e quem não escreve prontuário não mexem.
    let corpo = || Some(json!({ "contada": true }));
    assert_eq!(c.b.pede(1, Cargo::Profissional, "PUT", &conta, corpo()).await.0, StatusCode::NOT_FOUND);
    for cargo in [Cargo::Recepcao, Cargo::Gerencia] {
        assert_eq!(c.b.pede(0, cargo, "PUT", &conta, corpo()).await.0, StatusCode::FORBIDDEN);
    }
    assert!(!guardado().await.1);

    sqlx::query(
        "update atendimentos set situacao = 'encerrado', encerrado_em = now(), encerrado_por = $2, \
             resumo_hash = sha256('x') where id = $1",
    )
    .bind(c.atendimento)
    .bind(c.b.casas[0].pessoas[&Cargo::Profissional].id)
    .execute(&c.b.dono)
    .await
    .unwrap();
    for r in [aceita(0).await, contei(true).await] {
        assert_eq!((r.0, r.1["erro"]["codigo"].as_str()), (StatusCode::CONFLICT, Some("encerrado")));
    }
    // A mesma resposta de novo, depois de uma queda de rede, não é erro.
    assert_eq!(aceita(1).await.0, StatusCode::OK);
    let (ajuda, contada, _) = guardado().await;
    assert_eq!((ajuda[0]["linhas"].as_i64(), contada), (Some(1), false));
    let aceitos: i32 =
        sqlx::query_scalar("select aceitos from ia_pedidos").fetch_one(&c.b.dono).await.unwrap();
    assert_eq!(aceitos, 1, "o pedido e o prontuário contam a mesma coisa");
    let ditos: Vec<String> = sqlx::query_scalar(
        "select distinct acao from auditoria where alvo = 'atendimento' and acao like '%ia' order by 1",
    )
    .fetch_all(&c.b.dono)
    .await
    .unwrap();
    assert_eq!(ditos, ["contou_da_ia", "tirou_ia", "usou_ia"]);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn falha_teto_e_repeticao(dono: PgPool) {
    let c = cena(dono).await;
    c.liga(2).await;
    let id = novo_id();
    let corpo = json!({ "id": id, "texto": "Dor no joelho." });
    let p = c.p("POST", &c.organizar(), Some(corpo.clone())).await.1;
    let p = c.pronto(&p["id"]).await;
    assert_eq!(p["situacao"], "falhou");
    assert!(p["resultado"].is_null() && p["erro"].as_str().unwrap().len() > 10);
    // O mesmo número não vira outro pedido, nem outra conta.
    assert_eq!(c.p("POST", &c.organizar(), Some(corpo)).await.1["situacao"], "falhou");
    assert_eq!(c.boneco.ouviu.lock().unwrap().len(), 1);
    c.diz(Ok(json!({ "nada": "a ver" })));
    let p = c.p("POST", &c.organizar(), Some(json!({ "texto": "Dor." }))).await.1;
    assert_eq!(c.pronto(&p["id"]).await["situacao"], "falhou", "fora do formato não aparece como pronto");
    let r = c.p("POST", &c.organizar(), Some(json!({ "texto": "Dor." }))).await;
    assert_eq!(r.1["erro"]["codigo"], "teto_da_ia");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pergunta_so_escolhe_entre_o_que_a_tela_mandou(dono: PgPool) {
    let c = cena(dono).await;
    c.liga(100).await;
    let corpo = json!({ "texto": "quanto a Marina atendeu em novembro?", "hoje": "2026-12-21",
        "relatorios": [{ "id": "producao", "nome": "Produção" }], "pessoas": [{ "id": "p1", "nome": "Marina" }] });
    let escolha = |r: &str| json!({ "relatorio": r, "de": "2026-11-01", "ate": "2026-11-30", "quem": "p9", "porque": "Produção de novembro." });
    c.diz(Ok(escolha("producao")));
    let p = c.p("POST", "/ia/perguntas", Some(corpo.clone())).await.1;
    let r = c.pronto(&p["id"]).await["resultado"].clone();
    assert_eq!(
        (r["relatorio"].as_str(), r["de"].as_str(), r["quem"].is_null()),
        (Some("producao"), Some("2026-11-01"), true)
    );
    c.diz(Ok(escolha("segredos")));
    let p = c.p("POST", "/ia/perguntas", Some(corpo)).await.1;
    assert_eq!(c.pronto(&p["id"]).await["situacao"], "falhou");
}

fn wav() -> Vec<u8> {
    let mut w = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
    w.extend(16_000u32.to_le_bytes());
    w.extend(32_000u32.to_le_bytes());
    w.extend([2, 0, 16, 0]);
    w.extend(b"data\0\0\0\0\0\0");
    w
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ouve_com_consentimento_e_apaga(dono: PgPool) {
    let c = cena(dono).await;
    c.liga(100).await;
    let rota = format!("/atendimentos/{}/gravacoes", c.atendimento);
    let r = c.p("POST", &rota, Some(json!({ "concordou": false }))).await;
    assert_eq!(r.1["erro"]["codigo"], "sem_consentimento");
    let (st, g) = c.p("POST", &rota, Some(json!({ "concordou": true }))).await;
    assert_eq!(st, StatusCode::CREATED, "{g}");
    let sim: i64 =
        sqlx::query_scalar("select count(*) from consentimentos where finalidade = 'gravacao' and aceita")
            .fetch_one(&c.b.dono)
            .await
            .unwrap();
    assert_eq!(sim, 1);

    let g = format!("/gravacoes/{}", g["id"].as_str().unwrap());
    let token = &c.b.casas[0].pessoas[&Cargo::Profissional].token;
    let manda = async |som: Vec<u8>| {
        let p = Request::put(format!("{g}/pedacos/0?de_ms=15000"))
            .header("host", "lumiar.localhost:8081")
            .header("x-silvea", "1")
            .header("cookie", format!("{COOKIE}={token}"))
            .body(Body::from(som))
            .unwrap();
        c.rotas.clone().oneshot(p).await.unwrap().status()
    };
    assert_eq!(manda(b"mp3".to_vec()).await, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(manda(wav()).await, StatusCode::ACCEPTED);
    let mut v = Value::Null;
    for _ in 0..100 {
        v = c.p("GET", &g, None).await.1;
        if v["pedacos"][0]["situacao"] == "pronto" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    assert_eq!(v["pedacos"][0]["falas"][0]["de"], 15000, "{v}");

    // A conversa ouvida vira frases com o momento.
    c.diz(Ok(json!({ "itens": [{ "parte": "queixa", "texto": "Dor no joelho.", "fontes": [1] }],
        "sem_resposta": [], "lembretes": [], "do_profissional": [] })));
    let id = v["id"].clone();
    let p = c.p("POST", &c.organizar(), Some(json!({ "gravacao_id": id }))).await.1;
    let p = c.pronto(&p["id"]).await;
    assert_eq!(p["resultado"]["frases"][0]["de"], 15000, "{p}");
    // Quem deixou ouvir já sabe que é uma IA: a pergunta diz.
    let rota = format!("/ia/pedidos/{}/decidir", p["id"].as_str().unwrap());
    let r = c.p("POST", &rota, Some(json!({ "aceitos": 1 }))).await.1;
    assert_eq!(
        (&r["ajuda_ia"][0]["de"], r["ajuda_ia_contada_em"].is_string()),
        (&json!("conversa"), true),
        "{r}"
    );

    assert!(!c.p("POST", &format!("{g}/parar"), None).await.1["parou_em"].is_null());
    assert_eq!(c.p("DELETE", &g, None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(c.p("GET", &g, None).await.0, StatusCode::NOT_FOUND);
    let resta: i64 =
        sqlx::query_scalar("select count(*) from gravacao_pedacos").fetch_one(&c.b.dono).await.unwrap();
    assert_eq!(resta, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn conversa_velha_some_sozinha(dono: PgPool) {
    let c = cena(dono).await;
    c.liga(100).await;
    let rota = format!("/atendimentos/{}/gravacoes", c.atendimento);
    c.p("POST", &rota, Some(json!({ "concordou": true }))).await;
    let conta = async || {
        sqlx::query_scalar::<_, i64>("select apaga_conversas_velhas()")
            .fetch_one(&c.b.app.banco)
            .await
            .unwrap()
    };
    assert_eq!(conta().await, 0);
    sqlx::query("update gravacoes set comecou_em = now() - interval '31 days'")
        .execute(&c.b.dono)
        .await
        .unwrap();
    assert_eq!(conta().await, 1);
    assert!(c.p("GET", &rota, None).await.1.is_null());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vizinho_e_colega_nao_entram(dono: PgPool) {
    let c = cena(dono).await;
    c.liga(100).await;
    c.diz(Ok(sugestao()));
    let p = c.p("POST", &c.organizar(), Some(json!({ "texto": "Dor." }))).await.1;
    c.pronto(&p["id"]).await;
    let g = c
        .p("POST", &format!("/atendimentos/{}/gravacoes", c.atendimento), Some(json!({ "concordou": true })))
        .await
        .1;
    let (p, g) = (p["id"].as_str().unwrap(), g["id"].as_str().unwrap());
    // Na outra clínica nada disto existe, e o acordo de uma não vale para a outra.
    for (n, cargo) in [(1, Cargo::Profissional), (0, Cargo::Gerencia)] {
        for (m, rota, corpo) in [
            ("GET", format!("/ia/pedidos/{p}"), None),
            ("POST", format!("/ia/pedidos/{p}/decidir"), Some(json!({ "aceitos": 0 }))),
            ("GET", format!("/gravacoes/{g}"), None),
            ("POST", format!("/gravacoes/{g}/parar"), None),
            ("DELETE", format!("/gravacoes/{g}"), None),
        ] {
            assert_eq!(c.b.pede(n, cargo, m, &rota, corpo).await.0, StatusCode::NOT_FOUND, "{n} {m} {rota}");
        }
    }
    let r = c.b.pede(1, Cargo::Profissional, "POST", &c.organizar(), Some(json!({ "texto": "Dor." }))).await;
    assert_eq!(r.0, StatusCode::NOT_FOUND);
    let v = c.b.pede(1, Cargo::Gerencia, "GET", "/ia", None).await.1;
    assert!(v["acordo"].is_null() && v["usados"] == 0, "{v}");
    assert_eq!(c.b.pede(1, Cargo::Gerencia, "GET", "/ia/pedidos", None).await.1["itens"], json!([]));

    let corpo = json!({ "aceita": true, "pin": PIN });
    assert_eq!(c.p("PUT", "/ia/acordo", Some(corpo)).await.0, StatusCode::FORBIDDEN);
    let errado = json!({ "aceita": false, "pin": "0000" });
    assert_ne!(c.b.pede(0, Cargo::Gerencia, "PUT", "/ia/acordo", Some(errado)).await.0, StatusCode::OK);
}

/// Mandar um pedaço e apagar a conversa ao mesmo tempo, nas duas ordens: o texto não pode ficar para trás.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pedaco_que_chega_junto_do_apagar_nao_fica(dono: PgPool) {
    let c = cena(dono).await;
    c.liga(100).await;
    let rota = format!("/atendimentos/{}/gravacoes", c.atendimento);
    let token = &c.b.casas[0].pessoas[&Cargo::Profissional].token;
    let resta = async || {
        sqlx::query_scalar::<_, i64>("select count(*) from gravacao_pedacos")
            .fetch_one(&c.b.dono)
            .await
            .unwrap()
    };
    let nova = async || {
        let g = c.p("POST", &rota, Some(json!({ "concordou": true }))).await.1;
        g["id"].as_str().unwrap().parse::<Uuid>().unwrap()
    };

    // O apagar está no meio, e o pedaço chega.
    let id = nova().await;
    let mut tx = c.b.dono.begin().await.unwrap();
    sqlx::query("update gravacoes set apagada_em = now(), parou_em = now() where id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    let p = Request::put(format!("/gravacoes/{id}/pedacos/0?de_ms=0"))
        .header("host", "lumiar.localhost:8081")
        .header("x-silvea", "1")
        .header("cookie", format!("{COOKIE}={token}"))
        .body(Body::from(wav()))
        .unwrap();
    let (r, ()) = tokio::join!(c.rotas.clone().oneshot(p), async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        tx.commit().await.unwrap();
    });
    assert_eq!(r.unwrap().status(), StatusCode::NOT_FOUND);
    assert_eq!(resta().await, 0);

    // O pedaço está no meio, e o apagar chega.
    let id = nova().await;
    let mut tx = c.b.dono.begin().await.unwrap();
    sqlx::query("select from gravacoes where id = $1 for share").bind(id).execute(&mut *tx).await.unwrap();
    sqlx::query("insert into gravacao_pedacos (clinica_id, gravacao_id, n, de_ms) values ($1, $2, 0, 0)")
        .bind(c.b.casas[0].id)
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    let rota = format!("/gravacoes/{id}");
    let (r, ()) = tokio::join!(c.p("DELETE", &rota, None), async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        tx.commit().await.unwrap();
    });
    assert_eq!(r.0, StatusCode::NO_CONTENT);
    assert_eq!(resta().await, 0);
}
