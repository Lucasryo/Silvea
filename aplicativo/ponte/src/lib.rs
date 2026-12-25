//! A Ponte: liga os aparelhos do consultório à Silvea. Só fala para fora, por https, e nunca abre porta para a internet.
//!
//! Regra de tudo aqui: o que o aparelho mandou vai para o disco antes do "recebi", e só sai do disco depois do
//! "recebi" da Silvea. Desligar o computador no meio de qualquer passo não perde nada.

pub mod diagnostico;
pub mod dicom;
pub mod fila;
pub mod guarda;
pub mod lista;
pub mod lugar;
pub mod nuvem;
pub mod pasta;
pub mod ponte;
pub mod registro;
pub mod servico;
pub mod tela;

/// A versão que vai na batida e aparece na tela.
pub const VERSAO: &str = env!("CARGO_PKG_VERSION");
