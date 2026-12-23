//! Até onde vai o plano da clínica, com a exceção que foi combinada só com ela. A conta mora no banco, na migração
//! `0073_limites.sql`; aqui ficam os nomes e o que acontece quando passa.
//!
//! Limite nunca impede atender, ler, prescrever, assinar nem cobrar. Por isso ninguém consulta esta conta nesses
//! caminhos: `pessoas`, `profissionais`, `avisos` e `ia_mes` barram por gatilho, na tabela de cada um, e o resto avisa
//! ou espera.

use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::Resposta;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Passou {
    /// Não faz mais um. O que já existe continua.
    Barra,
    /// Só conta e avisa.
    Avisa,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Limite {
    pub id: &'static str,
    pub nome: &'static str,
    pub passou: Passou,
    /// O que acontece ao passar, para a tela dizer antes.
    pub texto: &'static str,
}

const fn l(id: &'static str, nome: &'static str, passou: Passou, texto: &'static str) -> Limite {
    Limite { id, nome, passou, texto }
}

/// Na ordem da tela, a mesma de `limites_que_existem()` no banco. O teste compara.
pub const LIMITES: &[Limite] = &[
    l(
        "pessoas",
        "Pessoas com acesso",
        Passou::Barra,
        "Não dá para criar outro acesso. Quem já entra continua.",
    ),
    l(
        "profissionais",
        "Profissionais",
        Passou::Barra,
        "Não dá para pôr outro profissional. Os de hoje continuam.",
    ),
    l(
        "arquivos_mb",
        "Espaço para arquivos, em MB",
        Passou::Avisa,
        "Só avisa. Exame e documento entram sempre.",
    ),
    l(
        "mensagens_mes",
        "Mensagens no mês",
        Passou::Barra,
        "As automáticas esperam o mês virar. A que alguém manda sai.",
    ),
    l(
        "chamadas_dia",
        "Chamadas de outros sistemas no dia",
        Passou::Barra,
        "O outro sistema espera o dia virar.",
    ),
    l(
        "avisos",
        "Avisos para outros sistemas",
        Passou::Barra,
        "Não dá para criar outro. Os de hoje continuam.",
    ),
    l("ia_mes", "Ajudas da IA no mês", Passou::Barra, "A ajuda para até o mês virar. O trabalho segue."),
];

#[must_use]
pub fn acha(id: &str) -> Option<&'static Limite> {
    LIMITES.iter().find(|l| l.id == id)
}

#[derive(Debug, Clone, Serialize)]
pub struct Conta {
    #[serde(flatten)]
    pub limite: Limite,
    pub usado: i64,
    /// Nulo é sem limite.
    pub teto: Option<i32>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub renova_em: Option<OffsetDateTime>,
}

/// Todos os limites da clínica da transação.
pub async fn contas(tx: &mut PgConnection) -> Resposta<Vec<Conta>> {
    let l: Vec<(String, i64, Option<i32>, Option<OffsetDateTime>)> =
        sqlx::query_as("select recurso, usado, teto, renova_em from limites_de_agora()")
            .fetch_all(tx)
            .await?;
    Ok(l.into_iter()
        .filter_map(|(id, usado, teto, renova_em)| {
            Some(Conta { limite: *acha(&id)?, usado, teto, renova_em })
        })
        .collect())
}

/// Cabe mais um? Para quem decide antes de fazer, como a mensagem automática que pode esperar. Clínica sem teto não
/// paga a conta: a pergunta para na primeira linha.
pub async fn cabe(tx: &mut PgConnection, clinica: Uuid, limite: &str) -> Resposta<bool> {
    Ok(sqlx::query_scalar(
        "select case when t is null then true else usado_do_limite($1, $2) < t end from teto_do_limite($1, $2) t",
    )
    .bind(clinica)
    .bind(limite)
    .fetch_one(tx)
    .await?)
}
