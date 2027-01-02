//! Assinar com o certificado que mora no prestador da pessoa: da escolha na tela ao papel conferido, e tudo o que pode dar
//! errado no meio. O prestador é de mentira e segue o DOC-ICP-17.01 à risca.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{collections::HashMap, process::Command, time::Duration};

use apoio::{Banca, PIN};
use assinatura::{
    teste,
    teste_prestador::{CLIENTE, Prestador, SEGREDO, sobe},
};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, header},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use nucleo::{App, Cargo, novo_id};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tower::ServiceExt;

use Cargo::{Gerencia, Profissional};

const VOLTA: &str = "http://localhost:8081/api/v1/nuvem/volta";

struct Mesa {
    b: Banca,
    p: Prestador,
    rotas: Router,
}

/// Uma clínica com o módulo, um prestador ligado e a médica com o CPF do certificado.
async fn mesa_com(dono: PgPool, qual: &str) -> Mesa {
    teste::cadeia();
    let mut guardada = None;
    let b = Banca::nova_com(dono, |app: App| {
        let api: Router<App> = Router::new()
            .merge(identidade::rotas())
            .merge(clinico::rotas())
            .merge(documentos::rotas())
            .merge(assinatura::rotas());
        // Com a fila e o prazo de verdade: é neles que esperar outra empresa esbarra.
        let r = Router::new()
            .nest("/api/v1", api)
            .merge(assinatura::rotas_publicas())
            .layer(axum::middleware::from_fn_with_state(app.clone(), nucleo::limites::admite))
            .with_state(app);
        guardada = Some(r.clone());
        r
    })
    .await;
    sqlx::query(
        "insert into medicamentos (id, nome, busca, unidade, tipo, substancias) \
         select ('00000000-0000-0000-0000-0000000000' || n)::uuid, 'Remédio ' || n, 'r', 'comprimido', 'simples', array['substancia' || n] \
         from generate_series(10, 30) n",
    )
        .execute(&b.dono)
        .await
        .unwrap();
    for casa in &b.casas {
        b.recurso(casa.id, "certificado_nuvem", "ligado").await;
        sqlx::query(
            "insert into profissionais_ficha (clinica_id, profissional_id, cpf) values ($1, $2, $3) \
             on conflict (clinica_id, profissional_id) do update set cpf = excluded.cpf",
        )
        .bind(casa.id)
        .bind(casa.profissional)
        .bind(teste::CPF)
        .execute(&b.dono)
        .await
        .unwrap();
    }
    let p = sobe(VOLTA).await;
    let m = Mesa { b, p, rotas: guardada.unwrap() };
    m.liga(qual).await;
    m
}

async fn mesa(dono: PgPool) -> Mesa {
    mesa_com(dono, "safeid").await
}

fn campos(vai: &str) -> HashMap<String, String> {
    let u: nucleo::saida::Url = vai.parse().unwrap();
    u.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect()
}

/// O mesmo endereço com um campo trocado.
fn troca(vai: &str, campo: &str, valor: &str) -> String {
    let mut u: nucleo::saida::Url = vai.parse().unwrap();
    let l: Vec<(String, String)> = u.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
    u.query_pairs_mut().clear();
    for (k, v) in l {
        u.query_pairs_mut().append_pair(&k, if k == campo { valor } else { &v });
    }
    u.into()
}

struct Veio {
    st: u16,
    h: HeaderMap,
    corpo: Vec<u8>,
}
impl Veio {
    fn texto(&self) -> String {
        String::from_utf8_lossy(&self.corpo).into_owned()
    }
    fn para(&self) -> String {
        self.h[header::LOCATION].to_str().unwrap().to_owned()
    }
}

impl Mesa {
    /// Como o painel da Silvea guarda a credencial.
    async fn liga(&self, qual: &str) {
        let fechado =
            self.b.app.cofre().unwrap().fecha(&format!("provedor/nuvem-{qual}"), SEGREDO.as_bytes()).unwrap();
        sqlx::query("insert into plataforma_provedores (id, ligado, campos, segredo, final) values ($1, true, $2, $3, '9Z8Y')")
            .bind(format!("nuvem-{qual}"))
            .bind(json!({ "cliente": CLIENTE, "endereco": self.p.base }))
            .bind(fechado)
            .execute(&self.b.dono)
            .await
            .unwrap();
    }

    async fn na(&self, casa: usize, c: Cargo, metodo: &str, rota: &str, corpo: Value) -> (u16, Value) {
        let corpo = (!corpo.is_null()).then_some(corpo);
        let (st, v) = self.b.pede(casa, c, metodo, &format!("/api/v1{rota}"), corpo).await;
        (st.as_u16(), v)
    }
    async fn pede(&self, metodo: &str, rota: &str, corpo: Value) -> (u16, Value) {
        self.na(0, Profissional, metodo, rota, corpo).await
    }

