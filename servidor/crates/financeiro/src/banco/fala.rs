//! A conversa com o banco da clínica, pela API Pix, o padrão que o Banco Central publica (github.com/bacen/pix-api). O
//! mesmo pedido serve para qualquer banco que siga o padrão: não há nome de banco aqui, nem jeito próprio de nenhum.
//!
//! Só se pede a permissão de ler o que entrou, `pix.read`. Nada daqui move dinheiro.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use nucleo::{
    App, Erro, Resposta,
    saida::{self, Falha, Method, Pedido, Url, Veio, header},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;
use zeroize::Zeroize;

const PRAZO: Duration = Duration::from_secs(15);
/// Cem Pix com tudo que o padrão deixa vir cabem folgados.
const LE: usize = 1024 * 1024;
const POR_VEZ: u32 = 100;
/// Mais do que isto num pedaço de tempo não é uma clínica.
const PAGINAS: u32 = 50;

/// Tudo que abre a porta do banco. Só existe aberto na memória, enquanto se fala com ele.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Segredos {
    pub endereco: String,
    pub entrada: String,
    pub identificacao: String,
    pub segredo: String,
    /// Certificado e chave, em PEM.
    pub certificado: Option<String>,
}

impl Drop for Segredos {
    fn drop(&mut self) {
        self.segredo.zeroize();
        if let Some(c) = &mut self.certificado {
            c.zeroize();
        }
    }
}

pub fn assunto(clinica: Uuid) -> String {
    format!("pix_banco/{clinica}")
}

pub fn abre(app: &App, clinica: Uuid, fechado: &[u8]) -> Resposta<Segredos> {
    let claro = zeroize::Zeroizing::new(app.cofre()?.abre(&assunto(clinica), fechado)?);
    serde_json::from_slice(&claro).map_err(|_| Erro::Interno("ligação com o banco ilegível".into()))
}

/// Por que não deu, na palavra de quem vai resolver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recusa {
    pub diz: &'static str,
    pub espera_s: Option<u32>,
}

const fn nao(diz: &'static str) -> Recusa {
    Recusa { diz, espera_s: None }
}

const NAO_CONHECE: Recusa =
    nao("O banco não reconheceu a identificação ou o segredo. Copie os dois de novo.");
const SEM_CERTIFICADO: Recusa = nao(
    "O banco não deixou entrar, e a ligação está sem certificado. Quase todo banco pede: envie o arquivo que ele deu. \
     Se o seu não pede, confira a identificação e o segredo.",
);
const SEM_LICENCA: Recusa =
    nao("O banco deixou entrar, mas não deixou ler os Pix. Peça a ele a permissão de consulta, pix.read.");
const NAO_E_ALI: Recusa =
    nao("O endereço respondeu, mas não é o da API Pix. Confira com o banco o endereço de produção.");
const RESPOSTA_ESTRANHA: Recusa =
    nao("O banco respondeu fora do padrão do Banco Central. Avise o suporte dele.");

fn da_falha(f: Falha) -> Recusa {
    match f {
        Falha::Endereco(_) => nao("O endereço do banco não foi encontrado. Confira se foi copiado inteiro."),
        Falha::Montagem => nao("O certificado e a chave não são um par. Envie os dois de novo."),
        Falha::Demorou => nao("O banco demorou demais para responder."),
        Falha::Caiu => nao(
            "O banco fechou a porta antes de conversar. Quase sempre é o certificado: confira se é o dele e se vale.",
        ),
    }
}

