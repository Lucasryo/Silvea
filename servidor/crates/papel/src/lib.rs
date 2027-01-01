//! Todo papel do Silvea. Recebe dados com tipo e devolve o PDF. Sem banco e sem rota.
//!
//! ```no_run
//! # async fn f() -> Result<(), papel::Erro> {
//! let folha = papel::exemplos::comprovante();
//! let pdf: Vec<u8> = papel::imprime(folha).await?;
//! # Ok(()) }
//! ```
//!
//! [`exemplos`] tem uma folha pronta de cada peça: é por ela que se aprende a preencher.
//!
//! Texto de pessoa entra como dado, num arquivo JSON que o modelo lê. Nunca vira código do modelo: `#`, `$` e
//! `\` saem escritos como foram digitados.

mod dados;
pub mod escrita;
pub mod exemplos;
mod guia;
mod limpeza;
mod mundo;

use std::{sync::OnceLock, time::Duration};

pub use dados::*;
pub use guia::{CampoDaGuia, Guia, Guias, LinhaDoRosto, Rosto, SecaoDaGuia};
use tokio::sync::Semaphore;

#[derive(Debug, thiserror::Error)]
pub enum Erro {
    /// Letra que nenhuma fonte daqui desenha, quase sempre emoji. No papel ela viraria um quadrado vazio, e em
    /// receita isso não pode acontecer sem ninguém ver.
    #[error("A letra \"{0}\" não sai no papel. Tire do texto e tente de novo.")]
    LetraSemDesenho(char),
    #[error("Texto demais para um papel só.")]
    Grande,
    #[error("Muitos papéis sendo feitos agora. Tente de novo em instantes.")]
    Ocupado,
    /// Defeito nosso, no modelo. O texto vai para o registro e não leva dado do paciente.
    #[error("papel: {0}")]
    Modelo(String),
}

/// Mais que isto de texto não é um papel de clínica.
const MAIOR: usize = 6 * 1024 * 1024;
/// Quanto um pedido espera a vez antes de ouvir que está cheio.
const ESPERA: Duration = Duration::from_secs(10);

/// Desenhar ocupa um núcleo inteiro. Metade da máquina fica sempre livre para a agenda e o atendimento.
fn vagas() -> &'static Semaphore {
    static VAGAS: OnceLock<Semaphore> = OnceLock::new();
    VAGAS.get_or_init(|| {
        let nucleos = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        Semaphore::new((nucleos / 2).max(1))
    })
}

/// Desenha fora das tarefas do servidor, com vaga limitada. Nunca chame com transação aberta.
pub async fn imprime(folha: Folha) -> Result<Vec<u8>, Erro> {
    let vaga = tokio::time::timeout(ESPERA, vagas().acquire()).await.map_err(|_| Erro::Ocupado)?;
    let _vaga = vaga.map_err(|_| Erro::Ocupado)?;
    tokio::task::spawn_blocking(move || desenha(&folha))
        .await
        .unwrap_or_else(|e| Err(Erro::Modelo(format!("parou no meio: {}", e.is_panic()))))
}

/// O mesmo que [`imprime`], na linha de execução de quem chama. Para teste e tarefa que já está fora do caminho.
pub fn desenha(folha: &Folha) -> Result<Vec<u8>, Erro> {
    let pdf = mundo::desenha(folha);
    // O Typst guarda cada conta feita para o caso de repetir. Fica o que os últimos papéis usaram, que é o modelo
    // já lido; o resto, com o texto das pessoas, sai da memória.
    comemo::evict(2);
    pdf
}

/// Já deixa fontes e modelos lidos, para o primeiro papel do dia sair no mesmo tempo dos outros.
pub fn aquece() {
    let _ = desenha(&exemplos::receita());
}