    /// Como o navegador abre um endereço. Com a sessão, só na clínica dela.
    async fn abre(&self, url: &str, token: Option<&str>) -> Veio {
        let u: nucleo::saida::Url = url.parse().unwrap();
        let onde = format!("{}?{}", u.path(), u.query().unwrap_or_default());
        let host = format!("{}:{}", u.host_str().unwrap(), u.port().unwrap_or(80));
        let mut p = Request::get(onde).header(header::HOST, host);
        if let Some(t) = token {
            p = p.header(header::COOKIE, format!("silvea_sessao={t}"));
        }
        let r = self.rotas.clone().oneshot(p.body(Body::empty()).unwrap()).await.unwrap();
        let (c, b) = r.into_parts();
        Veio { st: c.status.as_u16(), h: c.headers, corpo: to_bytes(b, 20 << 20).await.unwrap().to_vec() }
    }

    fn token(&self, casa: usize, c: Cargo) -> &str {
        &self.b.casas[casa].pessoas[&c].token
    }

    async fn comeca(&self, horas: i16) -> String {
        let (st, v) =
            self.pede("POST", "/eu/nuvem", json!({ "prestador": self.qual().await, "horas": horas })).await;
        assert_eq!(st, 200, "{v}");
        v["vai"].as_str().unwrap().to_owned()
    }
    async fn qual(&self) -> String {
        let (_, v) = self.pede("GET", "/eu/nuvem", Value::Null).await;
        v["prestadores"][0]["id"].as_str().unwrap().to_owned()
    }

    /// Do prestador até a página da clínica, passando pelo endereço único.
    async fn volta(&self, url: &str, token: Option<&str>) -> Veio {
        let r = self.abre(url, None).await;
        assert_eq!(r.st, 303, "{}", r.texto());
        self.abre(&r.para(), token).await
    }

    /// Escolhe, autoriza no celular e volta.
    async fn autoriza(&self, horas: i16) -> Veio {
        let vai = self.comeca(horas).await;
        let volta = self.p.no_celular(&vai, true).unwrap();
        self.volta(&volta, Some(self.token(0, Profissional))).await
    }

    async fn estado(&self) -> String {
        let (st, v) = self.pede("GET", "/eu/nuvem", Value::Null).await;
        assert_eq!(st, 200, "{v}");
        v["estado"].as_str().unwrap().to_owned()
    }

    async fn receita(&self) -> Value {
        let itens = json!([{ "medicamento_id": format!("00000000-0000-0000-0000-0000000000{}", 10 + self.quantos("receitas").await), "nome": "", "unidade": "", "dose": 1, "vezes": 2, "dias": 7, "quantidade": 14, "instrucao": "" }]);
        let (st, r) = self
            .pede("POST", "/receitas", json!({ "paciente_id": self.b.casas[0].paciente, "itens": itens }))
            .await;
        assert_eq!(st, 201, "{r}");
        r
    }
    async fn assina(&self, r: &Value) -> (u16, Value) {
        let c = json!({ "versao": r["versao"], "pin": PIN, "cientes": [] });
        self.pede("POST", &format!("/receitas/{}/assinar", r["id"].as_str().unwrap()), c).await
    }

    async fn quantos(&self, o_que: &'static str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!("select count(*) from {o_que}")))
            .fetch_one(&self.b.dono)
            .await
            .unwrap()
    }

    /// Não assinou, disse por quê, e a receita continua inteira esperando.
    async fn nada_saiu(&self, r: &Value, foi: (u16, Value), codigo: &str) {
        assert_eq!((foi.0, foi.1["erro"]["codigo"].as_str()), (409, Some(codigo)), "{}", foi.1);
        let t = foi.1["erro"]["mensagem"].as_str().unwrap();
        assert!(t.contains("Nada foi assinado") && t.contains("papel"), "{t}");
        let (_, v) = self.pede("GET", &format!("/receitas/{}", r["id"].as_str().unwrap()), Value::Null).await;
        assert_eq!((&v["situacao"], &v["versao"]), (&json!("rascunho"), &r["versao"]), "{v}");
        assert_eq!(self.quantos("papeis").await, 0);
    }
}

