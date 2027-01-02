//! Do certificado à farmácia: põe o arquivo, assina receita e documento, confere pela página do QR, troca o PIN e tira.
//! Passa pelas rotas de verdade das quatro áreas juntas.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use apoio::Banca;
use assinatura::teste::{self, SENHA};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use nucleo::{App, Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use Cargo::{Gerencia, Profissional, Recepcao};

struct Mesa {
    b: Banca,
    /// As mesmas rotas, para ler PDF e página, que não são JSON.
    rotas: Router,
}

async fn mesa(dono: PgPool) -> Mesa {
    let mut guardada = None;
    let b = Banca::nova_com(dono, |app: App| {
        let api: Router<App> = Router::new()
            .merge(identidade::rotas())
            .merge(clinico::rotas())
            .merge(documentos::rotas())
            .merge(assinatura::rotas());
        let r = Router::new().nest("/api/v1", api).merge(assinatura::rotas_publicas()).with_state(app);
        guardada = Some(r.clone());
        r
    })
    .await;
    sqlx::raw_sql(
        "insert into medicamentos (id, nome, busca, unidade, tipo, substancias, lista) values \
         ('00000000-0000-0000-0000-000000000001', 'Amoxicilina 500 mg', 'a', 'cápsula', 'antibiotico', '{amoxicilina}', null), \
         ('00000000-0000-0000-0000-000000000002', 'Paracetamol 500 mg', 'p', 'comprimido', 'simples', '{paracetamol}', null), \
         ('00000000-0000-0000-0000-000000000003', 'Sertralina 50 mg', 's', 'comprimido', 'controlado', '{sertralina}', 'C1'), \
         ('00000000-0000-0000-0000-000000000004', 'Clonazepam 2 mg', 'c', 'comprimido', 'controlado', '{clonazepam}', 'B1')",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    Mesa { b, rotas: guardada.unwrap() }
}

/// A mesa com um relógio que o teste acerta com `no_dia`.
async fn mesa_com_relogio(dono: PgPool) -> Mesa {
    apoio::poe_relogio(&dono).await;
    mesa(dono).await
}

impl Mesa {
    /// Para o banco, passa a ser meio-dia deste dia.
    async fn no_dia(&self, dia: &str) {
        self.b.acerta(&format!("{dia} 12:00")).await;
    }

    async fn pede(&self, c: Cargo, metodo: &str, rota: &str, corpo: Value) -> (u16, Value) {
        let corpo = (!corpo.is_null()).then_some(corpo);
        let (st, v) = self.b.pede(0, c, metodo, &format!("/api/v1{rota}"), corpo).await;
        (st.as_u16(), v)
    }

    async fn cru(&self, p: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
        let r = self.rotas.clone().oneshot(p).await.unwrap();
        let (c, corpo) = r.into_parts();
        (c.status, c.headers, to_bytes(corpo, 20 << 20).await.unwrap().to_vec())
    }

    /// Como `pede`, mas devolve os bytes.
    async fn baixa(&self, casa: usize, c: Cargo, rota: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
        let casa = &self.b.casas[casa];
        let p = Request::get(format!("/api/v1{rota}"))
            .header(header::HOST, format!("{}.localhost:8081", casa.slug))
            .header(header::COOKIE, format!("silvea_sessao={}", casa.pessoas[&c].token));
        self.cru(p.body(Body::empty()).unwrap()).await
    }

    /// Alguém na farmácia, sem sessão nenhuma.
    async fn publico(&self, slug: &str, rota: &str) -> (StatusCode, HeaderMap, String) {
        let p = Request::get(rota).header(header::HOST, format!("{slug}.localhost:8081"));
        let (st, h, b) = self.cru(p.body(Body::empty()).unwrap()).await;
        (st, h, String::from_utf8_lossy(&b).into_owned())
    }

    async fn receita(&self, itens: Value) -> Value {
        let c = json!({ "paciente_id": self.b.casas[0].paciente, "itens": itens });
        let (st, r) = self.pede(Profissional, "POST", "/receitas", c).await;
        assert_eq!(st, 201, "{r}");
        r
    }

    async fn assina(&self, r: &Value, pin: &str) -> (u16, Value) {
        self.assina_ciente(r, pin, json!([])).await
    }

    async fn assina_ciente(&self, r: &Value, pin: &str, cientes: Value) -> (u16, Value) {
        let c = json!({ "versao": r["versao"], "pin": pin, "cientes": cientes });
        self.pede(Profissional, "POST", &format!("/receitas/{}/assinar", r["id"].as_str().unwrap()), c).await
    }

    async fn nascimento(&self) -> String {
        sqlx::query_scalar("update pacientes set nascimento = coalesce(nascimento, '1968-03-14') where id = $1 returning nascimento::text")
            .bind(self.b.casas[0].paciente)
            .fetch_one(&self.b.dono)
            .await
            .unwrap()
    }

    async fn poe_certificado(&self) -> Value {
        // O e-mail e o nome de quem testa não são os do certificado: só avisa.
        let c = json!({ "arquivo": STANDARD.encode(&teste::cadeia().pessoa_antigo), "senha": SENHA, "pin": "2468" });
        let (st, v) = self.pede(Profissional, "POST", "/eu/certificado/confirmar", c).await;
        assert_eq!(st, 201, "{v}");
        v
    }

    /// O que está escrito no PDF. O `pdftotext` lê como a pessoa leria.
    fn escrito(pdf: &[u8]) -> String {
        let f = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{}.pdf", novo_id()));
        std::fs::write(&f, pdf).unwrap();
        let s = std::process::Command::new("pdftotext").args(["-layout"]).arg(&f).arg("-").output().unwrap();
        std::fs::remove_file(&f).unwrap();
        String::from_utf8_lossy(&s.stdout).into_owned()
    }

    /// O segredo só existe escrito no papel.
    fn segredo(pdf: &[u8]) -> String {
        let t = Self::escrito(pdf);
        let depois =
            t.split_once("Código secreto:").map(|(_, d)| d.to_owned()).expect("papel sem código secreto");
        depois
            .split_whitespace()
            .map(|p| p.trim_matches(|c: char| !c.is_ascii_alphanumeric()).to_owned())
            .find(|p| p.len() == 10 && p.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()))
            .expect("segredo fora do jeito esperado")
    }
}

fn med(n: u128) -> Value {
    json!({ "medicamento_id": Uuid::from_u128(n), "nome": "", "unidade": "", "dose": 1, "vezes": 2, "dias": 7, "quantidade": 14,
            "instrucao": "" })
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn do_certificado_a_farmacia(dono: PgPool) {
    let m = mesa_com_relogio(dono).await;
    // Antes do prazo da Anvisa, quando o certificado assina as três folhas. O depois tem teste próprio, mais abaixo.
    m.no_dia("2027-01-15").await;
    // A prévia não guarda nada.
    let mut c = json!({ "arquivo": STANDARD.encode(&teste::cadeia().pessoa), "senha": SENHA });
    let (st, v) = m.pede(Profissional, "POST", "/eu/certificado", c.clone()).await;
    assert_eq!(
        (st, &v["titular"], &v["documento"]),
        (200, &json!("MARINA FALCÃO"), &json!("***.444.777-**")),
        "{v}"
    );
    assert!(v["avisos"].as_array().unwrap().contains(&json!("servidor_de_teste")));
    let (_, v) = m.pede(Profissional, "GET", "/eu/certificado", Value::Null).await;
    assert_eq!((&v["ligada"], &v["certificado"]), (&json!(true), &Value::Null));
    c["senha"] = json!("outra");
    let (st, v) = m.pede(Profissional, "POST", "/eu/certificado", c.clone()).await;
    assert_eq!((st, &v["erro"]["codigo"]), (422, &json!("senha_do_arquivo")), "{v}");
    for (arquivo, codigo) in [
        (&teste::cadeia().empresa, "certificado_de_empresa"),
        (&teste::cadeia().vencido, "certificado_vencido"),
        (&teste::cadeia().de_fora, "fora_da_icp"),
    ] {
        let c = json!({ "arquivo": STANDARD.encode(arquivo), "senha": SENHA });
        let (st, v) = m.pede(Profissional, "POST", "/eu/certificado", c).await;
        assert_eq!((st, &v["erro"]["codigo"]), (422, &json!(codigo)));
    }
    c["senha"] = json!(SENHA);
    c["pin"] = json!("1111");
    let (st, v) = m.pede(Profissional, "POST", "/eu/certificado/confirmar", c).await;
    assert_eq!((st, &v["erro"]["codigo"]), (422, &json!("pin_errado")));

    let v = m.poe_certificado().await;
    assert_eq!(v["certificado"]["situacao"], "pronto");
    let texto = v.to_string();
    assert!(!texto.contains("11144477735") && !texto.contains("cifrada"));

    // Uma receita com quatro remédios sai em três papéis, e o quarto é de talonário.
    let mut b1 = med(4);
    let r = m.receita(json!([med(3), med(1), med(2), b1])).await;
    let tipos = |r: &Value| -> Vec<String> {
        r["folhas"].as_array().unwrap().iter().map(|f| f["tipo"].as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(tipos(&r), ["simples", "antimicrobiano", "controle_especial", "notificacao"]);
    assert_eq!(r["folhas"][2]["vias"], json!(["1ª via, farmácia", "2ª via, paciente"]));
    let (st, v) = m.assina(&r, "2468").await;
    assert_eq!((st, &v["erro"]["codigo"]), (422, &json!("falta_talonario")), "{v}");
    b1["talonario"] = json!("12.345678");
    let rota = format!("/receitas/{}", r["id"].as_str().unwrap());
    let c = json!({ "versao": r["versao"], "itens": [med(3), med(1), med(2), b1] });
    let (_, r) = m.pede(Profissional, "PUT", &rota, c).await;
    // Rascunho se vê com a marca atravessada, e não tem código.
    let (st, h, pdf) = m.baixa(0, Profissional, &format!("{rota}/papel?folha=2")).await;
    assert!(st == 200 && pdf.starts_with(b"%PDF"));
    assert_eq!(h[header::CACHE_CONTROL], "private, no-store");
    let (st, ..) = m.baixa(0, Profissional, &format!("{rota}/papel?folha=3")).await;
    assert_eq!(st, 409, "talonário não se imprime");

    let (st, r) = m.assina(&r, "2468").await;
    assert_eq!(st, 200, "{r}");
    assert!(r.get("aviso_certificado").is_none());
    let folhas = r["folhas"].as_array().unwrap();
    assert!(folhas[..3].iter().all(|f| f["papel"]["digital"] == true), "{r}");
    assert_eq!((&folhas[3]["papel"], &r["itens"][3]["talonario"]), (&Value::Null, &json!("12.345678")));

    // O paciente baixa pelo link as três folhas assinadas, e só elas.
    let nascimento = m.nascimento().await;
    let (_, l) =
        m.pede(Profissional, "POST", "/links", json!({ "assunto": "receita", "assunto_id": r["id"] })).await;
    let segredo = l["url"].as_str().unwrap().split_once('#').unwrap().1.to_owned();
    let mut k = String::new();
    let mut toca = async |metodo: &str, rota: &str, corpo: Value| {
        let p = Request::builder()
            .method(metodo)
            .uri(format!("/api/v1{rota}"))
            .header(header::HOST, "lumiar.localhost:8081");
        let p = p.header("x-silvea", "1").header("x-link", &segredo).header(header::COOKIE, &k);
        let p =
            p.header(header::CONTENT_TYPE, "application/json").body(Body::from(corpo.to_string())).unwrap();
        let (st, h, b) = m.cru(p).await;
        if let Some(c) = h.get(header::SET_COOKIE) {
            k = c.to_str().unwrap().split(';').next().unwrap().to_owned();
        }
        (st.as_u16(), b)
    };
    assert_eq!(toca("GET", "/p/papel", Value::Null).await.0, 422, "sem a data de nascimento não abre");
    let (st, b) = toca("POST", "/p/abrir", json!({ "nascimento": nascimento })).await;
    let v: Value = serde_json::from_slice(&b).unwrap();
    assert_eq!((st, v["receita"]["pdfs"].as_array().unwrap().len()), (200, 3), "{v}");
    let (st, b) = toca("GET", "/p/papel?folha=2", Value::Null).await;
    assert!(st == 200 && assinatura::pdf::confere(&b).is_some());
    assert_eq!(toca("GET", "/p/papel?folha=3", Value::Null).await.0, 404, "talonário");

    let id = folhas[2]["papel"]["id"].as_str().unwrap();
    let codigo = folhas[2]["papel"]["codigo"].as_str().unwrap();
    let (st, _, pdf) = m.baixa(0, Profissional, &format!("/papeis/{id}")).await;
    assert_eq!(st, 200);
    assert!(assinatura::pdf::confere(&pdf).is_some(), "o que saiu do banco continua assinado");
    assert_eq!(m.baixa(0, Profissional, &format!("{rota}/papel?folha=2")).await.2, pdf, "é o mesmo arquivo");
    // Recepção não abre receita, e o vizinho nem sabe que existe.
    assert_eq!(m.baixa(0, Recepcao, &format!("/papeis/{id}")).await.0, 403);
    assert_eq!(m.baixa(1, Profissional, &format!("/papeis/{id}")).await.0, 404);
    assert_eq!(m.baixa(1, Profissional, &format!("{rota}/papel")).await.0, 404);
    let leu: i64 = sqlx::query_scalar(
        "select count(distinct (usuario_id, alvo_id)) from auditoria where acao = 'leu_prontuario'",
    )
    .fetch_one(&m.b.dono)
    .await
    .unwrap();
    assert_eq!(leu, 1, "uma linha por pessoa, paciente e hora");

    // Na farmácia.
    let pagina = format!("/c/{codigo}");
    let (st, h, t) = m.publico("lumiar", &pagina).await;
    assert!(st == 200 && t.contains("Este papel vale") && t.contains("MARINA FALC"), "{t}");
    assert!(!t.contains("controle especial") && !t.contains("Sertralina"), "sem segredo não conta nada");
    assert_eq!(h[header::REFERRER_POLICY], "no-referrer");
    let paciente: String =
        sqlx::query_scalar("select paciente from papeis limit 1").fetch_one(&m.b.dono).await.unwrap();
    assert!(!t.contains(&paciente));
    assert_eq!(m.publico("aroeira", &pagina).await.0, 404, "cada clínica só confere o que é dela");
    assert_eq!(m.publico("lumiar", "/c/ZZZZZZZZ").await.0, 404);

    let segredo = Mesa::segredo(&pdf);
    let (st, v) = m.pede(Recepcao, "POST", &pagina, json!({ "segredo": segredo.to_lowercase() })).await;
    assert_eq!((st, &v["paciente"], &v["vale"]), (200, &json!(paciente), &json!(true)), "{v}");
    let (st, v) = m.pede(Recepcao, "POST", &pagina, json!({ "segredo": "AAAAAAAAAA" })).await;
    assert_eq!((st, &v["erro"]["codigo"]), (422, &json!("segredo_errado")));

    // O validador do ITI, como o guia dele descreve.
    let iti = |s: &str| format!("{pagina}?_format=application/validador-iti+json&_secretCode={s}");
    let (st, h, t) = m.publico("lumiar", &iti(&segredo)).await;
    assert_eq!(
        (st.as_u16(), &h[header::ACCESS_CONTROL_ALLOW_ORIGIN]),
        (200, &"https://validar.iti.gov.br".parse().unwrap())
    );
    let v: Value = serde_json::from_str(&t).unwrap();
    let url = v["prescription"]["signatureFiles"][0]["url"].as_str().unwrap();
    assert_eq!(v["version"], "1.0.0");
    let caminho = url.strip_prefix("http://lumiar.localhost").unwrap();
    let p = Request::get(caminho).header(header::HOST, "lumiar.localhost").body(Body::empty()).unwrap();
    assert_eq!(m.cru(p).await.2, pdf);
    assert_eq!(m.publico("lumiar", &iti("errado")).await.0, 401);
    assert_eq!(m.publico("lumiar", &iti("x").replace(codigo, "ZZZZZZZZ")).await.0, 404);

    // Cancelada: a página diz, e o validador deixa de achar.
    let c = json!({ "versao": r["versao"], "pin": "2468", "motivo": "Troquei a dose" });
    assert_eq!(m.pede(Profissional, "POST", &format!("{rota}/cancelar"), c).await.0, 200);
    let (_, _, t) = m.publico("lumiar", &pagina).await;
    assert!(t.contains("foi cancelado") && !t.contains("Troquei"), "{t}");
    assert_eq!(m.publico("lumiar", &iti(&segredo)).await.0, 404);
    let mexe = sqlx::query("update papeis set titulo = 'Outro'").execute(&m.b.dono).await;
    assert!(mexe.is_err() && sqlx::query("delete from papel_bytes").execute(&m.b.dono).await.is_err());

    // Insistir com segredo errado cansa.
    let mut cansou = false;
    for _ in 0..12 {
        cansou |= m.publico("lumiar", &format!("{pagina}/arquivo?_secretCode=B")).await.0 == 429;
    }
    assert!(cansou);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pin_novo_leva_o_certificado_ou_trava(dono: PgPool) {
    let m = mesa(dono).await;
    let hash = nucleo::senha::embaralha("senha da pessoa".into()).await.unwrap();
    sqlx::query("update usuarios set senha_hash = $1").bind(hash).execute(&m.b.dono).await.unwrap();
    m.poe_certificado().await;
    let pin = async |novo: &str, antigo: Value| {
        let c = json!({ "senha": "senha da pessoa", "pin": novo, "pin_antigo": antigo });
        m.pede(Profissional, "PUT", "/eu/pin", c).await
    };
    let situacao = async || {
        m.pede(Profissional, "GET", "/eu/certificado", Value::Null).await.1["certificado"]["situacao"].clone()
    };
    assert_eq!(pin("135790", json!("0000")).await.1["erro"]["codigo"], "pin_errado");
    assert_eq!(pin("135790", json!("2468")).await.0, 204);
    assert_eq!(situacao().await, "pronto");
    let r = m.receita(json!([med(2)])).await;
    let (st, r) = m.assina(&r, "135790").await;
    assert_eq!((st, &r["folhas"][0]["papel"]["digital"]), (200, &json!(true)), "{r}");

    // Sem o antigo, só quem provou de outro jeito que é a pessoa.
    assert_eq!(pin("2468", Value::Null).await.1["erro"]["codigo"], "falta_pin_antigo");
    sqlx::query("update sessoes set provada_em = now()").execute(&m.b.dono).await.unwrap();
    // O papel sai para assinar à mão, e a resposta diz por quê.
    assert_eq!(pin("2468", Value::Null).await.0, 204);
    assert_eq!(situacao().await, "travado");
    let r = m.receita(json!([med(3)])).await;
    let (st, r) = m.assina(&r, "2468").await;
    assert_eq!((st, &r["aviso_certificado"]), (200, &json!("certificado_travado")));
    assert_eq!(r["folhas"][0]["papel"]["digital"], false);

    // Tirar apaga a chave e deixa a lembrança. Os papéis assinados continuam dizendo por quem.
    assert_eq!(m.pede(Profissional, "DELETE", "/eu/certificado", json!({ "pin": "2468" })).await.0, 204);
    assert_eq!(m.pede(Profissional, "DELETE", "/eu/certificado", json!({ "pin": "2468" })).await.0, 404);
    let (chaves, linhas): (i64, i64) =
        sqlx::query_as("select count(coalesce(cifrada, embrulho)), count(*) from certificados")
            .fetch_one(&m.b.dono)
            .await
            .unwrap();
    assert_eq!((chaves, linhas), (0, 1));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_a_chave_do_servidor_a_funcao_fica_desligada(dono: PgPool) {
    let m = mesa(dono).await;
    m.poe_certificado().await;
    // O mesmo banco, num servidor que subiu sem `SILVEA_COFRE`.
    let config = nucleo::Config { cofre: None, ..m.b.app.config.clone() };
    let rotas =
        assinatura::rotas().merge(clinico::rotas()).with_state(App::novo(config, m.b.app.banco.clone()));
    let pede = async |metodo: &str, rota: &str, corpo: Value| {
        let p = Request::builder()
            .method(metodo)
            .uri(rota)
            .header(header::HOST, "lumiar.localhost")
            .header("x-silvea", "1")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, format!("silvea_sessao={}", m.b.casas[0].pessoas[&Profissional].token));
        let r = rotas.clone().oneshot(p.body(Body::from(corpo.to_string())).unwrap()).await.unwrap();
        let (c, b) = r.into_parts();
        (c.status.as_u16(), serde_json::from_slice::<Value>(&to_bytes(b, 1 << 20).await.unwrap()).unwrap())
    };
    let (_, v) = pede("GET", "/eu/certificado", Value::Null).await;
    assert_eq!(v["ligada"], false);
    let c = json!({ "arquivo": "", "senha": "" });
    let (st, v) = pede("POST", "/eu/certificado", c).await;
    assert_eq!((st, &v["erro"]["codigo"]), (409, &json!("assinatura_desligada")), "{v}");
    let r = m.receita(json!([med(2)])).await;
    let c = json!({ "versao": 1, "pin": "2468", "cientes": [] });
    let (st, v) = pede("POST", &format!("/receitas/{}/assinar", r["id"].as_str().unwrap()), c).await;
    assert_eq!((st, &v["folhas"][0]["papel"]["digital"]), (200, &json!(false)), "atende do mesmo jeito");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn certificado_da_empresa_so_serve_para_nota(dono: PgPool) {
    let m = mesa(dono).await;
    let c = |a: &[u8]| json!({ "arquivo": STANDARD.encode(a), "senha": SENHA, "pin": "2468" });
    let t = teste::cadeia();
    let rota = "/clinica/certificado/confirmar";
    assert_eq!(m.pede(Recepcao, "POST", rota, c(&t.empresa)).await.0, 403);
    assert_eq!(
        m.pede(Gerencia, "POST", rota, c(&t.pessoa)).await.1["erro"]["codigo"],
        "certificado_de_pessoa"
    );
    let (st, v) = m.pede(Gerencia, "POST", rota, c(&t.empresa)).await;
    assert_eq!((st, &v["certificado"]["documento"]), (201, &json!("**.345.678/****-**")), "{v}");
    let (_, v) = m.pede(Gerencia, "GET", "/eu/certificado", Value::Null).await;
    assert_eq!(v["certificado"], Value::Null, "não vira o de quem pôs");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lote_assina_o_que_da_e_diz_o_que_nao_deu(dono: PgPool) {
    let m = mesa(dono).await;
    m.poe_certificado().await;
    let (_, l) = m.pede(Profissional, "GET", "/documentos/modelos", Value::Null).await;
    let modelo =
        |t: &str| l["itens"].as_array().unwrap().iter().find(|m| m["tipo"] == t).unwrap()["id"].clone();
    let documento = async |c: Cargo, tipo: &str, campos: Value| {
        let c2 = json!({ "paciente_id": m.b.casas[0].paciente, "modelo_id": modelo(tipo), "campos": campos });
        let (st, d) = m.pede(c, "POST", "/documentos", c2).await;
        assert_eq!(st, 201, "{d}");
        d
    };
    let campos =
        json!({ "hora de chegada": "09:00", "hora de saída": "09:40", "dias de afastamento": "dois dias" });
    let atestado = documento(Profissional, "atestado", campos.clone()).await;
    let (certa, velha) = (m.receita(json!([med(2)])).await, m.receita(json!([med(1)])).await);
    let item = |tipo: &str, v: &Value, versao: i64| json!({ "tipo": tipo, "id": v["id"], "versao": versao });
    let lote = json!({ "pin": "2468", "itens": [item("documento", &atestado, 1), item("receita", &velha, 7), item("receita", &certa, 1)] });
    let (_, fila) = m.pede(Profissional, "GET", "/para-assinar", Value::Null).await;
    let tipos: Vec<&str> =
        fila["itens"].as_array().unwrap().iter().map(|i| i["tipo"].as_str().unwrap()).collect();
    assert_eq!(tipos, ["documento", "receita", "receita"], "{fila}");
    assert!(fila["itens"][1]["dentro"].as_str().is_some_and(|d| !d.is_empty()), "{fila}");
    // Um PIN assina tudo: a lista diz o que o papel de cada receita leva.
    let sai = fila["itens"][1]["saem"][0].as_str().unwrap();
    let diz = certa["itens"][0]["no_papel"].as_str().unwrap();
    assert!(!diz.is_empty() && sai.ends_with(diz), "{fila}");
    assert_eq!(m.pede(Recepcao, "GET", "/para-assinar", Value::Null).await.0, 403);
    let (_, vizinha) = m.b.pede(1, Profissional, "GET", "/api/v1/para-assinar", None).await;
    assert_eq!(vizinha["itens"], json!([]), "a vizinha não vê");
    let mut errado = lote.clone();
    errado["pin"] = json!("1111");
    assert_eq!(m.pede(Profissional, "POST", "/assinar-lote", errado).await.0, 422);
    assert_eq!(m.pede(Recepcao, "POST", "/assinar-lote", lote.clone()).await.0, 403);
    // Plano sem assinar em lote: a fila continua à vista, e cada papel se assina no lugar dele.
    let casa = m.b.casas[0].id;
    m.b.recurso(casa, "assinar_lote", "fora").await;
    let (st, v) = m.pede(Profissional, "POST", "/assinar-lote", lote.clone()).await;
    assert_eq!((st, &v["erro"]["codigo"]), (403, &json!("modulo_desligado")));
    let (_, fila) = m.pede(Profissional, "GET", "/para-assinar", Value::Null).await;
    assert_eq!(fila["itens"].as_array().map(Vec::len), Some(3));
    m.b.recurso(casa, "assinar_lote", "ligado").await;
    let (st, v) = m.pede(Profissional, "POST", "/assinar-lote", lote).await;
    assert_eq!((st, &v["digital"]), (200, &json!(true)), "{v}");
    let deu: Vec<bool> =
        v["itens"].as_array().unwrap().iter().map(|i| i["assinado"].as_bool().unwrap()).collect();
    assert_eq!(deu, [true, false, true], "{v}");
    assert_eq!(v["itens"][1]["erro"]["codigo"], "versao_antiga");
    let (_, fila) = m.pede(Profissional, "GET", "/para-assinar", Value::Null).await;
    assert_eq!(fila["itens"].as_array().map(Vec::len), Some(1), "só a que não saiu: {fila}");
    assert_eq!(fila["itens"][0]["id"], velha["id"]);

    let rota = format!("/documentos/{}", atestado["id"].as_str().unwrap());
    let (_, d) = m.pede(Profissional, "GET", &rota, Value::Null).await;
    assert_eq!((&d["situacao"], &d["papel"]["digital"]), (&json!("emitido"), &json!(true)), "{d}");
    let (st, _, pdf) = m.baixa(0, Profissional, &format!("{rota}/papel")).await;
    assert!(st == 200 && assinatura::pdf::confere(&pdf).is_some());
    let t = String::from_utf8_lossy(&pdf);
    assert!(t.contains("/2.16.76.1.12.1.2()"), "o ITI reconhece como atestado");

    // O da recepção não é clínico e não leva assinatura digital de ninguém.
    let d = documento(Recepcao, "declaracao", campos).await;
    let rota = format!("/documentos/{}", d["id"].as_str().unwrap());
    let (st, d) =
        m.pede(Recepcao, "POST", &format!("{rota}/emitir"), json!({ "versao": 1, "pin": "2468" })).await;
    assert_eq!((st, &d["papel"]["digital"]), (200, &json!(false)), "{d}");
    let papel = format!("/papeis/{}", d["papel"]["id"].as_str().unwrap());
    assert_eq!(m.baixa(0, Recepcao, &papel).await.0, 200);
    assert_eq!(m.baixa(1, Recepcao, &papel).await.0, 404);
    let c = json!({ "versao": d["versao"], "pin": "2468", "motivo": "Hora errada" });
    let (_, d) = m.pede(Recepcao, "POST", &format!("{rota}/cancelar"), c).await;
    let (_, _, t) = m.publico("lumiar", &format!("/c/{}", d["papel"]["codigo"].as_str().unwrap())).await;
    assert!(t.contains("foi cancelado"), "{t}");
}

/// Dos dois lados de 03/03/2027: até lá o certificado assina tudo; depois, a que fica na farmácia sai para a caneta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn depois_do_prazo_a_receita_retida_so_sai_no_papel(dono: PgPool) {
    let m = mesa_com_relogio(dono).await;
    m.poe_certificado().await;
    let digitais = |r: &Value| -> Vec<Value> {
        r["folhas"].as_array().unwrap().iter().map(|f| f["papel"]["digital"].clone()).collect()
    };
    let itens = || {
        let mut caneta = med(2);
        (caneta["medicamento_id"], caneta["nome"]) = (Value::Null, json!("Semaglutida 1 mg"));
        caneta["unidade"] = json!("aplicação");
        json!([med(2), med(1), caneta, med(3)])
    };

    m.no_dia("2027-03-03").await;
    let r = m.receita(itens()).await;
    let tipos: Vec<&str> =
        r["folhas"].as_array().unwrap().iter().map(|f| f["tipo"].as_str().unwrap()).collect();
    assert_eq!(tipos, ["simples", "antimicrobiano", "retida", "controle_especial"], "{r}");
    assert_eq!(r["folhas"][2]["validade"], "Vale por 90 dias, a contar de hoje");
    for f in &r["folhas"].as_array().unwrap()[1..] {
        assert_eq!(
            (&f["farmacia"]["eletronica"], &f["farmacia"]["ate"]),
            (&json!(true), &json!("2027-03-03"))
        );
    }
    let (st, antes) = m.assina(&r, "2468").await;
    assert_eq!((st, digitais(&antes)), (200, vec![json!(true); 4]), "{antes}");

    m.no_dia("2027-03-04").await;
    // A clínica escolheu uma via só. Quando a farmácia só aceita no papel, são duas do mesmo jeito.
    sqlx::query(
        "insert into ajustes (clinica_id, chave, valor) values ($1, 'receita_vias_antibiotico', '1')",
    )
    .bind(m.b.casas[0].id)
    .execute(&m.b.dono)
    .await
    .unwrap();
    // A de ontem continua valendo como saiu.
    let rota = format!("/receitas/{}", antes["id"].as_str().unwrap());
    let (_, velha) = m.pede(Profissional, "GET", &rota, Value::Null).await;
    assert_eq!(
        (digitais(&velha), &velha["folhas"][1]["farmacia"]["eletronica"]),
        (vec![json!(true); 4], &json!(true))
    );

    let r = m.receita(itens()).await;
    for f in &r["folhas"].as_array().unwrap()[1..] {
        assert_eq!(
            (&f["farmacia"]["eletronica"], f["vias"].as_array().map(Vec::len)),
            (&json!(false), Some(2)),
            "{f}"
        );
    }
    // Os mesmos remédios da véspera: o aviso de repetido pede a ciência.
    let cientes: Vec<Value> = r["avisos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| json!({ "id": a["id"], "justificativa": "Troca da receita" }))
        .collect();
    let (st, depois) = m.assina_ciente(&r, "2468", json!(cientes)).await;
    assert_eq!(st, 200, "{depois}");
    assert_eq!(digitais(&depois), [true, false, false, false], "a comum segue com o certificado: {depois}");
    let (st, _, pdf) = m
        .baixa(0, Profissional, &format!("/receitas/{}/papel?folha=1", depois["id"].as_str().unwrap()))
        .await;
    assert!(st == 200 && assinatura::pdf::confere(&pdf).is_none(), "sem assinatura digital, só a linha");

    // No celular do paciente vai a comum, com o recado de levar o papel.
    let nascimento = m.nascimento().await;
    let c = json!({ "assunto": "receita", "assunto_id": depois["id"] });
    let (_, l) = m.pede(Profissional, "POST", "/links", c).await;
    let segredo = l["url"].as_str().unwrap().split_once('#').unwrap().1.to_owned();
    let p = Request::post("/api/v1/p/abrir")
        .header(header::HOST, "lumiar.localhost:8081")
        .header("x-silvea", "1");
    let p = p.header("x-link", &segredo).header(header::CONTENT_TYPE, "application/json");
    let (st, _, b) =
        m.cru(p.body(Body::from(json!({ "nascimento": nascimento }).to_string())).unwrap()).await;
    let v: Value = serde_json::from_slice(&b).unwrap();
    let r = &v["receita"];
    assert_eq!(
        (st.as_u16(), r["pdfs"].as_array().map(Vec::len), &r["no_papel"]),
        (200, Some(1), &json!(true)),
        "{v}"
    );

    // De uma vez só, a lista diz qual ainda pede caneta. Os sete dias de remédio já acabaram.
    m.no_dia("2027-04-20").await;
    let (so_comum, com_retida) = (m.receita(json!([med(2)])).await, m.receita(json!([med(3)])).await);
    let item = |r: &Value| json!({ "tipo": "receita", "id": r["id"], "versao": r["versao"] });
    let c = json!({ "pin": "2468", "itens": [item(&so_comum), item(&com_retida)] });
    let (st, v) = m.pede(Profissional, "POST", "/assinar-lote", c).await;
    assert_eq!(
        (st, &v["itens"][0]["em_papel"], &v["itens"][1]["em_papel"]),
        (200, &Value::Null, &json!(true)),
        "{v}"
    );
}

/// A receita leva o endereço de quem recebe. No animal, o do tutor, com o nome e o CPF dele.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_receita_leva_o_endereco_e_o_tutor(dono: PgPool) {
    let m = mesa(dono).await;
    let (c, tutor) = (&m.b.casas[0], novo_id());
    sqlx::query(
        "insert into pacientes_ficha (clinica_id, paciente_id, rua, numero, cidade, uf, cep) \
         values ($1, $2, 'Rua do Sol', '45', 'Campinas', 'SP', '13010000') \
         on conflict (clinica_id, paciente_id) do update set (rua, numero, cidade, uf, cep) = \
             (excluded.rua, excluded.numero, excluded.cidade, excluded.uf, excluded.cep)",
    )
    .bind(c.id)
    .bind(c.paciente)
    .execute(&m.b.dono)
    .await
    .unwrap();
    let r = m.receita(json!([med(2)])).await;
    let rota = format!("/receitas/{}/papel?folha=0", r["id"].as_str().unwrap());
    let (st, _, pdf) = m.baixa(0, Profissional, &rota).await;
    let t = Mesa::escrito(&pdf);
    assert!(st == 200 && t.contains("Rua do Sol, 45, Campinas SP, CEP 13010-000"), "{t}");
    assert!(!t.contains("Tutor"), "{t}");

    sqlx::query("insert into tutores (clinica_id, id, nome, cpf, endereco) values ($1, $2, 'Otto Lemos', '52998224725', 'Rua das Figueiras, 8')")
        .bind(c.id).bind(tutor).execute(&m.b.dono).await.unwrap();
    sqlx::query(
        "insert into animais (clinica_id, paciente_id, tutor_id, especie, raca, sexo, castrado) \
         values ($1, $2, $3, 'cao', 'poodle', 'femea', true)",
    )
    .bind(c.id)
    .bind(c.paciente)
    .bind(tutor)
    .execute(&m.b.dono)
    .await
    .unwrap();
    let (_, _, pdf) = m.baixa(0, Profissional, &rota).await;
    assert!(!Mesa::escrito(&pdf).contains("Peso"), "sem peso na ficha, a linha não sai");
    sqlx::query(
        "insert into avaliacoes (clinica_id, id, paciente_id, ficha, quando, valores, feita_por) \
         select $1, gen_random_uuid(), $2, 'sinais_animal', '2026-11-03 15:00Z', '{\"peso\": 8.4}', id from usuarios \
         where clinica_id = $1 limit 1",
    )
    .bind(c.id)
    .bind(c.paciente)
    .execute(&m.b.dono)
    .await
    .unwrap();
    let (_, _, pdf) = m.baixa(0, Profissional, &rota).await;
    let t = Mesa::escrito(&pdf);
    for x in [
        "Otto Lemos",
        "529.982.247-25",
        "Rua das Figueiras, 8",
        "cão, poodle",
        "fêmea, castrada",
        "8,4 kg, medido em 03/11/2026",
    ] {
        assert!(t.contains(x), "falta {x}: {t}");
    }
    assert!(!t.contains("Rua do Sol"), "{t}");
}

/// Com certificado, encerrar a evolução assina o registro. Sem ele, sai a linha para a caneta. No paciente errado, o papel
/// assinado deixa de valer, e o que nasceu ali some do link.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn evolucao_encerrada_com_certificado(dono: PgPool) {
    let m = mesa(dono).await;
    let encerra = async || {
        let c = json!({ "paciente_id": m.b.casas[0].paciente });
        let (_, a) = m.pede(Profissional, "POST", "/atendimentos", c).await;
        let rota = format!("/atendimentos/{}", a["id"].as_str().unwrap());
        let c = json!({ "versao": 1, "texto": "Dor lombar há três dias." });
        assert_eq!(m.pede(Profissional, "PUT", &format!("{rota}/rascunho"), c).await.0, 200);
        let (st, v) = m
            .pede(Profissional, "POST", &format!("{rota}/encerrar"), json!({ "versao": 2, "pin": "2468" }))
            .await;
        assert_eq!(st, 200, "{v}");
        (a["id"].clone(), rota, v)
    };
    let (_, rota, v) = encerra().await;
    assert_eq!((&v["digital"], &v["aviso_certificado"]), (&json!(false), &Value::Null), "{v}");
    let (_, _, pdf) = m.baixa(0, Profissional, &format!("{rota}/papel")).await;
    assert!(assinatura::pdf::confere(&pdf).is_none() && Mesa::escrito(&pdf).contains("Dor lombar"));

    m.poe_certificado().await;
    let (id, rota, v) = encerra().await;
    assert_eq!(v["digital"], true, "{v}");
    let papel = format!("{rota}/papel");
    let (st, _, pdf) = m.baixa(0, Profissional, &papel).await;
    assert!(st == 200 && assinatura::pdf::confere(&pdf).is_some(), "assinado de verdade");
    let escrito = Mesa::escrito(&pdf);
    assert!(
        escrito.contains("Dor lombar")
            && escrito.contains("Assinado digitalmente")
            && !escrito.to_lowercase().contains("rascunho"),
        "{escrito}"
    );
    assert_eq!(m.baixa(0, Profissional, &papel).await.2, pdf, "é o mesmo arquivo");
    let (_, s) = m.pede(Profissional, "GET", &format!("{rota}/selo"), Value::Null).await;
    assert_eq!((&s["confere"], s["certificado"]["codigo"].is_string()), (&json!(true), true), "{s}");
    let arquivo = format!("/papeis/{}", s["certificado"]["papel_id"].as_str().unwrap());
    assert_eq!(m.baixa(0, Profissional, &arquivo).await.2, pdf);
    assert_eq!(m.baixa(0, Recepcao, &arquivo).await.0, 403);
    assert_eq!(m.baixa(1, Profissional, &arquivo).await.0, 404);
    let pagina = format!("/c/{}", s["certificado"]["codigo"].as_str().unwrap());
    assert!(m.publico("lumiar", &pagina).await.2.contains("Este papel vale"));

    // Uma receita feita nele, com link para o paciente.
    let c = json!({ "paciente_id": m.b.casas[0].paciente, "atendimento_id": id, "itens": [med(2)] });
    let (st, r) = m.pede(Profissional, "POST", "/receitas", c).await;
    assert_eq!(st, 201, "{r}");
    assert_eq!(m.assina(&r, "2468").await.0, 200);
    let nascimento = m.nascimento().await;
    let (_, l) =
        m.pede(Profissional, "POST", "/links", json!({ "assunto": "receita", "assunto_id": r["id"] })).await;
    let segredo = l["url"].as_str().unwrap().split_once('#').unwrap().1.to_owned();
    let abre = async || {
        let p = Request::builder()
            .method("POST")
            .uri("/api/v1/p/abrir")
            .header(header::HOST, "lumiar.localhost:8081")
            .header("x-silvea", "1")
            .header("x-link", &segredo)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({ "nascimento": nascimento }).to_string()))
            .unwrap();
        m.cru(p).await.0.as_u16()
    };
    assert_eq!(abre().await, 200);

    // O adendo sai num papel novo, que diz qual é o assinado.
    let (_, r) = m
        .pede(
            Profissional,
            "POST",
            &format!("{rota}/adendos"),
            json!({ "texto": "Ligou e está bem.", "pin": "2468" }),
        )
        .await;
    assert!(r["id"].is_string(), "{r}");
    let (_, _, novo) = m.baixa(0, Profissional, &papel).await;
    let escrito = Mesa::escrito(&novo);
    assert!(
        escrito.contains("Ligou e está bem")
            && escrito.contains(s["certificado"]["codigo"].as_str().unwrap()),
        "{escrito}"
    );

    let c = json!({ "versao": 3, "pin": "2468", "motivo": "Era a irmã" });
    let (st, v) = m.pede(Profissional, "POST", &format!("{rota}/engano"), c).await;
    assert_eq!(st, 200, "{v}");
    let (_, _, marcado) = m.baixa(0, Profissional, &papel).await;
    let escrito = Mesa::escrito(&marcado).split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        escrito.contains("Registro feito no paciente errado") && escrito.contains("Era a irmã"),
        "{escrito}"
    );
    assert!(m.publico("lumiar", &pagina).await.2.contains("foi cancelado"));
    assert_ne!(abre().await, 200, "a receita dali não chega a quem não é dela");
}

/// O lote do fim do dia passa pela mesma conferência da folha: remédio no jeito de tomar de outro não sai, e o resto sai.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lote_nao_assina_remedio_no_jeito_de_tomar_de_outro(dono: PgPool) {
    let m = mesa(dono).await;
    let com = |t: &str| {
        let mut i = med(2);
        (i["vezes"], i["instrucao"]) = (json!(3), json!(t));
        json!([i])
    };
    let ruim = m.receita(com("1 comprimido de 8 em 8 horas e amoxicilina 500 mg à noite")).await;
    let duvida = m.receita(com("1 comprimido de 8 em 8 horas, junto com dipirona")).await;
    let boa = m.receita(com("1 comprimido de 8 em 8 horas com água")).await;
    let item = |v: &Value| json!({ "tipo": "receita", "id": v["id"], "versao": 1 });
    let lote = json!({ "pin": "2468", "itens": [item(&ruim), item(&duvida), item(&boa)] });
    let (st, v) = m.pede(Profissional, "POST", "/assinar-lote", lote).await;
    let diz: Vec<_> =
        v["itens"].as_array().unwrap().iter().map(|i| (&i["assinado"], &i["erro"]["codigo"])).collect();
    let (nao, sim) = (json!(false), json!(true));
    assert_eq!(
        (st, diz),
        (
            200,
            vec![(&nao, &json!("remedio_dentro")), (&nao, &json!("aviso_sem_ciencia")), (&sim, &Value::Null)]
        ),
        "{v}"
    );
    assert!(
        v["itens"][0]["erro"]["mensagem"]
            .as_str()
            .unwrap()
            .contains("amoxicilina 500 mg está no jeito de tomar")
    );
    let (_, fila) = m.pede(Profissional, "GET", "/para-assinar", Value::Null).await;
    assert_eq!(fila["itens"].as_array().map(Vec::len), Some(2), "as duas continuam esperando: {fila}");
}

/// A alergia escrita na evolução segura também no lote, e a frase diz qual é e o que fazer.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lote_nao_assina_com_alergia_do_texto_fora_da_ficha(dono: PgPool) {
    let m = mesa(dono).await;
    let paciente = m.b.casas[0].paciente;
    let (_, a) = m.pede(Profissional, "POST", "/atendimentos", json!({ "paciente_id": paciente })).await;
    let rota = format!("/atendimentos/{}", a["id"].as_str().unwrap());
    let texto = json!({ "versao": a["versao"], "texto": "Dor lombar. Refere alergia a dipirona." });
    assert_eq!(m.pede(Profissional, "PUT", &format!("{rota}/rascunho"), texto).await.0, 200);
    let c = json!({ "paciente_id": paciente, "atendimento_id": a["id"], "itens": [med(2)] });
    let (st, r) = m.pede(Profissional, "POST", "/receitas", c).await;
    assert_eq!(st, 201, "{r}");
    let lote = json!({ "pin": "2468", "itens": [{ "tipo": "receita", "id": r["id"], "versao": 1 }] });
    let (_, v) = m.pede(Profissional, "POST", "/assinar-lote", lote.clone()).await;
    let e = &v["itens"][0]["erro"];
    assert_eq!(e["codigo"], "alergia_no_texto", "{v}");
    assert!(e["mensagem"].as_str().unwrap().contains("alergia a Dipirona"), "{v}");
    let (st, _) = m
        .pede(Profissional, "POST", &format!("{rota}/alergias-de-outro"), json!({ "substancia": "Dipirona" }))
        .await;
    assert_eq!(st, 204);
    let (_, v) = m.pede(Profissional, "POST", "/assinar-lote", lote).await;
    assert_eq!(v["itens"][0]["assinado"], true, "{v}");
}

