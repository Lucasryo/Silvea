//! A clínica num olhar: dinheiro, agenda, o que está parado e a meta, sempre contra o mês anterior até o mesmo
//! dia. No mês que ainda corre, a conta vai até ontem: hoje não acabou e entraria pela metade.

use std::collections::{BTreeMap, HashSet};

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Busca, Caminho, Corpo},
    ocupacao::porcento,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::{
    dinheiro::TETO,
    ocupacao::{Bloqueio, Expediente, Grade, Trecho, variacao},
    tipos::{Dia, Mes, com_historico, escrita},
};

/// Os dois períodos, na hora da clínica. `$1` é o fuso e `$2` o mês. O de agora vai de `m1` até antes de `a2`,
/// e o anterior de `p1` até antes de `p2`: mesmo número de dias, sem passar do fim do mês.
macro_rules! periodos {
    () => {
        "with dias as (select h.hoje, x.m1, x.m2, x.p1, least(h.hoje, x.m2) as a2, \
             case when h.hoje < x.m2 then least(x.m1, x.p1 + (h.hoje - x.m1)) else x.m1 end as p2 \
           from (select (now() at time zone $1)::date as hoje) h, \
                (select $2::date as m1, ($2::date + interval '1 month')::date as m2, \
                        ($2::date - interval '1 month')::date as p1) x)"
    };
}

#[derive(Deserialize)]
struct Agenda {
    atual: bool,
    profissional_id: Uuid,
    faltou: bool,
    n: i64,
}

/// As horas de cada pessoa, pela mesma conta dos Relatórios.
#[derive(Deserialize)]
struct Hora {
    atual: bool,
    profissional_id: Uuid,
    abertos: i64,
    marcados: i64,
}

#[derive(Deserialize)]
struct Pessoa {
    id: Uuid,
    nome: String,
    curto: String,
}

#[derive(FromRow)]
struct Mesa {
    hoje: Dia,
    m1: Dia,
    a2: Dia,
    p1: Dia,
    p2: Dia,
    agenda: Jsonb<Vec<Agenda>>,
    horas: Jsonb<Vec<Hora>>,
    profissionais: Jsonb<Vec<Pessoa>>,
    expedientes: Jsonb<Vec<Expediente>>,
    bloqueios: Jsonb<Vec<Bloqueio>>,
    feriados: Jsonb<Vec<Dia>>,
    orcamentos: Value,
    autorizacoes: Value,
    meta: Option<Jsonb<Meta>>,
}