/// O mesmo olhar de fora que confere o A1: o resumo, a cadeia e a assinatura, pelo openssl.
fn de_fora_confere(pdf: &[u8]) {
    let f = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{}.pdf", novo_id()));
    std::fs::write(&f, pdf).unwrap();
    let s = Command::new("pdfsig").arg("-nocert").arg(&f).output();
    std::fs::remove_file(&f).unwrap();
    let t = String::from_utf8_lossy(&s.unwrap().stdout).into_owned();
    assert!(t.contains("Signature is Valid"), "{t}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn autoriza_uma_vez_e_assina_so_com_o_pin(dono: PgPool) {
    let m = mesa(dono).await;
    let (_, v) = m.pede("GET", "/eu/nuvem", Value::Null).await;
    assert_eq!(
        (&v["estado"], &v["horas"], &v["certificado"]),
        (&json!("nenhuma"), &json!([1, 4, 12]), &Value::Null)
    );
    assert_eq!(v["prestadores"].as_array().unwrap().len(), 1, "só o que tem credencial: {v}");

    let vai = m.comeca(4).await;
    let q = campos(&vai);
    assert_eq!(
        (q["redirect_uri"].as_str(), q["lifetime"].as_str(), q["login_hint"].as_str()),
        (VOLTA, "14400", teste::CPF)
    );
    assert!(!q["code_challenge"].is_empty() && !vai.contains(SEGREDO));
    assert_eq!(m.estado().await, "pedida");
    let r = m.volta(&m.p.no_celular(&vai, true).unwrap(), Some(m.token(0, Profissional))).await;
    assert_eq!(r.st, 200, "{}", r.texto());
    assert!(r.texto().contains("Cada papel ainda pede o seu PIN"), "{}", r.texto());
    assert_eq!(
        (r.h[header::CACHE_CONTROL].to_str().unwrap(), r.h[header::REFERRER_POLICY].to_str().unwrap()),
        ("no-store", "no-referrer")
    );
    let (_, v) = m.pede("GET", "/eu/nuvem", Value::Null).await;
    assert_eq!(
        (&v["estado"], &v["certificado"]["titular"], &v["certificado"]["documento"]),
        (&json!("viva"), &json!("MARINA FALCÃO"), &json!("***.444.777-**")),
        "{v}"
    );

    // Três papéis, uma autorização só.
    for n in 1..=3 {
        let r = m.receita().await;
        let c = json!({ "versao": r["versao"], "pin": "9999", "cientes": [] });
        let rota = format!("/receitas/{}", r["id"].as_str().unwrap());
        assert_eq!(m.pede("POST", &format!("{rota}/assinar"), c).await.0, 422, "sem o PIN certo não assina");
        let (st, v) = m.assina(&r).await;
        assert_eq!((st, &v["folhas"][0]["papel"]["digital"]), (200, &json!(true)), "{v}");
        let papel = format!(
            "http://lumiar.localhost:8081/api/v1/papeis/{}",
            v["folhas"][0]["papel"]["id"].as_str().unwrap()
        );
        let pdf = m.abre(&papel, Some(m.token(0, Profissional))).await;
        assert_eq!(pdf.st, 200);
        assert!(assinatura::pdf::confere(&pdf.corpo).is_some(), "o nosso verificador aceita");
        de_fora_confere(&pdf.corpo);
        assert_eq!(m.p.chegou("/signature").len(), n);
        assert_eq!(
            m.abre(&papel.replace("lumiar", m.b.casas[1].slug), Some(m.token(1, Profissional))).await.st,
            404
        );
    }

    // O que saiu daqui: 32 bytes de resumo e um código. Nem nome, nem remédio, nem título, nem o papel.
    for p in m.p.chegou("/signature") {
        let (_, corpo) = p.split_once("/signature ").unwrap();
        let v: Value = serde_json::from_str(corpo).unwrap();
        assert_eq!(v["hashes"].as_array().unwrap().len(), 1);
        assert_eq!(STANDARD.decode(v["hashes"][0]["hash"].as_str().unwrap()).unwrap().len(), 32);
        let rotulo = v["hashes"][0]["alias"].as_str().unwrap();
        assert!(rotulo.starts_with("Silvea ") && rotulo.len() == 15, "{rotulo}");
        assert!(corpo.len() < 400, "{corpo}");
    }
    let paciente: String = sqlx::query_scalar("select nome from pacientes where id = $1")
        .bind(m.b.casas[0].paciente)
        .fetch_one(&m.b.dono)
        .await
        .unwrap();
    for p in &m.p.d.lock().unwrap().pedidos {
        assert!(!p.contains(&paciente) && !p.contains("Remédio") && !p.contains("%PDF"), "{p}");
    }
    // O passe fica fechado no banco, e o histórico conta quem autorizou.
    let passe: Vec<u8> =
        sqlx::query_scalar("select passe from assinatura_nuvem").fetch_one(&m.b.dono).await.unwrap();
    assert!(!String::from_utf8_lossy(&passe).contains("passe-"));
    assert_eq!(m.quantos("auditoria where acao = 'autorizou_nuvem'").await, 1);
    let usado: bool =
        sqlx::query_scalar("select usado_em is not null and ultimo_erro is null from plataforma_provedores")
            .fetch_one(&m.b.dono)
            .await
            .unwrap();
    assert!(usado);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_evolucao_e_o_documento_tambem_saem_assinados(dono: PgPool) {
    let m = mesa_com(dono, "birdid").await;
    m.p.jeito(|j| j.como_birdid = true);
    let r = m.autoriza(1).await;
    assert_eq!(r.st, 200, "{}", r.texto());
    let (st, a) = m.pede("POST", "/atendimentos", json!({ "paciente_id": m.b.casas[0].paciente })).await;
    assert_eq!(st, 201, "{a}");
    let rota = format!("/atendimentos/{}", a["id"].as_str().unwrap());
    let (st, a) = m
        .pede(
            "PUT",
            &format!("{rota}/rascunho"),
            json!({ "versao": a["versao"], "texto": "Retorno, sem queixas." }),
        )
        .await;
    assert_eq!(st, 200, "{a}");
    let fecha = json!({ "versao": a["versao"], "pin": PIN });
    // Prestador fora do ar: o texto fica, e a consulta continua aberta.
    m.p.jeito(|j| _ = j.quebra.insert("/signature", (503, "manutenção")));
    let (st, v) = m.pede("POST", &format!("{rota}/encerrar"), fecha.clone()).await;
    assert_eq!((st, v["erro"]["codigo"].as_str()), (409, Some("nuvem_fora")), "{v}");
    let (_, v) = m.pede("GET", &rota, Value::Null).await;
    assert!(v["encerrado_em"].is_null() && v.to_string().contains("sem queixas"), "{v}");
    m.p.jeito(|j| j.quebra.clear());
    let (st, v) = m.pede("POST", &format!("{rota}/encerrar"), fecha).await;
    assert_eq!(st, 200, "{v}");
    let pdf: Vec<u8> = sqlx::query_scalar("select b.bytes from papeis p join papel_bytes b on b.papel_id = p.id where p.certificado_id is not null")
        .fetch_one(&m.b.dono)
        .await
        .unwrap_or_default();
    assert!(assinatura::pdf::confere(&pdf).is_some(), "a evolução saiu assinada: {v}");
    de_fora_confere(&pdf);

    let (_, l) = m.pede("GET", "/documentos/modelos", Value::Null).await;
    let modelo =
        l["itens"].as_array().unwrap().iter().find(|m| m["tipo"] == "atestado").unwrap()["id"].clone();
    let campos =
        json!({ "hora de chegada": "09:00", "hora de saída": "09:40", "dias de afastamento": "dois dias" });
    let (st, d) = m
        .pede(
            "POST",
            "/documentos",
            json!({ "paciente_id": m.b.casas[0].paciente, "modelo_id": modelo, "campos": campos }),
        )
        .await;
    assert_eq!(st, 201, "{d}");
    let (st, d) = m
        .pede(
            "POST",
            &format!("/documentos/{}/emitir", d["id"].as_str().unwrap()),
            json!({ "versao": 1, "pin": PIN }),
        )
        .await;
    assert_eq!((st, &d["papel"]["digital"]), (200, &json!(true)), "{d}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn prestador_fora_recusa_ou_demora_e_nada_sai_pela_metade(dono: PgPool) {
    let m = mesa(dono).await;
    assert_eq!(m.autoriza(4).await.st, 200);
    let r = m.receita().await;
    for (quebra, codigo) in [
        ((503, "{}"), "nuvem_fora"),
        ((500, "<html>"), "nuvem_fora"),
        ((400, "{\"error\":\"invalid_request\"}"), "nuvem_nao_confere"),
        ((200, "<html>manutenção</html>"), "nuvem_nao_confere"),
        ((200, "{\"signatures\":[]}"), "nuvem_nao_confere"),
    ] {
        m.p.jeito(|j| _ = j.quebra.insert("/signature", quebra));
        m.nada_saiu(&r, m.assina(&r).await, codigo).await;
    }
    m.p.jeito(|j| {
        j.quebra.clear();
        j.preso = Some("/signature");
    });
    m.nada_saiu(&r, m.assina(&r).await, "nuvem_fora").await;
    let porque: Option<String> = sqlx::query_scalar("select ultimo_erro from plataforma_provedores")
        .fetch_one(&m.b.dono)
        .await
        .unwrap();
    assert_eq!(porque.as_deref(), Some("demorou demais para responder"), "o painel fica sabendo");

    // Voltou: a mesma receita, com a mesma autorização.
    m.p.jeito(|j| j.preso = None);
    assert_eq!(m.assina(&r).await.0, 200);
}

/// Enquanto o prestador não responde, nada daqui fica preso: nem conexão do banco, nem a vez da clínica. E o painel sabe da
/// demora mesmo quando a pessoa desiste no meio.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn esperar_o_prestador_nao_segura_nada(dono: PgPool) {
    let m = mesa(dono).await;
    assert_eq!(m.autoriza(4).await.st, 200);
    let r = m.receita().await;
    let vagas = m.b.app.limites.livres();
    m.p.jeito(|j| j.preso = Some("/signature"));
    let desiste = tokio::time::timeout(Duration::from_secs(4), async {
        let olha = async {
            while m.p.chegou("/signature").is_empty() {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
            let banco = &m.b.app.banco;
            assert_eq!(
                (banco.num_idle(), m.b.app.limites.livres()),
                (banco.size() as usize, vagas),
                "conexão ou vaga presa enquanto espera"
            );
        };
        tokio::join!(m.assina(&r), olha)
    });
    assert!(desiste.await.is_err(), "era para ter desistido antes da resposta");
    let mut porque = None;
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        porque = sqlx::query_scalar::<_, Option<String>>("select ultimo_erro from plataforma_provedores")
            .fetch_one(&m.b.dono)
            .await
            .unwrap();
        if porque.is_some() {
            break;
        }
    }
    assert_eq!(porque.as_deref(), Some("demorou demais para responder"), "o painel fica sabendo");
    assert_eq!(m.quantos("papeis").await, 0);
}

/// O site da emissora não responde: a recusa diz que não deu para conferir, e não que o sistema está cheio.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lista_de_revogados_que_nao_responde_tem_a_frase_certa(dono: PgPool) {
    let m = mesa(dono).await;
    m.p.jeito(|j| j.certificado = "lista_lenta");
    let r = m.autoriza(1).await;
    assert!(r.st == 409 && r.texto().contains("Não deu para conferir"), "{} {}", r.st, r.texto());
    assert_eq!(m.estado().await, "nenhuma");
}

impl Mesa {
    async fn lote(&self, l: &[Value]) -> Vec<Value> {
        let itens: Vec<Value> =
            l.iter().map(|r| json!({ "tipo": "receita", "id": r["id"], "versao": r["versao"] })).collect();
        let (st, v) = self.pede("POST", "/assinar-lote", json!({ "pin": PIN, "itens": itens })).await;
        assert_eq!(st, 200, "{v}");
        v["itens"].as_array().unwrap().clone()
    }
}

/// Lote que não cabe num pedido sai em partes: a resposta diz quais já foram e quais faltam, e pedir o resto não repete.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_lote_anda_por_partes(dono: PgPool) {
    let m = mesa(dono).await;
    m.b.recurso(m.b.casas[0].id, "assinar_lote", "ligado").await;
    assert_eq!(m.autoriza(4).await.st, 200);
    let mut l = vec![];
    for _ in 0..5 {
        l.push(m.receita().await);
    }
    m.p.jeito(|j| j.demora = Duration::from_secs(3));
    let foi = m.lote(&l).await;
    assert_eq!(foi.len(), 5, "cada um tem resposta");
    let saiu = foi.iter().filter(|i| i["assinado"] == true).count();
    assert!((1..5).contains(&saiu), "{foi:?}");
    assert!(foi[saiu..].iter().all(|i| i["erro"]["codigo"] == "falta"), "{foi:?}");
    assert_eq!(m.quantos("receitas where situacao = 'assinada'").await, i64::try_from(saiu).unwrap());

    m.p.jeito(|j| j.demora = Duration::ZERO);
    assert!(m.lote(&l[saiu..]).await.iter().all(|i| i["assinado"] == true));
    assert_eq!((m.p.chegou("/signature").len(), m.quantos("papeis").await), (5, 5), "nenhum duas vezes");
}

