//! Estoque por lote. O servidor diz de onde sai; o saldo quem soma é o banco, e ele não deixa ficar negativo.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, types::Json as Jsonb};
use time::Date;
use uuid::Uuid;

use crate::{
    previsao::{self, Previsao, preve},
    tipos::{Dia, Hora, Lista, exige_texto, sem_saldo, texto, traduz},
};

const PAGINA: usize = 50;
const MAXIMO: i64 = 1_000_000;
/// Duas pessoas no mesmo lote: quem perde a vez olha de novo e tira do que sobrou.
const TENTATIVAS: usize = 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lote {
    id: Uuid,
    lote: String,
    vence_em: Option<Dia>,
    saldo: i64,
    #[serde(default)]
    vencido: bool,
}

/// Vem do banco como linha ou, no painel, dentro do JSON de uma consulta só.
#[derive(FromRow, Deserialize)]
pub struct Linha {
    id: Uuid,
    nome: String,
    unidade: String,
    unidades: String,
    passo: i32,
    entrega_dias: i16,
    ativo: bool,
    versao: i32,
    hoje: Dia,
    usado: i64,
    dias: i32,
    #[sqlx(json)]
    lotes: Vec<Lote>,
}

#[derive(Serialize)]
pub struct Item {
    pub id: Uuid,
    pub nome: String,
    pub unidade: String,
    pub unidades: String,
    passo: i32,
    pub entrega_dias: i16,
    ativo: bool,
    lotes: Vec<Lote>,
    #[serde(flatten)]
    pub previsao: Previsao,
    versao: i32,
}

impl From<Linha> for Item {
    fn from(l: Linha) -> Self {
        let mut lotes = l.lotes;
        lotes.retain(|x| x.saldo > 0);
        let conta: Vec<_> = lotes
            .iter()
            .map(|x| previsao::Lote { id: x.id, vence_em: x.vence_em.map(|d| d.0), saldo: x.saldo })
            .collect();
        for x in &mut lotes {
            x.vencido = x.vence_em.is_some_and(|v| v < l.hoje);
        }
        Self {
            previsao: preve(l.hoje.0, &conta, l.usado, l.dias.into(), l.entrega_dias.into()),
            id: l.id,
            nome: l.nome,
            unidade: l.unidade,
            unidades: l.unidades,
            passo: l.passo,
            entrega_dias: l.entrega_dias,
            ativo: l.ativo,
            lotes,
            versao: l.versao,
        }
    }
}

/// Item com lotes e uso de 30 dias. `$1` é o fuso. O que muda é o filtro.
macro_rules! itens {
    ($filtro:literal) => {
        concat!(
            "select i.id, i.nome, i.unidade, i.unidades, i.passo, i.entrega_dias, i.ativo, i.versao, d.hoje, \
                    coalesce(u.usado, 0) as usado, \
                    least(30, d.hoje - (i.criado_em at time zone $1)::date) as dias, \
                    coalesce(l.lotes, '[]') as lotes \
             from (select (now() at time zone $1)::date as hoje) d cross join estoque_itens i \
             left join (select item_id, -sum(quantidade) as usado from estoque_movimentos \
                        where tipo = 'uso' and quando > now() - interval '30 days' group by item_id) u \
               on u.item_id = i.id \
             left join (select item_id, jsonb_agg(jsonb_build_object('id', id, 'lote', lote, 'vence_em', vence_em, \
                               'saldo', saldo) order by vence_em nulls last, criado_em, id) as lotes \
                        from estoque_lotes where saldo > 0 group by item_id) l \
               on l.item_id = i.id ",
            $filtro
        )
    };
}
pub(crate) use itens;

pub async fn le_todos(tx: &mut Tx, fuso: &str) -> Resposta<Vec<Item>> {
    let l: Vec<Linha> = sqlx::query_as(itens!("order by i.ativo desc, sem_acento(i.nome), i.id limit 500"))
        .bind(fuso)
        .fetch_all(&mut **tx)
        .await?;
    Ok(l.into_iter().map(Item::from).collect())
}

