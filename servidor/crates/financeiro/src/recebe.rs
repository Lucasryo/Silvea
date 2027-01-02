//! O dinheiro que a pessoa entrega no balcão: numa conta só ou em várias juntas, inteiro, a menos ou a mais. O que falta
//! nunca some e nunca se cobra em dobro: fica numa conta aberta, ligada à que entrou. O que sobra é crédito da pessoa.

use std::collections::HashSet;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos, novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    balcao,
    caixa::{self, Confirmar, Lancamento, barra},
    credito,
    dinheiro::{TETO, reparte},
    extrato, producao, taxas,
    tipos::{Dia, com_historico, escrita, texto, traduz},
};

type Volta = Resposta<(StatusCode, Json<Value>)>;

#[derive(Deserialize)]
pub struct Receber {
    /// O id do pagamento. Mandar de novo o mesmo não recebe duas vezes.
    id: Option<Uuid>,
    /// Quanto entra agora, ou quanto cobrar.
    valor: i64,
    /// Sem isto, o nome do tipo de atendimento.
    descricao: Option<String>,
    /// Sem forma, vira cobrança a receber: é assim que nasce o QR do Pix.
    forma: Option<String>,
    /// O que a maquininha tirou. Sem dizer, no cartão vale a taxa combinada.
    taxa: Option<i64>,
    /// Atendimentos já lançados que o dinheiro cobre.
    #[serde(default)]
    feitos: Vec<Uuid>,
    /// Quantas cobranças e recebimentos deste horário a tela mostrava (`abertas` e `recebidas` com `daqui`). Num horário,
    /// obrigatório.
    vistos: Option<i64>,
    /// O dia em que o dinheiro entrou, quando não foi hoje. Só com `forma`.
    dia: Option<Dia>,
    /// Contas que já estavam abertas e que este dinheiro paga, da que vence antes para a que vence depois.
    #[serde(default)]
    contas: Vec<Aberta>,
    /// O que esta visita custa entra também. Sem dizer: só quando não veio `contas`.
    visita: Option<bool>,
    /// É outra coisa, e não paga esta visita: o preço dela continua a receber.
    #[serde(default)]
    a_parte: bool,
}

#[derive(Deserialize)]
struct Aberta {
    id: Uuid,
    versao: i32,
}

/// Duas pessoas no balcão, a mesma visita: a segunda não recebe de novo sem ver o que a primeira fez.
/// Quem chama já prendeu o horário.
async fn ninguem_mexeu(tx: &mut Tx, compromisso: Uuid, vistos: i64) -> Resposta<()> {
    let ha: i64 = sqlx::query_scalar(
        "select count(*) from lancamentos \
         where compromisso_id = $1 and tipo = 'entrada' and convenio_id is null and estorno_de is null \
           and (situacao = 'confirmado' or situacao = 'previsto' and parte_de is null)",
    )
    .bind(compromisso)
    .fetch_one(&mut **tx)
    .await?;
    if ha == vistos { Ok(()) } else { Err(mudou()) }
}

fn mudou() -> Erro {
    Erro::conflito(
        "balcao_mudou",
        "O dinheiro deste horário mudou enquanto você olhava. Confira antes de receber.",
    )
}

