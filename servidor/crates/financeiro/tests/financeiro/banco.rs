//! O banco daqui é de mentira: fala o padrão do Banco Central e mora neste computador.
use std::sync::{Arc, Mutex};

use axum::{Router, body::Bytes, extract::Request, http::StatusCode, response::IntoResponse};
use nucleo::Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::comum::{Palco, e, palco, rota};

#[derive(Default)]
struct Dentro {
    pix: Vec<Value>,
    /// O que o banco responde quando não quer conversa.
    recusa: Option<(u16, &'static str)>,
    so_no_corpo: bool,
    pedidos: Vec<String>,
}
#[derive(Clone)]
struct BancoFalso {
    base: String,
    d: Arc<Mutex<Dentro>>,
}

async fn responde(d: Arc<Mutex<Dentro>>, r: Request) -> axum::response::Response {
    let (p, corpo) = r.into_parts();
    let corpo: Bytes = axum::body::to_bytes(corpo, 1 << 20).await.unwrap();
    let corpo = String::from_utf8(corpo.to_vec()).unwrap();
    let quem = p.headers.get("authorization").map(|v| v.to_str().unwrap().to_owned()).unwrap_or_default();
    let mut d = d.lock().unwrap();
    d.pedidos.push(format!("{} {} {corpo}", p.method, p.uri));
    if p.uri.path() == "/entra" {
        assert!(corpo.contains("scope=pix.read") && !corpo.contains("write"), "só de ler: {corpo}");
        // `casa:segredo-do-banco`
        let certo = if d.so_no_corpo {
            quem.is_empty()
                && corpo.contains("client_id=casa")
                && corpo.contains("client_secret=segredo-do-banco")
        } else {
            quem == "Basic Y2FzYTpzZWdyZWRvLWRvLWJhbmNv"
        };
        return if certo {
            axum::Json(json!({ "access_token": "passe", "token_type": "Bearer", "expires_in": 3600 }))
                .into_response()
        } else {
            (StatusCode::UNAUTHORIZED, "{}").into_response()
        };
    }
    if let Some((s, t)) = d.recusa {
        return (StatusCode::from_u16(s).unwrap(), t).into_response();
    }
    assert_eq!((p.method.as_str(), p.uri.path(), quem.as_str()), ("GET", "/v2/pix", "Bearer passe"));
    let q = p.uri.query().unwrap();
    let pagina: usize =
        q.split("paginacao.paginaAtual=").nth(1).unwrap().split('&').next().unwrap().parse().unwrap();
    // Uma por página, para provar que lê todas.
    axum::Json(json!({
        "parametros": { "inicio": "x", "fim": "x", "paginacao": { "paginaAtual": pagina, "itensPorPagina": 1,
            "quantidadeDePaginas": d.pix.len().max(1), "quantidadeTotalDeItens": d.pix.len() } },
        "pix": d.pix.get(pagina).into_iter().collect::<Vec<_>>(),
    }))
    .into_response()
}

async fn sobe() -> BancoFalso {
    let d = Arc::new(Mutex::new(Dentro::default()));
    let porta = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", porta.local_addr().unwrap());
    let la = d.clone();
    let rotas = Router::new().fallback(move |r: Request| responde(la.clone(), r));
    tokio::spawn(async move { axum::serve(porta, rotas).await.unwrap() });
    BancoFalso { base, d }
}

impl BancoFalso {
    fn cai(&self, numero: &str, marca: &Value, valor: &str) {
        let agora =
            time::OffsetDateTime::now_utc().format(&time::format_description::well_known::Rfc3339).unwrap();
        self.d.lock().unwrap().pix.push(
            json!({ "endToEndId": numero, "txid": marca, "valor": valor, "horario": agora, "chave": "x" }),
        );
    }
    fn liga(&self, versao: i32) -> Value {
        json!({ "versao": versao, "endereco": format!("{}/v2/", self.base), "entrada": format!("{}/entra", self.base),
            "identificacao": "casa", "segredo": "segredo-do-banco", "pin": apoio::PIN })
    }
}

/// A clínica com chave e com o banco ligado.
async fn ligada(dono: PgPool) -> (Palco, BancoFalso) {
    let (p, b) = (palco(dono).await, sobe().await);
    let chave = json!({ "versao": 0, "tipo": "email", "chave": "caixa@lumiar.exemplo", "nome": "Lumiar", "cidade": "Sao Paulo", "pin": apoio::PIN });
    p.certo(Gerencia, "PUT", "/pix", chave).await;
    let r = p.certo(Gerencia, "PUT", "/pix/banco", b.liga(0)).await;
    assert_eq!((&r["estado"], &r["versao"]), (&json!("certa"), &json!(1)));
    (p, b)
}
async fn conta(p: &Palco, valor: i64) -> Value {
    let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": valor, "vence_em": p.hoje.to_string(), "paciente_id": p.paciente() });
    p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone()
}
async fn codigo(p: &Palco, l: &Value) -> Value {
    p.certo(Recepcao, "GET", &rota("/caixa/{}/pix", l), Value::Null).await
}
/// O caixa do dia, na linha desta conta.
async fn como_esta(p: &Palco, l: &Value) -> Value {
    let r = p.certo(Financeiro, "GET", &format!("/caixa?de={0}&ate={0}", p.hoje), Value::Null).await;
    r["itens"].as_array().unwrap().iter().find(|x| x["id"] == l["id"]).unwrap().clone()
}
async fn pergunta(p: &Palco) {
    p.sql("update pix_banco set proxima_em = now()").await;
    assert_eq!(financeiro::pergunta_uma_vez(&p.b.app).await.unwrap(), 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_pix_que_bate_fecha_a_conta_sozinho_e_uma_vez_so(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    // A linha do profissional também passa a contar.
    let a = p.atende(json!({})).await;
    let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "vence_em": p.hoje.to_string(),
        "paciente_id": p.paciente(), "producao": [a["id"]] });
    let l = p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone();
    let outra = conta(&p, 40_000).await;
    let k = codigo(&p, &l).await;
    assert_eq!(k["sozinho"], true);
    // Ao abrir o código, a próxima pergunta vem logo.
    assert_eq!(p.conta("select count(*) from pix_banco where quente_ate > now() and proxima_em < now() + interval '9 seconds'").await, 1);

    b.cai("E1", &k["marca"], "400.00");
    // De outra loja, com marca que não é nossa: nem fica guardado.
    b.cai("E2", &json!("pedido123"), "400.00");
    pergunta(&p).await;
    let v = como_esta(&p, &l).await;
    assert_eq!(
        (&v["situacao"], &v["forma"], &v["pelo_banco"]),
        (&json!("confirmado"), &json!("pix"), &json!(true))
    );
    assert_eq!(como_esta(&p, &outra).await["situacao"], "previsto", "só a do número");
    assert_eq!(p.conta("select count(*) from producao where situacao = 'recebido'").await, 1);
    assert_eq!(p.conta("select count(*) from pix_entrou").await, 1);
    assert_eq!(p.conta("select count(*) from auditoria where acao = 'confirmou' and usuario_id is null and detalhe ->> 'por' = 'banco'").await, 1);

    assert_eq!(p.erro(Recepcao, "GET", &rota("/caixa/{}/pix", &l), Value::Null).await, e(409, "ja_entrou"));

    // O banco conta de novo o mesmo Pix, e nada muda.
    pergunta(&p).await;
    assert_eq!(como_esta(&p, &l).await["versao"], v["versao"]);
    // Quem estava com a janela aberta e toca em receber não toma erro: é o mesmo dinheiro.
    let r = p
        .certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &l), json!({ "versao": 1, "forma": "pix" }))
        .await;
    assert_eq!(r["versao"], v["versao"]);
    // Nada disto aparece no vizinho.
    assert_eq!(p.conta("select count(*) from pix_banco").await, 1);
    let v = p.b.pede(1, Gerencia, "GET", "/pix/banco", None).await.1;
    assert_eq!((&v["estado"], &v["mostra"]), (&json!("desligada"), &Value::Null));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_baixa_do_banco_volta_e_se_corrige_como_as_outras(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    let l = conta(&p, 40_000).await;
    b.cai("E1", &codigo(&p, &l).await["marca"], "400.00");
    pergunta(&p).await;
    let passo = p.b.passo(0).await;
    // Dividir leva junto quem confirmou.
    let d = json!({ "versao": 2, "pin": apoio::PIN, "motivo": "pagou em duas formas",
        "partes": [{ "forma": "pix", "valor": 30_000, "taxa": 0 }, { "forma": "dinheiro", "valor": 10_000, "taxa": 0 }] });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/dividir", &l), d).await;
    let dividiu = p.b.passo(0).await;
    assert!(p.b.volta(0, Financeiro, dividiu, "desfazer").await.0.is_success());
    let r = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(r.0.is_success(), "{r:?}");
    let v = como_esta(&p, &l).await;
    assert_eq!((&v["situacao"], &v["pelo_banco"]), (&json!("previsto"), &json!(false)));
    // O mesmo Pix não fecha de novo o que uma pessoa abriu.
    pergunta(&p).await;
    assert_eq!(como_esta(&p, &l).await["situacao"], "previsto");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_nao_bate_espera_uma_pessoa(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    let (menos, paga, vista) = (conta(&p, 40_000).await, conta(&p, 20_000).await, conta(&p, 10_000).await);
    b.cai("E1", &codigo(&p, &menos).await["marca"], "399.99");
    let (k, v) = (codigo(&p, &paga).await, codigo(&p, &vista).await);
    let recebe = |forma| json!({ "versao": 1, "forma": forma });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &paga), recebe("dinheiro")).await;
    b.cai("E2", &k["marca"], "200.00");
    // Esta a recepção viu cair no aplicativo antes: é o mesmo dinheiro.
    p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &vista), recebe("pix")).await;
    b.cai("E3", &v["marca"], "100.00");
    pergunta(&p).await;
    assert_eq!(como_esta(&p, &menos).await["situacao"], "previsto");
    assert_eq!(p.conta("select count(*) from pix_entrou where situacao = 'ja_estava'").await, 1);

    p.barrados(&[Recepcao, Enfermagem, Profissional], "GET", "/pix/conferir", Value::Null).await;
    let r = p.certo(Financeiro, "GET", "/pix/conferir", Value::Null).await;
    let itens = r["itens"].as_array().unwrap();
    let acha = |porque: &str| itens.iter().find(|i| i["porque"] == porque).unwrap();
    assert_eq!(
        (itens.len(), &acha("valor")["valor"], &acha("valor")["era"]),
        (2, &json!(39_999), &json!(40_000))
    );
    let um = rota("/pix/conferir/{}", acha("ja_paga"));
    p.barrados(&[Recepcao, Enfermagem, Profissional], "POST", &um, json!({ "versao": 1 })).await;
    p.vizinho("POST", &um, json!({ "versao": 1 })).await;
    assert_eq!(p.b.pede(1, Gerencia, "GET", "/pix/conferir", None).await.1["itens"], json!([]));
    p.certo(Financeiro, "POST", &um, json!({ "versao": 1 })).await;
    let passo = p.b.passo(0).await;
    assert_eq!(p.erro(Financeiro, "POST", &um, json!({ "versao": 1 })).await, e(409, "versao_antiga"));
    let quantos = || async {
        p.certo(Financeiro, "GET", "/pix/conferir", Value::Null).await["itens"].as_array().unwrap().len()
    };
    assert_eq!(quantos().await, 1);
    assert!(p.b.volta(0, Financeiro, passo, "desfazer").await.0.is_success());
    assert_eq!(quantos().await, 2);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_a_gerencia_liga_e_so_depois_de_provar(dono: PgPool) {
    let (p, b) = (palco(dono).await, sobe().await);
    assert_eq!(p.erro(Gerencia, "PUT", "/pix/banco", b.liga(0)).await, e(409, "sem_pix"));
    let chave = json!({ "versao": 0, "tipo": "email", "chave": "caixa@lumiar.exemplo", "nome": "Lumiar", "cidade": "Sao Paulo", "pin": apoio::PIN });
    p.certo(Gerencia, "PUT", "/pix", chave).await;
    p.barrados(&[Recepcao, Enfermagem, Profissional], "PUT", "/pix/banco", b.liga(0)).await;
    p.barrados(&[Recepcao, Enfermagem, Profissional], "GET", "/pix/banco", Value::Null).await;
    p.barrados(&[Recepcao, Enfermagem, Profissional], "POST", "/pix/banco/desligar", json!({ "versao": 1 }))
        .await;
    let com = |k: &str, v: Value| {
        let mut c = b.liga(0);
        c[k] = v;
        c
    };
    assert_eq!(p.erro(Gerencia, "PUT", "/pix/banco", com("pin", json!(""))).await, e(422, "falta_pin"));
    assert_eq!(p.erro(Gerencia, "PUT", "/pix/banco", com("segredo", json!(""))).await, e(422, "falta_banco"));
    assert_eq!(
        p.erro(Gerencia, "PUT", "/pix/banco", com("entrada", json!("banco"))).await,
        e(422, "endereco_invalido")
    );
    assert_eq!(
        p.erro(Gerencia, "PUT", "/pix/banco", com("segredo", json!("outro"))).await,
        e(409, "banco_recusou")
    );
    assert_eq!(
        p.erro(Gerencia, "PUT", "/pix/banco", com("arquivos", json!(["bmFkYQ=="]))).await,
        e(422, "certificado_invalido")
    );
    b.d.lock().unwrap().recusa = Some((403, "{}"));
    let r = p.pede(Gerencia, "PUT", "/pix/banco", b.liga(0)).await.1;
    assert!(r.to_string().contains("pix.read"), "diz o que pedir ao banco: {r}");
    assert_eq!(p.conta("select count(*) from pix_banco").await, 0, "sem prova nada se guarda");

    // Banco que só lê a identificação no corpo do pedido também serve.
    {
        let mut d = b.d.lock().unwrap();
        (d.recusa, d.so_no_corpo) = (None, true);
    }
    let r = p.certo(Gerencia, "PUT", "/pix/banco", b.liga(0)).await;
    assert!(!r.to_string().contains("segredo-do-banco"), "{r}");
    assert_eq!(
        p.conta("select count(*) from pix_banco where position('segredo-do-banco'::bytea in segredos) > 0")
            .await,
        0
    );
    assert_eq!(p.erro(Gerencia, "PUT", "/pix/banco", b.liga(0)).await, e(409, "versao_antiga"));
    // Em branco continua o que estava.
    let nada = json!({ "versao": 1, "pin": apoio::PIN });
    assert_eq!(p.certo(Gerencia, "PUT", "/pix/banco", nada).await["versao"], 2);
    let r = p.certo(Gerencia, "POST", "/pix/banco/desligar", json!({ "versao": 2 })).await;
    assert_eq!(r["estado"], "desligada");
    assert_eq!(p.conta("select count(*) from pix_banco where segredos is null").await, 1, "o segredo some");
    assert_eq!(financeiro::pergunta_uma_vez(&p.b.app).await.unwrap(), 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn banco_fora_do_ar_nao_perde_nada_e_a_tela_sabe(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    let l = conta(&p, 40_000).await;
    let k = codigo(&p, &l).await;
    b.cai("E1", &k["marca"], "400.00");
    b.d.lock().unwrap().recusa = Some((503, "fora"));
    pergunta(&p).await;
    let r = p.certo(Gerencia, "GET", "/pix/banco", Value::Null).await;
    assert_eq!((&r["estado"], &r["erro"]), (&json!("com_problema"), &json!("O banco está fora do ar.")));
    assert_eq!(codigo(&p, &l).await["sozinho"], false, "a tela volta a pedir que alguém confira");
    assert_eq!(
        p.conta("select count(*) from pix_banco where proxima_em > now() + interval '20 seconds'").await,
        1
    );
    let r = p.certo(Financeiro, "GET", "/pix/conferir", Value::Null).await;
    assert_eq!(r["parou"], "O banco está fora do ar.");
    // Voltou: o que caiu no meio tempo entra.
    b.d.lock().unwrap().recusa = None;
    p.sql("update pix_banco set olhou_em = now() - interval '1 minute'").await;
    let r = p.certo(Financeiro, "POST", "/pix/banco/olhar", json!({})).await;
    assert_eq!((&r["estado"], &r["baixas"]), (&json!("certa"), &json!(1)));
    assert_eq!(como_esta(&p, &l).await["pelo_banco"], true);
    // Depois de dias parado, pergunta em pedaços até alcançar o agora.
    p.sql("update pix_banco set lido_ate = now() - interval '2 days'").await;
    pergunta(&p).await;
    assert_eq!(
        p.conta(
            "select count(*) from pix_banco where proxima_em <= now() and lido_ate < now() - interval '1 day'"
        )
        .await,
        1
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn com_o_recurso_desligado_ninguem_pergunta(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    sqlx::query(
        "insert into modulos_clinica (clinica_id, modulo, estado) values ($1, 'pix_automatico', 'desligado')",
    )
    .bind(p.b.casas[0].id)
    .execute(&p.b.dono)
    .await
    .unwrap();
    p.b.app.esquece_modulos(p.b.casas[0].id).await;
    let antes = b.d.lock().unwrap().pedidos.len();
    pergunta(&p).await;
    assert_eq!(b.d.lock().unwrap().pedidos.len(), antes);
    assert_eq!(codigo(&p, &conta(&p, 100).await).await["sozinho"], false);
}