async fn entra(app: &App, s: &Sessao) -> Resposta<()> {
    app.exige_modulo(s, "estoque").await
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Lista<Item>>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let itens = le_todos(&mut tx, &s.clinica.fuso).await?;
    tx.commit().await?;
    Ok(Json(Lista { itens, cursor: None }))
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    nome: String,
    unidade: String,
    unidades: String,
    passo: Option<i32>,
    entrega_dias: Option<i16>,
}

fn confere(passo: i32, entrega: i16) -> Resposta<()> {
    if !(1..=100_000).contains(&passo) || !(0..=180).contains(&entrega) {
        return Err(Erro::invalido("fora_do_limite", "Confira o passo da contagem e o prazo de entrega."));
    }
    Ok(())
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Item>)> {
    s.exige(Permissao::GerenciarEquipe)?;
    entra(&app, &s).await?;
    let nome = exige_texto(c.nome, 2, 120, "Nome")?;
    let unidade = exige_texto(c.unidade, 1, 40, "Unidade")?;
    let unidades = exige_texto(c.unidades, 1, 40, "Plural da unidade")?;
    let (passo, entrega) = (c.passo.unwrap_or(1), c.entrega_dias.unwrap_or(7));
    confere(passo, entrega)?;
    let id = c.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let novo = sqlx::query_scalar::<_, i32>(
        "with i as (insert into estoque_itens (clinica_id, id, nome, unidade, unidades, passo, entrega_dias) \
                    values ($1, $2, $3, $4, $5, $6, $7) on conflict (clinica_id, id) do nothing returning id), \
              h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    select $1, id_em_ordem(), $8, 'criou', 'estoque', i.id, jsonb_build_object('nome', $3::text) from i) \
         select avisa('estoque', i.id, 1) from i",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&nome)
    .bind(&unidade)
    .bind(&unidades)
    .bind(passo)
    .bind(entrega)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let item = um(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    if novo.is_none() && item.nome != nome {
        return Err(Erro::conflito("id_repetido", "Este cadastro já foi usado para outro item."));
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(item)))
}

async fn um(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Option<Item>> {
    let l: Option<Linha> = sqlx::query_as(itens!("where i.id = $2"))
        .bind(&s.clinica.fuso)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(l.map(Item::from))
}

#[derive(Deserialize)]
pub struct Mudar {
    versao: i32,
    nome: Option<String>,
    unidade: Option<String>,
    unidades: Option<String>,
    passo: Option<i32>,
    entrega_dias: Option<i16>,
    ativo: Option<bool>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Mudar>,
) -> Resposta<Json<Item>> {
    s.exige(Permissao::GerenciarEquipe)?;
    entra(&app, &s).await?;
    confere(c.passo.unwrap_or(1), c.entrega_dias.unwrap_or(0))?;
    let nome = c.nome.map(|n| exige_texto(n, 2, 120, "Nome")).transpose()?;
    let unidade = c.unidade.map(|n| exige_texto(n, 1, 40, "Unidade")).transpose()?;
    let unidades = c.unidades.map(|n| exige_texto(n, 1, 40, "Plural da unidade")).transpose()?;
    let mut tx = app.tx(&s).await?;
    let mudou = sqlx::query(
        "with i as (update estoque_itens set nome = coalesce($3, nome), unidade = coalesce($4, unidade), \
                      unidades = coalesce($5, unidades), passo = coalesce($6, passo), \
                      entrega_dias = coalesce($7, entrega_dias), ativo = coalesce($8, ativo), versao = versao + 1 \
                    where id = $1 and versao = $2 returning id, versao, ativo), \
              h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    select clinica_atual(), id_em_ordem(), $9, 'mudou', 'estoque', id, \
                           jsonb_build_object('ativo', ativo, 'versao', versao) from i) \
         select avisa('estoque', id, versao) from i",
    )
    .bind(id)
    .bind(c.versao)
    .bind(nome)
    .bind(unidade)
    .bind(unidades)
    .bind(c.passo)
    .bind(c.entrega_dias)
    .bind(c.ativo)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let item = um(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    if mudou.is_none() {
        return Err(Erro::VersaoAntiga);
    }
    tx.commit().await?;
    Ok(Json(item))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    Entrada,
    Uso,
    Perda,
    Contagem,
}

impl Tipo {
    fn nome(self) -> &'static str {
        match self {
            Self::Entrada => "entrada",
            Self::Uso => "uso",
            Self::Perda => "perda",
            Self::Contagem => "contagem",
        }
    }
}

#[derive(Deserialize)]
pub struct Mover {
    id: Option<Uuid>,
    item_id: Uuid,
    tipo: Tipo,
    /// Na contagem é quanto existe de verdade. Nos outros, quanto entrou ou saiu.
    quantidade: i64,
    lote: Option<String>,
    vence_em: Option<Dia>,
    destino: Option<String>,
    motivo: Option<String>,
}

/// O que gravar: lote e quantidade com sinal. O lote novo vem separado.
#[derive(Debug, Default, PartialEq, Eq)]
struct Plano {
    novo: Option<Uuid>,
    linhas: Vec<(Uuid, i64)>,
}

/// Tira `falta` dos lotes, na ordem em que vieram.
fn tira<'a>(lotes: impl Iterator<Item = &'a Lote>, mut falta: i64) -> Resposta<Vec<(Uuid, i64)>> {
    let mut linhas = vec![];
    for l in lotes {
        let sai = falta.min(l.saldo);
        if sai > 0 {
            linhas.push((l.id, -sai));
            falta -= sai;
        }
    }
    if falta == 0 { Ok(linhas) } else { Err(sem_saldo()) }
}