fn do_numero(v: &Veio) -> Recusa {
    match v.status {
        429 => Recusa { diz: "O banco pediu para perguntar menos vezes.", espera_s: v.espera_s },
        500..=599 => Recusa { diz: "O banco está fora do ar.", espera_s: v.espera_s },
        401 | 403 => SEM_LICENCA,
        _ => NAO_E_ALI,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entrou {
    /// O número que o Banco Central dá a cada Pix.
    pub numero: String,
    /// O que ia no código que a pessoa pagou.
    pub marca: String,
    pub valor: i64,
    pub quando: OffsetDateTime,
    pub devolvido: bool,
}

/// `123.45` em centavos, sem passar por número quebrado.
fn centavos(t: &str) -> Option<i64> {
    let (inteiro, resto) = t.split_once('.')?;
    let so = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if inteiro.is_empty() || inteiro.len() > 10 || resto.len() != 2 || !so(inteiro) || !so(resto) {
        return None;
    }
    Some(inteiro.parse::<i64>().ok()? * 100 + resto.parse::<i64>().ok()?)
}

/// Nada que não tenha número, valor e marca serve para dar baixa: fica para o extrato.
fn um(v: &Value) -> Option<Entrou> {
    let texto = |k: &str| v[k].as_str().filter(|t| !t.is_empty());
    Some(Entrou {
        numero: texto("endToEndId").filter(|n| n.len() <= 64)?.to_owned(),
        marca: texto("txid").filter(|n| n.len() <= 35)?.to_owned(),
        valor: centavos(texto("valor")?)?,
        quando: OffsetDateTime::parse(texto("horario")?, &Rfc3339).ok()?,
        devolvido: v["devolucoes"]
            .as_array()
            .is_some_and(|d| d.iter().any(|d| d["status"].as_str() != Some("NAO_REALIZADO"))),
    })
}

/// Um Pix que caiu na conta, com ou sem cobrança nossa. Só passa pela tela de quem olha: nada disto fica guardado.
#[derive(Debug, Clone)]
pub struct Caiu {
    pub numero: String,
    pub marca: Option<String>,
    pub valor: i64,
    pub quando: OffsetDateTime,
    pub devolvido: bool,
    /// Quem pagou, quando o banco conta.
    pub nome: Option<String>,
    /// O recado que a pessoa escreveu ao pagar.
    pub recado: Option<String>,
}

fn qualquer(v: &Value) -> Option<Caiu> {
    let mut com = v.clone();
    let marca = v["txid"].as_str().filter(|t| !t.is_empty() && t.len() <= 35).map(str::to_owned);
    // O padrão deixa o Pix vir sem marca, e o resto se confere do mesmo jeito.
    com["txid"] = Value::from(marca.as_deref().unwrap_or("-"));
    let e = um(&com)?;
    let curto = |v: &Value| {
        let t: String = v.as_str()?.chars().filter(|c| !c.is_control()).take(140).collect();
        Some(t.trim().to_owned()).filter(|t| !t.is_empty())
    };
    let nome = curto(&v["pagador"]["nome"]);
    let recado = curto(&v["infoPagador"]);
    Some(Caiu {
        numero: e.numero,
        marca,
        valor: e.valor,
        quando: e.quando,
        devolvido: e.devolvido,
        nome,
        recado,
    })
}

struct Passe {
    versao: i32,
    texto: String,
    ate: Instant,
}
/// O passe de cada clínica, enquanto o banco disser que vale. Só na memória.
static PASSES: Mutex<Option<HashMap<Uuid, Passe>>> = Mutex::new(None);

pub fn esquece(clinica: Uuid) {
    if let Some(p) = PASSES.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
        p.remove(&clinica);
    }
}

fn guardado(clinica: Uuid, versao: i32) -> Option<String> {
    let p = PASSES.lock().unwrap_or_else(PoisonError::into_inner);
    p.as_ref()?
        .get(&clinica)
        .filter(|p| p.versao == versao && p.ate > Instant::now())
        .map(|p| p.texto.clone())
}

pub struct Banco<'a> {
    pub app: &'a App,
    pub clinica: Uuid,
    /// A versão da ligação: trocou, o passe de antes não serve.
    pub versao: i32,
    pub s: &'a Segredos,
}

