//! A conversa com a Silvea: as rotas `/ponte` do servidor. Tudo sai daqui; nada entra.

use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, NaiveDate, Utc};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use ureq::http::{Response, Uri};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Agent, Body, SendBody};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    pub ae: String,
    pub porta: u16,
    #[serde(default)]
    pub aparelhos: Vec<Aparelho>,
    #[serde(default)]
    pub pacs: Vec<Pacs>,
    #[serde(default)]
    pub pastas: Vec<Pasta>,
    #[serde(default)]
    pub guarda_dias: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aparelho {
    pub id: String,
    pub ae: String,
    pub ip: Option<String>,
    pub nome: String,
    pub modalidade: Option<String>,
    #[serde(default)]
    pub aceito: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pacs {
    pub id: String,
    pub nome: String,
    pub ae: String,
    pub endereco: String,
    pub porta: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pasta {
    pub id: String,
    pub caminho: String,
    pub modalidade: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Batida {
    pub versao: &'static str,
    pub maquina: String,
    pub fila: usize,
    pub mais_velha_em: Option<DateTime<Utc>>,
    pub escuta: Escuta,
    pub aparelhos: Vec<Visto>,
    pub pacs: Vec<PacsVisto>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Escuta {
    pub ae: String,
    pub porta: u16,
    pub ip: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Visto {
    pub ae: String,
    pub ip: String,
    pub visto_em: DateTime<Utc>,
    pub recebidos: u64,
    pub erro: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PacsVisto {
    pub id: String,
    pub certo: bool,
    pub erro: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RespostaBatida {
    pub agora: DateTime<Utc>,
    pub config: Config,
    /// Número ou texto, tanto faz: só se compara com a anterior.
    #[serde(default)]
    pub lista_versao: serde_json::Value,
    #[serde(default)]
    pub pedidos: Vec<Pedido>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Pedido {
    pub id: String,
    pub tipo: String,
    pub alvo_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lista {
    #[serde(default)]
    pub versao: serde_json::Value,
    pub itens: Vec<ItemLista>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ItemLista {
    pub acesso: String,
    pub estudo_uid: String,
    pub paciente: PacienteLista,
    pub comeca_em: DateTime<Utc>,
    pub modalidade: Option<String>,
    #[serde(default)]
    pub descricao: String,
    #[serde(default)]
    pub profissional: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PacienteLista {
    pub codigo: String,
    pub nome: String,
    pub nascimento: Option<NaiveDate>,
    pub sexo: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RespostaParear {
    pub chave: String,
    pub clinica: Clinica,
    pub ponte_id: String,
}

#[derive(Debug, Deserialize)]
pub struct Clinica {
    pub nome: String,
}

#[derive(Debug, Deserialize)]
pub struct RespostaInstancia {
    #[serde(default)]
    pub casou: bool,
}

/// O que vai na busca do envio.
#[derive(Debug, Clone, Default)]
pub struct Etiqueta<'a> {
    pub origem: &'a str,
    pub aparelho: Option<&'a str>,
    pub nome: Option<&'a str>,
    pub pasta: Option<&'a str>,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum Tropeco {
    /// Não chegou à Silvea, ou a conversa caiu no meio.
    #[error("{0}")]
    SemRede(String),
    #[error("A chave desta Ponte não vale mais. Pareie de novo com um código novo.")]
    Chave,
    /// Resposta definitiva para este arquivo.
    #[error("{0}")]
    Recusado(String),
    /// A Silvea respondeu, mas não agora.
    #[error("A Silvea pediu para esperar.")]
    Espere(Option<Duration>),
    #[error("A Silvea respondeu {codigo}: {texto}")]
    Outro { codigo: u16, qual: String, texto: String },
}

#[derive(Debug, Clone)]
pub struct Nuvem {
    agente: Agent,
    base: String,
    chave: String,
}

/// O que a pessoa digitou vira o endereço certo. Sem https só a própria máquina, para desenvolver e testar.
pub fn endereco(digitado: &str) -> Result<String, String> {
    let t = digitado.trim();
    let nao = || {
        "Digite o endereço da clínica como aparece no navegador, por exemplo lumiar.silvea.app.".to_owned()
    };
    if t.is_empty() || t.len() > 300 || t.contains('@') || t.chars().any(char::is_whitespace) {
        return Err(nao());
    }
    let com = if t.contains("://") { t.to_owned() } else { format!("https://{t}") };
    let u: Uri = com.parse().map_err(|_| nao())?;
    let (Some(esquema), Some(casa)) = (u.scheme_str(), u.host()) else { return Err(nao()) };
    let casa = casa.to_lowercase();
    let daqui = casa == "localhost" || casa == "127.0.0.1" || casa.ends_with(".localhost");
    if !daqui && !casa.contains('.') {
        return Err(nao());
    }
    match (esquema, daqui) {
        ("https", _) | ("http", true) => {}
        ("http", false) => return Err("O endereço precisa começar com https.".into()),
        _ => return Err(nao()),
    }
    let porta = u.port_u16().map(|p| format!(":{p}")).unwrap_or_default();
    Ok(format!("{esquema}://{casa}{porta}"))
}

impl Nuvem {
    pub fn nova(base: &str, chave: &str) -> Self {
        // `ring` porque monta em qualquer máquina e para Windows. O aviso é de criptografia pós-quântica.
        #[allow(deprecated)]
        let cofre = rustls::crypto::ring::default_provider();
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(cofre))
            .build();
        let agente: Agent = Agent::config_builder()
            .tls_config(tls)
            .user_agent(format!("silvea-ponte/{}", crate::VERSAO))
            // Desvio poderia levar imagem e chave para outro endereço.
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_resolve(Some(Duration::from_secs(10)))
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(90)))
            .timeout_recv_body(Some(Duration::from_secs(60)))
            .timeout_send_body(Some(Duration::from_secs(30)))
            .build()
            .into();
        Self { agente, base: format!("{base}/api/v1/ponte"), chave: chave.to_owned() }
    }

    fn bearer(&self) -> String {
        format!("Bearer {}", self.chave)
    }

    pub fn pareia(base: &str, codigo: &str, maquina: &str) -> Result<RespostaParear, Tropeco> {
        let n = Self::nova(base, "");
        let corpo = serde_json::json!({ "codigo": codigo, "maquina": maquina, "versao": crate::VERSAO });
        le(n.agente.post(format!("{}/parear", n.base)).send_json(&corpo).map_err(sem_rede)?)
    }

    pub fn batida(&self, b: &Batida) -> Result<RespostaBatida, Tropeco> {
        let r = self.agente.post(format!("{}/batida", self.base)).header("authorization", self.bearer());
        le(r.send_json(b).map_err(sem_rede)?)
    }

    pub fn responde(&self, pedido: &str, certo: bool, texto: &str) -> Result<(), Tropeco> {
        let r = self
            .agente
            .post(format!("{}/pedidos/{}", self.base, codifica(pedido)))
            .header("authorization", self.bearer())
            .send_json(serde_json::json!({ "certo": certo, "texto": texto }))
            .map_err(sem_rede)?;
        confere(r).map(|_| ())
    }

    pub fn lista(&self, dia: NaiveDate) -> Result<Lista, Tropeco> {
        let r =
            self.agente.get(format!("{}/lista?dia={dia}", self.base)).header("authorization", self.bearer());
        le(r.call().map_err(sem_rede)?)
    }

    /// Manda o arquivo cru. Diz se a Silvea já soube de quem é.
    pub fn manda(&self, sha: &str, arquivo: &Path, tipo: &str, e: &Etiqueta<'_>) -> Result<bool, Tropeco> {
        let f =
            File::open(arquivo).map_err(|x| Tropeco::SemRede(format!("O arquivo da fila não abriu: {x}")))?;
        let tamanho = f.metadata().map_err(|x| Tropeco::SemRede(x.to_string()))?.len();
        let mut busca = format!("origem={}", e.origem);
        for (campo, valor) in [("aparelho", e.aparelho), ("nome", e.nome), ("pasta", e.pasta)] {
            if let Some(v) = valor {
                busca.push_str(&format!("&{campo}={}", codifica(v)));
            }
        }
        // Internet de consultório: a menor velocidade que ainda vale a pena é 32 KB por segundo.
        let prazo = Duration::from_secs(60 + tamanho / 32_768);
        let r = self
            .agente
            .put(format!("{}/instancias/{sha}?{busca}", self.base))
            .config()
            .timeout_send_body(Some(prazo))
            .build()
            .header("authorization", self.bearer())
            .header("content-type", tipo)
            .header("content-length", tamanho.to_string())
            .send(SendBody::from_owned_reader(f))
            .map_err(sem_rede)?;
        let r = confere(r)?;
        // Guardado está: corpo que não se lê não faz mandar de novo.
        Ok(corpo::<RespostaInstancia>(r).is_ok_and(|c| c.casou))
    }
}

fn le<T: DeserializeOwned>(r: Response<Body>) -> Result<T, Tropeco> {
    corpo(confere(r)?)
}

fn corpo<T: DeserializeOwned>(r: Response<Body>) -> Result<T, Tropeco> {
    let codigo = r.status().as_u16();
    // Lista de um dia cheio não passa de poucas centenas de KB.
    r.into_body().with_config().limit(8 << 20).read_json().map_err(|_| Tropeco::Outro {
        codigo,
        qual: "ilegivel".into(),
        texto: "não entendi a resposta. O endereço é mesmo o da clínica?".into(),
    })
}

fn confere(r: Response<Body>) -> Result<Response<Body>, Tropeco> {
    #[derive(Deserialize)]
    struct Erro {
        erro: Dentro,
    }
    #[derive(Deserialize)]
    struct Dentro {
        codigo: String,
        #[serde(default)]
        mensagem: String,
    }
    let codigo = r.status().as_u16();
    if (200..300).contains(&codigo) {
        return Ok(r);
    }
    let espera = r.headers().get("retry-after").and_then(|v| v.to_str().ok()?.trim().parse().ok());
    let (qual, texto) = r
        .into_body()
        .with_config()
        .limit(64 << 10)
        .read_json::<Erro>()
        .map(|e| (e.erro.codigo, e.erro.mensagem))
        .unwrap_or_else(|_| (String::new(), "sem explicação".into()));
    Err(match codigo {
        401 => Tropeco::Chave,
        413 => Tropeco::Recusado("O arquivo é maior do que a Silvea aceita, 512 MB.".into()),
        422 if qual == "arquivo_recusado" => Tropeco::Recusado(texto),
        429 | 503 => Tropeco::Espere(espera.map(|s: u64| Duration::from_secs(s.min(3600)))),
        _ => Tropeco::Outro { codigo, qual, texto },
    })
}

/// O erro da rede em palavras de quem está no consultório.
#[allow(clippy::needless_pass_by_value)] // Vai em `map_err`.
fn sem_rede(e: ureq::Error) -> Tropeco {
    use std::io::ErrorKind;
    let texto = match &e {
        ureq::Error::HostNotFound => {
            "O endereço da clínica não foi achado. Confira o endereço e a internet.".into()
        }
        ureq::Error::Timeout(_) => {
            "A Silvea demorou demais para responder. A internet pode estar lenta.".into()
        }
        ureq::Error::Rustls(_) | ureq::Error::Tls(_) => {
            "A conexão não é segura: o certificado não confere. Veja a data do computador e o antivírus."
                .into()
        }
        ureq::Error::Io(x) if x.kind() == ErrorKind::ConnectionRefused => {
            "O endereço existe, mas ninguém atendeu. A Silvea pode estar voltando de uma troca.".into()
        }
        ureq::Error::Io(x) if x.to_string().contains("ertificate") => {
            "A conexão não é segura: o certificado não confere. Veja a data do computador e o antivírus."
                .into()
        }
        ureq::Error::Io(_) | ureq::Error::ConnectionFailed => "A internet caiu ou está falhando.".to_owned(),
        _ => format!("Não deu para falar com a Silvea: {e}"),
    };
    Tropeco::SemRede(texto)
}

/// Codifica para a busca do endereço.
pub fn codifica(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for b in t.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            s.push(char::from(b));
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn endereco_aceita_o_que_a_pessoa_copia() {
        for d in ["lumiar.silvea.app", " https://Lumiar.silvea.app/hoje?x=1 ", "https://lumiar.silvea.app"] {
            assert_eq!(endereco(d).unwrap(), "https://lumiar.silvea.app");
        }
        assert_eq!(endereco("http://lumiar.localhost:8081/x").unwrap(), "http://lumiar.localhost:8081");
        for d in ["", "lumiar", "http://lumiar.silvea.app", "https://a@b.com", "ftp://a.b", "lumiar silvea"] {
            assert!(endereco(d).is_err(), "{d}");
        }
    }

    #[test]
    fn nome_com_acento_e_barra_vai_codificado() {
        assert_eq!(codifica("São/ecg 1.pdf"), "S%C3%A3o%2Fecg%201.pdf");
    }
}
