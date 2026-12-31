//! O banco daqui é de mentira: fala o padrão do Banco Central, só deixa ler e mora neste computador. Os que criam o
//! código estão em `codigos.rs`.
use std::sync::{Arc, Mutex};

use axum::{Router, body::Bytes, extract::Request, http::StatusCode, response::IntoResponse};
use nucleo::Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    comum::{Palco, e, palco, rota},
    pacotes::{marca, poe},
};

#[derive(Default)]
struct Dentro {
    pix: Vec<Value>,
    /// O que o banco responde quando não quer conversa.
    recusa: Option<(u16, &'static str)>,
    so_no_corpo: bool,
    pedidos: Vec<String>,
    /// Atende e não responde, até alguém soltar.
    preso: bool,
    /// Quantas vezes perguntaram o que entrou, respondidas ou não.
    perguntas: usize,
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
    if p.uri.path() == "/v2/pix" {
        d.lock().unwrap().perguntas += 1;
        while d.lock().unwrap().preso {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }
    let mut d = d.lock().unwrap();
    d.pedidos.push(format!("{} {} {corpo}", p.method, p.uri));
    if p.uri.path() == "/entra" {
        // Este só deixa ler: o código continua saindo da chave da clínica.
        if corpo.contains("write") {
            return (StatusCode::BAD_REQUEST, r#"{"error":"invalid_scope"}"#).into_response();
        }
        assert!(corpo.contains("scope=pix.read"), "{corpo}");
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
    assert_eq!((p.method.as_str(), quem.as_str()), ("GET", "Bearer passe"));
    if let Some(n) = p.uri.path().strip_prefix("/v2/pix/") {
        return match d.pix.iter().find(|x| x["endToEndId"] == n) {
            Some(x) => axum::Json(x).into_response(),
            None => (StatusCode::NOT_FOUND, "{}").into_response(),
        };
    }
    assert_eq!(p.uri.path(), "/v2/pix");
    let q = p.uri.query().unwrap();
    let com_marca = q.contains("txIdPresente=true");
    let pix: Vec<&Value> = d.pix.iter().filter(|x| !com_marca || x["txid"].is_string()).collect();
    let pagina: usize =
        q.split("paginacao.paginaAtual=").nth(1).unwrap().split('&').next().unwrap().parse().unwrap();
    // Uma por página, para provar que lê todas.
    axum::Json(json!({
        "parametros": { "inicio": "x", "fim": "x", "paginacao": { "paginaAtual": pagina, "itensPorPagina": 1,
            "quantidadeDePaginas": pix.len().max(1), "quantidadeTotalDeItens": pix.len() } },
        "pix": pix.get(pagina).into_iter().collect::<Vec<_>>(),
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
    /// Direto pela chave, sem código: o banco conta quem pagou.
    fn cai_solto(&self, numero: &str, valor: &str, nome: &str) {
        self.cai(numero, &Value::Null, valor);
        self.d.lock().unwrap().pix.last_mut().unwrap()["pagador"] =
            json!({ "cpf": "00000000000", "nome": nome });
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
pub async fn conta(p: &Palco, valor: i64) -> Value {
    let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": valor, "vence_em": p.hoje.to_string(), "paciente_id": p.paciente() });
    p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone()
}
pub async fn codigo(p: &Palco, l: &Value) -> Value {
    p.certo(Recepcao, "GET", &rota("/caixa/{}/pix", l), Value::Null).await
}
/// O caixa do dia, na linha desta conta.
pub async fn como_esta(p: &Palco, l: &Value) -> Value {
    let r = p.certo(Financeiro, "GET", &format!("/caixa?de={0}&ate={0}", p.hoje), Value::Null).await;
    r["itens"].as_array().unwrap().iter().find(|x| x["id"] == l["id"]).unwrap().clone()
}
pub async fn pergunta(p: &Palco) {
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
    // Conta sem paciente não se parte: não há de quem cobrar o resto.
    let c =
        json!({ "tipo": "entrada", "descricao": "Curso", "valor": 40_000, "vence_em": p.hoje.to_string() });
    let menos = p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone();
    let (paga, vista) = (conta(&p, 20_000).await, conta(&p, 10_000).await);
    b.cai(
        "E1",
        &p.certo(Financeiro, "GET", &rota("/caixa/{}/pix", &menos), Value::Null).await["marca"],
        "399.99",
    );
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

/// A linha da conta no caixa de hoje, achada pelo campo que a liga à outra.
async fn ligada_a(p: &Palco, campo: &str, l: &Value) -> Value {
    let r = p.certo(Financeiro, "GET", &format!("/caixa?de={0}&ate={0}", p.hoje), Value::Null).await;
    r["itens"].as_array().unwrap().iter().find(|x| x[campo] == l["id"]).cloned().unwrap_or(Value::Null)
}
async fn do_caixa(p: &Palco) -> (i64, i64) {
    let r = p.certo(Financeiro, "GET", &format!("/caixa?de={0}&ate={0}", p.hoje), Value::Null).await;
    (r["somas"]["entrou"].as_i64().unwrap(), r["somas"]["a_entrar"].as_i64().unwrap())
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pagou_a_menos_e_o_resto_fica_em_aberto(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    let a = p.atende(json!({})).await;
    let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "vence_em": p.hoje.to_string(),
        "paciente_id": p.paciente(), "producao": [a["id"]] });
    let l = p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone();
    let k = codigo(&p, &l).await["marca"].clone();
    b.cai("E1", &k, "150.00");
    pergunta(&p).await;
    let v = como_esta(&p, &l).await;
    assert_eq!(
        (&v["situacao"], &v["valor"], &v["pelo_banco"]),
        (&json!("confirmado"), &json!(15_000), &json!(true))
    );
    let r = ligada_a(&p, "resto_de", &l).await;
    assert_eq!((&r["situacao"], &r["valor"]), (&json!("previsto"), &json!(25_000)));
    assert_eq!(do_caixa(&p).await, (15_000, 25_000));
    let caiu = p.certo(Recepcao, "GET", &rota("/caixa/{}/caiu", &l), Value::Null).await;
    assert_eq!(caiu["falta"], json!({ "id": r["id"], "valor": 25_000, "versao": 1 }));
    p.vizinho("GET", &rota("/caixa/{}/caiu", &l), Value::Null).await;
    p.barrados(&[Enfermagem], "GET", &rota("/caixa/{}/caiu", &l), Value::Null).await;
    // Quem atendeu recebe pela parte que entrou. O atendimento continua um só.
    assert_eq!(
        p.conta("select sum(valor)::bigint from producao where situacao = 'recebido'").await * 40_000,
        p.conta("select sum(valor)::bigint from producao where situacao <> 'cancelado'").await * 15_000
    );
    assert_eq!(p.conta("select count(*) from producao where parte_de is null").await, 1);
    let f = p.certo(Financeiro, "GET", "/pix/conferir", Value::Null).await;
    assert_eq!(
        (&f["itens"], &f["faltas"][0]["valor"], &f["faltas"][0]["veio"]),
        (&json!([]), &json!(25_000), &json!(15_000))
    );

    // Pagou o resto lendo o mesmo código, e um real a mais.
    let passo = p.b.passo(0).await;
    b.cai("E2", &k, "251.00");
    pergunta(&p).await;
    assert_eq!(como_esta(&p, &r).await["situacao"], "confirmado");
    assert_eq!(do_caixa(&p).await, (40_100, 0));
    assert_eq!(p.conta("select count(*) from producao where situacao = 'aguarda'").await, 0);
    assert_eq!(p.certo(Recepcao, "GET", &rota("/caixa/{}/caiu", &r), Value::Null).await["credito"], 100);
    let ultimo = p.b.passo(0).await;
    assert!(p.b.volta(0, Financeiro, ultimo, "desfazer").await.0.is_success());
    assert_eq!(do_caixa(&p).await, (15_000, 25_000));
    let v = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(v.0.is_success(), "{v:?}");
    assert_eq!(do_caixa(&p).await, (0, 40_000), "a conta volta inteira");
    assert_eq!(p.conta("select count(*) from producao where situacao = 'aguarda' and valor > 0").await, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pagou_a_mais_e_o_credito_paga_a_proxima(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    let l = conta(&p, 20_000).await;
    b.cai("E1", &codigo(&p, &l).await["marca"], "250.00");
    pergunta(&p).await;
    let k = ligada_a(&p, "credito_de", &l).await;
    assert_eq!(
        (&k["situacao"], &k["valor"], &k["pelo_banco"]),
        (&json!("confirmado"), &json!(5_000), &json!(true))
    );
    assert_eq!(do_caixa(&p).await, (25_000, 0));

    // Menor que a conta: paga uma parte, e o resto continua aberto. O caixa não recebe de novo.
    let nova = conta(&p, 8_000).await;
    let um = rota("/caixa/{}/credito", &nova);
    let antes = p.certo(Recepcao, "GET", &rota("/caixa/{}/caiu", &nova), Value::Null).await;
    assert_eq!((&antes["entrou"], &antes["saldo"]), (&json!(false), &json!(5_000)));
    p.barrados(&[Enfermagem], "POST", &um, json!({ "versao": 1 })).await;
    p.vizinho("POST", &um, json!({ "versao": 1 })).await;
    assert_eq!(p.erro(Recepcao, "POST", &um, json!({ "versao": 9 })).await, e(409, "versao_antiga"));
    let r = p.certo(Recepcao, "POST", &um, json!({ "versao": 1 })).await;
    assert_eq!((&r["usado"], &r["credito"], &r["falta"]["valor"]), (&json!(5_000), &json!(0), &json!(3_000)));
    assert_eq!(do_caixa(&p).await, (25_000, 3_000));
    let passo = p.b.passo(0).await;
    let outra = rota("/caixa/{}/credito", &r["falta"]);
    assert_eq!(p.erro(Recepcao, "POST", &outra, json!({ "versao": 1 })).await, e(409, "sem_credito"));
    let v = p.b.volta(0, Recepcao, passo, "desfazer").await;
    assert!(v.0.is_success(), "{v:?}");
    assert_eq!(do_caixa(&p).await, (25_000, 8_000));

    // Devolver parte: sobra o que sobra, e o crédito maior que a conta encolhe.
    let k = como_esta(&p, &k).await;
    let d = json!({ "versao": k["versao"], "valor": 1_000, "forma": "pix", "pin": apoio::PIN, "motivo": "pediu de volta" });
    p.certo(Financeiro, "POST", &rota("/caixa/{}/devolver", &k), d).await;
    let pouca = conta(&p, 1_500).await;
    let r = p.certo(Recepcao, "POST", &rota("/caixa/{}/credito", &pouca), json!({ "versao": 1 })).await;
    assert_eq!((&r["usado"], &r["credito"], &r["falta"]), (&json!(1_500), &json!(2_500), &Value::Null));
    assert_eq!(como_esta(&p, &k).await["valor"], 3_500);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn os_ultimos_pix_dizem_de_quem_podem_ser(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    p.sql(
        "update pacientes set nome = 'Nair Coelho' where id = (select paciente_id from compromissos limit 1)",
    )
    .await;
    let nome = "NAIR COELHO";
    let (l, mao) = (conta(&p, 20_000).await, conta(&p, 7_000).await);
    p.certo(Financeiro, "POST", &rota("/caixa/{}/confirmar", &mao), json!({ "versao": 1, "forma": "pix" }))
        .await;
    b.cai_solto("E1", "180.00", nome);
    b.cai_solto("E2", "70.00", "OUTRA PESSOA");
    b.cai_solto("E3", "9.00", "OUTRA PESSOA");
    // Sozinho não fecha nada: ninguém disse de quem é.
    pergunta(&p).await;
    assert_eq!(p.conta("select count(*) from pix_entrou").await, 0);
    p.barrados(&[Recepcao, Enfermagem, Profissional], "GET", "/pix/ultimos", Value::Null).await;
    assert_eq!(
        p.b.pede(1, Gerencia, "GET", "/pix/ultimos", None).await.0,
        409,
        "o vizinho não ligou banco nenhum"
    );
    let r = p.certo(Financeiro, "GET", "/pix/ultimos?dias=7", Value::Null).await;
    let acha = |n: &str| r["itens"].as_array().unwrap().iter().find(|i| i["numero"] == n).unwrap().clone();
    assert_eq!(
        (&acha("E1")["sugere"][0]["id"], &acha("E1")["sugere"][0]["pelo_nome"]),
        (&l["id"], &json!(true))
    );
    assert_eq!(acha("E2")["ja_no_caixa"]["id"], mao["id"]);
    assert_eq!((&acha("E3")["sugere"], &acha("E3")["conta"]), (&json!([]), &Value::Null));
    assert!(!r.to_string().contains("00000000000"), "o CPF de quem pagou não passa");

    let d = |n: &str| json!({ "numero": n, "lancamento_id": l["id"], "versao": 1 });
    p.barrados(&[Recepcao, Enfermagem, Profissional], "POST", "/pix/ultimos", d("E1")).await;
    assert_eq!(p.erro(Financeiro, "POST", "/pix/ultimos", d("E9")).await, e(409, "pix_sumiu"));
    let r = p.certo(Financeiro, "POST", "/pix/ultimos", d("E1")).await;
    assert_eq!((&r["valor"], &r["falta"]["valor"]), (&json!(18_000), &json!(2_000)));
    let passo = p.b.passo(0).await;
    assert_eq!(como_esta(&p, &l).await["pelo_banco"], false, "quem disse de quem era foi uma pessoa");
    p.certo(Financeiro, "POST", "/pix/ultimos", d("E1")).await;
    let outra = json!({ "numero": "E1", "lancamento_id": r["falta"]["id"], "versao": 1 });
    assert_eq!(p.erro(Financeiro, "POST", "/pix/ultimos", outra).await, e(409, "pix_ja_usado"));
    // Era de outra: desfaz, e o Pix fica livre de novo.
    let v = p.b.volta(0, Financeiro, passo, "desfazer").await;
    assert!(v.0.is_success(), "{v:?}");
    let certa = conta(&p, 18_000).await;
    let d = json!({ "numero": "E1", "lancamento_id": certa["id"], "versao": 1 });
    let r = p.certo(Financeiro, "POST", "/pix/ultimos", d).await;
    assert_eq!((&r["falta"], &r["credito"]), (&Value::Null, &json!(0)));
    let r = p.certo(Financeiro, "GET", "/pix/ultimos?dias=2", Value::Null).await;
    let e1 = r["itens"].as_array().unwrap().iter().find(|i| i["numero"] == "E1").unwrap();
    assert_eq!(e1["conta"]["id"], certa["id"]);
    b.d.lock().unwrap().recusa = Some((503, "fora"));
    let r = p.certo(Financeiro, "GET", "/pix/ultimos?dias=3", Value::Null).await;
    assert_eq!(r["parou"], "O banco está fora do ar.");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_pagou_a_menos_antes_da_visita_deve_so_o_resto(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    crate::pacotes::liga(&p).await;
    p.sql("update tipos_atendimento t set preco = 40000, procedimento_id = (select q.id from procedimentos q where q.clinica_id = t.clinica_id order by q.id limit 1)").await;
    let visita = marca(&p, 9).await;
    let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "vence_em": p.hoje.to_string(),
        "paciente_id": p.paciente(), "compromisso_id": visita });
    let l = p.certo(Financeiro, "POST", "/caixa", c).await["itens"][0].clone();
    b.cai("E1", &codigo(&p, &l).await["marca"], "150.00");
    pergunta(&p).await;
    poe(&p, visita, "finalizado").await;
    // Um atendimento só, em duas contas: a que entrou e a que falta.
    let partes: Vec<(i64, String, bool)> = sqlx::query_as(
        "select valor, situacao, parte_de is null from producao where situacao <> 'cancelado' order by id",
    )
    .fetch_all(&p.b.dono)
    .await
    .unwrap();
    assert_eq!(partes, [(15_000, "recebido".to_owned(), true), (25_000, "aguarda".to_owned(), false)]);
    let r = p.certo(Recepcao, "GET", &format!("/balcao/{visita}"), Value::Null).await;
    assert_eq!(
        (&r["abertas"][0]["valor"], &r["feitos"], &r["preco"]),
        (&json!(25_000), &json!([]), &Value::Null),
        "o balcão cobra só o resto: {r}"
    );
    // Linha com dinheiro fica quando a visita reabre, e finalizar de novo não repete nenhuma.
    poe(&p, visita, "atendimento").await;
    let vivas = "select count(*) from producao where situacao <> 'cancelado'";
    assert_eq!(p.conta(vivas).await, 2);
    poe(&p, visita, "finalizado").await;
    assert_eq!(p.conta(vivas).await, 2);
}

/// Mensalidade do plano é inteira: não se oferece o que o servidor vai recusar.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mensalidade_do_plano_so_fecha_inteira(dono: PgPool) {
    let (p, b) = ligada(dono).await;
    p.sql("update pacientes set nome = 'Nair Coelho'").await;
    let mes = conta(&p, 18_900).await;
    let plano = Uuid::now_v7();
    let adesao = Uuid::now_v7();
    for q in [
        "insert into clube_planos (clinica_id, id, nome, preco) values ($1, $2, 'Cuidado', 18900)",
        "insert into clube_adesoes (clinica_id, id, plano_id, paciente_id, contrato, inicio, dia_vence, criada_por) \
           select $1, $3, $2, l.paciente_id, '{}', current_date, 5, l.criado_por from lancamentos l where l.id = $4 and $2 is not null",
        "insert into clube_mensalidades (clinica_id, adesao_id, numero, lancamento_id) select $1, $3, 1, $4 where $2::uuid is not null",
    ] {
        let mut x = sqlx::query(q).bind(p.b.casas[0].id).bind(plano);
        if q.contains("$3") {
            x = x.bind(adesao).bind(mes["id"].as_str().unwrap().parse::<Uuid>().unwrap());
        }
        x.execute(&p.b.dono).await.unwrap();
    }
    b.cai_solto("E1", "50.00", "NAIR COELHO");
    b.cai_solto("E2", "189.00", "NAIR COELHO");
    let r = p.certo(Financeiro, "GET", "/pix/ultimos", Value::Null).await;
    let sugere =
        |n: &str| r["itens"].as_array().unwrap().iter().find(|i| i["numero"] == n).unwrap()["sugere"].clone();
    assert_eq!(sugere("E1"), json!([]));
    assert_eq!((&sugere("E2")[0]["id"], &sugere("E2")[0]["inteira"]), (&mes["id"], &json!(true)));
    let d = |n: &str| json!({ "numero": n, "lancamento_id": mes["id"], "versao": 1 });
    assert_eq!(p.erro(Financeiro, "POST", "/pix/ultimos", d("E1")).await, e(409, "valor_diferente"));
    let c = p.certo(Recepcao, "GET", &rota("/caixa/{}/caiu", &mes), Value::Null).await;
    assert_eq!(c["saldo"], 0);
    let u = json!({ "versao": 1 });
    let usa = rota("/caixa/{}/credito", &mes);
    assert_eq!(p.erro(Recepcao, "POST", &usa, u).await, e(409, "credito_nao_serve"));
    p.certo(Financeiro, "POST", "/pix/ultimos", d("E2")).await;
    assert_eq!(como_esta(&p, &mes).await["situacao"], "confirmado");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn banco_lento_de_uma_clinica_nao_segura_a_baixa_da_outra(dono: PgPool) {
    let (p, lento) = ligada(dono).await;
    let l = conta(&p, 40_000).await;
    lento.cai("E1", &codigo(&p, &l).await["marca"], "400.00");

    let ligeiro = sobe().await;
    let la = async |metodo: &str, rota: &str, corpo: Option<Value>| {
        let (st, v) = p.b.pede(1, Gerencia, metodo, rota, corpo).await;
        assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
        v
    };
    let chave = json!({ "versao": 0, "tipo": "email", "chave": "caixa@outra.exemplo", "nome": "Outra", "cidade": "Sao Paulo", "pin": apoio::PIN });
    la("PUT", "/pix", Some(chave)).await;
    la("PUT", "/pix/banco", Some(ligeiro.liga(0))).await;
    let c = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 30_000, "vence_em": p.hoje.to_string(), "paciente_id": p.b.casas[1].paciente });
    let m = la("POST", "/caixa", Some(c)).await["itens"][0].clone();
    ligeiro.cai("E1", &la("GET", &rota("/caixa/{}/pix", &m), None).await["marca"], "300.00");

    let vez = async |casa: usize, daqui: f64| {
        sqlx::query(
            "update pix_banco set proxima_em = now() + make_interval(secs => $2) where clinica_id = $1",
        )
        .bind(p.b.casas[casa].id)
        .bind(daqui)
        .execute(&p.b.dono)
        .await
        .unwrap();
    };
    let baixas = async |casa: usize| -> i64 {
        sqlx::query_scalar("select count(*) from pix_entrou where clinica_id = $1 and situacao = 'baixou'")
            .bind(p.b.casas[casa].id)
            .fetch_one(&p.b.dono)
            .await
            .unwrap()
    };
    let perguntas = |b: &BancoFalso| b.d.lock().unwrap().perguntas;
    let ate = async |que: &mut dyn FnMut() -> bool| {
        for _ in 0..500 {
            if que() {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("não aconteceu em dez segundos");
    };

    // Ligar também pergunta, para provar: a conta começa aqui.
    {
        let mut d = lento.d.lock().unwrap();
        (d.preso, d.perguntas) = (true, 0);
    }
    vez(0, 0.0).await;
    vez(1, 3600.0).await;
    let (para, parou) = tokio::sync::watch::channel(false);
    let laco = tokio::spawn(financeiro::pergunta_ao_banco(p.b.app.clone(), parou));
    ate(&mut || perguntas(&lento) == 1).await;

    // Uma conversa aberta, sem resposta. A vez dela vence no meio, e chega a hora da outra clínica.
    let t = std::time::Instant::now();
    vez(0, 0.0).await;
    vez(1, 0.0).await;
    while baixas(1).await == 0 && t.elapsed().as_secs() < 40 {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(t.elapsed().as_secs() < 10, "a outra clínica esperou {:?}", t.elapsed());
    assert_eq!((perguntas(&lento), baixas(0).await), (1, 0), "a mesma clínica não abre outra conversa");

    // Soltou: a conversa de antes termina, e o Pix entra uma vez. A volta seguinte relê a mesma hora e nada muda.
    lento.d.lock().unwrap().preso = false;
    while baixas(0).await == 0 && t.elapsed().as_secs() < 40 {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let antes = perguntas(&lento);
    vez(0, 0.0).await;
    ate(&mut || perguntas(&lento) > antes).await;
    para.send(true).unwrap();
    laco.await.unwrap();
    assert_eq!((baixas(0).await, baixas(1).await), (1, 1));
    assert_eq!(p.conta("select count(*) from pix_entrou").await, 2);
}