/// Os instantes saem prontos de `d`: conta com fuso dentro da comparação não entra no índice, por causa da
/// segurança por linha, e o banco leria o ano inteiro da agenda.
const MESA: &str = concat!(
    periodos!(),
    ", d as materialized (select dias.*, m1::timestamp at time zone $1 as i_m1, a2::timestamp at time zone $1 as i_a2, \
          p1::timestamp at time zone $1 as i_p1, p2::timestamp at time zone $1 as i_p2 from dias) \
     select d.hoje, d.m1, d.a2, d.p1, d.p2, \
       (select coalesce(jsonb_agg(to_jsonb(x)), '[]') from ( \
          select p.atual, c.profissional_id, c.situacao = 'faltou' as faltou, count(*) as n \
          from (values (true, d.i_m1, d.i_a2), (false, d.i_p1, d.i_p2)) p(atual, de, ate) \
          join compromissos c on c.inicio >= p.de and c.inicio < p.ate \
          where c.situacao <> 'cancelado' group by 1, 2, 3) x) as agenda, \
       (select coalesce(jsonb_agg(to_jsonb(x)), '[]') from ( \
          select q.atual, h.profissional_id, sum(h.abertos)::bigint as abertos, sum(h.marcados)::bigint as marcados \
          from (values (true, d.m1, d.a2, d.i_m1, d.i_a2), (false, d.p1, d.p2, d.i_p1, d.i_p2)) q(atual, de, ate, i_de, i_ate) \
          cross join lateral (with p as (select $1::text as fuso, q.de, q.ate - 1 as ate, q.i_de, q.i_ate) select * from ",
    nucleo::horas_da_agenda!(),
    " y) h group by 1, 2) x) as horas, \
       (select coalesce(jsonb_agg(jsonb_build_object('id', f.id, 'nome', f.nome, 'curto', f.curto) \
          order by f.ordem, f.nome, f.id), '[]') from profissionais f where f.ativo) as profissionais, \
       (select coalesce(jsonb_agg(jsonb_build_object('profissional_id', e.profissional_id, 'dia', e.dia, \
          'de', e.de_min, 'ate', e.ate_min)), '[]') from expedientes e) as expedientes, \
       (select coalesce(jsonb_agg(jsonb_build_object('profissional_id', b.profissional_id, \
          'de', (extract(epoch from (b.inicio at time zone $1) - d.p1::timestamp) / 60)::int, \
          'ate', (extract(epoch from least(b.fim at time zone $1, d.a2::timestamp) - d.p1::timestamp) / 60)::int)), '[]') \
          from bloqueios b where b.sala_id is null and b.fim > d.i_p1 and b.inicio < d.i_a2) as bloqueios, \
       (select coalesce(jsonb_agg(f.dia), '[]') from feriados f where f.dia >= d.p1 and f.dia < d.a2) as feriados, \
       (select jsonb_build_object('n', count(*), 'valor', coalesce(sum(o.total - o.desconto), 0), 'maiores', \
          (select coalesce(jsonb_agg(to_jsonb(m)), '[]') from ( \
             select y.id, coalesce(p.nome_social, p.nome) as paciente, y.titulo, y.valor, \
                    d.hoje - (y.enviado_em at time zone $1)::date as dias \
             from (select z.id, z.paciente_id, z.titulo, z.enviado_em, z.total - z.desconto as valor from orcamentos z \
                   where z.situacao = 'enviado' and z.enviado_em < now() - interval '15 days' \
                   order by 5 desc, z.id limit 5) y join pacientes p on p.id = y.paciente_id \
             order by y.valor desc, y.id) m)) \
        from orcamentos o where o.situacao = 'enviado' and o.enviado_em < now() - interval '15 days') as orcamentos, \
       (select jsonb_build_object( \
          'esperando', count(*) filter (where a.situacao = 'pedida'), \
          'vencendo', count(*) filter (where a.situacao = 'autorizada' and a.vence_em between d.hoje and d.hoje + 7), \
          'negadas', count(*) filter (where a.situacao = 'negada' and coalesce(a.recurso_ate >= d.hoje, true)), \
          'mais_antigas', (select coalesce(jsonb_agg(to_jsonb(m)), '[]') from ( \
             select y.id, coalesce(p.nome_social, p.nome) as paciente, c.nome as convenio, y.descricao, \
                    d.hoje - y.pedida_em as dias \
             from (select * from autorizacoes z where z.situacao = 'pedida' order by z.pedida_em, z.id limit 5) y \
             join pacientes p on p.id = y.paciente_id join convenios c on c.id = y.convenio_id \
             order by y.pedida_em, y.id) m)) \
        from autorizacoes a where a.situacao in ('pedida','autorizada','negada')) as autorizacoes, \
       (select jsonb_build_object('mes', to_char(t.mes, 'YYYY-MM'), 'valor', t.valor, 'versao', t.versao) \
        from metas t where t.mes = d.m1) as meta \
     from d"
);

#[derive(FromRow)]
struct Dinheiro {
    atual: bool,
    dia: Dia,
    entrada: bool,
    confirmado: bool,
    forma: Option<String>,
    categoria: String,
    valor: i64,
    taxa: i64,
}