/// O texto diz remédio que não está na receita: a lista mostra o pedaço, e o lote não assina a deste paciente.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lote_mostra_o_pedaco_sem_resposta_e_nao_assina(dono: PgPool) {
    let m = mesa(dono).await;
    let paciente = m.b.casas[0].paciente;
    let (_, a) = m.pede(Profissional, "POST", "/atendimentos", json!({ "paciente_id": paciente })).await;
    let rota = format!("/atendimentos/{}", a["id"].as_str().unwrap());
    let texto =
        json!({ "versao": a["versao"], "texto": "Dor lombar. Prescrevo Zarbinol 20 mg 1 cp à noite." });
    assert_eq!(m.pede(Profissional, "PUT", &format!("{rota}/rascunho"), texto).await.0, 200);
    let c = json!({ "paciente_id": paciente, "atendimento_id": a["id"], "itens": [med(2)] });
    let (st, r) = m.pede(Profissional, "POST", "/receitas", c).await;
    assert_eq!(st, 201, "{r}");
    let fila = async || m.pede(Profissional, "GET", "/para-assinar", Value::Null).await.1;
    let v = fila().await;
    let trecho = v["itens"][0]["faltam"][0].as_str().unwrap_or_default().to_owned();
    assert!(trecho.contains("Zarbinol 20 mg 1 cp à noite"), "{v}");
    let lote = json!({ "pin": "2468", "itens": [{ "tipo": "receita", "id": r["id"], "versao": 1 }] });
    let (_, v) = m.pede(Profissional, "POST", "/assinar-lote", lote.clone()).await;
    assert_eq!(v["itens"][0]["erro"]["codigo"], "trecho_sem_resposta", "{v}");
    let nao = json!({ "trechos": [trecho] });
    assert_eq!(m.pede(Profissional, "POST", &format!("{rota}/trechos"), nao).await.0, 204);
    let v = fila().await;
    assert!(v["itens"][0]["faltam"].as_array().is_none_or(Vec::is_empty), "{v}");
    let (_, v) = m.pede(Profissional, "POST", "/assinar-lote", lote).await;
    assert_eq!(v["itens"][0]["assinado"], true, "{v}");
}

