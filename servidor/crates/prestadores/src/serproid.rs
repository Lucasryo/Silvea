//! O que o SerproID faz diferente, lido em serproid.serpro.gov.br/manual-integracao em 01/01/2027: no máximo cinco resumos
//! por pedido, e a autorização se devolve apagando a sessão.

use nucleo::saida::Method;

use crate::{Jeito, Solta, padrao};

pub const JEITO: Jeito = Jeito {
    solta: Some(|_| Solta {
        metodo: Method::DELETE,
        caminho: "/signature-session-authorization",
        corpo: None,
    }),
    por_vez: 5,
    ..padrao::JEITO
};
