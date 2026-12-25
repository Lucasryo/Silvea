//! Pedidos de autorização aos convênios: o que espera resposta, o que vence e quantas sessões restam.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::tipos::{
    Dia, Lista, Nome, com_historico, confere_dia, escrita, motivo, texto, texto_certo, traduz, veio,
};

const PAGINA: u8 = 100;

#[derive(Serialize, FromRow)]
pub struct Autorizacao {
    id: Uuid,
    paciente: Jsonb<Nome>,
    convenio: Jsonb<Nome>,
    descricao: String,
    /// Autorizada que passou da data aparece como `vencida`, sem ninguém precisar marcar.
    situacao: String,
    sessoes: Option<i16>,
    usadas: i16,
    pedida_em: Dia,
    dias: i32,
    vence_em: Option<Dia>,
    recurso_ate: Option<Dia>,
    motivo: Option<String>,
    /// O número que o convênio deu.
    senha: Option<String>,
    /// O serviço que ela cobre. Com ele, a sessão desce sozinha quando o atendimento acaba.
    procedimento_id: Option<Uuid>,
    versao: i32,
}

/// `$1` é o fuso da clínica.
macro_rules! colunas {
    () => {
        "select a.id, jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) as paciente, \
            jsonb_build_object('id', c.id, 'nome', c.nome) as convenio, a.descricao, \
            case when a.situacao = 'autorizada' and a.vence_em < h.hoje then 'vencida' else a.situacao end as situacao, \
            a.sessoes, a.usadas, a.pedida_em, h.hoje - a.pedida_em as dias, a.vence_em, a.recurso_ate, a.motivo, a.senha, a.procedimento_id, a.versao \
         from autorizacoes a join pacientes p on p.id = a.paciente_id join convenios c on c.id = a.convenio_id \
         cross join (select (now() at time zone $1)::date as hoje) h "
    };
}

#[derive(Deserialize)]
pub struct Filtro {
    /// `abertas`, que é o padrão, traz pedida, autorizada e negada.
    situacao: Option<String>,
    paciente_id: Option<Uuid>,
    cursor: Option<Uuid>,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Filtro>,
) -> Resposta<Json<Lista<Autorizacao>>> {
    // Quem pede a autorização no balcão precisa ver o que já pediu.
    s.exige(Permissao::VerFaturamento).or_else(|_| s.exige(Permissao::LancarAtendimento))?;
    let abertas = q.situacao.as_deref().is_none_or(|s| s == "abertas");
    // O índice das abertas só serve com a condição escrita no comando, por isso são dois.
    let sql = if abertas {
        concat!(
            colunas!(),
            "where a.situacao in ('pedida','autorizada','negada') and $2::text is null \
               and ($3::uuid is null or a.paciente_id = $3) and ($4::uuid is null or a.id < $4) \
             order by a.id desc limit $5"
        )
    } else {
        concat!(
            colunas!(),
            "where a.situacao = $2 and ($3::uuid is null or a.paciente_id = $3) and ($4::uuid is null or a.id < $4) \
             order by a.id desc limit $5"
        )
    };
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as::<_, Autorizacao>(sql)
        .bind(&s.clinica.fuso)
        .bind(q.situacao.filter(|_| !abertas))
        .bind(q.paciente_id)
        .bind(q.cursor)
        .bind(i64::from(PAGINA) + 1)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(itens, PAGINA.into(), |a| a.id)))
}