/// O Pix desta visita que já entrou no caixa pelo extrato, sem ninguém dizer de quem era: mesmo valor, com o nome da
/// pessoa ou de quem responde por ela, de cinco dias antes da visita a um mês e meio depois.
async fn do_extrato(tx: &mut Tx, fuso: &str, compromisso: Uuid, valor: i64) -> Resposta<Option<(Uuid, Dia)>> {
    let soltos: Vec<(Uuid, Dia, String, Vec<String>)> = sqlx::query_as(
        "select l.id, l.dia, l.descricao, array_remove(array[p.nome, p.nome_social, f.responsavel_nome, t.nome], null) \
         from compromissos c join pacientes p on p.id = c.paciente_id left join pacientes_ficha f on f.paciente_id = p.id \
         left join animais a on a.paciente_id = p.id left join tutores t on t.id = a.tutor_id \
         join lancamentos l on l.dia between (c.inicio at time zone $3)::date - 5 and (c.inicio at time zone $3)::date + 45 \
         where c.id = $1 and l.valor = $2 and l.tipo = 'entrada' and l.situacao = 'confirmado' and l.forma = 'pix' \
           and l.categoria = 'atendimentos' and l.paciente_id is null and l.convenio_id is null \
           and exists (select 1 from extrato_fechadas x where x.lancamento_id = l.id and x.vale and x.nasceu) \
           and not exists (select 1 from producao o where o.lancamento_id = l.id and o.situacao <> 'cancelado') \
           and not exists (select 1 from lancamentos d where (d.estorno_de = l.id or d.parte_de = l.id) and d.situacao <> 'cancelado') \
         order by abs(l.dia - (c.inicio at time zone $3)::date), l.id limit 100 for update of l",
    )
    .bind(compromisso)
    .bind(valor)
    .bind(fuso)
    .fetch_all(&mut **tx)
    .await?;
    Ok(soltos
        .into_iter()
        .find(|(_, _, texto, nomes)| nomes.iter().any(|n| extrato::paga_por(texto, n)))
        .map(|(id, dia, ..)| (id, dia)))
}

/// O mesmo pedido de novo, depois que ele achou o dinheiro no extrato: o pagamento não tem o id que a tela mandou.
async fn ja_do_extrato(
    tx: &mut Tx,
    compromisso: Uuid,
    valor: i64,
    feitos: &[Uuid],
) -> Resposta<Option<Uuid>> {
    Ok(sqlx::query_scalar(
        "select l.id from lancamentos l where l.compromisso_id = $1 and l.valor = $2 and l.situacao = 'confirmado' \
           and exists (select 1 from extrato_fechadas x where x.lancamento_id = l.id and x.vale and x.nasceu) \
           and (select count(*) from producao o where o.lancamento_id = l.id and o.id = any($3)) = $4",
    )
    .bind(compromisso)
    .bind(valor)
    .bind(feitos)
    .bind(i64::try_from(feitos.len()).unwrap_or(0))
    .fetch_optional(&mut **tx)
    .await?)
}

