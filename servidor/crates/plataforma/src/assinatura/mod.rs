//! A mensalidade que a clínica assina. A clínica nasce em teste e paga já de dentro; quem cobra é o fornecedor, na página
//! dele, e o cartão nunca passa por aqui. Quem decide se pagou é a pergunta ao fornecedor: o aviso só apressa a pergunta,
//! e a volta do navegador não libera nada. Só para leitura, quem decide é uma pessoa da Silvea.

mod aplica;
pub mod chega;
pub mod conta;
pub mod cupons;
mod fornecedor;
pub mod mudanca;
pub mod painel;
pub mod rotas;
mod stripe;
pub mod trabalha;

pub use conta::{Conta, anota, conta};
