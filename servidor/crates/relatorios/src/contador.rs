//! A pasta do contador: o dinheiro do mês num arquivo só. Antes de baixar, a tela mostra os mesmos números e o que
//! falta acertar. O total é a soma das linhas que vão no arquivo do caixa: a tela pede ao banco a soma da mesma consulta,
//! e a pasta soma as linhas que leva.

use std::{io::Write as _, time::Duration};

use assinatura::Casa;
use axum::{
    Json,
    extract::State,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Busca, Corpo},
    sessao::Quem,
};
use papel::{
    Celula, Coluna as NoPapel, Formato, Numero as Destaque, Par, Peca, Quadro, Relatorio, Tipo as Jeito,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use time::{Date, macros::format_description};
use tokio::sync::Semaphore;
use uuid::Uuid;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
    arquivo,
    fecha::{self, Fechado, Guardada},
    forma::{Dia as DoMes, Tabela, Tipo::*, Total::*, Trecho, totais, trecho},
    lista::{Periodo, roda},
    modelos::{Modelo, c, com_fim, consulta, forma},
};

/// Acima disto a pasta não abre no computador de ninguém.
const LINHAS: usize = 50_000;
/// XML por ida ao banco: cada um tem poucos milhares de letras, e o mês inteiro não cabe na memória de uma vez.
const XMLS: i64 = 100;
/// Montar lê o mês inteiro e comprime. Duas por vez no servidor, e quem espera tem a vez dela logo.
static VAGAS: Semaphore = Semaphore::const_new(2);

/// Um arquivo da pasta: as linhas dele e, em `conta`, a soma das mesmas linhas, sem trazer nenhuma.
struct Parte {
    modelo: Modelo,
    conta: &'static str,
}

/// As linhas e a conta saem do mesmo texto: não há como uma dizer uma coisa e a outra, outra.
macro_rules! linhas_e_conta {
    ($conta:literal; $($sql:tt)+) => { [consulta!($($sql)+), com_fim!($conta; $($sql)+)] };
}

