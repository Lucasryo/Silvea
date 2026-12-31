//! Os números por período: movimento, caminhos, versões, disponibilidade, banco e o que roda sozinho.

use axum::{Json, extract::State};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::Busca,
    medidas::{FAIXAS, percentil},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use time::Date;

use crate::{Casa, quem::Quem, recursos::hoje};

/// O que se promete de tempo no ar, em por mil: 99,9%.
const META: f64 = 0.999;
const DIAS_DA_META: usize = 30;
const TRINTA_DIAS_MIN: f64 = 30.0 * 1440.0;

#[derive(Debug, Clone, Copy)]
pub struct Periodo {
    pub segundos: i32,
    pub passo: i32,
}
impl Periodo {
    pub fn le(t: Option<&str>) -> Resposta<Self> {
        let (segundos, passo) = match t.unwrap_or("24h") {
            "1h" => (3600, 60),
            "24h" => (86_400, 300),
            "7d" => (7 * 86_400, 3600),
            "30d" => (30 * 86_400, 14_400),
            _ => return Err(Erro::invalido("periodo_desconhecido", "Escolha um período da lista.")),
        };
        Ok(Self { segundos, passo })
    }
    fn pedacos(self) -> i32 {
        self.segundos / self.passo
    }
}
#[derive(Deserialize)]
pub struct NoPeriodo {
    periodo: Option<String>,
}

#[derive(FromRow, Serialize, Clone)]
pub struct Dia {
    pub dia: Date,
    pub pedidos: i64,
    pub falhas: i64,
    pub recusas: i64,
    pub p95_ms: i32,
    pub no_ar: i32,
    pub esperados: i32,
    pub banco_mb: i32,
}
impl Dia {
    /// Quanto do dia o sistema atendeu bem: tempo no ar vezes pedidos que deram certo. De 0 a 1.
    pub fn bom(&self) -> f64 {
        let no_ar = if self.esperados > 0 { f64::from(self.no_ar) / f64::from(self.esperados) } else { 1.0 };
        let ruins = (self.falhas + self.recusas) as f64;
        let certo = if self.pedidos > 0 {
            1.0 - ruins / (self.pedidos.max(self.falhas + self.recusas)) as f64
        } else {
            1.0
        };
        (no_ar * certo).clamp(0.0, 1.0)
    }
    /// O mesmo, em minutos perdidos do dia.
    pub fn perdidos(&self) -> f64 {
        (1.0 - self.bom()) * f64::from(self.esperados)
    }
    pub fn json(&self) -> Value {
        json!({ "dia": self.dia.to_string(), "bom": self.bom(), "perdidos": self.perdidos(), "pedidos": self.pedidos,
            "falhas": self.falhas, "recusas": self.recusas, "p95_ms": self.p95_ms, "banco_mb": self.banco_mb,
            "fora": (self.esperados - self.no_ar).max(0) })
    }
}

pub struct Meta {
    pub dias: Vec<Dia>,
}
impl Meta {
    fn ultimos(&self) -> &[Dia] {
        &self.dias[self.dias.len().saturating_sub(DIAS_DA_META)..]
    }
    /// Minutos perdidos nos últimos 30 dias, e quantos cabem na meta.
    pub fn folga(&self) -> (f64, f64) {
        (self.ultimos().iter().map(Dia::perdidos).sum(), TRINTA_DIAS_MIN * (1.0 - META))
    }
    pub fn gasto_por_cento(&self) -> i64 {
        let (gasto, cabe) = self.folga();
        // De 0 a poucas centenas: cabe de sobra.
        #[allow(clippy::cast_possible_truncation)]
        let p = (gasto * 100.0 / cabe).min(9999.0) as i64;
        p
    }
    pub fn bom(&self) -> f64 {
        let l = self.ultimos();
        let t: f64 = l.iter().map(|d| f64::from(d.esperados)).sum();
        if t > 0.0 { 1.0 - l.iter().map(Dia::perdidos).sum::<f64>() / t } else { 1.0 }
    }
    pub fn json(&self) -> Value {
        let (gasto, cabe) = self.folga();
        json!({ "alvo": META, "bom": self.bom(), "gasto_min": gasto, "cabe_min": cabe })
    }
}

