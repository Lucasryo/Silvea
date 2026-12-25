//! Quem está no plano, o que já usou e o que ainda vai pagar. As mensalidades nascem previstas no caixa, um ano por
//! vez. Cancelar tira as que ainda não venceram; reabrir põe de volta.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as Jsonb};
use time::Date;
use uuid::Uuid;

use crate::{
    planos::{self, AVISO, Incluido, entra},
    tipos::{Dia, Hora, Lista, Nome, Versao, exige, hoje, registra, traduz},
};

const PAGINA: usize = 50;
pub const MESES: i32 = 12;

/// O que foi vendido, copiado no dia.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contrato {
    pub nome: String,
    pub preco: i64,
    pub carencia_dias: i16,
    pub dependentes: i16,
    pub desconto: i16,
    pub inclui: Vec<Incluido>,
}

#[derive(Serialize, Deserialize)]
pub struct Pessoa {
    id: Uuid,
    pub nome: String,
    pub titular: bool,
}

#[derive(Serialize, FromRow)]
pub struct Adesao {
    pub id: Uuid,
    plano_id: Uuid,
    pub titular: Jsonb<Nome>,
    pub contrato: Jsonb<Contrato>,
    pub inicio: Dia,
    pub dia_vence: i16,
    pub situacao: String,
    pub cancelada_em: Option<Hora>,
    motivo: Option<String>,
    pub pessoas: Jsonb<Vec<Pessoa>>,
    /// Mensalidades vencidas e não pagas.
    pub atrasadas: i64,
    proxima: Option<Dia>,
    /// Última mensalidade já prevista: depois dela, é preciso renovar.
    vai_ate: Option<Dia>,
    pub versao: i32,
}

/// `$1` é o fuso.
macro_rules! adesao {
    ($filtro:literal) => {
        concat!(
            "select a.id, a.plano_id, a.contrato, a.inicio, a.dia_vence, a.situacao, a.cancelada_em, a.motivo, a.versao, \
                    jsonb_build_object('id', t.id, 'nome', coalesce(t.nome_social, t.nome)) as titular, \
                    (select coalesce(jsonb_agg(jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome), 'titular', x.titular) \
                                order by x.titular desc, p.nome), '[]') \
                       from clube_pessoas x join pacientes p on p.clinica_id = x.clinica_id and p.id = x.paciente_id \
                       where x.adesao_id = a.id and (x.saiu_em is null or a.situacao = 'cancelada')) as pessoas, \
                    m.atrasadas, m.proxima, m.vai_ate \
             from clube_adesoes a join pacientes t on t.clinica_id = a.clinica_id and t.id = a.paciente_id \
             cross join lateral ( \
                 select count(*) filter (where l.situacao = 'previsto' and l.vence_em < (now() at time zone $1)::date) as atrasadas, \
                        min(l.vence_em) filter (where l.situacao = 'previsto' and l.vence_em >= (now() at time zone $1)::date) as proxima, \
                        max(l.vence_em) filter (where l.situacao <> 'cancelado') as vai_ate \
                 from clube_mensalidades m join lancamentos l on l.clinica_id = m.clinica_id and l.id = m.lancamento_id \
                 where m.adesao_id = a.id) m ",
            $filtro
        )
    };
}