/// O texto mudou depois que o remédio foi para a receita: o lote também segura, até alguém escolher qual vale.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lote_nao_assina_a_receita_que_o_texto_nao_diz_mais(dono: PgPool) {
    let m = mesa(dono).await;
    let paciente = m.b.casas[0].paciente;
    let (_, a) = m.pede(Profissional, "POST", "/atendimentos", json!({ "paciente_id": paciente })).await;
    let rota = format!("/atendimentos/{}/rascunho", a["id"].as_str().unwrap());
    let frase = "Receito paracetamol 500 mg 1 comprimido de 8/8h por 3 dias";
    let (_, v) = m
        .pede(Profissional, "PUT", &rota, json!({ "versao": a["versao"], "texto": format!("{frase}.") }))
        .await;
    let item = json!({ "medicamento_id": med(2)["medicamento_id"], "nome": "Paracetamol 500 mg", "jeito": "texto",
        "instrucao": "1 comprimido de 8/8h por 3 dias", "trecho": frase });
    let c = json!({ "paciente_id": paciente, "atendimento_id": a["id"], "itens": [item] });
    let (st, r) = m.pede(Profissional, "POST", "/receitas", c).await;
    assert_eq!(st, 201, "{r}");
    let novo = json!({ "versao": v["versao"], "texto": "Não vou receitar paracetamol." });
    assert_eq!(m.pede(Profissional, "PUT", &rota, novo).await.0, 200);
    let lote = json!({ "pin": "2468", "itens": [{ "tipo": "receita", "id": r["id"], "versao": 1 }] });
    let (_, v) = m.pede(Profissional, "POST", "/assinar-lote", lote).await;
    assert_eq!(
        (&v["itens"][0]["assinado"], &v["itens"][0]["erro"]["codigo"]),
        (&json!(false), &json!("receita_mudou")),
        "{v}"
    );
}

