//! A porta de quem emite a nota. O sistema nacional recebe a DPS (a declaração da clínica) e devolve a NFS-e.
//!
//! Hoje só existe o [`Desligado`]: a nota é montada, numerada, assinada quando há certificado e espera na fila. Para
//! ligar o de verdade falta quem implemente [`Emissor`] sobre a API do governo (HTTPS com o certificado da empresa na
//! conexão, DPS comprimida em gzip e base64 dentro de um JSON) e uma clínica com certificado para provar no ambiente
//! de teste. Nada aqui foi provado contra o servidor do governo.

use std::{future::Future, pin::Pin};

use time::OffsetDateTime;
use uuid::Uuid;

pub type Futuro<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Uma DPS pronta para ir.
#[derive(Debug, Clone)]
pub struct Envio {
    pub clinica: Uuid,
    /// 1 é de verdade, 2 é teste.
    pub ambiente: i16,
    /// O nome dela no governo: `DPS` e mais 42 algarismos.
    pub id_dps: String,
    pub xml: String,
    /// Já tentou antes: pode ter chegado, com a resposta perdida no caminho. Pergunte por `id_dps` antes de mandar.
    pub de_novo: bool,
}

/// O pedido de cancelamento.
#[derive(Debug, Clone)]
pub struct Volta {
    pub clinica: Uuid,
    pub ambiente: i16,
    pub chave: String,
    pub xml: String,
}

#[derive(Debug, Clone)]
pub struct Emitida {
    /// 50 posições.
    pub chave: String,
    pub numero: String,
    pub xml: String,
    pub em: OffsetDateTime,
}

/// Por que não saiu.
#[derive(Debug, Clone)]
pub enum Falha {
    /// O governo leu e disse não. Mandar igual dá na mesma: alguém corrige.
    Recusada { codigo: String, texto: String },
    /// Nem chegou a sair: não achou o servidor, a conexão não abriu. Tenta de novo sozinho.
    NaoSaiu(String),
    /// Saiu, e a resposta não veio. Pode ter dado certo: a nota não sai da fila até alguém perguntar.
    SemResposta(String),
}

pub trait Emissor: Send + Sync {
    /// Há quem emita? Desligado, a nota fica na fila e a tela diz o que falta.
    fn ligado(&self) -> bool;
    fn emite<'a>(&'a self, e: &'a Envio) -> Futuro<'a, Result<Emitida, Falha>>;
    /// Devolve o arquivo do cancelamento aceito. Nota que o governo já tinha cancelado também é sim: a resposta de
    /// antes pode ter se perdido.
    fn cancela<'a>(&'a self, v: &'a Volta) -> Futuro<'a, Result<String, Falha>>;
}

/// Ninguém emite.
pub struct Desligado;

impl Emissor for Desligado {
    fn ligado(&self) -> bool {
        false
    }
    fn emite<'a>(&'a self, _: &'a Envio) -> Futuro<'a, Result<Emitida, Falha>> {
        Box::pin(async { Err(Falha::NaoSaiu("emissor desligado".into())) })
    }
    fn cancela<'a>(&'a self, _: &'a Volta) -> Futuro<'a, Result<String, Falha>> {
        Box::pin(async { Err(Falha::NaoSaiu("emissor desligado".into())) })
    }
}
