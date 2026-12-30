//! Provisório: o de verdade vem do outro ramo.
use nucleo::Resposta;
use uuid::Uuid;

use crate::Casa;

pub async fn pergunta(_casa: &Casa, _clinica: Uuid) -> Resposta<()> {
    Ok(())
}
