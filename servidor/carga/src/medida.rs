//! Conta e mostra. Um histograma por rota, porque média esconde quem esperou.

use std::{
    collections::BTreeMap,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use hdrhistogram::Histogram;
use reqwest::{Client, Method, StatusCode, header};
use serde_json::Value;
use uuid::Uuid;

use crate::{Resultado, id};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Leitura,
    Escrita,
}

pub struct Linha {
    tempos: Histogram<u64>,
    tipo: Tipo,
    codigos: BTreeMap<u16, u64>,
    bytes: u64,
}

impl Linha {
    pub fn p95(&self) -> f64 {
        ms(&self.tempos, 0.95)
    }
    pub fn erros(&self) -> u64 {
        self.codigos.iter().filter(|(c, _)| falha(**c)).map(|(_, n)| n).sum()
    }
}

pub fn tranca<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn novo() -> Resultado<Histogram<u64>> {
    // Em microssegundos, até dois minutos, com três algarismos de precisão.
    Ok(Histogram::new_with_max(120_000_000, 3)?)
}

pub fn micros(d: Duration) -> u64 {
    u64::try_from(d.as_micros()).unwrap_or(u64::MAX).clamp(1, 120_000_000)
}

pub fn ms(h: &Histogram<u64>, q: f64) -> f64 {
    h.value_at_quantile(q) as f64 / 1000.0
}

pub struct Pedidor {
    pub http: Client,
    pub alvo: String,
    pub dominio: String,
    /// Antes disto é a chegada: conta os erros, mas não os tempos.
    pub vale_desde: Instant,
    pub linhas: Mutex<BTreeMap<&'static str, Linha>>,
    pub erros_na_chegada: AtomicU64,
}

/// Uma pessoa sentada na frente da tela.
pub struct Pessoa {
    pub clinica: u32,
    pub numero: u32,
    pub cookie: String,
    /// O segredo do link, quando é o celular de um paciente.
    pub link: Option<String>,
}

/// O mesmo cálculo de `semear::SESSOES`.
fn segredo(de: &str) -> String {
    nucleo::sessao::resume(de).iter().map(|b| format!("{b:02x}")).collect()
}

impl Pessoa {
    pub fn nova(i: u32, clinicas: u32) -> Self {
        // De sete em sete, para qualquer quantidade de gente ter cargos misturados como numa clínica cheia.
        let (clinica, numero) = (i % clinicas, i / clinicas * 7 % crate::POR_CLINICA + 1);
        let cookie = format!("{}={}", nucleo::sessao::COOKIE, segredo(&format!("carga/{clinica}/{numero}")));
        Self { clinica, numero, cookie, link: None }
    }
    /// Um paciente com o celular na mão. O nome do cookie sai do link, como em `documentos::porta`.
    pub fn no_celular(i: u32, clinicas: u32) -> Self {
        let (clinica, numero) = (i % clinicas, i / clinicas % crate::POR_CLINICA + 1);
        let link = segredo(&format!("carga/{clinica}/link/{numero}"));
        let passe = segredo(&format!("carga/{clinica}/passe/{numero}"));
        Self {
            clinica,
            numero,
            cookie: format!("silvea_p_{}={passe}", &segredo(&link)[..8]),
            link: Some(link),
        }
    }
    pub fn email(&self) -> String {
        format!("u{}@carga-{:03}.exemplo", self.numero, self.clinica)
    }
    pub fn id(&self, tipo: u16, n: u64) -> Uuid {
        id(self.clinica, tipo, n)
    }
}

pub struct Volta {
    pub codigo: u16,
    pub corpo: Value,
    pub etag: Option<String>,
    pub espera: u64,
    pub bruto: usize,
    /// O passo que o pedido gravou, quando dá para voltar atrás.
    pub passo: Option<Uuid>,
}

/// `x-passo` vem como a tela lê: JSON com o que não é letra nem número escrito em `%`.
fn passo(v: &str) -> Option<Uuid> {
    v.contains("%22pode%22%3Atrue").then_some(())?;
    v.split_once("%22id%22%3A%22")?.1.get(..36)?.parse().ok()
}