/// `POST /balcao/{compromisso_id}`: cobra ou recebe por este horário.
pub async fn na_visita(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(compromisso): Caminho<Uuid>,
    Corpo(r): Corpo<Receber>,
) -> Volta {
    let (mut r, entrou) = confere(&s, r)?;
    let vistos = r.vistos.ok_or_else(|| {
        Erro::invalido("falta_vistos", "Esta tela está velha. Atualize a página e receba de novo.")
    })?;
    let id = r.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    // Trava antes de olhar: dois balcões juntos, ou o celular da pessoa no mesmo instante, não cobram duas vezes.
    let paciente: Uuid =
        sqlx::query_scalar("select paciente_id from compromissos where id = $1 for no key update")
            .bind(compromisso)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    if let Some(ja) = ja_feito(&mut tx, &s, id, &r.contas, Some(compromisso)).await? {
        return Ok((StatusCode::OK, Json(ja)));
    }
    // Só procura no extrato o que diz qual atendimento paga, e paga inteiro: sem isso, seria palpite sobre dinheiro.
    let pix = entrou.as_ref().is_some_and(Confirmar::e_pix) && !r.feitos.is_empty() && r.contas.is_empty();
    if pix && let Some(l) = ja_do_extrato(&mut tx, compromisso, r.valor, &r.feitos).await? {
        let l = caixa::le(&mut tx, &s.clinica.fuso, l).await?;
        return Ok((StatusCode::OK, Json(credito::com_o_resto(&mut tx, &l).await?)));
    }
    ninguem_mexeu(&mut tx, compromisso, vistos).await?;
    let feitos = soma_dos_feitos(&mut tx, paciente, &r.feitos).await?;
    if pix
        && feitos == r.valor
        && let Some((l, dia)) = do_extrato(&mut tx, &s.clinica.fuso, compromisso, r.valor).await?
    {
        let d = json!({ "valor": r.valor, "balcao": true, "do_extrato": true });
        auditoria::registra(&mut tx, &s, "recebeu", "caixa", Some(l), Some(d)).await?;
        sqlx::query(
            "update lancamentos l set paciente_id = c.paciente_id, compromisso_id = c.id, versao = l.versao + 1 \
             from compromissos c where l.id = $1 and c.id = $2",
        )
        .bind(l)
        .bind(compromisso)
        .execute(&mut *tx)
        .await?;
        producao::cobre(&mut tx, l, r.valor, &r.feitos).await?;
        producao::recebe(&mut tx, l, r.valor, 0, dia).await?;
        let l = caixa::le(&mut tx, &s.clinica.fuso, l).await?;
        eventos::publica(&mut tx, s.clinica.id, "caixa", l.id, l.versao).await?;
        let v = credito::com_o_resto(&mut tx, &l).await?;
        tx.commit().await?;
        return Ok((StatusCode::CREATED, Json(v)));
    }
    let nova = if r.a_parte {
        Some(r.valor)
    } else if !r.visita.unwrap_or(r.contas.is_empty()) {
        None
    } else if feitos > 0 {
        Some(feitos)
    } else {
        // O preço só vale enquanto ninguém lançou nada deste horário. Depois, o dinheiro paga o que ficou aberto dele.
        let v = balcao::da_visita(&mut tx, &s.clinica.fuso, compromisso).await?.ok_or(Erro::NaoEncontrado)?;
        let preco = v["preco"].as_i64().filter(|_| v["convenio"].is_null());
        if preco.is_none() && r.contas.is_empty() {
            r.contas = daqui(&v, entrou.is_none().then_some(r.valor));
        }
        // A consulta que acabou já virou atendimento a receber. Quem paga o preço dela paga esse atendimento, mesmo sem dizer
        // qual: a tela aberta antes do fim ainda não o mostrava, e sem isto ele seria cobrado de novo.
        if preco.is_some() && r.contas.is_empty() {
            let f = v["feitos"].as_array().map(Vec::as_slice).unwrap_or_default();
            if f.iter().filter_map(|x| x["valor"].as_i64()).sum::<i64>() == preco.unwrap_or(0) {
                r.feitos = f.iter().filter_map(|x| x["id"].as_str()?.parse().ok()).collect();
            }
        }
        preco.or_else(|| r.contas.is_empty().then_some(r.valor))
    };
    let onde = Onde { paciente, compromisso: (!r.a_parte).then_some(compromisso) };
    segue(tx, &s, id, &onde, r, entrou, nova).await
}

/// `POST /balcao/paciente/{paciente_id}`: o mesmo, para quem veio pagar e não tem horário na agenda.
pub async fn da_pessoa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(r): Corpo<Receber>,
) -> Volta {
    let (r, entrou) = confere(&s, r)?;
    let id = r.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    sqlx::query("select 1 from pacientes where id = $1 for no key update")
        .bind(paciente)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    if let Some(ja) = ja_feito(&mut tx, &s, id, &r.contas, None).await? {
        return Ok((StatusCode::OK, Json(ja)));
    }
    let feitos = soma_dos_feitos(&mut tx, paciente, &r.feitos).await?;
    // O dinheiro do atendimento lançado fica na visita dele.
    let compromisso: Option<Uuid> = sqlx::query_scalar(
        "select min(compromisso_id::text)::uuid from producao where id = any($1) having count(distinct compromisso_id) = 1",
    )
    .bind(&r.feitos)
    .fetch_optional(&mut *tx)
    .await?
    .flatten();
    let nova = if feitos > 0 { Some(feitos) } else { r.contas.is_empty().then_some(r.valor) };
    segue(tx, &s, id, &Onde { paciente, compromisso }, r, entrou, nova).await
}

