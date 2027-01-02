//! O que cada profissional fez. A linha só vira repasse quando o pagamento dela é confirmado no caixa.

use std::collections::BTreeSet;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    corrige::libera,
    dinheiro::{TETO, porcento, reparte, reparte_taxa},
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
    /// Quanto do desconto veio do pagamento ligado.
    #[serde(skip)]
    abatido: i64,
    desconto_nome: Option<String>,
    taxa: i64,
    situacao: String,
    recebido_em: Option<Dia>,
    explicacao: Option<String>,
    /// Já repassada em um mês fechado.
    fechado: bool,
    /// Repassada por valor fixo: ainda aceita pagamento e glosa, e mais nada.
    repasse_fixo: bool,
    /// Nasceu quando o atendimento acabou.
    automatica: bool,
    entrega_id: Option<Uuid>,
    senha: Option<String>,
    /// O dinheiro voltou inteiro neste dia: não se cobra de novo sozinha.
    devolvida_em: Option<Dia>,
    versao: i32,
}

async fn le(tx: &mut Tx, id: Uuid) -> Resposta<Producao> {
    sqlx::query_as(
        "select id, profissional_id, paciente_id, procedimento_id, convenio_id, compromisso_id, lancamento_id, dia, mes, \
            valor, desconto, abatido, desconto_nome, taxa, situacao, recebido_em, explicacao, fechamento_id is not null as fechado, \
            repasse_fixo, automatica, entrega_id, senha, devolvida_em, versao from producao where id = $1",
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

/// A conta virou outras. O atendimento que esperava a velha passa a esperar as novas, repartido por elas: quem atendeu
/// recebe conforme o dinheiro entra. `novas` é (parcela, valor cheio). Uma parcela só leva a linha inteira. A que já foi
/// repassada em mês fechado, por valor fixo, não se reparte: espera inteira a última parcela.
pub async fn muda_de_conta(
    tx: &mut Tx,
    clinica: Uuid,
    velhas: &[Uuid],
    novas: &[(Uuid, i64)],
) -> Resposta<()> {
    let linhas: Vec<(Uuid, i64, i64, i64, bool)> = sqlx::query_as(
        "select id, valor, desconto, abatido, fechamento_id is not null from producao \
         where lancamento_id = any($1) and situacao in ('aguarda','glosa') order by id",
    )
    .bind(velhas)
    .fetch_all(&mut **tx)
    .await?;
    let cheias: Vec<i64> = novas.iter().map(|n| n.1).collect();
    let total = cheias.iter().sum();
    let (mut primeiras, mut outras) = (vec![], vec![]);
    for (id, valor, desconto, abatido, fechada) in linhas {
        if fechada {
            primeiras.extend(novas.last().map(|n| {
                json!({ "id": id, "lancamento_id": n.0, "valor": valor, "desconto": desconto, "abatido": abatido })
            }));
            continue;
        }
        let valores = reparte(valor, total, &cheias);
        let descontos = reparte(desconto, valor, &valores);
        let abatidos = reparte(abatido, valor, &valores);
        // Atendimento de poucos centavos em muitas parcelas: a parte vazia não vira linha.
        let mut partes = novas
            .iter()
            .zip(valores)
            .zip(descontos.into_iter().zip(abatidos))
            .filter(|((_, v), _)| *v > 0 || valor == 0)
            .map(|((n, v), (d, a))| {
                json!({ "id": id, "nova": novo_id(), "lancamento_id": n.0, "valor": v, "desconto": d, "abatido": a.min(d) })
            });
        primeiras.extend(partes.next());
        if valor > 0 {
            outras.extend(partes);
        }
    }
    if primeiras.is_empty() {
        return Ok(());
    }
    // As outras nascem antes: copiam a primeira como ela ainda está.
    sqlx::query(
        "insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, convenio_id, compromisso_id, dia, \
            valor, desconto, abatido, desconto_nome, lancamento_id, pacote_uso_id, parte_de) \
         select $1, x.nova, p.profissional_id, p.paciente_id, p.procedimento_id, p.convenio_id, p.compromisso_id, p.dia, \
            x.valor, x.desconto, x.abatido, p.desconto_nome, x.lancamento_id, p.pacote_uso_id, coalesce(p.parte_de, p.id) \
         from jsonb_to_recordset($2) x(id uuid, nova uuid, lancamento_id uuid, valor bigint, desconto bigint, abatido bigint) \
         join producao p on p.id = x.id",
    )
    .bind(clinica)
    .bind(Value::from(outras))
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "update producao p set lancamento_id = x.lancamento_id, valor = x.valor, desconto = x.desconto, abatido = x.abatido, \
            versao = p.versao + 1 \
         from jsonb_to_recordset($1) x(id uuid, lancamento_id uuid, valor bigint, desconto bigint, abatido bigint) where p.id = x.id",
    )
    .bind(Value::from(primeiras))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// O pagamento foi cancelado, e as linhas dele voltam a esperar outro. A que já foi repassada sai do mês fechado: o que
/// ela rendeu lá volta como ajuste no primeiro mês aberto. Valor fixo volta a esperar sem ajuste: o repasse não dependia
/// dele.
pub async fn estorna(tx: &mut Tx, s: &Sessao, lancamento: Uuid, porque: &str) -> Resposta<()> {
    let repassadas: Vec<Option<Uuid>> = sqlx::query_scalar(
        "select case when not repasse_fixo then id end from producao where lancamento_id = $1 and situacao <> 'cancelado'",
    )
    .bind(lancamento)
    .fetch_all(&mut **tx)
    .await?;
    if repassadas.is_empty() {
        return Ok(());
    }
    // A fila vem num comando só dela: o comando seguinte já enxerga o mês que outra pessoa acabou de fechar.
    sqlx::query("select fila_do_repasse($1)").bind(s.clinica.id).execute(&mut **tx).await?;
    let nada: Vec<(Uuid, i64)> = repassadas.into_iter().flatten().map(|id| (id, 0)).collect();
    quita(tx, s, &nada, &format!("Pagamento estornado: {porque}"), None).await?;
    solta(tx, lancamento).await
}

/// A conta de cada atendimento com quem atendeu, somados todos os meses. `deve` é (linha, quanto ela tem de somar nos meses
/// fechados e nos ajustes): a que segue repassada, o combinado sobre o que está recebido; a que está aberta ou perdeu o
/// pagamento, zero, porque a parte dela conta no mês aberto. A diferença vira ajuste no primeiro mês aberto, para quem
/// atendeu na época.
pub async fn quita(
    tx: &mut Tx,
    s: &Sessao,
    deve: &[(Uuid, i64)],
    porque: &str,
    estorno: Option<Uuid>,
) -> Resposta<()> {
    sqlx::query(
        "insert into repasse_ajustes (clinica_id, id, profissional_id, mes, valor, motivo, producao_id, estorno_id, criado_por) \
         select $1, id_em_ordem(), q.profissional_id, mes_aberto($1, (now() at time zone $3)::date), q.deve - q.dado, left($4, 300), q.id, $5, $2 \
         from (select x.id, t.profissional_id, sum(t.valor)::bigint as dado, \
                 max(case when t.profissional_id = p.profissional_id then x.deve else 0 end) as deve \
               from unnest($6::uuid[], $7::bigint[]) x(id, deve) join producao p on p.id = x.id \
               join lateral (select f.profissional_id, l.repasse as valor from repasse_linhas l \
                   join repasse_fechamentos f on f.id = l.fechamento_id and f.reaberto_em is null where l.producao_id = x.id \
                 union all select a.profissional_id, a.valor from repasse_ajustes a \
                   where a.producao_id = x.id and a.desfeito_em is null) t on true group by 1, 2) q \
         where q.deve <> q.dado",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(&s.clinica.fuso)
    .bind(porque)
    .bind(estorno)
    .bind(deve.iter().map(|d| d.0).collect::<Vec<_>>())
    .bind(deve.iter().map(|d| d.1).collect::<Vec<_>>())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// O mês reabriu: os ajustes que nasceram sozinhos destes atendimentos saem dos meses abertos, e a conta deles se refaz
/// como está agora. Chame com a fila do repasse e a mão de corrigir já tomadas.
pub async fn reabriu(tx: &mut Tx, s: &Sessao, fechamentos: &[Uuid], porque: &str) -> Resposta<()> {
    let linhas: Vec<(Uuid, Option<Uuid>, bool)> = sqlx::query_as(
        "with l as (select distinct producao_id as id from repasse_linhas where fechamento_id = any($1)), \
              a as (update repasse_ajustes a set desfeito_em = now(), desfeito_por = $2 from l \
                    where a.producao_id = l.id and a.desfeito_em is null and mes_aberto(a.clinica_id, a.mes) = a.mes returning a.producao_id) \
         select p.id, case when p.situacao <> 'cancelado' then p.lancamento_id end, p.repasse_fixo from producao p join l on l.id = p.id \
           where exists (select 1 from repasse_ajustes a where a.producao_id = p.id) \
              or exists (select 1 from lancamentos d join lancamentos o on o.id = d.estorno_de \
                         where (o.id = p.lancamento_id or o.parte_de = p.lancamento_id) and d.situacao = 'confirmado')",
    )
    .bind(fechamentos)
    .bind(s.usuario)
    .fetch_all(&mut **tx)
    .await?;
    let sem: Vec<(Uuid, i64)> = linhas.iter().filter(|l| l.1.is_none() && !l.2).map(|l| (l.0, 0)).collect();
    quita(tx, s, &sem, porque, None).await?;
    let pagamentos: BTreeSet<Uuid> = linhas.iter().filter_map(|l| l.1).collect();
    for p in pagamentos {
        acerta(tx, s, p, None, false, porque).await?;
    }
    Ok(())
}

/// Uma linha ligada ao pagamento que mudou.
#[derive(FromRow)]
struct Coberta {
    id: Uuid,
    valor: i64,
    desconto: i64,
    abatido: i64,
    taxa: i64,
    recebida: bool,
    /// O percentual que valeu para ela no mês fechado. Valor fixo não depende do pagamento, e não tem.
    percentual: Option<i64>,
    /// É da mesma visita que o pagamento.
    da_visita: bool,
    /// O que o convênio deixou de pagar nesta linha: é dela, e não se divide com as outras. E o que disso já voltou.
    curto: i64,
    voltou: i64,
    fechada: bool,
}

/// O pagamento mudou por dentro: devolveu uma parte, ganhou desconto, trocou de forma ou foi dividido. Cada
/// atendimento fica com a parte dele do abatimento e da taxa. Mês fechado não muda: a diferença vira ajuste no
/// primeiro mês aberto, com `porque` por motivo. Devolveu tudo, as linhas voltam a esperar pagamento.
///
/// `raiz` é o primeiro lançamento do pagamento, já preso por quem chama. `movimento` é o lançamento que mudou a conta.
pub async fn acerta(
    tx: &mut Tx,
    s: &Sessao,
    raiz: Uuid,
    movimento: Option<Uuid>,
    taxa_mudou: bool,
    porque: &str,
) -> Resposta<()> {
    let tem: bool = sqlx::query_scalar(
        "select exists (select 1 from producao where lancamento_id = $1 and situacao <> 'cancelado')",
    )
    .bind(raiz)
    .fetch_one(&mut **tx)
    .await?;
    if !tem {
        return Ok(());
    }
    sqlx::query("select fila_do_repasse($1)").bind(s.clinica.id).execute(&mut **tx).await?;
    let (pago, desconto, taxa, devolvido): (i64, i64, i64, i64) = sqlx::query_as(
        "select coalesce(sum(l.valor), 0)::bigint, coalesce(sum(l.desconto), 0)::bigint, coalesce(sum(l.taxa), 0)::bigint, \
            coalesce(sum((select sum(d.valor) from lancamentos d where d.estorno_de = l.id and d.pacote_id is null and d.situacao <> 'cancelado')), 0)::bigint \
         from lancamentos l where (l.id = $1 or l.parte_de = $1) and l.situacao <> 'cancelado'",
    )
    .bind(raiz)
    .fetch_one(&mut **tx)
    .await?;
    let linhas: Vec<Coberta> = sqlx::query_as(
        "select p.id, p.valor, p.desconto, p.abatido, p.taxa, p.situacao = 'recebido' as recebida, \
            p.fechamento_id is not null as fechada, \
            coalesce(p.compromisso_id = (select l.compromisso_id from lancamentos l where l.id = $1), false) as da_visita, \
            (select r.valor from repasse_linhas l join repasse_regras r on r.id = l.regra_id \
               where l.fechamento_id = p.fechamento_id and l.producao_id = p.id and not p.repasse_fixo) as percentual, \
            (select coalesce(sum(g.valor), 0)::bigint from glosas g where g.producao_id = p.id and g.origem_id = $1 and g.situacao <> 'cancelada') as curto, \
            (select coalesce(sum(g.recuperado), 0)::bigint from glosas g where g.producao_id = p.id and g.origem_id = $1 and g.situacao <> 'cancelada') as voltou \
         from producao p where p.lancamento_id = $1 and p.situacao <> 'cancelado' order by p.id",
    )
    .bind(raiz)
    .fetch_all(&mut **tx)
    .await?;
    let tudo = devolvido > 0 && devolvido >= pago;
    let cheio = pago + desconto;
    let valores: Vec<i64> = linhas.iter().map(|l| l.valor).collect();
    let curtos: i64 = linhas.iter().map(|l| l.curto).sum();
    let (abate, todas) = ((desconto - curtos).max(0), valores.iter().sum::<i64>());
    let partes = if devolvido > 0 && todas < cheio && linhas.iter().all(|l| l.da_visita) {
        // O que o pagamento da visita tem a mais do que ela volta primeiro, e não encolhe o atendimento.
        let sobra = pago - todas + reparte(abate, cheio, &[todas])[0];
        let volta = reparte((devolvido - sobra).max(0), todas, &valores);
        reparte(abate, cheio, &valores).into_iter().zip(volta).map(|(a, b)| a + b).collect()
    } else {
        reparte(abate + devolvido, cheio, &valores)
    };
    let abatidos: Vec<i64> = partes.into_iter().zip(&linhas).map(|(a, l)| a + l.curto - l.voltou).collect();
    let contas: Vec<_> = linhas.iter().map(|l| (l.valor, l.desconto - l.abatido.min(l.desconto))).collect();
    let taxas = reparte_taxa(taxa, cheio, (0, 0), &contas);
    let (mut ids, mut descontos, mut abates, mut novas) = (vec![], vec![], vec![], vec![]);
    let mut deve = vec![];
    for (i, l) in linhas.iter().enumerate() {
        let (_, proprio) = contas[i];
        if l.fechada {
            if let Some(percentual) = l.percentual {
                if taxa_mudou && taxas[i] != l.taxa {
                    return Err(Erro::conflito(
                        "mes_fechado",
                        "O repasse deste pagamento já foi fechado, e a taxa mudaria a conta. Reabra o mês antes.",
                    ));
                }
                let abatido = abatidos[i].clamp(0, (l.valor - proprio - l.taxa).max(0));
                let liquido = if tudo { 0 } else { l.valor - proprio - l.taxa - abatido };
                deve.push((l.id, porcento(liquido, percentual)));
            }
            continue;
        }
        deve.push((l.id, 0));
        let taxa = if taxa_mudou && l.recebida { taxas[i] } else { l.taxa };
        let abatido = abatidos[i].clamp(0, (l.valor - proprio - taxa).max(0));
        if (abatido, taxa) != (l.abatido, l.taxa) {
            ids.push(l.id);
            descontos.push(proprio + abatido);
            abates.push(abatido);
            novas.push(taxa);
        }
    }
    quita(tx, s, &deve, porque, movimento).await?;
    if tudo {
        solta(tx, raiz).await
    } else if ids.is_empty() {
        Ok(())
    } else {
        sqlx::query(
            "update producao p set desconto = x.desconto, abatido = x.abatido, taxa = x.taxa, versao = p.versao + 1, \
                desconto_nome = case when x.abatido > 0 then coalesce(p.desconto_nome, 'Abatido no pagamento') \
                                     else nullif(p.desconto_nome, 'Abatido no pagamento') end \
             from unnest($1::uuid[], $2::bigint[], $3::bigint[], $4::bigint[]) x(id, desconto, abatido, taxa) where p.id = x.id",
        )
        .bind(ids)
        .bind(descontos)
        .bind(abates)
        .bind(novas)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }
}

/// O pagamento não vale mais: as linhas largam ele e voltam a esperar, sem o abatimento que veio dele. A repassada por
/// percentual sai do mês fechado, que continua como foi guardado.
async fn solta(tx: &mut Tx, lancamento: Uuid) -> Resposta<()> {
    libera(tx).await?;
    sqlx::query(
        "update producao set situacao = 'aguarda', recebido_em = null, taxa = 0, lancamento_id = null, \
            desconto = greatest(desconto - abatido, 0), abatido = 0, \
            desconto_nome = nullif(desconto_nome, 'Abatido no pagamento'), \
            fechamento_id = case when repasse_fixo then fechamento_id end, versao = versao + 1 \
         where lancamento_id = $1 and situacao <> 'cancelado'",
    )
    .bind(lancamento)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// O que faltava não se cobra mais: o atendimento fica valendo o que foi pago, e a parte perdoada sai da conta de quem
/// atendeu. A repassada por valor fixo espera inteira na última conta, e fica com o que já entrou.
pub async fn perdoa(tx: &mut Tx, conta: Uuid) -> Resposta<()> {
    sqlx::query(
        "update producao set situacao = 'cancelado', lancamento_id = null, explicacao = 'O que faltava não será cobrado', versao = versao + 1 \
         where lancamento_id = $1 and situacao in ('aguarda','glosa') and parte_de is not null and fechamento_id is null",
    )
    .bind(conta)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "with recursive sobe as (select l.id, l.resto_de, l.situacao, l.dia, 0 as passo from lancamentos l where l.id = $1 \
             union all select l.id, l.resto_de, l.situacao, l.dia, s.passo + 1 from sobe s join lancamentos l on l.id = s.resto_de) \
         update producao p set lancamento_id = x.id, situacao = 'recebido', recebido_em = x.dia, versao = p.versao + 1 \
         from (select id, dia from sobe where situacao = 'confirmado' order by passo limit 1) x \
         where p.lancamento_id = $1 and p.situacao in ('aguarda','glosa') and p.repasse_fixo",
    )
    .bind(conta)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Os atendimentos que a própria pessoa pagou com este pagamento.
pub async fn da_pessoa(tx: &mut Tx, raiz: Uuid) -> Resposta<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "select id from producao where lancamento_id = $1 and convenio_id is null and situacao <> 'cancelado'",
    )
    .bind(raiz)
    .fetch_all(&mut **tx)
    .await?)
}

/// Destes, os que ficaram sem pagamento porque o dinheiro voltou inteiro: não voltam a cobrar sozinhos.
pub async fn devolvidos(tx: &mut Tx, fuso: &str, ids: &[Uuid]) -> Resposta<()> {
    sqlx::query(
        "update producao set devolvida_em = (now() at time zone $2)::date \
         where id = any($1) and lancamento_id is null and situacao = 'aguarda'",
    )
    .bind(ids)
    .bind(fuso)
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
        sqlx::query_as(
            "select l.tipo, l.situacao, l.valor + l.desconto + coalesce(p.valor, 0), l.taxa + coalesce(p.taxa, 0), l.dia \
             from lancamentos l left join lateral (select sum(x.valor + x.desconto)::bigint as valor, sum(x.taxa)::bigint as taxa \
               from lancamentos x where x.parte_de = l.id and x.situacao <> 'cancelado') p on true \
             where l.id = $1 and l.parte_de is null and l.estorno_de is null for update of l",
        )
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
    if let Some(c) = n.compromisso_id {
        // O atendimento que acaba já lança o serviço dele. O mesmo serviço de novo seria cobrar duas vezes.
        let ja: bool = sqlx::query_scalar(
            "select exists (select 1 from producao where compromisso_id = $1 and procedimento_id = $2 and automatica \
               and situacao <> 'cancelado' and id <> $3)",
        )
        .bind(c)
        .bind(n.procedimento_id)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if ja {
            return Err(Erro::conflito(
                "ja_lancado",
                "Este serviço já foi lançado quando o atendimento acabou.",
            ));
        }
    }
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
                          coalesce($12, preco_do_convenio($1, $7, p.id, coalesce($10, (now() at time zone $11)::date)), p.preco), $13, $14, $15, $16, $17 \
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
    if let Some(l) = n.lancamento_id {
        // A conta pode já ter desconto ou devolução: a linha leva a parte dela.
        acerta(&mut tx, &s, l, None, false, "").await?;
    }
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
    /// O número que o convênio deu para este atendimento.
    #[serde(default, deserialize_with = "veio")]
    senha: Option<Option<String>>,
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
    let mexe_na_senha = m.senha.is_some();
    let senha = texto(m.senha.flatten(), 40, "Senha")?.filter(|t| t.chars().count() > 1);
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
    // Linha cancelada larga o pagamento: ele fica livre para cobrir outra.
    let lancamento = if cancela { None } else { m.lancamento_id.unwrap_or(antes.lancamento_id) };
    // O abatimento veio do pagamento e fica com ele. O desconto que era só da linha continua nela.
    let larga = antes.lancamento_id.is_some() && lancamento != antes.lancamento_id;
    let desconto = m.desconto.unwrap_or(if larga { antes.desconto - antes.abatido } else { antes.desconto });
    let (mut situacao, mut recebido_em, mut taxa) = match m.situacao.as_deref() {
        Some(nova) => (nova, None, 0),
        // Sessão de pacote pago antes da Silvea: está paga, e não há lançamento para mostrar.
        None if recebida && continua && lancamento.is_none() => ("recebido", antes.recebido_em, antes.taxa),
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
                          valor = $10, desconto = $11, abatido = case when $20 then 0 else least(p.abatido, $11) end, \
                          desconto_nome = coalesce($12, case when $20 then nullif(p.desconto_nome, 'Abatido no pagamento') else p.desconto_nome end), \
                          lancamento_id = $13, situacao = $14, recebido_em = $15, taxa = $16, \
                          explicacao = case when $17::text is not null then $17 when $14 = p.situacao then p.explicacao end, \
                          senha = case when $18 then $19 else p.senha end, versao = p.versao + 1 \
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
    .bind(mexe_na_senha)
    .bind(senha)
    .bind(larga)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    if nova.is_none() {
        return Err(Erro::VersaoAntiga);
    }
    if let Some(l) = lancamento
        && (Some(l) != antes.lancamento_id || m.valor.is_some() || m.desconto.is_some())
    {
        acerta(&mut tx, &s, l, None, false, "").await?;
    }
    if cancela {
        // As outras parcelas são do mesmo atendimento. A que já entrou fica: tirar dinheiro é no caixa.
        sqlx::query(
            "update producao set situacao = 'cancelado', lancamento_id = null, explicacao = 'O atendimento foi cancelado', versao = versao + 1 \
             where parte_de = $1 and situacao in ('aguarda','glosa') and fechamento_id is null",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    let p = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(p))
}
