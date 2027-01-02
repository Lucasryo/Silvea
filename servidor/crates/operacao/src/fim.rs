//! O que ainda falta para o dia estar fechado: horário sem desfecho, consulta aberta, com horário marcado ou sem, e
//! atendimento que ninguém cobrou. Uma conta só: o Hoje e Fechar o dia leem daqui, e nenhum dos dois diz que está tudo
//! certo olhando só a agenda.

use axum::{Json, extract::State};
use nucleo::{App, Cargo, Permissao as P, Resposta, Sessao, banco::Tx, sessao::Quem};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::{
    dia::{self, DoDia},
    tipos::Hora,
};

/// Consulta aberta há tanto tempo não está acontecendo: ficou aberta.
const ESQUECIDA_MIN: i64 = 120;

#[derive(Debug, Serialize)]
pub struct Solto {
    id: Uuid,
    paciente: String,
    profissional: String,
    situacao: String,
    inicio: Hora,
}

/// Aberta é também sem assinar: encerrar é o que assina.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Aberta {
    pub id: Uuid,
    pub compromisso_id: Option<Uuid>,
    pub paciente: String,
    pub profissional: String,
    pub profissional_id: Uuid,
    /// Para pedir a quem abriu que encerre: só ele pode.
    pub usuario_id: Option<Uuid>,
    pub comecou_em: Hora,
    /// Nula é de hoje. De outro dia, o dia por escrito.
    pub dia: Option<String>,
}
impl Aberta {
    pub fn esquecida(&self, agora: Hora) -> bool {
        self.dia.is_some() || (agora.0 - self.comecou_em.0).whole_minutes() >= ESQUECIDA_MIN
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemCobranca {
    /// Nulo é atendimento sem horário na agenda: a conta é a da ficha.
    pub compromisso_id: Option<Uuid>,
    pub paciente_id: Uuid,
    pub paciente: String,
    pub tipo: String,
    pub quando: Hora,
}

/// O que não vem da agenda do dia.
#[derive(Debug, Default)]
pub struct Fim {
    pub abertas: Vec<Aberta>,
    pub sem_cobranca: Vec<SemCobranca>,
}

/// Quem recebe é quem pode ver o que falta cobrar.
pub fn recebe(s: &Sessao) -> bool {
    s.permissoes.tem(P::ReceberNoBalcao) || s.permissoes.tem(P::EditarFinanceiro)
}
/// Quem atende vê o próprio dia. Os outros, a clínica inteira.
pub fn so_de(s: &Sessao) -> Option<Uuid> {
    s.profissional.filter(|_| s.cargo == Cargo::Profissional)
}

/// Consultas abertas de hoje e dos últimos sete dias, e o que foi atendido hoje sem nada no caixa nem na conta.
pub async fn le(tx: &mut Tx, s: &Sessao) -> Resposta<Fim> {
    // O começo do dia vai escrito em cada trecho: vindo de uma tabela de apoio, o banco não sabe que é um dia só e lê o ano.
    let (Jsonb(abertas), Jsonb(sem_cobranca)): (Jsonb<Vec<Aberta>>, Jsonb<Vec<SemCobranca>>) = sqlx::query_as(
        "select (select coalesce(json_agg(x order by x.comecou_em), '[]') from ( \
              select a.id, a.compromisso_id, coalesce(p.nome_social, p.nome) as paciente, f.curto as profissional, \
                     a.profissional_id, f.usuario_id, a.comecou_em, \
                     case when a.comecou_em < date_trunc('day', now() at time zone $1) at time zone $1 then to_char(a.comecou_em at time zone $1, 'DD/MM') end as dia \
              from atendimentos a join pacientes p on p.clinica_id = a.clinica_id and p.id = a.paciente_id \
              join profissionais f on f.clinica_id = a.clinica_id and f.id = a.profissional_id \
              where a.situacao = 'aberto' and a.enganado_em is null and a.comecou_em > now() - interval '7 days' \
                and ($2::uuid is null or a.profissional_id = $2) order by a.comecou_em limit 200) x), \
           (select coalesce(json_agg(x order by x.quando), '[]') from ( \
              select c.id as compromisso_id, c.paciente_id, coalesce(p.nome_social, p.nome) as paciente, t.nome as tipo, c.inicio as quando \
              from (select c.* from compromissos c where $3 and situacao = 'finalizado' and convenio_id is null \
                      and inicio >= date_trunc('day', now() at time zone $1) at time zone $1 and inicio < (date_trunc('day', now() at time zone $1) + interval '1 day') at time zone $1) c \
              join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
              join tipos_atendimento t on t.clinica_id = c.clinica_id and t.id = c.tipo_id \
              left join profissional_tipos pt on pt.clinica_id = c.clinica_id and pt.tipo_id = c.tipo_id \
                and pt.profissional_id = c.profissional_id \
              where (c.particular or coalesce(p.convenio, 'Particular') = 'Particular') and coalesce(pt.preco, t.preco) > 0 \
                and not exists (select 1 from lancamentos l where l.clinica_id = c.clinica_id \
                  and l.paciente_id = c.paciente_id and l.tipo = 'entrada' and l.situacao <> 'cancelado' \
                  and (l.compromisso_id = c.id or l.dia = (now() at time zone $1)::date)) \
                and not exists (select 1 from clube_usos u where u.clinica_id = c.clinica_id and u.paciente_id = c.paciente_id \
                  and u.desfeito_em is null and (u.compromisso_id = c.id or u.dia = (now() at time zone $1)::date)) \
                and not exists (select 1 from orcamentos o where o.clinica_id = c.clinica_id and o.paciente_id = c.paciente_id \
                  and o.situacao = 'fechado' and o.respondido_em > now() - interval '12 months' \
                  and exists (select 1 from lancamentos l where l.clinica_id = o.clinica_id and l.orcamento_id = o.id \
                    and l.situacao <> 'cancelado')) \
              union all \
              select * from (select distinct on (a.paciente_id) null::uuid, a.paciente_id, coalesce(p.nome_social, p.nome), \
                     'Atendimento sem horário', a.comecou_em \
              from atendimentos a join pacientes p on p.clinica_id = a.clinica_id and p.id = a.paciente_id \
              where $3 and a.compromisso_id is null and a.situacao = 'encerrado' and a.enganado_em is null \
                and a.comecou_em >= date_trunc('day', now() at time zone $1) at time zone $1 and coalesce(p.convenio, 'Particular') = 'Particular' \
                and exists (select 1 from tipos_atendimento t where t.clinica_id = a.clinica_id and t.preco > 0) \
                and not exists (select 1 from compromissos c where c.clinica_id = a.clinica_id and c.paciente_id = a.paciente_id \
                  and c.situacao = 'finalizado' and c.inicio >= date_trunc('day', now() at time zone $1) at time zone $1 \
                  and c.inicio < (date_trunc('day', now() at time zone $1) + interval '1 day') at time zone $1) \
                and not exists (select 1 from lancamentos l where l.clinica_id = a.clinica_id and l.paciente_id = a.paciente_id \
                  and l.tipo = 'entrada' and l.situacao <> 'cancelado' and l.dia = (now() at time zone $1)::date) \
                and not exists (select 1 from clube_usos u where u.clinica_id = a.clinica_id and u.paciente_id = a.paciente_id \
                  and u.desfeito_em is null and u.dia = (now() at time zone $1)::date) \
                and not exists (select 1 from orcamentos o where o.clinica_id = a.clinica_id and o.paciente_id = a.paciente_id \
                  and o.situacao = 'fechado' and o.respondido_em > now() - interval '12 months' \
                  and exists (select 1 from lancamentos l where l.clinica_id = o.clinica_id and l.orcamento_id = o.id \
                    and l.situacao <> 'cancelado')) \
              order by a.paciente_id, a.comecou_em) avulso \
              limit 200) x)",
    )
    .bind(&s.clinica.fuso)
    .bind(so_de(s))
    .bind(recebe(s))
    .fetch_one(&mut **tx)
    .await?;
    Ok(Fim { abertas, sem_cobranca })
}

