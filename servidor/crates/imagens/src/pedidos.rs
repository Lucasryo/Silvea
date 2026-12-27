//! O pedido do exame de imagem. Ele nasce na consulta, vira uma linha na lista de trabalho do aparelho e leva os dois
//! números por onde a imagem acha o caminho de volta.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro,
    Permissao::EditarProntuario,
    Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::comum::{Hora, anota, entra, exige, modalidade, texto};

macro_rules! pedido {
    ($depois:literal) => {
        concat!(
            "select jsonb_build_object('id', p.id, 'modalidade', p.modalidade, 'descricao', p.descricao, 'indicacao', p.indicacao, 'comeca_em', to_jsonb(p.comeca_em), \
                 'acesso', p.acesso, 'pedido_em', to_jsonb(p.criada_em), 'cancelado', p.cancelado_em is not null, \
                 'por', (select u.nome from usuarios u where u.clinica_id = p.clinica_id and u.id = p.feita_por), 'versao', p.versao) from imagem_pedidos p ",
            $depois
        )
    };
}

/// Os que ainda esperam imagem. Depois de noventa dias, ninguém mais espera.
pub async fn abertos(tx: &mut Tx, paciente: Uuid, outra: &[Uuid]) -> Resposta<Vec<Value>> {
    Ok(sqlx::query_scalar(pedido!(
        "where p.paciente_id = $1 and p.cancelado_em is null and p.comeca_em > now() - interval '90 days' \
           and not exists (select 1 from estudos e where e.clinica_id = p.clinica_id and e.pedido_id = p.id) and (p.profissional_id = any($2)) is not true order by p.comeca_em, p.id limit 20"
    ))
    .bind(paciente)
    .bind(outra)
    .fetch_all(&mut **tx)
    .await?)
}

async fn um(tx: &mut Tx, id: Uuid, paciente: Option<Uuid>) -> Resposta<Option<Value>> {
    Ok(sqlx::query_scalar(pedido!("where p.id = $1 and ($2::uuid is null or p.paciente_id = $2)"))
        .bind(id)
        .bind(paciente)
        .fetch_optional(&mut **tx)
        .await?)
}

/// Dez letras e números sorteados, sem os que se confundem. Digitado errado no aparelho, não cai no pedido de outra pessoa.
fn novo_acesso() -> Resposta<String> {
    const L: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    let mut b = [0u8; 9];
    getrandom::fill(&mut b).map_err(|e| Erro::Interno(format!("sorteio: {e}")))?;
    Ok(std::iter::once('S').chain(b.iter().map(|b| char::from(L[usize::from(b & 31)]))).collect())
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    atendimento_id: Option<Uuid>,
    modalidade: String,
    descricao: String,
    indicacao: Option<String>,
    comeca_em: Option<Hora>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, EditarProntuario).await?;
    let modalidade = modalidade(Some(&n.modalidade))?
        .ok_or_else(|| Erro::invalido("falta_tipo", "Escolha o tipo de exame."))?;
    let descricao = exige(&n.descricao, 2, 64, "O exame")?;
    let indicacao = texto(n.indicacao.as_deref(), 500, "O que se quer saber")?;
    let agora = time::OffsetDateTime::now_utc();
    if n.comeca_em
        .is_some_and(|h| h.0 < agora - time::Duration::days(1) || h.0 > agora + time::Duration::days(366))
    {
        return Err(Erro::invalido("data_invalida", "Confira o dia do exame."));
    }
    let id = n.id.unwrap_or_else(novo_id);
    if let Some(v) = um(&mut tx, id, Some(paciente)).await? {
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(v)));
    }
    let entrou = sqlx::query(
        "insert into imagem_pedidos (clinica_id, id, paciente_id, atendimento_id, profissional_id, modalidade, descricao, indicacao, comeca_em, \
             acesso, estudo_uid, feita_por) \
         select $1, $2, p.id, a.id, coalesce(a.profissional_id, $5), $6, $7, $8, coalesce($9, now()), $10, $11, $12 \
         from pacientes p left join atendimentos a on a.id = $4 and a.paciente_id = p.id and (a.profissional_id = any($13)) is not true \
         where p.id = $3 and p.junto_de is null and ($4::uuid is null or a.id is not null)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(n.atendimento_id)
    .bind(s.profissional)
    .bind(modalidade)
    .bind(descricao)
    .bind(indicacao)
    .bind(n.comeca_em)
    .bind(novo_acesso()?)
    .bind(format!("2.25.{}", novo_id().as_u128()))
    .bind(s.usuario)
    .bind(nucleo::areas::de_outra(&mut tx, &s).await?.profissionais)
    .execute(&mut *tx)
    .await?;
    if entrou.rows_affected() == 0 {
        return Err(Erro::NaoEncontrado);
    }
    anota(&mut tx, &s, ("paciente", "pediu_imagem"), paciente, json!({ "pedido": id }), ("imagem", paciente))
        .await?;
    let v = um(&mut tx, id, None).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Deserialize)]
pub struct Versao {
    versao: i32,
}

pub async fn cancela(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Versao>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, EditarProntuario).await?;
    let outra = nucleo::areas::de_outra(&mut tx, &s).await?.profissionais;
    let p: Option<Uuid> = sqlx::query_scalar(
        "update imagem_pedidos set cancelado_em = now(), versao = versao + 1 where id = $1 and versao = $2 and cancelado_em is null \
             and (profissional_id = any($3)) is not true returning paciente_id",
    )
    .bind(id)
    .bind(v.versao)
    .bind(&outra)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(paciente) = p else {
        let ha: Option<i32> = sqlx::query_scalar(
            "select 1 from imagem_pedidos where id = $1 and (profissional_id = any($2)) is not true",
        )
        .bind(id)
        .bind(&outra)
        .fetch_optional(&mut *tx)
        .await?;
        return Err(if ha.is_some() { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    };
    anota(
        &mut tx,
        &s,
        ("paciente", "cancelou_pedido_de_imagem"),
        paciente,
        json!({ "pedido": id }),
        ("imagem", paciente),
    )
    .await?;
    let v = um(&mut tx, id, None).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(Json(v))
}
