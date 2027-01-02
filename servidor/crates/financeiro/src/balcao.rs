//! Receber de quem está na frente: o que este paciente deve hoje, e o dinheiro que ele entrega. É da recepção, que
//! não vê o caixa da clínica. Tudo sai de um horário da agenda, e nada aqui mexe em conta de convênio.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use uuid::Uuid;

use crate::tipos::{Dia, Hora};

pub fn exige(s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::ReceberNoBalcao).or_else(|_| s.exige(Permissao::EditarFinanceiro))
}

/// `GET /balcao/{compromisso_id}`: o que falta receber, o que já entrou hoje e quanto custa esta visita.
pub async fn ve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(compromisso): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    exige(&s)?;
    let mut tx = app.tx(&s).await?;
    let v = da_visita(&mut tx, &s.clinica.fuso, compromisso).await?;
    tx.commit().await?;
    v.map(Json).ok_or(Erro::NaoEncontrado)
}

/// A conta de um horário. É a mesma no balcão e no celular do paciente, para os dois nunca dizerem valores diferentes.
pub async fn da_visita(tx: &mut Tx, fuso: &str, compromisso: Uuid) -> Resposta<Option<Value>> {
    Ok(das_visitas(tx, fuso, &[compromisso]).await?.pop().map(|(_, v)| v))
}

/// As contas de vários horários numa ida só ao banco. `devolvidos` é o atendimento cujo dinheiro voltou inteiro: não se
/// cobra sozinho, e quem quiser cobrar de novo escolhe ele. `coberta` diz quem já paga a visita: o `plano` da clínica ou o
/// `orcamento` fechado, pela mesma regra de `produz_da_visita`. Coberta, o preço da tabela não se cobra de novo.
async fn das_visitas(tx: &mut Tx, fuso: &str, quais: &[Uuid]) -> Resposta<Vec<(Uuid, Value)>> {
    let v: Vec<(Uuid, J<Value>)> = sqlx::query_as(
        "with c as (select c.id, c.paciente_id, t.nome as tipo, coalesce(pt.preco, t.preco) as preco, \
             case when not c.particular then coalesce(v.nome, nullif(p.convenio, 'Particular')) end as convenio, coalesce(p.nome_social, p.nome) as nome, \
             (now() at time zone $2)::date as hoje, \
             (exists (select 1 from pacote_usos u where u.compromisso_id = c.id and u.vale) or c.convenio_id is null \
                and not paga_sem_pacote(c.clinica_id, c.id, c.paciente_id, (c.inicio at time zone $2)::date) and exists (select 1 from pacotes k \
                where k.paciente_id = c.paciente_id and k.vale and k.parado_em is null and (k.tipo_id is null or k.tipo_id = c.tipo_id) \
                  and (k.validade is null or k.validade >= (c.inicio at time zone $2)::date) \
                  and k.antes + (select count(*) from pacote_usos u where u.pacote_id = k.id and u.vale) < k.total)) as no_pacote, \
             case when exists (select 1 from clube_usos u where u.paciente_id = c.paciente_id and u.desfeito_em is null \
                                 and (u.compromisso_id = c.id or u.dia = (c.inicio at time zone $2)::date)) then 'plano' \
                  when exists (select 1 from orcamentos o where o.paciente_id = c.paciente_id and o.situacao = 'fechado' \
                                 and o.respondido_em > now() - interval '12 months' \
                                 and exists (select 1 from lancamentos l where l.orcamento_id = o.id and l.situacao <> 'cancelado')) then 'orcamento' end as coberta \
           from compromissos c join pacientes p on p.id = c.paciente_id join tipos_atendimento t on t.id = c.tipo_id \
             left join profissional_tipos pt on pt.tipo_id = c.tipo_id and pt.profissional_id = c.profissional_id \
             left join convenios v on v.id = c.convenio_id where c.id = any($1)), \
           l as (select l.*, c.id as visita, l.vence_em < c.hoje as atrasado, l.compromisso_id is not distinct from c.id as daqui \
             from c join lancamentos l on l.paciente_id = c.paciente_id \
             where l.tipo = 'entrada' and l.convenio_id is null and l.estorno_de is null and l.credito_de is null and ( \
               (l.situacao = 'previsto' and l.parte_de is null and (l.compromisso_id = c.id or l.vence_em <= c.hoje)) \
               or (l.situacao = 'confirmado' and (l.compromisso_id = c.id or l.dia = c.hoje)))), \
           f as (select o.id, c.id as visita, r.nome, o.valor - o.abatido as valor from c join producao o on o.compromisso_id = c.id \
             join procedimentos r on r.id = o.procedimento_id \
             where o.situacao = 'aguarda' and o.lancamento_id is null and o.convenio_id is null and o.pacote_uso_id is null and o.devolvida_em is null), \
           v as (select o.id, c.id as visita, r.nome, o.valor - o.abatido as valor, o.devolvida_em as dia from c join producao o on o.compromisso_id = c.id \
             join procedimentos r on r.id = o.procedimento_id where o.situacao = 'aguarda' and o.lancamento_id is null and o.devolvida_em is not null) \
         select c.id, jsonb_build_object('paciente', jsonb_build_object('id', c.paciente_id, 'nome', c.nome), 'tipo', c.tipo, \
           'convenio', c.convenio, 'no_pacote', c.no_pacote, 'coberta', case when not c.no_pacote then c.coberta end, 'tem_pix', exists (select 1 from pix_recebe), \
           'abertas', coalesce((select jsonb_agg(jsonb_build_object('id', l.id, 'descricao', l.descricao, 'valor', l.valor, 'desconto', l.desconto, \
               'vence_em', l.vence_em, 'atrasado', l.atrasado, 'parcela', l.parcela, 'parcelas', l.parcelas, 'resto_de', l.resto_de, \
               'versao', l.versao, 'daqui', l.daqui, 'usa_credito', exists (select 1 from lancamentos x where x.id = l.id and x.parte_de is null) \
                 and not exists (select 1 from clube_mensalidades m where m.lancamento_id = l.id)) order by not l.daqui, l.vence_em, l.id) \
             from l where l.visita = c.id and l.situacao = 'previsto'), '[]'), \
           'recebidas', coalesce((select jsonb_agg(jsonb_build_object('id', l.id, 'descricao', l.descricao, 'valor', l.valor, \
               'devolvido', (select coalesce(sum(d.valor), 0) from lancamentos d where d.estorno_de = l.id and d.situacao = 'confirmado'), \
               'daqui', l.daqui, 'forma', l.forma, 'quando', l.confirmado_em) order by l.confirmado_em) \
             from l where l.visita = c.id and l.situacao = 'confirmado'), '[]'), \
           'credito', credito_da_pessoa(c.paciente_id), \
           'feitos', coalesce((select jsonb_agg(to_jsonb(f) - 'visita' order by f.nome, f.id) from f where f.visita = c.id), '[]'), \
           'devolvidos', coalesce((select jsonb_agg(to_jsonb(v) - 'visita' order by v.nome, v.id) from v where v.visita = c.id), '[]'), \
           'preco', case when not exists (select 1 from l where l.visita = c.id and l.daqui) and not c.no_pacote and c.coberta is null \
             then nullif(c.preco, 0) end) from c",
    )
    .bind(quais)
    .bind(fuso)
    .fetch_all(&mut **tx)
    .await?;
    Ok(v.into_iter().map(|(id, J(v))| (id, v)).collect())
}