/// Noventa dias, do mais antigo para hoje. Dia sem linha no meio é dia inteiro fora do ar.
pub async fn meta(tx: &mut Tx) -> Resposta<Meta> {
    let l: Vec<Dia> = sqlx::query_as(
        "select dia, pedidos, falhas, recusas, p95_ms, no_ar, esperados, banco_mb from plataforma_dias where dia > $1 - 90 order by dia",
    )
    .bind(hoje())
    .fetch_all(&mut **tx)
    .await?;
    Ok(Meta { dias: enche(l) })
}
fn enche(l: Vec<Dia>) -> Vec<Dia> {
    let mut dias: Vec<Dia> = Vec::with_capacity(90);
    for d in l {
        while let Some(u) = dias.last()
            && let Some(prox) = u.dia.next_day()
            && prox < d.dia
        {
            let banco_mb = u.banco_mb;
            dias.push(Dia {
                dia: prox,
                pedidos: 0,
                falhas: 0,
                recusas: 0,
                p95_ms: 0,
                no_ar: 0,
                esperados: 1440,
                banco_mb,
            });
        }
        dias.push(d);
    }
    dias
}

/// O que a equipe mudou no período, para cair em cima da linha: a causa costuma estar logo antes da piora.
const FATOS: &str = "select coalesce(jsonb_agg(x order by x.quando), '[]') from ( \
       (select h.quando, h.acao, u.nome as quem, c.nome as clinica, h.detalhe from plataforma_historico h \
          left join plataforma_usuarios u on u.id = h.usuario_id left join clinicas c on c.id = h.clinica_id \
          where h.quando > now() - make_interval(secs => $1) and h.acao in ('mudou_recurso', 'mudou_recurso_da_clinica', \
            'mudou_contrato', 'criou_clinica', 'mudou_plano', 'avisou') order by h.n desc limit 60) \
       union all \
       (select min(minuto), 'subiu_versao', null, null, jsonb_build_object('versao', versao) \
          from plataforma_pulsos where minuto > now() - make_interval(secs => $1) group by versao \
          having min(minuto) > (select min(minuto) from plataforma_pulsos where minuto > now() - make_interval(secs => $1)))) x";

/// `GET /plataforma/medidas?periodo=24h`: a linha do período, os totais e os do período anterior.
pub async fn linha(State(casa): State<Casa>, _q: Quem, Busca(f): Busca<NoPeriodo>) -> Resposta<Json<Value>> {
    let p = Periodo::le(f.periodo.as_deref())?;
    let mut tx = casa.tx().await?;
    // As telas são por servidor: soma a média de cada um. Pedaço grande não pode ser julgado pelo pior minuto.
    let linha: J<Value> = sqlx::query_scalar(
        "with s as (select floor(extract(epoch from now() - minuto) / $2)::int as i, servidor, sum(pedidos) as pedidos, \
              sum(falhas) as falhas, sum(recusas) as recusas, round(avg(telas)) as telas, \
              case when $2 <= 300 then max(p95_ms) else percentile_disc(0.95) within group (order by p95_ms) end as p95_ms \
            from plataforma_pulsos where minuto > now() - make_interval(secs => $1) group by 1, 2) \
         select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select $3 - i as i, sum(pedidos) as pedidos, sum(falhas) as falhas, \
           sum(recusas) as recusas, max(p95_ms) as p95_ms, sum(telas) as telas from s where i < $3 group by i order by 1) x",
    )
    .bind(p.segundos)
    .bind(p.passo)
    .bind(p.pedacos())
    .fetch_one(&mut *tx)
    .await?;
    let antes: J<Value> = sqlx::query_scalar(
        "select jsonb_build_object('pedidos', coalesce(sum(pedidos), 0), 'falhas', coalesce(sum(falhas), 0), 'recusas', coalesce(sum(recusas), 0)) \
         from plataforma_pulsos where minuto > now() - make_interval(secs => $1 * 2) and minuto <= now() - make_interval(secs => $1)",
    )
    .bind(p.segundos)
    .fetch_one(&mut *tx)
    .await?;
    let fatos: J<Value> = sqlx::query_scalar(FATOS).bind(f64::from(p.segundos)).fetch_one(&mut *tx).await?;
    let agora: J<Value> = sqlx::query_scalar("select to_jsonb(now())").fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(
        json!({ "agora": agora, "passo_s": p.passo, "pedacos": p.pedacos(), "linha": linha, "antes": antes, "fatos": fatos }),
    ))
}

