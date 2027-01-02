//! O mês do caixa já fechado, visto de quem mexe no dinheiro. Cancelar um pagamento dele não muda o que o contador levou:
//! o dinheiro volta hoje, numa saída ligada ao pagamento, e a conta de quem atendeu se acerta como numa devolução.

use nucleo::{Erro, Resposta, Sessao, banco::Tx};
use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    caixa::{Lancamento, sem_recuperado},
    producao,
    tipos::{Dia, Mes, com_historico, escrita, tem_nota, tem_recibo, traduz},
};

/// O banco recusou porque o dia cai num mês já fechado, do repasse ou do caixa. O Pix que chega atrasado conta hoje.
pub fn e_de_mes_fechado(e: &Erro) -> bool {
    matches!(e.regra(), Some("mes_fechado" | "caixa_fechado"))
}

pub async fn fechado(tx: &mut Tx, dia: Dia) -> Resposta<bool> {
    Ok(sqlx::query_scalar(
        "select exists (select 1 from caixa_fechamentos where mes = date_trunc('month', $1::date)::date and reaberto_em is null)",
    )
    .bind(dia)
    .fetch_one(&mut **tx)
    .await?)
}

/// O dia em que o dinheiro entrou, dito por quem recebe: nunca depois de hoje, nem num mês que o contador já levou, nem
/// numa gaveta já contada. A de hoje ainda se conta de novo.
pub async fn aceita(tx: &mut Tx, fuso: &str, dia: Dia, forma: &str) -> Resposta<()> {
    let (futuro, passou, contada): (bool, bool, bool) = sqlx::query_as(
        "select $1 > h.hoje, $1 < h.hoje, $3 = 'dinheiro' and $1 < h.hoje and exists (select 1 from rdo_anotacoes \
           where dia = $1 and contado is not null and tirada_em is null) from (select (now() at time zone $2)::date as hoje) h",
    )
    .bind(dia)
    .bind(fuso)
    .bind(forma)
    .fetch_one(&mut **tx)
    .await?;
    if futuro {
        return Err(Erro::invalido(
            "dia_futuro",
            "Este dia ainda não chegou. Use hoje ou um dia que já passou.",
        ));
    }
    if passou && fechado(tx, dia).await? {
        let m = Mes::de(dia.0);
        return Err(Erro::conflito(
            "caixa_fechado",
            format!(
                "O caixa de {} já foi fechado. Use um dia do mês aberto, ou abra esse mês no Caixa, toque em Reabrir e receba de novo.",
                m.nome()
            ),
        ));
    }
    if contada {
        return Err(Erro::conflito(
            "gaveta_conferida",
            "A gaveta desse dia já foi contada. Tire a contagem em Relatórios, O dia, e receba de novo. Ou use hoje.",
        ));
    }
    Ok(())
}

/// A saída que nasceu no mês aberto no lugar do cancelamento.
#[derive(Serialize, FromRow)]
pub struct Acerto {
    id: Uuid,
    dia: Dia,
    valor: i64,
}

pub async fn o_acerto(tx: &mut Tx, pagamento: Uuid, quem: Uuid) -> Resposta<Option<Acerto>> {
    Ok(sqlx::query_as(
        "select id, dia, valor from lancamentos where estorno_de = $1 and situacao = 'confirmado' and criado_por = $2 \
         order by id desc limit 1",
    )
    .bind(pagamento)
    .bind(quem)
    .fetch_optional(&mut **tx)
    .await?)
}

fn reabra(diz: &str) -> Erro {
    Erro::conflito("caixa_fechado", format!("O caixa do mês deste lançamento já foi fechado. {diz}"))
}

