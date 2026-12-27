//! A história do paciente que não é prontuário: horários, dinheiro e mensagens de qualquer data, numa lista só.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

const PAGINA: usize = 30;

#[derive(Deserialize)]
pub struct Pagina {
    cursor: Option<String>,
}

#[derive(FromRow, Serialize)]
struct Movimento {
    tipo: String,
    id: Uuid,
    #[serde(with = "rfc3339")]
    quando: OffsetDateTime,
    titulo: String,
    texto: Option<String>,
    situacao: String,
    valor: Option<i64>,
    por: Option<String>,
}

/// Microssegundos e id do último que apareceu.
fn le_cursor(c: Option<&str>) -> Resposta<(Option<OffsetDateTime>, Uuid)> {
    let Some(c) = c.filter(|c| !c.is_empty()) else { return Ok((None, Uuid::max())) };
    c.split_once('_')
        .and_then(|(q, id)| {
            let q =
                OffsetDateTime::from_unix_timestamp_nanos(i128::from(q.parse::<i64>().ok()?) * 1000).ok()?;
            Some((Some(q), id.parse().ok()?))
        })
        .ok_or_else(|| Erro::invalido("pedido_invalido", "O endereço veio incompleto."))
}

/// Cada pessoa vê só o que o cargo dela já mostra em outra tela.
pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(p): Busca<Pagina>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFichaPaciente)?;
    let (quando, ultimo) = le_cursor(p.cursor.as_deref())?;
    let mut tx = app.tx(&s).await?;
    // `(select $6)`, e não `$6`: um "não" solto faz o Postgres esquecer o paciente, planejar a tabela inteira e chamar
    // ajudantes para não ler nada.
    let mut itens: Vec<Movimento> = sqlx::query_as(
        "select * from ( \
             (select 'horario' as tipo, c.id, c.inicio as quando, t.nome as titulo, \
                  case when c.situacao = 'cancelado' then c.motivo end as texto, c.situacao, \
                  null::bigint as valor, d.nome as por \
              from compromissos c join tipos_atendimento t on t.id = c.tipo_id \
                  join profissionais d on d.id = c.profissional_id \
              where c.paciente_id = $1 and (select $5) and ($2::timestamptz is null or (c.inicio, c.id) < ($2, $3)) \
                  and not (c.pelo_atendimento and c.situacao = 'cancelado') \
                  and not ($8 and exists (select 1 from atendimentos a where a.compromisso_id = c.id and a.enganado_em is null)) \
              order by c.inicio desc, c.id desc limit $4) \
             union all \
             (select 'dinheiro', l.id, l.q, l.descricao, \
                  case when l.parcelas > 1 then 'Parcela ' || l.parcela || ' de ' || l.parcelas end, \
                  case when exists (select 1 from lancamentos e where e.estorno_de = l.id) then 'estornado' else l.situacao end, \
                  case l.tipo when 'saida' then -l.valor else l.valor end, null \
              from (select x.*, coalesce(x.confirmado_em, x.vence_em::timestamp at time zone $9) as q \
                    from lancamentos x where x.paciente_id = $1 and (select $6)) l \
              where l.q < now() + interval '45 days' and ($2::timestamptz is null or (l.q, l.id) < ($2, $3)) \
              order by l.q desc, l.id desc limit $4) \
             union all \
             (select 'mensagem', m.id, m.criada_em, 'Mensagem por ' || m.canal, left(m.texto, 300), m.situacao, null, null \
              from mensagens m \
              where m.paciente_id = $1 and (select $7) and ($2::timestamptz is null or (m.criada_em, m.id) < ($2, $3)) \
              order by m.criada_em desc, m.id desc limit $4)) x \
         order by quando desc, id desc limit $4",
    )
    .bind(id)
    .bind(quando)
    .bind(ultimo)
    .bind(i64::try_from(PAGINA + 1).unwrap_or(31))
    .bind(s.permissoes.tem(Permissao::VerAgenda))
    .bind(s.permissoes.tem(Permissao::VerFinanceiro))
    .bind(s.permissoes.tem(Permissao::GerenciarCampanhas))
    .bind(s.permissoes.tem(Permissao::VerProntuario))
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    if itens.is_empty() {
        let ha: bool = sqlx::query_scalar("select exists (select 1 from pacientes where id = $1)")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        if !ha {
            return Err(Erro::NaoEncontrado);
        }
    }
    tx.commit().await?;
    let tem_mais = itens.len() > PAGINA;
    itens.truncate(PAGINA);
    let cursor = itens
        .last()
        .filter(|_| tem_mais)
        .map(|u| format!("{}_{}", u.quando.unix_timestamp_nanos() / 1000, u.id.simple()));
    Ok(Json(json!({ "itens": itens, "cursor": cursor })))
}
