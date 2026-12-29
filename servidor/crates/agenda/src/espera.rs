//! Quem quer um horário e ainda não achou.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

use crate::tipos::{Hora, Lista, Mudanca, Pessoa, registra_e_avisa, texto, traduz};

const PAGINA: u8 = 100;

#[derive(Serialize, FromRow)]
pub struct Espera {
    id: Uuid,
    #[sqlx(flatten)]
    paciente: Pessoa,
    profissional_id: Option<Uuid>,
    tipo_id: Uuid,
    preferencia: Option<String>,
    /// 0 domingo a 6 sábado. Sem lista, qualquer dia.
    dias: Option<Vec<i16>>,
    /// `manha`, `tarde`, `noite`. Sem lista, qualquer hora.
    periodos: Option<Vec<String>>,
    /// Com quantos minutos de aviso a pessoa consegue vir.
    aviso_min: Option<i32>,
    criado_em: Hora,
    versao: i32,
}

#[derive(Deserialize)]
pub struct Pagina {
    cursor: Option<Uuid>,
}

macro_rules! colunas {
    () => {
        "e.id, e.paciente_id, coalesce(p.nome_social, p.nome) as paciente_nome, e.profissional_id, e.tipo_id, \
         e.preferencia, e.dias, e.periodos, e.aviso_min, e.criado_em, e.versao"
    };
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Pagina>,
) -> Resposta<Json<Lista<Espera>>> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as::<_, Espera>(concat!(
        "select ",
        colunas!(),
        " from espera e join pacientes p on p.clinica_id = e.clinica_id and p.id = e.paciente_id \
          where e.situacao = 'esperando' \
            and ($1::uuid is null \
                 or (e.criado_em, e.id) > (select x.criado_em, x.id from espera x where x.id = $1)) \
          order by e.criado_em, e.id limit $2"
    ))
    .bind(q.cursor)
    .bind(i64::from(PAGINA) + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(itens, PAGINA.into(), |e| e.id)))
}

#[derive(Deserialize)]
pub struct Entrar {
    id: Option<Uuid>,
    paciente_id: Uuid,
    profissional_id: Option<Uuid>,
    tipo_id: Uuid,
    preferencia: Option<String>,
    dias: Option<Vec<i16>>,
    periodos: Option<Vec<String>>,
    aviso_min: Option<i32>,
}

/// Os dias da semana e as partes do dia, prontos para o banco. Nulo é sem preferência.
type DiasEPeriodos = (Option<Vec<i16>>, Option<Vec<String>>);

/// Lista vazia ou cheia é o mesmo que não ter preferência.
fn confere(
    dias: Option<Vec<i16>>,
    periodos: Option<Vec<String>>,
    aviso: Option<i32>,
) -> Resposta<DiasEPeriodos> {
    let ruim = || Erro::invalido("quando_invalido", "Confira os dias, o período e o aviso.");
    let mut dias = dias.unwrap_or_default();
    let mut periodos = periodos.unwrap_or_default();
    dias.sort_unstable();
    dias.dedup();
    periodos.sort_unstable();
    periodos.dedup();
    if dias.iter().any(|d| !(0..=6).contains(d))
        || periodos.iter().any(|p| !["manha", "tarde", "noite"].contains(&p.as_str()))
        || aviso.is_some_and(|a| !(0..=20160).contains(&a))
    {
        return Err(ruim());
    }
    Ok((
        Some(dias).filter(|d| !d.is_empty() && d.len() < 7),
        Some(periodos).filter(|p| !p.is_empty() && p.len() < 3),
    ))
}