/// O que ficou em rascunho num registro do paciente errado leva o nome da pessoa errada: não se assina por nenhum caminho.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn rascunho_do_paciente_errado_nao_se_assina(dono: PgPool) {
    let m = mesa(dono).await;
    let paciente = m.b.casas[0].paciente;
    let (st, a) = m.pede(Profissional, "POST", "/atendimentos", json!({ "paciente_id": paciente })).await;
    assert_eq!(st, 201, "{a}");
    let rota = format!("/atendimentos/{}", a["id"].as_str().unwrap());
    let texto = json!({ "versao": a["versao"], "texto": "Dor lombar." });
    let (_, v) = m.pede(Profissional, "PUT", &format!("{rota}/rascunho"), texto).await;
    let c = json!({ "paciente_id": paciente, "atendimento_id": a["id"], "itens": [med(2)] });
    let (st, r) = m.pede(Profissional, "POST", "/receitas", c).await;
    assert_eq!(st, 201, "{r}");
    let (_, l) = m.pede(Profissional, "GET", "/documentos/modelos", Value::Null).await;
    let modelo = l["itens"].as_array().unwrap().iter().find(|m| m["tipo"] == "atestado").unwrap();
    let campos =
        json!({ "hora de chegada": "09:00", "hora de saída": "09:40", "dias de afastamento": "dois dias" });
    let c = json!({ "paciente_id": paciente, "atendimento_id": a["id"], "modelo_id": modelo["id"], "campos": campos });
    let (st, d) = m.pede(Profissional, "POST", "/documentos", c).await;
    assert_eq!(st, 201, "{d}");
    let (st, e) = m
        .pede(
            Profissional,
            "POST",
            &format!("{rota}/encerrar"),
            json!({ "versao": v["versao"], "pin": "2468" }),
        )
        .await;
    assert_eq!(st, 200, "{e}");
    let c = json!({ "versao": e["versao"], "pin": "2468", "motivo": "Era a irmã" });
    let (st, v) = m.pede(Profissional, "POST", &format!("{rota}/engano"), c).await;
    assert_eq!(st, 200, "{v}");

    let (st, v) = m.assina(&r, "2468").await;
    assert_eq!((st, &v["erro"]["codigo"]), (409, &json!("paciente_errado")), "{v}");
    let emitir = format!("/documentos/{}/emitir", d["id"].as_str().unwrap());
    let (st, v) = m.pede(Profissional, "POST", &emitir, json!({ "versao": 1, "pin": "2468" })).await;
    assert_eq!((st, &v["erro"]["codigo"]), (409, &json!("paciente_errado")), "{v}");
    let itens =
        [("receita", &r), ("documento", &d)].map(|(t, v)| json!({ "tipo": t, "id": v["id"], "versao": 1 }));
    let (st, v) =
        m.pede(Profissional, "POST", "/assinar-lote", json!({ "pin": "2468", "itens": itens })).await;
    assert_eq!(st, 200, "{v}");
    for i in v["itens"].as_array().unwrap() {
        assert_eq!((&i["assinado"], &i["erro"]["codigo"]), (&json!(false), &json!("paciente_errado")), "{v}");
    }
    let (_, fila) = m.pede(Profissional, "GET", "/para-assinar", Value::Null).await;
    assert_eq!(fila["itens"], json!([]), "não fica esperando o que não se assina");
}