/// Se a pessoa ainda tem o que pagar: conta aberta, atendimento feito sem conta, ou o preço da visita que é particular.
fn deve(v: &Value) -> bool {
    let tem = |k: &str| v[k].as_array().is_some_and(|l| !l.is_empty());
    tem("abertas") || tem("feitos") || (v["convenio"].is_null() && v["preco"].as_i64().is_some_and(|p| p > 0))
}

/// Quem passou por dois profissionais no mesmo dia tem as contas dela nas duas visitas. Na lista, cada conta fica numa
/// só: a visita que a fez, ou a mais nova. Senão a soma do que falta receber dobra.
fn uma_vez_so(contas: &mut [(Uuid, Value)]) {
    let abertas = |v: &Value| v["abertas"].as_array().cloned().unwrap_or_default();
    let mut vistas: Vec<Value> = contas
        .iter()
        .flat_map(|(_, v)| abertas(v))
        .filter(|a| a["daqui"] == true)
        .map(|a| a["id"].clone())
        .collect();
    for (_, v) in contas {
        let mut ficam = abertas(v);
        ficam.retain(|a| {
            let nova = !vistas.contains(&a["id"]);
            if nova {
                vistas.push(a["id"].clone());
            }
            nova || a["daqui"] == true
        });
        v["abertas"] = json!(ficam);
    }
}

#[derive(FromRow)]
struct Saiu {
    id: Uuid,
    profissional_id: Uuid,
    terminou_em: Hora,
}