/// Decide de qual lote sai ou entra. `lotes` na ordem de vencimento, e `escolhido` é o que a pessoa apontou.
fn planeja(m: &Mover, lote: Option<&str>, hoje: Date, lotes: &[Lote]) -> Resposta<Plano> {
    let vale = |l: &&Lote| l.vence_em.is_none_or(|v| v.0 >= hoje);
    let escolhido = lote.map(|n| lotes.iter().find(|l| l.lote == n));
    let sem_lote = || Erro::invalido("lote_desconhecido", "Este lote não está no estoque.");
    let entra = |q: i64| -> Resposta<Plano> {
        let velho = m.vence_em.is_some_and(|v| v.0 < hoje);
        match escolhido.flatten() {
            Some(l) if m.vence_em.is_some() && m.vence_em != l.vence_em => Err(Erro::conflito(
                "lote_com_outra_validade",
                "Este lote já está no estoque com outra validade. Confira a embalagem.",
            )),
            Some(l) => Ok(Plano { novo: None, linhas: vec![(l.id, q)] }),
            None if velho => Err(Erro::invalido("lote_vencido", "Este lote já venceu. Confira a validade.")),
            None => {
                let id = novo_id();
                Ok(Plano { novo: Some(id), linhas: vec![(id, q)] })
            }
        }
    };
    match m.tipo {
        Tipo::Entrada => entra(m.quantidade),
        Tipo::Uso => {
            let linhas = match escolhido {
                None => tira(lotes.iter().filter(vale), m.quantidade)?,
                Some(l) => {
                    let l = l.ok_or_else(sem_lote)?;
                    if !vale(&l) {
                        return Err(Erro::conflito("lote_vencido", "Este lote venceu e não pode ser usado."));
                    }
                    tira(std::iter::once(l), m.quantidade)?
                }
            };
            Ok(Plano { novo: None, linhas })
        }
        // Quem joga fora joga primeiro o que já venceu: é a ordem em que os lotes chegam.
        Tipo::Perda => {
            let linhas = match escolhido {
                None => tira(lotes.iter(), m.quantidade)?,
                Some(l) => tira(std::iter::once(l.ok_or_else(sem_lote)?), m.quantidade)?,
            };
            Ok(Plano { novo: None, linhas })
        }
        Tipo::Contagem => {
            let conta: Vec<&Lote> = match escolhido {
                Some(l) => vec![l.ok_or_else(sem_lote)?],
                None => lotes.iter().filter(vale).collect(),
            };
            let muda = m.quantidade - conta.iter().map(|l| l.saldo).sum::<i64>();
            let linhas = match muda {
                0 => vec![],
                1.. => {
                    // Apareceu a mais: vai para o lote que vence por último, que é o menos usado até aqui.
                    let l = conta.last().ok_or_else(|| {
                        Erro::invalido("falta_lote", "Não há lote aberto. Registre a entrada com o lote.")
                    })?;
                    vec![(l.id, muda)]
                }
                _ => tira(conta.into_iter(), -muda)?,
            };
            Ok(Plano { novo: None, linhas })
        }
    }
}

