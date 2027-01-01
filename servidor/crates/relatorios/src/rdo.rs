//! RDO, o relatório diário de operações: o dia e o mês até ali, a foto tirada de madrugada e o que mudou depois.
//! Nenhuma conta nova: cada linha é o total de uma coluna de um relatório, então o RDO e o relatório não discordam.

use std::{
    collections::{BTreeMap, HashMap},
    time::Duration,
};

use axum::{Json, extract::State};
use nucleo::{App, Erro, Resposta, Sessao, banco::Tx, erro::Busca, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::{FromRow, types::Json as Jsonb};
use time::Date;
use uuid::Uuid;

use crate::{
    anotacoes::{self, Anotacao},
    desfeito::{self, Desfeito},
    forma::{Dia, Hora, Tabela, Tipo, Trecho, trecho},
    lista::{NO_ARQUIVO, Periodo, pode, quantas, roda_sem_nome},
    modelos::{MODELOS, Modelo},
};

struct Linha {
    /// Nome fixo: é a chave na foto do dia.
    chave: &'static str,
    grupo: &'static str,
    nome: &'static str,
    modelo: &'static str,
    /// Coluna cujo total vale, ou nada para contar as linhas.
    coluna: Option<usize>,
    diz: &'static str,
}

const fn l(
    chave: &'static str,
    grupo: &'static str,
    nome: &'static str,
    modelo: &'static str,
    coluna: Option<usize>,
    diz: &'static str,
) -> Linha {
    Linha { chave, grupo, nome, modelo, coluna, diz }
}

const LINHAS: &[Linha] = &[
    l(
        "marcados",
        "Agenda",
        "Marcados",
        "atendimentos",
        Some(1),
        "Tudo que ocupou a agenda, menos os cancelados.",
    ),
    l("atendidos", "Agenda", "Atendidos", "atendimentos", Some(2), "Consultas encerradas."),
    l("faltas", "Agenda", "Faltas", "atendimentos", Some(3), "Não vieram e não avisaram."),
    l("cancelados", "Agenda", "Cancelados", "atendimentos", Some(5), "Horários do dia que foram cancelados."),
    l("encaixes", "Agenda", "Encaixes", "atendimentos", Some(6), "Entraram fora da grade."),
    l("primeira_vez", "Agenda", "Primeira vez", "atendimentos", Some(7), "Nunca tinham sido atendidos aqui."),
    l(
        "ocupacao",
        "Agenda",
        "Agenda ocupada",
        "atendimentos",
        Some(10),
        "Tempo marcado dividido pelo tempo aberto.",
    ),
    l("recebido", "Dinheiro", "Recebido", "recebido", Some(2), "Dinheiro confirmado, antes das taxas."),
    l("taxas", "Dinheiro", "Taxas", "recebido", Some(3), "O que ficou com cartão e banco."),
    l("saiu", "Dinheiro", "Saiu", "saidas", Some(2), "Pagamentos confirmados."),
    l(
        "a_receber",
        "Dinheiro",
        "Vence e não entrou",
        "a_receber",
        Some(5),
        "Contas que vencem no período e seguem abertas.",
    ),
    l(
        "devolucoes",
        "Dinheiro",
        "Devoluções",
        "devolucoes",
        None,
        "Quantas vezes o dinheiro voltou para quem tinha pago.",
    ),
    l(
        "devolvido",
        "Dinheiro",
        "Valor devolvido",
        "devolucoes",
        Some(3),
        "O que voltou para quem tinha pago.",
    ),
    l(
        "descontos_balcao",
        "Dinheiro",
        "Descontos no balcão",
        "recebido",
        Some(5),
        "O que se tirou da conta do paciente antes de receber.",
    ),
    l(
        "descontos",
        "Dinheiro",
        "Descontos em orçamentos",
        "orcamentos",
        Some(6),
        "Dados nos orçamentos enviados.",
    ),
    l(
        "produzido",
        "Produção",
        "Atendido",
        "producao",
        Some(3),
        "O que foi feito, mesmo que o dinheiro entre depois.",
    ),
    l("glosado", "Produção", "Convênio negou (glosa)", "producao", Some(6), "O que o convênio não pagou."),
    l("novos", "Pacientes", "Pacientes novos", "novos", None, "Cadastros feitos."),
    l("opinioes", "Pacientes", "Opiniões", "opiniao", Some(1), "Respostas recebidas."),
    l(
        "nps",
        "Pacientes",
        "Quanto recomendaria a clínica",
        "opiniao",
        Some(5),
        "Notas 9 e 10 menos notas até 6, em cada cem.",
    ),
];

/// Os que a tela mostra abertos, linha a linha. Nenhum traz paciente: a coluna sai sem o nome que a clínica usa.
const TABELAS: &[&str] = &["atendimentos", "recebido", "producao"];

fn modelo(id: &str) -> Resposta<&'static Modelo> {
    MODELOS.iter().find(|m| m.id == id).ok_or_else(|| Erro::Interno(format!("relatório {id} não existe")))
}

