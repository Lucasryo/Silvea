//! O dinheiro do convênio como um caminho: feito, enviado, pago, e o desvio do que foi negado. A linha nasce sozinha
//! quando o atendimento acaba (`banco/migracoes/0098_convenios.sql`); daqui em diante quem a leva é a pessoa, em lote.

pub mod aviso;
pub mod conta;
pub mod ficha;
pub mod glosas;
pub mod guias;
pub mod lote;
pub mod vinculo;

use axum::{Json, extract::State};
use nucleo::{App, Permissao as P, Resposta, Sessao, banco::Tx, erro::Busca, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, types::Json as J};
use uuid::Uuid;

use crate::tipos::{Dia, Lista, Mes, Nome};

pub fn exige(s: &Sessao, quais: &[P]) -> Resposta<()> {
    if quais.iter().any(|p| s.permissoes.tem(*p)) { Ok(()) } else { s.exige(quais[0]) }
}
/// O caminho inteiro mostra dinheiro da clínica: não é de quem atende nem da recepção.
pub const VE: &[P] = &[P::VerFaturamento, P::VerFinanceiro];
pub const ENVIA: &[P] = &[P::GerenciarLotesTiss, P::EditarFinanceiro];
pub const RECEBE: &[P] = &[P::BaixarGuia, P::EditarFinanceiro];
pub const NEGA: &[P] = &[P::RegistrarGlosa, P::EditarFinanceiro];

/// Quantos dias antes do fim um prazo já pede atenção.
const PERTO: i32 = 5;

#[derive(Deserialize)]
pub struct Quando {
    /// O mês do atendimento. Sem ele, tudo que está em aberto e o que entrou neste mês.
    mes: Option<Mes>,
}

/// `$1` fuso, `$2` mês. Visitas de convênio que acabaram e não viraram conta. Com mais de dois meses, só aparecem
/// quando se escolhe o mês delas.
macro_rules! sem_conta {
    () => {
        "h as (select (now() at time zone $1)::date as hoje), \
         soltas as (select c.id, c.tipo_id, nullif(p.convenio, 'Particular') as texto, \
         convenio_da_visita(c.clinica_id, c.convenio_id, nullif(p.convenio, 'Particular'), p.convenio_id) as convenio_id \
           from h join compromissos c on c.situacao = 'finalizado' \
             and c.inicio >= (coalesce($2::date, h.hoje - 62)::timestamp at time zone $1) \
             and ($2::date is null or c.inicio < (($2::date + interval '1 month') at time zone $1)) \
           join pacientes p on p.id = c.paciente_id join tipos_atendimento t on t.id = c.tipo_id and not \
           t.fora_do_convenio \
           where not c.particular and (c.convenio_id is not null or coalesce(p.convenio, 'Particular') <> 'Particular') \
             and not exists (select 1 from producao o where o.compromisso_id = c.id and o.situacao <> \
             'cancelado') \
             and not exists (select 1 from pacote_usos u where u.compromisso_id = c.id and u.vale)) "
    };
}
pub(crate) use sem_conta;