/// O que este horário deixou aberto. Para cobrar, uma conta só, em que o valor caiba.
fn daqui(v: &Value, cobra: Option<i64>) -> Vec<Aberta> {
    let abertas = v["abertas"].as_array().map(Vec::as_slice).unwrap_or_default().iter();
    let daqui =
        abertas.filter(|a| a["daqui"] == true && cobra.is_none_or(|c| a["valor"].as_i64() >= Some(c)));
    let certas = daqui.filter_map(|a| {
        Some(Aberta {
            id: a["id"].as_str()?.parse().ok()?,
            versao: i32::try_from(a["versao"].as_i64()?).ok()?,
        })
    });
    certas.take(if cobra.is_some() { 1 } else { 60 }).collect()
}

struct Onde {
    paciente: Uuid,
    compromisso: Option<Uuid>,
}

fn confere(s: &Sessao, mut r: Receber) -> Resposta<(Receber, Option<Confirmar>)> {
    balcao::exige(s)?;
    if !(1..=TETO).contains(&r.valor) {
        return Err(Erro::invalido("valor_invalido", "Confira o valor."));
    }
    if r.feitos.len() > 50 {
        return Err(Erro::invalido("producao_invalida", "São atendimentos demais para um pagamento."));
    }
    if r.contas.len() > 60 {
        return Err(Erro::invalido("contas_demais", "São contas demais para um pagamento."));
    }
    if r.a_parte && !(r.contas.is_empty() && r.feitos.is_empty()) {
        return Err(Erro::invalido("contas_misturadas", "Receba a outra cobrança sozinha."));
    }
    r.descricao = texto(r.descricao, 200, "Descrição")?.filter(|d| d.chars().count() >= 2);
    let entrou =
        r.forma.take().map(|forma| Confirmar { versao: 1, forma, taxa: r.taxa, valor: None, dia: r.dia });
    if let Some(c) = &entrou {
        c.confere()?;
    } else if r.contas.len() > 1 || (r.contas.len() == 1 && (r.visita == Some(true) || !r.feitos.is_empty()))
    {
        return Err(Erro::invalido("um_codigo_por_conta", "O código Pix é de uma conta por vez."));
    }
    Ok((r, entrou))
}

/// O mesmo pedido de novo, por queda de rede ou dois toques: devolve o que o primeiro fez.
async fn ja_feito(
    tx: &mut Tx,
    s: &Sessao,
    id: Uuid,
    contas: &[Aberta],
    compromisso: Option<Uuid>,
) -> Resposta<Option<Value>> {
    let contas: Vec<Uuid> = contas.iter().map(|c| c.id).collect();
    let ja: Option<Uuid> = sqlx::query_scalar(
        "select a.alvo_id from auditoria a where a.alvo = 'caixa' and a.detalhe ->> 'pedido' = $1::text \
           and a.alvo_id in (select unnest($2::uuid[]) union select l.id from lancamentos l where l.compromisso_id = $3) \
         union all select l.id from lancamentos l where l.id = $1 limit 1",
    )
    .bind(id)
    .bind(contas)
    .bind(compromisso)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(ja) = ja else { return Ok(None) };
    let l = caixa::le(tx, &s.clinica.fuso, ja).await?;
    Ok(Some(credito::com_o_resto(tx, &l).await?))
}