const fn parte(
    id: &'static str,
    nome: &'static str,
    diz: &'static str,
    colunas: &'static [crate::forma::Coluna],
    [sql, conta]: [&'static str; 2],
) -> Parte {
    let modelo = Modelo {
        id,
        grupo: "Contador",
        nome,
        diz,
        pede: &[Permissao::VerFinanceiro],
        por_profissional: false,
        tem_paciente: true,
        colunas,
        sql,
        definicoes: &[],
    };
    Parte { modelo, conta }
}

/// CPF ou CNPJ com pontuação: sem ela a planilha come o zero da frente.
macro_rules! documento {
    ($c:literal) => {
        concat!(
            "case length(",
            $c,
            ") when 11 then regexp_replace(",
            $c,
            ", '(...)(...)(...)(..)', '\\1.\\2.\\3-\\4') \
             when 14 then regexp_replace(",
            $c,
            ", '(..)(...)(...)(....)(..)', '\\1.\\2.\\3/\\4-\\5') else ",
            $c,
            " end"
        )
    };
}
/// A categoria com o nome que a tela do caixa usa.
macro_rules! categoria {
    () => {
        "case l.categoria when 'devolucoes' then 'Devoluções' when 'convenios' then 'Convênios' when 'orcamentos' then 'Orçamentos' \
           when 'aluguel' then 'Aluguel e contas' when 'cartao' then 'Cartão' when 'repasse' then 'Repasses' \
           when 'contas_da_casa' then 'Luz, água e internet' when 'servicos' then 'Serviços' when 'emprestimos' then 'Empréstimos' \
           when 'retiradas' then 'Sócios' when 'fatura' then 'Fatura do cartão' \
           else upper(left(l.categoria, 1)) || replace(substr(l.categoria, 2), '_', ' ') end"
    };
}

/// A mesma conta do caixa da tela: o que foi confirmado, no dia em que o dinheiro andou.
static CAIXA: Parte = parte(
    "caixa",
    "Caixa do mês",
    "Cada entrada e cada saída confirmada",
    &[
        c("Dia", Dia, Nada),
        c("Entrada ou saída", Texto, Nada),
        c("Descrição", Texto, Nada),
        c("Categoria", Texto, Nada),
        c("Paciente ou convênio", Texto, Nada),
        c("CPF", Texto, Nada),
        c("Forma", Texto, Nada),
        c("Entrou", Dinheiro, Soma),
        c("Saiu", Dinheiro, Soma),
        c("Taxa", Dinheiro, Soma),
        c("Recibo", Texto, Nada),
        c("Nota", Texto, Nada),
        c("Quem confirmou", Texto, Nada),
        c("CPF ou CNPJ em que entrou", Texto, Nada),
    ],
    linhas_e_conta!(
        "select g as forma, d as categoria, case when n like 'CPF%' then 'CPF' else n end as documento, count(*) as quantos, \
           coalesce(sum(h), 0)::bigint as entrou, coalesce(sum(i), 0)::bigint as saiu, coalesce(sum(j), 0)::bigint as taxas \
         from r group by 1, 2, 3";
        "select l.dia as a, case l.tipo when 'entrada' then 'Entrada' else 'Saída' end as b, l.descricao as c, ",
        categoria!(),
        " as d, coalesce(v.nome, x.nome) as e, case when v.id is null then ",
        documento!("x.cpf"),
        " end as f, ",
        forma!(),
        " as g, case when l.tipo = 'entrada' then l.valor end as h, case when l.tipo = 'saida' then l.valor end as i, \
           l.taxa as j, (select r.numero || ' de ' || r.ano from recibos r where r.id = recibo_deste(l.id)) as k, \
           (select 'NFS-e ' || t.numero_nfse from nota_lancamentos n join notas t on t.id = n.nota_id \
             where n.lancamento_id = l.id and n.vale and t.situacao = 'emitida' and t.ambiente = 1 limit 1) as l, \
           coalesce(u.nome, case when l.pelo_banco then 'O banco' end) as m, \
           case when l.tipo = 'entrada' or l.estorno_de is not null then \
             coalesce(w.quem, (select 'CNPJ ' || ",
        documento!("b.cnpj"),
        " from recebia() b where l.dia <@ b.dias), 'CPF') end as n \
         from p join lancamentos l on l.dia between p.de and p.ate and l.situacao = 'confirmado' \
         left join (select q.lancamento_id, string_agg(case when q.cnpj is not null then 'CNPJ ' || ",
        documento!("q.cnpj"),
        " else 'CPF' || coalesce(' de ' || q.nome, '') || case when q.todos > 1 \
                 then ' (' || replace(to_char(q.valor / 100.0, 'FM9999999990.00'), '.', ',') || ')' else '' end end, ', ' \
               order by q.valor desc, q.nome) as quem \
             from (select t.*, count(*) over (partition by t.lancamento_id) as todos \
               from (select array_agg(z.id) as ids, array_agg(z.valor) as valores from p p2 join lancamentos z \
                   on z.dia between p2.de and p2.ate and z.situacao = 'confirmado' and z.paciente_id is not null \
                     and z.convenio_id is null and (z.tipo = 'entrada' or z.estorno_de is not null)) s \
                 cross join lateral quem_recebeu(s.ids, s.valores) t) q group by 1) w on w.lancamento_id = l.id \
         left join pacientes x on x.id = l.paciente_id left join convenios v on v.id = l.convenio_id \
         left join usuarios u on u.id = l.confirmado_por order by l.dia, l.confirmado_em, l.id"
    ),
);
static ABERTO: Parte = parte(
    "em-aberto",
    "O que ficou em aberto",
    "Contas com vencimento no mês que ninguém confirmou",
    &[
        c("Vencimento", Dia, Nada),
        c("Entrada ou saída", Texto, Nada),
        c("Descrição", Texto, Nada),
        c("Categoria", Texto, Nada),
        c("Paciente ou convênio", Texto, Nada),
        c("Falta entrar", Dinheiro, Soma),
        c("Falta sair", Dinheiro, Soma),
    ],
    linhas_e_conta!(
        "select count(*) as quantos, coalesce(sum(f), 0)::bigint as entrou, coalesce(sum(g), 0)::bigint as saiu from r";
        "select l.dia as a, case l.tipo when 'entrada' then 'Entrada' else 'Saída' end as b, l.descricao as c, ",
        categoria!(),
        " as d, coalesce(v.nome, x.nome) as e, case when l.tipo = 'entrada' then l.valor end as f, \
           case when l.tipo = 'saida' then l.valor end as g \
         from p join lancamentos l on l.dia between p.de and p.ate and l.situacao = 'previsto' \
         left join pacientes x on x.id = l.paciente_id left join convenios v on v.id = l.convenio_id order by l.dia, l.id"
    ),
);
/// Ano e número em colunas separadas: "3/2026" viraria março na planilha.
static RECIBOS: Parte = parte(
    "recibos",
    "Recibos",
    "Do dinheiro do mês, com os cancelados",
    &[
        c("Ano", Numero, Nada),
        c("Número", Numero, Nada),
        c("Tipo", Texto, Nada),
        c("Dia do pagamento", Dia, Nada),
        c("Pagador", Texto, Nada),
        c("CPF", Texto, Nada),
        c("Valor", Dinheiro, Nada),
        c("Situação", Texto, Nada),
        c("Motivo do cancelamento", Texto, Nada),
    ],
    linhas_e_conta!(
        "select count(*) as quantos from r";
        "select r.ano as a, r.numero as b, case r.tipo when 'estorno' then 'Devolução' else 'Recibo' end as c, r.pago_em as d, \
           r.pagador as e, ",
        documento!("r.pagador_cpf"),
        " as f, r.valor as g, case when r.cancelado_em is null then 'Vale' else 'Cancelado' end as h, r.cancelado_motivo as i \
         from p join recibos r on r.pago_em between p.de and p.ate order by r.ano, r.numero"
    ),
);
static ESTORNOS: Parte = parte(
    "estornos",
    "Estornos e devoluções",
    "Dinheiro que voltou e pagamento cancelado no mês",
    &[
        c("Dia", Dia, Nada),
        c("O que foi", Texto, Nada),
        c("Descrição", Texto, Nada),
        c("Paciente ou convênio", Texto, Nada),
        c("Valor", Dinheiro, Nada),
        c("Dia do pagamento", Dia, Nada),
        c("Motivo", Texto, Nada),
        c("Quem fez", Texto, Nada),
    ],
    linhas_e_conta!(
        "select count(*) as quantos from r";
        "select case when l.situacao = 'cancelado' then (l.cancelado_em at time zone p.fuso)::date else l.dia end as a, \
           case when l.situacao = 'confirmado' then 'Devolução' when l.tipo = 'entrada' then 'Entrada cancelada' \
             else 'Saída cancelada' end as b, l.descricao as c, coalesce(v.nome, x.nome) as d, l.valor as e, \
           case when l.situacao = 'cancelado' then l.dia else o.dia end as f, l.cancelado_motivo as g, u.nome as h \
         from p join lancamentos l on (l.situacao = 'confirmado' and l.estorno_de is not null and l.dia between p.de and p.ate) \
             or (l.cancelado_em >= p.i_de and l.cancelado_em < p.i_ate and l.confirmado_em is not null) \
         left join lancamentos o on o.id = l.estorno_de \
         left join pacientes x on x.id = l.paciente_id left join convenios v on v.id = l.convenio_id \
         left join usuarios u on u.id = coalesce(l.cancelado_por, l.confirmado_por) order by 1, l.id"
    ),
);
/// Só as de verdade: nota do ambiente de teste não existe para o contador. A chave vai em blocos porque a planilha
/// arredonda número comprido.
static NOTAS: Parte = parte(
    "notas",
    "Notas de serviço",
    "As que o governo autorizou, com o XML de cada uma",
    &[
        c("Nota", Texto, Nada),
        c("Competência", Dia, Nada),
        c("Emitida em", Hora, Nada),
        c("Tomador", Texto, Nada),
        c("CPF ou CNPJ", Texto, Nada),
        c("Valor", Dinheiro, Nada),
        c("Situação", Texto, Nada),
        c("Motivo do cancelamento", Texto, Nada),
        c("Chave", Texto, Nada),
        c("CBS", Dinheiro, Nada),
        c("IBS", Dinheiro, Nada),
        c("ISS retido pela empresa", Dinheiro, Nada),
    ],
    linhas_e_conta!(
        "select count(*) as quantos from r";
        "select t.numero_nfse as a, t.competencia as b, to_char(t.emitida_em at time zone p.fuso, 'DD/MM/YYYY HH24:MI') as c, \
           t.tomador ->> 'nome' as d, ",
        documento!("(t.tomador ->> 'documento')"),
        " as e, t.valor as f, case t.situacao when 'emitida' then 'Vale' when 'substituida' then 'Substituída' \
             else 'Cancelada' end as g, t.cancelada_motivo as h, trim(regexp_replace(t.chave, '(.{4})', '\\1 ', 'g')) as i, \
             (v.lido ->> 'cbs')::bigint as j, (v.lido ->> 'ibs')::bigint as k, \
             case when t.iss_retido then (v.lido ->> 'iss')::bigint end as l \
         from p join notas t on t.competencia between p.de and p.ate and t.ambiente = 1 and t.chave is not null \
         left join lateral (select imposto_da_nota(q.xml) as lido from nota_arquivos q \
             where q.nota_id = t.id and q.tipo = 'nfse' limit 1) v on true \
         order by t.emitida_em, t.id"
    ),
);
/// O fechamento guardado, como cada pessoa recebeu. Mês aberto muda até fechar, e por isso não vai.
static REPASSES: Parte = parte(
    "repasses",
    "Repasses",
    "Quanto coube a cada profissional no fechamento",
    &[
        c("Profissional", Texto, Nada),
        c("Produzido", Dinheiro, Soma),
        c("Ainda não entrou", Dinheiro, Soma),
        c("Descontos e taxas", Dinheiro, Soma),
        c("Base", Dinheiro, Soma),
        c("Repasse", Dinheiro, Soma),
        c("Ajuste", Dinheiro, Soma),
        c("A receber", Dinheiro, Soma),
    ],
    linhas_e_conta!(
        "select count(*) as quantos from r";
        "select f.nome as a, (r.resumo ->> 'produzido')::bigint as b, (r.resumo ->> 'nao_entrou')::bigint as c, \
           (r.resumo ->> 'descontos')::bigint as d, (r.resumo ->> 'base')::bigint as e, (r.resumo ->> 'repasse')::bigint as f, \
           (r.resumo ->> 'ajuste')::bigint as g, (r.resumo ->> 'a_receber')::bigint as h \
         from p join repasse_fechamentos r on r.mes = p.de and r.reaberto_em is null \
         join profissionais f on f.id = r.profissional_id order by f.ordem, f.nome, f.id"
    ),
);
static PARTES: [&Parte; 6] = [&CAIXA, &ABERTO, &RECIBOS, &ESTORNOS, &NOTAS, &REPASSES];

#[derive(Serialize)]
struct Fatia {
    nome: String,
    quantos: i64,
    entrou: i64,
    saiu: i64,
}

#[derive(Serialize)]
struct Arquivo {
    id: &'static str,
    nome: &'static str,
    diz: &'static str,
    linhas: i64,
}

/// O que ainda dá para acertar antes de mandar. O texto e o caminho são da tela.
#[derive(Serialize, Clone)]
pub struct Falta {
    id: &'static str,
    quantos: i64,
    valor: Option<i64>,
}

#[derive(Serialize)]
pub struct Resumo {
    mes: String,
    /// O mês não acabou: os números ainda mudam.
    pub corre: bool,
    /// O mês foi fechado: tudo aqui é como estava naquela hora.
    pub fechado: Option<Fechado>,
    pub entrou: i64,
    pub saiu: i64,
    pub taxas: i64,
    /// O que entrou, menos o que saiu e as taxas. Igual ao caixa.
    pub sobra: i64,
    a_entrar: i64,
    a_sair: i64,
    formas: Vec<Fatia>,
    categorias: Vec<Fatia>,
    /// Cada CNPJ em que entrou, e o que entrou no CPF de quem atende. Só quando o mês tem mais de um.
    documentos: Vec<Fatia>,
    arquivos: Vec<Arquivo>,
    pub falta: Vec<Falta>,
}

/// O que um arquivo soma: uma linha dele, ou várias já juntas pelo banco.
#[derive(Default, sqlx::FromRow)]
#[sqlx(default)]
struct Soma {
    forma: Option<String>,
    categoria: Option<String>,
    documento: Option<String>,
    quantos: i64,
    entrou: i64,
    saiu: i64,
    taxas: i64,
}

/// As somas do arquivo que vai na pasta, linha a linha.
fn das_linhas(m: &Parte, t: &Tabela) -> Vec<Soma> {
    let tudo = |l: &Vec<Value>| {
        let texto = |i: usize| l.get(i).and_then(Value::as_str).map(str::to_owned);
        let n = |i: usize| l.get(i).and_then(Value::as_i64).unwrap_or(0);
        match m.modelo.id {
            "caixa" => Soma {
                forma: texto(6),
                categoria: texto(3),
                documento: texto(13).map(|t| if t.starts_with("CPF") { "CPF".into() } else { t }),
                quantos: 1,
                entrou: n(7),
                saiu: n(8),
                taxas: n(9),
            },
            "em-aberto" => Soma { quantos: 1, entrou: n(5), saiu: n(6), ..Soma::default() },
            _ => Soma { quantos: 1, ..Soma::default() },
        }
    };
    t.linhas.iter().map(tudo).collect()
}

fn total(v: &[Soma], qual: fn(&Soma) -> i64) -> i64 {
    v.iter().map(qual).sum()
}

/// Junta o caixa por forma ou por categoria. A maior primeiro.
fn por(somas: &[Soma], qual: fn(&Soma) -> Option<&str>) -> Vec<Fatia> {
    let mut v: Vec<Fatia> = vec![];
    for s in somas {
        let nome = qual(s).unwrap_or("Sem forma");
        let f = match v.iter_mut().position(|f| f.nome == nome) {
            Some(p) => &mut v[p],
            None => {
                v.push(Fatia { nome: nome.into(), quantos: 0, entrou: 0, saiu: 0 });
                let ultimo = v.len() - 1;
                &mut v[ultimo]
            }
        };
        f.quantos += s.quantos;
        f.entrou += s.entrou;
        f.saiu += s.saiu;
    }
    v.sort_by(|a, b| (b.entrou + b.saiu).cmp(&(a.entrou + a.saiu)).then_with(|| a.nome.cmp(&b.nome)));
    v
}

/// "2026-12" vira o primeiro e o último dia.
pub fn limites(mes: &str) -> Resposta<(DoMes, DoMes)> {
    let de = (mes.len() == 7)
        .then(|| Date::parse(&format!("{mes}-01"), format_description!("[year]-[month]-[day]")).ok())
        .flatten()
        .ok_or_else(|| Erro::invalido("periodo_invalido", "Escolha um mês."))?;
    let ate = de.replace_day(de.month().length(de.year())).unwrap_or(de);
    Ok((DoMes(de), DoMes(ate)))
}

fn grande() -> Erro {
    Erro::conflito(
        "mes_grande",
        "Este mês tem linhas demais para uma pasta só. Baixe os relatórios, um a um.",
    )
}

/// O mês pedido, se já começou.
async fn abre<'a>(tx: &mut Tx, s: &'a Sessao, mes: &str) -> Resposta<(Periodo<'a>, Trecho)> {
    let (de, ate) = limites(mes)?;
    let t = trecho(tx, &s.clinica.fuso, de, ate).await?;
    if de > t.hoje {
        return Err(Erro::invalido("periodo_invalido", "Este mês ainda não começou."));
    }
    Ok((Periodo { fuso: &s.clinica.fuso, de, ate, quem: None }, t))
}

