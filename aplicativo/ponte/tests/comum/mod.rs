//! Uma Silvea de mentira, uma Ponte de verdade (o programa, em outro processo) e exames inventados.
#![allow(dead_code)]

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path as Caminho, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post, put};
use chrono::{Local, Utc};
use dicom_core::{DataElement, PrimitiveValue, VR};
use dicom_dictionary_std::tags;
use dicom_object::{FileMetaTableBuilder, InMemDicomObject};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const ULTRASSOM: &str = "1.2.840.10008.5.1.4.1.1.6.1";
pub const EXPLICITO: &str = "1.2.840.10008.1.2.1";
pub const IMPLICITO: &str = "1.2.840.10008.1.2";
pub const CODIGO: &str = "ABCD2345";
pub const CHAVE: &str = "slp_teste";

pub struct Chegou {
    pub sha: String,
    pub busca: Vec<(String, String)>,
    pub tipo: String,
    pub corpo: Bytes,
}

impl Chegou {
    pub fn campo(&self, nome: &str) -> &str {
        self.busca.iter().find(|(n, _)| n == nome).map_or("", |(_, v)| v)
    }
}

#[derive(Default)]
pub struct Dentro {
    pub config: Value,
    pub itens: Vec<Value>,
    pub versao: u32,
    pub pedidos: Vec<Value>,
    pub chegaram: Vec<Chegou>,
    pub repetidos: usize,
    pub batidas: Vec<Value>,
    pub respostas: Vec<(String, Value)>,
    /// O que responder no lugar de guardar: número, código do erro e retry-after.
    pub trava: Option<(u16, &'static str, Option<u32>)>,
    pub chave_cortada: bool,
}

#[derive(Clone)]
pub struct Silvea {
    pub d: Arc<Mutex<Dentro>>,
    pub porta: u16,
    motor: Arc<Mutex<Option<tokio::runtime::Runtime>>>,
}

type S = State<Arc<Mutex<Dentro>>>;

fn erro(n: u16, codigo: &str) -> Response {
    let corpo =
        Json(json!({ "erro": { "codigo": codigo, "mensagem": "Não é um arquivo que a Silvea lê." } }));
    (StatusCode::from_u16(n).unwrap(), corpo).into_response()
}

fn sem_chave(d: &Dentro, h: &HeaderMap) -> bool {
    d.chave_cortada || h.get("authorization").is_none_or(|v| v != &format!("Bearer {CHAVE}"))
}

async fn parear(State(d): S, Json(c): Json<Value>) -> Response {
    if c["codigo"] != CODIGO {
        return erro(422, "codigo_invalido");
    }
    assert!(c["maquina"].is_string() && c["versao"].is_string());
    d.lock().unwrap().chave_cortada = false;
    let r = json!({ "chave": CHAVE, "clinica": { "nome": "Clínica Lumiar" }, "ponte_id": "p-1" });
    (StatusCode::CREATED, Json(r)).into_response()
}

async fn batida(State(d): S, h: HeaderMap, Json(b): Json<Value>) -> Response {
    let mut d = d.lock().unwrap();
    if sem_chave(&d, &h) {
        return erro(401, "chave_invalida");
    }
    d.batidas.push(b);
    let pedidos = std::mem::take(&mut d.pedidos);
    Json(json!({ "agora": Utc::now(), "config": d.config, "lista_versao": d.versao, "pedidos": pedidos }))
        .into_response()
}

async fn lista(State(d): S, h: HeaderMap, Query(q): Query<Vec<(String, String)>>) -> Response {
    let d = d.lock().unwrap();
    if sem_chave(&d, &h) {
        return erro(401, "chave_invalida");
    }
    let hoje = q == [("dia".to_owned(), Local::now().date_naive().to_string())];
    let itens = if hoje { d.itens.clone() } else { vec![] };
    Json(json!({ "versao": d.versao, "itens": itens })).into_response()
}

async fn resposta(State(d): S, Caminho(id): Caminho<String>, Json(b): Json<Value>) -> StatusCode {
    d.lock().unwrap().respostas.push((id, b));
    StatusCode::NO_CONTENT
}

async fn instancia(
    State(d): S,
    Caminho(sha): Caminho<String>,
    Query(busca): Query<Vec<(String, String)>>,
    h: HeaderMap,
    corpo: Bytes,
) -> Response {
    let mut d = d.lock().unwrap();
    if sem_chave(&d, &h) {
        return erro(401, "chave_invalida");
    }
    if let Some((n, codigo, espera)) = d.trava {
        let mut r = erro(n, codigo);
        if let Some(s) = espera {
            r.headers_mut().insert("retry-after", s.into());
        }
        return r;
    }
    let certo: String = Sha256::digest(&corpo).iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(certo, sha);
    assert_eq!(h["content-length"], corpo.len().to_string());
    let ja = d.chegaram.iter().any(|c| c.sha == sha);
    if ja {
        d.repetidos += 1;
    } else {
        let tipo = h["content-type"].to_str().unwrap().to_owned();
        d.chegaram.push(Chegou { sha, busca, tipo, corpo });
    }
    let n = if ja { StatusCode::OK } else { StatusCode::CREATED };
    (n, Json(json!({ "id": "i", "casou": true }))).into_response()
}

impl Silvea {
    pub fn nova(config: Value) -> Self {
        let porta = porta_livre();
        let d = Dentro { config, versao: 1, ..Dentro::default() };
        let s = Self { d: Arc::new(Mutex::new(d)), porta, motor: Arc::default() };
        s.volta();
        s
    }