/// `GET /balcao/saida`: quem terminou hoje e ainda tem o que pagar, o mais novo primeiro. Cada um já vem com a conta
/// inteira, a mesma de `GET /balcao/{compromisso_id}`: a tela soma igual e abre o recebimento sem perguntar de novo.
pub async fn saida(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    exige(&s)?;
    let mut tx = app.tx(&s).await?;
    let foram: Vec<Saiu> = sqlx::query_as(
        "select c.id, c.profissional_id, coalesce(c.terminou_em, c.fim) as terminou_em \
         from (select (now() at time zone $1)::date as hoje) h join compromissos c \
           on c.inicio >= h.hoje::timestamp at time zone $1 and c.inicio < (h.hoje + 1)::timestamp at time zone $1 \
         where c.situacao = 'finalizado' order by 3 desc, c.id limit 300",
    )
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    let ids: Vec<Uuid> = foram.iter().map(|x| x.id).collect();
    let mut contas = das_visitas(&mut tx, &s.clinica.fuso, &ids).await?;
    contas.sort_by_key(|(id, _)| ids.iter().position(|x| x == id));
    tx.commit().await?;
    uma_vez_so(&mut contas);
    contas.retain(|(_, v)| deve(v));
    let itens: Vec<Value> = foram
        .into_iter()
        .filter_map(|x| {
            let i = contas.iter().position(|(id, _)| *id == x.id)?;
            let (_, conta) = contas.swap_remove(i);
            Some(json!({ "id": x.id, "profissional_id": x.profissional_id, "terminou_em": x.terminou_em, "conta": conta }))
        })
        .collect();
    Ok(Json(json!({ "itens": itens })))
}

/// `GET /balcao/paciente/{paciente_id}`: o mesmo, sem horário na agenda. Traz também a parcela que ainda vai vencer e o
/// atendimento lançado que ninguém pagou.
pub async fn ve_da_pessoa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    exige(&s)?;
    let mut tx = app.tx(&s).await?;
    let v: Option<J<Value>> = sqlx::query_scalar(
        "with c as (select p.id, coalesce(p.nome_social, p.nome) as nome, (now() at time zone $2)::date as hoje from pacientes p where p.id = $1), \
           l as (select l.*, l.vence_em < c.hoje as atrasado from c join lancamentos l on l.paciente_id = c.id \
             where l.tipo = 'entrada' and l.convenio_id is null and l.estorno_de is null and l.credito_de is null \
               and (l.situacao = 'previsto' and l.parte_de is null or l.situacao = 'confirmado' and l.dia = c.hoje)), \
           a as (select * from l where situacao = 'previsto' order by vence_em, parcela, id limit 60), \
           f as (select o.id, r.nome, o.valor - o.abatido as valor, o.dia from c join producao o on o.paciente_id = c.id \
             join procedimentos r on r.id = o.procedimento_id \
             where o.situacao = 'aguarda' and o.lancamento_id is null and o.convenio_id is null and o.pacote_uso_id is null \
               and o.devolvida_em is null order by o.dia, o.id limit 40), \
           v as (select o.id, r.nome, o.valor - o.abatido as valor, o.devolvida_em as dia from c join producao o on o.paciente_id = c.id \
             join procedimentos r on r.id = o.procedimento_id where o.situacao = 'aguarda' and o.lancamento_id is null and o.devolvida_em is not null \
             order by o.devolvida_em desc, o.id limit 40) \
         select jsonb_build_object('paciente', jsonb_build_object('id', c.id, 'nome', c.nome), 'tipo', '', 'convenio', null, \
           'no_pacote', false, 'tem_pix', exists (select 1 from pix_recebe), \
           'abertas', coalesce((select jsonb_agg(jsonb_build_object('id', a.id, 'descricao', a.descricao, 'valor', a.valor, 'desconto', a.desconto, \
               'vence_em', a.vence_em, 'atrasado', a.atrasado, 'parcela', a.parcela, 'parcelas', a.parcelas, 'resto_de', a.resto_de, 'versao', a.versao, 'daqui', false, \
               'usa_credito', not exists (select 1 from clube_mensalidades m where m.lancamento_id = a.id)) order by a.vence_em, a.parcela, a.id) from a), '[]'), \
           'recebidas', coalesce((select jsonb_agg(jsonb_build_object('id', l.id, 'descricao', l.descricao, 'valor', l.valor, \
               'devolvido', (select coalesce(sum(d.valor), 0) from lancamentos d where d.estorno_de = l.id and d.situacao = 'confirmado'), \
               'daqui', false, 'forma', l.forma, 'quando', l.confirmado_em) order by l.confirmado_em) from l where l.situacao = 'confirmado'), '[]'), \
           'credito', credito_da_pessoa(c.id), \
           'feitos', coalesce((select jsonb_agg(to_jsonb(f) order by f.dia, f.id) from f), '[]'), \
           'devolvidos', coalesce((select jsonb_agg(to_jsonb(v) order by v.dia desc, v.id) from v), '[]'), 'preco', null) from c",
    )
    .bind(paciente)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    v.map(|J(v)| Json(v)).ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Quando {
    de: Option<Dia>,
    ate: Option<Dia>,
}

