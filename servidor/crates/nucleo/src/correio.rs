//! O que a entrada e o carteiro precisam combinar sobre o e-mail da Silvea. Quem pede é a clínica, em `identidade`; quem
//! manda é `plataforma`, a única que alcança a conta de e-mail. Os dois conversam pela tabela `correio`.

use uuid::Uuid;

use crate::{App, Resposta, banco::Tx, sessao::resume};

/// Quanto valem o link da senha nova e o código que confirma o endereço, em minutos.
pub const LINK_MIN: i32 = 30;
pub const CODIGO_MIN: i32 = 15;

/// O resumo do código leva a pessoa junto: o mesmo número de duas pessoas não é o mesmo resumo.
#[must_use]
pub fn resume_codigo(usuario: Uuid, codigo: &str) -> [u8; 32] {
    resume(&format!("{usuario} {codigo}"))
}

impl App {
    /// Existe quem mande e-mail? Desligado, a tela não oferece o que não vai chegar.
    ///
    /// # Errors
    /// Quando o banco não responde.
    pub async fn correio_ligado(&self, tx: &mut Tx) -> Resposta<bool> {
        if self.config.correio_pasta.is_some() {
            return Ok(true);
        }
        Ok(sqlx::query_scalar("select correio_ligado()").fetch_one(&mut **tx).await?)
    }
}
