//! O financeiro a partir do que o banco escreveu. A linha chega por uma porta só (`chega`), se explica por regras
//! (`entende`), acha a conta do caixa que ela paga (`casa`) e só vira lançamento quando a pessoa fecha (`fecha`).
//! O que as regras acham não se guarda: é lido de novo a cada vez, e paciente cadastrado hoje já explica o Pix de ontem.
//! Guardado fica só o que a pessoa disse.

mod casa;
mod chega;
mod entende;
mod fecha;
pub mod maquininha;
mod quadro;

pub use casa::paga_por;
pub use chega::recebe;
pub(crate) use entende::{ENTRE_CONTAS, Mov, Repete, repetidas};
pub use fecha::{fecha, repete, responde};

use std::collections::{HashMap, HashSet};

use axum::{Json, extract::State};
use nucleo::{App, Permissao, Resposta, Sessao, auditoria, banco::Tx, erro::Busca, eventos, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{Date, Duration};
use uuid::Uuid;

use crate::{
    leitor::minusculo,
    tipos::{Dia, Mes},
};
use casa::{Conta, Linha, Par, casa};
use entende::{Gente, Sabe, entende, faltam};
use quadro::Cena;

/// Treze meses: o ano inteiro e o mesmo mês do ano passado.
const DIAS: i64 = 400;

/// O que a pessoa pode dizer que uma linha é. A tela tem a palavra de cada uma em `web/src/extrato/regra.ts`.
const ENTRA: [&str; 9] = [
    "atendimentos",
    "convenios",
    "orcamentos",
    "cartao",
    "rendimentos",
    "devolucoes",
    "emprestimos",
    "transferencia",
    "outros",
];
const SAI: [&str; 16] = [
    "equipe",
    "aluguel",
    "contas_da_casa",
    "material",
    "impostos",
    "sistemas",
    "servicos",
    "marketing",
    "tarifas",
    "fatura",
    "emprestimos",
    "retiradas",
    "repasses",
    "devolucoes",
    "transferencia",
    "outros",
];

pub(crate) async fn hoje(tx: &mut Tx, s: &Sessao) -> Resposta<Date> {
    Ok(sqlx::query_scalar("select (now() at time zone $1)::date")
        .bind(&s.clinica.fuso)
        .fetch_one(&mut **tx)
        .await?)
}

/// Uma de cada vez por clínica: dois arquivos juntos não podem contar a mesma linha.
async fn uma_por_vez(tx: &mut Tx, s: &Sessao) -> Resposta<()> {
    sqlx::query("select pg_advisory_xact_lock(hashtextextended('extrato ' || $1::text, 0))")
        .bind(s.clinica.id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn anota(tx: &mut Tx, s: &Sessao, acao: &'static str, id: Uuid, detalhe: Value) -> Resposta<()> {
    auditoria::registra(tx, s, acao, "extrato", Some(id), Some(detalhe)).await?;
    eventos::publica(tx, s.clinica.id, "extrato", id, 1).await
}

/// Tudo o que precisa estar na mesa para explicar as linhas.
struct Mesa {
    movs: Vec<Mov>,
    pares: HashMap<Uuid, Par>,
    escolhidas: HashMap<Uuid, Conta>,
    vendidos: HashSet<Mes>,
}

impl Mesa {
    fn cena(&self) -> Cena<'_> {
        Cena { movs: &self.movs, pares: &self.pares, escolhidas: &self.escolhidas, vendidos: &self.vendidos }
    }
}

/// As linhas do banco, já com o nome que as regras dão. Quem só quer isto não procura as contas do caixa.
async fn explicados(tx: &mut Tx, s: &Sessao, hoje: Date) -> Resposta<Vec<Mov>> {
    let mut movs: Vec<Mov> = sqlx::query_as(
        "select m.id, m.conta_id, m.dia, m.valor, m.texto, m.grupo, m.quem, m.forma, coalesce(f.categoria, m.categoria) as categoria, \
                case when coalesce(f.categoria, m.categoria) is null then 0 else 3 end::smallint as certeza, \
                case when f.movimento_id is not null then f.porque when m.categoria is not null then 'Você disse' end as porque, \
                null::uuid as par_id, coalesce(f.lancamento_id, m.lancamento_id) as lancamento_id, f.movimento_id is not null as fechado \
         from extrato_movimentos m left join extrato_fechadas f on f.movimento_id = m.id and f.vale \
         where m.vale and m.dia >= $1 order by m.dia, m.id",
    )
    .bind(hoje - Duration::days(DIAS))
    .fetch_all(&mut **tx)
    .await?;
    let sabe = o_que_se_sabe(tx, s, &movs).await?;
    entende(&mut movs, &sabe, hoje);
    Ok(movs)
}

async fn poe_a_mesa(tx: &mut Tx, s: &Sessao, hoje: Date) -> Resposta<Mesa> {
    let movs = explicados(tx, s, hoje).await?;
    let (pares, escolhidas) = contas_do_caixa(tx, &movs).await?;
    let vendas: Vec<(Mes, i64)> = sqlx::query_as(
        "select date_trunc('month', l.dia)::date, sum(l.valor)::bigint from lancamentos l \
         where l.tipo = 'entrada' and l.situacao = 'confirmado' and l.forma in ('credito','debito') and l.categoria <> 'cartao' \
           and l.dia >= $1 and not exists (select 1 from extrato_fechadas f where f.lancamento_id = l.id and f.vale) group by 1",
    )
    .bind(hoje - Duration::days(DIAS + 45))
    .fetch_all(&mut **tx)
    .await?;
    let vendidos = quadro::vendidos(&movs, &vendas.into_iter().collect());
    Ok(Mesa { movs, pares, escolhidas, vendidos })
}

async fn o_que_se_sabe(tx: &mut Tx, s: &Sessao, movs: &[Mov]) -> Resposta<Sabe> {
    let aprendidos: Vec<(String, String)> =
        sqlx::query_as("select grupo, categoria from extrato_aprendidos").fetch_all(&mut **tx).await?;
    // Só os pacientes que têm alguma palavra do extrato como nome, pelo mesmo índice da busca.
    let palavras: HashSet<String> = movs
        .iter()
        .filter(|m| !m.fechado && m.valor > 0)
        .flat_map(|m| minusculo(&m.texto).split([' ', '.', '-']).map(str::to_owned).collect::<Vec<_>>())
        .filter(|p| p.len() > 2 && !p.bytes().any(|b| b.is_ascii_digit()))
        .collect();
    let pacientes: Vec<String> = sqlx::query_scalar(
        "select distinct n from paciente_palavras w join pacientes p on p.id = w.paciente_id \
           left join animais a on a.paciente_id = p.id left join tutores t on t.id = a.tutor_id \
           cross join lateral (values (p.nome), (p.nome_social), (t.nome)) x(n) \
         where w.palavra = any($1) and p.junto_de is null and n is not null",
    )
    .bind(palavras.into_iter().collect::<Vec<_>>())
    .fetch_all(&mut **tx)
    .await?;
    let equipe: Vec<String> =
        sqlx::query_scalar("select nome from usuarios union select nome from profissionais")
            .fetch_all(&mut **tx)
            .await?;
    let convenios: Vec<String> =
        sqlx::query_scalar("select nome from convenios").fetch_all(&mut **tx).await?;
    let faturas: Vec<Uuid> =
        sqlx::query_scalar("select id from extrato_contas where cartao").fetch_all(&mut **tx).await?;
    // Dra. e Enf. não estão no nome que o banco escreve.
    let sem_titulo =
        |n: String| n.split_whitespace().filter(|p| !p.ends_with('.')).collect::<Vec<_>>().join(" ");
    Ok(Sabe {
        aprendidos: aprendidos.into_iter().collect(),
        pacientes: Gente::nova(pacientes),
        equipe: Gente::nova(equipe.into_iter().map(sem_titulo)),
        convenios,
        clinica: minusculo(&s.clinica.nome).split(' ').filter(|p| p.len() > 2).map(str::to_owned).collect(),
        faturas: faturas.into_iter().collect(),
    })
}

/// As contas do caixa que podem ser estas linhas, e as que a pessoa já apontou.
async fn contas_do_caixa(tx: &mut Tx, movs: &[Mov]) -> Resposta<(HashMap<Uuid, Par>, HashMap<Uuid, Conta>)> {
    let abertas: Vec<&Mov> =
        movs.iter().filter(|m| !m.fechado && m.categoria.as_deref() != Some(entende::ENTRE_CONTAS)).collect();
    let (Some(de), Some(ate)) = (abertas.iter().map(|m| m.dia).min(), abertas.iter().map(|m| m.dia).max())
    else {
        return Ok(Default::default());
    };
    let apontadas: Vec<Uuid> = abertas.iter().filter_map(|m| m.lancamento_id).collect();
    let mut valores: Vec<i64> = abertas.iter().map(|m| m.valor.abs()).collect();
    valores.sort_unstable();
    valores.dedup();
    let contas: Vec<Conta> = sqlx::query_as(
        "select l.id, l.descricao, coalesce(p.nome_social, p.nome, c.nome) as nome, \
             case when t.id is not null then t.nome when p.nome_social is not null then p.nome end as outro_nome, l.vence_em, l.dia, l.versao, \
             case l.tipo when 'saida' then -l.valor else l.valor end as valor, l.situacao = 'previsto' as espera, f.grupo \
         from lancamentos l left join pacientes p on p.id = l.paciente_id left join convenios c on c.id = l.convenio_id \
           left join extrato_fixas f on f.id = l.fixa_id \
           left join animais a on a.paciente_id = l.paciente_id left join tutores t on t.id = a.tutor_id \
         where l.situacao in ('previsto','confirmado') and l.dia between $2::date - 180 and $3::date + 180 \
           and (l.valor = any($1) or (l.situacao = 'previsto' and l.fixa_id is not null)) \
           and not exists (select 1 from extrato_linhas x where x.lancamento_id = l.id) \
           and not exists (select 1 from extrato_fechadas f where f.lancamento_id = l.id and f.vale) \
         order by l.dia desc, l.id limit 10000",
    )
    .bind(valores)
    .bind(de)
    .bind(ate)
    .fetch_all(&mut **tx)
    .await?;
    let escolhidas: HashMap<Uuid, Conta> =
        contas.iter().filter(|c| apontadas.contains(&c.id)).map(|c| (c.id, c.clone())).collect();
    let livres: Vec<Conta> = contas.into_iter().filter(|c| !escolhidas.contains_key(&c.id)).collect();
    let linhas: Vec<Linha> = abertas
        .iter()
        .filter(|m| m.lancamento_id.is_none())
        .map(|m| Linha { id: m.id, dia: m.dia, valor: m.valor, texto: &m.texto, grupo: &m.grupo })
        .collect();
    Ok((casa(&linhas, &livres), escolhidas))
}

#[derive(Debug, FromRow, Serialize)]
struct NaTela {
    id: Uuid,
    nome: String,
    cartao: bool,
    linhas: i64,
    saldo: Option<i64>,
    saldo_em: Option<Dia>,
    /// Até que dia há extrato desta conta.
    ate: Dia,
    #[sqlx(skip)]
    faltam: Vec<Pedaco>,
}

#[derive(Debug, Serialize)]
struct Pedaco {
    de: Dia,
    ate: Dia,
}

async fn as_contas(tx: &mut Tx) -> Resposta<Vec<NaTela>> {
    let mut contas: Vec<NaTela> = sqlx::query_as(
        "select c.id, c.nome, c.cartao, n.linhas, x.saldo, x.saldo_em, n.ate from extrato_contas c \
         join lateral (select count(*) as linhas, (select max(g.ate) from extrato_cargas g where g.conta_id = c.id \
                         and g.desfeita_em is null) as ate \
                       from extrato_movimentos m where m.conta_id = c.id and m.vale) n on n.linhas > 0 and n.ate is not null \
         left join lateral (select saldo, saldo_em from extrato_cargas g where g.conta_id = c.id and g.desfeita_em is null \
                       and g.saldo is not null order by g.saldo_em desc, g.em desc limit 1) x on true \
         order by c.cartao, n.linhas desc, c.id",
    )
    .fetch_all(&mut **tx)
    .await?;
    let cobertos: Vec<(Uuid, Date, Date)> = sqlx::query_as(
        "select conta_id, de, ate from extrato_cargas where desfeita_em is null and conta_id is not null",
    )
    .fetch_all(&mut **tx)
    .await?;
    for c in &mut contas {
        let v = cobertos.iter().filter(|x| x.0 == c.id).map(|x| (x.1, x.2)).collect();
        c.faltam = faltam(v).into_iter().map(|(de, ate)| Pedaco { de: Dia(de), ate: Dia(ate) }).collect();
    }
    Ok(contas)
}

/// O que o caixa para a frente precisa saber do banco.
pub(crate) struct DoBanco {
    pub movs: Vec<Mov>,
    /// Nome, saldo e o dia dele. Fatura de cartão não é dinheiro que se tem.
    pub saldos: Vec<(String, i64, Dia)>,
    /// Até que dia o banco já contou.
    pub ate: Option<Dia>,
}

pub(crate) async fn do_banco(tx: &mut Tx, s: &Sessao, hoje: Date) -> Resposta<DoBanco> {
    let movs = explicados(tx, s, hoje).await?;
    let contas: Vec<NaTela> = as_contas(tx).await?.into_iter().filter(|c| !c.cartao).collect();
    Ok(DoBanco {
        movs,
        ate: contas.iter().map(|c| c.ate).max(),
        saldos: contas.into_iter().filter_map(|c| Some((c.nome, c.saldo?, c.saldo_em?))).collect(),
    })
}

/// O que a pessoa já disse de cada conta que parece se repetir.
pub(crate) async fn respondidas(tx: &mut Tx) -> Resposta<HashMap<String, bool>> {
    let v: Vec<(String, bool)> =
        sqlx::query_as("select grupo, repete from extrato_fixas where repete is not null")
            .fetch_all(&mut **tx)
            .await?;
    Ok(v.into_iter().collect())
}

#[derive(Debug, Serialize)]
struct Vence {
    nome: String,
    dia: Dia,
    valor: i64,
    /// Já está no caixa. Sem isso, é só o que costuma sair.
    no_caixa: bool,
}

/// `GET /extrato`: o financeiro montado, de uma vez.
pub async fn ve(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFinanceiro)?;
    let preve = app.modulo_ligado(&s, "previsao_caixa").await?;
    let mut tx = app.tx(&s).await?;
    let hoje = hoje(&mut tx, &s).await?;
    let mesa = poe_a_mesa(&mut tx, &s, hoje).await?;
    let contas = as_contas(&mut tx).await?;
    let fixas = respondidas(&mut tx).await?;
    let fim = Mes::de(hoje).ultimo();
    let previstas: Vec<(String, Dia, i64, String)> = sqlx::query_as(
        "select descricao, vence_em, valor, tipo from lancamentos where situacao = 'previsto' and dia between $1 and $2 \
         order by vence_em, id",
    )
    .bind(hoje)
    .bind(fim)
    .fetch_all(&mut *tx)
    .await?;
    let maquininha: bool = sqlx::query_scalar("select exists (select 1 from maquininha_vendas where vale)")
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;

    let cena = mesa.cena();
    let repetem = repetidas(&mesa.movs, hoje);
    let (quantas, perguntas) = quadro::corta(quadro::perguntas(&cena));

    let mut vencem: Vec<Vence> = previstas
        .iter()
        .filter(|p| p.3 == "saida")
        .map(|p| Vence { nome: p.0.clone(), dia: p.1, valor: p.2, no_caixa: true })
        .collect();
    vencem.extend(
        repetem
            .iter()
            .filter(|r| !fixas.contains_key(&r.grupo) && r.proxima >= hoje && r.proxima <= fim.0)
            .map(|r| Vence { nome: r.nome.clone(), dia: Dia(r.proxima), valor: r.valor, no_caixa: false }),
    );
    vencem.sort_by_key(|v| (v.dia, std::cmp::Reverse(v.valor)));
    let em_conta: Vec<i64> = contas.iter().filter(|c| !c.cartao).filter_map(|c| c.saldo).collect();
    let saldo = (!em_conta.is_empty()).then(|| em_conta.iter().sum::<i64>());
    let a_sair: i64 = vencem.iter().map(|v| v.valor).sum();
    let a_entrar: i64 = previstas.iter().filter(|p| p.3 == "entrada").map(|p| p.2).sum();
    let costuma = quadro::de_costume(&mesa.movs, hoje);
    let previsao = saldo.filter(|_| preve).map(|v| {
        // O que já está combinado e o que costuma entrar falam do mesmo dinheiro: vale o maior, nunca a soma.
        let entra = a_entrar.max(costuma.unwrap_or(0));
        json!({ "saldo": v, "entra": entra, "costuma": costuma, "a_entrar": a_entrar, "a_sair": a_sair,
                "sobra": v + entra - a_sair, "vencem": vencem })
    });
    Ok(Json(json!({
        "hoje": Dia(hoje),
        "contas": contas,
        "meses": quadro::meses(&cena),
        "perguntas": { "quantas": quantas, "itens": perguntas },
        "repetem": repetem.iter().map(|r| json!({
            "grupo": r.grupo, "nome": r.nome, "categoria": r.categoria, "dia": r.dia, "valor": r.valor, "igual": r.igual,
            "meses": r.meses, "proxima": Dia(r.proxima), "repete": fixas.get(&r.grupo),
        })).collect::<Vec<_>>(),
        "previsao": previsao,
        "maquininha": maquininha,
    })))
}

#[derive(Deserialize)]
pub struct Quais {
    mes: Mes,
    entrou: bool,
    /// Sem categoria, o que ainda não tem nome.
    categoria: Option<String>,
}

#[derive(Serialize)]
struct UmaLinha<'a> {
    id: Uuid,
    dia: Dia,
    valor: i64,
    quem: &'a str,
    grupo: &'a str,
    texto: &'a str,
    porque: Option<&'a str>,
    fechada: bool,
    /// Quantas há deste mesmo lado, em todos os meses: é a quem a correção pode servir.
    iguais: usize,
}