/// `GET /balcao/sem-conta`: o que foi atendido e ninguém pôs numa conta. Não é dinheiro previsto, e por isso não soma em
/// lugar nenhum: a tela diz quantos são e leva até eles. O que se devolveu por inteiro não volta para cá. Sem dias, vale o último ano. Convênio, pacote, plano da clínica e
/// orçamento fechado têm o caminho deles.
pub async fn sem_conta(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Quando>,
) -> Resposta<Json<Value>> {
    exige(&s)
        .or_else(|_| s.exige(Permissao::VerFinanceiro))
        .or_else(|_| s.exige(Permissao::VerIndicadores))?;
    let mut tx = app.tx(&s).await?;
    let J(v): J<Value> = sqlx::query_scalar(
        "with d as (select greatest(coalesce($2::date, x.hoje - 365), x.hoje - 365) as de, least(coalesce($3::date, x.hoje), x.hoje) as ate \
                    from (select (now() at time zone $1)::date as hoje) x), \
           v as (select o.id, o.compromisso_id, o.paciente_id, r.nome, o.dia, o.valor - o.abatido as valor \
                   from d join producao o on o.dia between d.de and d.ate join procedimentos r on r.id = o.procedimento_id \
                   where o.situacao = 'aguarda' and o.lancamento_id is null and o.convenio_id is null and o.pacote_uso_id is null and o.devolvida_em is null and o.valor > o.abatido \
                 union all \
                 select c.id, c.id, c.paciente_id, t.nome, (c.inicio at time zone $1)::date, coalesce(pt.preco, t.preco) \
                   from d join compromissos c on c.inicio >= d.de::timestamp at time zone $1 and c.inicio < (d.ate + 1)::timestamp at time zone $1 \
                   join pacientes p on p.id = c.paciente_id join tipos_atendimento t on t.id = c.tipo_id \
                   left join profissional_tipos pt on pt.tipo_id = c.tipo_id and pt.profissional_id = c.profissional_id \
                   where c.situacao = 'finalizado' and coalesce(pt.preco, t.preco) > 0 \
                     and (c.particular or c.convenio_id is null and coalesce(p.convenio, 'Particular') = 'Particular') \
                     and not exists (select 1 from producao o where o.compromisso_id = c.id) \
                     and not exists (select 1 from lancamentos l where l.compromisso_id = c.id and l.situacao <> 'cancelado') \
                     and not exists (select 1 from pacote_usos u where u.compromisso_id = c.id and u.vale) \
                     and not exists (select 1 from clube_usos u where u.paciente_id = c.paciente_id and u.desfeito_em is null \
                                       and (u.compromisso_id = c.id or u.dia = (c.inicio at time zone $1)::date)) \
                     and not exists (select 1 from orcamentos o join lancamentos l on l.orcamento_id = o.id and l.situacao <> 'cancelado' \
                                       where o.paciente_id = c.paciente_id and o.situacao = 'fechado')), \
           a as (select v.*, coalesce(p.nome_social, p.nome) as paciente from v join pacientes p on p.id = v.paciente_id \
                 order by v.dia desc, v.id limit 200) \
         select jsonb_build_object('n', (select count(*) from v), 'soma', (select coalesce(sum(valor), 0)::bigint from v), \
           'itens', coalesce((select jsonb_agg(jsonb_build_object('id', a.id, 'compromisso_id', a.compromisso_id, \
             'paciente', jsonb_build_object('id', a.paciente_id, 'nome', a.paciente), 'nome', a.nome, 'dia', a.dia, 'valor', a.valor) \
             order by a.dia desc, a.id) from a), '[]'))",
    )
    .bind(&s.clinica.fuso)
    .bind(q.de)
    .bind(q.ate)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(v))
}
