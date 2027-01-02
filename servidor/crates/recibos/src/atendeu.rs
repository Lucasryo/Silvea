//! Dizer quem atendeu num pagamento que não tem atendimento, horário nem orçamento. Sem isso, a clínica que recebe no CPF
//! não sabe no nome de quem o recibo sai.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Resposta,
    erro::{Caminho, Corpo},
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    recebe,
    tipos::{de_quem, do_balcao, registra, traduz},
};

#[derive(Deserialize)]
pub struct Atendeu {
    profissional_id: Uuid,
}

#[derive(sqlx::FromRow)]
struct Raiz {
    id: Uuid,
    valor: i64,
    entrou: bool,
    dito: Option<Uuid>,
    /// O atendimento, o horário ou o orçamento já dizem.
    ja_diz: bool,
}

/// `PUT /pagamentos/{id}/quem-atendeu`. Vale para o pagamento inteiro: as formas, a sobra e a devolução são dele.
pub async fn diz(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(a): Corpo<Atendeu>,
) -> Resposta<Json<Value>> {
    do_balcao(&s)?;
    let mut tx = app.tx(&s).await?;
    let r: Raiz = sqlx::query_as(
        "with recursive sobe as (select l.id, coalesce(l.parte_de, l.credito_de, l.veio_de, l.estorno_de) as de from lancamentos l where l.id = $1 \
             union all select l.id, coalesce(l.parte_de, l.credito_de, l.veio_de, l.estorno_de) from sobe s join lancamentos l on l.id = s.de) \
         select l.id, l.valor, l.tipo = 'entrada' and l.situacao = 'confirmado' and l.convenio_id is null as entrou, \
             l.atendeu_id as dito, exists (select 1 from producao p where p.lancamento_id = l.id and p.situacao <> 'cancelado') \
               or l.compromisso_id is not null or exists (select 1 from orcamentos o where o.id = l.orcamento_id and o.profissional_id is not null) as ja_diz \
         from lancamentos l where l.id = (select s.id from sobe s where s.de is null) for update of l",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if !r.entrou {
        return Err(Erro::conflito(
            "passo_invalido",
            "Só se diz quem atendeu em dinheiro que entrou, fora do convênio.",
        ));
    }
    if r.ja_diz {
        return Err(Erro::conflito(
            "ja_se_sabe",
            "O atendimento deste pagamento já diz quem atendeu. Se está errado, corrija nele.",
        ));
    }
    if r.dito != Some(a.profissional_id) {
        let versao: i32 = sqlx::query_scalar(
            "update lancamentos set atendeu_id = $2, versao = versao + 1 where id = $1 returning versao",
        )
        .bind(r.id)
        .bind(a.profissional_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(traduz)?;
        let detalhe = json!({ "profissional_id": a.profissional_id, "valor": r.valor });
        registra(&mut tx, de_quem(&s), "disse_quem_atendeu", ("caixa", r.id, versao), detalhe).await?;
    }
    let v: Vec<_> = recebe::de(&mut tx, &[(r.id, r.valor)]).await?.iter().map(recebe::Parte::quem).collect();
    tx.commit().await?;
    Ok(Json(json!({ "recebeu": v })))
}