/// O prestador caiu no primeiro: os outros dizem o mesmo motivo na hora, sem trinta esperas e sem `falta`, que faria a
/// tela insistir.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_lote_para_quando_o_prestador_nao_responde(dono: PgPool) {
    let m = mesa(dono).await;
    m.b.recurso(m.b.casas[0].id, "assinar_lote", "ligado").await;
    assert_eq!(m.autoriza(4).await.st, 200);
    let l = [m.receita().await, m.receita().await, m.receita().await];
    m.p.jeito(|j| j.preso = Some("/signature"));
    let foi = m.lote(&l).await;
    assert!(foi.iter().all(|i| i["erro"]["codigo"] == "nuvem_fora"), "{foi:?}");
    assert_eq!((m.p.chegou("/signature").len(), m.quantos("papeis").await), (1, 0));
}

/// Clínica só para leitura: dar poder de assinar, não. Tirar de si, sempre.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_para_leitura_ainda_sai_da_nuvem(dono: PgPool) {
    let m = mesa(dono).await;
    for (corpo, acaba) in [(json!({}), "parou_nuvem"), (json!({ "esquece": true }), "tirou_certificado")] {
        assert_eq!(m.autoriza(4).await.st, 200);
        m.suspende(true).await;
        let pede = json!({ "prestador": "safeid", "horas": 1 });
        let (st, v) = m.pede("POST", "/eu/nuvem", pede).await;
        assert_eq!((st, v["erro"]["codigo"].as_str()), (409, Some("clinica_suspensa")), "{v}");
        assert_eq!(m.pede("POST", "/eu/nuvem/papel", json!({})).await.0, 409);
        let (st, v) = m.pede("DELETE", "/eu/nuvem", corpo).await;
        assert_eq!((st, &v["estado"]), (200, &json!("nenhuma")), "{v}");
        assert_eq!(m.quantos("assinatura_nuvem").await, 0);
        let n: i64 = sqlx::query_scalar("select count(*) from auditoria where acao = $1")
            .bind(acaba)
            .fetch_one(&m.b.dono)
            .await
            .unwrap();
        assert_eq!(n, 1);
        m.suspende(false).await;
    }
    assert_eq!(m.quantos("certificados where retirado_em is null").await, 0);
}