/// Só os números, que o banco soma: a tela não mostra linha nenhuma.
pub async fn soma(tx: &mut Tx, s: &Sessao, mes: &str, com_repasse: bool) -> Resposta<Resumo> {
    let (p, t) = abre(tx, s, mes).await?;
    if let Some(f) = fecha::fechado(tx, p.de).await? {
        return Ok(guardada(mes, f, tx).await?.0);
    }
    let mut somas = Vec::with_capacity(PARTES.len());
    for m in PARTES {
        let x: Vec<Soma> = sqlx::query_as(m.conta)
            .bind(p.fuso)
            .bind(p.de)
            .bind(p.ate)
            .bind(p.quem)
            .bind(t.i_de)
            .bind(t.i_ate)
            .fetch_all(&mut **tx)
            .await?;
        if total(&x, |s| s.quantos) > i64::try_from(LINHAS).unwrap_or(i64::MAX) {
            return Err(grande());
        }
        somas.push(x);
    }
    let falta = o_que_falta(tx, p, t, com_repasse).await?;
    Ok(resume(mes, t.hoje <= p.ate, None, &somas, falta))
}

/// A pasta como saiu no fechamento: nada do que mudou depois entra nela.
async fn guardada(mes: &str, f: Fechado, tx: &mut Tx) -> Resposta<(Resumo, Vec<Tabela>)> {
    let g = fecha::pasta(tx, f.id).await?;
    let parte = |id: &str| g.iter().find(|x| x.parte == id).map(|x| x.linhas.0.clone()).unwrap_or_default();
    let tabelas: Vec<Tabela> = PARTES
        .iter()
        .map(|m| {
            let linhas = parte(m.modelo.id);
            Tabela {
                colunas: m.modelo.colunas.into(),
                total: totais(m.modelo.colunas, &linhas),
                linhas,
                cortada: false,
            }
        })
        .collect();
    let somas: Vec<_> = PARTES.iter().zip(&tabelas).map(|(m, t)| das_linhas(m, t)).collect();
    let falta = parte("falta")
        .iter()
        .filter_map(|l| {
            let id = IDS.into_iter().find(|i| l.first().and_then(Value::as_str) == Some(i))?;
            Some(Falta { id, quantos: l.get(1)?.as_i64()?, valor: l.get(2).and_then(Value::as_i64) })
        })
        .collect();
    Ok((resume(mes, false, Some(f), &somas, falta), tabelas))
}

