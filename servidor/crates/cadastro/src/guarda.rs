//! Onde os bytes dos arquivos moram. Hoje é o próprio Postgres, em pedaços, por três motivos: a cópia de segurança é
//! uma só e nunca tem ficha sem arquivo nem arquivo sem ficha; a separação entre clínicas é a mesma das outras
//! tabelas; e não há mais um serviço para pagar, vigiar e proteger. Uma clínica de 1200 pessoas junta uns 100 GB em
//! cinco anos, que o Postgres carrega bem: o pedaço fica fora da linha e ninguém o lê sem pedir.
//!
//! Se um dia pesar, o caminho é um valor novo em `anexos.onde` e um braço a mais nas duas funções daqui: o que entrou
//! antes continua abrindo de onde está, e nada fora deste arquivo muda.

use nucleo::{App, Erro, Resposta};
use uuid::Uuid;

/// Meio mega: enche rápido, cabe na memória e uma transação grava em milissegundos.
pub const PEDACO: usize = 512 << 10;

/// Grava um pedaço, na própria transação: quem envia pelo celular não segura conexão entre um e outro.
pub async fn poe(app: &App, clinica: Uuid, anexo: Uuid, n: i32, bytes: &[u8]) -> Resposta<()> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    sqlx::query("insert into anexo_pedacos (clinica_id, anexo_id, n, bytes) values ($1, $2, $3, $4)")
        .bind(clinica)
        .bind(anexo)
        .bind(n)
        .bind(bytes)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn le(app: &App, clinica: Uuid, anexo: Uuid, onde: &str, n: i32) -> Resposta<Vec<u8>> {
    if onde != "banco" {
        return Err(Erro::Interno(format!("arquivo guardado em {onde}")));
    }
    let mut tx = app.tx_da_clinica(clinica).await?;
    let b: Option<Vec<u8>> =
        sqlx::query_scalar("select bytes from anexo_pedacos where anexo_id = $1 and n = $2")
            .bind(anexo)
            .bind(n)
            .fetch_optional(&mut *tx)
            .await?;
    tx.commit().await?;
    b.ok_or_else(|| Erro::Interno("falta um pedaço do arquivo".into()))
}