/// Cancelado não sai em PDF limpo pela rota da folha. O arquivo de quando valia continua em `/papeis/{id}`.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cancelado_nao_sai_em_papel_limpo(dono: PgPool) {
    let m = mesa(dono).await;
    let (_, l) = m.pede(Profissional, "GET", "/documentos/modelos", Value::Null).await;
    let modelo = l["itens"].as_array().unwrap().iter().find(|m| m["tipo"] == "atestado").unwrap();
    let campos =
        json!({ "hora de chegada": "09:00", "hora de saída": "09:40", "dias de afastamento": "dois dias" });
    let c = json!({ "paciente_id": m.b.casas[0].paciente, "modelo_id": modelo["id"], "campos": campos });
    let (_, d) = m.pede(Profissional, "POST", "/documentos", c).await;
    let r = m.receita(json!([med(2)])).await;
    assert_eq!(m.assina(&r, "2468").await.0, 200);
    let [rd, rr] =
        [("documentos", &d), ("receitas", &r)].map(|(t, v)| format!("/{t}/{}", v["id"].as_str().unwrap()));
    assert_eq!(
        m.pede(Profissional, "POST", &format!("{rd}/emitir"), json!({ "versao": 1, "pin": "2468" })).await.0,
        200
    );
    for (rota, codigo) in [(rd, "cancelado"), (rr, "cancelada")] {
        let (_, v) = m.pede(Profissional, "GET", &rota, Value::Null).await;
        let papel = format!("{rota}/papel");
        assert_eq!(m.baixa(0, Profissional, &papel).await.0, 200);
        let c = json!({ "versao": v["versao"], "pin": "2468", "motivo": "Troquei a dose" });
        assert_eq!(m.pede(Profissional, "POST", &format!("{rota}/cancelar"), c).await.0, 200);
        let (st, v) = m.pede(Profissional, "GET", &papel, Value::Null).await;
        assert_eq!((st, &v["erro"]["codigo"]), (409, &json!(codigo)), "{rota}");
    }
}

