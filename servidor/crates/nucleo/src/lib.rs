//! Núcleo do Silvea: o que toda área usa. Clínica pelo endereço, sessão, permissão, módulos,
//! transação isolada por clínica, eventos ao vivo, histórico e controle de carga.

pub mod auditoria;
pub mod banco;
pub mod clinica;
pub mod cofre;
pub mod desfazer;
pub mod erro;
pub mod estado;
pub mod eventos;
pub mod fator;
pub mod limites;
pub mod medidas;
pub mod modulos;
pub mod ordem;
pub mod permissao;
pub mod registros;
pub mod senha;
pub mod sessao;
pub mod vigia;

pub use erro::{Erro, Resposta};
pub use estado::{App, Config};
pub use permissao::{Cargo, Permissao};
pub use sessao::Sessao;

/// Id novo, em ordem de criação: o índice cresce na ponta e cabe em cache.
#[must_use]
pub fn novo_id() -> uuid::Uuid {
    uuid::Uuid::now_v7()
}