macro_rules! somas {
    () => {
        "sum(pedidos)::bigint as pedidos, sum(falhas)::bigint as falhas, sum(recusados)::bigint as recusados, \
         sum(soma_ms)::bigint as soma_ms, array[sum(faixas[1]), sum(faixas[2]), sum(faixas[3]), sum(faixas[4]), \
           sum(faixas[5]), sum(faixas[6]), sum(faixas[7]), sum(faixas[8]), sum(faixas[9]), sum(faixas[10]), sum(faixas[11])]::bigint[] as faixas"
    };
}
#[derive(FromRow)]
struct Rota {
    rota: String,
    pedidos: i64,
    falhas: i64,
    recusados: i64,
    soma_ms: i64,
    faixas: Vec<i64>,
}
impl Rota {
    fn json(&self) -> Value {
        json!({ "rota": self.rota, "pedidos": self.pedidos, "falhas": self.falhas, "recusados": self.recusados,
            "media_ms": self.soma_ms / self.pedidos.max(1), "p50_ms": percentil(&self.faixas, 50),
            "p95_ms": percentil(&self.faixas, 95), "p99_ms": percentil(&self.faixas, 99) })
    }
}

async fn das_rotas(tx: &mut Tx, de_s: i32, ate_s: i32) -> Resposta<Vec<Rota>> {
    Ok(sqlx::query_as(concat!(
        "select rota, ", somas!(), " from plataforma_rotas_horas \
         where hora > date_trunc('hour', now() - make_interval(secs => $1)) and hora <= now() - make_interval(secs => $2) group by rota order by 2 desc"
    ))
    .bind(de_s)
    .bind(ate_s)
    .fetch_all(&mut **tx)
    .await?)
}

/// `GET /plataforma/rotas?periodo=24h`: cada caminho, com o mesmo período de antes ao lado.
pub async fn rotas(State(casa): State<Casa>, _q: Quem, Busca(f): Busca<NoPeriodo>) -> Resposta<Json<Value>> {
    let p = Periodo::le(f.periodo.as_deref())?;
    let mut tx = casa.tx().await?;
    let l = das_rotas(&mut tx, p.segundos, 0).await?;
    let antes = das_rotas(&mut tx, p.segundos * 2, p.segundos).await?;
    tx.commit().await?;
    let itens: Vec<Value> = l
        .iter()
        .map(|r| {
            let mut v = r.json();
            v["antes"] = json!(antes.iter().find(|a| a.rota == r.rota).map(Rota::json));
            v
        })
        .collect();
    Ok(Json(json!({ "itens": itens, "faixas": FAIXAS })))
}