#[derive(Default)]
struct Conta {
    numeros: BTreeMap<&'static str, Option<i64>>,
    tabelas: BTreeMap<&'static str, Tabela>,
}

/// Deste relatório o RDO só usa quantas linhas tem.
fn so_conta(m: &Modelo) -> bool {
    !TABELAS.contains(&m.id) && LINHAS.iter().filter(|l| l.modelo == m.id).all(|l| l.coluna.is_none())
}

/// `s` vazio é o fechamento, que guarda tudo; na tela cada pessoa vê o que o cargo dela deixa.
async fn conta(
    tx: &mut Tx,
    s: Option<&Sessao>,
    fuso: &str,
    (de, ate): (Dia, Dia),
    t: Trecho,
) -> Resposta<Conta> {
    let mut c = Conta::default();
    for l in LINHAS {
        let m = modelo(l.modelo)?;
        if s.is_some_and(|s| !pode(s, m)) {
            continue;
        }
        let p = Periodo { fuso, de, ate, quem: None };
        if so_conta(m) {
            c.numeros.insert(l.chave, Some(quantas(tx, m, p, t, NO_ARQUIVO).await?));
            continue;
        }
        if !c.tabelas.contains_key(l.modelo) {
            c.tabelas.insert(l.modelo, roda_sem_nome(tx, m, p, t, NO_ARQUIVO).await?);
        }
        let Some(t) = c.tabelas.get(l.modelo) else { continue };
        let valor = match l.coluna {
            None => i64::try_from(t.linhas.len()).ok(),
            Some(i) => match t.total.as_ref().and_then(|l| l.get(i)) {
                Some(v) => v.as_i64(),
                // Sem linha nenhuma: somar dá zero, e porcentagem de nada não existe.
                None => {
                    let soma = matches!(m.colunas.get(i).map(|c| c.total), Some(crate::forma::Total::Soma));
                    soma.then_some(0)
                }
            },
        };
        c.numeros.insert(l.chave, valor);
    }
    Ok(c)
}

#[derive(Deserialize)]
pub struct Pedido {
    dia: Option<Dia>,
}

#[derive(Serialize)]
pub struct Numero {
    pub chave: &'static str,
    pub grupo: &'static str,
    pub nome: &'static str,
    pub diz: &'static str,
    pub tipo: Tipo,
    pub dia: Option<i64>,
    /// Do primeiro dia do mês até este.
    pub acumulado: Option<i64>,
}

#[derive(Serialize)]
pub struct Mudou {
    pub chave: &'static str,
    pub nome: &'static str,
    pub tipo: Tipo,
    pub era: Option<i64>,
    pub agora: Option<i64>,
}

#[derive(Serialize, FromRow)]
pub struct Mexida {
    quando: Hora,
    quem: Option<String>,
    acao: String,
    alvo: String,
    alvo_id: Option<Uuid>,
    motivo: Option<String>,
}

#[derive(Serialize)]
pub struct Rdo {
    pub dia: Dia,
    pub hoje: Dia,
    /// Vazio enquanto o dia corre, ou se o sistema estava fora do ar na madrugada.
    pub fechado_em: Option<Hora>,
    pub numeros: Vec<Numero>,
    pub tabelas: BTreeMap<&'static str, Tabela>,
    /// O que é diferente da foto, e quem mexeu depois dela.
    pub mudou: Vec<Mudou>,
    pub por_quem: Vec<Mexida>,
    /// O que voltou atrás durante o dia: falta desfeita, dinheiro cancelado.
    pub desfeito: Vec<Desfeito>,
    /// O que nenhum número conta, por quem estava lá.
    pub anotacoes: Vec<Anotacao>,
    /// Quem já está na casa: sem isto, a pessoa em consulta parece que ainda vai chegar.
    pub aqui: Aqui,
}