/// O que se guarda ao fechar: as linhas de cada arquivo, o que faltava e quais notas vão com XML.
pub async fn guarda(
    tx: &mut Tx,
    s: &Sessao,
    mes: &str,
    com_repasse: bool,
) -> Resposta<(Resumo, Vec<Guardada>)> {
    let (resumo, tabelas) = monta(tx, s, mes, com_repasse).await?;
    let (de, ate) = limites(mes)?;
    let xmls: Vec<(Uuid, String)> = sqlx::query_as(
        "select n.id, a.tipo from notas n join nota_arquivos a on a.nota_id = n.id \
         where n.competencia between $1 and $2 and n.ambiente = 1 and n.chave is not null \
           and a.tipo in ('nfse', 'cancelamento') order by n.id, a.tipo",
    )
    .bind(de)
    .bind(ate)
    .fetch_all(&mut **tx)
    .await?;
    let mut g: Vec<Guardada> = PARTES
        .iter()
        .zip(tabelas)
        .map(|(m, t)| Guardada { parte: m.modelo.id.into(), linhas: Jsonb(t.linhas) })
        .collect();
    let falta = resumo.falta.iter().map(|f| vec![json!(f.id), json!(f.quantos), json!(f.valor)]).collect();
    g.push(Guardada { parte: "falta".into(), linhas: Jsonb(falta) });
    let xmls = xmls.into_iter().map(|(id, tipo)| vec![json!(id), json!(tipo)]).collect();
    g.push(Guardada { parte: "notas-xml".into(), linhas: Jsonb(xmls) });
    Ok((resumo, g))
}

