//! O que cada convênio representa para a clínica num período: linha por linha e em números. Conta pelo dia do
//! atendimento. Só dinheiro e agenda: nada do prontuário entra aqui.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, types::Json as J};
use uuid::Uuid;

use super::{VE, exige, existe, lote::hoje};
use crate::tipos::{Dia, Lista, Mes, Nome, confere_dia};

const PAGINA: u16 = 50;
/// O mês inteiro de um convênio grande numa ida só: na internet lenta, cada página é uma espera.
const PAGINA_MAIOR: u16 = 3_000;

#[derive(Deserialize)]
pub struct Periodo {
    de: Option<Dia>,
    ate: Option<Dia>,
    cursor: Option<Uuid>,
    /// Quantas linhas do extrato por página. Sem isto, cinquenta.
    limite: Option<u16>,
}

impl Periodo {
    /// Sem dizer, é o mês de agora inteiro.
    async fn confere(&self, tx: &mut Tx, s: &Sessao) -> Resposta<(Dia, Dia)> {
        confere_dia(self.de)?;
        confere_dia(self.ate)?;
        let mes = Mes::de(hoje(tx, s).await?.0);
        let ate = self.ate.unwrap_or(mes.ultimo());
        let de = self.de.unwrap_or(Dia(ate.0.replace_day(1).unwrap_or(ate.0)));
        if (0..=366).contains(&(ate.0 - de.0).whole_days()) {
            Ok((de, ate))
        } else {
            Err(Erro::invalido("periodo_invalido", "Escolha um período de até um ano."))
        }
    }
}

/// `$1` convênio, `$2` e `$3` o período. O que foi recusado e não voltou sai das recusas; o que foi abatido sem recusa
/// também não entrou. Linha já repassada por valor fixo não guarda o abatimento, e por isso vale o maior dos dois.
/// A que já foi repassada guarda o abatimento do dia do fechamento: o que voltou ou chegou depois está em
/// `voltou_depois_do_repasse`. As recusas se somam uma vez só: procurar as de cada linha lia a tabela inteira a cada uma.
macro_rules! linhas {
    () => {
        "l as (select p.id, p.clinica_id, p.dia, p.paciente_id, p.procedimento_id, p.profissional_id, p.compromisso_id, p.senha, \
             p.valor, p.recebido_em, p.entrega_id, \
             case p.situacao when 'recebido' then p.valor - greatest(coalesce(z.abatido, p.abatido), least(coalesce(g.falta, 0), p.valor)) else 0 end as recebido, \
             case p.situacao when 'recebido' then least(coalesce(g.falta, 0), p.valor) when 'glosa' then p.valor - p.abatido else 0 end as negado, \
             case p.situacao when 'aguarda' then p.valor - p.abatido else 0 end as em_aberto, \
             case p.situacao when 'recebido' then 'pago' when 'glosa' then 'negado' \
               else case when p.entrega_id is not null or p.lancamento_id is not null then 'enviado' else 'feito' end end as situacao \
           from producao p left join (select x.producao_id, sum(x.valor - x.recuperado)::bigint as falta from glosas x \
               where x.situacao <> 'cancelada' group by x.producao_id) g on g.producao_id = p.id \
             left join voltou_depois_do_repasse() z on z.producao_id = p.id \
           where p.convenio_id = $1 and p.dia between $2 and $3 and p.situacao <> 'cancelado'"
    };
}

#[derive(Serialize, FromRow)]
pub struct Feito {
    id: Uuid,
    dia: Dia,
    paciente: J<Nome>,
    servico: String,
    profissional: String,
    /// O combinado para este serviço.
    valor: i64,
    recebido: i64,
    /// O que foi recusado e não voltou. Maior que zero numa linha paga, ela foi paga a menos.
    negado: i64,
    situacao: String,
    compromisso_id: Option<Uuid>,
    senha: Option<String>,
    enviada_em: Option<Dia>,
    protocolo: Option<String>,
    paga_ate: Option<Dia>,
    recebido_em: Option<Dia>,
}

