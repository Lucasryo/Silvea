//! O que se faz com muitas linhas de uma vez: entregar ao convênio, dar por pagas, dar por negadas, cobrar o que ficou.

use std::collections::BTreeMap;

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{ENVIA, NEGA, RECEBE, exige, existe, glosas, sem_conta, vinculo};
use crate::{
    caixa::{self, Confirmar},
    dinheiro::TETO,
    producao,
    tipos::{Dia, Mes, confere_dia, texto, traduz},
};

const TETO_DO_LOTE: usize = 500;

fn confere_lote(n: usize) -> Resposta<()> {
    match n {
        0 => Err(Erro::invalido("lote_vazio", "Escolha ao menos um atendimento.")),
        n if n > TETO_DO_LOTE => Err(Erro::invalido("lote_grande", "São até 500 atendimentos por vez.")),
        _ => Ok(()),
    }
}
fn mudou() -> Erro {
    Erro::conflito("lista_mudou", "Alguém mexeu nestes atendimentos enquanto você olhava. Confira a lista.")
}
pub async fn hoje(tx: &mut Tx, s: &Sessao) -> Resposta<Dia> {
    Ok(sqlx::query_scalar(
        "select (now() at time zone \
     $1)::date",
    )
    .bind(&s.clinica.fuso)
    .fetch_one(&mut **tx)
    .await?)
}
/// Dia que já aconteceu: entrega, pagamento e recusa não se marcam para a frente.
pub fn ja_foi(d: Option<Dia>, hoje: Dia) -> Resposta<Dia> {
    confere_dia(d)?;
    match d {
        Some(d) if d > hoje => Err(Erro::invalido("dia_no_futuro", "Este dia ainda não chegou.")),
        d => Ok(d.unwrap_or(hoje)),
    }
}
async fn avisa(tx: &mut Tx, id: Uuid) -> Resposta<()> {
    sqlx::query("select avisa('producao', $1, 0)").bind(id).execute(&mut **tx).await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Enviar {
    /// O id da entrega. Mandar de novo o mesmo não entrega duas vezes.
    id: Option<Uuid>,
    producao: Vec<Uuid>,
    enviada_em: Option<Dia>,
    protocolo: Option<String>,
}

/// `POST /convenios/{id}/enviar`: estas guias foram entregues.
pub async fn envia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(convenio): Caminho<Uuid>,
    Corpo(n): Corpo<Enviar>,
) -> Resposta<Json<Value>> {
    exige(&s, ENVIA)?;
    confere_lote(n.producao.len())?;
    let protocolo = texto(n.protocolo, 60, "Protocolo")?;
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    existe(&mut tx, convenio).await?;
    let em = ja_foi(n.enviada_em, hoje(&mut tx, &s).await?)?;
    let nova: Option<Option<Dia>> = sqlx::query_scalar(
        "insert into convenio_entregas (clinica_id, id, convenio_id, enviada_em, protocolo, paga_ate, \
         criada_por) \
         select $1, $2, v.id, $4, $5, prazo_de($1, $4, v.paga_em, v.dias_uteis, v.cai_no_util), $6 from \
         convenios v where v.id = $3 \
         on conflict (clinica_id, id) do nothing returning paga_ate",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(convenio)
    .bind(em)
    .bind(protocolo)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(paga_ate) = nova else { return Ok(Json(json!({ "id": id, "repetido": true }))) };
    let foram: Vec<i64> = sqlx::query_scalar(
        "update producao set entrega_id = $1, versao = versao + 1 where id = any($2) and convenio_id = $3 \
         and situacao = 'aguarda' \
           and entrega_id is null and lancamento_id is null returning valor - abatido",
    )
    .bind(id)
    .bind(&n.producao)
    .bind(convenio)
    .fetch_all(&mut *tx)
    .await?;
    if foram.len() != n.producao.len() {
        return Err(mudou());
    }
    let d = json!({ "quantos": foram.len(), "valor": foram.iter().sum::<i64>(), "enviada_em": em });
    auditoria::registra(&mut tx, &s, "enviou", "convenio", Some(convenio), Some(d)).await?;
    avisa(&mut tx, convenio).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "quantos": foram.len(), "paga_ate": paga_ate })))
}

