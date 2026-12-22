//! Quem leu o prontuário entra no histórico, sem ida extra ao banco: a anotação vai no mesmo comando da
//! leitura (`anota_leitura`). A resposta só sai com a anotação gravada: sem registro, não há leitura. Custa
//! uma espera de disco por pessoa, prontuário e hora.

use std::{sync::LazyLock, time::Duration};

use moka::future::Cache;
use nucleo::{Resposta, Sessao, banco::Tx};
use uuid::Uuid;

/// Pessoa, o que ela abriu e a hora. Só poupa o banco: quem garante uma linha por hora é a chave da tabela.
type Chave = (Uuid, Uuid, u64);

static LIDOS: LazyLock<Cache<Chave, ()>> =
    LazyLock::new(|| Cache::builder().max_capacity(50_000).time_to_live(Duration::from_secs(3600)).build());

pub struct Leitura {
    chave: Chave,
    /// Vai para a consulta: verdadeiro pede a anotação.
    pub nova: bool,
}

/// `alvo` é o que foi aberto: atendimento, receita ou paciente.
pub async fn comeca(s: &Sessao, alvo: Uuid) -> Leitura {
    let hora =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 3600);
    let chave = (s.usuario, alvo, hora);
    Leitura { chave, nova: LIDOS.get(&chave).await.is_none() }
}

impl Leitura {
    /// Fecha a transação da leitura, com a anotação quando ela é nova.
    ///
    /// # Errors
    /// Quando o banco não fecha. O prontuário não é entregue.
    pub async fn fecha(self, tx: Tx) -> Resposta<()> {
        tx.commit().await?;
        if self.nova {
            LIDOS.insert(self.chave, ()).await;
        }
        Ok(())
    }
}
