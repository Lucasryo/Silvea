//! Mede o Silvea com muita gente ao mesmo tempo. `carga semear` enche o banco, `carga rodar` faz as pessoas
//! trabalharem e diz se passou das metas de `docs/OTIMIZACAO.md`.
// É programa de linha de comando: a saída dele é a tela.
#![allow(clippy::print_stdout)]

mod entrar;
mod medida;
mod rodar;
mod semear;

use std::{collections::HashMap, error::Error, process::ExitCode, str::FromStr};

use uuid::Uuid;

#[global_allocator]
static MEMORIA: mimalloc::MiMalloc = mimalloc::MiMalloc;

pub type Resultado<T> = Result<T, Box<dyn Error + Send + Sync>>;

/// Vale só nos bancos de exemplo e de carga. É a mesma de `banco/exemplo.sql`.
pub const SENHA: &str = "silvea-exemplo";
pub const PIN: &str = "2468";
pub const POR_CLINICA: u32 = 40;
pub const PROFISSIONAIS: u32 = 8;

const AJUDA: &str = "\
carga semear [--clinicas 30] [--pacientes 5000] [--meses 6]
    Enche o banco de SILVEA_BANCO com clínicas de mentira (carga-000, carga-001...). Só entra em banco sem
    clínica de verdade. Rodar de novo renova as sessões e cria o que faltar.

carga rodar [--pessoas 1200] [--segundos 40] [--ritmo 1] [--alvo http://127.0.0.1:8081] [--clinicas 30]
            [--pacientes 5000] [--celulares 120] [--aquecer 10] [--limite-p95-ms 50] [--dominio localhost]
    Cada pessoa abre a tela ao vivo e faz o que o cargo dela faz, um pedido a cada 5 a 10 segundos. Além delas,
    um paciente para cada dez olha a vez dele pelo celular, de meio em meio minuto. --ritmo 2 e --ritmo 5 encurtam a
    pausa. O limite vale para leitura; escrita pode levar o dobro. Sai com erro se passar.

carga rodar --so entrar [--pessoas 1200] [--dentro 200]
    Todo mundo entra no mesmo segundo, e quem já está dentro continua trabalhando.";

/// Id previsível: clínica, tipo de coisa e número. Quem mede sabe os ids sem perguntar ao banco.
#[must_use]
pub fn id(clinica: u32, tipo: u16, n: u64) -> Uuid {
    Uuid::from_fields(
        clinica,
        tipo,
        0x7000,
        &[0x80, 0, 0, 0, (n >> 24) as u8, (n >> 16) as u8, (n >> 8) as u8, n as u8],
    )
}

pub struct Opcoes(HashMap<String, String>);

impl Opcoes {
    fn le(resto: impl Iterator<Item = String>) -> Resultado<Self> {
        let mut m = HashMap::new();
        let mut resto = resto.peekable();
        while let Some(k) = resto.next() {
            let k = k.strip_prefix("--").ok_or_else(|| format!("não entendi {k}"))?.to_owned();
            let v = resto.next().ok_or_else(|| format!("falta o valor de --{k}"))?;
            m.insert(k, v);
        }
        Ok(Self(m))
    }
    pub fn pega<T: FromStr>(&self, k: &str, padrao: T) -> Resultado<T> {
        match self.0.get(k) {
            Some(v) => v.parse().map_err(|_| format!("--{k} {v} não serve").into()),
            None => Ok(padrao),
        }
    }
}

/// Sorteio simples e rápido. Não protege nada, só varia.
pub struct Sorte(u64);
impl Sorte {
    pub fn nova(semente: u64) -> Self {
        Self(semente.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    pub fn ate(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n.max(1)
    }
    pub fn um<'a, T>(&mut self, l: &'a [T]) -> Option<&'a T> {
        l.get(usize::try_from(self.ate(l.len() as u64)).unwrap_or(0))
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    // Compilado junto do servidor, o cliente HTTP vem sem criptografia escolhida, mesmo para falar sem https.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut args = std::env::args().skip(1);
    let r = async {
        match args.next().as_deref() {
            Some("semear") => semear::semear(&Opcoes::le(args)?).await.map(|()| true),
            Some("rodar") => {
                let o = Opcoes::le(args)?;
                match o.pega("so", String::new())?.as_str() {
                    "" => rodar::rodar(&o).await,
                    "entrar" => entrar::entrar(&o).await,
                    outro => Err(format!("--so {outro} não existe").into()),
                }
            }
            _ => Err(AJUDA.into()),
        }
    }
    .await;
    match r {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