/// As linhas que vão na pasta, e os números delas.
async fn monta(tx: &mut Tx, s: &Sessao, mes: &str, com_repasse: bool) -> Resposta<(Resumo, Vec<Tabela>)> {
    let (p, t) = abre(tx, s, mes).await?;
    if let Some(f) = fecha::fechado(tx, p.de).await? {
        return guardada(mes, f, tx).await;
    }
    let mut tabelas = Vec::with_capacity(PARTES.len());
    for m in PARTES {
        let x = roda(tx, &m.modelo, p, t, LINHAS).await?;
        if x.cortada {
            return Err(grande());
        }
        tabelas.push(x);
    }
    let somas: Vec<_> = PARTES.iter().zip(&tabelas).map(|(m, t)| das_linhas(m, t)).collect();
    let falta = o_que_falta(tx, p, t, com_repasse).await?;
    Ok((resume(mes, t.hoje <= p.ate, None, &somas, falta), tabelas))
}

const IDS: [&str; 7] = [
    "sem_confirmar_entrada",
    "sem_confirmar_saida",
    "nota_recusada",
    "nota_na_fila",
    "nota_sem_xml",
    "repasse_aberto",
    "sem_papel",
];

async fn o_que_falta(tx: &mut Tx, p: Periodo<'_>, t: Trecho, com_repasse: bool) -> Resposta<Vec<Falta>> {
    let falta: Vec<(String, i64, Option<i64>)> = sqlx::query_as(
        "select 'sem_confirmar_entrada', count(*), sum(valor)::bigint from lancamentos \
           where situacao = 'previsto' and tipo = 'entrada' and dia between $1 and least($2, $3) \
         union all select 'sem_confirmar_saida', count(*), sum(valor)::bigint from lancamentos \
           where situacao = 'previsto' and tipo = 'saida' and dia between $1 and least($2, $3) \
         union all select 'nota_recusada', count(*), sum(valor)::bigint from notas \
           where situacao = 'recusada' and ambiente = 1 and competencia between $1 and $2 \
         union all select 'nota_na_fila', count(*), sum(valor)::bigint from notas \
           where situacao = 'na_fila' and ambiente = 1 and competencia between $1 and $2 \
         union all select 'nota_sem_xml', count(*), null from notas n \
           where n.chave is not null and n.ambiente = 1 and n.competencia between $1 and $2 \
             and not exists (select 1 from nota_arquivos a where a.nota_id = n.id and a.tipo = 'nfse') \
         union all select 'repasse_aberto', count(*), sum(valor - abatido)::bigint from producao \
           where $4 and mes = $1 and situacao = 'recebido' and fechamento_id is null \
         union all select 'sem_papel', count(*), sum(l.valor - d.voltou)::bigint from lancamentos l \
           cross join lateral (select coalesce(sum(e.valor), 0) as voltou from lancamentos e where e.estorno_de = l.id and e.situacao = 'confirmado') d \
           where l.valor > d.voltou and l.situacao = 'confirmado' and l.tipo = 'entrada' and l.paciente_id is not null and l.convenio_id is null and not ja_veio_pago(l) \
             and l.dia between $1 and $2 \
             and recibo_deste(l.id) is null \
             and not exists (select 1 from nota_lancamentos n where n.lancamento_id = l.id and n.vale)",
    )
    .bind(p.de)
    .bind(p.ate)
    .bind(t.hoje)
    .bind(com_repasse)
    .fetch_all(&mut **tx)
    .await?;
    Ok(falta
        .into_iter()
        .filter(|f| f.1 > 0)
        .filter_map(|(id, quantos, valor)| {
            Some(Falta { id: IDS.into_iter().find(|i| *i == id)?, quantos, valor })
        })
        .collect())
}