#[derive(Deserialize)]
pub struct UmaRota {
    rota: String,
    periodo: Option<String>,
}
/// `GET /plataforma/rotas/uma?rota=GET /agenda`: hora a hora, e como o tempo se espalha.
pub async fn rota(State(casa): State<Casa>, _q: Quem, Busca(f): Busca<UmaRota>) -> Resposta<Json<Value>> {
    let p = Periodo::le(f.periodo.as_deref())?;
    let passo = if p.segundos > 7 * 86_400 { 86_400 } else { 3600 };
    let l: Vec<(i32, i64, i64, Vec<i64>)> = sqlx::query_as(concat!(
        "select i, pedidos, falhas, faixas from (select floor(extract(epoch from date_trunc('hour', now()) - hora) / $3)::int as i, ",
        somas!(),
        " from plataforma_rotas_horas where rota = $1 and hora > date_trunc('hour', now()) - make_interval(secs => $2) group by 1) x order by i desc"
    ))
    .bind(&f.rota)
    .bind(p.segundos.max(86_400))
    .bind(passo)
    .fetch_all(&casa.banco)
    .await?;
    let faixas =
        l.iter().fold(vec![0i64; FAIXAS.len()], |a, x| a.iter().zip(&x.3).map(|(a, b)| a + b).collect());
    let linha: Vec<Value> = l
        .iter()
        .map(|(i, n, e, f)| json!({ "ha": i, "pedidos": n, "falhas": e, "p95_ms": percentil(f, 95) }))
        .collect();
    Ok(Json(
        json!({ "passo_s": passo, "pedacos": p.segundos.max(86_400) / passo, "linha": linha, "faixas": faixas, "fins": FAIXAS }),
    ))
}

/// `GET /plataforma/saude`: disponibilidade de noventa dias, versões, banco por dentro e o que roda sozinho.
pub async fn saude(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let m = meta(&mut tx).await?;
    let versoes: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select versao, min(minuto) as desde, max(minuto) as ate, sum(pedidos) as pedidos, \
           sum(falhas) as falhas, percentile_disc(0.95) within group (order by p95_ms) filter (where pedidos > 0) as p95_ms, \
           (select count(*) from plataforma_erros e where e.versao_primeira = p.versao) as erros_novos \
         from plataforma_pulsos p group by versao order by 2 desc limit 12) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    let tarefas: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select nome, servidor, ultima, certo, ms, cada_s, falhas, \
           ultima < now() - make_interval(secs => cada_s * 3 + 180) as parada from plataforma_tarefas order by nome, servidor) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    let tabelas: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select relname as nome, pg_total_relation_size(relid) as bytes, \
           pg_indexes_size(relid) as indices, n_live_tup as linhas, n_dead_tup as mortas, \
           greatest(last_vacuum, last_autovacuum) as limpa_em from pg_stat_user_tables order by 2 desc limit 15) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    let banco: J<Value> = sqlx::query_scalar(
        "select jsonb_build_object('acertos', round(100.0 * d.blks_hit / nullif(d.blks_hit + d.blks_read, 0), 2), \
           'travas', d.deadlocks, 'desfeitas', d.xact_rollback, 'desde', d.stats_reset, \
           'esperando', (select count(*) from pg_stat_activity a where a.datname = d.datname and a.wait_event_type = 'Lock'), \
           'mais_longa_s', (select coalesce(max(extract(epoch from now() - a.xact_start)), 0)::int from pg_stat_activity a \
              where a.datname = d.datname and a.xact_start is not null and a.pid <> pg_backend_pid())) \
         from pg_stat_database d where d.datname = current_database()",
    )
    .fetch_one(&mut *tx)
    .await?;
    let consultas = consultas(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(
        json!({ "dias": m.dias.iter().map(Dia::json).collect::<Vec<_>>(), "meta": m.json(), "versoes": versoes,
        "tarefas": tarefas, "tabelas": tabelas, "banco": banco, "consultas": consultas }),
    ))
}