impl Banco<'_> {
    async fn manda(
        &self,
        u: Url,
        metodo: Method,
        quem: Option<String>,
        corpo: Option<String>,
    ) -> Result<Veio, Recusa> {
        let mut h = header::HeaderMap::new();
        h.insert(header::ACCEPT, header::HeaderValue::from_static("application/json"));
        if let Some(q) = quem {
            let mut q = header::HeaderValue::from_str(&q).map_err(|_| NAO_CONHECE)?;
            q.set_sensitive(true);
            h.insert(header::AUTHORIZATION, q);
        }
        if corpo.is_some() {
            h.insert(
                header::CONTENT_TYPE,
                header::HeaderValue::from_static("application/x-www-form-urlencoded"),
            );
        }
        let p = Pedido {
            metodo,
            cabecalhos: h,
            corpo: corpo.unwrap_or_default().into_bytes(),
            prazo: PRAZO,
            le: LE,
        };
        saida::manda_como(self.app, u, p, self.s.certificado.as_deref().map(str::as_bytes)).await.map_err(
            |f| match f {
                Falha::Caiu if self.s.certificado.is_none() => SEM_CERTIFICADO,
                f => da_falha(f),
            },
        )
    }

    /// O padrão é a identificação no cabeçalho. Há banco que só lê no corpo, e a regra do OAuth deixa: tenta depois.
    async fn passe(&self) -> Result<String, Recusa> {
        if let Some(t) = guardado(self.clinica, self.versao) {
            return Ok(t);
        }
        let onde: Url = self.s.entrada.parse().map_err(|_| NAO_E_ALI)?;
        let corpo = |mais: &[(&str, &str)]| {
            let mut u = onde.clone();
            u.set_query(None);
            u.query_pairs_mut()
                .extend_pairs([("grant_type", "client_credentials"), ("scope", "pix.read")])
                .extend_pairs(mais);
            u.query().unwrap_or_default().to_owned()
        };
        let basico =
            format!("Basic {}", STANDARD.encode(format!("{}:{}", self.s.identificacao, self.s.segredo)));
        let mut v = self.manda(onde.clone(), Method::POST, Some(basico), Some(corpo(&[]))).await?;
        if matches!(v.status, 400 | 401) {
            let c = corpo(&[("client_id", &self.s.identificacao), ("client_secret", &self.s.segredo)]);
            v = self.manda(onde.clone(), Method::POST, None, Some(c)).await?;
        }
        if !v.certo() {
            let sem_licenca = v.corpo.windows(13).any(|j| j == b"invalid_scope");
            return Err(match v.status {
                _ if sem_licenca => SEM_LICENCA,
                400 | 401 | 403 if self.s.certificado.is_none() => SEM_CERTIFICADO,
                400 | 401 | 403 => NAO_CONHECE,
                _ => do_numero(&v),
            });
        }
        let j: Value = serde_json::from_slice(&v.corpo).map_err(|_| NAO_E_ALI)?;
        let texto = j["access_token"].as_str().ok_or(NAO_E_ALI)?.to_owned();
        let vale = j["expires_in"].as_u64().or_else(|| j["expires_in"].as_str()?.parse().ok()).unwrap_or(0);
        // Um minuto de folga, e nunca mais de uma hora.
        if vale > 90 {
            let ate = Instant::now() + Duration::from_secs((vale - 60).min(3600));
            PASSES
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get_or_insert_default()
                .insert(self.clinica, Passe { versao: self.versao, texto: texto.clone(), ate });
        }
        Ok(texto)
    }

    async fn pega(&self, u: Url) -> Result<Veio, Recusa> {
        let passe = self.passe().await?;
        let v = self.manda(u, Method::GET, Some(format!("Bearer {passe}")), None).await?;
        if !v.certo() && v.status != 404 {
            // Passe cortado antes da hora: o próximo pedido busca outro.
            esquece(self.clinica);
        }
        Ok(v)
    }

    fn onde(&self, resto: &[&str]) -> Result<Url, Recusa> {
        let mut u: Url = self.s.endereco.parse().map_err(|_| NAO_E_ALI)?;
        u.path_segments_mut().map_err(|()| NAO_E_ALI)?.pop_if_empty().push("pix").extend(resto);
        Ok(u)
    }

    /// Todos os Pix deste pedaço de tempo. `com_marca`: só os que vieram de um código.
    async fn lista(
        &self,
        de: OffsetDateTime,
        ate: OffsetDateTime,
        com_marca: bool,
    ) -> Result<Vec<Value>, Recusa> {
        let escreve = |t: OffsetDateTime| {
            t.replace_nanosecond(0).unwrap_or(t).to_offset(time::UtcOffset::UTC).format(&Rfc3339)
        };
        let (de, ate) =
            (escreve(de).map_err(|_| RESPOSTA_ESTRANHA)?, escreve(ate).map_err(|_| RESPOSTA_ESTRANHA)?);
        let onde = self.onde(&[])?;
        let mut sai = vec![];
        for pagina in 0..PAGINAS {
            let mut u = onde.clone();
            u.query_pairs_mut().extend_pairs([
                ("inicio", de.as_str()),
                ("fim", ate.as_str()),
                ("paginacao.paginaAtual", &pagina.to_string()),
                ("paginacao.itensPorPagina", &POR_VEZ.to_string()),
            ]);
            if com_marca {
                u.query_pairs_mut().append_pair("txIdPresente", "true");
            }
            let v = self.pega(u).await?;
            if !v.certo() {
                return Err(do_numero(&v));
            }
            let mut j: Value = serde_json::from_slice(&v.corpo).map_err(|_| RESPOSTA_ESTRANHA)?;
            // Dia sem nenhum Pix vem com a lista vazia, ou sem ela. Sem os parâmetros não é esta API.
            if !j["parametros"].is_object() && !j["pix"].is_array() {
                return Err(RESPOSTA_ESTRANHA);
            }
            let paginas = j["parametros"]["paginacao"]["quantidadeDePaginas"].as_u64().unwrap_or(1);
            if let Value::Array(v) = j["pix"].take() {
                sai.extend(v);
            }
            if u64::from(pagina) + 1 >= paginas {
                return Ok(sai);
            }
        }
        Err(RESPOSTA_ESTRANHA)
    }

    /// Os Pix que entraram neste pedaço de tempo e levavam uma marca.
    pub async fn entrou(&self, de: OffsetDateTime, ate: OffsetDateTime) -> Result<Vec<Entrou>, Recusa> {
        Ok(self.lista(de, ate, true).await?.iter().filter_map(um).collect())
    }

    /// Tudo que caiu, também o que a pessoa mandou direto pela chave.
    pub async fn caiu(&self, de: OffsetDateTime, ate: OffsetDateTime) -> Result<Vec<Caiu>, Recusa> {
        Ok(self.lista(de, ate, false).await?.iter().filter_map(qualquer).collect())
    }

    /// Um Pix só, pelo número dele: quem diz quanto caiu é o banco, nunca a tela.
    pub async fn este(&self, numero: &str) -> Result<Option<Caiu>, Recusa> {
        let v = self.pega(self.onde(&[numero])?).await?;
        if v.status == 404 {
            return Ok(None);
        }
        if !v.certo() {
            return Err(do_numero(&v));
        }
        let j: Value = serde_json::from_slice(&v.corpo).map_err(|_| RESPOSTA_ESTRANHA)?;
        Ok(qualquer(&j).filter(|c| c.numero == numero))
    }
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use serde_json::json;

    #[test]
    fn le_o_que_veio_sem_codigo() {
        let p = json!({ "endToEndId": "E1", "valor": "200.00", "horario": "2026-12-21T10:20:31Z", "infoPagador": " consulta\nda Nair ",
            "pagador": { "cpf": "00000000000", "nome": "NAIR COELHO" } });
        let c = qualquer(&p).unwrap();
        assert_eq!(
            (c.valor, c.marca, c.nome.as_deref(), c.recado.as_deref()),
            (20_000, None, Some("NAIR COELHO"), Some("consultada Nair"))
        );
        assert!(um(&p).is_none(), "sem código não dá baixa sozinho");
    }

    #[test]
    fn valor_vira_centavos_sem_arredondar() {
        assert_eq!(centavos("0.01"), Some(1));
        assert_eq!(centavos("400.50"), Some(40_050));
        assert_eq!(centavos("9999999999.99"), Some(999_999_999_999));
        for t in ["", "1", "1.5", "1.234", "-1.00", ".50", "1,00", "1e3.00", "99999999999.00", " 1.00"] {
            assert_eq!(centavos(t), None, "{t}");
        }
    }

    #[test]
    fn le_o_pix_do_padrao() {
        let p = json!({ "endToEndId": "E12345678202612211020abcdef12345", "txid": "abc123", "valor": "400.50",
            "horario": "2026-12-21T10:20:31.358Z", "infoPagador": "consulta",
            "devolucoes": [{ "id": "1", "status": "NAO_REALIZADO" }] });
        let e = um(&p).unwrap();
        assert_eq!((e.valor, e.marca.as_str(), e.devolvido), (40_050, "abc123", false));
        let mut d = p.clone();
        d["devolucoes"][0]["status"] = json!("DEVOLVIDO");
        assert!(um(&d).unwrap().devolvido);
        for k in ["endToEndId", "txid", "valor", "horario"] {
            let mut s = p.clone();
            s.as_object_mut().unwrap().remove(k);
            assert!(um(&s).is_none(), "sem {k}");
        }
    }
}