/// Quanto valem os atendimentos pedidos. Um que já se pagou recusa o pedido: a pessoa não paga o mesmo duas vezes.
async fn soma_dos_feitos(tx: &mut Tx, paciente: Uuid, feitos: &[Uuid]) -> Resposta<i64> {
    if feitos.is_empty() {
        return Ok(0);
    }
    let (soma, livres): (i64, i64) = sqlx::query_as(
        "select coalesce(sum(valor), 0)::bigint, count(*) from producao where id = any($1) and paciente_id = $2 \
           and lancamento_id is null and situacao in ('aguarda','glosa')",
    )
    .bind(feitos)
    .bind(paciente)
    .fetch_one(&mut **tx)
    .await?;
    if livres == i64::try_from(feitos.iter().collect::<HashSet<_>>().len()).unwrap_or(0) {
        Ok(soma)
    } else {
        Err(mudou())
    }
}

/// As contas abertas que o dinheiro paga, presas e conferidas, da mais antiga para a mais nova.
async fn prende(tx: &mut Tx, s: &Sessao, onde: &Onde, contas: &[Aberta]) -> Resposta<Vec<Lancamento>> {
    let ids: Vec<Uuid> = contas.iter().map(|c| c.id).collect();
    sqlx::query("select 1 from lancamentos where id = any($1) order by id for update")
        .bind(&ids)
        .execute(&mut **tx)
        .await?;
    let mut v = Vec::with_capacity(contas.len());
    for c in contas {
        let l = caixa::le(tx, &s.clinica.fuso, c.id).await?;
        if l.de_quem() != Some(onde.paciente) {
            return Err(Erro::NaoEncontrado);
        }
        if !l.do_balcao() {
            return Err(Erro::SemAcesso);
        }
        if l.situacao != "previsto" || l.versao != c.versao {
            return Err(barra(&l, c.versao));
        }
        if v.iter().any(|x: &Lancamento| x.id == l.id) {
            return Err(Erro::invalido("contas_misturadas", "A mesma conta veio duas vezes."));
        }
        v.push(l);
    }
    v.sort_by_key(|l| (l.vence(), l.parcela, l.id));
    Ok(v)
}

/// A conta nova desta visita, ou da outra coisa que se cobra aqui. A da visita que ainda vem vence no dia dela: o sinal
/// entra hoje, e o que falta só se deve depois.
async fn lanca(
    tx: &mut Tx,
    s: &Sessao,
    id: Uuid,
    onde: &Onde,
    descricao: Option<String>,
    valor: i64,
) -> Resposta<()> {
    escrita(
        concat!(
            "with m as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, \
                          paciente_id, compromisso_id, criado_por) \
                        select $1, $3, 'entrada', coalesce($5, (select t.nome from compromissos c \
                            join tipos_atendimento t on t.id = c.tipo_id where c.id = $4), 'Pagamento'), \
                          'atendimentos', $6, h.vence, h.vence, $8, $4, $2 \
                        from (select vence_na_visita($4, (now() at time zone $7)::date) as vence) h \
                        returning id, versao, jsonb_build_object('tipo', tipo, 'valor', valor, 'vence_em', vence_em, \
                          'balcao', true) as detalhe)",
            com_historico!("lancou", "caixa")
        ),
        s,
    )
    .bind(id)
    .bind(onde.compromisso)
    .bind(descricao)
    .bind(valor)
    .bind(&s.clinica.fuso)
    .bind(onde.paciente)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    Ok(())
}

