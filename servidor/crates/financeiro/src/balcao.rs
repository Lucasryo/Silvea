//! Receber de quem está na frente: o que este paciente deve hoje, e o dinheiro que ele entrega. É da recepção, que
//! não vê o caixa da clínica. Tudo sai de um horário da agenda, e nada aqui mexe em conta de convênio.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos, novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use crate::{
    caixa::{self, Confirmar, Lancamento},
    dinheiro::TETO,
    extrato, producao,
    tipos::{Dia, com_historico, escrita, texto, traduz},
};

pub fn exige(s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::ReceberNoBalcao).or_else(|_| s.exige(Permissao::EditarFinanceiro))
}

/// `GET /balcao/{compromisso_id}`: o que falta receber, o que já entrou hoje e quanto custa esta visita.
pub async fn ve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(compromisso): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    exige(&s)?;
    let mut tx = app.tx(&s).await?;
    let v = da_visita(&mut tx, &s.clinica.fuso, compromisso).await?;
    tx.commit().await?;
    v.map(Json).ok_or(Erro::NaoEncontrado)
}

/// A conta de um horário. É a mesma no balcão e no celular do paciente, para os dois nunca dizerem valores diferentes.
pub async fn da_visita(tx: &mut Tx, fuso: &str, compromisso: Uuid) -> Resposta<Option<Value>> {
    let v: Option<J<Value>> = sqlx::query_scalar(
        "with c as (select c.id, c.paciente_id, t.nome as tipo, coalesce(pt.preco, t.preco) as preco, \
             case when not c.particular then coalesce(v.nome, nullif(p.convenio, 'Particular')) end as convenio, coalesce(p.nome_social, p.nome) as nome, \
             (now() at time zone $2)::date as hoje, \
             (exists (select 1 from pacote_usos u where u.compromisso_id = c.id and u.vale) or c.convenio_id is null \
                and not paga_sem_pacote(c.clinica_id, c.id, c.paciente_id, (c.inicio at time zone $2)::date) and exists (select 1 from pacotes k \
                where k.paciente_id = c.paciente_id and k.vale and k.parado_em is null and (k.tipo_id is null or k.tipo_id = c.tipo_id) \
                  and (k.validade is null or k.validade >= (c.inicio at time zone $2)::date) \
                  and k.antes + (select count(*) from pacote_usos u where u.pacote_id = k.id and u.vale) < k.total)) as no_pacote \
           from compromissos c join pacientes p on p.id = c.paciente_id join tipos_atendimento t on t.id = c.tipo_id \
             left join profissional_tipos pt on pt.tipo_id = c.tipo_id and pt.profissional_id = c.profissional_id \
             left join convenios v on v.id = c.convenio_id where c.id = $1), \
           l as (select l.*, l.vence_em < c.hoje as atrasado, l.compromisso_id is not distinct from c.id as daqui \
             from c join lancamentos l on l.paciente_id = c.paciente_id \
             where l.tipo = 'entrada' and l.convenio_id is null and l.estorno_de is null and l.credito_de is null and ( \
               (l.situacao = 'previsto' and l.parte_de is null and (l.compromisso_id = c.id or l.vence_em <= c.hoje)) \
               or (l.situacao = 'confirmado' and (l.compromisso_id = c.id or l.dia = c.hoje)))), \
           f as (select o.id, r.nome, o.valor - o.abatido as valor from c join producao o on o.compromisso_id = c.id \
             join procedimentos r on r.id = o.procedimento_id \
             where o.situacao = 'aguarda' and o.lancamento_id is null and o.convenio_id is null and o.pacote_uso_id is null) \
         select jsonb_build_object('paciente', jsonb_build_object('id', c.paciente_id, 'nome', c.nome), 'tipo', c.tipo, \
           'convenio', c.convenio, 'no_pacote', c.no_pacote, 'tem_pix', exists (select 1 from pix_recebe), \
           'abertas', coalesce((select jsonb_agg(jsonb_build_object('id', l.id, 'descricao', l.descricao, 'valor', l.valor, \
               'vence_em', l.vence_em, 'atrasado', l.atrasado, 'parcela', l.parcela, 'parcelas', l.parcelas, \
               'versao', l.versao, 'daqui', l.daqui, 'usa_credito', exists (select 1 from lancamentos x where x.id = l.id and x.parte_de is null) \
                 and not exists (select 1 from clube_mensalidades m where m.lancamento_id = l.id)) order by not l.daqui, l.vence_em, l.id) \
             from l where l.situacao = 'previsto'), '[]'), \
           'recebidas', coalesce((select jsonb_agg(jsonb_build_object('id', l.id, 'descricao', l.descricao, 'valor', l.valor, \
               'devolvido', (select coalesce(sum(d.valor), 0) from lancamentos d where d.estorno_de = l.id and d.situacao = 'confirmado'), \
               'daqui', l.daqui, 'forma', l.forma, 'quando', l.confirmado_em) order by l.confirmado_em) \
             from l where l.situacao = 'confirmado'), '[]'), \
           'credito', credito_da_pessoa(c.paciente_id), \
           'feitos', coalesce((select jsonb_agg(to_jsonb(f) order by f.nome, f.id) from f), '[]'), \
           'preco', case when not exists (select 1 from l where l.daqui) and not c.no_pacote then nullif(c.preco, 0) end) from c",
    )
    .bind(compromisso)
    .bind(fuso)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(v.map(|J(v)| v))
}