#[derive(Deserialize)]
pub struct Paga {
    id: Uuid,
    /// Quanto veio por ela. Menos do que o combinado vira pergunta na fila do que foi negado.
    pago: i64,
}
#[derive(Deserialize)]
pub struct Receber {
    /// O id do pagamento no caixa.
    id: Option<Uuid>,
    /// Por linha, o que o convênio reconheceu, antes do imposto.
    linhas: Vec<Paga>,
    /// O que ele reteve de imposto no pagamento inteiro. Não é recusa: entra e sai no mesmo dia, como imposto.
    #[serde(default)]
    retidos: Vec<Retido>,
    dia: Option<Dia>,
}

#[derive(Deserialize, serde::Serialize)]
pub struct Retido {
    nome: String,
    pub valor: i64,
}

/// Quanto ficou retido ao todo. O que sobra tem de ser dinheiro: o convênio não retém a guia inteira.
pub fn confere_retidos(retidos: &mut [Retido], reconhecido: i64) -> Resposta<i64> {
    if retidos.len() > 8 || retidos.iter().any(|r| !(1..=TETO).contains(&r.valor)) {
        return Err(Erro::invalido(
            "retido_invalido",
            "Confira o imposto retido. São até 8, cada um com o valor.",
        ));
    }
    for r in retidos.iter_mut() {
        r.nome = texto(Some(std::mem::take(&mut r.nome)), 40, "Imposto")?.unwrap_or_else(|| "Imposto".into());
    }
    let retido = retidos.iter().map(|r| r.valor).sum();
    if retido >= reconhecido {
        return Err(Erro::invalido(
            "retido_maior",
            "O imposto retido não pode passar do que o convênio pagou.",
        ));
    }
    Ok(retido)
}

#[derive(sqlx::FromRow)]
pub struct Linha {
    pub id: Uuid,
    pub paciente_id: Uuid,
    pub valor: i64,
    pub desconto: i64,
    pub fechada: bool,
}