const DINHEIRO: &str = concat!(
    periodos!(),
    " select p.atual, l.dia, l.tipo = 'entrada' as entrada, l.situacao = 'confirmado' as confirmado, \
        case when l.tipo = 'entrada' then l.forma end as forma, l.categoria, \
        sum(l.valor)::bigint as valor, sum(l.taxa)::bigint as taxa \
     from dias d, lateral (values (true, d.m1, d.m2), (false, d.p1, d.p2)) p(atual, de, ate) \
     join lancamentos l on l.dia >= p.de and l.dia < p.ate and l.situacao <> 'cancelado' \
     group by 1, 2, 3, 4, 5, 6"
);

/// Um número, o mesmo número antes e do que ele é feito.
#[derive(Serialize, Default)]
struct Numero {
    valor: i64,
    antes: i64,
    /// Por dia aberto, em centésimos de porcento.
    variacao: Option<i64>,
    partes: Vec<Parte>,
}

#[derive(Serialize)]
struct Parte {
    nome: String,
    valor: i64,
    antes: i64,
}

#[derive(Serialize)]
struct Par {
    valor: i64,
    antes: i64,
}

#[derive(Default)]
struct Junta(BTreeMap<String, [i64; 2]>);

impl Junta {
    fn soma(&mut self, nome: &str, atual: bool, valor: i64) {
        if let Some(p) = self.0.get_mut(nome) {
            p[usize::from(!atual)] += valor;
        } else {
            self.0.insert(nome.into(), if atual { [valor, 0] } else { [0, valor] });
        }
    }
    fn numero(self, dias: [i64; 2]) -> Numero {
        let mut partes: Vec<Parte> =
            self.0.into_iter().map(|(nome, [valor, antes])| Parte { nome, valor, antes }).collect();
        partes.sort_by_key(|p| std::cmp::Reverse((p.valor, p.antes)));
        let (valor, antes) = (partes.iter().map(|p| p.valor).sum(), partes.iter().map(|p| p.antes).sum());
        Numero { valor, antes, variacao: variacao(valor, dias[0], antes, dias[1]), partes }
    }
}

#[derive(Serialize)]
struct DoDia {
    dia: Dia,
    entrou: i64,
}

#[derive(Serialize, Default, Clone, Copy)]
struct Horas {
    abertas_min: i64,
    ocupadas_min: i64,
    ocupacao: i64,
    horarios: i64,
    faltas: i64,
}

#[derive(Serialize)]
struct Atende {
    id: Uuid,
    nome: String,
    curto: String,
    #[serde(flatten)]
    agora: Horas,
    antes: Horas,
}

#[derive(Serialize)]
struct Agendas {
    #[serde(flatten)]
    agora: Horas,
    antes: Horas,
    profissionais: Vec<Atende>,
}

#[derive(Serialize)]
struct Previsto {
    valor: i64,
    /// Parte que já venceu e ninguém confirmou.
    atrasado: i64,
}

#[derive(Serialize)]
struct Hoje {
    entrou: i64,
    saiu: i64,
}

#[derive(Serialize, Deserialize, FromRow)]
pub struct Meta {
    mes: Mes,
    valor: i64,
    versao: i32,
}

#[derive(Serialize)]
struct MetaDoMes {
    #[serde(flatten)]
    meta: Meta,
    /// Quanto falta para a previsão chegar nela. Em mês fechado, vale o que sobrou de fato. Zero quando já chega.
    falta: i64,
}

#[derive(Serialize)]
pub struct Direcao {
    mes: Mes,
    /// O último dia que entrou na conta, e o do mês anterior. Vazio no primeiro dia do mês.
    ate: Option<Dia>,
    antes_ate: Option<Dia>,
    acabou: bool,
    dias_abertos: Par,
    /// Quanto entrou por dia aberto: a mesma divisão que faz a comparação do alto.
    por_dia: Par,
    entrou: Numero,
    saiu: Numero,
    taxas: Par,
    sobra: Par,
    hoje: Option<Hoje>,
    vai_entrar: Previsto,
    vai_sair: Previsto,
    /// O que sobra no fim do mês se tudo que está previsto acontecer.
    previsao: i64,
    meta: Option<MetaDoMes>,
    dias: Vec<DoDia>,
    agenda: Agendas,
    orcamentos_parados: Value,
    autorizacoes: Value,
}

