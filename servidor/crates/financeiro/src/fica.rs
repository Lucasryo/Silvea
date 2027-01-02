//! O dinheiro que continua onde está quando outra coisa volta. Cancelar um horário não devolve o que a pessoa pagou,
//! e devolver não apaga o recibo nem a nota: a tela diz isso antes, com estas mesmas frases.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, Sessao, banco::Tx, desfazer::brl, erro::Caminho, sessao::Quem};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::caixa::le;

/// O que se sabe do plano que está para voltar.
#[derive(Default)]
pub struct Volta<'a> {
    /// Lançamentos que voltam junto: destes o plano já fala.
    pub fora: &'a [Uuid],
    /// O passo que volta. O recebimento desfeito depois dele continua desfeito.
    pub desde: Option<Uuid>,
    /// A tela oferece o recebimento para voltar junto.
    pub junto: bool,
}

/// O que continua no caixa destas visitas. Quem não cuida de dinheiro sabe que há, sem o valor.
///
/// # Errors
/// Quando o banco recusa.
pub async fn no_caixa(tx: &mut Tx, s: &Sessao, visitas: &[Uuid], v: Volta<'_>) -> Resposta<Vec<String>> {
    if visitas.is_empty() {
        return Ok(vec![]);
    }
    let (ficou, voltou, desfeito): (i64, i64, i64) = sqlx::query_as(
        "select coalesce(sum(l.valor - d.v) filter (where l.situacao = 'confirmado'), 0)::bigint, \
                coalesce(sum(d.v) filter (where l.situacao = 'confirmado'), 0)::bigint, \
                coalesce(sum(l.valor) filter (where l.situacao <> 'confirmado' and exists (select 1 from passos p \
                  where p.alvo_id = l.id and p.alvo = 'caixa' and p.acao in ('recebeu', 'confirmou') and p.desfeito_por > $3)), 0)::bigint \
         from lancamentos l cross join lateral (select coalesce(sum(e.valor), 0) as v from lancamentos e \
                where e.estorno_de = l.id and e.situacao = 'confirmado' and e.id <> all($2)) d \
         where l.compromisso_id = any($1) and l.tipo = 'entrada' and l.estorno_de is null and l.id <> all($2)",
    )
    .bind(visitas)
    .bind(v.fora)
    .bind(v.desde)
    .fetch_one(&mut **tx)
    .await?;
    let ve = [Permissao::ReceberNoBalcao, Permissao::EditarFinanceiro, Permissao::VerFinanceiro]
        .into_iter()
        .any(|p| s.exige(p).is_ok());
    let desta = if visitas.len() == 1 { "por esta visita" } else { "por estas visitas" };
    let mut l = vec![];
    if ficou > 0 {
        let quanto = if ve { brl(ficou) } else { "O dinheiro".into() };
        let sai = if v.junto { " Para tirar, marque o recebimento para voltar junto." } else { "" };
        l.push(format!("{quanto} já recebido {desta} continua no caixa.{sai}"));
    }
    if voltou > 0 {
        let quanto = if ve { format!(" de {}", brl(voltou)) } else { String::new() };
        l.push(format!("A devolução{quanto} continua valendo. Se a pessoa pagar de novo, receba de novo."));
    }
    if desfeito > 0 {
        let quanto = if ve { format!(" de {}", brl(desfeito)) } else { String::new() };
        l.push(format!("O recebimento{quanto} continua desfeito. Se o dinheiro ficou na clínica, refaça."));
    }
    Ok(l)
}

#[derive(sqlx::FromRow)]
struct Papel {
    recibo: Option<Uuid>,
    recibo_numero: Option<String>,
    nota: Option<Uuid>,
    nota_situacao: Option<String>,
    nota_numero: Option<String>,
    /// Paga atendimento da própria pessoa.
    atendimento: bool,
}

/// `GET /caixa/{id}/devolver`: quanto ainda dá para devolver e o que acontece com o atendimento, com o recibo e com a nota.
pub async fn antes_de_devolver(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    let l = le(&mut tx, &s.clinica.fuso, id).await?;
    if l.tipo != "entrada" || l.situacao != "confirmado" {
        return Err(Erro::conflito("passo_invalido", "Só se devolve dinheiro que entrou."));
    }
    let p: Papel = sqlx::query_as(
        "select r.id as recibo, r.ano || '/' || lpad(r.numero::text, 5, '0') as recibo_numero, n.id as nota, \
                n.situacao as nota_situacao, coalesce(n.numero_nfse, n.numero::text) as nota_numero, \
                exists (select 1 from producao o where o.lancamento_id = $2 and o.convenio_id is null and o.situacao <> 'cancelado') as atendimento \
         from (select 1) u \
         left join recibos r on r.id = recibo_deste($1) \
         left join lateral (select n.* from nota_lancamentos x join notas n on n.id = x.nota_id \
           where x.lancamento_id = $1 and x.vale limit 1) n on true",
    )
    .bind(id)
    .bind(l.parte_de.unwrap_or(id))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut fica = vec!["O sistema não manda o dinheiro. Devolva e registre aqui.".to_owned()];
    if p.atendimento {
        fica.push(
            "Se devolver tudo, o atendimento fica como devolvido e não volta a cobrar sozinho. Para cobrar de novo, \
             escolha ele em Receber."
                .into(),
        );
    }
    if let Some(n) = &p.recibo_numero {
        fica.push(format!(
            "O recibo {n} continua valendo: ele prova que o dinheiro entrou. A devolução ganha um recibo próprio."
        ));
    }
    let n = p.nota_numero.as_deref().unwrap_or_default();
    match p.nota_situacao.as_deref() {
        Some("emitida") => fica.push(format!(
            "A nota {n} continua emitida, com o imposto dela. Se devolver tudo, cancele a nota também."
        )),
        Some("na_fila") => fica.push(format!(
            "A nota {n} está na fila e sai com o valor cheio. Se devolver tudo, tire a nota da fila antes."
        )),
        Some(_) => fica.push(
            "A nota deste pagamento é um rascunho com o valor cheio. Se devolver tudo, descarte a nota."
                .into(),
        ),
        None => {}
    }
    let resta = l.valor - l.devolvido;
    Ok(Json(json!({
        "pagamento": l,
        "resta": resta,
        "recibo": p.recibo.map(|id| json!({ "id": id, "numero": p.recibo_numero })),
        "nota": p.nota.map(|id| json!({ "id": id, "situacao": p.nota_situacao, "numero": p.nota_numero })),
        "fica": fica,
    })))
}