/// `GET /extrato/linhas?mes=2026-11&entrou=false&categoria=aluguel`: de onde vem o número da tela.
pub async fn linhas(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Quais>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    let hoje = hoje(&mut tx, &s).await?;
    let mesa = poe_a_mesa(&mut tx, &s, hoje).await?;
    tx.commit().await?;
    let cena = mesa.cena();
    let mut iguais: HashMap<&str, usize> = HashMap::new();
    for m in mesa.movs.iter().filter(|m| !m.fechado) {
        *iguais.entry(&m.grupo).or_default() += 1;
    }
    let mut v: Vec<&Mov> = mesa
        .movs
        .iter()
        .filter(|m| Mes::de(m.dia.0) == q.mes && (m.valor > 0) == q.entrou)
        .filter(|m| cena.nome_de(m) == q.categoria.as_deref())
        .collect();
    let quantas = v.len();
    v.sort_by_key(|m| (std::cmp::Reverse(m.valor.abs()), m.dia, m.id));
    v.truncate(500);
    let itens: Vec<UmaLinha> = v
        .into_iter()
        .map(|m| UmaLinha {
            id: m.id,
            dia: m.dia,
            valor: m.valor,
            quem: &m.quem,
            grupo: &m.grupo,
            texto: &m.texto,
            porque: m.porque.as_deref(),
            fechada: m.fechado,
            iguais: iguais.get(&*m.grupo).copied().unwrap_or(0),
        })
        .collect();
    Ok(Json(json!({ "quantas": quantas, "itens": itens })))
}
