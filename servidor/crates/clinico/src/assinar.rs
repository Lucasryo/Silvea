//! Assinar vários de uma vez. Quem recebe o pedido é `documentos`, que junta os documentos na mesma lista.

use assinatura::Caneta;
use nucleo::{App, Resposta, Sessao};
use uuid::Uuid;

pub use crate::avisos::Ciente;
pub use crate::trechos::das_receitas as trechos_das_receitas;
use crate::{infusao, receitas};

/// Assina uma receita que a pessoa já conferiu. O PIN já passou e o certificado já está aberto. `true` quando alguma
/// folha só vale no papel e espera a caneta.
///
/// # Errors
/// Os mesmos de `POST /receitas/{id}/assinar`.
pub async fn assina_receita(
    app: &App,
    s: &Sessao,
    id: Uuid,
    versao: i32,
    cientes: &[Ciente],
    caneta: &Caneta,
) -> Resposta<bool> {
    Box::pin(receitas::assina_com(app, s, id, versao, cientes, caneta)).await.map(|r| r.sai_em_papel())
}

/// A mesma coisa para a folha de infusão.
///
/// # Errors
/// Os mesmos de `POST /infusoes/{id}/assinar`.
pub async fn assina_infusao(
    app: &App,
    s: &Sessao,
    id: Uuid,
    versao: i32,
    cientes: &[Ciente],
    caneta: &Caneta,
) -> Resposta<()> {
    Box::pin(infusao::assina_com(app, s, id, versao, cientes, caneta)).await.map(drop)
}
