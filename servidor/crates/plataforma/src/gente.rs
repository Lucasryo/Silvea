//! Quem trabalha na Silvea, e os recados dela às clínicas. Pôr gente aqui dentro abre todas as clínicas, por isso pede
//! o código do aplicativo de quem está pondo. A primeira pessoa, e quem perdeu a senha, continuam só pelo servidor.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos::publica,
    novo_id, senha,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::{historia, medido, parece_email, sorteia},
    fator,
    quem::Quem,
};

const PESSOAS: &str = "select coalesce(jsonb_agg(jsonb_build_object('id', u.id, 'nome', u.nome, 'email', u.email, \
     'ativo', u.ativo, 'com_fator', exists (select from plataforma_fatores f where f.usuario_id = u.id and f.ligado_em is not null), \
     'entrou_em', (select max(h.quando) from plataforma_historico h where h.usuario_id = u.id \
        and h.acao in ('entrou', 'entrou_com_reserva'))) order by not u.ativo, u.nome), '[]') from plataforma_usuarios u";

pub async fn equipe(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let l: J<Value> = sqlx::query_scalar(PESSOAS).fetch_one(&casa.banco).await?;
    Ok(Json(json!({ "itens": l })))
}

/// O código do aplicativo, na hora. Código errado conta e prende, como ao entrar.
async fn exige_codigo(casa: &Casa, q: &Quem, codigo: &str) -> Resposta<()> {
    let mut tx = casa.tx().await?;
    let r = fator::confere(casa, &mut tx, q.id, codigo).await?;
    tx.commit().await?;
    r.map(|_| ())
}

#[derive(Deserialize)]
pub struct NovaPessoa {
    nome: String,
    email: String,
    codigo: String,
}

pub async fn poe(
    State(casa): State<Casa>,
    q: Quem,
    Corpo(n): Corpo<NovaPessoa>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let nome = medido(&n.nome, 2, 120, "Nome")?;
    let email = n.email.trim().to_lowercase();
    if !parece_email(&email) {
        return Err(Erro::invalido("email_invalido", "Este e-mail não parece certo."));
    }
    exige_codigo(&casa, &q, &n.codigo).await?;
    let inicial = sorteia()?;
    let hash = senha::embaralha(inicial.clone()).await?;
    let mut tx = casa.tx().await?;
    let id = novo_id();
    let fez = sqlx::query(
        "insert into plataforma_usuarios (id, nome, email, senha_hash) values ($1, $2, $3, $4) on conflict do nothing",
    )
    .bind(id)
    .bind(&nome)
    .bind(&email)
    .bind(hash)
    .execute(&mut *tx)
    .await?;
    if fez.rows_affected() == 0 {
        return Err(Erro::conflito("email_repetido", "Esta pessoa já está na lista."));
    }
    historia(&mut tx, &q, "pos_pessoa", None, json!({ "nome": nome })).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "nome": nome, "email": email, "senha_inicial": inicial })),
    ))
}

#[derive(Deserialize)]
pub struct MudaPessoa {
    ativo: bool,
    codigo: String,
}

/// Corta na hora, com as telas abertas dela, ou deixa voltar com a senha que tinha.
pub async fn corta(
    State(casa): State<Casa>,
    q: Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<MudaPessoa>,
) -> Resposta<StatusCode> {
    if id == q.id {
        return Err(Erro::conflito(
            "proprio_acesso",
            "Peça a outra pessoa da equipe para mudar o seu acesso.",
        ));
    }
    exige_codigo(&casa, &q, &m.codigo).await?;
    let mut tx = casa.tx().await?;
    let mudou: Option<String> =
        sqlx::query_scalar("update plataforma_usuarios set ativo = $2 where id = $1 returning nome")
            .bind(id)
            .bind(m.ativo)
            .fetch_optional(&mut *tx)
            .await?;
    let nome = mudou.ok_or(Erro::NaoEncontrado)?;
    if !m.ativo {
        sqlx::query("delete from plataforma_sessoes where usuario_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    let acao = if m.ativo { "voltou_pessoa" } else { "cortou_pessoa" };
    historia(&mut tx, &q, acao, None, json!({ "nome": nome })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

const RECADOS: &str = "select coalesce(jsonb_agg(x), '[]') from (select r.id, r.texto, r.de, r.ate, r.versao, \
     r.ate > now() as valendo, case when c.id is not null then jsonb_build_object('id', c.id, 'nome', c.nome) end as clinica \
     from comunicados r left join clinicas c on c.id = r.clinica_id order by r.criado_em desc limit 30) x";

pub async fn recados(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let l: J<Value> = sqlx::query_scalar(RECADOS).fetch_one(&casa.banco).await?;
    Ok(Json(json!({ "itens": l })))
}

#[derive(Deserialize)]
pub struct Recado {
    id: Option<Uuid>,
    texto: String,
    #[serde(with = "time::serde::rfc3339")]
    ate: OffsetDateTime,
    clinica_id: Option<Uuid>,
}

async fn chama(tx: &mut Tx, clinica: Option<Uuid>, id: Uuid) -> Resposta<()> {
    publica(tx, clinica.unwrap_or_default(), "comunicado", id, 1).await
}

/// Aparece na hora no alto da tela de quem está dentro, e some sozinho no fim do prazo.
pub async fn avisa(
    State(casa): State<Casa>,
    q: Quem,
    Corpo(r): Corpo<Recado>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let texto = medido(&r.texto, 5, 240, "Recado")?;
    let agora = OffsetDateTime::now_utc();
    if r.ate <= agora || r.ate > agora + time::Duration::days(31) {
        return Err(Erro::invalido(
            "prazo_invalido",
            "O recado some sozinho: escolha um dia no próximo mês.",
        ));
    }
    let id = r.id.unwrap_or_else(novo_id);
    let mut tx = casa.tx().await?;
    let fez = sqlx::query(
        "insert into comunicados (id, clinica_id, texto, ate) values ($1, $2, $3, $4) on conflict (id) do nothing",
    )
    .bind(id)
    .bind(r.clinica_id)
    .bind(&texto)
    .bind(r.ate)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        let e = Erro::from(e);
        if e.regra() == Some("comunicados_clinica_id_fkey") { Erro::NaoEncontrado } else { e }
    })?;
    if fez.rows_affected() > 0 {
        historia(&mut tx, &q, "avisou", r.clinica_id, json!({ "texto": texto })).await?;
        chama(&mut tx, r.clinica_id, id).await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

pub async fn recolhe(State(casa): State<Casa>, q: Quem, Caminho(id): Caminho<Uuid>) -> Resposta<StatusCode> {
    let mut tx = casa.tx().await?;
    let l: Option<(Option<Uuid>, String)> = sqlx::query_as(
        "update comunicados set ate = now(), versao = versao + 1 \
         where id = $1 and ate > now() returning clinica_id, texto",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((clinica, texto)) = l {
        historia(&mut tx, &q, "recolheu_aviso", clinica, json!({ "texto": texto })).await?;
        chama(&mut tx, clinica, id).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