#[derive(FromRow)]
struct ParaMover {
    #[sqlx(flatten)]
    linha: Linha,
    /// Também o lote apontado, mesmo zerado.
    apontado: Option<Jsonb<Lote>>,
    repetido: bool,
}

#[derive(Serialize)]
pub struct Movido {
    #[serde(flatten)]
    item: Item,
    /// De quais lotes saiu ou em qual entrou, para a tela dizer.
    movimentos: Vec<Parte>,
}

#[derive(Serialize)]
struct Parte {
    lote: String,
    quantidade: i64,
}

pub async fn move_(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(mut m): Corpo<Mover>,
) -> Resposta<(StatusCode, Json<Movido>)> {
    entra(&app, &s).await?;
    let minimo = i64::from(m.tipo != Tipo::Contagem);
    if !(minimo..=MAXIMO).contains(&m.quantidade) {
        return Err(Erro::invalido("quantidade_invalida", "Confira a quantidade."));
    }
    let destino = texto(m.destino.take(), 120, "Destino")?;
    let motivo = texto(m.motivo.take(), 200, "Motivo")?;
    if matches!(m.tipo, Tipo::Perda | Tipo::Contagem) && motivo.as_ref().is_none_or(|t| t.chars().count() < 3)
    {
        return Err(Erro::invalido("falta_motivo", "Diga o motivo."));
    }
    let lote = texto(m.lote.take(), 60, "Lote")?
        .or_else(|| (m.tipo == Tipo::Entrada).then(|| "Sem lote".to_owned()));
    let pedido = m.id.unwrap_or_else(novo_id);
    let mut tentativa = 1;
    loop {
        match tenta(&app, &s, &m, lote.as_deref(), destino.as_deref(), motivo.as_deref(), pedido).await {
            // Alguém mexeu no mesmo lote entre a leitura e a escrita. Nada ficou gravado.
            Err(e) if e.regra().is_some() && tentativa < TENTATIVAS => tentativa += 1,
            r => return r.map(|m| (StatusCode::CREATED, Json(m))).map_err(traduz),
        }
    }
}