/// `POST /convenios/{id}/receber`: o convênio pagou. Nasce uma entrada confirmada no caixa, com quem confirmou.
pub async fn recebe(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(convenio): Caminho<Uuid>,
    Corpo(mut n): Corpo<Receber>,
) -> Resposta<Json<Value>> {
    exige(&s, RECEBE)?;
    confere_lote(n.linhas.len())?;
    if n.linhas.iter().any(|l| !(1..=TETO).contains(&l.pago)) {
        return Err(Erro::invalido(
            "valor_invalido",
            "Confira os valores. O que não veio nada é negado, e \
         não pago.",
        ));
    }
    let total: i64 = n.linhas.iter().map(|l| l.pago).sum();
    let retido = confere_retidos(&mut n.retidos, total)?;
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    existe(&mut tx, convenio).await?;
    let dia = ja_foi(n.dia, hoje(&mut tx, &s).await?)?;
    if sqlx::query_scalar::<_, bool>(
        "select exists (select 1 from lancamentos where id = \
     $1)",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?
    {
        return Ok(Json(json!({ "id": id, "repetido": true })));
    }
    let pagos: BTreeMap<Uuid, i64> = n.linhas.iter().map(|l| (l.id, l.pago)).collect();
    let (id, a_menos) =
        paga(&mut tx, &s, convenio, id, &pagos, &n.retidos, dia, "recebeu", ("convenio", convenio)).await?;
    avisa(&mut tx, convenio).await?;
    tx.commit().await?;
    Ok(Json(
        json!({ "id": id, "quantos": pagos.len(), "valor": total, "retido": retido, "caiu": total - retido, "a_menos": a_menos }),
    ))
}

/// O depósito que já entrou no caixa pelo extrato, sem ninguém dizer que atendimentos ele paga: mesmo convênio, mesmo valor,
/// de até um mês e meio antes. Lançar outro contaria o mesmo dinheiro duas vezes.
async fn do_extrato(tx: &mut Tx, convenio: Uuid, total: i64, dia: Dia) -> Resposta<Option<(Uuid, Dia)>> {
    Ok(sqlx::query_as(
        "update lancamentos set versao = versao + 1 where id = (select l.id from lancamentos l join convenios v on v.id = $1 \
           where l.tipo = 'entrada' and l.situacao = 'confirmado' and l.categoria = 'convenios' and l.valor = $2 \
             and l.convenio_id is null and l.dia between $3::date - 45 and $3::date + 5 \
             and exists (select 1 from unnest(v.tambem || v.nome) n where position(nome_de_convenio(n) in sem_acento(l.descricao)) > 0) \
             and exists (select 1 from extrato_fechadas f where f.lancamento_id = l.id and f.vale and f.nasceu) \
             and not exists (select 1 from producao p where p.lancamento_id = l.id and p.situacao <> 'cancelado') \
             and not exists (select 1 from lancamentos d where (d.estorno_de = l.id or d.parte_de = l.id) and d.situacao <> 'cancelado') \
           order by abs(l.dia - $3::date), l.id limit 1 for update of l) returning id, dia",
    )
    .bind(convenio)
    .bind(total)
    .bind(dia)
    .fetch_optional(&mut **tx)
    .await?)
}

/// O imposto retido, junto do pagamento: a parte que não caiu na conta entra como parte dele, e sai no mesmo dia como
/// imposto, um por nome. O saldo fica igual ao do banco, e o que foi produzido continua inteiro.
pub async fn retem(
    tx: &mut Tx,
    s: &Sessao,
    convenio: Uuid,
    pagamento: Uuid,
    retidos: &[Retido],
    dia: Dia,
) -> Resposta<()> {
    // A saída nasce antes: a parte do pagamento aponta para ela, e cancelar uma leva a outra.
    for r in retidos.iter().filter(|r| r.valor > 0) {
        sqlx::query(
            "with v as (select nome from convenios where id = $2), \
             saiu as (insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, \
                 convenio_id, confirmado_em, confirmado_por, criado_por) \
               select $1, id_em_ordem(), 'saida', 'confirmado', left($4 || ' retido por ' || nome, 200), 'impostos', $5, 'convenio', \
                 $6, $6, $2, now(), $7, $7 from v returning id) \
             insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, \
               paciente_id, convenio_id, parte_de, retido_em, confirmado_em, confirmado_por, criado_por) \
             select $1, id_em_ordem(), 'entrada', 'confirmado', left($4 || ' retido por ' || v.nome, 200), l.categoria, $5, 'convenio', \
               $6, $6, l.paciente_id, $2, l.id, saiu.id, now(), $7, $7 from v, saiu, lancamentos l where l.id = $3",
        )
        .bind(s.clinica.id)
        .bind(convenio)
        .bind(pagamento)
        .bind(&r.nome)
        .bind(r.valor)
        .bind(dia)
        .bind(s.usuario)
        .execute(&mut **tx)
        .await
        .map_err(|e| traduz(e.into()))?;
    }
    Ok(())
}

/// Liga as linhas a uma entrada nova, já confirmada, ou à que o extrato já trouxe. O que veio a menos abate da linha.
/// `pagos` é o que o convênio reconheceu por linha; o que caiu na conta é isso menos `retidos`.
/// Devolve o pagamento e quantas vieram a menos.
#[allow(clippy::too_many_arguments)]
pub async fn paga(
    tx: &mut Tx,
    s: &Sessao,
    convenio: Uuid,
    lancamento: Uuid,
    pagos: &BTreeMap<Uuid, i64>,
    retidos: &[Retido],
    dia: Dia,
    acao: &'static str,
    alvo: (&'static str, Uuid),
) -> Resposta<(Uuid, usize)> {
    let ids: Vec<Uuid> = pagos.keys().copied().collect();
    let linhas: Vec<Linha> = sqlx::query_as(
        "select id, paciente_id, valor, desconto, fechamento_id is not null as fechada from producao \
         where id = any($1) and convenio_id = $2 and situacao in ('aguarda','glosa') and lancamento_id is \
         null order by id for update",
    )
    .bind(&ids)
    .bind(convenio)
    .fetch_all(&mut **tx)
    .await?;
    if linhas.len() != pagos.len() {
        return Err(mudou());
    }
    let total: i64 = pagos.values().sum();
    let deviam: i64 = linhas.iter().map(|l| l.valor.max(pagos[&l.id])).sum();
    let retido: i64 = retidos.iter().map(|r| r.valor).sum();
    let caiu = total - retido;
    let achado = do_extrato(tx, convenio, caiu, dia).await?;
    let lancamento = achado.map_or(lancamento, |a| a.0);
    let d = json!({ "quantos": linhas.len(), "valor": total, "a_menos": deviam - total, "retido": retido, "lancamento_id": lancamento });
    // A primeira linha do histórico dá nome ao passo inteiro: o caixa escreve a dele depois.
    auditoria::registra(tx, s, acao, alvo.0, Some(alvo.1), Some(d)).await?;
    if achado.is_none() {
        sqlx::query(
            "insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, desconto, vence_em, \
             dia, paciente_id, convenio_id, criado_por) \
             select $1, $2, 'entrada', left(v.nome || ', ' || case when $5 = 1 then '1 atendimento' else $5 || \
             ' atendimentos' end, 200), 'atendimentos', $6, $7, $8, $8, $9, v.id, $4 \
             from convenios v where v.id = $3",
        )
        .bind(s.clinica.id)
        .bind(lancamento)
        .bind(convenio)
        .bind(s.usuario)
        .bind(i32::try_from(linhas.len()).unwrap_or(0))
        .bind(caiu)
        .bind(deviam - total)
        .bind(dia)
        .bind((linhas.len() == 1).then(|| linhas[0].paciente_id))
        .execute(&mut **tx)
        .await
        .map_err(|e| traduz(e.into()))?;
    }
    let (mut valores, mut faltas) = (vec![], vec![]);
    for l in &linhas {
        let pago = pagos[&l.id];
        // Repassada por valor fixo não muda de valor: a diferença fica só na fila do que foi negado.
        if l.fechada {
            valores.push(l.valor);
            faltas.push(0);
        } else {
            valores.push(l.valor.max(pago));
            faltas.push((l.valor - pago).max(0));
        }
        if l.desconto > pago && !l.fechada {
            return Err(Erro::invalido(
                "desconto_maior",
                "O que veio não cobre o desconto lançado num destes \
             atendimentos. Acerte o desconto antes.",
            ));
        }
    }
    sqlx::query(
        "update producao p set lancamento_id = $1, versao = p.versao + 1, valor = x.valor, abatido = \
         p.abatido + x.falta, desconto = p.desconto + x.falta, \
            desconto_nome = case when x.falta > 0 then coalesce(p.desconto_nome, 'Abatido no pagamento') \
            else p.desconto_nome end \
         from unnest($2::uuid[], $3::bigint[], $4::bigint[]) x(id, valor, falta) where p.id = x.id",
    )
    .bind(lancamento)
    .bind(linhas.iter().map(|l| l.id).collect::<Vec<_>>())
    .bind(valores)
    .bind(faltas)
    .execute(&mut **tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    // Quem já estava na fila sai dela quando a linha é paga. O que veio curto agora entra com nome próprio.
    let da_fila: Vec<Uuid> = sqlx::query_scalar(
        "select producao_id from glosas where producao_id = any($1) \
     and situacao in ('aberta','recorrida','perdida') and origem_id is null",
    )
    .bind(&ids)
    .fetch_all(&mut **tx)
    .await?;
    if let Some((_, quando)) = achado {
        producao::recebe(tx, lancamento, total, 0, quando).await?;
    } else {
        caixa::confirma_em(tx, s, lancamento, &Confirmar::nova(1, "convenio".into(), 0), Some(dia)).await?;
    }
    retem(tx, s, convenio, lancamento, retidos, achado.map_or(dia, |a| a.1)).await?;
    let curtas: Vec<(Uuid, i64)> = linhas
        .iter()
        .map(|l| (l.id, l.valor - pagos[&l.id]))
        .filter(|(i, f)| *f > 0 && !da_fila.contains(i))
        .collect();
    if !curtas.is_empty() {
        glosas::nasce(tx, s, convenio, &curtas, "pagou_menos", None, dia, Some(lancamento)).await?;
    }
    Ok((lancamento, curtas.len()))
}

#[derive(Deserialize)]
pub struct Negar {
    producao: Vec<Uuid>,
    motivo: String,
    texto: Option<String>,
    /// O dia em que a clínica soube: é dele que o prazo conta.
    soube_em: Option<Dia>,
}

/// `POST /convenios/{id}/negar`: o convênio não vai pagar, e disse por quê.
pub async fn nega(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(convenio): Caminho<Uuid>,
    Corpo(n): Corpo<Negar>,
) -> Resposta<Json<Value>> {
    exige(&s, NEGA)?;
    confere_lote(n.producao.len())?;
    glosas::confere_motivo(&n.motivo)?;
    let porque = texto(n.texto, 300, "Motivo")?;
    if n.motivo == "outro" && porque.is_none() {
        return Err(Erro::invalido("falta_motivo", "Escreva o que o convênio disse."));
    }
    let mut tx = app.tx(&s).await?;
    existe(&mut tx, convenio).await?;
    let soube = ja_foi(n.soube_em, hoje(&mut tx, &s).await?)?;
    let linhas: Vec<(Uuid, i64)> = sqlx::query_as(
        "select id, valor - abatido from producao where id = any($1) and convenio_id = $2 and situacao = \
         'aguarda' and lancamento_id is null and valor > 0 order by id for update",
    )
    .bind(&n.producao)
    .bind(convenio)
    .fetch_all(&mut *tx)
    .await?;
    if linhas.len() != n.producao.len() {
        return Err(mudou());
    }
    let d = json!({ "quantos": linhas.len(), "valor": linhas.iter().map(|l| l.1).sum::<i64>(), "motivo": n.motivo });
    auditoria::registra(&mut tx, &s, "negou", "convenio", Some(convenio), Some(d)).await?;
    // A fila primeiro: a linha que vira glosa sem ela entraria sozinha, sem o motivo certo.
    let ate =
        glosas::nasce(&mut tx, &s, convenio, &linhas, &n.motivo, porque.as_deref(), soube, None).await?;
    sqlx::query(
        "update producao set situacao = 'glosa', explicacao = coalesce($2, explicacao), versao = \
     versao + 1 where id = any($1)",
    )
    .bind(&n.producao)
    .bind(porque)
    .execute(&mut *tx)
    .await?;
    avisa(&mut tx, convenio).await?;
    tx.commit().await?;
    Ok(Json(json!({ "quantos": linhas.len(), "contesta_ate": ate })))
}

#[derive(Deserialize)]
pub struct Cobrar {
    /// O grupo de visitas, como veio em `soltas`: o texto da ficha e o tipo.
    texto: Option<String>,
    tipo_id: Uuid,
    mes: Option<Mes>,
    /// Quem paga e que serviço é. Os dois ficam aprendidos.
    convenio_id: Option<Uuid>,
    procedimento_id: Option<Uuid>,
    /// Este tipo não se cobra de convênio nenhum.
    #[serde(default)]
    nao_cobra: bool,
}

/// `POST /convenios/cobrar`: as visitas que acabaram sem virar conta. A resposta vale daqui para a frente.
pub async fn cobra(State(app): State<App>, Quem(s): Quem, Corpo(n): Corpo<Cobrar>) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarFaturamento)?;
    let mut tx = app.tx(&s).await?;
    if n.nao_cobra {
        let nome: Option<i32> = sqlx::query_scalar(
            "update tipos_atendimento set fora_do_convenio = true, \
         versao = versao + 1 where id = $1 returning avisa('bloqueio', id, versao)",
        )
        .bind(n.tipo_id)
        .fetch_optional(&mut *tx)
        .await?;
        nome.ok_or(Erro::NaoEncontrado)?;
        auditoria::registra(&mut tx, &s, "nao_cobra", "tipo", Some(n.tipo_id), None).await?;
        avisa(&mut tx, n.tipo_id).await?;
        tx.commit().await?;
        return Ok(Json(json!({ "quantos": 0 })));
    }
    let (Some(convenio), Some(procedimento)) = (n.convenio_id, n.procedimento_id) else {
        return Err(Erro::invalido("falta_escolher", "Diga o convênio e o serviço."));
    };
    existe(&mut tx, convenio).await?;
    let vale: bool = sqlx::query_scalar(
        "select exists (select 1 from procedimentos where id = $1 and \
     ativo) and exists (select 1 from tipos_atendimento where id = $2)",
    )
    .bind(procedimento)
    .bind(n.tipo_id)
    .fetch_one(&mut *tx)
    .await?;
    if !vale {
        return Err(Erro::NaoEncontrado);
    }
    sqlx::query(
        "update tipos_atendimento set procedimento_id = $2, versao = versao + 1 where id = $1 and \
     servico_do_tipo(clinica_id, id) is distinct from $2",
    )
    .bind(n.tipo_id)
    .bind(procedimento)
    .execute(&mut *tx)
    .await?;
    let escrito = texto(n.texto.clone(), 120, "Convênio")?;
    if let Some(t) = &escrito {
        vinculo::aprende(&mut tx, t, convenio).await?;
    }
    let visitas: Vec<Uuid> = sqlx::query_scalar(concat!(
        "with ",
        sem_conta!(),
        "select id from soltas where tipo_id = $3 and convenio_id = $4 and texto is not distinct from $5 \
         limit 1000"
    ))
    .bind(&s.clinica.fuso)
    .bind(n.mes)
    .bind(n.tipo_id)
    .bind(convenio)
    .bind(n.texto.as_deref())
    .fetch_all(&mut *tx)
    .await?;
    let nasceram: i64 = sqlx::query_scalar(
        "select count(produz_da_visita($1, x)) from unnest($2::uuid[]) \
     x",
    )
    .bind(s.clinica.id)
    .bind(&visitas)
    .fetch_one(&mut *tx)
    .await?;
    // As fichas com este nome ficam ligadas, depois da conta: a ligação troca o texto pelo nome do convênio. Se o
    // nome é de outro convênio, a resposta valeu só para estas visitas.
    if let Some(t) = &escrito {
        let dele: Option<Uuid> = sqlx::query_scalar("select convenio_do_texto($1, $2)")
            .bind(s.clinica.id)
            .bind(t)
            .fetch_one(&mut *tx)
            .await?;
        if dele == Some(convenio) {
            vinculo::liga(&mut tx, t, dele).await?;
        }
    }
    auditoria::registra(
        &mut tx,
        &s,
        "cobrou",
        "convenio",
        Some(convenio),
        Some(json!({ "quantos": nasceram })),
    )
    .await?;
    avisa(&mut tx, convenio).await?;
    tx.commit().await?;
    Ok(Json(json!({ "quantos": nasceram })))
}