impl Pedidor {
    pub fn novo(alvo: &str, dominio: String, aquecer: Duration) -> Resultado<Self> {
        Ok(Self {
            // Sem intermediário: o alvo é esta máquina ou o balanceador, nunca um proxy de saída.
            http: Client::builder().no_proxy().tcp_nodelay(true).timeout(Duration::from_secs(60)).build()?,
            alvo: alvo.trim_end_matches('/').into(),
            dominio,
            vale_desde: Instant::now() + aquecer,
            linhas: Mutex::default(),
            erros_na_chegada: AtomicU64::new(0),
        })
    }

    pub fn pedido(&self, p: &Pessoa, metodo: Method, caminho: &str) -> reqwest::RequestBuilder {
        let q = self
            .http
            .request(metodo, format!("{}/api/v1{caminho}", self.alvo))
            .header(header::HOST, format!("carga-{:03}.{}", p.clinica, self.dominio))
            .header(header::COOKIE, &p.cookie)
            .header("x-silvea", "1");
        match &p.link {
            Some(l) => q.header("x-link", l),
            None => q,
        }
    }

    /// `nome` é o que aparece na tabela. O tempo vai do envio até a última letra da resposta.
    pub async fn pede(
        &self,
        p: &Pessoa,
        nome: &'static str,
        metodo: Method,
        caminho: &str,
        corpo: Option<&Value>,
        etag: Option<&str>,
    ) -> Resultado<Volta> {
        let tipo = if metodo == Method::GET { Tipo::Leitura } else { Tipo::Escrita };
        let mut q = self.pedido(p, metodo, caminho);
        if let Some(c) = corpo {
            q = q.json(c);
        }
        if let Some(e) = etag {
            q = q.header(header::IF_NONE_MATCH, e);
        }
        let comeco = Instant::now();
        let r = async {
            let r = q.send().await?;
            let cabeca = |n: header::HeaderName| r.headers().get(n)?.to_str().ok().map(str::to_owned);
            let (codigo, etag) = (r.status().as_u16(), cabeca(header::ETAG));
            let espera = cabeca(header::RETRY_AFTER).and_then(|v| v.parse().ok()).unwrap_or(1);
            let passo = r.headers().get("x-passo").and_then(|v| passo(v.to_str().ok()?));
            let bruto = r.bytes().await?;
            Ok::<_, reqwest::Error>((codigo, etag, espera, passo, bruto))
        }
        .await;
        let durou = comeco.elapsed();
        // 0 é "nem respondeu": conexão recusada, cortada ou passou do tempo.
        let volta = match r {
            Ok((codigo, etag, espera, passo, b)) => Volta {
                codigo,
                etag,
                espera,
                passo,
                bruto: b.len(),
                corpo: if tipo == Tipo::Escrita || codigo < 300 {
                    serde_json::from_slice(&b).unwrap_or(Value::Null)
                } else {
                    Value::Null
                },
            },
            Err(_) => Volta { codigo: 0, etag: None, espera: 1, bruto: 0, passo: None, corpo: Value::Null },
        };
        if comeco < self.vale_desde {
            if falha(volta.codigo) {
                self.erros_na_chegada.fetch_add(1, Relaxed);
            }
            return Ok(volta);
        }
        let mut linhas = tranca(&self.linhas);
        if !linhas.contains_key(nome) {
            linhas.insert(nome, Linha { tempos: novo()?, tipo, codigos: BTreeMap::new(), bytes: 0 });
        }
        if let Some(l) = linhas.get_mut(nome) {
            l.tempos.record(micros(durou))?;
            l.bytes += volta.bruto as u64;
            if volta.codigo >= 400 || volta.codigo == 0 {
                *l.codigos.entry(volta.codigo).or_default() += 1;
            }
        }
        drop(linhas);
        Ok(volta)
    }

