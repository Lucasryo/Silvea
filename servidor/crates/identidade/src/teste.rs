//! O período de teste visto por dentro da clínica. O prazo aparece para quem cuida do sistema, e a tela conta à Silvea
//! que ele foi visto no fim: sem isso, ninguém de lá pode deixar a clínica só para leitura.

use axum::{extract::State, http::StatusCode};
use nucleo::{App, Permissao, Resposta, Sessao, banco::Tx, sessao::Quem};
use serde_json::{Value, json};
use time::Date;

/// Daqui em diante a linha do prazo aparece em toda tela, e vale como aviso.
const PERTO_DIAS: i32 = 7;

/// O que vai no `/eu`. Nada para quem não cuida do sistema, e nada para clínica que não está em teste.
pub async fn prazo(tx: &mut Tx, s: &Sessao) -> Resposta<Option<Value>> {
    if !s.permissoes.tem(Permissao::ConfigurarModulos) {
        return Ok(None);
    }
    let t: Option<(Date, i32, bool)> = sqlx::query_as(
        "select teste_ate, teste_ate - (now() at time zone 'America/Sao_Paulo')::date, teste_aviso_em is not null \
         from contratos where clinica_id = $1 and teste_ate is not null",
    )
    .bind(s.clinica.id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(t.map(|(ate, dias, avisada)| {
        json!({ "ate": ate.to_string(), "dias": dias, "perto": dias <= PERTO_DIAS, "avisada": avisada })
    }))
}

/// `POST /teste/visto`: a gerência viu na tela que o prazo está no fim. Vale a primeira vez.
pub async fn visto(State(app): State<App>, Quem(s): Quem) -> Resposta<StatusCode> {
    s.exige(Permissao::ConfigurarModulos)?;
    let mut tx = app.tx(&s).await?;
    sqlx::query(
        "update contratos set teste_aviso_em = now() where clinica_id = $1 and teste_aviso_em is null \
           and teste_ate - (now() at time zone 'America/Sao_Paulo')::date <= $2",
    )
    .bind(s.clinica.id)
    .bind(PERTO_DIAS)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
