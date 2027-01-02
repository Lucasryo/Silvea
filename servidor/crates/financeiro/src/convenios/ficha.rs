//! A ficha do convênio: prazos do contrato, o que cada serviço pede e o preço combinado, com o dia em que começa.

use std::collections::BTreeSet;

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao as P, Resposta, auditoria,
    erro::{Caminho, Corpo},
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use super::{exige, existe, guias::tabelas, lote::hoje};
use crate::{
    dinheiro::TETO,
    tipos::{Dia, confere_dia, texto},
};

/// `GET /convenios/{id}`: tudo que a clínica combinou com ele.
pub async fn ve(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    exige(&s, &[P::VerFaturamento, P::VerFinanceiro, P::ConfigurarFaturamento])?;
    let mut tx = app.tx(&s).await?;
    let v: Option<J<Value>> = sqlx::query_scalar(
        "with h as (select (now() at time zone $2)::date as hoje) \
         select to_jsonb(v) - 'clinica_id' || jsonb_build_object( \
           'aniversario', case when v.contrato_em is not null then (select min(x) from (select \
           (v.contrato_em + make_interval(years => a))::date as x \
               from generate_series(1, 200) a) y where x >= h.hoje) end, \
           'servicos', (select coalesce(jsonb_agg(jsonb_build_object('procedimento_id', p.id, 'nome', \
           p.nome, 'tabela', p.preco, 'pede_senha', coalesce(s.pede_senha, false), \
               'papel', s.papel, 'codigo', s.codigo, 'tabela_tiss', s.tabela, 'guia', s.guia, 'preco', a.preco, 'desde', a.de, 'depois', d.preco, \
               'depois_em', d.de) order by p.nome), '[]') \
             from procedimentos p left join convenio_servicos s on s.convenio_id = v.id and \
             s.procedimento_id = p.id \
             left join lateral (select x.preco, x.de from convenio_precos x where x.convenio_id = v.id and \
             x.procedimento_id = p.id and x.de <= h.hoje order by x.de desc limit 1) a on true \
             left join lateral (select x.preco, x.de from convenio_precos x where x.convenio_id = v.id and \
             x.procedimento_id = p.id and x.de > h.hoje order by x.de limit 1) d on true \
             where p.ativo), \
           'motivos', (select coalesce(jsonb_agg(m order by m.vezes desc, m.valor desc), '[]') from (select \
           g.motivo, count(*) as vezes, sum(g.valor) as valor, sum(g.recuperado) as voltou \
             from glosas g where g.convenio_id = v.id and g.situacao <> 'cancelada' and g.soube_em > h.hoje \
             - 365 group by 1) m)) \
         from h, convenios v where v.id = $1",
    )
    .bind(id)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    v.map(|J(v)| Json(v)).ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Ficha {
    versao: i32,
    #[serde(default)]
    tambem: Vec<String>,
    contato: Option<String>,
    dia_entrega: Option<i16>,
    enviar_em: Option<i16>,
    contestar_em: Option<i16>,
    responde_em: Option<i16>,
    paga_em: Option<i16>,
    #[serde(default)]
    dias_uteis: bool,
    #[serde(default = "sim")]
    cai_no_util: bool,
    contrato_em: Option<Dia>,
    observacao: Option<String>,
    registro_ans: Option<String>,
    codigo_na_operadora: Option<String>,
    /// Como este convênio chama a consulta de quem já veio: um código da tabela 52 do TISS.
    tipo_consulta: Option<String>,
    #[serde(default)]
    retencoes: Vec<Retencao>,
}
/// O que o convênio desconta na fonte, em centésimos de por cento. Quem informa é a clínica.
#[derive(Deserialize, serde::Serialize)]
pub struct Retencao {
    nome: String,
    por: i64,
}
fn confere_retencoes(l: &mut [Retencao]) -> Resposta<()> {
    for r in l.iter_mut() {
        r.nome = texto(Some(std::mem::take(&mut r.nome)), 40, "Nome do imposto")?
            .ok_or_else(|| Erro::invalido("falta_nome", "Diga o nome de cada imposto retido."))?;
    }
    if l.len() > 8 || l.iter().any(|r| r.por < 1) || l.iter().map(|r| r.por).sum::<i64>() >= 10_000 {
        return Err(Erro::invalido(
            "retencao_invalida",
            "Confira os impostos retidos. Juntos, ficam abaixo de 100%.",
        ));
    }
    Ok(())
}
fn sim() -> bool {
    true
}

/// `PUT /convenios/{id}/ficha`: a ficha inteira. O nome e guardar o convênio continuam em `PUT /convenios/{id}`.
pub async fn grava(
    state: State<App>,
    quem: Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(mut f): Corpo<Ficha>,
) -> Resposta<Json<Value>> {
    let s = &quem.0;
    s.exige(P::ConfigurarFaturamento)?;
    if [f.enviar_em, f.contestar_em, f.responde_em, f.paga_em]
        .into_iter()
        .flatten()
        .any(|d| !(1..=730).contains(&d))
    {
        return Err(Erro::invalido("prazo_invalido", "Os prazos vão de 1 a 730 dias."));
    }
    if f.dia_entrega.is_some_and(|d| !(1..=31).contains(&d)) {
        return Err(Erro::invalido("dia_invalido", "O dia da entrega vai de 1 a 31."));
    }
    confere_dia(f.contrato_em)?;
    let contato = texto(f.contato, 300, "Contato")?;
    let observacao = texto(f.observacao, 1000, "Observação")?;
    let registro = texto(f.registro_ans, 20, "Registro na ANS")?
        .map(|t| t.chars().filter(char::is_ascii_digit).collect::<String>());
    if registro.as_ref().is_some_and(|r| r.len() != 6) {
        return Err(Erro::invalido("registro_invalido", "O registro na ANS tem 6 números."));
    }
    let codigo = texto(f.codigo_na_operadora, 14, "Código na operadora")?;
    if f.tipo_consulta.as_deref().is_some_and(|t| !["1", "2", "3", "4"].contains(&t)) {
        return Err(Erro::invalido("tipo_invalido", "Escolha o tipo de consulta na lista."));
    }
    confere_retencoes(&mut f.retencoes)?;
    let mut tambem = vec![];
    for t in f.tambem {
        if let Some(t) = texto(Some(t), 120, "Nome")?.filter(|t| !tambem.contains(t)) {
            tambem.push(t);
        }
    }
    if tambem.len() > 20 {
        return Err(Erro::invalido("nomes_demais", "São até 20 nomes para o mesmo convênio."));
    }
    let mut tx = state.0.tx(s).await?;
    existe(&mut tx, id).await?;
    let nova: Option<i32> = sqlx::query_scalar(
        "update convenios set tambem = $3, contato = $4, dia_entrega = $5, enviar_em = $6, contestar_em = \
         $7, responde_em = $8, paga_em = $9, dias_uteis = $10, \
            cai_no_util = $11, contrato_em = $12, observacao = $13, registro_ans = $14, \
            codigo_na_operadora = $15, tipo_consulta = $16, retencoes = $17, versao = versao + 1 where id = $1 and \
            versao = $2 returning avisa('convenio', id, versao)",
    )
    .bind(id)
    .bind(f.versao)
    .bind(tambem)
    .bind(contato)
    .bind(f.dia_entrega)
    .bind(f.enviar_em)
    .bind(f.contestar_em)
    .bind(f.responde_em)
    .bind(f.paga_em)
    .bind(f.dias_uteis)
    .bind(f.cai_no_util)
    .bind(f.contrato_em)
    .bind(observacao)
    .bind(registro)
    .bind(codigo)
    .bind(f.tipo_consulta)
    .bind(J(&f.retencoes))
    .fetch_optional(&mut *tx)
    .await?;
    nova.ok_or(Erro::VersaoAntiga)?;
    auditoria::registra(&mut tx, s, "combinou", "convenio", Some(id), None).await?;
    // O que já estava à espera sem prazo, porque a ficha não dizia, passa a ter.
    sqlx::query(
        "with g as (update glosas g set contesta_ate = coalesce(g.contesta_ate, prazo_de(g.clinica_id, \
         g.soube_em, v.contestar_em, v.dias_uteis, v.cai_no_util)), \
              responde_ate = coalesce(g.responde_ate, prazo_de(g.clinica_id, g.recorreu_em, v.responde_em, \
              v.dias_uteis, v.cai_no_util)), versao = g.versao + 1 \
            from convenios v where v.id = $1 and g.convenio_id = v.id and (g.situacao = 'aberta' and \
            g.contesta_ate is null and v.contestar_em is not null \
              or g.situacao = 'recorrida' and g.responde_ate is null and v.responde_em is not null)) \
         update convenio_entregas e set paga_ate = prazo_de(e.clinica_id, e.enviada_em, v.paga_em, \
         v.dias_uteis, v.cai_no_util) \
           from convenios v where v.id = $1 and e.convenio_id = v.id and e.paga_ate is null and v.paga_em \
           is not null",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    ve(state, quem, Caminho(id)).await
}

#[derive(Deserialize, serde::Serialize)]
pub struct Servico {
    procedimento_id: Uuid,
    #[serde(default)]
    pede_senha: bool,
    papel: Option<String>,
    codigo: Option<String>,
    /// A tabela do código, da 87 do TISS. Vazio, com código, vale a 22.
    tabela_tiss: Option<String>,
    /// `consulta` ou o tipo de atendimento da guia de serviço. Vazio, decide o nome do serviço.
    guia: Option<String>,
}
#[derive(Deserialize)]
pub struct Servicos {
    itens: Vec<Servico>,
}

/// O mesmo serviço duas vezes no pedido: não dá para saber qual vale.
fn sem_repetir(mut quais: impl Iterator<Item = Uuid>) -> Resposta<()> {
    let mut vistos = BTreeSet::new();
    if quais.all(|q| vistos.insert(q)) {
        Ok(())
    } else {
        Err(Erro::invalido("servico_repetido", "O mesmo serviço veio duas vezes. Deixe um só."))
    }
}

/// `PUT /convenios/{id}/servicos`: o que cada serviço pede. Só os que vierem mudam.
pub async fn servicos(
    state: State<App>,
    quem: Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(mut n): Corpo<Servicos>,
) -> Resposta<Json<Value>> {
    let s = &quem.0;
    s.exige(P::ConfigurarFaturamento)?;
    if n.itens.is_empty() || n.itens.len() > 500 {
        return Err(Erro::invalido("lote_vazio", "Escolha de 1 a 500 serviços."));
    }
    sem_repetir(n.itens.iter().map(|i| i.procedimento_id))?;
    for i in &mut n.itens {
        i.papel = texto(i.papel.take(), 200, "Papel")?.filter(|t| t.chars().count() > 1);
        i.codigo = texto(i.codigo.take(), 40, "Código")?;
        if i.tabela_tiss.as_deref().is_some_and(|t| tabelas::diz("procedimento", t).is_none())
            || i.guia.as_deref().is_some_and(|g| g != "consulta" && tabelas::diz("atendimento", g).is_none())
        {
            return Err(Erro::invalido("guia_invalida", "Escolha a tabela e a guia na lista."));
        }
    }
    let mut tx = state.0.tx(s).await?;
    existe(&mut tx, id).await?;
    let foram = sqlx::query(
        "insert into convenio_servicos (clinica_id, convenio_id, procedimento_id, pede_senha, papel, codigo, tabela, guia) \
         select $1, $2, p.id, x.pede_senha, x.papel, x.codigo, x.tabela_tiss, x.guia from jsonb_to_recordset($3) x(procedimento_id \
         uuid, pede_senha boolean, papel text, codigo text, tabela_tiss text, guia text) \
           join procedimentos p on p.id = x.procedimento_id \
         on conflict (clinica_id, convenio_id, procedimento_id) do update set pede_senha = \
         excluded.pede_senha, papel = excluded.papel, codigo = excluded.codigo, tabela = excluded.tabela, guia = excluded.guia, \
           versao = convenio_servicos.versao + 1",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(J(&n.itens))
    .execute(&mut *tx)
    .await?;
    if foram.rows_affected() != n.itens.len() as u64 {
        return Err(Erro::NaoEncontrado);
    }
    auditoria::registra(
        &mut tx,
        s,
        "mudou_o_que_pede",
        "convenio",
        Some(id),
        Some(json!({ "quantos": n.itens.len() })),
    )
    .await?;
    sqlx::query("select avisa('convenio', $1, 0)").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    ve(state, quem, Caminho(id)).await
}

#[derive(Deserialize, serde::Serialize)]
pub struct Preco {
    procedimento_id: Uuid,
    /// Vazio volta a valer o preço da tabela da clínica.
    preco: Option<i64>,
}
#[derive(Deserialize)]
pub struct Precos {
    /// A partir de quando. O que foi feito antes continua com o preço de antes.
    de: Dia,
    itens: Vec<Preco>,
}

/// `POST /convenios/{id}/precos`: preço novo, com dia para começar. Se o dia já passou, acerta o que foi feito desde
/// ele, nasceu sozinho e ainda não foi entregue. O que esperava o valor, zerado, ganha o primeiro que se disser, de
/// qualquer dia e já entregue ou não: ninguém combinou outro.
pub async fn precos(
    state: State<App>,
    quem: Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(n): Corpo<Precos>,
) -> Resposta<Json<Value>> {
    let s = &quem.0;
    s.exige(P::ConfigurarFaturamento)?;
    confere_dia(Some(n.de))?;
    if n.itens.is_empty() || n.itens.len() > 500 {
        return Err(Erro::invalido("lote_vazio", "Escolha de 1 a 500 serviços."));
    }
    if n.itens.iter().filter_map(|i| i.preco).any(|p| !(0..=TETO).contains(&p)) {
        return Err(Erro::invalido("valor_invalido", "Confira os preços."));
    }
    sem_repetir(n.itens.iter().map(|i| i.procedimento_id))?;
    let mut tx = state.0.tx(s).await?;
    existe(&mut tx, id).await?;
    let quais: Vec<Uuid> = n.itens.iter().map(|i| i.procedimento_id).collect();
    let agora = hoje(&mut tx, s).await?;
    // O que a pessoa corrigiu à mão não muda: só a linha que está com o preço que valia.
    let linhas: Vec<Uuid> = sqlx::query_scalar(
        "select p.id from producao p join procedimentos r on r.id = p.procedimento_id \
         where p.convenio_id = $1 and p.procedimento_id = any($2) and p.situacao = 'aguarda' \
           and p.lancamento_id is null and p.fechamento_id is null \
           and (p.valor = 0 and $3 <= $4 or p.dia >= $3 and p.automatica and p.entrega_id is null \
             and p.valor = coalesce(preco_do_convenio(p.clinica_id, $1, p.procedimento_id, p.dia), r.preco)) for update of p",
    )
    .bind(id)
    .bind(&quais)
    .bind(n.de)
    .bind(agora)
    .fetch_all(&mut *tx)
    .await?;
    let foram = sqlx::query(
        "insert into convenio_precos (clinica_id, id, convenio_id, procedimento_id, preco, de, criado_por) \
         select $1, id_em_ordem(), $2, p.id, x.preco, $4, $5 from jsonb_to_recordset($3) x(procedimento_id \
         uuid, preco bigint) join procedimentos p on p.id = x.procedimento_id \
         on conflict on constraint um_preco_por_dia do update set preco = excluded.preco, criado_por = \
         excluded.criado_por",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(J(&n.itens))
    .bind(n.de)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    if foram.rows_affected() != n.itens.len() as u64 {
        return Err(Erro::NaoEncontrado);
    }
    let mudaram = sqlx::query(
        "update producao p set valor = x.novo, versao = p.versao + 1 from (select q.id, \
         coalesce(preco_do_convenio(q.clinica_id, $1, q.procedimento_id, case when q.valor = 0 then greatest(q.dia, $3) else q.dia end), \
         r.preco) as novo \
           from producao q join procedimentos r on r.id = q.procedimento_id where q.id = any($2)) x where \
           p.id = x.id and p.valor <> x.novo and p.desconto <= x.novo",
    )
    .bind(id)
    .bind(linhas)
    .bind(n.de)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    auditoria::registra(
        &mut tx,
        s,
        "combinou_precos",
        "convenio",
        Some(id),
        Some(json!({ "quantos": n.itens.len(), "de": n.de, "mudaram": mudaram })),
    )
    .await?;
    sqlx::query("select avisa('convenio', $1, 0)").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    let Json(mut v) = ve(state, quem, Caminho(id)).await?;
    v["mudaram"] = mudaram.into();
    Ok(Json(v))
}
