//! O período de teste visto por dentro da clínica. O prazo aparece para quem cuida do sistema, e a tela conta à Silvea
//! que ele foi visto no fim: sem isso, ninguém de lá pode deixar a clínica só para leitura.

use axum::{extract::State, http::StatusCode};
use nucleo::{App, Permissao, Resposta, Sessao, banco::Tx, sessao::Quem};
use serde_json::{Value, json};
use sqlx::types::Json as J;
use time::Date;

/// Daqui em diante a linha do prazo aparece em toda tela, e vale como aviso.
const PERTO_DIAS: i32 = 7;

/// O que vai no `/eu`. Nada para quem não cuida do sistema, nada para clínica que não está em teste, e nada
/// para a que já assinou: a cobrança dela já está marcada.
pub async fn prazo(tx: &mut Tx, s: &Sessao) -> Resposta<Option<Value>> {
    if !s.permissoes.tem(Permissao::ConfigurarModulos) {
        return Ok(None);
    }
    let t: Option<(Date, i32, bool)> = sqlx::query_as(
        "select teste_ate, teste_ate - (now() at time zone 'America/Sao_Paulo')::date, teste_aviso_em is not null \
         from contratos k where clinica_id = $1 and teste_ate is not null \
           and not exists (select 1 from assinaturas a where a.clinica_id = k.clinica_id and a.situacao = 'marcada')",
    )
    .bind(s.clinica.id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(t.map(|(ate, dias, avisada)| {
        json!({ "ate": ate.to_string(), "dias": dias, "perto": dias <= PERTO_DIAS, "avisada": avisada })
    }))
}

/// A mensalidade no `/eu`, para a tela avisar quando ela está em aberto. Só para quem cuida do sistema.
pub async fn assinatura(tx: &mut Tx, s: &Sessao) -> Resposta<Option<J<Value>>> {
    if !s.permissoes.tem(Permissao::ConfigurarModulos) {
        return Ok(None);
    }
    Ok(sqlx::query_scalar(
        "select jsonb_build_object('situacao', situacao, 'atrasada_desde', atrasada_desde, 'leitura_em', leitura_em, \
           'cancela_em', cancela_em) from assinaturas where clinica_id = $1 and situacao <> 'espera'",
    )
    .bind(s.clinica.id)
    .fetch_optional(&mut **tx)
    .await?)
}

/// Nasceu pelo site e ainda não pagou: a tela só mostra o pagamento.
pub async fn a_pagar(tx: &mut Tx, s: &Sessao) -> Resposta<bool> {
    // Sem parada não há o que perguntar, e quase nenhuma clínica está parada.
    if !s.clinica.suspensa {
        return Ok(false);
    }
    let v: Option<bool> = sqlx::query_scalar("select a_pagar from contratos where clinica_id = $1")
        .bind(s.clinica.id)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(v.unwrap_or(false))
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