pub async fn le(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Adesao> {
    sqlx::query_as(adesao!("where a.id = $2"))
        .bind(&s.clinica.fuso)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Filtro {
    situacao: Option<String>,
    cursor: Option<Uuid>,
}

/// `situacao`: `ativa` (padrão), `atrasada` ou `cancelada`.
pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Lista<Adesao>>> {
    entra(&app, &s, Permissao::VenderPacote).await?;
    let situacao = f.situacao.as_deref().unwrap_or("ativa");
    if !matches!(situacao, "ativa" | "atrasada" | "cancelada") {
        return Err(Erro::invalido("situacao_desconhecida", "Escolha uma situação da lista."));
    }
    let mut tx = app.tx(&s).await?;
    let l: Vec<Adesao> = sqlx::query_as(adesao!(
        "where a.situacao = case $2 when 'cancelada' then 'cancelada' else 'ativa' end and ($2 <> 'atrasada' or m.atrasadas > 0) \
           and ($3::uuid is null or (a.criada_em, a.id) < (select criada_em, id from clube_adesoes where id = $3)) \
         order by a.criada_em desc, a.id desc limit $4"
    ))
    .bind(&s.clinica.fuso)
    .bind(situacao)
    .bind(f.cursor)
    .bind(PAGINA as i64 + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(l, PAGINA, |a| a.id)))
}

#[derive(Serialize, FromRow)]
pub struct Saldo {
    pub procedimento_id: Uuid,
    pub vezes: Option<i16>,
    cada: String,
    pub usadas: i64,
    /// Quando a contagem recomeça.
    pub volta_em: Dia,
}

/// Quanto já foi usado de cada item no período de agora, contado a partir do dia da adesão.
pub async fn saldos(tx: &mut Tx, adesao: Uuid, dia: Date) -> Resposta<Vec<Saldo>> {
    Ok(sqlx::query_as(
        // `age` conta um mês a menos no último dia de mês curto, para quem entrou no dia 29, 30 ou 31.
        "with b as (select a.*, (extract(year from age($2, inicio)) * 12 + extract(month from age($2, inicio)))::int as m \
                    from clube_adesoes a where id = $1), \
              a as (select b.*, m + ((inicio + make_interval(months => m + 1))::date <= $2)::int as meses from b), \
              i as (select a.id, (x->>'procedimento_id')::uuid as procedimento_id, (x->>'vezes')::smallint as vezes, x->>'cada' as cada, \
                           (a.inicio + make_interval(months => case x->>'cada' when 'ano' then meses / 12 * 12 else meses end))::date as de, \
                           (a.inicio + make_interval(months => case x->>'cada' when 'ano' then (meses / 12 + 1) * 12 else meses + 1 end))::date as ate \
                    from a cross join jsonb_array_elements(a.contrato->'inclui') x) \
         select i.procedimento_id, i.vezes, i.cada, i.ate as volta_em, \
                (select count(*) from clube_usos u where u.adesao_id = i.id and u.procedimento_id = i.procedimento_id \
                   and u.desfeito_em is null and u.dia >= i.de and u.dia < i.ate) as usadas from i",
    )
    .bind(adesao)
    .bind(dia)
    .fetch_all(&mut **tx)
    .await?)
}

#[derive(Serialize, FromRow)]
struct Uso {
    id: Uuid,
    paciente: Jsonb<Nome>,
    procedimento: Jsonb<Nome>,
    dia: Dia,
    valor: i64,
    liberado: Option<String>,
    por: String,
    desfeito_em: Option<Hora>,
    versao: i32,
}

/// Tudo para a tela: a adesão, o saldo de cada item, os usos e as mensalidades.
async fn inteira(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Value> {
    let a = le(tx, s, id).await?;
    let dia = hoje(tx, s).await?;
    let saldo = saldos(tx, id, dia).await?;
    let usos: Vec<Uso> = sqlx::query_as(
        "select x.id, jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) as paciente, \
                jsonb_build_object('id', r.id, 'nome', r.nome) as procedimento, x.dia, x.valor, x.liberado, u.nome as por, \
                x.desfeito_em, x.versao \
         from clube_usos x join pacientes p on p.clinica_id = x.clinica_id and p.id = x.paciente_id \
         join procedimentos r on r.clinica_id = x.clinica_id and r.id = x.procedimento_id \
         join usuarios u on u.clinica_id = x.clinica_id and u.id = x.por \
         where x.adesao_id = $1 order by x.dia desc, x.id desc limit 100",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    let mensalidades: Vec<Value> = if s.permissoes.tem(Permissao::VenderPacote) {
        sqlx::query_scalar(
            "select jsonb_build_object('numero', m.numero, 'lancamento_id', l.id, 'valor', l.valor, 'vence_em', l.vence_em, \
                    'situacao', l.situacao) from clube_mensalidades m \
             join lancamentos l on l.clinica_id = m.clinica_id and l.id = m.lancamento_id \
             where m.adesao_id = $1 order by m.numero desc limit 24",
        )
        .bind(id)
        .fetch_all(&mut **tx)
        .await?
    } else {
        Vec::new()
    };
    let libera = Dia(a.inicio.0 + time::Duration::days(i64::from(a.contrato.carencia_dias)));
    Ok(
        json!({ "adesao": a, "saldo": saldo, "usos": usos, "mensalidades": mensalidades, "libera_em": libera, "aviso": AVISO }),
    )
}

pub async fn uma(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    entra(&app, &s, Permissao::VenderPacote).await?;
    let mut tx = app.tx(&s).await?;
    let r = inteira(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(r))
}

/// O plano em que a pessoa está agora, como titular ou dependente. Nulo quando não está em nenhum.
pub async fn do_paciente(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    entra(&app, &s, Permissao::VerFichaPaciente).await?;
    let mut tx = app.tx(&s).await?;
    let a: Option<Uuid> =
        sqlx::query_scalar("select adesao_id from clube_pessoas where paciente_id = $1 and saiu_em is null")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let r = match a {
        Some(a) => inteira(&mut tx, &s, a).await?,
        None => Value::Null,
    };
    tx.commit().await?;
    Ok(Json(json!({ "clube": r })))
}

#[derive(Deserialize)]
pub struct Vender {
    id: Option<Uuid>,
    plano_id: Uuid,
    paciente_id: Uuid,
    dia_vence: i16,
    #[serde(default)]
    dependentes: Vec<Uuid>,
}

/// Põe mensalidades no caixa: `quantas` a partir da de número `de`. A de número 1 vence no dia da adesão.
async fn cobra(tx: &mut Tx, s: &Sessao, a: &Adesao, de: i32, quantas: i32) -> Resposta<()> {
    let primeiro: Uuid = sqlx::query_scalar(
        "with n as (select n, id_em_ordem() as id, case when n = 1 then $5::date else \
                        (date_trunc('month', $5::date) + make_interval(months => n - 1, days => $6 - 1))::date end as vence \
                    from generate_series($7::int, $7 + $8 - 1) n), \
              l as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, \
                                             parcela, parcelas, criado_por) \
                    select $1, id, 'entrada', 'Plano ' || $9 || ', mês ' || n, 'plano', $4, vence, vence, $3, 1, 1, $2 from n), \
              m as (insert into clube_mensalidades (clinica_id, adesao_id, numero, lancamento_id) select $1, $10, n, id from n \
                    on conflict (clinica_id, adesao_id, numero) do update set lancamento_id = excluded.lancamento_id) \
         select id from n order by n limit 1",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(a.titular.id)
    .bind(a.contrato.preco)
    .bind(a.inicio)
    .bind(i32::from(a.dia_vence))
    .bind(de)
    .bind(quantas)
    .bind(&a.contrato.nome)
    .bind(a.id)
    .fetch_one(&mut **tx)
    .await?;
    registra(tx, s, "lancou", ("caixa", primeiro, 1), json!({ "plano": a.id, "mensalidades": quantas })).await
}

pub async fn vende(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(v): Corpo<Vender>,
) -> Resposta<(StatusCode, Json<Value>)> {
    entra(&app, &s, Permissao::VenderPacote).await?;
    if !(1..=28).contains(&v.dia_vence) {
        return Err(Erro::invalido("dia_invalido", "O vencimento vai do dia 1 ao dia 28."));
    }
    let id = v.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let p = planos::le(&mut tx, v.plano_id).await?;
    if !p.ativo {
        return Err(Erro::conflito("plano_fechado", "Este plano não está mais à venda."));
    }
    let mut pessoas = v.dependentes;
    pessoas.retain(|d| *d != v.paciente_id);
    pessoas.sort_unstable();
    pessoas.dedup();
    if pessoas.len() > usize::from(p.dependentes.unsigned_abs()) {
        return Err(Erro::invalido(
            "dependentes_demais",
            format!("Este plano aceita até {} dependentes.", p.dependentes),
        ));
    }
    let contrato = Contrato {
        nome: p.nome,
        preco: p.preco,
        carencia_dias: p.carencia_dias,
        dependentes: p.dependentes,
        desconto: p.desconto,
        inclui: p.inclui.0,
    };
    let dia = hoje(&mut tx, &s).await?;
    let nova = sqlx::query(
        "insert into clube_adesoes (clinica_id, id, plano_id, paciente_id, contrato, inicio, dia_vence, criada_por) \
         values ($1, $2, $3, $4, $5, $6, $7, $8) on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(v.plano_id)
    .bind(v.paciente_id)
    .bind(Jsonb(&contrato))
    .bind(dia)
    .bind(v.dia_vence)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if nova > 0 {
        sqlx::query(
            "insert into clube_pessoas (clinica_id, adesao_id, paciente_id, titular, desde) \
             select $1, $2, p, p = $3, $5 from unnest(array[$3] || $4) p",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(v.paciente_id)
        .bind(pessoas)
        .bind(dia)
        .execute(&mut *tx)
        .await
        .map_err(traduz)?;
        let a = le(&mut tx, &s, id).await?;
        cobra(&mut tx, &s, &a, 1, MESES).await?;
        registra(
            &mut tx,
            &s,
            "vendeu_plano",
            ("clube", id, 1),
            json!({ "plano_id": v.plano_id, "preco": contrato.preco }),
        )
        .await?;
    }
    let r = inteira(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(r)))
}

/// Trava a adesão e confere a versão.
async fn segura(tx: &mut Tx, s: &Sessao, id: Uuid, versao: i32) -> Resposta<Adesao> {
    sqlx::query("select 1 from clube_adesoes where id = $1 for update").bind(id).execute(&mut **tx).await?;
    let a = le(tx, s, id).await?;
    if a.versao == versao { Ok(a) } else { Err(Erro::VersaoAntiga) }
}

fn exige_ativa(a: &Adesao) -> Resposta<()> {
    if a.situacao == "ativa" {
        Ok(())
    } else {
        Err(Erro::conflito("plano_cancelado", "Este plano está cancelado."))
    }
}

#[derive(Deserialize)]
pub struct PorPessoa {
    versao: i32,
    /// `false` tira a pessoa do plano. Pôr de novo desfaz.
    dentro: bool,
}

pub async fn pessoa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((id, paciente)): Caminho<(Uuid, Uuid)>,
    Corpo(p): Corpo<PorPessoa>,
) -> Resposta<Json<Value>> {
    entra(&app, &s, Permissao::VenderPacote).await?;
    let mut tx = app.tx(&s).await?;
    let a = segura(&mut tx, &s, id, p.versao).await?;
    exige_ativa(&a)?;
    if a.titular.id == paciente {
        return Err(Erro::conflito("titular_fica", "Quem assinou o plano não sai dele. Cancele o plano."));
    }
    let dentro = a.pessoas.iter().filter(|x| !x.titular && x.id != paciente).count();
    if p.dentro && dentro >= usize::from(a.contrato.dependentes.unsigned_abs()) {
        return Err(Erro::conflito(
            "dependentes_demais",
            format!("Este plano aceita até {} dependentes.", a.contrato.dependentes),
        ));
    }
    let dia = hoje(&mut tx, &s).await?;
    if p.dentro {
        sqlx::query(
            "insert into clube_pessoas (clinica_id, adesao_id, paciente_id, desde) values ($1, $2, $3, $4) \
             on conflict (clinica_id, adesao_id, paciente_id) do update set saiu_em = null",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(paciente)
        .bind(dia)
        .execute(&mut *tx)
        .await
        .map_err(traduz)?;
    } else {
        sqlx::query("update clube_pessoas set saiu_em = $3 where adesao_id = $1 and paciente_id = $2 and saiu_em is null")
            .bind(id)
            .bind(paciente)
            .bind(dia)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("update clube_adesoes set versao = versao + 1 where id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let acao = if p.dentro { "pos_no_plano" } else { "tirou_do_plano" };
    registra(&mut tx, &s, acao, ("clube", id, a.versao + 1), json!({ "paciente_id": paciente })).await?;
    let r = inteira(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(r))
}

/// Mais um ano de mensalidades, com o preço que foi vendido.
pub async fn renova(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Versao>,
) -> Resposta<Json<Value>> {
    entra(&app, &s, Permissao::VenderPacote).await?;
    let mut tx = app.tx(&s).await?;
    let a = segura(&mut tx, &s, id, v.versao).await?;
    exige_ativa(&a)?;
    let dia = hoje(&mut tx, &s).await?;
    if a.vai_ate.is_some_and(|v| (v.0 - dia).whole_days() > 62) {
        return Err(Erro::conflito(
            "cedo_demais",
            "Ainda há mais de dois meses previstos. Renove mais perto do fim.",
        ));
    }
    // Quem ficou parado não paga os meses que passaram: a contagem segue do mês de agora.
    let ultimo: i32 = sqlx::query_scalar(
        "select greatest(coalesce(max(numero), 0)::int, \
                ((extract(year from $2::date) - extract(year from $3::date)) * 12 + extract(month from $2::date) - extract(month from $3::date))::int) \
         from clube_mensalidades where adesao_id = $1",
    )
    .bind(id)
    .bind(dia)
    .bind(a.inicio)
    .fetch_one(&mut *tx)
    .await?;
    cobra(&mut tx, &s, &a, ultimo + 1, MESES).await?;
    sqlx::query("update clube_adesoes set versao = versao + 1 where id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    registra(&mut tx, &s, "renovou_plano", ("clube", id, a.versao + 1), json!({ "meses": MESES })).await?;
    let r = inteira(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(r))
}

/// A conta de quem pensa em sair: o que pagou, o que usou a preço de tabela e o que ainda deve.
pub async fn conta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    entra(&app, &s, Permissao::VenderPacote).await?;
    let mut tx = app.tx(&s).await?;
    le(&mut tx, &s, id).await?;
    let r: Value = sqlx::query_scalar(
        // A mensalidade paga em duas formas tem mais de uma linha, e o que voltou para a pessoa não foi pago.
        "select jsonb_build_object('pago', coalesce(sum(x.pago - x.voltou), 0), \
                'meses_pagos', count(*) filter (where l.situacao = 'confirmado'), \
                'deve', coalesce(sum(l.valor) filter (where l.situacao = 'previsto' and l.vence_em < $2), 0), \
                'sai_do_caixa', coalesce(sum(l.valor) filter (where l.situacao = 'previsto' and l.vence_em >= $2), 0), \
                'meses_que_saem', count(*) filter (where l.situacao = 'previsto' and l.vence_em >= $2), \
                'usado_na_tabela', (select coalesce(sum(valor), 0) from clube_usos where adesao_id = $1 and desfeito_em is null)) \
         from clube_mensalidades m join lancamentos l on l.clinica_id = m.clinica_id and l.id = m.lancamento_id \
         cross join lateral (select coalesce(sum(p.valor), 0)::bigint as pago, \
             coalesce(sum((select sum(e.valor) from lancamentos e where e.clinica_id = p.clinica_id and e.estorno_de = p.id \
                                                                  and e.situacao = 'confirmado')), 0)::bigint as voltou \
           from lancamentos p where p.clinica_id = l.clinica_id and (p.id = l.id or p.parte_de = l.id) and p.situacao = 'confirmado') x \
         where m.adesao_id = $1",
    )
    .bind(id)
    .bind(hoje(&mut tx, &s).await?)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(r))
}

#[derive(Deserialize)]
pub struct Cancelar {
    versao: i32,
    motivo: String,
}

/// O que venceu continua devido. O que ainda não venceu sai do caixa, e as pessoas ficam livres para outro plano.
pub async fn cancela(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Cancelar>,
) -> Resposta<Json<Value>> {
    entra(&app, &s, Permissao::VenderPacote).await?;
    let motivo = exige(Some(c.motivo), 300, "Motivo")?;
    let mut tx = app.tx(&s).await?;
    let a = segura(&mut tx, &s, id, c.versao).await?;
    exige_ativa(&a)?;
    let dia = hoje(&mut tx, &s).await?;
    sqlx::query(
        "update clube_adesoes set situacao = 'cancelada', cancelada_em = now(), motivo = $2, versao = versao + 1 where id = $1",
    )
    .bind(id)
    .bind(&motivo)
    .execute(&mut *tx)
    .await?;
    sqlx::query("update clube_pessoas set saiu_em = $2 where adesao_id = $1 and saiu_em is null")
        .bind(id)
        .bind(dia)
        .execute(&mut *tx)
        .await?;
    // A mesma hora do cancelamento marca quais mensalidades saíram por causa dele: são elas que o reabrir devolve.
    let sairam: Vec<Uuid> = sqlx::query_scalar(
        "update lancamentos set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $3, cancelado_motivo = 'Plano cancelado', \
                versao = versao + 1 \
         where id in (select lancamento_id from clube_mensalidades where adesao_id = $1) and situacao = 'previsto' and vence_em >= $2 \
         returning id",
    )
    .bind(id)
    .bind(dia)
    .bind(s.usuario)
    .fetch_all(&mut *tx)
    .await?;
    if let Some(l) = sairam.first() {
        registra(
            &mut tx,
            &s,
            "cancelou",
            ("caixa", *l, 2),
            json!({ "plano": id, "mensalidades": sairam.len() }),
        )
        .await?;
    }
    registra(&mut tx, &s, "cancelou_plano", ("clube", id, a.versao + 1), json!({ "motivo": motivo })).await?;
    let r = inteira(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(r))
}

/// Desfaz o cancelamento: as mesmas pessoas voltam, e as mensalidades que saíram e ainda não passaram também.
pub async fn reabre(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Versao>,
) -> Resposta<Json<Value>> {
    entra(&app, &s, Permissao::VenderPacote).await?;
    let mut tx = app.tx(&s).await?;
    let a = segura(&mut tx, &s, id, v.versao).await?;
    let Some(quando) = a.cancelada_em else {
        return Err(Erro::conflito("plano_ativo", "Este plano já está valendo."));
    };
    let dia = hoje(&mut tx, &s).await?;
    sqlx::query(
        "update clube_pessoas set saiu_em = null where adesao_id = $1 and saiu_em = ($2::timestamptz at time zone $3)::date",
    )
    .bind(id)
    .bind(quando)
    .bind(&s.clinica.fuso)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    sqlx::query("update clube_adesoes set situacao = 'ativa', cancelada_em = null, motivo = null, versao = versao + 1 where id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    // Lançamento cancelado não volta atrás: nasce outro igual, e a mensalidade passa a apontar para ele.
    let novos: Vec<Uuid> = sqlx::query_scalar(
        "with x as (select m.numero, id_em_ordem() as id, l.descricao, l.valor, l.vence_em, l.paciente_id \
                    from clube_mensalidades m join lancamentos l on l.clinica_id = m.clinica_id and l.id = m.lancamento_id \
                    where m.adesao_id = $3 and l.situacao = 'cancelado' and l.cancelado_em = $4 and l.vence_em >= $5), \
              l as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, criado_por) \
                    select $1, id, 'entrada', descricao, 'plano', valor, vence_em, vence_em, paciente_id, $2 from x), \
              m as (insert into clube_mensalidades (clinica_id, adesao_id, numero, lancamento_id) select $1, $3, numero, id from x \
                    on conflict (clinica_id, adesao_id, numero) do update set lancamento_id = excluded.lancamento_id) \
         select id from x",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(id)
    .bind(quando)
    .bind(dia)
    .fetch_all(&mut *tx)
    .await?;
    if let Some(l) = novos.first() {
        registra(
            &mut tx,
            &s,
            "lancou",
            ("caixa", *l, 1),
            json!({ "plano": id, "mensalidades": novos.len() }),
        )
        .await?;
    }
    registra(&mut tx, &s, "reabriu_plano", ("clube", id, a.versao + 1), json!({})).await?;
    let r = inteira(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(r))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    /// Quem assina dia 29, 30 ou 31 atravessa meses que não têm esse dia: todo dia cai em um período só, e o de hoje
    /// está sempre dentro dele. Sem isso, o uso de hoje não entra na conta e o limite nunca chega.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn o_dia_de_hoje_esta_sempre_no_periodo_contado(dono: sqlx::PgPool) {
        let b = apoio::Banca::nova(dono, crate::rotas()).await;
        let c = &b.casas[0];
        let (plano, adesao, limpeza) = (novo_id(), novo_id(), novo_id());
        let inclui = json!([{ "procedimento_id": limpeza, "vezes": 1, "cada": "mes" }]);
        sqlx::query(
            "insert into procedimentos (clinica_id, id, nome, preco) values ($1, $2, 'Limpeza', 10000)",
        )
        .bind(c.id)
        .bind(limpeza)
        .execute(&b.dono)
        .await
        .unwrap();
        sqlx::query(
            "with p as (insert into clube_planos (clinica_id, id, nome, preco) values ($1, $2, 'Sorriso', 5000)), \
              a as (insert into clube_adesoes (clinica_id, id, plano_id, paciente_id, contrato, inicio, dia_vence, criada_por) \
                values ($1, $3, $2, $4, jsonb_build_object('inclui', $6::jsonb), '2026-01-31', 10, $5)), \
              g as (insert into clube_pessoas (clinica_id, adesao_id, paciente_id, titular, desde) values ($1, $3, $4, true, '2026-01-31')) \
             insert into clube_usos (clinica_id, id, adesao_id, paciente_id, procedimento_id, dia, valor, por) \
                values ($1, gen_random_uuid(), $3, $4, $7, '2026-02-28', 10000, $5)",
        )
        .bind(c.id)
        .bind(plano)
        .bind(adesao)
        .bind(c.paciente)
        .bind(c.pessoas[&nucleo::Cargo::Recepcao].id)
        .bind(inclui)
        .bind(limpeza)
        .execute(&b.dono)
        .await
        .unwrap();
        let mut tx = b.app.tx_da_clinica(c.id).await.unwrap();
        // Dia, quantas usou e quando a conta recomeça.
        for (dia, usadas, volta) in [
            (time::macros::date!(2026 - 2 - 27), 0, time::macros::date!(2026 - 2 - 28)),
            (time::macros::date!(2026 - 2 - 28), 1, time::macros::date!(2026 - 3 - 31)),
            (time::macros::date!(2026 - 3 - 30), 1, time::macros::date!(2026 - 3 - 31)),
            (time::macros::date!(2026 - 3 - 31), 0, time::macros::date!(2026 - 4 - 30)),
        ] {
            let s = saldos(&mut tx, adesao, dia).await.unwrap().remove(0);
            assert_eq!((s.usadas, s.volta_em.0), (usadas, volta), "{dia}");
        }
    }
}
