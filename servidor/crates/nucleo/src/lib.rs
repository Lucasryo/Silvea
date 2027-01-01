//! Núcleo do Silvea: o que toda área usa. Clínica pelo endereço, sessão, permissão, módulos,
//! transação isolada por clínica, eventos ao vivo, histórico e controle de carga.

pub mod areas;
pub mod auditoria;
pub mod banco;
pub mod bicho;
pub mod chave;
pub mod clinica;
pub mod cofre;
pub mod correio;
pub mod desfazer;
pub mod diario;
pub mod erro;
pub mod estado;
pub mod eventos;
pub mod fator;
pub mod hora;
pub mod limites;
pub mod limites_plano;
pub mod medidas;
pub mod modulos;
pub mod ocupacao;
pub mod ordem;
pub mod permissao;
pub mod prazos;
pub mod prova;
pub mod registros;
pub mod saida;
pub mod senha;
pub mod sessao;
pub mod tentativas;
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

/// Todo texto que alguém escreveu passa por aqui antes de entrar na página.
#[must_use]
pub fn seguro(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            '\'' => s.push_str("&#39;"),
            c => s.push(c),
        }
    }
    s
}
