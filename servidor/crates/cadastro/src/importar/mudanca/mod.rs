//! A mudança inteira: a clínica solta o que o sistema antigo exportou, e a Silvea lê, confere, faz entrar, prova e desfaz.

mod abre;
pub mod amostra;
mod anda;
pub mod classifica;
mod confere;
pub mod entra;
mod formas;
pub mod linha;
mod midias;
pub mod papel;
mod pedacos;
mod prova;
mod quem;
mod recebe;
pub mod rotas;
pub mod tipos;
pub mod trazidos;

pub use tipos::e_clinico;