async fn tenta(
    app: &App,
    s: &Sessao,
    m: &Mover,
    lote: Option<&str>,
    destino: Option<&str>,
    motivo: Option<&str>,
    pedido: Uuid,
) -> Resposta<Movido> {
    let mut tx = app.tx(s).await?;
    let ParaMover { mut linha, apontado, repetido } = sqlx::query_as(concat!(
        "select x.*, (select jsonb_build_object('id', id, 'lote', lote, 'vence_em', vence_em, 'saldo', saldo) \
                      from estoque_lotes where item_id = $2 and lote = $3 and saldo = 0) as apontado, \
                exists (select 1 from estoque_movimentos where pedido = $4) as repetido from (",
        itens!("where i.id = $2"),
        ") x"
    ))
    .bind(&s.clinica.fuso)
    .bind(m.item_id)
    .bind(lote)
    .bind(pedido)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if repetido {
        // O envio anterior já valeu: devolve como está, sem contar de novo.
        tx.commit().await?;
        return Ok(Movido { item: linha.into(), movimentos: vec![] });
    }
    linha.lotes.extend(apontado.map(|l| l.0));
    let plano = planeja(m, lote, linha.hoje.0, &linha.lotes)?;
    if plano.linhas.is_empty() {
        tx.commit().await?;
        return Ok(Movido { item: linha.into(), movimentos: vec![] });
    }
    let (lotes, quantos): (Vec<Uuid>, Vec<i32>) =
        plano.linhas.iter().map(|(l, q)| (*l, i32::try_from(*q).unwrap_or(i32::MAX))).unzip();
    let ids: Vec<Uuid> = lotes.iter().map(|_| novo_id()).collect();
    // Entrada e uso já ficam no movimento, que ninguém apaga, e só dão nome ao passo. Perda e acerto entram também
    // no histórico geral.
    sqlx::query(
        "with l as (insert into estoque_lotes (clinica_id, id, item_id, lote, vence_em) \
                    select $1, $2, $3, $4, $5 where $2 is not null), \
              m as (insert into estoque_movimentos (clinica_id, id, item_id, lote_id, pedido, tipo, quantidade, \
                                                    destino, motivo, usuario_id) \
                    select $1, x.id, $3, x.lote, $6, $7, x.quantos, $8, $9, $10 \
                    from unnest($11::uuid[], $12::uuid[], $13::int[]) x(id, lote, quantos)), \
              h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    select $1, id_em_ordem(), $10, $7, 'estoque', $3, jsonb_build_object('pedido', $6::uuid) \
                    where $7 in ('perda','contagem')) \
         select avisa('estoque', $3, 0), nomeia_passo($7, 'estoque', $3)",
    )
    .bind(s.clinica.id)
    .bind(plano.novo)
    .bind(m.item_id)
    .bind(lote)
    .bind(m.vence_em)
    .bind(pedido)
    .bind(m.tipo.nome())
    .bind(destino)
    .bind(motivo)
    .bind(s.usuario)
    .bind(ids)
    .bind(lotes)
    .bind(quantos)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    // A mesma conta que o banco fez, sem voltar lá.
    if let Some(id) = plano.novo {
        let novo = Lote {
            id,
            lote: lote.unwrap_or_default().to_owned(),
            vence_em: m.vence_em,
            saldo: 0,
            vencido: false,
        };
        linha.lotes.push(novo);
    }
    let mut movimentos = vec![];
    for (id, q) in plano.linhas {
        if let Some(l) = linha.lotes.iter_mut().find(|l| l.id == id) {
            l.saldo += q;
            movimentos.push(Parte { lote: l.lote.clone(), quantidade: q });
        }
        if m.tipo == Tipo::Uso {
            linha.usado -= q;
        }
    }
    linha.lotes.sort_by_key(|l| (l.vence_em.is_none(), l.vence_em));
    Ok(Movido { item: linha.into(), movimentos })
}

#[derive(Serialize, FromRow)]
pub struct Movimento {
    id: Uuid,
    tipo: String,
    lote: String,
    quantidade: i32,
    destino: Option<String>,
    motivo: Option<String>,
    por: String,
    quando: Hora,
    /// Este movimento desfez aquele outro.
    desfaz: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct Pagina {
    cursor: Option<Uuid>,
}

pub async fn movimentos(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(p): Busca<Pagina>,
) -> Resposta<Json<Lista<Movimento>>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let existe: bool = sqlx::query_scalar("select exists (select 1 from estoque_itens where id = $1)")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if !existe {
        return Err(Erro::NaoEncontrado);
    }
    let l: Vec<Movimento> = sqlx::query_as(
        "select m.id, m.tipo, l.lote, m.quantidade, m.destino, m.motivo, u.nome as por, m.quando, m.desfaz \
         from (select * from estoque_movimentos where item_id = $1 and id < $2 order by id desc limit $3) m \
         join estoque_lotes l on l.clinica_id = m.clinica_id and l.id = m.lote_id \
         join usuarios u on u.clinica_id = m.clinica_id and u.id = m.usuario_id order by m.id desc",
    )
    .bind(id)
    .bind(p.cursor.unwrap_or(Uuid::max()))
    .bind(PAGINA as i64 + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(l, PAGINA, |m| m.id)))
}