/// `GET /convenios/{id}/extrato`
pub async fn extrato(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Periodo>,
) -> Resposta<Json<Lista<Feito>>> {
    exige(&s, VE)?;
    let limite = q.limite.unwrap_or(PAGINA).clamp(1, PAGINA_MAIOR);
    let mut tx = app.tx(&s).await?;
    existe(&mut tx, id).await?;
    let (de, ate) = q.confere(&mut tx, &s).await?;
    let itens = sqlx::query_as::<_, Feito>(concat!(
        "with ",
        linhas!(),
        " and ($4::uuid is null or (p.dia, p.id) < (select x.dia, x.id from producao x where x.id = $4)) \
           order by p.dia desc, p.id desc limit $5) \
         select l.id, l.dia, jsonb_build_object('id', c.id, 'nome', coalesce(c.nome_social, c.nome)) as paciente, r.nome as servico, \
             d.curto as profissional, l.valor, l.recebido, l.negado, l.situacao, l.compromisso_id, l.senha, \
             e.enviada_em, e.protocolo, e.paga_ate, l.recebido_em \
           from l join pacientes c on c.id = l.paciente_id join procedimentos r on r.id = l.procedimento_id \
             join profissionais d on d.id = l.profissional_id left join convenio_entregas e on e.id = l.entrega_id \
           order by l.dia desc, l.id desc"
    ))
    .bind(id)
    .bind(de)
    .bind(ate)
    .bind(q.cursor)
    .bind(i64::from(limite) + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(itens, limite.into(), |l| l.id)))
}

#[derive(Serialize, FromRow)]
pub struct Numeros {
    #[sqlx(skip)]
    de: Option<Dia>,
    #[sqlx(skip)]
    ate: Option<Dia>,
    /// Horários finalizados que ele paga, também o retorno que não se cobra.
    consultas: i64,
    pacientes: i64,
    faltas: i64,
    /// As linhas cobradas.
    atendimentos: i64,
    faturado: i64,
    recebido: i64,
    em_aberto: i64,
    negado: i64,
    /// O faturado dividido pelas visitas cobradas.
    ticket_medio: Option<i64>,
    /// Da entrega das guias ao pagamento.
    dias_ate_pagar: Option<i32>,
    /// Do atendimento ao pagamento.
    dias_do_atendimento: Option<i32>,
    /// Pacientes ligados a ele hoje.
    fichas: i64,
}

/// `GET /convenios/{id}/numeros`
pub async fn numeros(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Periodo>,
) -> Resposta<Json<Numeros>> {
    exige(&s, VE)?;
    let mut tx = app.tx(&s).await?;
    existe(&mut tx, id).await?;
    let (de, ate) = q.confere(&mut tx, &s).await?;
    // Quem pagou a visita está na conta dela. Sem conta, vale o do horário, o vínculo da ficha e, por último, o texto.
    let n = sqlx::query_as::<_, Numeros>(concat!(
        "with ",
        linhas!(),
        "), v as (select c.id, c.paciente_id, c.situacao from compromissos c join pacientes p on p.id = c.paciente_id \
             left join lateral (select o.id, o.convenio_id from producao o where o.compromisso_id = c.id and o.situacao <> 'cancelado' \
               order by o.automatica desc, o.id limit 1) o on true \
           where c.situacao in ('finalizado','faltou') and c.inicio >= ($2::timestamp at time zone $4) \
             and c.inicio < (($3::date + 1)::timestamp at time zone $4) \
             and case when o.id is not null then o.convenio_id when c.particular then null when c.convenio_id is not null then c.convenio_id \
               when p.convenio_id is not null then p.convenio_id \
               when p.convenio is not null then convenio_do_texto(c.clinica_id, p.convenio) end = $1) \
         select (select count(*) from v where situacao = 'finalizado') as consultas, \
           (select count(*) from (select paciente_id from v where situacao = 'finalizado' union select paciente_id from l) x) as pacientes, \
           (select count(*) from v where situacao = 'faltou') as faltas, \
           count(l.id) as atendimentos, coalesce(sum(l.valor), 0)::bigint as faturado, coalesce(sum(l.recebido), 0)::bigint as recebido, \
           coalesce(sum(l.em_aberto), 0)::bigint as em_aberto, coalesce(sum(l.negado), 0)::bigint as negado, \
           round(sum(l.valor) / nullif(count(distinct coalesce(l.compromisso_id, l.id)), 0))::bigint as ticket_medio, \
           round(avg(l.recebido_em - e.enviada_em))::int as dias_ate_pagar, round(avg(l.recebido_em - l.dia))::int as dias_do_atendimento, \
           (select count(*) from pacientes where convenio_id = $1 and junto_de is null) as fichas \
         from l left join convenio_entregas e on e.id = l.entrega_id"
    ))
    .bind(id)
    .bind(de)
    .bind(ate)
    .bind(&s.clinica.fuso)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Numeros { de: Some(de), ate: Some(ate), ..n }))
}