/// O lote passa pela mesma conferência da folha: alergia escrita num texto antigo e fora da ficha não assina em bloco.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lote_nao_assina_com_alergia_escrita_fora_da_ficha(dono: PgPool) {
    let m = mesa(dono).await;
    let paciente = m.b.casas[0].paciente;
    let (_, a) = m.pede(Profissional, "POST", "/atendimentos", json!({ "paciente_id": paciente })).await;
    let id = a["id"].as_str().unwrap().to_owned();
    let texto = "Dor de garganta. Refere alergia a dipirona.";
    let c = json!({ "versao": 1, "texto": texto });
    assert_eq!(m.pede(Profissional, "PUT", &format!("/atendimentos/{id}/rascunho"), c).await.0, 200);
    let c = json!({ "versao": 2, "pin": "2468" });
    let (st, v) = m.pede(Profissional, "POST", &format!("/atendimentos/{id}/encerrar"), c).await;
    assert_eq!(st, 200, "{v}");

    let r = m.receita(json!([med(2)])).await;
    let lote =
        json!({ "pin": "2468", "itens": [{ "tipo": "receita", "id": r["id"], "versao": r["versao"] }] });
    let (st, v) = m.pede(Profissional, "POST", "/assinar-lote", lote.clone()).await;
    assert_eq!((st, &v["itens"][0]["assinado"]), (200, &json!(false)), "{v}");
    assert_eq!(v["itens"][0]["erro"]["codigo"], "alergia_no_texto", "{v}");

    let c = json!({ "substancia": "Dipirona" });
    assert_eq!(m.pede(Profissional, "POST", &format!("/pacientes/{paciente}/alergias"), c).await.0, 201);
    let (st, v) = m.pede(Profissional, "POST", "/assinar-lote", lote).await;
    assert_eq!((st, &v["itens"][0]["assinado"]), (200, &json!(true)), "{v}");
}
