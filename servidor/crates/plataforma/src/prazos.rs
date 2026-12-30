//! O período de teste de cada clínica. O prazo não faz nada sozinho: aparece no painel, e uma pessoa escolhe entre dar
//! mais dias, virar cliente ou deixar só para leitura. Leitura só vale para quem nasceu em teste, com o prazo vencido
//! e o aviso dado antes, e mesmo assim dá para ver e levar tudo.

use axum::{Json, extract::State};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos::publica,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::{historia, medido},
    quem::Atende,
    recursos::hoje,
};

/// Entre o aviso e a leitura. Menos que isto, a clínica descobriria trabalhando.
const AVISO_DIAS: i64 = 3;

/// Quem está em teste, do prazo mais perto para o mais longe. As que viraram leitura ficam, com o prazo vencido.
pub async fn em_teste(tx: &mut Tx, so: Option<Uuid>) -> Resposta<Vec<J<Value>>> {
    Ok(sqlx::query_scalar(
        "select to_jsonb(x) from (select c.id, c.nome, c.slug, k.situacao, k.responsavel, k.telefone, k.email, k.versao, k.desde, \
             k.teste_ate, k.teste_ate - $2 as dias, k.teste_aviso_em, \
             (k.teste_ate < $2 and k.teste_aviso_em <= now() - make_interval(days => $3)) is true as pode_leitura, \
             u.usada_em from contratos k join clinicas c on c.id = k.clinica_id cross join lateral uso_da_clinica(c.id) u \
           where k.teste_ate is not null and k.situacao <> 'encerrada' and ($1::uuid is null or c.id = $1) \
           order by k.teste_ate, c.nome limit 200) x",
    )
    .bind(so)
    .bind(hoje())
    .bind(i32::try_from(AVISO_DIAS).unwrap_or(3))
    .fetch_all(&mut **tx)
    .await?)
}

#[derive(Deserialize)]
pub struct Muda {
    versao: i32,
    /// `estender`, `avisei`, `cliente` ou `leitura`.
    faz: String,
    /// De `estender`: contados de hoje.
    dias: Option<i16>,
    /// De `leitura`: o que a gerência lê na tela.
    aviso: Option<String>,
}

#[derive(sqlx::FromRow)]
struct Contrato {
    situacao: String,
    versao: i32,
    teste_ate: Option<Date>,
    nasceu_em_teste: bool,
    teste_aviso_em: Option<OffsetDateTime>,
}

/// `POST /plataforma/clinicas/{id}/teste`.
pub async fn muda(
    State(casa): State<Casa>,
    Atende(q): Atende,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Muda>,
) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let c: Contrato = sqlx::query_as(
        "select situacao, versao, teste_ate, nasceu_em_teste, teste_aviso_em from contratos where clinica_id = $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if c.versao != m.versao {
        return Err(Erro::VersaoAntiga);
    }
    let Some(ate) = c.teste_ate.filter(|_| c.nasceu_em_teste) else {
        return Err(Erro::conflito("sem_teste", "Esta clínica não está em teste."));
    };
    let volta = if c.situacao == "suspensa" { "implantacao" } else { c.situacao.as_str() };
    let (situacao, novo, avisou, aviso) = match m.faz.as_str() {
        "estender" => {
            let dias = m.dias.filter(|d| (1..=90).contains(d));
            let dias = dias
                .ok_or_else(|| Erro::invalido("numero_invalido", "Dê de 1 a 90 dias, contados de hoje."))?;
            // O prazo novo pede um aviso novo.
            (volta, Some(hoje() + Duration::days(i64::from(dias))), None, None)
        }
        "avisei" => (
            c.situacao.as_str(),
            Some(ate),
            c.teste_aviso_em.or_else(|| Some(OffsetDateTime::now_utc())),
            None,
        ),
        "cliente" => ("ativa", None, c.teste_aviso_em, None),
        "leitura" => {
            let dado =
                c.teste_aviso_em.is_some_and(|a| a <= OffsetDateTime::now_utc() - Duration::days(AVISO_DIAS));
            if ate >= hoje() || !dado {
                return Err(Erro::conflito(
                    "teste_sem_aviso",
                    format!("Só depois do prazo, e com o aviso dado há pelo menos {AVISO_DIAS} dias."),
                ));
            }
            let t = m.aviso.as_deref().unwrap_or_default();
            ("suspensa", Some(ate), c.teste_aviso_em, Some(medido(t, 3, 300, "Aviso")?))
        }
        _ => return Err(Erro::invalido("pedido_invalido", "Escolha o que fazer com o teste.")),
    };
    // Sem aviso novo, o que estava escrito só fica se a situação ficou.
    sqlx::query(
        "update contratos set situacao = $2, teste_ate = $3, teste_aviso_em = $4, \
           aviso = case when $5::text is not null then $5 when situacao = $2 then aviso end, \
           por_cobranca = $2 = 'suspensa' and ($5::text is not null or por_cobranca), versao = versao + 1 where clinica_id = $1",
    )
    .bind(id)
    .bind(situacao)
    .bind(novo)
    .bind(avisou)
    .bind(aviso)
    .execute(&mut *tx)
    .await?;
    let d =
        json!({ "faz": m.faz, "de": ate.to_string(), "para": novo.map(|d| d.to_string()), "dias": m.dias });
    historia(&mut tx, &q, "mudou_teste", id, d).await?;
    publica(&mut tx, id, "cache", id, m.versao + 1).await?;
    let r = em_teste(&mut tx, Some(id)).await?.pop().map(|j| j.0);
    tx.commit().await?;
    casa.app.esquece(id).await;
    Ok(Json(json!({ "teste": r })))
}