impl Mesa {
    async fn suspende(&self, sim: bool) {
        sqlx::query("update clinicas set suspensa = $1").bind(sim).execute(&self.b.dono).await.unwrap();
        // A casa fica guardada por pouco tempo na memória do servidor.
        for c in &self.b.casas {
            self.b.app.esquece(c.id).await;
        }
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn resposta_adulterada_nao_vira_papel(dono: PgPool) {
    let m = mesa(dono).await;
    assert_eq!(m.autoriza(4).await.st, 200);
    let r = m.receita().await;
    let adulteras: [fn(&mut Value); 4] = [
        |v| {
            let mut b = STANDARD.decode(v["signatures"][0]["raw_signature"].as_str().unwrap()).unwrap();
            b[40] ^= 1;
            v["signatures"][0]["raw_signature"] = json!(STANDARD.encode(b));
        },
        |v| v["signatures"][0]["raw_signature"] = json!("não é base64"),
        |v| v["signatures"][0]["id"] = json!("7"),
        |v| {
            let outra = v["signatures"][0].clone();
            v["signatures"].as_array_mut().unwrap().push(outra);
        },
    ];
    for f in adulteras {
        m.p.jeito(|j| j.adultera = Some(f));
        m.nada_saiu(&r, m.assina(&r).await, "nuvem_nao_confere").await;
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_serve_o_certificado_da_propria_pessoa_em_dia(dono: PgPool) {
    let m = mesa(dono).await;
    for (certificado, diz) in [
        ("outro", "não é o do seu cadastro"),
        ("empresa", "não é o do seu cadastro"),
        ("vencido", "venc"),
        ("de_fora", "ICP-Brasil"),
        ("revogado", "cancelado por quem o emitiu"),
        ("sem_lista", "Não deu para conferir"),
        ("lista_velha", "Não deu para conferir"),
        ("lista_falsa", "Não deu para conferir"),
        // Quem emitiu também é conferido, com a lista de quem está acima.
        ("de_cancelada", "Quem emitiu este certificado perdeu a autorização"),
        ("de_sem_lista", "Não deu para conferir"),
    ] {
        m.p.jeito(|j| j.certificado = certificado);
        let r = m.autoriza(1).await;
        assert!(r.st == 409 && r.texto().contains(diz), "{certificado}: {} {}", r.st, r.texto());
        assert_eq!(m.estado().await, "nenhuma", "{certificado}");
    }
    // O passe diz que é de outra pessoa, ou não serve para assinar.
    m.p.jeito(|j| {
        j.certificado = "certo";
        j.cpf = json!(teste::OUTRO_CPF);
    });
    let r = m.autoriza(1).await;
    assert!(r.st == 409 && r.texto().contains("não é o do seu cadastro"), "{}", r.texto());
    m.p.jeito(|j| {
        j.cpf = json!(teste::CPF);
        j.escopo = Some("authentication_session");
    });
    assert_eq!(m.autoriza(1).await.st, 409);
    assert_eq!(m.quantos("certificados").await, 0, "nada ficou guardado");

    // Autorizou com o certo, e o cadastro mudou de CPF depois: para de assinar.
    m.p.jeito(|j| j.escopo = None);
    assert_eq!(m.autoriza(1).await.st, 200);
    let r = m.receita().await;
    sqlx::query("update profissionais_ficha set cpf = $1")
        .bind(teste::OUTRO_CPF)
        .execute(&m.b.dono)
        .await
        .unwrap();
    assert_eq!(m.assina(&r).await.1["erro"]["codigo"], "outra_pessoa");
    assert_eq!(m.quantos("papeis").await, 0);
    // Sem CPF no cadastro não há como saber de quem é.
    sqlx::query("update profissionais_ficha set cpf = null").execute(&m.b.dono).await.unwrap();
    let (st, v) = m.pede("POST", "/eu/nuvem", json!({ "prestador": "safeid", "horas": 1 })).await;
    assert_eq!((st, v["erro"]["codigo"].as_str()), (409, Some("falta_cpf")), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn state_pkce_e_endereco_de_volta(dono: PgPool) {
    let m = mesa(dono).await;
    let t = m.token(0, Profissional).to_owned();
    let vai = m.comeca(1).await;
    // O prestador não manda ninguém a um endereço que não está no cadastro.
    assert_eq!(
        m.p.no_celular(&troca(&vai, "redirect_uri", "https://exemplo.com/volta"), true),
        Err("redirect_uri fora do cadastro")
    );
    let certa = m.p.no_celular(&vai, true).unwrap();
    let estado = campos(&certa)["state"].clone();
    let (slug, resto) = estado.split_once('.').unwrap();

    // O endereço único só leva para clínica nossa.
    for ruim in [
        "nada".to_owned(),
        format!("exemplo.com/.{resto}"),
        format!("nao-existe.{resto}"),
        format!("{slug}.s.curto"),
        format!("{slug}@exemplo.com.{resto}"),
        format!("{slug}\r\n.{resto}"),
    ] {
        let r = m.abre(&troca(&certa, "state", &ruim), None).await;
        assert!(r.st == 400 && !r.h.contains_key(header::LOCATION), "{ruim:?}");
    }
    let r = m.abre(&format!("{certa}&next=https://exemplo.com"), None).await;
    assert!(
        r.para().starts_with("http://lumiar.localhost:8081/api/v1/eu/nuvem/volta?state="),
        "{}",
        r.para()
    );
    assert!(!r.para().contains("exemplo.com"));

    // Estado trocado não vale e não gasta o certo. Sem sessão, ou na sessão de outra pessoa, também não.
    let falso = troca(&certa, "state", &format!("{slug}.s.{}", "a".repeat(64)));
    assert_eq!(m.volta(&falso, Some(&t)).await.st, 409);
    assert_eq!(m.volta(&certa, None).await.st, 401);
    assert_eq!(m.volta(&certa, Some(m.token(0, Gerencia))).await.st, 409);
    assert_eq!(m.p.chegou("/token").len(), 0, "nenhum código saiu daqui");
    assert_eq!(m.volta(&certa, Some(&t)).await.st, 200);
    // A mesma volta duas vezes não faz nada.
    assert_eq!(m.volta(&certa, Some(&t)).await.st, 409);
    assert_eq!(m.p.chegou("/token").len(), 1);

    // PKCE: o código saiu com um desafio que não é o nosso, como quem injeta o próprio código na volta de outro.
    let vai = m.comeca(1).await;
    let volta = m.p.no_celular(&troca(&vai, "code_challenge", &"x".repeat(43)), true).unwrap();
    let r = m.volta(&volta, Some(&t)).await;
    assert_eq!(r.st, 409, "{}", r.texto());
    assert_eq!(m.estado().await, "nenhuma");

    // A pessoa disse não, e quem começou de novo só tem o último pedido.
    let vai = m.comeca(1).await;
    let r = m.volta(&m.p.no_celular(&vai, false).unwrap(), Some(&t)).await;
    assert!(r.st == 409 && r.texto().contains("não foi dada"), "{}", r.texto());
    let velha = m.p.no_celular(&m.comeca(1).await, true).unwrap();
    m.comeca(1).await;
    assert_eq!(m.volta(&velha, Some(&t)).await.st, 409);
    // Passou dos dez minutos.
    let vai = m.comeca(1).await;
    sqlx::query("update assinatura_nuvem set vale_ate = now() - interval '1 second'")
        .execute(&m.b.dono)
        .await
        .unwrap();
    assert_eq!(m.volta(&m.p.no_celular(&vai, true).unwrap(), Some(&t)).await.st, 409);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn acaba_no_prazo_ao_sair_e_nao_passa_para_outra_conta(dono: PgPool) {
    let m = mesa(dono).await;
    // O prestador deu menos do que se pediu: vale o menor.
    m.p.jeito(|j| j.expira = 600);
    assert_eq!(m.autoriza(12).await.st, 200);
    let curto: bool =
        sqlx::query_scalar("select vale_ate <= now() + interval '601 seconds' from assinatura_nuvem")
            .fetch_one(&m.b.dono)
            .await
            .unwrap();
    assert!(curto);
    // E nunca passa do fim da sessão.
    m.p.jeito(|j| j.expira = 604_800);
    sqlx::query("update sessoes set expira_em = now() + interval '30 minutes'")
        .execute(&m.b.dono)
        .await
        .unwrap();
    assert_eq!(m.autoriza(12).await.st, 200);
    let preso: bool = sqlx::query_scalar(
        "select n.vale_ate <= s.expira_em from assinatura_nuvem n join sessoes s on s.token_hash = n.sessao",
    )
    .fetch_one(&m.b.dono)
    .await
    .unwrap();
    assert!(preso);

    // Outra pessoa da mesma casa e a clínica vizinha não veem nem usam.
    for (casa, c) in [(0, Gerencia), (1, Profissional)] {
        let (_, v) = m.na(casa, c, "GET", "/eu/nuvem", Value::Null).await;
        assert_eq!((&v["estado"], &v["certificado"]), (&json!("nenhuma"), &Value::Null), "{v}");
        assert_eq!(m.na(casa, c, "DELETE", "/eu/nuvem", json!({ "esquece": true })).await.0, 200);
    }
    assert_eq!(m.estado().await, "viva");
    // A mesma pessoa em outro aparelho também autoriza de novo: o passe copiado para outra sessão não abre.
    let (_, resumo) = nucleo::sessao::novo_token().unwrap();
    sqlx::query("insert into sessoes (clinica_id, token_hash, usuario_id, expira_em) select clinica_id, $1, usuario_id, expira_em from sessoes where usuario_id = $2 limit 1")
        .bind(resumo.as_slice())
        .bind(m.b.casas[0].pessoas[&Profissional].id)
        .execute(&m.b.dono)
        .await
        .unwrap();
    assert_eq!(m.quantos("assinatura_nuvem").await, 1);

    // Acabou o tempo: pede para autorizar, não assina nem imprime em branco calado.
    let r = m.receita().await;
    sqlx::query("update assinatura_nuvem set vale_ate = now() - interval '1 second'")
        .execute(&m.b.dono)
        .await
        .unwrap();
    m.nada_saiu(&r, m.assina(&r).await, "nuvem_autoriza").await;
    // Cancelou no aplicativo: o prestador diz, e a autorização some daqui.
    assert_eq!(m.autoriza(4).await.st, 200);
    m.p.cancela();
    m.nada_saiu(&r, m.assina(&r).await, "nuvem_autoriza").await;
    assert_eq!(m.estado().await, "nenhuma");
    assert_eq!(m.p.chegou("/signature").len(), 1);

    // Saiu da Silvea: a linha vai embora com a sessão.
    assert_eq!(m.autoriza(4).await.st, 200);
    assert_eq!(m.pede("POST", "/sair", json!({})).await.0, 204);
    assert_eq!(m.quantos("assinatura_nuvem").await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn papel_a1_e_modulo_desligado(dono: PgPool) {
    let m = mesa(dono).await;
    // Nunca autorizou: é como sempre foi.
    let r = m.receita().await;
    let (st, v) = m.assina(&r).await;
    assert_eq!(
        (st, &v["folhas"][0]["papel"]["digital"], &v["aviso_certificado"]),
        (200, &json!(false), &Value::Null),
        "{v}"
    );

    assert_eq!(m.autoriza(4).await.st, 200);
    let (st, v) = m.pede("POST", "/eu/nuvem/papel", json!({})).await;
    assert_eq!((st, &v["estado"]), (200, &json!("papel")), "{v}");
    let (st, v) = m.assina(&m.receita().await).await;
    assert_eq!(
        (st, &v["folhas"][0]["papel"]["digital"], &v["aviso_certificado"]),
        (200, &json!(false), &json!("nuvem_no_papel")),
        "{v}"
    );
    // Autorizar de novo desfaz.
    assert_eq!(m.autoriza(4).await.st, 200);
    assert_eq!(m.assina(&m.receita().await).await.1["folhas"][0]["papel"]["digital"], true);

    // O A1 entra ao lado e não derruba o da nuvem. Encerrada a autorização, é ele quem assina.
    let c = json!({ "arquivo": STANDARD.encode(&teste::cadeia().pessoa), "senha": teste::SENHA, "pin": PIN });
    assert_eq!(m.pede("POST", "/eu/certificado/confirmar", c).await.0, 201);
    assert_eq!(m.estado().await, "viva");
    let (_, v) = m.pede("DELETE", "/eu/nuvem", json!({})).await;
    assert_eq!((&v["estado"], v["certificado"].is_null()), (&json!("nenhuma"), false), "{v}");
    let antes = m.p.chegou("/signature").len();
    assert_eq!(m.assina(&m.receita().await).await.1["folhas"][0]["papel"]["digital"], true);
    assert_eq!(m.p.chegou("/signature").len(), antes, "foi o A1");
    // Tirar o A1 não tira o da nuvem.
    assert_eq!(m.pede("DELETE", "/eu/certificado", json!({ "pin": PIN })).await.0, 204);
    assert!(!m.pede("GET", "/eu/nuvem", Value::Null).await.1["certificado"].is_null());
    let (_, v) = m.pede("DELETE", "/eu/nuvem", json!({ "esquece": true })).await;
    assert!(v["certificado"].is_null());

    // Sem a credencial, o prestador não existe para a clínica. Sem o módulo, nada disto existe.
    sqlx::query("update plataforma_provedores set ligado = false, segredo = null")
        .execute(&m.b.dono)
        .await
        .unwrap();
    assert_eq!(m.pede("GET", "/eu/nuvem", Value::Null).await.1["prestadores"], json!([]));
    assert_eq!(m.pede("POST", "/eu/nuvem", json!({ "prestador": "safeid", "horas": 1 })).await.0, 404);
    m.b.recurso(m.b.casas[0].id, "certificado_nuvem", "fora").await;
    for (metodo, rota, corpo) in [
        ("GET", "/eu/nuvem", Value::Null),
        ("POST", "/eu/nuvem", json!({ "prestador": "safeid", "horas": 1 })),
        ("POST", "/eu/nuvem/papel", json!({})),
    ] {
        assert_eq!(m.pede(metodo, rota, corpo).await.0, 403, "{metodo} {rota}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_desafio_e_o_resumo_da_prova(dono: PgPool) {
    let m = mesa(dono).await;
    let vai = m.comeca(1).await;
    let volta = m.p.no_celular(&vai, true).unwrap();
    assert_eq!(m.volta(&volta, Some(m.token(0, Profissional))).await.st, 200);
    let t = m.p.chegou("/token").remove(0);
    let corpo = t.rsplit(' ').next().unwrap();
    let prova = campos(&format!("http://x/?{corpo}"))["code_verifier"].clone();
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(&prova));
    assert_eq!((prova.len(), &b64), (64, &campos(&vai)["code_challenge"]));
}
