//! O registro em arquivo, um por dia, 14 dias. Leva nome de aparelho, endereço da rede da clínica e tamanho.
//! Nunca leva paciente, número de acesso nem nome de arquivo: quem lê é o suporte.

use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use chrono::{Days, Local};
use serde::Serialize;

const DIAS: u64 = 14;
const NA_TELA: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Peso {
    Normal,
    Atencao,
}

#[derive(Debug, Clone, Serialize)]
pub struct Linha {
    pub quando: chrono::DateTime<Local>,
    pub peso: Peso,
    pub texto: String,
    /// Quantas vezes seguidas aconteceu. Aparelho que insiste não empurra o resto para fora da tela.
    pub vezes: u32,
}

#[derive(Debug)]
pub struct Registro {
    pasta: PathBuf,
    ultimas: Mutex<VecDeque<Linha>>,
}

impl Registro {
    pub fn novo(pasta: PathBuf) -> Self {
        Self { pasta, ultimas: Mutex::new(VecDeque::new()) }
    }

    pub fn diz(&self, texto: impl Into<String>) {
        self.anota(Peso::Normal, &texto.into());
    }

    pub fn avisa(&self, texto: impl Into<String>) {
        self.anota(Peso::Atencao, &texto.into());
    }

    fn anota(&self, peso: Peso, texto: &str) {
        let agora = Local::now();
        // O texto pode trazer o que o aparelho escreveu: sem quebra de linha, ninguém inventa uma linha do registro.
        let texto: String = texto.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let arquivo = self.pasta.join(format!("ponte-{}.log", agora.format("%Y-%m-%d")));
        let mut o = OpenOptions::new();
        o.append(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        if let Ok(mut f) = o.open(arquivo) {
            let marca = if peso == Peso::Atencao { "AVISO " } else { "" };
            // Registro que não grava não para o trabalho.
            let _ = writeln!(f, "{} {marca}{texto}", agora.format("%Y-%m-%dT%H:%M:%S%:z"));
        }
        let mut u = self.ultimas.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(l) = u.back_mut().filter(|l| l.texto == texto) {
            l.quando = agora;
            l.vezes += 1;
            return;
        }
        if u.len() == NA_TELA {
            u.pop_front();
        }
        u.push_back(Linha { quando: agora, peso, texto, vezes: 1 });
    }

    /// As últimas, da mais nova para a mais antiga.
    pub fn ultimas(&self) -> Vec<Linha> {
        self.ultimas.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().cloned().collect()
    }

    pub fn limpa(&self) {
        let Some(corte) = Local::now().date_naive().checked_sub_days(Days::new(DIAS)) else { return };
        let corte = format!("ponte-{}.log", corte.format("%Y-%m-%d"));
        for a in fs::read_dir(&self.pasta).into_iter().flatten().flatten() {
            let nome = a.file_name().to_string_lossy().into_owned();
            if nome.starts_with("ponte-") && nome.ends_with(".log") && nome < corte {
                let _ = fs::remove_file(a.path());
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn repetido_junta_e_quebra_de_linha_nao_passa() {
        let p = std::env::temp_dir().join(format!("ponte-reg-{}", uuid::Uuid::now_v7()));
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("ponte-2020-01-01.log"), "velho").unwrap();
        let r = Registro::novo(p.clone());
        r.avisa("um\n2026 falso");
        r.avisa("um\n2026 falso");
        r.diz("dois");
        let u = r.ultimas();
        assert_eq!((u.len(), u[0].texto.as_str(), u[1].vezes), (2, "dois", 2));
        r.limpa();
        let arquivos: Vec<_> = fs::read_dir(&p).unwrap().flatten().collect();
        assert_eq!(arquivos.len(), 1);
        assert_eq!(fs::read_to_string(arquivos[0].path()).unwrap().lines().count(), 3);
        fs::remove_dir_all(p).unwrap();
    }
}