#[derive(Serialize, FromRow)]
pub struct Aqui {
    atendimento: i64,
    chegou: i64,
}

pub async fn le(State(app): State<App>, Quem(s): Quem, Busca(b): Busca<Pedido>) -> Resposta<Json<Rdo>> {
    anotacoes::pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let r = monta(&mut tx, &s, b.dia).await?;
    tx.commit().await?;
    Ok(Json(r))
}

/// O dia inteiro, do jeito que esta pessoa pode ver. Tela e papel saem daqui.
pub async fn monta(tx: &mut Tx, s: &Sessao, dia: Option<Dia>) -> Resposta<Rdo> {
    let fuso = &s.clinica.fuso;
    let hoje: Dia =
        sqlx::query_scalar("select (now() at time zone $1)::date").bind(fuso).fetch_one(&mut **tx).await?;
    let dia = dia.unwrap_or(hoje);
    if dia > hoje {
        return Err(Erro::invalido("dia_futuro", "Este dia ainda não aconteceu."));
    }
    let primeiro = Dia(dia.0.replace_day(1).unwrap_or(dia.0));
    let t = trecho(tx, fuso, dia, dia).await?;
    let mut do_dia = conta(tx, Some(s), fuso, (dia, dia), t).await?;
    let do_mes = if primeiro == dia {
        do_dia.numeros.clone()
    } else {
        let t = trecho(tx, fuso, primeiro, dia).await?;
        conta(tx, Some(s), fuso, (primeiro, dia), t).await?.numeros
    };
    let foto: Option<(Jsonb<Map<String, Value>>, Hora)> =
        sqlx::query_as("select numeros, fechado_em from rdo_fechados where dia = $1")
            .bind(dia)
            .fetch_optional(&mut **tx)
            .await?;

    let (mut numeros, mut mudou) = (vec![], vec![]);
    for l in LINHAS {
        let Some(&agora) = do_dia.numeros.get(l.chave) else { continue };
        let tipo =
            l.coluna.and_then(|i| modelo(l.modelo).ok()?.colunas.get(i)).map_or(Tipo::Numero, |c| c.tipo);
        // Linha criada depois da foto não tem com o que comparar.
        if let Some(era) = foto.as_ref().and_then(|f| f.0.get(l.chave)).map(Value::as_i64)
            && era != agora
        {
            mudou.push(Mudou { chave: l.chave, nome: l.nome, tipo, era, agora });
        }
        let acumulado = do_mes.get(l.chave).copied().flatten();
        numeros.push(Numero {
            chave: l.chave,
            grupo: l.grupo,
            nome: l.nome,
            diz: l.diz,
            tipo,
            dia: agora,
            acumulado,
        });
    }
    let por_quem = match &foto {
        Some((_, em)) if !mudou.is_empty() => quem_mexeu(tx, fuso, dia, *em).await?,
        _ => vec![],
    };
    let desfeito = desfeito::do_dia(tx, s, dia, t).await?;
    let anotacoes = anotacoes::do_dia(tx, s, dia).await?;
    let aqui = sqlx::query_as(
        "select count(*) filter (where situacao = 'atendimento') as atendimento, count(*) filter (where situacao = 'chegou') as chegou \
         from compromissos where inicio >= $1::date::timestamp at time zone $2 and inicio < ($1::date + 1)::timestamp at time zone $2",
    )
    .bind(dia)
    .bind(fuso)
    .fetch_one(&mut **tx)
    .await?;
    do_dia.tabelas.retain(|k, _| TABELAS.contains(k));
    Ok(Rdo {
        dia,
        hoje,
        fechado_em: foto.map(|f| f.1),
        numeros,
        tabelas: do_dia.tabelas,
        mudou,
        por_quem,
        desfeito,
        anotacoes,
        aqui,
    })
}

