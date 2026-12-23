//! Toda leitura e escrita de clínica passa por `App::tx`. Ela diz ao Postgres de quem é o pedido, e a
//! segurança por linha faz o resto: esquecer um `where clinica_id` não vaza dado de outra clínica.

use std::{
    sync::{
        LazyLock,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use sqlx::{
    AssertSqlSafe, Connection, PgPool, Postgres, Transaction,
    migrate::Migrator,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use uuid::Uuid;

use crate::{App, Resposta, Sessao, desfazer};

pub static MIGRACOES: Migrator = sqlx::migrate!("../../../banco/migracoes");

pub type Tx = Transaction<'static, Postgres>;

static COMECO: LazyLock<Instant> = LazyLock::new(Instant::now);
/// Quando se viu o banco cair pela última vez, em milésimos desde o começo do programa. Zero é nunca.
static QUEDA: AtomicU64 = AtomicU64::new(0);

fn agora_ms() -> u64 {
    u64::try_from(COMECO.elapsed().as_millis()).unwrap_or(u64::MAX).saturating_add(1)
}

/// O banco reiniciou ou a rede cortou: a conexão morreu por fora, sem culpa do pedido.
fn caiu(e: &sqlx::Error) -> bool {
    match e {
        sqlx::Error::Io(_) => true,
        sqlx::Error::Database(e) => matches!(e.code().as_deref(), Some("57P01" | "57P02" | "57P03")),
        _ => false,
    }
}

/// Quem viu a queda avisa, e toda conexão aberta antes dela sai do grupo sem gastar o pedido de mais ninguém.
pub(crate) fn anota_queda(e: &sqlx::Error) {
    if caiu(e) {
        QUEDA.store(agora_ms(), Relaxed);
    }
}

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
                let nasceu = agora_ms().saturating_sub(u64::try_from(m.age.as_millis()).unwrap_or(u64::MAX));
                if nasceu < QUEDA.load(Relaxed) {
                    return Ok(false);
                }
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
        self.comeca(sql).await
    }

    /// Começar de novo não repete nada: se a conexão já estava morta, tenta uma vez com outra.
    async fn comeca(&self, sql: String) -> Resposta<Tx> {
        match self.banco.begin_with(AssertSqlSafe(sql.clone())).await {
            Err(e) if caiu(&e) => {
                anota_queda(&e);
                Ok(self.banco.begin_with(AssertSqlSafe(sql)).await?)
            }
            r => Ok(r?),
        }
    }

    /// A transação de uma pessoa. O que ela mudar fica anotado como um passo, que depois se desfaz.
    ///
    /// # Errors
    /// Quando não há conexão livre a tempo.
    pub async fn tx(&self, s: &Sessao) -> Resposta<Tx> {
        self.tx_anotada(s.clinica.id, Some(s.usuario)).await
    }

    /// A transação do paciente, pelo celular dele. Também vira passo, sem ninguém da equipe como autor.
    ///
    /// # Errors
    /// Quando não há conexão livre a tempo.
    pub async fn tx_do_paciente(&self, clinica: Uuid) -> Resposta<Tx> {
        self.tx_anotada(clinica, None).await
    }

    async fn tx_anotada(&self, clinica: Uuid, quem: Option<Uuid>) -> Resposta<Tx> {
        let Some(passo) = desfazer::abre_passo(clinica) else { return self.tx_da_clinica(clinica).await };
        let quem = quem.map(|q| q.to_string()).unwrap_or_default();
        // Como acima: só uuid formatado entra no texto. Vai tudo na mesma ida.
        let sql = format!(
            "begin; select set_config('app.clinica', '{clinica}', true), set_config('app.passo', '{passo}', true), \
             set_config('app.quem', '{quem}', true)"
        );
        self.comeca(sql).await
    }
}

#[cfg(test)]
mod testes {
    use super::MIGRACOES;

    /// Dois ramos que somam a mesma migração derrubam todos os testes com um erro de chave. Aqui sai o número.
    #[test]
    fn cada_migracao_tem_o_seu_numero() {
        let v: Vec<i64> = MIGRACOES.iter().map(|m| m.version).collect();
        let repetidas: Vec<_> = v.windows(2).filter(|p| p[0] >= p[1]).map(|p| p[1]).collect();
        assert!(repetidas.is_empty(), "número de migração repetido: {repetidas:?}");
    }
}
