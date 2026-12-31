//! Quem precisava voltar e não marcou. O prazo nasce ao finalizar, do tipo de atendimento ou do que o
//! profissional pediu, e some da lista quando a pessoa marca.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Busca, Caminho, Corpo},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    compromissos::{fecha, por_que},
    tipos::{Compromisso, Dia, Hora, Lista, Pessoa, colunas, texto},
};

const PAGINA: usize = 50;

#[derive(Serialize, FromRow)]
pub struct Retorno {
    /// O atendimento que pediu o retorno.
    id: Uuid,
    #[sqlx(flatten)]
    paciente: Pessoa,
    telefone: Option<String>,
    profissional_id: Uuid,
    tipo_id: Uuid,
    atendido_em: Hora,
    retorno_em: Dia,
    atrasado_dias: i32,
    versao: i32,
}

#[derive(Deserialize)]
pub struct Pedido {
    profissional_id: Option<Uuid>,
    cursor: Option<Uuid>,
}

/// Vence nos próximos 14 dias ou venceu nos últimos 180. Quem foi atendido hoje aparece com qualquer prazo: é na
/// saída que se marca. Primeiro o que vence antes.
pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Pedido>,
) -> Resposta<Json<Lista<Retorno>>> {
    s.exige(Permissao::VerAgenda)?;
    app.exige_modulo(&s, "retorno_no_prazo").await?;
    let mut tx = app.tx(&s).await?;
    // O último corte de dia não tira ninguém: ele começa no prazo mais antigo que a lista pode ter, para o banco
    // andar no índice sem passar por todo retorno velho da clínica.
    let itens = sqlx::query_as::<_, Retorno>(
        "select c.id, c.paciente_id, coalesce(p.nome_social, p.nome) as paciente_nome, \
                case when $5 then p.telefone end as telefone, c.profissional_id, c.tipo_id, c.inicio as atendido_em, \
                c.retorno_em, greatest((now() at time zone $1)::date - c.retorno_em, 0) as atrasado_dias, c.versao \
         from compromissos c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
         where c.situacao = 'finalizado' and c.retorno_em is not null and c.retorno_dispensado is null \
           and not exists (select 1 from pacientes_ficha f where f.clinica_id = c.clinica_id and f.paciente_id = c.paciente_id \
                             and f.falecido_em is not null) \
           and (c.retorno_em between (now() at time zone $1)::date - 180 and (now() at time zone $1)::date + 14 \
                or (c.inicio at time zone $1)::date = (now() at time zone $1)::date) \
           and c.retorno_em >= least((now() at time zone $1)::date - 180, (select min(h.retorno_em) from compromissos h \
                 where h.inicio >= (now() at time zone $1)::date::timestamp at time zone $1 \
                   and h.inicio < ((now() at time zone $1)::date + 1)::timestamp at time zone $1)) \
           and ($2::uuid is null or c.profissional_id = $2) \
           and not exists (select 1 from compromissos n where n.clinica_id = c.clinica_id and n.paciente_id = c.paciente_id \
                             and n.profissional_id = c.profissional_id and n.inicio > c.inicio \
                             and n.situacao not in ('cancelado','faltou')) \
           and ($3::uuid is null or (c.retorno_em, c.id) > (select x.retorno_em, x.id from compromissos x where x.id = $3)) \
         order by c.retorno_em, c.id limit $4",
    )
    .bind(&s.clinica.fuso)
    .bind(q.profissional_id)
    .bind(q.cursor)
    .bind(i64::try_from(PAGINA + 1).unwrap_or(51))
    .bind(s.exige(Permissao::VerFichaPaciente).is_ok())
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(itens, PAGINA, |r| r.id)))
}

#[derive(Deserialize)]
pub struct Pedir {
    versao: i32,
    /// Até quando voltar. Vazio tira o prazo.
    em: Option<Dia>,
    /// Não precisa mais voltar, e por quê.
    dispensa: Option<String>,
}

pub async fn pede(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(p): Corpo<Pedir>,
) -> Resposta<Json<Compromisso>> {
    if s.exige(Permissao::EditarAgenda).is_err() {
        s.exige(Permissao::EditarProntuario)?;
    }
    let dispensa = texto(p.dispensa, 300, "Motivo")?;
    if dispensa.as_ref().is_some_and(|d| d.chars().count() < 3) {
        return Err(Erro::invalido("falta_motivo", "Diga por que não precisa voltar."));
    }
    let mut tx = app.tx(&s).await?;
    let c = sqlx::query_as::<_, Compromisso>(concat!(
        "with c as (update compromissos a set retorno_em = case when $4::text is null then $3 else a.retorno_em end, \
                      retorno_dispensado = $4, versao = a.versao + 1 \
                    where a.id = $1 and a.versao = $2 and a.situacao in ('atendimento','finalizado') \
                      and ($3::date is null or $3 > (a.inicio at time zone $5)::date) returning *) select ",
        colunas!(),
        " from c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id"
    ))
    .bind(id)
    .bind(p.versao)
    .bind(p.em)
    .bind(&dispensa)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(c) = c else { return Err(por_que(&mut tx, id, p.versao, None).await) };
    let acao = if dispensa.is_some() { "dispensou_retorno" } else { "pediu_retorno" };
    fecha(tx, &s, acao, &c, json!({ "em": p.em, "motivo": dispensa })).await?;
    Ok(Json(c))
}
