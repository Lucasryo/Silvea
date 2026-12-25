//! O que fica guardado entre uma ligada e outra: com quem a Ponte está pareada, a chave e a última configuração.

use std::io;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::lugar::{self, Lugar};
use crate::nuvem::Config;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pareado {
    pub endereco: String,
    pub ponte_id: String,
    pub clinica: String,
    pub desde: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct Guarda {
    lugar: Lugar,
}

impl Guarda {
    pub fn nova(lugar: Lugar) -> Self {
        Self { lugar }
    }

    /// A chave mora sozinha, num arquivo que só a conta do serviço lê, para nunca sair junto num pacote de suporte.
    fn chave_em(&self) -> PathBuf {
        self.lugar.arquivo("chave")
    }

    pub fn pareado(&self) -> Option<(Pareado, String)> {
        let p = lugar::le_json(&self.lugar.arquivo("pareado.json"))?;
        let chave = std::fs::read_to_string(self.chave_em()).ok()?.trim().to_owned();
        (!chave.is_empty()).then_some((p, chave))
    }

    /// Só o endereço, mesmo sem chave: é por ele que se sabe de quem é o que está na fila.
    pub fn de_quem(&self) -> Option<Pareado> {
        lugar::le_json(&self.lugar.arquivo("pareado.json"))
    }

    pub fn pareia(&self, p: &Pareado, chave: &str) -> io::Result<()> {
        if self.de_quem().is_none_or(|de| de.endereco != p.endereco) {
            // Outra clínica: nada da anterior pode sobrar.
            for a in ["config.json", "lista.json", "pastas.json", "vistos.json"] {
                lugar::apaga(&self.lugar.arquivo(a))?;
            }
        }
        lugar::grava(&self.chave_em(), chave.as_bytes())?;
        lugar::grava_json(&self.lugar.arquivo("pareado.json"), p)
    }

    pub fn config(&self) -> Option<Config> {
        lugar::le_json(&self.lugar.arquivo("config.json"))
    }

    pub fn guarda_config(&self, c: &Config) -> io::Result<()> {
        lugar::grava_json(&self.lugar.arquivo("config.json"), c)
    }

    /// Pastas que alguém permitiu neste computador. Vem daqui e nunca da rede: quem entrar na Silvea com a senha de
    /// outra pessoa não ganha os arquivos da máquina.
    pub fn permitidas(&self) -> Vec<String> {
        lugar::le_json(&self.lugar.arquivo("permitidas.json")).unwrap_or_default()
    }

    pub fn permite(&self, caminho: &str, sim: bool) -> io::Result<()> {
        let mut v = self.permitidas();
        v.retain(|c| c != caminho);
        if sim {
            v.push(caminho.to_owned());
        }
        lugar::grava_json(&self.lugar.arquivo("permitidas.json"), &v)
    }
}
