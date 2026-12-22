//! O que cada profissional fez. A linha só vira repasse quando o pagamento dela é confirmado no caixa.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    dinheiro::{TETO, reparte_taxa},
    tipos::{Dia, Mes, com_historico, confere_dia, escrita, motivo, texto, traduz, veio},
};

#[derive(Serialize, FromRow)]
pub struct Producao {
    id: Uuid,
    profissional_id: Uuid,
    paciente_id: Uuid,
    procedimento_id: Uuid,
    /// Vazio é particular.
    convenio_id: Option<Uuid>,
    compromisso_id: Option<Uuid>,
    lancamento_id: Option<Uuid>,
    dia: Dia,
    /// Em que mês o dinheiro conta. É o do repasse por percentual.
    mes: Mes,
    valor: i64,
    desconto: i64,
    desconto_nome: Option<String>,
    taxa: i64,
    situacao: String,
    recebido_em: Option<Dia>,
    explicacao: Option<String>,
    /// Já repassada em um mês fechado.
    fechado: bool,
    /// Repassada por valor fixo: ainda aceita pagamento e glosa, e mais nada.
    repasse_fixo: bool,
    versao: i32,
}

async fn le(tx: &mut Tx, id: Uuid) -> Resposta<Producao> {
    sqlx::query_as(
        "select id, profissional_id, paciente_id, procedimento_id, convenio_id, compromisso_id, lancamento_id, dia, mes, \
            valor, desconto, desconto_nome, taxa, situacao, recebido_em, explicacao, fechamento_id is not null as fechado, \
            repasse_fixo, versao from producao where id = $1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

fn nao_cobre() -> Erro {
    Erro::conflito("pagamento_menor", "Este pagamento não cobre todos os atendimentos ligados a ele.")
}

/// Liga atendimentos a um pagamento recém lançado, ainda previsto.
pub async fn cobre(tx: &mut Tx, lancamento: Uuid, valor: i64, linhas: &[Uuid]) -> Resposta<()> {
    let ligadas: Vec<i64> = sqlx::query_scalar(
        "update producao set lancamento_id = $1, versao = versao + 1 \
         where id = any($2) and lancamento_id is null and situacao in ('aguarda','glosa') returning valor",
    )
    .bind(lancamento)
    .bind(linhas)
    .fetch_all(&mut **tx)
    .await?;
    let pedidas = linhas.iter().collect::<std::collections::HashSet<_>>().len();
    if ligadas.len() != pedidas {
        return Err(Erro::NaoEncontrado);
    }
    if ligadas.iter().sum::<i64>() > valor { Err(nao_cobre()) } else { Ok(()) }
}

/// O dinheiro entrou: as linhas ligadas passam a contar, cada uma com a sua parte da taxa.
pub async fn recebe(tx: &mut Tx, lancamento: Uuid, valor: i64, taxa: i64, dia: Dia) -> Resposta<()> {
    let linhas: Vec<(Uuid, i64, i64)> = sqlx::query_as(
        "select id, valor, desconto from producao \
         where lancamento_id = $1 and situacao in ('aguarda','glosa') order by id",
    )
    .bind(lancamento)
    .fetch_all(&mut **tx)
    .await?;
    if linhas.is_empty() {
        return Ok(());
    }
    let contas: Vec<_> = linhas.iter().map(|l| (l.1, l.2)).collect();
    sqlx::query(
        "update producao p set situacao = 'recebido', recebido_em = $3, taxa = x.taxa, explicacao = null, \
            versao = p.versao + 1 \
         from unnest($1::uuid[], $2::bigint[]) x(id, taxa) where p.id = x.id and p.situacao in ('aguarda','glosa')",
    )
    .bind(linhas.iter().map(|l| l.0).collect::<Vec<_>>())
    .bind(reparte_taxa(taxa, valor, (0, 0), &contas))
    .bind(dia)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// O pagamento foi cancelado. Mês aberto: a linha volta a esperar. Mês fechado não muda: vira ajuste no
/// primeiro mês aberto a partir de hoje. Valor fixo volta a esperar sem ajuste: o repasse não dependia dele.
pub async fn estorna(tx: &mut Tx, s: &Sessao, lancamento: Uuid, porque: &str) -> Resposta<()> {
    let tem: bool = sqlx::query_scalar("select exists (select 1 from producao where lancamento_id = $1)")
        .bind(lancamento)
        .fetch_one(&mut **tx)
        .await?;
    if !tem {
        return Ok(());
    }
    // A fila vem num comando só dela: o comando seguinte já enxerga o mês que outra pessoa acabou de fechar.
    sqlx::query("select fila_do_repasse($1)").bind(s.clinica.id).execute(&mut **tx).await?;
    sqlx::query(
        "with a as (insert into repasse_ajustes (clinica_id, id, profissional_id, mes, valor, motivo, producao_id, criado_por) \
           select $1, id_em_ordem(), p.profissional_id, mes_aberto($1, (now() at time zone $3)::date), -l.repasse, \
                  'Pagamento estornado: ' || $4, p.id, $2 \
           from producao p join repasse_linhas l on l.fechamento_id = p.fechamento_id and l.producao_id = p.id \
           where p.lancamento_id = $5 and not p.repasse_fixo and l.repasse <> 0) \
         update producao set situacao = 'aguarda', recebido_em = null, taxa = 0, lancamento_id = null, versao = versao + 1 \
         where lancamento_id = $5 and (fechamento_id is null or repasse_fixo) and situacao <> 'cancelado'",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(&s.clinica.fuso)
    .bind(porque)
    .bind(lancamento)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Como a linha fica quando se liga a um pagamento.
struct Ligada {
    situacao: &'static str,
    recebido_em: Option<Dia>,
    taxa: i64,
}

/// Prende o pagamento e confere se ele cobre mais esta linha. Chame antes de mexer em `producao`: quem confirma
/// também prende o pagamento primeiro, e a ordem trocada travaria um ao outro.
async fn liga(tx: &mut Tx, lancamento: Uuid, linha: Uuid, valor: i64, desconto: i64) -> Resposta<Ligada> {
    let (tipo, situacao, total, taxa, dia): (String, String, i64, i64, Dia) =
        sqlx::query_as("select tipo, situacao, valor, taxa, dia from lancamentos where id = $1 for update")
            .bind(lancamento)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    if tipo != "entrada" || situacao == "cancelado" {
        return Err(Erro::conflito("pagamento_invalido", "Este lançamento não é um pagamento que vale."));
    }
    let ja: (i64, i64) = sqlx::query_as(
        "select coalesce(sum(valor), 0)::bigint, coalesce(sum(taxa), 0)::bigint from producao \
         where lancamento_id = $1 and id <> $2 and situacao <> 'cancelado'",
    )
    .bind(lancamento)
    .bind(linha)
    .fetch_one(&mut **tx)
    .await?;
    if ja.0 + valor > total {
        return Err(nao_cobre());
    }
    if situacao == "previsto" {
        return Ok(Ligada { situacao: "aguarda", recebido_em: None, taxa: 0 });
    }
    let taxa = reparte_taxa(taxa, total, ja, &[(valor, desconto)]).first().copied().unwrap_or(0);
    Ok(Ligada { situacao: "recebido", recebido_em: Some(dia), taxa })
}

fn exige_lancar(s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::LancarAtendimento).or_else(|_| s.exige(Permissao::EditarFinanceiro))
}

fn confere_valores(valor: Option<i64>, desconto: Option<i64>) -> Resposta<()> {
    if [valor, desconto].into_iter().flatten().any(|v| !(0..=TETO).contains(&v)) {
        return Err(Erro::invalido("valor_invalido", "Confira o valor."));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Lancar {
    id: Option<Uuid>,
    profissional_id: Uuid,
    paciente_id: Uuid,
    procedimento_id: Uuid,
    convenio_id: Option<Uuid>,
    compromisso_id: Option<Uuid>,
    lancamento_id: Option<Uuid>,
    dia: Option<Dia>,
    /// Sem isto, o preço da tabela.
    valor: Option<i64>,
    #[serde(default)]
    desconto: i64,
    desconto_nome: Option<String>,
}

pub async fn lanca(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Lancar>,
) -> Resposta<(StatusCode, Json<Producao>)> {
    exige_lancar(&s)?;
    if n.lancamento_id.is_some() {
        // Ligar a um pagamento faz a linha contar no repasse: é decisão de quem cuida do dinheiro.
        s.exige(Permissao::EditarFinanceiro)?;
    }
    confere_valores(n.valor, Some(n.desconto))?;
    confere_dia(n.dia)?;
    let desconto_nome = texto(n.desconto_nome, 80, "Desconto")?;
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let mut valor = n.valor;
    let mut ligada = Ligada { situacao: "aguarda", recebido_em: None, taxa: 0 };
    if let Some(l) = n.lancamento_id {
        let certo = match valor {
            Some(v) => v,
            None => sqlx::query_scalar("select preco from procedimentos where id = $1 and ativo")
                .bind(n.procedimento_id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(Erro::NaoEncontrado)?,
        };
        valor = Some(certo);
        ligada = liga(&mut tx, l, id, certo, n.desconto).await?;
    }
    escrita(
        concat!(
            "with m as (insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, convenio_id, \
                          compromisso_id, lancamento_id, dia, valor, desconto, desconto_nome, situacao, recebido_em, taxa) \
                        select $1, $3, $4, $5, p.id, $7, $8, $9, coalesce($10, (now() at time zone $11)::date), \
                          coalesce($12, p.preco), $13, $14, $15, $16, $17 \
                        from procedimentos p where p.id = $6 and p.ativo \
                        on conflict (clinica_id, id) do nothing \
                        returning id, versao, jsonb_build_object('profissional_id', profissional_id, 'valor', valor, \
                          'desconto', desconto, 'lancamento_id', lancamento_id) as detalhe)",
            com_historico!("lancou", "producao")
        ),
        &s,
    )
    .bind(id)
    .bind(n.profissional_id)
    .bind(n.paciente_id)
    .bind(n.procedimento_id)
    .bind(n.convenio_id)
    .bind(n.compromisso_id)
    .bind(n.lancamento_id)
    .bind(n.dia)
    .bind(&s.clinica.fuso)
    .bind(valor)
    .bind(n.desconto)
    .bind(desconto_nome)
    .bind(ligada.situacao)
    .bind(ligada.recebido_em)
    .bind(ligada.taxa)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let p = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(p)))
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    profissional_id: Option<Uuid>,
    procedimento_id: Option<Uuid>,
    #[serde(default, deserialize_with = "veio")]
    convenio_id: Option<Option<Uuid>>,
    dia: Option<Dia>,
    valor: Option<i64>,
    desconto: Option<i64>,
    desconto_nome: Option<String>,
    /// `null` desliga do pagamento, e a linha volta a esperar.
    #[serde(default, deserialize_with = "veio")]
    lancamento_id: Option<Option<Uuid>>,
    /// `aguarda`, `glosa` ou `cancelado`. `recebido` só vem de pagamento confirmado.
    situacao: Option<String>,
    explicacao: Option<String>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Producao>> {
    exige_lancar(&s)?;
    confere_valores(m.valor, m.desconto)?;
    confere_dia(m.dia)?;
    let desconto_nome = texto(m.desconto_nome, 80, "Desconto")?;
    let explicacao = match m.situacao.as_deref() {
        None | Some("aguarda") => texto(m.explicacao, 300, "Explicação")?,
        Some("glosa") => {
            s.exige(Permissao::RegistrarGlosa).or_else(|_| s.exige(Permissao::EditarFinanceiro))?;
            Some(motivo(m.explicacao)?)
        }
        Some("cancelado") => Some(motivo(m.explicacao)?),
        Some(_) => {
            return Err(Erro::invalido("situacao_invalida", "Recebido só vem de pagamento confirmado."));
        }
    };
    let mut tx = app.tx(&s).await?;
    // Sem prender a linha: quem decide se a versão ainda vale é a escrita, lá embaixo.
    let antes = le(&mut tx, id).await?;
    if antes.versao != m.versao {
        return Err(Erro::VersaoAntiga);
    }
    let cancela = m.situacao.as_deref() == Some("cancelado");
    let mexe_no_feito = m.profissional_id.is_some()
        || m.procedimento_id.is_some()
        || m.convenio_id.is_some()
        || m.dia.is_some()
        || m.valor.is_some();
    // Repassada por valor fixo só aceita o que é do pagamento.
    let so_pagamento = !(mexe_no_feito || m.desconto.is_some() || desconto_nome.is_some() || cancela);
    if antes.fechado && !(antes.repasse_fixo && so_pagamento) {
        return Err(Erro::conflito(
            "mes_fechado",
            "Este mês já foi fechado. Lance um ajuste no mês seguinte.",
        ));
    }
    if antes.situacao == "cancelado" && m.situacao.as_deref() != Some("aguarda") {
        return Err(Erro::conflito(
            "passo_invalido",
            "Este atendimento foi cancelado. Reabra antes de mudar.",
        ));
    }
    let recebida = antes.situacao == "recebido";
    if recebida || m.lancamento_id.is_some() {
        s.exige(Permissao::EditarFinanceiro)?;
    }
    let continua = m.lancamento_id.is_none_or(|l| l == antes.lancamento_id);
    if recebida && continua && (mexe_no_feito || m.situacao.is_some()) {
        return Err(Erro::conflito(
            "ja_recebido",
            "O pagamento deste atendimento já entrou. Tire a ligação com ele antes de mudar.",
        ));
    }
    let valor = m.valor.unwrap_or(antes.valor);
    let desconto = m.desconto.unwrap_or(antes.desconto);
    // Linha cancelada larga o pagamento: ele fica livre para cobrir outra.
    let lancamento = if cancela { None } else { m.lancamento_id.unwrap_or(antes.lancamento_id) };
    let (mut situacao, mut recebido_em, mut taxa) = match m.situacao.as_deref() {
        Some(nova) => (nova, None, 0),
        None if recebida => ("aguarda", None, 0),
        None => (antes.situacao.as_str(), None, 0),
    };
    if let Some(l) = lancamento {
        let ligada = liga(&mut tx, l, id, valor, desconto).await?;
        if ligada.situacao == "recebido" {
            (situacao, recebido_em, taxa) = (ligada.situacao, ligada.recebido_em, ligada.taxa);
        }
    }
    let nova = escrita(
        concat!(
            "with m as (update producao p set profissional_id = coalesce($5, p.profissional_id), \
                          procedimento_id = coalesce($6, p.procedimento_id), \
                          convenio_id = case when $7 then $8 else p.convenio_id end, dia = coalesce($9, p.dia), \
                          valor = $10, desconto = $11, desconto_nome = coalesce($12, p.desconto_nome), \
                          lancamento_id = $13, situacao = $14, recebido_em = $15, taxa = $16, \
                          explicacao = case when $17::text is not null then $17 when $14 = p.situacao then p.explicacao end, \
                          versao = p.versao + 1 \
                        where p.id = $3 and p.versao = $4 \
                        returning p.id, p.versao, jsonb_build_object('situacao', p.situacao, 'valor', p.valor, \
                          'desconto', p.desconto, 'lancamento_id', p.lancamento_id, 'explicacao', p.explicacao) as detalhe)",
            com_historico!("mudou", "producao")
        ),
        &s,
    )
    .bind(id)
    .bind(m.versao)
    .bind(m.profissional_id)
    .bind(m.procedimento_id)
    .bind(m.convenio_id.is_some())
    .bind(m.convenio_id.flatten())
    .bind(m.dia)
    .bind(valor)
    .bind(desconto)
    .bind(desconto_nome)
    .bind(lancamento)
    .bind(situacao)
    .bind(recebido_em)
    .bind(taxa)
    .bind(explicacao)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    if nova.is_none() {
        return Err(Erro::VersaoAntiga);
    }
    let p = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(p))
}