    pub fn volta(&self) {
        let rotas = Router::new()
            .route("/api/v1/ponte/parear", post(parear))
            .route("/api/v1/ponte/batida", post(batida))
            .route("/api/v1/ponte/lista", get(lista))
            .route("/api/v1/ponte/pedidos/{id}", post(resposta))
            .route("/api/v1/ponte/instancias/{sha}", put(instancia))
            .layer(DefaultBodyLimit::max(600 << 20))
            .with_state(Arc::clone(&self.d));
        let motor = tokio::runtime::Runtime::new().unwrap();
        let l = motor.block_on(tokio::net::TcpListener::bind(("127.0.0.1", self.porta))).unwrap();
        motor.spawn(async move { axum::serve(l, rotas).await });
        *self.motor.lock().unwrap() = Some(motor);
    }

    /// Fora do ar de verdade: ninguém atende a porta.
    pub fn cai(&self) {
        if let Some(m) = self.motor.lock().unwrap().take() {
            m.shutdown_background();
        }
        espera("a porta fechar", || std::net::TcpStream::connect(("127.0.0.1", self.porta)).is_err());
    }

    pub fn chegaram(&self) -> usize {
        self.d.lock().unwrap().chegaram.len()
    }
}

pub fn porta_livre() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

pub fn espera(o_que: &str, pronto: impl Fn() -> bool) {
    let fim = Instant::now() + Duration::from_secs(30);
    while !pronto() {
        assert!(Instant::now() < fim, "esperei demais: {o_que}");
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Uma pasta que se apaga no fim.
pub struct Canto(pub PathBuf);

impl Canto {
    pub fn novo() -> Self {
        let p = std::env::temp_dir().join(format!("ponte-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}

impl Drop for Canto {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct Programa {
    pub canto: Canto,
    pub dicom: u16,
    filho: Option<Child>,
}

pub fn aparelho(ae: &str) -> Value {
    json!({ "id": format!("ap-{ae}"), "ae": ae, "ip": "127.0.0.1", "nome": format!("Aparelho {ae}"), "modalidade": null, "aceito": true })
}

pub fn config(porta: u16, aparelhos: Vec<Value>) -> Value {
    json!({ "ae": "SILVEA", "porta": porta, "aparelhos": aparelhos, "pacs": [], "pastas": [], "guarda_dias": 0 })
}

impl Programa {
    /// Liga e pareia pelo terminal, como a pessoa faz.
    pub fn pareado(s: &Silvea) -> Self {
        let mut p = Self::solto(s);
        p.liga();
        let r = p.ponte(&["parear", &format!("http://127.0.0.1:{}", s.porta), "abcd-2345"]);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        espera("a porta do DICOM", || std::net::TcpStream::connect(("127.0.0.1", p.dicom)).is_ok());
        p
    }

    pub fn solto(s: &Silvea) -> Self {
        let dicom = s.d.lock().unwrap().config["porta"].as_u64().unwrap() as u16;
        Self { canto: Canto::novo(), dicom, filho: None }
    }

    pub fn dados(&self) -> PathBuf {
        self.canto.0.join("dados")
    }

    fn comando(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_ponte"));
        c.arg("--dados").arg(self.dados());
        c
    }

    pub fn liga(&mut self) {
        let _ = std::fs::remove_file(self.dados().join("tela.json"));
        let mut c = self.comando();
        c.args(["--tela", "0", "--batida-ms", "300", "--pastas-ms", "200", "rodar"]);
        self.filho = Some(c.stdout(Stdio::null()).spawn().unwrap());
        espera("a tela", || self.tela().is_some());
    }

    /// Como puxar a tomada: sem aviso nenhum.
    pub fn puxa_a_tomada(&mut self) {
        if let Some(mut f) = self.filho.take() {
            f.kill().unwrap();
            f.wait().unwrap();
        }
    }

    pub fn tela(&self) -> Option<u16> {
        serde_json::from_slice(&std::fs::read(self.dados().join("tela.json")).ok()?).ok()
    }

    pub fn ponte(&self, args: &[&str]) -> Output {
        self.comando().args(args).output().unwrap()
    }

    pub fn estado(&self) -> Value {
        let url = format!("http://127.0.0.1:{}/estado", self.tela().unwrap());
        let a: ureq::Agent = ureq::Agent::config_builder().proxy(None).build().into();
        a.get(url).call().unwrap().body_mut().read_json().unwrap()
    }

    pub fn na_fila(&self) -> usize {
        std::fs::read_dir(self.dados().join("fila"))
            .unwrap()
            .flatten()
            .filter(|a| a.path().extension().is_some_and(|e| e != "json"))
            .count()
    }

    pub fn storescu(&self, ae: &str, extra: &[&str], arquivos: &[PathBuf]) -> Output {
        dcmtk(
            "storescu",
            &[&["-aet", ae, "-aec", "SILVEA"], extra, &["127.0.0.1", &self.dicom.to_string()]].concat(),
            arquivos,
        )
    }
}

impl Drop for Programa {
    fn drop(&mut self) {
        self.puxa_a_tomada();
    }
}

/// O dcmtk é o aparelho de verdade destes testes. Sem ele o teste falha dizendo o que instalar: pular em silêncio
/// seria um teste que não testa.
pub fn dcmtk(programa: &str, args: &[&str], arquivos: &[PathBuf]) -> Output {
    let r = Command::new(programa).args(args).args(arquivos).output();
    r.unwrap_or_else(|e| panic!("falta o dcmtk ({programa}: {e}). Instale: apt-get install dcmtk"))
}

/// Um ultrassom inventado de Nair Coelho, com nome acentuado no exame e pixels que mudam com o número.
pub fn exame(onde: &Path, n: u32, formato: &str, lado: u16) -> PathBuf {
    let mut o = InMemDicomObject::new_empty();
    let uid = format!("2.25.77{n}");
    let mut poe = |t, vr, v: PrimitiveValue| {
        o.put(DataElement::new(t, vr, v));
    };
    poe(tags::SPECIFIC_CHARACTER_SET, VR::CS, "ISO_IR 100".into());
    poe(tags::SOP_CLASS_UID, VR::UI, ULTRASSOM.into());
    poe(tags::SOP_INSTANCE_UID, VR::UI, uid.clone().into());
    poe(tags::ACCESSION_NUMBER, VR::SH, "A100".into());
    poe(tags::MODALITY, VR::CS, "US".into());
    poe(tags::STUDY_DESCRIPTION, VR::LO, "Abdômen total".into());
    poe(tags::PATIENT_NAME, VR::PN, "Nair Coelho".into());
    poe(tags::PATIENT_ID, VR::LO, "77".into());
    poe(tags::STUDY_INSTANCE_UID, VR::UI, "2.25.100".into());
    poe(tags::SERIES_INSTANCE_UID, VR::UI, "2.25.101".into());
    poe(tags::SAMPLES_PER_PIXEL, VR::US, 1u16.into());
    poe(tags::PHOTOMETRIC_INTERPRETATION, VR::CS, "MONOCHROME2".into());
    poe(tags::ROWS, VR::US, lado.into());
    poe(tags::COLUMNS, VR::US, lado.into());
    poe(tags::BITS_ALLOCATED, VR::US, 8u16.into());
    poe(tags::BITS_STORED, VR::US, 8u16.into());
    poe(tags::HIGH_BIT, VR::US, 7u16.into());
    poe(tags::PIXEL_REPRESENTATION, VR::US, 0u16.into());
    let quantos = usize::from(lado) * usize::from(lado);
    let pixels: Vec<u8> = (0..quantos).map(|i| ((i as u32).wrapping_mul(n + 7) >> 3) as u8).collect();
    poe(tags::PIXEL_DATA, VR::OB, PrimitiveValue::from(pixels));
    let meta = FileMetaTableBuilder::new()
        .media_storage_sop_class_uid(ULTRASSOM)
        .media_storage_sop_instance_uid(uid)
        .transfer_syntax(formato);
    let caminho = onde.join(format!("exame-{n}.dcm"));
    o.with_meta(meta).unwrap().write_to_file(&caminho).unwrap();
    caminho
}

/// O que vem depois do grupo 0002: é isto que o aparelho manda, e é isto que tem de chegar igual.
pub fn miolo(b: &[u8]) -> &[u8] {
    let tam = u32::from_le_bytes(b[140..144].try_into().unwrap()) as usize;
    &b[144 + tam..]
}