#[derive(Deserialize)]
pub struct Receber {
    /// O id do pagamento. Mandar de novo o mesmo não recebe duas vezes.
    id: Option<Uuid>,
    valor: i64,
    /// Sem isto, o nome do tipo de atendimento.
    descricao: Option<String>,
    /// Sem forma, vira cobrança a receber: é assim que nasce o QR do Pix.
    forma: Option<String>,
    #[serde(default)]
    taxa: i64,
    /// Atendimentos já lançados neste horário que o dinheiro cobre.
    #[serde(default)]
    feitos: Vec<Uuid>,
    /// Quantas cobranças e recebimentos deste horário a tela mostrava (`abertas` e `recebidas` com `daqui`).
    vistos: Option<i64>,
}

/// Duas pessoas no balcão, a mesma visita: a segunda não recebe de novo sem ver o que a primeira fez.
async fn ninguem_mexeu(tx: &mut Tx, compromisso: Uuid, id: Uuid, vistos: i64) -> Resposta<()> {
    // Trava em um comando e conta em outro: quem esperou precisa ler o que a outra gravou.
    sqlx::query("select 1 from compromissos where id = $1 for no key update")
        .bind(compromisso)
        .execute(&mut **tx)
        .await?;
    let (ha, repetido): (i64, bool) = sqlx::query_as(
        "select count(*), coalesce(bool_or(id = $2), false) from lancamentos \
         where compromisso_id = $1 and tipo = 'entrada' and convenio_id is null and estorno_de is null \
           and (situacao = 'confirmado' or situacao = 'previsto' and parte_de is null)",
    )
    .bind(compromisso)
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    // O mesmo pedido de novo, por queda de rede, segue e acha o que já fez.
    if repetido || ha == vistos {
        Ok(())
    } else {
        Err(Erro::conflito(
            "balcao_mudou",
            "O dinheiro deste horário mudou enquanto você olhava. Confira antes de receber.",
        ))
    }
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
pub async fn recebe(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(compromisso): Caminho<Uuid>,
    Corpo(r): Corpo<Receber>,
) -> Resposta<(StatusCode, Json<Lancamento>)> {
    exige(&s)?;
    if !(1..=TETO).contains(&r.valor) {
        return Err(Erro::invalido("valor_invalido", "Confira o valor."));
    }
    if r.feitos.len() > 50 {
        return Err(Erro::invalido("producao_invalida", "São atendimentos demais para um pagamento."));
    }
    let descricao = texto(r.descricao, 200, "Descrição")?.filter(|d| d.chars().count() >= 2);
    let entrou = r.forma.map(|f| Confirmar::nova(1, f, r.taxa));
    if let Some(c) = &entrou {
        c.confere()?;
    }
    let id = r.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    // Só procura no extrato o que diz qual atendimento paga: sem isso, seria palpite sobre dinheiro.
    let pix = entrou.as_ref().is_some_and(Confirmar::e_pix) && !r.feitos.is_empty();
    if pix && let Some(l) = ja_do_extrato(&mut tx, compromisso, r.valor, &r.feitos).await? {
        return Ok((StatusCode::OK, Json(caixa::le(&mut tx, &s.clinica.fuso, l).await?)));
    }
    if let Some(v) = r.vistos {
        ninguem_mexeu(&mut tx, compromisso, id, v).await?;
    }
    if pix && let Some((l, dia)) = do_extrato(&mut tx, &s.clinica.fuso, compromisso, r.valor).await? {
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
        tx.commit().await?;
        return Ok((StatusCode::CREATED, Json(l)));
    }
    if entrou.is_some() {
        // Dá nome ao passo antes do lançamento, senão a história diria só que foi lançado.
        sqlx::query("select nomeia_passo('recebeu', 'caixa', $1)").bind(id).execute(&mut *tx).await?;
    }
    let nova = escrita(
        concat!(
            "with m as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, \
                          paciente_id, compromisso_id, criado_por) \
                        select $1, $3, 'entrada', coalesce($5, t.nome), 'atendimentos', $6, h.hoje, h.hoje, c.paciente_id, c.id, $2 \
                        from compromissos c join tipos_atendimento t on t.id = c.tipo_id, \
                          (select (now() at time zone $7)::date as hoje) h where c.id = $4 \
                        on conflict (clinica_id, id) do nothing \
                        returning id, versao, jsonb_build_object('tipo', tipo, 'valor', valor, 'vence_em', vence_em, \
                          'balcao', true) as detalhe)",
            com_historico!("lancou", "caixa")
        ),
        &s,
    )
    .bind(id)
    .bind(compromisso)
    .bind(descricao)
    .bind(r.valor)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    if nova.is_none() {
        // Dois cliques: o segundo encontra o que o primeiro fez. Horário de outra casa não acha nada.
        let ja = caixa::le(&mut tx, &s.clinica.fuso, id).await?;
        return Ok((StatusCode::OK, Json(ja)));
    }
    if !r.feitos.is_empty() {
        producao::cobre(&mut tx, id, r.valor, &r.feitos).await?;
    }
    let l = match entrou {
        Some(c) => caixa::confirma_em(&mut tx, &s, id, &c, None).await?,
        None => caixa::le(&mut tx, &s.clinica.fuso, id).await?,
    };
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(l)))
}