/// Cancela o pagamento `l`, de mês fechado, sem mexer nele. Em duas formas, volta cada uma pela sua.
pub async fn acerta(tx: &mut Tx, s: &Sessao, l: &Lancamento, versao: i32, porque: &str) -> Resposta<()> {
    if l.tipo != "entrada" {
        return Err(reabra("Lance hoje a entrada do que voltou, ou reabra o mês."));
    }
    let raiz = l.parte_de.unwrap_or(l.id);
    // Nestes dois, cancelar mexe em mais do que o dinheiro que voltou: a recusa reabre, e o imposto retido sai junto.
    let (recuperado, retido): (bool, bool) = sqlx::query_as(
        "select exists (select 1 from glosas where lancamento_id = $1), \
            exists (select 1 from lancamentos where (id = $1 or parte_de = $1) and retido_em is not null and situacao = 'confirmado')",
    )
    .bind(raiz)
    .fetch_one(&mut **tx)
    .await?;
    sem_recuperado(tx, raiz).await?;
    if recuperado {
        return Err(reabra(
            "Este dinheiro é de uma recusa recuperada do convênio: reabra o mês para cancelar.",
        ));
    }
    if retido {
        return Err(reabra("O convênio reteve imposto neste pagamento: reabra o mês para cancelar."));
    }
    // O papel que vale diz o valor cheio: sai antes do dinheiro, como no mês aberto.
    let (recibo, nota): (bool, bool) = sqlx::query_as(
        "select exists (select 1 from lancamentos where (id = $1 or parte_de = $1) and situacao = 'confirmado' and recibo_deste(id) is not null), \
            exists (select 1 from lancamentos l join nota_lancamentos x on x.lancamento_id = l.id and x.vale join notas n on n.id = x.nota_id \
              where (l.id = $1 or l.parte_de = $1) and n.situacao in ('na_fila', 'emitida'))",
    )
    .bind(raiz)
    .fetch_one(&mut **tx)
    .await?;
    if recibo || nota {
        return Err(if recibo { tem_recibo() } else { tem_nota() });
    }
    let preso = sqlx::query("update lancamentos set versao = versao + 1 where id = $1 and versao = $2 and situacao = 'confirmado'")
        .bind(l.id)
        .bind(versao)
        .execute(&mut **tx)
        .await?;
    if preso.rows_affected() == 0 {
        return Err(Erro::VersaoAntiga);
    }
    sqlx::query("select 1 from lancamentos where id = $1 or parte_de = $1 order by id for update")
        .bind(raiz)
        .execute(&mut **tx)
        .await?;
    escrita(
        concat!(
            "with o as (select l.*, l.valor - (select coalesce(sum(d.valor), 0) from lancamentos d \
                          where d.estorno_de = l.id and d.situacao <> 'cancelado')::bigint as resta \
                        from lancamentos l where (l.id = $4 or l.parte_de = $4) and l.situacao = 'confirmado'), \
                  n as (insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, \
                          dia, confirmado_em, confirmado_por, paciente_id, convenio_id, compromisso_id, estorno_de, criado_por) \
                        select $1, id_em_ordem(), 'saida', 'confirmado', left('Cancelado: ' || o.descricao, 200), 'devolucoes', o.resta, \
                          coalesce(o.forma, 'transferencia'), h.hoje, h.hoje, now(), $2, o.paciente_id, o.convenio_id, o.compromisso_id, \
                          o.id, $2 \
                        from o, (select (now() at time zone $5)::date as hoje) h where o.resta > 0 returning id, valor), \
                  m as (select $3::uuid as id, $7::int as versao, jsonb_build_object('devolucao', x.id, 'valor', x.valor, \
                          'motivo', $6::text) as detalhe from (select (array_agg(id order by id desc))[1] as id, sum(valor) as valor from n) x \
                        where x.id is not null)",
            com_historico!("acertou", "caixa")
        ),
        s,
    )
    .bind(l.id)
    .bind(raiz)
    .bind(&s.clinica.fuso)
    .bind(porque)
    .bind(versao + 1)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| traduz(e.into()))?
    .ok_or_else(|| Erro::conflito("ja_devolvido", "Este dinheiro já foi devolvido inteiro. Não há o que cancelar."))?;
    let ultima: Uuid = sqlx::query_scalar(
        "select d.id from lancamentos d join lancamentos o on o.id = d.estorno_de \
         where (o.id = $1 or o.parte_de = $1) and d.situacao = 'confirmado' order by d.id desc limit 1",
    )
    .bind(raiz)
    .fetch_one(&mut **tx)
    .await?;
    producao::acerta(tx, s, raiz, Some(ultima), false, &format!("Pagamento devolvido: {porque}")).await
}
