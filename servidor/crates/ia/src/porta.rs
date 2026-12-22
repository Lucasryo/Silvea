//! A porta do fornecedor. O resto do sistema só conhece isto: uma pergunta com o formato da resposta, e o som que
//! vira texto. Sem fornecedor configurado, a tela não oferece o que não há.

use std::sync::Arc;

use futures_util::future::BoxFuture;
use serde_json::Value;
use tokio::sync::Semaphore;

pub struct Pergunta {
    /// O que fazer. Fixo por assunto.
    pub sistema: &'static str,
    /// O material, já sem nome nem número de documento.
    pub material: String,
    /// JSON Schema da resposta.
    pub formato: Value,
}

#[derive(Debug, Clone)]
pub struct Respondeu {
    pub valor: Value,
    pub entrada: i32,
    pub saida: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Falha {
    /// Vale tentar de novo daqui a pouco.
    Ocupado,
    /// O fornecedor não quis responder a este material.
    Recusou,
    /// Veio fora do formato, ou pela metade.
    Torto,
    /// Chave errada, sem crédito ou endereço que não responde: quem resolve é quem cuida do servidor.
    Fora,
}

impl Falha {
    #[must_use]
    pub fn recado(self) -> &'static str {
        match self {
            Self::Ocupado => "Muita gente usando agora. Tente de novo em um minuto.",
            Self::Recusou => "Não consegui trabalhar com este texto. Escreva você mesmo desta vez.",
            Self::Torto => "A resposta veio pela metade e foi descartada. Tente de novo.",
            Self::Fora => "O serviço está fora do ar. Já avisamos quem cuida do sistema.",
        }
    }
}

pub trait Cabeca: Send + Sync {
    fn responde(&self, p: Pergunta) -> BoxFuture<'_, Result<Respondeu, Falha>>;
}

/// Uma frase ouvida, contando do começo do pedaço de som.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fala {
    pub de: i32,
    pub ate: i32,
    pub texto: String,
}

pub trait Ouvido: Send + Sync {
    /// Som em WAV de 16 kHz, um canal, 16 bits.
    fn ouve(&self, wav: Vec<u8>) -> BoxFuture<'_, Result<Vec<Fala>, Falha>>;
}

/// O que este servidor tem ligado.
#[derive(Clone)]
pub struct Ia {
    pub cabeca: Option<Arc<dyn Cabeca>>,
    pub ouvido: Option<Arc<dyn Ouvido>>,
    /// Milionésimos de dólar por mil sinais, de entrada e de saída.
    pub precos: (i64, i64),
    /// Conversas com o fornecedor ao mesmo tempo. A fila espera fora do limite das rotas comuns.
    pub(crate) vagas: Arc<Semaphore>,
    pub(crate) vagas_do_ouvido: Arc<Semaphore>,
}

impl Ia {
    #[must_use]
    pub fn nova(cabeca: Option<Arc<dyn Cabeca>>, ouvido: Option<Arc<dyn Ouvido>>) -> Self {
        Self {
            cabeca,
            ouvido,
            precos: (0, 0),
            vagas: Arc::new(Semaphore::new(32)),
            vagas_do_ouvido: Arc::new(Semaphore::new(8)),
        }
    }

    pub(crate) fn custo(&self, r: &Respondeu) -> i64 {
        (i64::from(r.entrada) * self.precos.0 + i64::from(r.saida) * self.precos.1) / 1000
    }
}