/// `GET /convenios/caminho`: cada convênio com as paradas dele, o que emperrou em cada uma e o que ninguém cobrou.
pub async fn caminho(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Quando>,
) -> Resposta<Json<Value>> {
    exige(&s, VE)?;
    let mut tx = app.tx(&s).await?;
    let J(v): J<Value> = sqlx::query_scalar(concat!(
        "with ",
        sem_conta!(),
        // O prazo conta feriado dia a dia: uma vez por convênio e dia, e não por linha.
        ", prazos as materialized (select d.convenio_id, d.dia, prazo_de(d.clinica_id, d.dia, v.enviar_em, \
             v.dias_uteis, v.cai_no_util) as ate from (select distinct clinica_id, convenio_id, dia from \
             producao where convenio_id is not null and situacao = 'aguarda' and entrega_id is null and \
             ($2::date is null or (dia >= $2 and dia < $2 + interval '1 month'))) d \
             join convenios v on v.id = d.convenio_id), \
         l as (select p.convenio_id, p.valor - coalesce(z.abatido, p.abatido) as valor, p.recebido_em, e.paga_ate, h.hoje, \
             case when p.situacao = 'recebido' then 'pago' when p.entrega_id is not null or p.lancamento_id \
             is not null then 'enviado' else 'feito' end as parada, x.ate as envia_ate, \
             p.situacao = 'aguarda' and p.entrega_id is null and coalesce(s.pede_senha, false) and p.senha \
             is null as sem_senha \
           from h join producao p on p.convenio_id is not null and p.situacao in ('aguarda','recebido') \
             and (case when $2::date is null then p.situacao = 'aguarda' or p.recebido_em >= \
             date_trunc('month', h.hoje) \
                       else p.dia >= $2 and p.dia < $2 + interval '1 month' end) \
           left join voltou_depois_do_repasse() z on z.producao_id = p.id \
           left join convenio_entregas e on e.id = p.entrega_id \
           left join convenio_servicos s on s.convenio_id = p.convenio_id and s.procedimento_id = \
           p.procedimento_id \
           left join prazos x on x.convenio_id = p.convenio_id and x.dia = p.dia and p.situacao = \
           'aguarda' and p.entrega_id is null), \
         g as (select g.convenio_id, g.valor, g.situacao, g.contesta_ate, g.responde_ate, h.hoje, g.valor - \
         g.recuperado as falta \
           from h join glosas g on g.situacao in ('aberta','recorrida','perdida') join producao p on p.id = \
           g.producao_id \
           where case when $2::date is null then g.situacao <> 'perdida' or g.respondida_em >= \
           date_trunc('month', h.hoje) \
                      else p.dia >= $2 and p.dia < $2 + interval '1 month' end), \
         a as (select convenio_id, jsonb_build_object('n', count(*) filter (where parada = 'feito'), \
         'valor', coalesce(sum(valor) filter (where parada = 'feito'), 0), \
               'passou', count(*) filter (where envia_ate < hoje), 'perto', count(*) filter (where \
               envia_ate between hoje and hoje + $3), \
               'primeiro', min(envia_ate), 'sem_senha', count(*) filter (where sem_senha)) as feito, \
             jsonb_build_object('n', count(*) filter (where parada = 'enviado'), 'valor', \
             coalesce(sum(valor) filter (where parada = 'enviado'), 0), \
               'passou', count(*) filter (where parada = 'enviado' and paga_ate < hoje), \
               'atrasado', coalesce(sum(valor) filter (where parada = 'enviado' and paga_ate < hoje), 0), \
               'primeiro', min(paga_ate) filter (where parada = 'enviado')) as enviado, \
             jsonb_build_object('n', count(*) filter (where parada = 'pago'), 'valor', coalesce(sum(valor) \
             filter (where parada = 'pago'), 0), \
               'ultimo', max(recebido_em) filter (where parada = 'pago')) as pago from l group by 1), \
         n as (select convenio_id, jsonb_build_object('n', count(*) filter (where situacao <> 'perdida'), \
         'valor', coalesce(sum(valor) filter (where situacao <> 'perdida'), 0), \
               'passou', count(*) filter (where situacao = 'aberta' and contesta_ate < hoje), \
               'perto', count(*) filter (where situacao = 'aberta' and contesta_ate between hoje and hoje + \
               $3), \
               'primeiro', min(contesta_ate) filter (where situacao = 'aberta'), 'contestado', count(*) \
               filter (where situacao = 'recorrida'), \
               'sem_resposta', count(*) filter (where situacao = 'recorrida' and responde_ate < hoje), \
               'perdido', coalesce(sum(falta) filter (where situacao = 'perdida'), 0)) as negado from g \
               group by 1) \
         select jsonb_build_object('hoje', (select hoje from h), 'convenios', coalesce((select \
         jsonb_agg(jsonb_build_object('id', v.id, 'nome', v.nome, 'ativo', v.ativo, \
               'dia_entrega', v.dia_entrega, 'sem_prazo', num_nonnulls(v.enviar_em, v.contestar_em, v.responde_em, v.paga_em) = 0, 'feito', a.feito, \
               'enviado', a.enviado, 'pago', a.pago, 'negado', n.negado) order by v.nome) \
             from convenios v left join a on a.convenio_id = v.id left join n on n.convenio_id = v.id \
             where v.ativo or a.convenio_id is not null or n.convenio_id is not null), '[]'), \
           'soltas', coalesce((select jsonb_agg(x order by x.n desc, x.tipo) from (select f.texto, \
           f.convenio_id, v.nome as convenio, f.tipo_id, t.nome as tipo, count(*) as n, \
               servico_do_tipo(t.clinica_id, t.id) as procedimento_id \
             from soltas f join tipos_atendimento t on t.id = f.tipo_id left join convenios v on v.id = \
             f.convenio_id \
             group by 1, 2, 3, 4, 5, t.clinica_id, t.id) x), '[]'))"
    ))
    .bind(&s.clinica.fuso)
    .bind(q.mes)
    .bind(PERTO)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Quais {
    convenio_id: Uuid,
    /// `feito`, `enviado` ou `pago`. O que foi negado está em `/glosas`.
    parada: String,
    mes: Option<Mes>,
}

#[derive(Serialize, FromRow)]
pub struct Conta {
    id: Uuid,
    dia: Dia,
    paciente: J<Nome>,
    servico: String,
    codigo: Option<String>,
    profissional: String,
    /// Quanto o convênio deve por ela. No que já foi pago, quanto entrou.
    valor: i64,
    senha: Option<String>,
    sem_senha: bool,
    /// O papel que vai junto, nas palavras da ficha do convênio.
    papel: Option<String>,
    envia_ate: Option<Dia>,
    enviada_em: Option<Dia>,
    protocolo: Option<String>,
    paga_ate: Option<Dia>,
    recebido_em: Option<Dia>,
    versao: i32,
}
/// Mais que isto numa parada só, a tela pede para escolher o mês.
const MUITAS: usize = 500;

/// `GET /convenios/linhas`: o que está numa parada, com o que emperrou primeiro.
pub async fn linhas(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Quais>,
) -> Resposta<Json<Lista<Conta>>> {
    exige(&s, VE)?;
    let mut tx = app.tx(&s).await?;
    existe(&mut tx, q.convenio_id).await?;
    // O prazo conta feriado dia a dia: uma vez por dia de atendimento, e não por linha. Vai num mapa, e não numa
    // junção, porque o banco compararia cada linha com todos os dias.
    let itens = sqlx::query_as::<_, Conta>(
        "with prazos as (select jsonb_object_agg(d.dia::text, prazo_de(v.clinica_id, d.dia, v.enviar_em, \
             v.dias_uteis, v.cai_no_util)) as ate from convenios v, (select distinct dia from producao where \
             convenio_id = $1 and situacao = 'aguarda' and entrega_id is null and \
             ($3::date is null or (dia >= $3 and dia < $3 + interval '1 month'))) d where v.id = $1) \
         select * from (select p.id, p.dia, jsonb_build_object('id', c.id, 'nome', coalesce(c.nome_social, \
         c.nome)) as paciente, r.nome as servico, s.codigo, \
             d.curto as profissional, p.valor - coalesce(z.abatido, p.abatido) as valor, p.senha, p.situacao = 'aguarda' and \
             coalesce(s.pede_senha, false) and p.senha is null as sem_senha, s.papel, \
             case when p.situacao = 'aguarda' and p.entrega_id is null then ((select ate from prazos) ->> \
             p.dia::text)::date end as envia_ate, \
             e.enviada_em, e.protocolo, e.paga_ate, p.recebido_em, p.versao \
           from producao p join pacientes c on c.id = p.paciente_id join procedimentos r on r.id = p.procedimento_id \
             join profissionais d on d.id = p.profissional_id left join convenio_entregas e on e.id = \
             p.entrega_id left join voltou_depois_do_repasse() z on z.producao_id = p.id \
             left join convenio_servicos s on s.convenio_id = p.convenio_id and s.procedimento_id = \
             p.procedimento_id \
           where p.convenio_id = $1 and case $2 when 'pago' then p.situacao = 'recebido' \
               when 'enviado' then p.situacao = 'aguarda' and (p.entrega_id is not null or p.lancamento_id \
               is not null) \
               when 'feito' then p.situacao = 'aguarda' and p.entrega_id is null and p.lancamento_id is \
               null end \
             and (case when $3::date is null then p.situacao = 'aguarda' or p.recebido_em >= \
             date_trunc('month', now() at time zone $4) \
                       else p.dia >= $3 and p.dia < $3 + interval '1 month' end)) x \
         order by coalesce(envia_ate, paga_ate) nulls last, dia, id limit $5",
    )
    .bind(q.convenio_id)
    .bind(&q.parada)
    .bind(q.mes)
    .bind(&s.clinica.fuso)
    .bind(i64::try_from(MUITAS + 1).unwrap_or(i64::MAX))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(itens, MUITAS, |l| l.id)))
}

/// Convênio de outra casa não existe aqui.
pub async fn existe(tx: &mut Tx, id: Uuid) -> Resposta<()> {
    let ha: bool = sqlx::query_scalar(
        "select exists (select 1 from convenios where id = \
     $1)",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    if ha { Ok(()) } else { Err(nucleo::Erro::NaoEncontrado) }
}