/// Passou da hora e ninguém disse se veio, faltou ou terminou.
fn soltos(dia: &[DoDia], agora: Hora) -> Vec<Solto> {
    dia.iter()
        .filter(|c| !matches!(c.situacao.as_str(), "finalizado" | "faltou") && c.fim.0 <= agora.0)
        .map(|c| Solto {
            id: c.id,
            paciente: c.paciente.clone(),
            profissional: c.profissional.clone(),
            situacao: c.situacao.clone(),
            inicio: c.inicio,
        })
        .collect()
}

#[derive(Serialize)]
pub struct Falta {
    soltos: Vec<Solto>,
    abertas: Vec<Aberta>,
    /// Nulo é para quem não recebe: a tela não diz nada de dinheiro, nem que está certo.
    sem_cobranca: Option<Vec<SemCobranca>>,
}

/// `GET /painel/fim`: o que falta para fechar o dia.
pub async fn falta(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Falta>> {
    s.exige(P::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let dia = dia::le(&mut tx, &s.clinica.fuso, so_de(&s)).await?;
    let f = le(&mut tx, &s).await?;
    let agora: Hora = sqlx::query_scalar("select now()").fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(Falta {
        soltos: soltos(&dia, agora),
        abertas: f.abertas,
        sem_cobranca: recebe(&s).then_some(f.sem_cobranca),
    }))
}
