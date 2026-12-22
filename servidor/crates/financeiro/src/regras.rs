//! Regras de repasse e ajustes à mão. Regra não muda: encerra e nasce outra. Ajuste não apaga: soma outro.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    conta::Regra,
    dinheiro::{CEM, TETO},
    tipos::{Dia, Hora, Lista, Mes, com_historico, confere_dia, escrita, texto_certo, traduz},
};

const PAGINA: u8 = 200;

macro_rules! colunas {
    () => {
        "select id, profissional_id, procedimento_id, convenio_id, particular, tipo, valor, de, ate from repasse_regras "
    };
}

#[derive(Deserialize)]
pub struct Filtro {
    profissional_id: Option<Uuid>,
    /// Traz também as que já acabaram.
    #[serde(default)]
    encerradas: bool,
    cursor: Option<Uuid>,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Filtro>,
) -> Resposta<Json<Lista<Regra>>> {
    s.exige(Permissao::EditarFinanceiro)?;
    app.exige_modulo(&s, "repasses").await?;
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as::<_, Regra>(concat!(
        colunas!(),
        "where ($1::uuid is null or profissional_id = $1) and ($2::uuid is null or id > $2) \
           and ($3 or ate is null or ate >= (now() at time zone $4)::date) order by id limit $5"
    ))
    .bind(q.profissional_id)
    .bind(q.cursor)
    .bind(q.encerradas)
    .bind(&s.clinica.fuso)
    .bind(i64::from(PAGINA) + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(itens, PAGINA.into(), |r| r.id)))
}

async fn le(tx: &mut Tx, id: Uuid) -> Resposta<Regra> {
    sqlx::query_as(concat!(colunas!(), "where id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Criar {
    id: Option<Uuid>,
    profissional_id: Uuid,
    procedimento_id: Option<Uuid>,
    convenio_id: Option<Uuid>,
    #[serde(default)]
    particular: bool,
    tipo: String,
    valor: i64,
    de: Dia,
    ate: Option<Dia>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Criar>,
) -> Resposta<(StatusCode, Json<Regra>)> {
    s.exige(Permissao::EditarFinanceiro)?;
    app.exige_modulo(&s, "repasses").await?;
    let teto = match n.tipo.as_str() {
        "percentual" => CEM,
        "fixo" => TETO,
        _ => return Err(Erro::invalido("tipo_invalido", "A regra é um percentual ou um valor fixo.")),
    };
    if !(0..=teto).contains(&n.valor) {
        return Err(Erro::invalido("valor_invalido", "Confira o valor da regra."));
    }
    if n.particular && n.convenio_id.is_some() {
        return Err(Erro::invalido("regra_invalida", "Escolha particular ou um convênio."));
    }
    confere_dia(Some(n.de))?;
    confere_dia(n.ate)?;
    if n.ate.is_some_and(|a| a < n.de) {
        return Err(Erro::invalido("periodo_invalido", "O fim vem antes do começo."));
    }
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    escrita(
        concat!(
            "with m as (insert into repasse_regras (clinica_id, id, profissional_id, procedimento_id, convenio_id, \
                          particular, tipo, valor, de, ate, criada_por) \
                        values ($1, $3, $4, $5, $6, $7, $8, $9, $10, $11, $2) on conflict (clinica_id, id) do nothing \
                        returning id, 1 as versao, jsonb_build_object('profissional_id', profissional_id, \
                          'procedimento_id', procedimento_id, 'convenio_id', convenio_id, 'particular', particular, \
                          'tipo', tipo, 'valor', valor, 'de', de, 'ate', ate) as detalhe)",
            com_historico!("criou_regra", "repasse")
        ),
        &s,
    )
    .bind(id)
    .bind(n.profissional_id)
    .bind(n.procedimento_id)
    .bind(n.convenio_id)
    .bind(n.particular)
    .bind(n.tipo)
    .bind(n.valor)
    .bind(n.de)
    .bind(n.ate)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let r = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(r)))
}

#[derive(Deserialize)]
pub struct Encerrar {
    ate: Dia,
}

pub async fn encerra(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Encerrar>,
) -> Resposta<Json<Regra>> {
    s.exige(Permissao::EditarFinanceiro)?;
    app.exige_modulo(&s, "repasses").await?;
    confere_dia(Some(e.ate))?;
    let mut tx = app.tx(&s).await?;
    let nova = escrita(
        concat!(
            "with m as (update repasse_regras set ate = $4 where id = $3 and ate is null and de <= $4 \
                        returning id, 2 as versao, jsonb_build_object('ate', ate) as detalhe)",
            com_historico!("encerrou_regra", "repasse")
        ),
        &s,
    )
    .bind(id)
    .bind(e.ate)
    .fetch_optional(&mut *tx)
    .await?;
    let r = le(&mut tx, id).await?;
    if nova.is_none() && r.ate != Some(e.ate) {
        return Err(if r.ate.is_some() {
            Erro::conflito("ja_encerrada", "Esta regra já tem data para acabar.")
        } else {
            Erro::invalido("periodo_invalido", "O fim vem antes do começo da regra.")
        });
    }
    tx.commit().await?;
    Ok(Json(r))
}

#[derive(Deserialize)]
pub struct Ajustar {
    id: Option<Uuid>,
    profissional_id: Uuid,
    mes: Mes,
    /// Positivo soma, negativo tira.
    valor: i64,
    motivo: String,
}

#[derive(Serialize, FromRow)]
pub struct Ajuste {
    id: Uuid,
    profissional_id: Uuid,
    mes: Mes,
    valor: i64,
    motivo: String,
    criado_em: Hora,
}

pub async fn ajusta(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Ajustar>,
) -> Resposta<(StatusCode, Json<Ajuste>)> {
    s.exige(Permissao::EditarFinanceiro)?;
    app.exige_modulo(&s, "repasses").await?;
    if n.valor == 0 || !(-TETO..=TETO).contains(&n.valor) {
        return Err(Erro::invalido("valor_invalido", "Confira o valor do ajuste."));
    }
    let motivo = texto_certo(n.motivo, 5, 300, "Motivo")?;
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let feito = escrita(
        concat!(
            "with m as (insert into repasse_ajustes (clinica_id, id, profissional_id, mes, valor, motivo, criado_por) \
                        values ($1, $3, $4, $5, $6, $7, $2) on conflict (clinica_id, id) do nothing \
                        returning id, 1 as versao, jsonb_build_object('profissional_id', profissional_id, 'mes', mes, \
                          'valor', valor, 'motivo', motivo) as detalhe)",
            com_historico!("ajustou", "repasse")
        ),
        &s,
    )
    .bind(id)
    .bind(n.profissional_id)
    .bind(n.mes)
    .bind(n.valor)
    .bind(motivo)
    .fetch_optional(&mut *tx)
    .await;
    if let Err(e) = feito {
        let e = Erro::from(e);
        // O mesmo pedido de novo, depois de o mês fechar: o ajuste já está lá dentro.
        if e.regra() == Some("mes_fechado") {
            drop(tx);
            let mut tx = app.tx(&s).await?;
            return match le_ajuste(&mut tx, id).await {
                Ok(a) => Ok((StatusCode::CREATED, Json(a))),
                Err(_) => Err(traduz(e)),
            };
        }
        return Err(traduz(e));
    }
    let a = le_ajuste(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(a)))
}

async fn le_ajuste(tx: &mut Tx, id: Uuid) -> Resposta<Ajuste> {
    sqlx::query_as(
        "select id, profissional_id, mes, valor, motivo, criado_em from repasse_ajustes where id = $1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}
