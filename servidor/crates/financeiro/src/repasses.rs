//! O repasse do mês: a soma de cada pessoa, as linhas e o fechamento. Mês aberto se calcula na hora; mês
//! fechado se lê como ficou, e nada mais muda nele.

use std::collections::{BTreeMap, HashMap};

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::{
    conta::{Linha, Parte, Regra, Resumo, acha, em_palavras, parte},
    corrige,
    dinheiro::id_da_parcela,
    fora_da_conta, producao,
    tipos::{Dia, Hora, Lista, Mes, Nome, NomeDoBanco, com_historico, escrita, motivo, traduz},
};

/// Quem abre estas linhas precisa do mês inteiro da pessoa. Quem atende muito passa de trezentas.
const PAGINA: u16 = 500;
/// Quantas linhas sem regra vão no resumo. O resto aparece conforme as regras nascem.
const SEM_REGRA: usize = 20;

#[derive(Serialize, Deserialize, Clone)]
pub struct Pessoa {
    id: Uuid,
    nome: String,
    curto: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Ajuste {
    id: Uuid,
    pub valor: i64,
    pub motivo: String,
    por: String,
    em: Hora,
    /// Nasceu de um pagamento que mudou depois do repasse, ou do saldo de um mês: ninguém o escreveu.
    #[serde(default)]
    sozinho: bool,
}

#[derive(Serialize, Deserialize, Clone)]
struct AjusteDe {
    profissional_id: Uuid,
    #[serde(flatten)]
    ajuste: Ajuste,
}

#[derive(Serialize)]
pub struct SemRegra {
    id: Uuid,
    dia: Dia,
    paciente: Option<String>,
    procedimento_id: Uuid,
    procedimento: Option<String>,
    convenio_id: Option<Uuid>,
    valor: i64,
}

#[derive(Serialize)]
pub struct Item {
    profissional: Pessoa,
    #[serde(flatten)]
    pub resumo: Resumo,
    pub ajustes: Vec<Ajuste>,
    /// As primeiras linhas que nenhuma regra pega. Com alguma aqui, o mês não fecha.
    sem_regra: Vec<SemRegra>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Fechado {
    /// Um dos fechamentos do mês: é por ele que a tela acha o passo para desfazer.
    id: Uuid,
    pub em: Hora,
    pub por: String,
}

#[derive(Serialize)]
pub struct Repasses {
    mes: Mes,
    fechado: Option<Fechado>,
    /// O número que o fechamento pede de volta em `conferido`.
    total: i64,
    itens: Vec<Item>,
    /// Fechamentos deste mês que alguém reabriu. Ficam guardados como estavam.
    reabertos: Vec<Reaberto>,
    /// Feito e sem produção. Só para quem vê o dinheiro da clínica, e nunca segura o fechamento.
    fora_da_conta: fora_da_conta::Fora,
}

/// Um fechamento que não vale mais, com quem reabriu e por quê.
#[derive(Serialize, Deserialize, Clone)]
struct Reaberto {
    em: Hora,
    por: String,
    total: i64,
    reaberto_em: Hora,
    reaberto_por: String,
    motivo: String,
}

/// O que fica guardado de cada pessoa quando o mês fecha.
#[derive(Serialize, Deserialize)]
struct Guardado {
    #[serde(flatten)]
    resumo: Resumo,
    ajustes: Vec<Ajuste>,
}

#[derive(Deserialize)]
struct Fechamento {
    profissional_id: Uuid,
    #[serde(flatten)]
    fechado: Fechado,
    guardado: Guardado,
}

#[derive(FromRow)]
struct Mesa {
    hoje: Dia,
    esta_fechado: bool,
    fechamentos: Jsonb<Vec<Fechamento>>,
    profissionais: Jsonb<Vec<Pessoa>>,
    regras: Jsonb<Vec<Regra>>,
    ajustes: Jsonb<Vec<AjusteDe>>,
    reabertos: Jsonb<Vec<Reaberto>>,
}

/// Tudo que a conta do mês precisa, menos as linhas. `so` limita a uma pessoa.
async fn mesa(tx: &mut Tx, s: &Sessao, mes: Mes, so: Option<Uuid>) -> Resposta<Mesa> {
    Ok(sqlx::query_as(
        "select (now() at time zone $1)::date as hoje, \
            exists (select 1 from repasse_fechamentos f where f.mes = $2 and f.reaberto_em is null) as esta_fechado, \
            (select coalesce(jsonb_agg(jsonb_build_object('id', f.id, 'profissional_id', f.profissional_id, 'em', f.fechado_em, \
                'por', u.nome, 'guardado', f.resumo)), '[]') \
             from repasse_fechamentos f join usuarios u on u.id = f.fechado_por \
             where f.mes = $2 and f.reaberto_em is null and ($3::uuid is null or f.profissional_id = $3)) as fechamentos, \
            (select coalesce(jsonb_agg(jsonb_build_object('id', d.id, 'nome', d.nome, 'curto', d.curto) \
                order by d.ordem, d.nome, d.id), '[]') \
             from profissionais d where $3::uuid is null or d.id = $3) as profissionais, \
            (select coalesce(jsonb_agg(to_jsonb(r)), '[]') from ( \
                select id, profissional_id, procedimento_id, convenio_id, particular, tipo, valor, de, ate \
                from repasse_regras where $3::uuid is null or profissional_id = $3) r) as regras, \
            (select coalesce(jsonb_agg(jsonb_build_object('profissional_id', a.profissional_id, 'id', a.id, \
                'valor', a.valor, 'motivo', a.motivo, 'por', u.nome, 'em', a.criado_em, \
                'sozinho', num_nonnulls(a.producao_id, a.fechamento_id) > 0) order by a.criado_em, a.id), '[]') \
             from repasse_ajustes a join usuarios u on u.id = a.criado_por \
             where a.mes = $2 and a.desfeito_em is null and ($3::uuid is null or a.profissional_id = $3)) as ajustes, \
            (select coalesce(jsonb_agg(to_jsonb(v) order by v.em), '[]') from ( \
               select f.fechado_em as em, u.nome as por, sum(f.total)::bigint as total, f.reaberto_em, r.nome as reaberto_por, \
                 f.reaberto_motivo as motivo \
               from repasse_fechamentos f join usuarios u on u.id = f.fechado_por join usuarios r on r.id = f.reaberto_por \
               where f.mes = $2 and f.reaberto_em is not null and ($3::uuid is null or f.profissional_id = $3) \
               group by 1, 2, 4, 5, 6) v) as reabertos",
    )
    .bind(&s.clinica.fuso)
    .bind(mes)
    .bind(so)
    .fetch_one(&mut **tx)
    .await?)
}

/// As linhas de um mês aberto: as que contam nele e as feitas nele. A de valor fixo feita em outro mês sai
/// depois, em `Linha::cabe`, porque quem escolhe a regra é o Rust. Já repassada não volta.
macro_rules! do_mes {
    () => {
        " p.situacao <> 'cancelado' and p.fechamento_id is null and (p.mes = $1 or p.mes_feito = $1) "
    };
}
macro_rules! feito_fechou {
    () => {
        " p.mes_feito < $1 and p.mes_feito in (select f.mes from repasse_fechamentos f where f.reaberto_em is null) as feito_fechou "
    };
}

async fn linhas_do_mes(tx: &mut Tx, mes: Mes, so: Option<Uuid>) -> Resposta<Vec<Linha>> {
    Ok(sqlx::query_as(concat!(
        "select p.id, p.profissional_id, p.procedimento_id, p.convenio_id, p.dia, p.mes, p.mes_feito, p.valor, \
            p.desconto, p.taxa, p.situacao, p.parte_de is not null as em_parte, p.devolvida_em is not null as devolvida,",
        feito_fechou!(),
        "from producao p where",
        do_mes!(),
        "and ($2::uuid is null or p.profissional_id = $2) order by p.dia, p.id"
    ))
    .bind(mes)
    .bind(so)
    .fetch_all(&mut **tx)
    .await?)
}

/// Uma linha com a regra que valeu e o que ela rendeu.
struct Conta {
    linha: Linha,
    regra: Option<Uuid>,
    fixa: bool,
    parte: Parte,
}

struct Mes_ {
    itens: Vec<Item>,
    contas: Vec<Conta>,
}

/// A conta do mês aberto. Sem ir ao banco: quem chama já trouxe tudo.
fn calcula(mesa: Mesa, linhas: Vec<Linha>, mes: Mes, todos: bool) -> Mes_ {
    let mut resumos: HashMap<Uuid, (Resumo, Vec<Ajuste>, Vec<SemRegra>)> = HashMap::new();
    let mut regras: HashMap<Uuid, Vec<Regra>> = HashMap::new();
    for r in mesa.regras.0 {
        regras.entry(r.profissional_id).or_default().push(r);
    }
    let mut contas = Vec::with_capacity(linhas.len());
    for l in linhas {
        let regra = regras.get(&l.profissional_id).and_then(|r| acha(r, &l));
        if !l.cabe(regra, mes) {
            continue;
        }
        let p = parte(&l, regra, mes);
        let (resumo, _, sem) = resumos.entry(l.profissional_id).or_default();
        resumo.soma(&l, p, mes);
        if regra.is_none() && sem.len() < SEM_REGRA {
            sem.push(SemRegra {
                id: l.id,
                dia: l.dia,
                paciente: None,
                procedimento_id: l.procedimento_id,
                procedimento: None,
                convenio_id: l.convenio_id,
                valor: l.valor,
            });
        }
        contas.push(Conta {
            regra: regra.map(|r| r.id),
            fixa: regra.is_some_and(Regra::fixa),
            parte: p,
            linha: l,
        });
    }
    for a in mesa.ajustes.0 {
        let (resumo, ajustes, _) = resumos.entry(a.profissional_id).or_default();
        resumo.ajusta(a.ajuste.valor);
        ajustes.push(a.ajuste);
    }
    let itens = mesa
        .profissionais
        .0
        .into_iter()
        .filter_map(|p| {
            let r = resumos.remove(&p.id).or_else(|| todos.then(Default::default))?;
            Some(Item { profissional: p, resumo: r.0, ajustes: r.1, sem_regra: r.2 })
        })
        .collect();
    Mes_ { itens, contas }
}

/// O mês fechado, como ficou guardado.
fn guardado(mut mesa: Mesa, mes: Mes, todos: bool) -> Repasses {
    let mut por_pessoa: HashMap<Uuid, Fechamento> =
        mesa.fechamentos.0.into_iter().map(|f| (f.profissional_id, f)).collect();
    let mut fechado = None;
    let reabertos = std::mem::take(&mut mesa.reabertos.0);
    let itens: Vec<Item> = mesa
        .profissionais
        .0
        .into_iter()
        .filter_map(|p| match por_pessoa.remove(&p.id) {
            Some(f) => {
                fechado = Some(f.fechado);
                let g = f.guardado;
                Some(Item { profissional: p, resumo: g.resumo, ajustes: g.ajustes, sem_regra: vec![] })
            }
            None => todos.then(|| Item {
                profissional: p,
                resumo: Resumo::default(),
                ajustes: vec![],
                sem_regra: vec![],
            }),
        })
        .collect();
    Repasses { mes, fechado, total: soma(&itens), itens, reabertos, fora_da_conta: Default::default() }
}

fn soma(itens: &[Item]) -> i64 {
    itens.iter().map(|i| i.resumo.a_receber).sum()
}

#[derive(Deserialize)]
pub struct DoMes {
    pub mes: Mes,
}

pub async fn resumo(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<DoMes>,
) -> Resposta<Json<Repasses>> {
    // Quem atende e não cuida do caixa vê o próprio repasse, e só ele.
    let so = if s.exige(Permissao::VerFinanceiro).is_ok() { None } else { Some(s.exige_profissional()?) };
    app.exige_modulo(&s, "repasses").await?;
    let mut tx = app.tx(&s).await?;
    let mut mesa = mesa(&mut tx, &s, q.mes, so).await?;
    let fora = if so.is_none() { fora_da_conta::acha(&mut tx, &s, q.mes).await? } else { Default::default() };
    if mesa.esta_fechado {
        tx.commit().await?;
        return Ok(Json(Repasses { fora_da_conta: fora, ..guardado(mesa, q.mes, so.is_some()) }));
    }
    let linhas = linhas_do_mes(&mut tx, q.mes, so).await?;
    let reabertos = std::mem::take(&mut mesa.reabertos.0);
    let mut itens = calcula(mesa, linhas, q.mes, so.is_some()).itens;
    da_nome(&mut tx, &mut itens).await?;
    tx.commit().await?;
    Ok(Json(Repasses {
        mes: q.mes,
        fechado: None,
        total: soma(&itens),
        itens,
        reabertos,
        fora_da_conta: fora,
    }))
}

/// Só vai ao banco quando há linha sem regra, que é o caso raro.
async fn da_nome(tx: &mut Tx, itens: &mut [Item]) -> Resposta<()> {
    let ids: Vec<Uuid> = itens.iter().flat_map(|i| &i.sem_regra).map(|l| l.id).collect();
    if ids.is_empty() {
        return Ok(());
    }
    let nomes: Vec<(Uuid, String, String)> = sqlx::query_as(
        "select p.id, coalesce(c.nome_social, c.nome), d.nome from producao p join pacientes c on c.id = p.paciente_id \
         join procedimentos d on d.id = p.procedimento_id where p.id = any($1)",
    )
    .bind(ids)
    .fetch_all(&mut **tx)
    .await?;
    let mut nomes: HashMap<Uuid, (String, String)> = nomes.into_iter().map(|n| (n.0, (n.1, n.2))).collect();
    for l in itens.iter_mut().flat_map(|i| &mut i.sem_regra) {
        if let Some((paciente, procedimento)) = nomes.remove(&l.id) {
            (l.paciente, l.procedimento) = (Some(paciente), Some(procedimento));
        }
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Pagina {
    mes: Mes,
    cursor: Option<Uuid>,
}

#[derive(FromRow)]
pub struct LinhaLida {
    #[sqlx(flatten)]
    linha: Linha,
    paciente: Jsonb<Nome>,
    procedimento: Jsonb<Nome>,
    convenio: NomeDoBanco,
    desconto_nome: Option<String>,
    explicacao: Option<String>,
    versao: i32,
    /// Só no mês fechado.
    regra_id: Option<Uuid>,
    repasse: Option<i64>,
    retido: Option<i64>,
}

#[derive(Serialize)]
pub struct RegraUsada {
    id: Uuid,
    pub nome: String,
    /// `40%` ou `R$ 45 por atendimento`.
    #[serde(skip)]
    pub palavras: String,
    tipo: String,
    valor: i64,
    de: Dia,
}

#[derive(Serialize)]
pub struct LinhaPronta {
    id: Uuid,
    pub dia: Dia,
    pub paciente: Nome,
    pub procedimento: Nome,
    /// Vazio é particular.
    pub convenio: Option<Nome>,
    valor: i64,
    desconto: i64,
    desconto_nome: Option<String>,
    taxa: i64,
    situacao: String,
    pub entrou: bool,
    /// Entrou, mas conta em outro mês.
    conta_em: Option<Mes>,
    explicacao: Option<String>,
    pub base: i64,
    pub regra: Option<RegraUsada>,
    pub repasse: i64,
    pub retido: i64,
    conta: String,
    versao: i32,
}

#[derive(Deserialize)]
struct RegraComNome {
    #[serde(flatten)]
    regra: Regra,
    procedimento: Option<String>,
    convenio: Option<String>,
}

fn nome_da_regra(r: &RegraComNome) -> String {
    match (&r.procedimento, &r.convenio) {
        (Some(p), Some(c)) => format!("{p}, {c}"),
        (Some(p), None) if r.regra.particular => format!("{p}, particular"),
        (Some(p), None) => p.clone(),
        (None, Some(c)) => format!("Tudo do {c}"),
        (None, None) if r.regra.particular => "Tudo que for particular".into(),
        (None, None) => "Todo o resto".into(),
    }
}

macro_rules! nomes {
    () => {
        " jsonb_build_object('id', c.id, 'nome', coalesce(c.nome_social, c.nome)) as paciente, \
          jsonb_build_object('id', d.id, 'nome', d.nome) as procedimento, \
          case when v.id is not null then jsonb_build_object('id', v.id, 'nome', v.nome) end as convenio, \
          p.desconto_nome, p.explicacao, p.versao "
    };
}
macro_rules! junta {
    () => {
        " join pacientes c on c.id = p.paciente_id join procedimentos d on d.id = p.procedimento_id \
          left join convenios v on v.id = p.convenio_id "
    };
}

/// As linhas de uma pessoa no mês, com o que é preciso para escrever a conta de cada uma.
pub struct Lidas {
    linhas: Vec<LinhaLida>,
    regras: Vec<Regra>,
    nomes: HashMap<Uuid, String>,
}

impl Lidas {
    pub fn prontas(self, mes: Mes) -> Vec<LinhaPronta> {
        let Self { linhas, regras, nomes } = self;
        linhas.into_iter().filter_map(|l| pronta(l, &regras, &nomes, mes)).collect()
    }
}

/// Quem pode ver o repasse desta pessoa: ela mesma e quem cuida do caixa.
pub async fn entra(app: &App, s: &Sessao, profissional: Uuid) -> Resposta<()> {
    if s.profissional != Some(profissional) {
        s.exige(Permissao::VerFinanceiro)?;
    }
    app.exige_modulo(s, "repasses").await
}

/// Traz no máximo `limite` linhas depois do cursor.
pub async fn le_linhas(
    tx: &mut Tx,
    id: Uuid,
    mes: Mes,
    cursor: Option<Uuid>,
    limite: i64,
) -> Resposta<Lidas> {
    let (fechado, regras): (bool, Jsonb<Vec<RegraComNome>>) = sqlx::query_as(
        "select exists (select 1 from repasse_fechamentos f where f.mes = $2 and f.reaberto_em is null), \
            (select coalesce(jsonb_agg(to_jsonb(r)), '[]') from ( \
               select r.id, r.profissional_id, r.procedimento_id, r.convenio_id, r.particular, r.tipo, r.valor, r.de, \
                 r.ate, d.nome as procedimento, v.nome as convenio \
               from repasse_regras r left join procedimentos d on d.id = r.procedimento_id \
               left join convenios v on v.id = r.convenio_id where r.profissional_id = $1) r) \
         from profissionais where id = $1",
    )
    .bind(id)
    .bind(mes)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let sql = if fechado {
        concat!(
            "select l.producao_id as id, p.profissional_id, p.procedimento_id, p.convenio_id, l.dia, f.mes, \
               f.mes as mes_feito, true as feito_fechou, l.valor, l.desconto, l.taxa, l.situacao, p.parte_de is not null as em_parte, false as devolvida, l.regra_id, l.repasse, l.retido,",
            nomes!(),
            "from repasse_fechamentos f join repasse_linhas l on l.fechamento_id = f.id join producao p on p.id = l.producao_id",
            junta!(),
            "where f.mes = $1 and f.reaberto_em is null and f.profissional_id = $2 \
               and ($3::uuid is null or (l.dia, l.producao_id) > ( \
                    select x.dia, x.producao_id from repasse_linhas x where x.fechamento_id = f.id and x.producao_id = $3)) \
             order by l.dia, l.producao_id limit $4"
        )
    } else {
        concat!(
            "select p.id, p.profissional_id, p.procedimento_id, p.convenio_id, p.dia, p.mes, p.mes_feito, \
               p.valor, p.desconto, p.taxa, p.situacao, p.parte_de is not null as em_parte, p.devolvida_em is not null as devolvida, null::uuid as regra_id, null::bigint as repasse, \
               null::bigint as retido,",
            feito_fechou!(),
            ",",
            nomes!(),
            "from producao p",
            junta!(),
            "where",
            do_mes!(),
            "and p.profissional_id = $2 \
             and ($3::uuid is null or (p.dia, p.id) > (select x.dia, x.id from producao x where x.id = $3)) \
             order by p.dia, p.id limit $4"
        )
    };
    let lidas = sqlx::query_as::<_, LinhaLida>(sql)
        .bind(mes)
        .bind(id)
        .bind(cursor)
        .bind(limite)
        .fetch_all(&mut **tx)
        .await?;
    let nomes: HashMap<Uuid, String> = regras.0.iter().map(|r| (r.regra.id, nome_da_regra(r))).collect();
    Ok(Lidas { linhas: lidas, regras: regras.0.into_iter().map(|r| r.regra).collect(), nomes })
}

pub async fn linhas(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Pagina>,
) -> Resposta<Json<Lista<LinhaPronta>>> {
    entra(&app, &s, id).await?;
    let mut tx = app.tx(&s).await?;
    let mut lidas = le_linhas(&mut tx, id, q.mes, q.cursor, i64::from(PAGINA) + 1).await?;
    tx.commit().await?;
    // Corta antes de tirar o que é de outro mês: o cursor anda pelas linhas lidas, e nenhuma página se perde.
    let Lista { itens, cursor } = Lista::corta(lidas.linhas, PAGINA.into(), |l: &LinhaLida| l.linha.id);
    lidas.linhas = itens;
    Ok(Json(Lista { itens: lidas.prontas(q.mes), cursor }))
}

/// O mês de uma pessoa só, aberto ou fechado.
pub async fn de_um(tx: &mut Tx, s: &Sessao, mes: Mes, id: Uuid) -> Resposta<(Item, Option<Fechado>)> {
    let mesa = mesa(tx, s, mes, Some(id)).await?;
    let (mut itens, fechado) = if mesa.esta_fechado {
        let g = guardado(mesa, mes, true);
        (g.itens, g.fechado)
    } else {
        let linhas = linhas_do_mes(tx, mes, Some(id)).await?;
        (calcula(mesa, linhas, mes, true).itens, None)
    };
    Ok((itens.pop().ok_or(Erro::NaoEncontrado)?, fechado))
}

/// Vazio quando a linha é de valor fixo e pertence a outro mês.
fn pronta(l: LinhaLida, regras: &[Regra], nomes: &HashMap<Uuid, String>, mes: Mes) -> Option<LinhaPronta> {
    let linha = l.linha;
    let regra = match l.regra_id {
        Some(id) => regras.iter().find(|r| r.id == id),
        None => acha(regras, &linha),
    };
    if !linha.cabe(regra, mes) {
        return None;
    }
    let mut p = parte(&linha, regra, mes);
    // No mês fechado valem os números guardados, não a conta refeita.
    p.repasse = l.repasse.unwrap_or(p.repasse);
    p.retido = l.retido.unwrap_or(p.retido);
    let entrou = linha.entrou(mes);
    let fixa = regra.is_some_and(Regra::fixa);
    Some(LinhaPronta {
        id: linha.id,
        dia: linha.dia,
        paciente: l.paciente.0,
        procedimento: l.procedimento.0,
        convenio: l.convenio.map(|c| c.0),
        valor: linha.valor,
        desconto: linha.desconto,
        desconto_nome: l.desconto_nome,
        taxa: linha.taxa,
        entrou,
        conta_em: (linha.situacao == "recebido" && !entrou && !fixa).then_some(linha.mes),
        situacao: linha.situacao,
        explicacao: l.explicacao,
        base: p.base,
        regra: regra.map(|r| RegraUsada {
            id: r.id,
            nome: nomes.get(&r.id).cloned().unwrap_or_default(),
            palavras: r.em_palavras(),
            tipo: r.tipo.clone(),
            valor: r.valor,
            de: r.de,
        }),
        repasse: p.repasse,
        retido: p.retido,
        conta: if fixa && linha.em_parte {
            "Outra parcela do mesmo atendimento: o valor fixo já contou na primeira.".into()
        } else {
            em_palavras(linha.valor, linha.desconto + linha.taxa, regra, entrou)
        },
        versao: l.versao,
    })
}

#[derive(Deserialize)]
pub struct Fechar {
    mes: Mes,
    pin: String,
    /// O `total` que a tela mostrou.
    conferido: i64,
}

fn total_mudou() -> Erro {
    Erro::conflito("total_mudou", "O total mudou desde que a tela abriu. Confira os números antes de fechar.")
}

pub async fn fecha(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(f): Corpo<Fechar>,
) -> Resposta<Json<Repasses>> {
    s.exige(Permissao::EditarFinanceiro)?;
    app.exige_modulo(&s, "repasses").await?;
    app.exige_pin(&s, &f.pin).await?;
    let mut tx = app.tx(&s).await?;
    // Daqui até o fim, ninguém confirma pagamento ligado a atendimento, muda regra ou lança ajuste nesta clínica.
    sqlx::query("select fila_do_repasse($1)").bind(s.clinica.id).execute(&mut *tx).await?;
    let mut mesa = mesa(&mut tx, &s, f.mes, None).await?;
    if mesa.esta_fechado {
        // Dois cliques: o segundo recebe o mês que o primeiro fechou.
        tx.commit().await?;
        let r = guardado(mesa, f.mes, false);
        return if r.total == f.conferido {
            Ok(Json(r))
        } else {
            Err(Erro::conflito("mes_fechado", "Este mês já foi fechado com outro total."))
        };
    }
    let hoje = mesa.hoje;
    let reabertos = std::mem::take(&mut mesa.reabertos.0);
    if f.mes > Mes::de(hoje.0) {
        return Err(Erro::invalido("mes_invalido", "Este mês ainda não começou."));
    }
    let linhas = linhas_do_mes(&mut tx, f.mes, None).await?;
    let Mes_ { itens, contas } = calcula(mesa, linhas, f.mes, false);
    if itens.iter().any(|i| !i.sem_regra.is_empty()) {
        return Err(Erro::conflito(
            "sem_regra",
            "Há atendimento sem regra de repasse. Crie a regra antes de fechar.",
        ));
    }
    if itens.is_empty() {
        return Err(Erro::conflito("nada_a_fechar", "Não há atendimento nem ajuste neste mês."));
    }
    let total = soma(&itens);
    if total != f.conferido {
        return Err(total_mudou());
    }
    let (em, id) = guarda(&mut tx, &s, f.mes, hoje, &itens, &contas).await.map_err(traduz)?;
    let fora = fora_da_conta::acha(&mut tx, &s, f.mes).await?;
    tx.commit().await?;
    Ok(Json(Repasses {
        mes: f.mes,
        fechado: Some(Fechado { id, em, por: s.nome.clone() }),
        total,
        itens,
        reabertos,
        fora_da_conta: fora,
    }))
}

/// Grava o fechamento, cada linha como estava, e a saída prevista de cada pessoa no caixa. Acontece uma vez por
/// mês, então são comandos simples em vez de um só.
async fn guarda(
    tx: &mut Tx,
    s: &Sessao,
    mes: Mes,
    hoje: Dia,
    itens: &[Item],
    contas: &[Conta],
) -> Resposta<(Hora, Uuid)> {
    let mut por_pessoa: BTreeMap<Uuid, Vec<&Conta>> = BTreeMap::new();
    for c in contas {
        por_pessoa.entry(c.linha.profissional_id).or_default().push(c);
    }
    let vence = hoje.max(mes.ultimo());
    let (mut fechamentos, mut linhas, mut saidas, mut dividas) = (vec![], vec![], vec![], vec![]);
    let (mut pagas, mut de_qual, mut fixas) = (vec![], vec![], vec![]);
    for i in itens {
        let id = novo_id();
        let dela: Vec<Value> = por_pessoa
            .remove(&i.profissional.id)
            .unwrap_or_default()
            .into_iter()
            .map(|c| {
                // Percentual que ainda não entrou fica de fora: vai contar no mês do dinheiro.
                if c.fixa || c.linha.entrou(mes) {
                    pagas.push(c.linha.id);
                    de_qual.push(id);
                    fixas.push(c.fixa);
                }
                // Pago depois do fim do mês: para este mês, ainda não tinha entrado.
                let situacao = match c.linha.situacao.as_str() {
                    "recebido" if !c.linha.entrou(mes) => "aguarda",
                    outra => outra,
                };
                json!({ "fechamento_id": id, "producao_id": c.linha.id, "dia": c.linha.dia, "situacao": situacao,
                    "valor": c.linha.valor, "desconto": c.linha.desconto, "taxa": c.linha.taxa, "regra_id": c.regra,
                    "repasse": c.parte.repasse, "retido": c.parte.retido })
            })
            .collect();
        let resumo = json!(Guardado { resumo: i.resumo.clone(), ajustes: i.ajustes.clone() });
        let prova =
            json!({ "mes": mes, "profissional_id": i.profissional.id, "resumo": resumo, "linhas": dela });
        let hash = Sha256::digest(nucleo::ordem::ordenado(&prova).as_bytes());
        let hash: String = hash.iter().map(|b| format!("{b:02x}")).collect();
        let valor = i.resumo.a_receber;
        fechamentos
            .push(json!({ "id": id, "profissional_id": i.profissional.id, "total": valor, "resumo": resumo,
            "hash": hash }));
        linhas.extend(dela);
        if valor > 0 {
            saidas.push(json!({ "id": id_da_parcela(id, 0), "valor": valor, "repasse_de": id,
                "descricao": format!("Repasse de {}, {}", mes.nome(), i.profissional.curto) }));
        } else if valor < 0 {
            dividas.push(
                json!({ "id": id_da_parcela(id, 0), "fechamento_id": id, "profissional_id": i.profissional.id, "valor": valor,
                "motivo": format!("Saldo de {} que ficou para descontar", mes.nome()) }),
            );
        }
    }
    let feito: (Hora, Uuid) = sqlx::query_as(
        "with f as (insert into repasse_fechamentos (clinica_id, id, profissional_id, mes, total, resumo, resumo_hash, \
                      fechado_por) \
                    select $1, x.id, x.profissional_id, $3, x.total, x.resumo, decode(x.hash, 'hex'), $2 \
                    from jsonb_to_recordset($4) x(id uuid, profissional_id uuid, total bigint, resumo jsonb, hash text) \
                    returning id, profissional_id, total), \
              h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    select $1, id_em_ordem(), $2, 'fechou', 'repasse', f.id, \
                      jsonb_build_object('mes', $3::date, 'profissional_id', f.profissional_id, 'total', f.total) from f) \
         select now(), a.id from (select f.id, avisa('repasse', f.id, 1) from f) a limit 1",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(mes)
    .bind(Value::from(fechamentos))
    .fetch_one(&mut **tx)
    .await?;
    sqlx::query(
        "insert into repasse_linhas (clinica_id, fechamento_id, producao_id, dia, situacao, valor, desconto, taxa, \
            regra_id, repasse, retido) \
         select $1, x.fechamento_id, x.producao_id, x.dia, x.situacao, x.valor, x.desconto, x.taxa, x.regra_id, \
            x.repasse, x.retido \
         from jsonb_to_recordset($2) x(fechamento_id uuid, producao_id uuid, dia date, situacao text, valor bigint, \
            desconto bigint, taxa bigint, regra_id uuid, repasse bigint, retido bigint)",
    )
    .bind(s.clinica.id)
    .bind(Value::from(linhas))
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "update producao p set fechamento_id = x.fechamento_id, repasse_fixo = x.fixo, versao = p.versao + 1 \
         from unnest($1::uuid[], $2::uuid[], $3::boolean[]) x(id, fechamento_id, fixo) where p.id = x.id",
    )
    // Os pares vão prontos: juntar com a tabela recém-escrita, ainda sem estatística, levava segundos.
    .bind(pagas)
    .bind(de_qual)
    .bind(fixas)
    .execute(&mut **tx)
    .await?;
    if !saidas.is_empty() {
        escrita(
            concat!(
                "with m as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, \
                              criado_por, repasse_de) \
                            select $1, x.id, 'saida', x.descricao, 'repasses', x.valor, $3, $3, $2, x.repasse_de \
                            from jsonb_to_recordset($4) x(id uuid, descricao text, valor bigint, repasse_de uuid) \
                            returning id, versao, jsonb_build_object('tipo', tipo, 'valor', valor, 'vence_em', vence_em) \
                              as detalhe)",
                com_historico!("lancou", "caixa")
            ),
            s,
        )
        .bind(vence)
        .bind(Value::from(saidas))
        .fetch_all(&mut **tx)
        .await?;
    }
    if !dividas.is_empty() {
        escrita(
            concat!(
                "with m as (insert into repasse_ajustes (clinica_id, id, profissional_id, mes, valor, motivo, criado_por, fechamento_id) \
                            select $1, x.id, x.profissional_id, mes_aberto($1, $3), x.valor, x.motivo, $2, x.fechamento_id \
                            from jsonb_to_recordset($4) x(id uuid, profissional_id uuid, valor bigint, motivo text, fechamento_id uuid) \
                            returning id, 1 as versao, jsonb_build_object('profissional_id', profissional_id, 'mes', mes, \
                              'valor', valor, 'motivo', motivo) as detalhe)",
                com_historico!("ajustou", "repasse")
            ),
            s,
        )
        .bind(mes)
        .bind(Value::from(dividas))
        .fetch_all(&mut **tx)
        .await?;
    }
    Ok(feito)
}

#[derive(Deserialize)]
pub struct Reabrir {
    mes: Mes,
    pin: String,
    motivo: Option<String>,
}

/// Abre de novo um mês fechado. O fechamento fica guardado como estava; a saída prevista de cada pessoa sai do
/// caixa. O que já foi pago não se reabre por baixo: primeiro o pagamento volta atrás.
pub async fn reabre(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(r): Corpo<Reabrir>,
) -> Resposta<Json<Repasses>> {
    s.exige(Permissao::EditarFinanceiro)?;
    app.exige_modulo(&s, "repasses").await?;
    let porque = motivo(r.motivo)?;
    app.exige_pin(&s, &r.pin).await?;
    let mut tx = app.tx(&s).await?;
    sqlx::query("select fila_do_repasse($1)").bind(s.clinica.id).execute(&mut *tx).await?;
    let (ids, pagos, dividas): (Vec<Uuid>, Option<String>, Option<String>) = sqlx::query_as(
        "select coalesce(array_agg(f.id order by f.id), '{}'), \
            string_agg(d.curto, ', ' order by d.curto) filter (where exists ( \
              select 1 from lancamentos l where l.repasse_de = f.id and l.situacao = 'confirmado')), \
            string_agg(d.curto, ', ' order by d.curto) filter (where exists ( \
              select 1 from repasse_ajustes a join repasse_fechamentos g on g.mes = a.mes and g.reaberto_em is null \
              where a.fechamento_id = f.id and a.desfeito_em is null)) \
         from repasse_fechamentos f join profissionais d on d.id = f.profissional_id where f.mes = $1 and f.reaberto_em is null",
    )
    .bind(r.mes)
    .fetch_one(&mut *tx)
    .await?;
    if ids.is_empty() {
        return Err(Erro::conflito("mes_aberto", format!("O repasse de {} está aberto.", r.mes.nome())));
    }
    if let Some(quem) = pagos {
        return Err(Erro::conflito(
            "repasse_pago",
            format!(
                "O repasse de {quem} já foi pago. Volte a confirmação desse pagamento no caixa, ou lance um ajuste no mês seguinte."
            ),
        ));
    }
    if let Some(quem) = dividas {
        return Err(Erro::conflito(
            "mes_seguinte_fechado",
            format!("O saldo de {quem} já foi descontado num mês fechado depois deste. Reabra aquele antes."),
        ));
    }
    corrige::libera(&mut tx).await?;
    escrita(
        concat!(
            "with f as (update repasse_fechamentos set reaberto_em = now(), reaberto_por = $2, reaberto_motivo = $4 \
                        where id = any($3) returning id, mes, total), \
                  p as (update producao p set fechamento_id = null, repasse_fixo = false, versao = p.versao + 1 \
                        where p.fechamento_id = any($3)), \
                  c as (update lancamentos l set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $2, \
                          cancelado_motivo = 'Mês reaberto: ' || $4, versao = l.versao + 1 \
                        where l.repasse_de = any($3) and l.situacao = 'previsto'), \
                  a as (update repasse_ajustes a set desfeito_em = now(), desfeito_por = $2 \
                        where a.fechamento_id = any($3) and a.desfeito_em is null), \
                  m as (select ($3::uuid[])[1] as id, 2 as versao, jsonb_build_object('mes', min(mes), 'total', sum(total), \
                          'motivo', $4::text) as detalhe from f)",
            com_historico!("reabriu", "repasse")
        ),
        &s,
    )
    .bind(&ids)
    .bind(&porque)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    producao::reabriu(&mut tx, &s, &ids, &format!("Mês reaberto: {porque}")).await?;
    let mut mesa = mesa(&mut tx, &s, r.mes, None).await?;
    let linhas = linhas_do_mes(&mut tx, r.mes, None).await?;
    let reabertos = std::mem::take(&mut mesa.reabertos.0);
    let mut itens = calcula(mesa, linhas, r.mes, false).itens;
    da_nome(&mut tx, &mut itens).await?;
    let fora = fora_da_conta::acha(&mut tx, &s, r.mes).await?;
    tx.commit().await?;
    Ok(Json(Repasses {
        mes: r.mes,
        fechado: None,
        total: soma(&itens),
        itens,
        reabertos,
        fora_da_conta: fora,
    }))
}