/// `somas` vem na ordem de `PARTES`.
fn resume(
    mes: &str,
    corre: bool,
    fechado: Option<Fechado>,
    somas: &[Vec<Soma>],
    falta: Vec<Falta>,
) -> Resumo {
    let (caixa, aberto) = (&somas[0], &somas[1]);
    let (entrou, saiu, taxas) =
        (total(caixa, |s| s.entrou), total(caixa, |s| s.saiu), total(caixa, |s| s.taxas));
    let mut documentos = por(caixa, |s| Some(s.documento.as_deref().unwrap_or_default()));
    documentos.retain(|f| !f.nome.is_empty());
    if documentos.len() < 2 {
        documentos.clear();
    }
    Resumo {
        mes: mes.into(),
        corre,
        fechado,
        entrou,
        saiu,
        taxas,
        sobra: entrou - saiu - taxas,
        a_entrar: total(aberto, |s| s.entrou),
        a_sair: total(aberto, |s| s.saiu),
        formas: por(caixa, |s| s.forma.as_deref()),
        categorias: por(caixa, |s| s.categoria.as_deref()),
        documentos,
        arquivos: PARTES
            .iter()
            .zip(somas)
            .map(|(Parte { modelo: m, .. }, x)| Arquivo {
                id: m.id,
                nome: m.nome,
                diz: m.diz,
                linhas: total(x, |s| s.quantos),
            })
            .collect(),
        falta,
    }
}

async fn pode(app: &App, s: &Sessao) -> Resposta<bool> {
    s.exige(Permissao::VerFinanceiro)?;
    app.exige_modulo(s, "pasta_contador").await?;
    app.modulo_ligado(s, "repasses").await
}

#[derive(Deserialize)]
pub struct Quando {
    mes: String,
}

/// O que vai dentro, com os números, antes de baixar.
pub async fn ve(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Quando>) -> Resposta<Response> {
    let com_repasse = pode(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let r = soma(&mut tx, &s, &q.mes, com_repasse).await?;
    tx.commit().await?;
    Ok(Json(r).into_response())
}

#[derive(Deserialize)]
pub struct Pedido {
    mes: String,
    pin: String,
}

pub async fn baixa(State(app): State<App>, Quem(s): Quem, Corpo(p): Corpo<Pedido>) -> Resposta<Response> {
    let com_repasse = pode(&app, &s).await?;
    limites(&p.mes)?;
    app.exige_pin(&s, &p.pin).await?;
    let _vaga = tokio::time::timeout(Duration::from_secs(10), VAGAS.acquire())
        .await
        .ok()
        .and_then(Result::ok)
        .ok_or_else(|| {
            Erro::conflito("pasta_ocupada", "Há outras pastas saindo agora. Tente de novo em um minuto.")
        })?;
    let mut tx = app.tx(&s).await?;
    let (resumo, tabelas) = monta(&mut tx, &s, &p.mes, com_repasse).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?.em(Formato::A4);
    tx.commit().await?;

    // O papel é desenhado sem segurar o banco.
    let pdf = casa.imprime(Peca::Relatorio(no_papel(&resumo, &s.nome))).await?;
    let leia = leia_me(&resumo);
    let agora = casa.agora;
    let quando = zip::DateTime::from_date_and_time(
        u16::try_from(agora.year()).unwrap_or(1980),
        agora.month().into(),
        agora.day(),
        agora.hour(),
        agora.minute(),
        agora.second(),
    )
    .unwrap_or_default();
    let como = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(quando);
    let mut z = fora(move || {
        let mut z = ZipWriter::new(std::io::Cursor::new(Vec::new()));
        z.start_file("LEIA-ME.txt", como)?;
        z.write_all(leia.as_bytes())?;
        z.start_file("resumo.pdf", como)?;
        z.write_all(&pdf)?;
        for (m, t) in PARTES.iter().zip(&tabelas).filter(|(_, t)| !t.linhas.is_empty()) {
            z.start_file(format!("{}.csv", m.modelo.id), como)?;
            z.write_all(&arquivo::csv(t))?;
        }
        Ok(z)
    })
    .await?;

    let mut tx = app.tx(&s).await?;
    let d = json!({ "mes": resumo.mes, "linhas": resumo.arquivos.iter().map(|a| a.linhas).sum::<i64>() });
    auditoria::registra(&mut tx, &s, "baixou_pasta", "relatorio", None, Some(d)).await?;
    let (de, ate) = limites(&p.mes)?;
    // Do mês fechado, só os que já existiam ali.
    let so: Option<Uuid> = resumo.fechado.as_ref().map(|f| f.id);
    let mut depois = (Uuid::nil(), String::new());
    loop {
        let xmls: Vec<(Uuid, String, String, String)> = sqlx::query_as(
            "select n.id, a.tipo, n.chave, a.xml from notas n join nota_arquivos a on a.nota_id = n.id \
             where n.competencia between $1 and $2 and n.ambiente = 1 and n.chave is not null \
               and a.tipo in ('nfse', 'cancelamento') and (n.id, a.tipo) > ($3, $4) \
               and ($6::uuid is null or exists (select 1 from caixa_pastas g where g.fechamento_id = $6 and g.parte = 'notas-xml' \
                 and g.linhas @> jsonb_build_array(jsonb_build_array(n.id, a.tipo)))) \
             order by n.id, a.tipo limit $5",
        )
        .bind(de)
        .bind(ate)
        .bind(depois.0)
        .bind(&depois.1)
        .bind(XMLS)
        .bind(so)
        .fetch_all(&mut *tx)
        .await?;
        let Some(u) = xmls.last() else { break };
        depois = (u.0, u.1.clone());
        z = fora(move || {
            for (_, tipo, chave, xml) in xmls {
                // A chave só tem letra e algarismo: o banco confere.
                let fim = if tipo == "nfse" { "" } else { "-cancelamento" };
                z.start_file(format!("notas/{chave}{fim}.xml"), como)?;
                z.write_all(xml.as_bytes())?;
            }
            Ok(z)
        })
        .await?;
    }
    tx.commit().await?;
    let bytes = fora(move || Ok(z.finish()?.into_inner())).await?;
    let nome = format!("attachment; filename=\"pasta-do-contador-{}-{}.zip\"", s.clinica.slug, resumo.mes);
    let nome = HeaderValue::from_str(&nome).map_err(|_| Erro::Interno("nome do arquivo".into()))?;
    Ok((
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("application/zip")),
            (header::CONTENT_DISPOSITION, nome),
        ],
        bytes,
    )
        .into_response())
}