#[cfg(test)]
mod testes {
    use time::macros::date;

    use super::*;

    const HOJE: Date = date!(2026 - 12 - 21);

    fn l(n: u128, lote: &str, vence: Option<Date>, saldo: i64) -> Lote {
        Lote { id: Uuid::from_u128(n), lote: lote.into(), vence_em: vence.map(Dia), saldo, vencido: false }
    }
    fn quer(tipo: Tipo, quantidade: i64) -> Mover {
        Mover {
            id: None,
            item_id: Uuid::nil(),
            tipo,
            quantidade,
            lote: None,
            vence_em: None,
            destino: None,
            motivo: None,
        }
    }
    fn codigo(r: &Resposta<Plano>) -> &'static str {
        match r {
            Err(Erro::Conflito { codigo, .. } | Erro::Invalido { codigo, .. }) => codigo,
            _ => "passou",
        }
    }

    #[test]
    fn sai_do_que_vence_primeiro_e_nunca_do_vencido() {
        let lotes = [
            l(1, "velho", Some(date!(2026 - 12 - 20)), 50),
            l(2, "a", Some(date!(2026 - 12 - 31)), 10),
            l(3, "b", Some(date!(2028 - 01 - 01)), 40),
        ];
        let p = planeja(&quer(Tipo::Uso, 15), None, HOJE, &lotes).unwrap();
        assert_eq!(p.linhas, [(lotes[1].id, -10), (lotes[2].id, -5)]);
        assert_eq!(codigo(&planeja(&quer(Tipo::Uso, 51), None, HOJE, &lotes)), "sem_saldo");
        assert_eq!(codigo(&planeja(&quer(Tipo::Uso, 1), Some("velho"), HOJE, &lotes)), "lote_vencido");
        assert_eq!(codigo(&planeja(&quer(Tipo::Uso, 1), Some("nada"), HOJE, &lotes)), "lote_desconhecido");
        // Jogar fora começa pelo vencido.
        let p = planeja(&quer(Tipo::Perda, 50), None, HOJE, &lotes).unwrap();
        assert_eq!(p.linhas, [(lotes[0].id, -50)]);
    }

    #[test]
    fn contagem_grava_so_a_diferenca() {
        let lotes = [l(1, "a", Some(date!(2027 - 01 - 01)), 10), l(2, "b", None, 40)];
        let conta = |n, lote| planeja(&quer(Tipo::Contagem, n), lote, HOJE, &lotes);
        assert_eq!(conta(50, None).unwrap().linhas, []);
        assert_eq!(conta(35, None).unwrap().linhas, [(lotes[0].id, -10), (lotes[1].id, -5)]);
        assert_eq!(conta(55, None).unwrap().linhas, [(lotes[1].id, 5)]);
        assert_eq!(conta(0, Some("a")).unwrap().linhas, [(lotes[0].id, -10)]);
        assert_eq!(codigo(&planeja(&quer(Tipo::Contagem, 5), None, HOJE, &[])), "falta_lote");
    }

    #[test]
    fn entrada_junta_no_mesmo_lote_e_recusa_validade_trocada() {
        let lotes = [l(1, "a", Some(date!(2027 - 01 - 01)), 10)];
        let entra = |vence, lote| {
            planeja(&Mover { vence_em: vence, ..quer(Tipo::Entrada, 5) }, Some(lote), HOJE, &lotes)
        };
        assert_eq!(entra(None, "a").unwrap().linhas, [(lotes[0].id, 5)]);
        assert!(entra(Some(Dia(date!(2027 - 06 - 01))), "b").unwrap().novo.is_some());
        assert_eq!(codigo(&entra(Some(Dia(date!(2027 - 06 - 01))), "a")), "lote_com_outra_validade");
        assert_eq!(codigo(&entra(Some(Dia(date!(2026 - 01 - 01))), "b")), "lote_vencido");
    }
}
