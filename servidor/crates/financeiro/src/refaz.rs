//! O horário mudou de serviço, ou de quem atende, e o preço dele mudou junto. O que já entrou continua valendo: o que
//! falta passa a ser a diferença para o preço novo, e o que passou dele fica de crédito da pessoa.

use nucleo::{Resposta, Sessao, banco::Tx, novo_id};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{corrige::libera, credito, tipos::traduz};

/// Quanto o horário custa para quem paga do bolso. `None` se a clínica não disse o preço, se é do convênio ou do pacote.
pub async fn preco(tx: &mut Tx, compromisso: Uuid) -> Resposta<Option<i64>> {
    Ok(sqlx::query_scalar(
        "select coalesce(pt.preco, t.preco) from compromissos c join pacientes p on p.id = c.paciente_id \
           join tipos_atendimento t on t.id = c.tipo_id \
           left join profissional_tipos pt on pt.tipo_id = c.tipo_id and pt.profissional_id = c.profissional_id \
         where c.id = $1 and (c.particular or c.convenio_id is null and coalesce(p.convenio, 'Particular') = 'Particular') \
           and not exists (select 1 from pacote_usos u where u.compromisso_id = c.id and u.vale)",
    )
    .bind(compromisso)
    .fetch_optional(&mut **tx)
    .await?
    .flatten())
}

#[derive(FromRow)]
struct Conta {
    id: Uuid,
    previsto: bool,
    parte: bool,
    valor: i64,
    desconto: i64,
    devolvido: i64,
}