/// Comprime fora das linhas que atendem os outros pedidos.
async fn fora<T: Send + 'static>(
    faz: impl FnOnce() -> Result<T, zip::result::ZipError> + Send + 'static,
) -> Resposta<T> {
    let r = tokio::task::spawn_blocking(faz).await.map_err(|e| Erro::Interno(format!("pasta: {e}")))?;
    r.map_err(|e| Erro::Interno(format!("pasta: {e}")))
}

/// O que cada arquivo é e as três perguntas que o contador faria por telefone.
fn leia_me(r: &Resumo) -> String {
    let mut t = format!(
        "\u{feff}Pasta do contador, {}\r\n\r\nresumo.pdf: os totais do mês, por forma e por categoria\r\n",
        em_mes(&r.mes)
    );
    for a in r.arquivos.iter().filter(|a| a.linhas > 0) {
        t.push_str(&format!(
            "{}.csv: {}. {} {}\r\n",
            a.id,
            a.diz,
            a.linhas,
            if a.linhas == 1 { "linha" } else { "linhas" }
        ));
    }
    let vazios: Vec<&str> = r.arquivos.iter().filter(|a| a.linhas == 0).map(|a| a.nome).collect();
    if !vazios.is_empty() {
        t.push_str(&format!("\r\nSem nada neste mês, e por isso fora da pasta: {}.\r\n", vazios.join(", ")));
    }
    if r.corre {
        t.push_str("\r\nO mês ainda não acabou quando esta pasta saiu: os números vão mudar.\r\n");
    }
    if let Some(f) = &r.fechado {
        t.push_str(&format!("\r\n{}.\r\n", f.escrito()));
    }
    t.push_str("\r\nComo ler\r\n");
    for (_, d) in COMO_LER {
        t.push_str(&format!("- {d}\r\n"));
    }
    t.push_str(
        "- As planilhas usam ponto e vírgula entre as colunas e vírgula nos centavos.\r\n\
         - Texto que começa com sinal de conta leva um apóstrofo na frente, para a planilha não rodar como fórmula.\r\n",
    );
    t
}

const COMO_LER: [(&str, &str); 5] = [
    (
        "Caixa",
        "O dinheiro conta no dia em que foi confirmado. O que entrou é o valor cheio, antes da taxa do cartão.",
    ),
    ("Devolução", "A devolução já está entre as saídas do caixa. Não desconte de novo."),
    (
        "Pagamento cancelado",
        "O que foi cancelado não está no caixa. Se era de um mês já fechado, ele continua lá, e o acerto é uma devolução no mês em que foi feito. Se aquele mês estava aberto, peça a pasta dele outra vez.",
    ),
    (
        "CPF ou CNPJ",
        "É onde o dinheiro entrou no dia do pagamento, não o documento que a clínica usa hoje. O que entrou no CPF é de quem atendeu, com o nome ao lado.",
    ),
    ("Notas", "As notas entram pelo mês do serviço, e só as que o governo autorizou."),
];

fn em_mes(mes: &str) -> String {
    limites(mes).map(|(de, _)| papel::escrita::em_mes(de.0)).unwrap_or_default()
}

/// O que falta, em palavras, para o papel.
fn em_falta(f: &Falta) -> &'static str {
    match f.id {
        "sem_confirmar_entrada" => "Entradas vencidas sem confirmar",
        "sem_confirmar_saida" => "Saídas vencidas sem confirmar",
        "nota_recusada" => "Notas que o governo recusou",
        "nota_na_fila" => "Notas esperando para sair",
        "nota_sem_xml" => "Notas sem o XML guardado",
        "repasse_aberto" => "Atendimentos recebidos com o repasse em aberto",
        _ => "Pagamentos de paciente sem recibo nem nota",
    }
}

