//! Toda leitura e escrita de clínica passa por `App::tx`. Ela diz ao Postgres de quem é o pedido, e a
//! segurança por linha faz o resto: esquecer um `where clinica_id` não vaza dado de outra clínica.

use std::time::Duration;

use sqlx::{
    AssertSqlSafe, Connection, PgPool, Postgres, Transaction,
    migrate::Migrator,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use uuid::Uuid;

use crate::{App, Resposta, Sessao};

pub static MIGRACOES: Migrator = sqlx::migrate!("../../../banco/migracoes");

pub type Tx = Transaction<'static, Postgres>;

/// # Errors
/// Quando o banco não responde.
pub async fn conecta(opcoes: PgConnectOptions, conexoes: u32) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(conexoes)
        .min_connections(conexoes.min(4))
        // Sem conexão em 2 segundos é sinal de banco cheio: melhor avisar do que empilhar.
        .acquire_timeout(Duration::from_secs(2))
        // Sem isto, cada pedido paga uma ida ao banco só para perguntar se a conexão está viva. Conexão que
        // caiu sai do grupo ao ser devolvida; a que ficou parada é conferida antes do uso.
        .test_before_acquire(false)
        .before_acquire(|con, m| {
            Box::pin(async move {
                if m.idle_for > Duration::from_secs(30) {
                    con.ping().await?;
                }
                Ok(true)
            })
        })
        .after_connect(|con, _| {
            Box::pin(async move {
                sqlx::raw_sql(
                    "set role silvea_app; set statement_timeout = '5s'; set lock_timeout = '2s'; \
                     set idle_in_transaction_session_timeout = '10s'",
                )
                .execute(con)
                .await?;
                Ok(())
            })
        })
        .connect_with(opcoes)
        .await
}

impl App {
    /// Abre a transação já presa à clínica, numa ida só ao banco.
    ///
    /// # Errors
    /// Quando não há conexão livre a tempo.
    pub async fn tx_da_clinica(&self, clinica: Uuid) -> Resposta<Tx> {
        // Uuid formatado só tem hexadecimal e traço: não há texto de fora neste comando.
        let sql = format!("begin; select set_config('app.clinica', '{clinica}', true)");
        Ok(self.banco.begin_with(AssertSqlSafe(sql)).await?)
    }

    /// # Errors
    /// Quando não há conexão livre a tempo.
    pub async fn tx(&self, s: &Sessao) -> Resposta<Tx> {
        self.tx_da_clinica(s.clinica.id).await
    }
}