#[derive(Deserialize)]
pub struct DoMes {
    mes: Mes,
}

pub async fn direcao(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<DoMes>,
) -> Resposta<Json<Direcao>> {
    s.exige(Permissao::VerIndicadores)?;
    let mut tx = app.tx(&s).await?;
    let mesa: Mesa = sqlx::query_as(MESA).bind(&s.clinica.fuso).bind(q.mes).fetch_one(&mut *tx).await?;
    if mesa.hoje < mesa.m1 {
        return Err(Erro::invalido("mes_invalido", "Este mês ainda não começou."));
    }
    let dinheiro: Vec<Dinheiro> =
        sqlx::query_as(DINHEIRO).bind(&s.clinica.fuso).bind(q.mes).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(monta(q.mes, mesa, dinheiro)))
}

fn monta(mes: Mes, m: Mesa, dinheiro: Vec<Dinheiro>) -> Direcao {
    let dia = |d: Dia| i32::try_from((d.0 - m.p1.0).whole_days()).unwrap_or(0);
    let agora = Trecho { de: dia(m.m1), ate: dia(m.a2) };
    let antes = Trecho { de: 0, ate: dia(m.p2) };
    let acabou = m.hoje > mes.ultimo();
    let feriados: HashSet<_> = m.feriados.0.into_iter().map(|d| d.0).collect();
    let grade = Grade::nova(m.p1.0, m.expedientes.0, m.bloqueios.0, feriados);
    let abertos = [grade.dias_abertos(agora), grade.dias_abertos(antes)];

    let (mut entrou, mut saiu) = (Junta::default(), Junta::default());
    let mut taxas = [0, 0];
    let mut hoje = Hoje { entrou: 0, saiu: 0 };
    let mut taxa_de_hoje = 0;
    let (mut vai_entrar, mut vai_sair) =
        (Previsto { valor: 0, atrasado: 0 }, Previsto { valor: 0, atrasado: 0 });
    let mut dias: BTreeMap<Dia, i64> = BTreeMap::new();
    for l in dinheiro {
        if !l.confirmado {
            // O que ficou previsto no mês anterior já é outra conversa: aqui só o deste mês.
            if l.atual {
                let onde = if l.entrada { &mut vai_entrar } else { &mut vai_sair };
                onde.valor += l.valor;
                onde.atrasado += if l.dia < m.hoje { l.valor } else { 0 };
            }
        } else if l.atual && l.dia >= m.a2 {
            taxa_de_hoje += l.taxa;
            *(if l.entrada { &mut hoje.entrou } else { &mut hoje.saiu }) += l.valor;
        } else {
            taxas[usize::from(!l.atual)] += l.taxa;
            if l.entrada {
                entrou.soma(l.forma.as_deref().unwrap_or("outros"), l.atual, l.valor);
                if l.atual {
                    *dias.entry(l.dia).or_default() += l.valor;
                }
            } else {
                saiu.soma(&l.categoria, l.atual, l.valor);
            }
        }
    }
    let (entrou, saiu) = (entrou.numero(abertos), saiu.numero(abertos));
    let sobra =
        Par { valor: entrou.valor - taxas[0] - saiu.valor, antes: entrou.antes - taxas[1] - saiu.antes };
    let previsao = sobra.valor + hoje.entrou - hoje.saiu - taxa_de_hoje + vai_entrar.valor - vai_sair.valor;

    let sobra_do_mes = sobra.valor;

    let horas = |id: Uuid, atual: bool| {
        let mut h = Horas::default();
        for x in m.horas.0.iter().filter(|x| x.profissional_id == id && x.atual == atual) {
            h.abertas_min += x.abertos;
            h.ocupadas_min += x.marcados;
        }
        for a in m.agenda.0.iter().filter(|a| a.profissional_id == id && a.atual == atual) {
            h.horarios += a.n;
            if a.faltou {
                h.faltas += a.n;
            }
        }
        h.ocupacao = porcento(h.ocupadas_min, h.abertas_min).unwrap_or(0);
        h
    };
    let profissionais: Vec<Atende> = m
        .profissionais
        .0
        .into_iter()
        .map(|p| Atende {
            agora: horas(p.id, true),
            antes: horas(p.id, false),
            id: p.id,
            nome: p.nome,
            curto: p.curto,
        })
        .collect();
    let junta = |de: fn(&Atende) -> Horas| {
        let mut t = profissionais.iter().map(de).fold(Horas::default(), |t, h| Horas {
            abertas_min: t.abertas_min + h.abertas_min,
            ocupadas_min: t.ocupadas_min + h.ocupadas_min,
            ocupacao: 0,
            horarios: t.horarios + h.horarios,
            faltas: t.faltas + h.faltas,
        });
        t.ocupacao = porcento(t.ocupadas_min, t.abertas_min).unwrap_or(0);
        t
    };
    let vespera = |de: Dia, ate: Dia| (ate > de).then(|| ate.0.previous_day().map(Dia)).flatten();
    Direcao {
        mes,
        ate: vespera(m.m1, m.a2),
        antes_ate: vespera(m.p1, m.p2),
        acabou,
        dias_abertos: Par { valor: abertos[0], antes: abertos[1] },
        por_dia: Par { valor: entrou.valor / abertos[0].max(1), antes: entrou.antes / abertos[1].max(1) },
        entrou,
        saiu,
        taxas: Par { valor: taxas[0], antes: taxas[1] },
        sobra,
        hoje: (!acabou).then_some(hoje),
        vai_entrar,
        vai_sair,
        previsao,
        meta: m.meta.map(|t| MetaDoMes {
            falta: (t.0.valor - if acabou { sobra_do_mes } else { previsao }).max(0),
            meta: t.0,
        }),
        dias: dias.into_iter().map(|(dia, entrou)| DoDia { dia, entrou }).collect(),
        agenda: Agendas { agora: junta(|a| a.agora), antes: junta(|a| a.antes), profissionais },
        orcamentos_parados: m.orcamentos,
        autorizacoes: m.autorizacoes,
    }
}

