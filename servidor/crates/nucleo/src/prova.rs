//! A senha dada por outra pessoa abre a conta, e não a identidade. Até a pessoa dizer que é ela, o que só ela pode abrir
//! fica fechado. Como se diz, está em `identidade/src/prova.rs`; o PIN de antes, certo, também diz.

use axum::http::StatusCode;
use sqlx::AssertSqlSafe;

use crate::{Erro, Resposta, Sessao, banco::Tx};

/// O recado que a tela troca pela janela de confirmar.
#[must_use]
pub fn falta_prova() -> Erro {
    Erro::Recusa {
        status: StatusCode::FORBIDDEN,
        codigo: "prove_que_e_voce",
        mensagem: "Confirme que é você para continuar. A sua senha foi dada por outra pessoa.".into(),
        espera: None,
    }
}

/// Quem ainda não disse que é ela. Outra pessoa deu a senha, e a espera, se houver, não terminou.
pub(crate) const FALTA_PROVA: &str = "select from provas_pendentes where dada_por is not null \
     and (libera_em is null or libera_em > now())";

/// Anotação sigilosa e mapa das relações: a autora é quem escreveu, e não quem tem a senha dela.
///
/// # Errors
/// `prove_que_e_voce` enquanto a pessoa não provou, ou quando o banco não responde.
pub async fn exige_prova(tx: &mut Tx, s: &Sessao) -> Resposta<()> {
    let falta: bool =
        sqlx::query_scalar(AssertSqlSafe(format!("select exists ({FALTA_PROVA} and usuario_id = $1)")))
            .bind(s.usuario)
            .fetch_one(&mut **tx)
            .await?;
    if falta { Err(falta_prova()) } else { Ok(()) }
}