/// Chame depois da troca, com o preço de antes. O horário já está preso por quem chama.
pub async fn conta(tx: &mut Tx, s: &Sessao, compromisso: Uuid, antes: Option<i64>) -> Resposta<()> {
    let Some(novo) = preco(tx, compromisso).await? else { return Ok(()) };
    // Mês de repasse fechado, convênio e pacote têm o caminho deles: ali quem acerta é gente.
    let (presa, feita): (bool, bool) = sqlx::query_as(
        "select coalesce(bool_or(fechamento_id is not null or convenio_id is not null or pacote_uso_id is not null), false), count(*) > 0 \
         from producao where compromisso_id = $1 and automatica and situacao <> 'cancelado'",
    )
    .bind(compromisso)
    .fetch_one(&mut **tx)
    .await?;
    if presa || (antes == Some(novo) && !feita) {
        return Ok(());
    }
    // O atendimento que já terminou nasce de novo no fim, com o serviço e o preço certos.
    if feita {
        sqlx::query("select fila_do_repasse($1)").bind(s.clinica.id).execute(&mut **tx).await?;
        sqlx::query(
            "update producao set situacao = 'cancelado', versao = versao + 1 where compromisso_id = $1 and automatica and situacao <> 'cancelado'",
        )
        .bind(compromisso)
        .execute(&mut **tx)
        .await?;
    }
    if antes != Some(novo) {
        acerta(tx, s, compromisso, novo).await?;
    }
    if feita {
        sqlx::query("select produz_da_visita($1, $2)")
            .bind(s.clinica.id)
            .bind(compromisso)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

async fn acerta(tx: &mut Tx, s: &Sessao, compromisso: Uuid, novo: i64) -> Resposta<()> {
    // Só as contas da visita: o procedimento lançado à mão, o orçamento e o pacote têm preço próprio.
    let contas: Vec<Conta> = sqlx::query_as(
        "select l.id, l.situacao = 'previsto' as previsto, l.parte_de is not null as parte, l.valor, l.desconto, \
           (select coalesce(sum(d.valor), 0)::bigint from lancamentos d where d.estorno_de = l.id and d.situacao <> 'cancelado') as devolvido \
         from lancamentos l where l.compromisso_id = $1 and l.tipo = 'entrada' and l.situacao <> 'cancelado' and l.convenio_id is null \
           and l.estorno_de is null and l.credito_de is null and l.orcamento_id is null and l.pacote_id is null \
           and not exists (select 1 from producao o where o.lancamento_id = coalesce(l.parte_de, l.id) and not o.automatica and o.situacao <> 'cancelado') \
         order by l.id for update of l",
    )
    .bind(compromisso)
    .fetch_all(&mut **tx)
    .await?;
    let pagas: Vec<&Conta> = contas.iter().filter(|c| !c.previsto).collect();
    let abertas: Vec<&Conta> = contas.iter().filter(|c| c.previsto && !c.parte).collect();
    let pago: i64 = pagas.iter().map(|c| c.valor + c.desconto - c.devolvido).sum();
    let falta = (novo - pago).max(0);
    match (abertas.split_last(), pagas.first()) {
        (Some((ultima, outras)), _) => {
            for c in outras {
                larga(tx, s, c.id).await?;
            }
            if falta == 0 {
                larga(tx, s, ultima.id).await?;
            } else {
                // O desconto combinado na conta acompanha o preço.
                let desconto = i128::from(ultima.desconto) * i128::from(falta)
                    / i128::from((ultima.valor + ultima.desconto).max(1));
                let desconto = i64::try_from(desconto).unwrap_or(0).clamp(0, falta - 1);
                sqlx::query(
                    "with m as (update lancamentos set valor = $2, desconto = $3, versao = versao + 1 where id = $1 returning id, versao) \
                     select avisa('caixa', id, versao) from m",
                )
                .bind(ultima.id)
                .bind(falta - desconto)
                .bind(desconto)
                .execute(&mut **tx)
                .await
                .map_err(|e| traduz(e.into()))?;
            }
        }
        (None, Some(paga)) if falta > 0 => {
            sqlx::query(
                "with n as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, \
                     compromisso_id, resto_de, criado_por) \
                   select l.clinica_id, $2, l.tipo, t.nome, l.categoria, $3, h.hoje, h.hoje, l.paciente_id, l.compromisso_id, \
                     coalesce(l.parte_de, l.id), $4 \
                   from lancamentos l join compromissos c on c.id = l.compromisso_id join tipos_atendimento t on t.id = c.tipo_id, \
                     (select (now() at time zone $5)::date as hoje) h \
                   where l.id = $1 returning id, versao) select avisa('caixa', id, versao) from n",
            )
            .bind(paga.id)
            .bind(novo_id())
            .bind(falta)
            .bind(s.usuario)
            .bind(&s.clinica.fuso)
            .execute(&mut **tx)
            .await
            .map_err(|e| traduz(e.into()))?;
        }
        _ => {}
    }
    let mut sobra = pago - novo;
    if sobra <= 0 {
        return Ok(());
    }
    libera(tx).await?;
    // Do último pagamento para o primeiro. O dinheiro não sai do caixa nem muda de dia: muda o que ele paga.
    for c in pagas.iter().rev() {
        let vai = sobra.min(c.valor - c.devolvido);
        if vai <= 0 {
            continue;
        }
        credito::guarda(tx, s.clinica.id, c.id, vai).await?;
        if vai == c.valor {
            larga(tx, s, c.id).await?;
        } else {
            sqlx::query(
                "with m as (update lancamentos set valor = valor - $2, taxa = least(taxa, valor - $2), versao = versao + 1 \
                   where id = $1 returning id, versao) select avisa('caixa', id, versao) from m",
            )
            .bind(c.id)
            .bind(vai)
            .execute(&mut **tx)
            .await
            .map_err(|e| traduz(e.into()))?;
        }
        sobra -= vai;
    }
    Ok(())
}

async fn larga(tx: &mut Tx, s: &Sessao, conta: Uuid) -> Resposta<()> {
    sqlx::query(
        "with m as (update lancamentos set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $2, \
             cancelado_motivo = 'O serviço do horário mudou', versao = versao + 1 where id = $1 returning id, versao) \
         select avisa('caixa', id, versao) from m",
    )
    .bind(conta)
    .bind(s.usuario)
    .execute(&mut **tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    Ok(())
}
