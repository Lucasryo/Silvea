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
    AssertSqlSafe, Connection, PgConnection, PgPool, Postgres, Transaction,
    migrate::{Migrate as _, MigrateError, Migrator},
    postgres::{PgConnectOptions, PgPoolOptions},
};
use uuid::Uuid;

use crate::{App, Resposta, Sessao, desfazer};

pub static MIGRACOES: Migrator = sqlx::migrate!("../../../banco/migracoes");

/// Deixa o banco como este programa precisa, e devolve as migrações que ele tem e este programa não conhece.
///
/// Voltar a versão nunca mexe nos dados, então o programa de antes encontra migração de depois: se todas as que ele não
/// conhece são mais novas que a última dele, está tudo certo, porque migração só acrescenta. Uma desconhecida no meio das
/// dele é outra coisa, banco de outro lugar ou arquivo que sumiu, e aí para.
///
/// # Errors
/// Quando uma migração não entra, ou o banco tem uma que não devia.
pub async fn migra(con: &mut PgConnection, nossas: &Migrator) -> Result<Vec<i64>, MigrateError> {
    // Quem chamou caiu: o banco larga a espera em vez de terminar sozinho uma migração que ninguém anota.
    sqlx::raw_sql("set client_connection_check_interval = '2s'").execute(&mut *con).await?;
    // Um de cada vez, perguntando de tempos em tempos. Parado dentro do banco, o segundo seguraria o índice do primeiro,
    // que espera todo comando mais velho que ele acabar.
    while !sqlx::query_scalar::<_, bool>("select pg_try_advisory_lock(hashtext('silvea migrar'))")
        .fetch_one(&mut *con)
        .await?
    {
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let foi = sobe(con, nossas).await;
    // Se a conexão caiu, a trava foi com ela, e o erro que interessa é o de cima.
    let _ = sqlx::query("select pg_advisory_unlock(hashtext('silvea migrar'))").execute(&mut *con).await;
    foi
}

/// O índice que uma migração sem transação cria. Ver `docs/CONSTRUCAO.md`: uma destas traz um `create index` e mais nada.
fn indice_de(sql: &str) -> Option<String> {
    let linhas = sql.lines().filter(|l| !l.trim_start().starts_with("--"));
    let texto = linhas.collect::<Vec<_>>().join(" ").to_lowercase();
    let (_, depois) = texto.split_once(" index concurrently ")?;
    let nome = depois.trim_start();
    let nome = nome.strip_prefix("if not exists ").unwrap_or(nome).split_whitespace().next()?;
    nome.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_').then(|| nome.to_owned())
}

async fn sobe(con: &mut PgConnection, nossas: &Migrator) -> Result<Vec<i64>, MigrateError> {
    con.ensure_migrations_table(&nossas.table_name).await?;
    let ultima = nossas.iter().map(|m| m.version).max().unwrap_or(0);
    let ja: Vec<i64> =
        con.list_applied_migrations(&nossas.table_name).await?.into_iter().map(|m| m.version).collect();
    // Índice de migração que não consta como feita é resto de uma tentativa interrompida: pela metade, não serve e pesa em
    // toda gravação; inteiro, não dá para saber. Sai, e a migração o faz de novo.
    for nome in nossas
        .iter()
        .filter(|m| m.no_tx && !ja.contains(&m.version))
        .filter_map(|m| indice_de(m.sql.as_str()))
    {
        let existe: bool =
            sqlx::query_scalar("select to_regclass($1) is not null").bind(&nome).fetch_one(&mut *con).await?;
        if existe {
            tracing::info!(indice = nome, "índice de uma migração interrompida: saiu, e vai ser refeito");
            // Só letra, número e `_` passam por `indice_de`.
            sqlx::raw_sql(AssertSqlSafe(format!("drop index concurrently if exists {nome}")))
                .execute(&mut *con)
                .await?;
        }
    }
    let de_depois: Vec<i64> = ja.into_iter().filter(|v| !nossas.version_exists(*v)).collect();
    let aceita = de_depois.iter().all(|v| *v > ultima);
    let mut m = Migrator { migrations: nossas.migrations.clone(), ..Migrator::DEFAULT };
    m.set_ignore_missing(aceita);
    m.run(con).await?;
    Ok(de_depois)
}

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
    #![allow(clippy::unwrap_used)]
    use super::{MIGRACOES, migra};
    use sqlx::{
        SqlSafeStr as _,
        migrate::{MigrateError, Migration, MigrationType, Migrator},
    };

    /// Voltar de versão e depois restaurar a cópia roda o `migrar` do programa velho num banco mais novo.
    #[sqlx::test(migrations = false)]
    async fn aceita_migracao_mais_nova_e_recusa_a_do_meio(banco: sqlx::PgPool) {
        let de = |v: &[i64]| {
            let uma = |v: &i64| {
                let sql = format!("create table t{v} (a int)");
                let sql = sqlx::AssertSqlSafe(sql).into_sql_str();
                Migration::new(*v, "x".into(), MigrationType::Simple, sql, false)
            };
            Migrator::with_migrations(v.iter().map(uma).collect())
        };
        let mut con = banco.acquire().await.unwrap();
        // O banco de prova pode nascer já com as tabelas: aqui o histórico é outro.
        sqlx::raw_sql("create schema prova; set search_path = prova").execute(&mut *con).await.unwrap();
        assert!(migra(&mut con, &de(&[1, 2, 5])).await.unwrap().is_empty());
        assert_eq!(migra(&mut con, &de(&[1, 2])).await.unwrap(), [5], "o de antes aceita a de depois");
        // O que é dele e ainda falta continua entrando.
        assert_eq!(migra(&mut con, &de(&[1, 2, 3])).await.unwrap(), [5]);
        let r = migra(&mut con, &de(&[1, 3, 4])).await;
        assert!(matches!(r, Err(MigrateError::VersionMissing(2))), "{r:?}");
    }

    /// Índice criado com a clínica em uso não cabe numa transação: interrompido, fica um pela metade com o nome do bom, ou
    /// o bom sem a linha no histórico. Nos dois casos rodar o `migrar` de novo tem de bastar, e acabar num índice que vale.
    #[sqlx::test(migrations = false)]
    async fn indice_interrompido_e_refeito(banco: sqlx::PgPool) {
        use sqlx::Connection as _;
        let uma = |v: i64, sql: String, solta: bool| {
            let sql = sqlx::AssertSqlSafe(sql).into_sql_str();
            Migration::new(v, "x".into(), MigrationType::Simple, sql, solta)
        };
        let indice = |v: i64, nome: &str, antes: &str| {
            uma(v, format!("-- no-transaction\n-- Um índice.\n{antes} {nome} on coisas (a);"), true)
        };
        let nossas = Migrator::with_migrations(vec![
            uma(
                1,
                "create table coisas (a int); insert into coisas select generate_series(1, 500)".into(),
                false,
            ),
            indice(2, "coisas_um", "create index concurrently"),
            indice(3, "coisas_dois", "create index concurrently if not exists"),
        ]);
        let so_a_tabela = Migrator::with_migrations(nossas.iter().take(1).cloned().collect());
        // O banco de prova pode nascer já com as tabelas: aqui o histórico é outro.
        sqlx::query("create schema prova").execute(&banco).await.unwrap();
        let opcoes = (*banco.connect_options()).clone().options([("search_path", "prova")]);
        let banco = sqlx::PgPool::connect_with(opcoes.clone()).await.unwrap();
        let mut con = sqlx::PgConnection::connect_with(&opcoes).await.unwrap();
        migra(&mut con, &so_a_tabela).await.unwrap();

        let vale = async |nome: &str| -> Option<bool> {
            sqlx::query_scalar("select indisvalid from pg_index where indexrelid = to_regclass($1)")
                .bind(nome)
                .fetch_optional(&banco)
                .await
                .unwrap()
        };
        for (nome, ate) in [("coisas_um", 2), ("coisas_dois", 3)] {
            let ate = Migrator::with_migrations(nossas.iter().take(ate).cloned().collect());
            for vez in 1..=2 {
                // Alguém no meio de uma gravação segura o índice, e a espera é cortada ali.
                let mut alguem = banco.begin().await.unwrap();
                sqlx::query("insert into coisas values (0)").execute(&mut *alguem).await.unwrap();
                let mut c = sqlx::PgConnection::connect_with(&opcoes).await.unwrap();
                let pid: i32 = sqlx::query_scalar("select pg_backend_pid()").fetch_one(&mut c).await.unwrap();
                let (corre, ()) = tokio::join!(migra(&mut c, &ate), async {
                    for _ in 0..200 {
                        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                        let parado: bool = sqlx::query_scalar(
                            "select exists (select from pg_stat_progress_create_index where pid = $1)",
                        )
                        .bind(pid)
                        .fetch_one(&banco)
                        .await
                        .unwrap();
                        if parado && vale(nome).await == Some(false) {
                            break;
                        }
                    }
                    sqlx::query("select pg_terminate_backend($1)").bind(pid).execute(&banco).await.unwrap();
                });
                assert!(corre.is_err(), "{nome}, {vez}: era para ter caído");
                assert_eq!(vale(nome).await, Some(false), "{nome}, {vez}: ficou pela metade");
                alguem.rollback().await.unwrap();
            }
            let mut c = sqlx::PgConnection::connect_with(&opcoes).await.unwrap();
            migra(&mut c, &ate).await.unwrap();
            assert_eq!(vale(nome).await, Some(true), "{nome}");
        }
        // O índice ficou pronto, e a queda foi antes da linha no histórico.
        sqlx::query("delete from _sqlx_migrations where version > 1").execute(&banco).await.unwrap();
        migra(&mut con, &nossas).await.unwrap();
        assert_eq!((vale("coisas_um").await, vale("coisas_dois").await), (Some(true), Some(true)));
    }

    /// Migração sem transação cujo índice não se acha pelo nome não se repetiria depois de uma queda.
    #[test]
    fn toda_migracao_sem_transacao_diz_o_seu_indice() {
        let nomes: Vec<_> = MIGRACOES
            .iter()
            .filter(|m| m.no_tx)
            .map(|m| (m.version, super::indice_de(m.sql.as_str())))
            .collect();
        assert!(nomes.len() >= 6 && nomes.iter().all(|(_, n)| n.is_some()), "{nomes:?}");
        assert!(nomes.contains(&(194, Some("atendimentos_sem_horario".into()))));
        assert!(nomes.contains(&(198, Some("linhas_que_completaram".into()))));
    }

    /// Dois ramos que somam a mesma migração derrubam todos os testes com um erro de chave. Aqui sai o número.
    #[test]
    fn cada_migracao_tem_o_seu_numero() {
        let v: Vec<i64> = MIGRACOES.iter().map(|m| m.version).collect();
        let repetidas: Vec<_> = v.windows(2).filter(|p| p[0] >= p[1]).map(|p| p[1]).collect();
        assert!(repetidas.is_empty(), "número de migração repetido: {repetidas:?}");
    }
}