async fn segue(
    mut tx: Tx,
    s: &Sessao,
    id: Uuid,
    onde: &Onde,
    r: Receber,
    entrou: Option<Confirmar>,
    nova: Option<i64>,
) -> Volta {
    let abertas = prende(&mut tx, s, onde, &r.contas).await?;
    let Some(c) = entrou else {
        return cobra(tx, s, id, onde, r, nova, abertas.into_iter().next()).await;
    };
    let mut contas: Vec<(Uuid, i32, i64)> = abertas.iter().map(|l| (l.id, l.versao, l.valor)).collect();
    // Dá nome ao passo antes do lançamento, senão a história diria só que foi lançado.
    let primeira = contas.first().map_or(id, |c| c.0);
    sqlx::query("select nomeia_passo('recebeu', 'caixa', $1)").bind(primeira).execute(&mut *tx).await?;
    if let Some(valor) = nova {
        lanca(&mut tx, s, id, onde, r.descricao, valor).await?;
        if !r.feitos.is_empty() {
            producao::cobre(&mut tx, id, valor, &r.feitos).await?;
        }
        contas.push((id, 1, valor));
    }
    // A mais antiga se paga primeiro. O que sobra depois da última é da pessoa.
    let mut resta = r.valor;
    let mut pagas: Vec<(Uuid, i32, i64)> = vec![];
    for &(id, versao, valor) in &contas {
        let agora = valor.min(resta);
        if agora > 0 {
            pagas.push((id, versao, agora));
            resta -= agora;
        }
    }
    if let Some(ultima) = pagas.last_mut() {
        ultima.2 += resta;
    }
    let valores: Vec<i64> = pagas.iter().map(|p| p.2).collect();
    let taxa = taxas::desta_venda(&mut tx, &c.forma, r.valor, c.taxa).await?;
    let taxas = reparte(taxa, r.valor, &valores);
    for (&(id, versao, valor), taxa) in pagas.iter().zip(taxas) {
        let l = caixa::le(&mut tx, &s.clinica.fuso, id).await?;
        let certo =
            Confirmar { versao, forma: c.forma.clone(), taxa: Some(taxa), valor: Some(valor), dia: c.dia };
        credito::quita(&mut tx, s, &l, &certo).await?;
    }
    if !r.contas.is_empty() {
        let d = json!({ "valor": r.valor, "contas": contas.len(), "balcao": true, "pedido": id });
        auditoria::registra(&mut tx, s, "recebeu", "caixa", Some(primeira), Some(d)).await?;
    }
    let l = caixa::le(&mut tx, &s.clinica.fuso, primeira).await?;
    let mut v = credito::com_o_resto(&mut tx, &l).await?;
    v["credito"] = json!(resta);
    v["pagas"] = pagas.iter().map(|p| json!({ "id": p.0, "valor": p.2 })).collect();
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

/// Sem forma, a conta fica a receber, e o código sai dela. Cobrar só uma parte reparte a conta, e as duas ficam abertas.
async fn cobra(
    mut tx: Tx,
    s: &Sessao,
    id: Uuid,
    onde: &Onde,
    r: Receber,
    nova: Option<i64>,
    aberta: Option<Lancamento>,
) -> Volta {
    let (qual, conta) = match (aberta, nova) {
        (Some(l), _) => {
            if r.valor > l.valor {
                return Err(Erro::invalido("valor_maior", "Esta conta é menor. Cobre até o valor dela."));
            }
            let d = json!({ "valor": r.valor, "conta": l.valor, "balcao": true, "pedido": id });
            auditoria::registra(&mut tx, s, "lancou", "caixa", Some(l.id), Some(d)).await?;
            (l.id, l.valor)
        }
        (None, nova) => {
            // Quem cobra a mais decidiu o preço agora: a conta nasce com ele.
            let valor = nova.unwrap_or(r.valor).max(r.valor);
            lanca(&mut tx, s, id, onde, r.descricao, valor).await?;
            if !r.feitos.is_empty() {
                producao::cobre(&mut tx, id, valor, &r.feitos).await?;
            }
            (id, valor)
        }
    };
    if r.valor < conta {
        credito::parte(&mut tx, s.clinica.id, qual, r.valor).await?;
        let versao: i32 = sqlx::query_scalar("select versao from lancamentos where id = $1")
            .bind(qual)
            .fetch_one(&mut *tx)
            .await?;
        eventos::publica(&mut tx, s.clinica.id, "caixa", qual, versao).await?;
    }
    let l = caixa::le(&mut tx, &s.clinica.fuso, qual).await?;
    let v = credito::com_o_resto(&mut tx, &l).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}