/// O histórico, depois do fechamento, do que era deste dia.
async fn quem_mexeu(tx: &mut Tx, fuso: &str, dia: Dia, desde: Hora) -> Resposta<Vec<Mexida>> {
    Ok(sqlx::query_as(
        "with d as materialized (select $1::date as dia, $1::date::timestamp at time zone $2 as de, \
             ($1::date + 1)::timestamp at time zone $2 as ate), \
         deste as materialized ( \
             select c.id from d join compromissos c on c.inicio >= d.de and c.inicio < d.ate \
             union select l.id from d join lancamentos l on l.dia = d.dia \
             union select p.id from d join producao p on p.dia = d.dia) \
         select h.quando, u.nome as quem, h.acao, h.alvo, h.alvo_id, h.detalhe ->> 'motivo' as motivo \
         from deste join auditoria h on h.alvo_id = deste.id and h.quando > $3 \
         left join usuarios u on u.id = h.usuario_id order by h.quando desc, h.id desc limit 50",
    )
    .bind(dia)
    .bind(fuso)
    .bind(desde)
    .fetch_all(&mut **tx)
    .await?)
}

/// Tira a foto de um dia. Se já existe, fica a primeira.
async fn fecha(app: &App, clinica: Uuid, fuso: &str, dia: Dia) -> Resposta<bool> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    let ja: bool = sqlx::query_scalar("select exists (select 1 from rdo_fechados where dia = $1)")
        .bind(dia)
        .fetch_one(&mut *tx)
        .await?;
    if ja {
        return Ok(false);
    }
    let t = trecho(&mut tx, fuso, dia, dia).await?;
    let c = conta(&mut tx, None, fuso, (dia, dia), t).await?;
    let gravou = sqlx::query(
        "insert into rdo_fechados (clinica_id, dia, numeros) values ($1, $2, $3) on conflict do nothing",
    )
    .bind(clinica)
    .bind(dia)
    .bind(Jsonb(&c.numeros))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(gravou.rows_affected() > 0)
}

/// Uma volta: fecha ontem em toda clínica onde já passou da meia-noite. Devolve quantas fotos tirou.
///
/// # Errors
/// Só quando nem a lista de clínicas vem. O erro de uma clínica não segura as outras.
pub async fn fecha_ontem(app: &App, feitas: &mut HashMap<Uuid, Date>) -> Resposta<usize> {
    let clinicas: Vec<(Uuid, String, Dia)> =
        sqlx::query_as("select id, fuso, ontem from clinicas_para_fechar()").fetch_all(&app.banco).await?;
    let mut n = 0;
    for (id, fuso, ontem) in clinicas {
        if feitas.get(&id) == Some(&ontem.0) {
            continue;
        }
        match fecha(app, id, &fuso, ontem).await {
            Ok(nova) => {
                n += usize::from(nova);
                feitas.insert(id, ontem.0);
            }
            Err(e) => {
                tracing::error!(clinica = %id, erro = %e, "o dia não fechou, tento de novo em 5 minutos")
            }
        }
    }
    Ok(n)
}

/// Roda junto com o servidor. Com vários no ar, o banco deixa só a primeira foto.
pub async fn fecha_os_dias(app: App) {
    let mut feitas = HashMap::new();
    loop {
        let t = std::time::Instant::now();
        let r = fecha_ontem(&app, &mut feitas).await;
        nucleo::diario::rodou("Fechar o dia das clínicas", 300, r.is_ok(), t.elapsed());
        match r {
            Ok(0) => {}
            Ok(n) => tracing::info!(clinicas = n, "dia fechado"),
            Err(e) => tracing::error!(erro = %e, "não deu para fechar o dia"),
        }
        tokio::time::sleep(Duration::from_secs(300)).await;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use std::collections::HashSet;

    use super::*;
    use crate::forma::Total;

    #[test]
    fn toda_linha_aponta_para_um_total_que_existe() {
        let mut vistas = HashSet::new();
        for l in LINHAS {
            assert!(vistas.insert(l.chave), "{} repetida", l.chave);
            let m = modelo(l.modelo).unwrap();
            if let Some(i) = l.coluna {
                assert_ne!(m.colunas[i].total, Total::Nada, "{}", l.chave);
            }
        }
        assert!(TABELAS.iter().all(|t| !modelo(t).unwrap().tem_paciente));
    }
}
