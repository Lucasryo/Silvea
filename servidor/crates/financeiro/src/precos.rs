//! Tabela de preços e convênios. A tela grava pelo id: `versao` 0 cria, as outras mudam.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    dinheiro::TETO,
    tipos::{Lista, com_historico, escrita, texto_certo, traduz},
};

const PAGINA: u8 = 200;

/// Quem monta orçamento ou lança atendimento também precisa ver a lista, mesmo sem ver o caixa.
fn exige_uma(s: &Sessao, quais: &[Permissao]) -> Resposta<()> {
    if quais.iter().any(|p| s.permissoes.tem(*p)) { Ok(()) } else { Err(Erro::SemAcesso) }
}

#[derive(Deserialize)]
pub struct Pagina {
    cursor: Option<Uuid>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct Procedimento {
    id: Uuid,
    nome: String,
    preco: i64,
    ativo: bool,
    versao: i32,
}

pub async fn procedimentos(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Pagina>,
) -> Resposta<Json<Lista<Procedimento>>> {
    exige_uma(&s, &[Permissao::VerFinanceiro, Permissao::VenderPacote, Permissao::LancarAtendimento])?;
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as::<_, Procedimento>(
        "select id, nome, preco, ativo, versao from procedimentos \
         where $1::uuid is null or (nome, id) > (select x.nome, x.id from procedimentos x where x.id = $1) \
         order by nome, id limit $2",
    )
    .bind(q.cursor)
    .bind(i64::from(PAGINA) + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(itens, PAGINA.into(), |p| p.id)))
}

fn ligado() -> bool {
    true
}

/// O mesmo nome com outra letra ou outro acento é o mesmo nome: a conta não pode ir para o errado.
async fn nome_livre(tx: &mut Tx, sql: &'static str, id: Uuid, nome: &str) -> Resposta<()> {
    let ja: bool = sqlx::query_scalar(sql).bind(id).bind(nome).fetch_one(&mut **tx).await?;
    if ja {
        return Err(Erro::conflito("nome_repetido", "Já existe um com este nome."));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Preco {
    versao: i32,
    nome: String,
    preco: i64,
    #[serde(default = "ligado")]
    ativo: bool,
}

pub async fn grava_procedimento(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(p): Corpo<Preco>,
) -> Resposta<Json<Procedimento>> {
    s.exige(Permissao::ConfigurarFaturamento)?;
    let nome = texto_certo(p.nome, 2, 120, "Nome")?;
    if !(0..=TETO).contains(&p.preco) {
        return Err(Erro::invalido("valor_invalido", "Confira o preço."));
    }
    let sql = if p.versao == 0 {
        concat!(
            "with m as (insert into procedimentos (clinica_id, id, nome, preco, ativo) values ($1, $3, $5, $6, $7) \
                on conflict (clinica_id, id) do nothing \
                returning id, versao, jsonb_build_object('preco', preco, 'ativo', ativo) as detalhe), \
                v as (select $4::int)",
            com_historico!("criou", "procedimento")
        )
    } else {
        concat!(
            "with m as (update procedimentos p set nome = $5, preco = $6, ativo = $7, versao = p.versao + 1 \
                from (select preco from procedimentos where id = $3) a where p.id = $3 and p.versao = $4 \
                returning p.id, p.versao, jsonb_build_object('de', a.preco, 'preco', p.preco, 'ativo', p.ativo) as detalhe)",
            com_historico!("mudou", "procedimento")
        )
    };
    let mut tx = app.tx(&s).await?;
    nome_livre(
        &mut tx,
        "select exists (select 1 from procedimentos x where x.id <> $1 and sem_acento(x.nome) = sem_acento($2) \
           and not exists (select 1 from procedimentos y where y.id = $1 and sem_acento(y.nome) = sem_acento($2)))",
        id,
        &nome,
    )
    .await?;
    let nova = escrita(sql, &s)
        .bind(id)
        .bind(p.versao)
        .bind(&nome)
        .bind(p.preco)
        .bind(p.ativo)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| traduz(e.into()))?;
    let feito: Procedimento =
        sqlx::query_as("select id, nome, preco, ativo, versao from procedimentos where id = $1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    // Nada mudou, mas já está como a pessoa pediu: é o mesmo pedido de novo.
    let igual =
        feito.versao == p.versao + 1 && (&feito.nome, feito.preco, feito.ativo) == (&nome, p.preco, p.ativo);
    if nova.is_none() && !igual {
        return Err(Erro::VersaoAntiga);
    }
    tx.commit().await?;
    Ok(Json(feito))
}

#[derive(Debug, Serialize, FromRow)]
pub struct Convenio {
    id: Uuid,
    nome: String,
    ativo: bool,
    versao: i32,
}

pub async fn convenios(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Pagina>,
) -> Resposta<Json<Lista<Convenio>>> {
    exige_uma(&s, &[Permissao::VerFaturamento, Permissao::VerFinanceiro, Permissao::LancarAtendimento])?;
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as::<_, Convenio>(
        "select id, nome, ativo, versao from convenios \
         where $1::uuid is null or (nome, id) > (select x.nome, x.id from convenios x where x.id = $1) \
         order by nome, id limit $2",
    )
    .bind(q.cursor)
    .bind(i64::from(PAGINA) + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(itens, PAGINA.into(), |c| c.id)))
}

#[derive(Deserialize)]
pub struct Gravar {
    versao: i32,
    nome: String,
    #[serde(default = "ligado")]
    ativo: bool,
}

pub async fn grava_convenio(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Gravar>,
) -> Resposta<Json<Convenio>> {
    s.exige(Permissao::ConfigurarFaturamento)?;
    let nome = texto_certo(c.nome, 2, 120, "Nome")?;
    let sql = if c.versao == 0 {
        concat!(
            "with m as (insert into convenios (clinica_id, id, nome, ativo) values ($1, $3, $5, $6) \
                on conflict (clinica_id, id) do nothing \
                returning id, versao, jsonb_build_object('ativo', ativo) as detalhe), v as (select $4::int)",
            com_historico!("criou", "convenio")
        )
    } else {
        concat!(
            "with m as (update convenios set nome = $5, ativo = $6, versao = versao + 1 where id = $3 and versao = $4 \
                returning id, versao, jsonb_build_object('ativo', ativo) as detalhe)",
            com_historico!("mudou", "convenio")
        )
    };
    let mut tx = app.tx(&s).await?;
    nome_livre(
        &mut tx,
        "select exists (select 1 from convenios x where x.id <> $1 and sem_acento(x.nome) = sem_acento($2) \
           and not exists (select 1 from convenios y where y.id = $1 and sem_acento(y.nome) = sem_acento($2)))",
        id,
        &nome,
    )
    .await?;
    let nova = escrita(sql, &s)
        .bind(id)
        .bind(c.versao)
        .bind(&nome)
        .bind(c.ativo)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| traduz(e.into()))?;
    let feito: Convenio = sqlx::query_as("select id, nome, ativo, versao from convenios where id = $1")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    let igual = feito.versao == c.versao + 1 && (&feito.nome, feito.ativo) == (&nome, c.ativo);
    if nova.is_none() && !igual {
        return Err(Erro::VersaoAntiga);
    }
    tx.commit().await?;
    Ok(Json(feito))
}