#[derive(Deserialize)]
pub struct Definir {
    versao: i32,
    valor: i64,
}

/// Quanto a clínica quer que sobre no mês. `versao` 0 cria.
pub async fn define_meta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(mes): Caminho<Mes>,
    Corpo(m): Corpo<Definir>,
) -> Resposta<Json<Meta>> {
    s.exige(Permissao::DefinirMetas)?;
    if !(1..=TETO).contains(&m.valor) {
        return Err(Erro::invalido("valor_invalido", "Confira o valor da meta."));
    }
    let sql = if m.versao == 0 {
        concat!(
            "with n as (insert into metas (clinica_id, mes, valor) values ($1, $3, $5) \
                        on conflict (clinica_id, mes) do nothing returning mes, valor, versao), v as (select $4::int), \
                  m as (select $1::uuid as id, versao, jsonb_build_object('mes', mes, 'valor', valor) as detalhe from n)",
            com_historico!("definiu", "meta")
        )
    } else {
        concat!(
            "with n as (update metas set valor = $5, versao = versao + 1 where mes = $3 and versao = $4 \
                        returning mes, valor, versao), \
                  m as (select $1::uuid as id, versao, jsonb_build_object('mes', mes, 'valor', valor) as detalhe from n)",
            com_historico!("definiu", "meta")
        )
    };
    let mut tx = app.tx(&s).await?;
    let nova = escrita(sql, &s).bind(mes).bind(m.versao).bind(m.valor).fetch_optional(&mut *tx).await?;
    let feita: Meta = sqlx::query_as("select mes, valor, versao from metas where mes = $1")
        .bind(mes)
        .fetch_one(&mut *tx)
        .await?;
    if nova.is_none() && (feita.versao, feita.valor) != (m.versao + 1, m.valor) {
        return Err(Erro::VersaoAntiga);
    }
    tx.commit().await?;
    Ok(Json(feita))
}
