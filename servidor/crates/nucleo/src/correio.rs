//! O que a entrada e o carteiro precisam combinar sobre o e-mail da Silvea. Quem pede é a clínica, em `identidade`; quem
//! manda é `plataforma`, a única que alcança a conta de e-mail. Os dois conversam pela tabela `correio`.

use serde_json::Value;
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

/// Avisa a pessoa do que mexeram na conta dela, no endereço que ela já provou que é dela. Sem essa prova, não faz nada.
/// A `chave` diz qual é o aviso: a mesma não entra duas vezes. `horas` é até quando ele ainda serve.
///
/// # Errors
/// Quando o banco não responde.
pub async fn avisa_pessoa(
    tx: &mut Tx,
    usuario: Uuid,
    tipo: &'static str,
    chave: &str,
    dados: Value,
    horas: i32,
) -> Resposta<()> {
    sqlx::query("select avisa_pessoa($1, $2, $3, $4, make_interval(hours => $5))")
        .bind(usuario)
        .bind(tipo)
        .bind(chave)
        .bind(dados)
        .bind(horas)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Mexeram na conta desta pessoa agora: um aviso por vez que acontece, e ele serve por dois dias.
///
/// # Errors
/// Quando o banco não responde.
pub async fn avisa_da_conta(tx: &mut Tx, usuario: Uuid, tipo: &'static str) -> Resposta<()> {
    avisa_pessoa(tx, usuario, tipo, &crate::novo_id().to_string(), serde_json::json!({}), 48).await
}

/// O documento ou o recibo do paciente que acabou de nascer. Onde a clínica não usa o e-mail ao paciente, não faz nada.
///
/// # Errors
/// Quando o banco não responde.
pub async fn avisa_sobre(tx: &mut Tx, tipo: &'static str, alvo: Uuid) -> Resposta<()> {
    sqlx::query("select avisa_sobre($1, $2)").bind(tipo).bind(alvo).execute(&mut **tx).await?;
    Ok(())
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