fn no_papel(r: &Resumo, por: &str) -> Relatorio {
    let numero = |rotulo: &str, v: i64, detalhe: Option<String>| Destaque {
        rotulo: rotulo.into(),
        valor: Celula::Dinheiro(v),
        detalhe,
    };
    let reais = papel::escrita::em_reais;
    let quadro = |titulo: &str, primeira: &'static str, v: &[Fatia]| {
        let soma = |f: fn(&Fatia) -> i64| v.iter().map(f).sum::<i64>();
        let linha = |nome: &str, n: i64, e: i64, s: i64| {
            vec![nome.into(), Celula::Inteiro(n), Celula::Dinheiro(e), Celula::Dinheiro(s)]
        };
        Quadro {
            titulo: Some(titulo.into()),
            nota: None,
            colunas: vec![
                NoPapel { peso: 3, ..NoPapel::nova(primeira, Jeito::Texto) },
                NoPapel::nova("Lançamentos", Jeito::Numero),
                NoPapel { peso: 2, ..NoPapel::nova("Entrou", Jeito::Numero) },
                NoPapel { peso: 2, ..NoPapel::nova("Saiu", Jeito::Numero) },
            ],
            linhas: v.iter().map(|f| linha(&f.nome, f.quantos, f.entrou, f.saiu)).collect(),
            total: (!v.is_empty())
                .then(|| linha("Total", soma(|f| f.quantos), soma(|f| f.entrou), soma(|f| f.saiu))),
        }
    };
    let mut quadros = vec![
        quadro("Por forma de pagamento", "Forma", &r.formas),
        quadro("Por categoria", "Categoria", &r.categorias),
    ];
    if !r.documentos.is_empty() {
        quadros.push(quadro("Por CPF e CNPJ", "Onde entrou", &r.documentos));
    }
    if !r.falta.is_empty() {
        quadros.push(Quadro {
            titulo: Some("O que faltava acertar quando a pasta saiu".into()),
            nota: None,
            colunas: vec![
                NoPapel { peso: 4, ..NoPapel::nova("O que", Jeito::Texto) },
                NoPapel::nova("Quantos", Jeito::Numero),
                NoPapel { peso: 2, ..NoPapel::nova("Valor", Jeito::Numero) },
            ],
            linhas: r
                .falta
                .iter()
                .map(|f| {
                    vec![
                        em_falta(f).into(),
                        Celula::Inteiro(f.quantos),
                        f.valor.map_or(Celula::Vazio, Celula::Dinheiro),
                    ]
                })
                .collect(),
            total: None,
        });
    }
    let corre = match &r.fechado {
        Some(f) => format!(". {}", f.escrito()),
        None if r.corre => ". O mês ainda não acabou: os números vão mudar".into(),
        None => String::new(),
    };
    Relatorio {
        titulo: "Resumo do mês para o contador".into(),
        periodo: Some(format!("{}{corre}", em_mes(&r.mes))),
        filtros: vec![],
        numeros: vec![
            numero("Entrou", r.entrou, Some(format!("taxas de cartão: {}", reais(r.taxas)))),
            numero("Saiu", r.saiu, None),
            numero("Sobra", r.sobra, Some("já sem as taxas".into())),
            numero("Falta entrar", r.a_entrar, Some(format!("e falta pagar {}", reais(r.a_sair)))),
        ],
        quadros,
        definicoes: COMO_LER.iter().map(|(a, b)| Par::novo(*a, *b)).collect(),
        por: Some(por.into()),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    #[test]
    fn mes_tem_primeiro_e_ultimo_dia() {
        let (de, ate) = limites("2028-02").unwrap();
        assert_eq!((de.0.to_string(), ate.0.to_string()), ("2028-02-01".into(), "2028-02-29".into()));
        for mau in ["2026-13", "2026-1", "", "2026-12-01", "../../x"] {
            assert!(limites(mau).is_err(), "{mau}");
        }
    }

    #[test]
    fn soma_por_forma_e_da_propria_linha() {
        let l = |cat: &str, forma: &str, e: Option<i64>, s: Option<i64>| {
            vec![
                json!("2026-12-01"),
                json!(""),
                json!(""),
                json!(cat),
                Value::Null,
                Value::Null,
                json!(forma),
                json!(e),
                json!(s),
                json!(0),
            ]
        };
        let t = Tabela {
            colunas: CAIXA.modelo.colunas.into(),
            linhas: vec![
                l("Consulta", "Pix", Some(100), None),
                l("Aluguel", "Pix", None, Some(900)),
                l("Consulta", "Dinheiro", Some(50), None),
            ],
            total: None,
            cortada: false,
        };
        let somas = das_linhas(&CAIXA, &t);
        let f: Vec<_> = por(&somas, |s| s.forma.as_deref())
            .into_iter()
            .map(|f| (f.nome, f.quantos, f.entrou, f.saiu))
            .collect();
        assert_eq!(f, [("Pix".into(), 2, 100, 900), ("Dinheiro".into(), 1, 50, 0)]);
        assert_eq!(por(&somas, |s| s.categoria.as_deref())[1].entrou, 150);
        // Trazido de outro sistema, o pagamento pode não dizer a forma.
        let f = por(&[Soma { quantos: 3, entrou: 70, ..Soma::default() }], |s| s.forma.as_deref());
        assert_eq!((f[0].nome.as_str(), f[0].quantos, f[0].entrou), ("Sem forma", 3, 70));
    }
}