    /// O balanceador não deixa `/pronto` passar, então quem diz se há alguém atendendo é `/saude`.
    pub async fn confere_no_ar(&self) -> Resultado<()> {
        match self.http.get(format!("{}/saude", self.alvo)).send().await {
            Ok(r) if r.status().is_success() => Ok(()),
            _ => Err(format!("{} não responde em /saude", self.alvo).into()),
        }
    }

    /// Números por dentro do servidor. Atrás do balanceador não há.
    pub async fn pronto(&self) -> Option<Value> {
        self.http.get(format!("{}/pronto", self.alvo)).send().await.ok()?.json().await.ok()
    }

    /// Mostra a tabela e diz se ficou dentro das metas.
    pub fn mostra(&self, segundos: f64, limite_ms: f64) -> Resultado<bool> {
        let linhas = tranca(&self.linhas);
        println!(
            "\n{:<22} {:>7} {:>7} {:>8} {:>8} {:>8} {:>8} {:>7}  recusas e erros",
            "rota", "pedidos", "por s", "p50 ms", "p95 ms", "p99 ms", "máx ms", "KB"
        );
        let (mut leitura, mut escrita, mut erros) = (novo()?, novo()?, 0);
        let mostra = |nome: &str, h: &Histogram<u64>, kb: f64, resto: &str| {
            println!(
                "{nome:<22} {:>7} {:>7.1} {:>8.1} {:>8.1} {:>8.1} {:>8.1} {kb:>7.1}  {resto}",
                h.len(),
                h.len() as f64 / segundos,
                ms(h, 0.5),
                ms(h, 0.95),
                ms(h, 0.99),
                h.max() as f64 / 1000.0,
            );
        };
        for (nome, l) in linhas.iter() {
            if l.tipo == Tipo::Leitura { &mut leitura } else { &mut escrita }.add(&l.tempos)?;
            erros += l.erros();
            let codigos: Vec<String> = l.codigos.iter().map(|(c, n)| format!("{c}: {n}")).collect();
            mostra(
                nome,
                &l.tempos,
                l.bytes as f64 / 1024.0 / l.tempos.len().max(1) as f64,
                &codigos.join(", "),
            );
        }
        let (rl, re) = (ms(&leitura, 0.95), ms(&escrita, 0.95));
        mostra("toda leitura", &leitura, 0.0, "");
        mostra("toda escrita", &escrita, 0.0, "");
        let chegada = self.erros_na_chegada.load(Relaxed);
        println!(
            "\nleitura p95 {rl:.1} ms (meta {limite_ms:.0}), escrita p95 {re:.1} ms (meta {:.0}), erros {erros}, erros na chegada {chegada}",
            limite_ms * 2.0
        );
        println!("409 é regra da clínica, não erro: horário já ocupado ou alguém mudou antes.");
        Ok(!leitura.is_empty() && rl <= limite_ms && re <= limite_ms * 2.0 && erros == 0)
    }
}

/// O que conta como defeito. 409 é o sistema dizendo que outra pessoa chegou antes.
pub fn falha(codigo: u16) -> bool {
    codigo == 0 || (codigo >= 400 && codigo != StatusCode::CONFLICT.as_u16())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_guarda_passo_que_volta() {
        let id = "0193e000-0000-7000-8000-000000000001";
        let v = |pode| format!("%7B%22id%22%3A%22{id}%22%2C%22peso%22%3A%22leve%22%2C%22pode%22%3A{pode}%7D");
        assert_eq!(passo(&v(true)), id.parse().ok());
        assert_eq!(passo(&v(false)), None);
        assert_eq!(passo(""), None);
    }

    #[test]
    fn cada_celular_tem_o_seu_link() {
        let (a, b) = (Pessoa::no_celular(0, 6), Pessoa::no_celular(6, 6));
        assert!(a.clinica == b.clinica && a.link != b.link && a.cookie != b.cookie);
        assert!(a.cookie.starts_with("silvea_p_") && a.cookie.len() == 9 + 8 + 1 + 64);
    }
}