pub async fn entra(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Entrar>,
) -> Resposta<(StatusCode, Json<Espera>)> {
    s.exige(Permissao::EditarAgenda)?;
    let id = n.id.unwrap_or_else(novo_id);
    let preferencia = texto(n.preferencia, 200, "Preferência")?;
    let (dias, periodos) = confere(n.dias, n.periodos, n.aviso_min)?;
    let mut tx = app.tx(&s).await?;
    // Dois pedidos ao mesmo tempo passam um de cada vez, senão os dois não se veem.
    sqlx::query("select 1 from pacientes where id = $1 for no key update")
        .bind(n.paciente_id)
        .execute(&mut *tx)
        .await?;
    let ja: bool = sqlx::query_scalar(
        "select exists (select from espera where paciente_id = $1 and tipo_id = $2 and situacao = 'esperando' and id <> $3 \
           and profissional_id is not distinct from $4)",
    )
    .bind(n.paciente_id)
    .bind(n.tipo_id)
    .bind(id)
    .bind(n.profissional_id)
    .fetch_one(&mut *tx)
    .await?;
    if ja {
        return Err(Erro::conflito("ja_espera", "Esta pessoa já está na lista de espera para este serviço."));
    }
    let nova = sqlx::query_as::<_, Espera>(concat!(
        "with e as (insert into espera (clinica_id, id, paciente_id, profissional_id, tipo_id, preferencia, dias, periodos, aviso_min) \
                    values ($1, $2, $3, $4, $5, $6, $7, $8, $9) on conflict (clinica_id, id) do nothing returning *) \
         select ",
        colunas!(),
        " from e join pacientes p on p.clinica_id = e.clinica_id and p.id = e.paciente_id"
    ))
    .bind(s.clinica.id)
    .bind(id)
    .bind(n.paciente_id)
    .bind(n.profissional_id)
    .bind(n.tipo_id)
    .bind(preferencia)
    .bind(dias)
    .bind(periodos)
    .bind(n.aviso_min)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let e = if let Some(e) = nova {
        let detalhe = json!({ "paciente_id": n.paciente_id });
        let m = Mudanca { acao: "entrou_na_espera", alvo: "espera", id, versao: 1, detalhe, avisa: true };
        registra_e_avisa(&mut tx, &s, m).await?;
        e
    } else {
        sqlx::query_as(concat!(
            "select ",
            colunas!(),
            " from espera e join pacientes p on p.clinica_id = e.clinica_id and p.id = e.paciente_id \
              where e.id = $1"
        ))
        .bind(id)
        .fetch_one(&mut *tx)
        .await?
    };
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(e)))
}

pub async fn sai(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<StatusCode> {
    s.exige(Permissao::EditarAgenda)?;
    let mut tx = app.tx(&s).await?;
    let versao: i32 = sqlx::query_scalar(
        "update espera set situacao = 'desistiu', versao = versao + 1 \
         where id = $1 and situacao = 'esperando' returning versao",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let m = Mudanca { acao: "saiu_da_espera", alvo: "espera", id, versao, detalhe: json!({}), avisa: true };
    registra_e_avisa(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Mudar {
    versao: i32,
    profissional_id: Option<Uuid>,
    preferencia: Option<String>,
    dias: Option<Vec<i16>>,
    periodos: Option<Vec<String>>,
    aviso_min: Option<i32>,
}

/// Quando a pessoa pode e com quem. Vai tudo junto: o que não veio fica sem preferência.
pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Espera>> {
    s.exige(Permissao::EditarAgenda)?;
    let preferencia = texto(m.preferencia, 200, "Preferência")?;
    let (dias, periodos) = confere(m.dias, m.periodos, m.aviso_min)?;
    let mut tx = app.tx(&s).await?;
    let e = sqlx::query_as::<_, Espera>(concat!(
        "with e as (update espera a set profissional_id = $3, preferencia = $4, dias = $5, periodos = $6, aviso_min = $7, \
                      versao = a.versao + 1 \
                    where a.id = $1 and a.versao = $2 and a.situacao = 'esperando' returning *) select ",
        colunas!(),
        " from e join pacientes p on p.clinica_id = e.clinica_id and p.id = e.paciente_id"
    ))
    .bind(id)
    .bind(m.versao)
    .bind(m.profissional_id)
    .bind(preferencia)
    .bind(dias)
    .bind(periodos)
    .bind(m.aviso_min)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let Some(e) = e else {
        let espera: Option<bool> =
            sqlx::query_scalar("select situacao = 'esperando' from espera where id = $1")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?;
        return Err(if espera == Some(true) { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    };
    let m = Mudanca {
        acao: "mudou_a_espera",
        alvo: "espera",
        id,
        versao: e.versao,
        detalhe: json!({ "dias": e.dias, "periodos": e.periodos, "aviso_min": e.aviso_min }),
        avisa: true,
    };
    registra_e_avisa(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(Json(e))
}