async fn le(tx: &mut Tx, fuso: &str, id: Uuid) -> Resposta<Autorizacao> {
    sqlx::query_as(concat!(colunas!(), "where a.id = $2"))
        .bind(fuso)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

fn confere_situacao(s: Option<&str>) -> Resposta<()> {
    if s.is_some_and(|s| !matches!(s, "pedida" | "autorizada" | "negada" | "vencida" | "usada")) {
        return Err(Erro::invalido("situacao_invalida", "Escolha uma das situações."));
    }
    Ok(())
}

fn confere_sessoes(n: Option<i16>, minimo: i16) -> Resposta<()> {
    if n.is_some_and(|n| !(minimo..=999).contains(&n)) {
        return Err(Erro::invalido("sessoes_invalidas", "Confira o número de sessões."));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Pedir {
    id: Option<Uuid>,
    paciente_id: Uuid,
    convenio_id: Uuid,
    descricao: String,
    sessoes: Option<i16>,
    pedida_em: Option<Dia>,
    vence_em: Option<Dia>,
    procedimento_id: Option<Uuid>,
}

pub async fn pede(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Pedir>,
) -> Resposta<(StatusCode, Json<Autorizacao>)> {
    s.exige(Permissao::LancarAtendimento)?;
    let id = n.id.unwrap_or_else(novo_id);
    let descricao = texto_certo(n.descricao, 2, 160, "Descrição")?;
    confere_sessoes(n.sessoes, 1)?;
    confere_dia(n.pedida_em)?;
    confere_dia(n.vence_em)?;
    let mut tx = app.tx(&s).await?;
    escrita(
        concat!(
            "with m as (insert into autorizacoes (clinica_id, id, paciente_id, convenio_id, descricao, sessoes, \
                          pedida_em, vence_em, procedimento_id) \
                        values ($1, $3, $4, $5, $6, $7, coalesce($8, (now() at time zone $10)::date), $9, $11) \
                        on conflict (clinica_id, id) do nothing \
                        returning id, versao, jsonb_build_object('convenio_id', convenio_id) as detalhe), \
                  quem as (select $2::uuid)",
            com_historico!("pediu", "autorizacao")
        ),
        &s,
    )
    .bind(id)
    .bind(n.paciente_id)
    .bind(n.convenio_id)
    .bind(descricao)
    .bind(n.sessoes)
    .bind(n.pedida_em)
    .bind(n.vence_em)
    .bind(&s.clinica.fuso)
    .bind(n.procedimento_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let a = le(&mut tx, &s.clinica.fuso, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(a)))
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    situacao: Option<String>,
    descricao: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    sessoes: Option<Option<i16>>,
    usadas: Option<i16>,
    #[serde(default, deserialize_with = "veio")]
    vence_em: Option<Option<Dia>>,
    #[serde(default, deserialize_with = "veio")]
    recurso_ate: Option<Option<Dia>>,
    motivo: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    senha: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    procedimento_id: Option<Option<Uuid>>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Autorizacao>> {
    s.exige(Permissao::LancarAtendimento)?;
    confere_situacao(m.situacao.as_deref())?;
    confere_sessoes(m.sessoes.flatten(), 1)?;
    confere_sessoes(m.usadas, 0)?;
    confere_dia(m.vence_em.flatten())?;
    confere_dia(m.recurso_ate.flatten())?;
    let descricao = m.descricao.map(|d| texto_certo(d, 2, 160, "Descrição")).transpose()?;
    let porque = match m.situacao.as_deref() {
        Some("negada") => Some(motivo(m.motivo)?),
        _ => texto(m.motivo, 200, "Motivo")?,
    };
    let mexe_na_senha = m.senha.is_some();
    let senha = texto(m.senha.flatten(), 40, "Senha")?.filter(|t| t.chars().count() > 1);
    let mut tx = app.tx(&s).await?;
    // Usou a última sessão: a autorização acaba sozinha, e volta se alguém corrigir a conta.
    let nova = escrita(
        concat!(
            "with n as (select id, coalesce($6, usadas) as usadas, case when $7 then $8 else sessoes end as sessoes, \
                          coalesce($5, situacao) as situacao from autorizacoes where id = $3), \
                  m as (update autorizacoes a set usadas = n.usadas, sessoes = n.sessoes, \
                          situacao = case when n.situacao = 'autorizada' and n.usadas >= n.sessoes then 'usada' \
                                          when n.situacao = 'usada' and $5 is null and n.usadas < n.sessoes then 'autorizada' \
                                          else n.situacao end, \
                          descricao = coalesce($9, a.descricao), vence_em = case when $10 then $11 else a.vence_em end, \
                          recurso_ate = case when $12 then $13 else a.recurso_ate end, \
                          motivo = coalesce($14, case when $5 is null or $5 = a.situacao then a.motivo end), \
                          senha = case when $15 then $16 else a.senha end, \
                          procedimento_id = case when $17 then $18 else a.procedimento_id end, versao = a.versao + 1 \
                        from n where a.id = n.id and a.versao = $4 \
                        returning a.id, a.versao, jsonb_build_object('situacao', a.situacao, 'usadas', a.usadas) as detalhe)",
            com_historico!("mudou", "autorizacao")
        ),
        &s,
    )
    .bind(id)
    .bind(m.versao)
    .bind(m.situacao)
    .bind(m.usadas)
    .bind(m.sessoes.is_some())
    .bind(m.sessoes.flatten())
    .bind(descricao)
    .bind(m.vence_em.is_some())
    .bind(m.vence_em.flatten())
    .bind(m.recurso_ate.is_some())
    .bind(m.recurso_ate.flatten())
    .bind(porque)
    .bind(mexe_na_senha)
    .bind(senha)
    .bind(m.procedimento_id.is_some())
    .bind(m.procedimento_id.flatten())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let a = le(&mut tx, &s.clinica.fuso, id).await?;
    if nova.is_none() {
        return Err(Erro::VersaoAntiga);
    }
    tx.commit().await?;
    Ok(Json(a))
}
