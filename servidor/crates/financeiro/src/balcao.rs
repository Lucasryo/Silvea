//! Receber de quem está na frente: o que este paciente deve hoje, e o dinheiro que ele entrega. É da recepção, que
//! não vê o caixa da clínica. Tudo sai de um horário da agenda, e nada aqui mexe em conta de convênio.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::types::Json as J;
use uuid::Uuid;

use crate::{
    caixa::{self, Confirmar, Lancamento},
    dinheiro::TETO,
    producao,
    tipos::{com_historico, escrita, texto, traduz},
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
    let v: Option<J<Value>> = sqlx::query_scalar(
        "with c as (select c.id, c.paciente_id, t.nome as tipo, coalesce(pt.preco, t.preco) as preco, \
             coalesce(v.nome, nullif(p.convenio, 'Particular')) as convenio, coalesce(p.nome_social, p.nome) as nome, \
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
             where l.tipo = 'entrada' and l.convenio_id is null and l.estorno_de is null and ( \
               (l.situacao = 'previsto' and l.parte_de is null and (l.compromisso_id = c.id or l.vence_em <= c.hoje)) \
               or (l.situacao = 'confirmado' and (l.compromisso_id = c.id or l.dia = c.hoje)))), \
           f as (select o.id, r.nome, o.valor - o.desconto as valor from c join producao o on o.compromisso_id = c.id \
             join procedimentos r on r.id = o.procedimento_id \
             where o.situacao = 'aguarda' and o.lancamento_id is null and o.convenio_id is null and o.pacote_uso_id is null) \
         select jsonb_build_object('paciente', jsonb_build_object('id', c.paciente_id, 'nome', c.nome), 'tipo', c.tipo, \
           'convenio', c.convenio, 'no_pacote', c.no_pacote, 'tem_pix', exists (select 1 from pix_recebe), \
           'abertas', coalesce((select jsonb_agg(jsonb_build_object('id', l.id, 'descricao', l.descricao, 'valor', l.valor, \
               'vence_em', l.vence_em, 'atrasado', l.atrasado, 'parcela', l.parcela, 'parcelas', l.parcelas, \
               'versao', l.versao, 'daqui', l.daqui) order by not l.daqui, l.vence_em, l.id) \
             from l where l.situacao = 'previsto'), '[]'), \
           'recebidas', coalesce((select jsonb_agg(jsonb_build_object('id', l.id, 'descricao', l.descricao, 'valor', l.valor, \
               'devolvido', (select coalesce(sum(d.valor), 0) from lancamentos d where d.estorno_de = l.id and d.situacao = 'confirmado'), \
               'daqui', l.daqui, 'forma', l.forma, 'quando', l.confirmado_em) order by l.confirmado_em) \
             from l where l.situacao = 'confirmado'), '[]'), \
           'feitos', coalesce((select jsonb_agg(to_jsonb(f) order by f.nome, f.id) from f), '[]'), \
           'preco', case when not exists (select 1 from l where l.daqui) and not c.no_pacote then nullif(c.preco, 0) end) from c",
    )
    .bind(compromisso)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    v.map(|J(v)| Json(v)).ok_or(Erro::NaoEncontrado)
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
    if let Some(v) = r.vistos {
        ninguem_mexeu(&mut tx, compromisso, id, v).await?;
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