/// As consultas que mais gastam o banco, no desenho delas: os valores viram `$1`. Nulo onde o banco não conta.
async fn consultas(tx: &mut Tx) -> Resposta<Option<J<Value>>> {
    let tem: bool = sqlx::query_scalar("select to_regclass('pg_stat_statements') is not null")
        .fetch_one(&mut **tx)
        .await?;
    if !tem {
        return Ok(None);
    }
    // Só o que é consulta: comando de sistema pode levar valor escrito no meio.
    let l = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select left(regexp_replace(query, '\\s+', ' ', 'g'), 400) as texto, calls as vezes, \
           round(mean_exec_time::numeric, 1) as media_ms, round(total_exec_time)::bigint as total_ms, rows as linhas \
         from pg_stat_statements s join pg_database d on d.oid = s.dbid and d.datname = current_database() \
         where query ~* '^\\s*(select|insert|update|delete|with)\\M' order by total_exec_time desc limit 15) x",
    )
    .fetch_one(&mut **tx)
    .await;
    // Carregada pela metade, ela responde com erro, e o resto da tela não tem culpa.
    Ok(l.ok())
}

/// `GET /plataforma/resumo`: a primeira tela. O que está acontecendo, em relação à semana passada.
pub async fn resumo(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let m = meta(&mut tx).await?;
    let janela = |atras: &str| {
        // Só junta os textos fixos daqui.
        sqlx::AssertSqlSafe(format!(
            "select jsonb_build_object('pedidos', coalesce(sum(pedidos), 0), 'falhas', coalesce(sum(falhas), 0), 'recusas', coalesce(sum(recusas), 0), \
               'p95_ms', coalesce(percentile_disc(0.95) within group (order by p95_ms) filter (where pedidos > 0), 0), 'telas', coalesce(max(telas), 0), \
               'pessoas', (select count(*) from plataforma_uso_dias where dia = ((now() - {atras}) at time zone 'America/Sao_Paulo')::date), \
               'clinicas', (select count(distinct clinica_id) from plataforma_uso_dias where dia = ((now() - {atras}) at time zone 'America/Sao_Paulo')::date)) \
             from plataforma_pulsos where minuto > now() - {atras} - interval '24 hours' and minuto <= now() - {atras}"
        ))
    };
    let hoje: J<Value> = sqlx::query_scalar(janela("interval '0'")).fetch_one(&mut *tx).await?;
    let antes: J<Value> = sqlx::query_scalar(janela("interval '7 days'")).fetch_one(&mut *tx).await?;
    let resto: J<Value> = sqlx::query_scalar(
        "select jsonb_build_object( \
           'agora', now(), \
           'telas', (select coalesce(sum(telas), 0) from (select distinct on (servidor) telas from plataforma_pulsos \
              where minuto > now() - interval '3 minutes' order by servidor, minuto desc) t), \
           'erros', (select jsonb_build_object('abertos', count(*) filter (where estado = 'aberto'), \
              'novos', count(*) filter (where estado = 'aberto' and primeira > now() - interval '24 hours'), \
              'voltaram', count(*) filter (where estado = 'aberto' and voltou_em > now() - interval '7 days')) from plataforma_erros e where not erro_e_lentidao(e)), \
           'incidentes', (select coalesce(jsonb_agg(jsonb_build_object('id', id, 'nivel', nivel, 'titulo', titulo, 'texto', texto, 'abriu_em', abriu_em, \
              'assumido', assumido_em is not null, 'erro', (select jsonb_build_object('titulo', e.titulo, 'onde', e.onde, 'origem', e.origem) \
                from plataforma_erros e where e.id = erro_id)) order by nivel, abriu_em desc), '[]') from plataforma_incidentes where fechou_em is null), \
           'clientes', (select coalesce(jsonb_object_agg(situacao, n), '{}') from ( \
              select case when a_pagar and situacao = 'suspensa' then 'a_pagar' else situacao end as situacao, count(*) as n from contratos group by 1) s), \
           'paradas', (select count(*) from contratos k where k.situacao = 'ativa' and not exists (select 1 from plataforma_uso_dias d \
              where d.clinica_id = k.clinica_id and d.dia > current_date - 5)), \
           'pedidos', (select count(*) from recursos_pedidos where respondido_em is null), \
           'querem_entrar', (select count(*) from abertura_pedidos where situacao = 'esperando' and em > now() - interval '90 days'), \
           'chamados', (select jsonb_build_object('novos_sem_dono', count(*) filter (where situacao = 'novo' and dono_id is null), \
              'passaram_do_prazo', count(*) filter (where prazo_em < now())) from ajuda_chamados where situacao in ('novo', 'andando')), \
           'chamado_da_vez', (select id from ajuda_chamados where situacao in ('novo', 'andando') order by prazo_em nulls last, n limit 1), \
           'atrasadas', (select count(*) from contratos k where k.situacao in ('ativa', 'atencao', 'suspensa') and not k.a_pagar \
              and k.desde < (date_trunc('month', $1::date) + interval '1 month')::date and mensalidade_vence(k.clinica_id, date_trunc('month', $1::date)::date) < $1::date \
              and not exists (select 1 from plataforma_faturas f where f.clinica_id = k.clinica_id \
                and f.mes = date_trunc('month', $1::date)::date and f.situacao <> 'aberta')), \
           'versao', (select jsonb_build_object('nome', versao, 'desde', min(minuto)) from plataforma_pulsos \
              where versao = (select versao from plataforma_pulsos order by minuto desc limit 1) group by versao))",
    )
    .bind(crate::recursos::hoje())
    .fetch_one(&mut *tx)
    .await?;
    let piores: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select e.id, e.titulo, e.onde, e.origem, sum(h.vezes) as vezes, e.ultima, \
           (select count(*) from plataforma_erros_clinicas k where k.erro_id = e.id) as clinicas \
         from plataforma_erros e join plataforma_erros_horas h on h.erro_id = e.id and h.hora > now() - interval '24 hours' \
         where e.estado = 'aberto' and not erro_e_lentidao(e) group by e.id order by 5 desc limit 5) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    let fatos: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select h.id, h.quando, h.acao, u.nome as quem, \
           case when c.id is not null then jsonb_build_object('id', c.id, 'nome', c.nome) end as clinica, h.detalhe from plataforma_historico h \
           left join plataforma_usuarios u on u.id = h.usuario_id left join clinicas c on c.id = h.clinica_id \
         where h.acao not in ('entrou', 'saiu') order by h.n desc limit 8) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut v = resto.0;
    v["hoje"] = hoje.0;
    v["antes"] = antes.0;
    v["piores"] = piores.0;
    v["fatos"] = fatos.0;
    v["dias"] = json!(m.dias.iter().map(Dia::json).collect::<Vec<_>>());
    v["meta"] = m.json();
    Ok(Json(v))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn dia(n: u8, no_ar: i32, pedidos: i64, falhas: i64) -> Dia {
        Dia {
            dia: Date::from_calendar_date(2026, time::Month::December, n).unwrap(),
            pedidos,
            falhas,
            recusas: 0,
            p95_ms: 10,
            no_ar,
            esperados: 1440,
            banco_mb: 5,
        }
    }

    #[test]
    fn meta_soma_queda_e_falha_em_minutos() {
        assert!((dia(1, 1440, 1000, 0).bom() - 1.0).abs() < 1e-9);
        assert!((dia(1, 1440, 1000, 10).perdidos() - 14.4).abs() < 1e-6);
        assert!((dia(1, 720, 0, 0).perdidos() - 720.0).abs() < 1e-6);
        let m = Meta { dias: enche(vec![dia(1, 1440, 100, 0), dia(3, 1440, 100, 0)]) };
        assert_eq!(m.dias.len(), 3);
        assert!(m.dias[1].bom() == 0.0, "dia sem notícia nenhuma foi dia fora do ar");
        assert_eq!(m.gasto_por_cento(), 3333);
        assert_eq!(Meta { dias: vec![dia(1, 1419, 100, 0)] }.gasto_por_cento(), 48, "21 de 43 minutos");
        assert_eq!(Meta { dias: vec![] }.gasto_por_cento(), 0);
    }
}
