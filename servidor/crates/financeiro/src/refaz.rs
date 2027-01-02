//! O horário mudou de serviço, de quem atende ou de quem paga, e a conta dele muda junto. O que já entrou continua valendo:
//! o que falta passa a ser a diferença para o preço novo, e o que passou dele fica de crédito da pessoa. Depois de
//! atendido, mudam também a guia e o repasse. O que já saiu da clínica, entregue ou pago, fica, e a pessoa lê tudo antes de
//! confirmar.

use nucleo::{Erro, Permissao, Resposta, Sessao, banco::Tx, novo_id};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    corrige::libera,
    credito,
    dinheiro::reais,
    producao,
    tipos::{Dia, traduz},
};

/// O que o horário diz sobre a conta, antes ou depois da troca. Leia antes de mudar, com ele já preso.
#[derive(FromRow)]
pub struct Visita {
    tipo_id: Uuid,
    servico: String,
    profissional_id: Uuid,
    quem_atende: String,
    paciente: String,
    finalizado: bool,
    de_pacote: bool,
    /// Quem paga é a própria pessoa.
    particular: bool,
    convenio_id: Option<Uuid>,
    /// O nome, mesmo de um convênio que a clínica não cadastrou.
    convenio: Option<String>,
    /// Quanto custa para quem paga do bolso. Vazio se a clínica não disse, se é do convênio ou do pacote.
    preco: Option<i64>,
}

pub async fn visita(tx: &mut Tx, compromisso: Uuid) -> Resposta<Option<Visita>> {
    Ok(sqlx::query_as(
        "select x.*, case when x.particular then x.cheio end as preco, \
            case when not x.particular and not x.de_pacote then coalesce(v.nome, x.da_ficha) end as convenio from ( \
           select c.tipo_id, t.nome as servico, c.profissional_id, f.curto as quem_atende, coalesce(p.nome_social, p.nome) as paciente, \
             c.situacao = 'finalizado' as finalizado, u.sim as de_pacote, coalesce(pt.preco, t.preco) as cheio, nullif(p.convenio, 'Particular') as da_ficha, \
             not u.sim and (c.particular or c.convenio_id is null and coalesce(p.convenio, 'Particular') = 'Particular') as particular, \
             case when not u.sim and not c.particular \
                  then convenio_da_visita(c.clinica_id, c.convenio_id, nullif(p.convenio, 'Particular'), p.convenio_id) end as convenio_id \
           from compromissos c join pacientes p on p.id = c.paciente_id join tipos_atendimento t on t.id = c.tipo_id \
           join profissionais f on f.id = c.profissional_id \
           left join profissional_tipos pt on pt.tipo_id = c.tipo_id and pt.profissional_id = c.profissional_id \
           cross join lateral (select exists (select 1 from pacote_usos u where u.compromisso_id = c.id and u.vale) as sim) u \
           where c.id = $1) x left join convenios v on v.id = x.convenio_id",
    )
    .bind(compromisso)
    .fetch_optional(&mut **tx)
    .await?)
}

/// A guia já foi entregue, e a pessoa escolhe: sai da entrega e nasce de novo, ou fica como foi.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Guia {
    Refaz,
    Fica,
}

/// O que fazer com o que ficou.
#[derive(Serialize)]
pub struct Saida {
    /// `devolver`, `cancelar_pagamento`, `corrigir_guia` ou `por_preco`.
    id: &'static str,
    diz: String,
}

/// O que a troca faz com a conta do atendimento, para ler antes de confirmar.
#[derive(Serialize, Default)]
pub struct Mudou {
    pub muda: Vec<String>,
    pub fica: Vec<String>,
    pub saidas: Vec<Saida>,
    /// A guia já foi entregue, e falta dizer o que fazer com ela.
    pub escolhe_guia: bool,
}

impl Mudou {
    pub fn vazio(&self) -> bool {
        self.muda.is_empty() && self.fica.is_empty() && !self.escolhe_guia
    }
    /// Tudo numa frase, para quem pediu sem ter visto a prévia.
    pub fn por_extenso(&self) -> String {
        self.muda.iter().chain(&self.fica).map(String::as_str).collect::<Vec<_>>().join(" ")
    }
    /// Quem não cuida de dinheiro sabe que a conta muda, sem os valores.
    fn sem_valor(self) -> Self {
        let uma = |l: &[String], diz: &str| if l.is_empty() { vec![] } else { vec![diz.to_owned()] };
        Self {
            muda: uma(&self.muda, "A conta deste atendimento muda junto."),
            fica: uma(&self.fica, "Parte do que já foi pago ou entregue continua como está."),
            saidas: vec![],
            escolhe_guia: self.escolhe_guia,
        }
    }
    fn sai(&mut self, id: &'static str, diz: impl Into<String>) {
        self.saidas.push(Saida { id, diz: diz.into() });
    }
}

/// Uma linha que o atendimento gerou, ou um pedaço dela.
#[derive(FromRow)]
struct Linha {
    id: Uuid,
    valor: i64,
    convenio: Option<String>,
    servico: String,
    /// O convênio já respondeu por ela: pagou ou recusou.
    respondida: bool,
    recusada: bool,
    entregue_em: Option<Dia>,
    devolvida_em: Option<Dia>,
}

async fn linhas(tx: &mut Tx, compromisso: Uuid) -> Resposta<Vec<Linha>> {
    Ok(sqlx::query_as(
        "select p.id, p.valor, v.nome as convenio, d.nome as servico, p.devolvida_em, e.enviada_em as entregue_em, p.situacao = 'glosa' as recusada, \
            p.convenio_id is not null and (p.lancamento_id is not null or p.situacao <> 'aguarda') as respondida \
         from producao p join procedimentos d on d.id = p.procedimento_id left join convenios v on v.id = p.convenio_id \
         left join convenio_entregas e on e.id = p.entrega_id \
         where p.compromisso_id = $1 and p.situacao <> 'cancelado' \
           and (p.automatica or exists (select 1 from producao o where o.id = p.parte_de and o.automatica)) order by p.id",
    )
    .bind(compromisso)
    .fetch_all(&mut **tx)
    .await?)
}

fn dia(d: Dia) -> String {
    format!("{:02}/{:02}", d.0.day(), u8::from(d.0.month()))
}

/// Chame depois da troca, com o que o horário dizia antes. O horário já está preso por quem chama. Devolve o que mudou na
/// conta de um atendimento que já aconteceu; antes disso, não há o que conferir.
pub async fn conta(
    tx: &mut Tx,
    s: &Sessao,
    compromisso: Uuid,
    antes: &Visita,
    guia: Option<Guia>,
) -> Resposta<Mudou> {
    let m = refaz(tx, s, compromisso, antes, guia).await?;
    let ve = [Permissao::ReceberNoBalcao, Permissao::EditarFinanceiro, Permissao::VerFinanceiro];
    Ok(if ve.into_iter().any(|p| s.permissoes.tem(p)) { m } else { m.sem_valor() })
}

async fn refaz(
    tx: &mut Tx,
    s: &Sessao,
    compromisso: Uuid,
    antes: &Visita,
    guia: Option<Guia>,
) -> Resposta<Mudou> {
    let Some(agora) = visita(tx, compromisso).await? else { return Ok(Mudou::default()) };
    let outro_servico = antes.tipo_id != agora.tipo_id;
    let outro_medico = antes.profissional_id != agora.profissional_id;
    let outro_pagador =
        (antes.particular, antes.convenio_id) != (agora.particular, agora.convenio_id) && !agora.de_pacote;
    if !outro_servico && !outro_medico && !outro_pagador {
        return Ok(Mudou::default());
    }
    let velhas = linhas(tx, compromisso).await?;
    if velhas.is_empty() {
        return sem_linha(tx, s, compromisso, antes, &agora).await;
    }
    sqlx::query("select fila_do_repasse($1)").bind(s.clinica.id).execute(&mut **tx).await?;
    let mut m = Mudou::default();
    let ids: Vec<Uuid> = velhas.iter().map(|l| l.id).collect();
    let (era, total) = (velhas[0].servico.clone(), velhas.iter().map(|l| l.valor).sum::<i64>());
    let convenio = velhas[0].convenio.clone();
    let so_o_medico = !outro_servico && !outro_pagador && antes.preco == agora.preco;
    let mut refaz = !so_o_medico;
    if refaz && agora.de_pacote {
        refaz = false;
        m.fica.push(format!("A sessão é de um pacote já vendido: a conta continua em {}.", reais(total)));
    } else if refaz && velhas.iter().any(|l| l.respondida) {
        refaz = false;
        let (quem, recusada) =
            (convenio.as_deref().unwrap_or("O convênio"), velhas.iter().any(|l| l.recusada));
        m.fica.push(format!(
            "{quem} já {} esta guia. Conta, guia e repasse continuam em {era}, {}.",
            if recusada { "recusou" } else { "pagou" },
            reais(total)
        ));
        m.sai(
            if recusada { "corrigir_guia" } else { "cancelar_pagamento" },
            if recusada {
                "Para cobrar o serviço certo, conteste a recusa em Convênios, com a guia corrigida."
            } else {
                "Para cobrar o serviço certo, cancele o pagamento no Caixa e troque de novo."
            },
        );
    } else if let Some(em) = velhas.iter().find_map(|l| l.entregue_em).filter(|_| refaz) {
        let quem = convenio.as_deref().unwrap_or("convênio");
        match guia {
            None => {
                m.escolhe_guia = true;
                m.fica.push(format!(
                    "A guia de {era}, {}, já foi entregue ao {quem} em {}.",
                    reais(total),
                    dia(em)
                ));
                return Ok(m);
            }
            Some(Guia::Fica) => {
                refaz = false;
                m.fica.push(format!(
                    "A guia entregue ao {quem} em {} continua em {era}, {}, e o repasse acompanha a guia.",
                    dia(em),
                    reais(total)
                ));
                m.sai(
                    "corrigir_guia",
                    format!("Se o {quem} aceitar trocar a guia, troque de novo e escolha refazer."),
                );
            }
            Some(Guia::Refaz) => m.muda.push(format!(
                "A guia sai da entrega de {} ao {quem}. Peça a ele para não considerar a antiga.",
                dia(em)
            )),
        }
    } else if refaz && agora.particular && agora.preco.is_none_or(|p| p == 0) {
        refaz = false;
        m.fica.push(format!("{} não tem preço: a conta continua em {era}, {}.", agora.servico, reais(total)));
        m.sai("por_preco", "Ponha o preço em Serviços e preços e troque de novo.");
    }
    if refaz {
        refaz_linhas(tx, s, compromisso, antes, &agora, &velhas, &mut m).await?;
    } else if outro_medico {
        repasse(tx, s, &ids, antes, &agora, &mut m).await?;
        troca_quem_atendeu(tx, s, &ids, agora.profissional_id).await?;
        if let Some(em) = velhas.iter().find_map(|l| l.entregue_em) {
            m.fica.push(format!("A guia entregue em {} leva o nome de {}.", dia(em), antes.quem_atende));
            m.sai("corrigir_guia", "Se o convênio pedir, corrija o nome com ele.");
        }
    }
    if velhas.iter().any(|l| l.convenio.is_some())
        && (refaz || outro_medico)
        && volta_a_digitar(tx, compromisso).await?
    {
        m.muda.push("A guia já digitada no portal volta para a lista de digitar: corrija lá também.".into());
    }
    Ok(m)
}

/// A visita não tinha linha: ainda não aconteceu, é do plano da clínica, ou o convênio dela não está ligado a nenhum daqui.
async fn sem_linha(
    tx: &mut Tx,
    s: &Sessao,
    compromisso: Uuid,
    antes: &Visita,
    agora: &Visita,
) -> Resposta<Mudou> {
    let mut m = Mudou::default();
    if let Some(novo) = agora.preco.filter(|_| antes.preco != agora.preco) {
        acerta(tx, s, compromisso, antes.preco, novo).await?;
    }
    if !agora.finalizado {
        return Ok(m);
    }
    // O que alguém tirou da conta à mão foi decidido, e o que lançou à mão já é a conta.
    let decidida: bool = sqlx::query_scalar(
        "select exists (select 1 from producao o where o.compromisso_id = $1 and (o.situacao <> 'cancelado' \
           or coalesce(o.explicacao, '') not in ('Desfeito', 'O atendimento foi reaberto', 'O atendimento mudou')))",
    )
    .bind(compromisso)
    .fetch_one(&mut **tx)
    .await?;
    if !decidida {
        produz(tx, s, compromisso).await?;
        let novas = linhas(tx, compromisso).await?;
        if let Some(l) = novas.first() {
            let total = novas.iter().map(|l| l.valor).sum();
            m.muda.push(match &l.convenio {
                Some(c) => format!("Nasce a guia de {} para o {c}, {}.", l.servico, reais(total)),
                None => format!("{} entra na conta de {}, {}.", l.servico, agora.paciente, reais(total)),
            });
        }
    }
    Ok(m)
}

async fn produz(tx: &mut Tx, s: &Sessao, compromisso: Uuid) -> Resposta<()> {
    sqlx::query("select set_config('app.refaz', 'sim', true)").execute(&mut **tx).await?;
    sqlx::query("select produz_da_visita($1, $2)")
        .bind(s.clinica.id)
        .bind(compromisso)
        .execute(&mut **tx)
        .await?;
    sqlx::query("select set_config('app.refaz', '', true)").execute(&mut **tx).await?;
    Ok(())
}

/// As linhas saem, a conta vai para o preço novo, e o atendimento nasce de novo com o serviço, o preço e quem atendeu
/// certos. O que já foi repassado volta como ajuste no mês aberto, e a linha nova conta nele.
async fn refaz_linhas(
    tx: &mut Tx,
    s: &Sessao,
    compromisso: Uuid,
    antes: &Visita,
    agora: &Visita,
    velhas: &[Linha],
    m: &mut Mudou,
) -> Resposta<()> {
    let ids: Vec<Uuid> = velhas.iter().map(|l| l.id).collect();
    repasse(tx, s, &ids, antes, agora, m).await?;
    larga_repasse(tx, s, &ids, "O atendimento mudou depois do repasse").await?;
    sqlx::query(
        "update producao set situacao = 'cancelado', recebido_em = null, taxa = 0, lancamento_id = null, fechamento_id = null, \
           repasse_fixo = false, explicacao = 'O atendimento mudou', versao = versao + 1 where id = any($1)",
    )
    .bind(&ids)
    .execute(&mut **tx)
    .await?;
    // O dinheiro que voltou inteiro foi decidido: o serviço certo não cobra de novo sozinho.
    let devolvida = velhas.iter().find_map(|l| l.devolvida_em);
    let mut acerto = Acerto::default();
    if devolvida.is_none() && antes.preco != agora.preco {
        acerto = acerta(tx, s, compromisso, antes.preco, agora.preco.unwrap_or(0)).await?;
    }
    sqlx::query("update lancamentos set descricao = $2, versao = versao + 1 where compromisso_id = $1 and situacao = 'previsto' and descricao = $3 and descricao <> $2")
        .bind(compromisso)
        .bind(&agora.servico)
        .bind(&antes.servico)
        .execute(&mut **tx)
        .await?;
    produz(tx, s, compromisso).await?;
    let novas = linhas(tx, compromisso).await?;
    if let Some(d) = devolvida {
        sqlx::query("update producao set devolvida_em = $2 where id = any($1) and lancamento_id is null")
            .bind(novas.iter().map(|l| l.id).collect::<Vec<_>>())
            .bind(d)
            .execute(&mut **tx)
            .await?;
    }
    let era: i64 = velhas.iter().map(|l| l.valor).sum();
    let Some(nova) = novas.first() else {
        m.fica.push(match &agora.convenio {
            Some(c) => {
                format!("{} não está ligado ao {c}: nada se cobra até ligar, em Convênios.", agora.servico)
            }
            None => format!("{} não entra na conta: já está pago por outro caminho.", agora.servico),
        });
        return Ok(());
    };
    let total: i64 = novas.iter().map(|l| l.valor).sum();
    let quem = |c: &Option<String>| c.clone().unwrap_or_else(|| "particular".into());
    let (de, para) = (quem(&velhas[0].convenio), quem(&nova.convenio));
    let pagador = if de == para { String::new() } else { format!(", de {de} para {para}") };
    m.muda.insert(
        0,
        if antes.tipo_id == agora.tipo_id {
            format!("A conta de {} passa de {} para {}{pagador}.", nova.servico, reais(era), reais(total))
        } else {
            format!(
                "A conta passa de {}, {}, para {}, {}{pagador}.",
                velhas[0].servico,
                reais(era),
                nova.servico,
                reais(total)
            )
        },
    );
    if acerto.falta > 0 {
        m.muda.push(if acerto.pago > 0 {
            format!(
                "{} já pagos continuam valendo, e {} ficam em aberto.",
                reais(acerto.pago),
                reais(acerto.falta)
            )
        } else {
            format!("{} ficam em aberto.", reais(acerto.falta))
        });
    }
    if acerto.credito > 0 {
        m.muda.push(format!("{} pagos a mais viram crédito de {}.", reais(acerto.credito), agora.paciente));
        m.sai("devolver", "Se a pessoa quiser o dinheiro de volta, devolva pelo Caixa.");
    }
    if let Some(porque) = acerto.preso {
        m.fica.push(format!("{} pagos a mais ficam no pagamento, que {porque}.", reais(acerto.sobra)));
        m.sai("devolver", format!("Devolva {} pelo Caixa, no próprio pagamento.", reais(acerto.sobra)));
    }
    Ok(())
}

/// O que estas linhas já renderam em mês fechado volta como ajuste, e elas podem sair dele.
async fn larga_repasse(tx: &mut Tx, s: &Sessao, ids: &[Uuid], porque: &str) -> Resposta<()> {
    let nada: Vec<(Uuid, i64)> = ids.iter().map(|id| (*id, 0)).collect();
    producao::quita(tx, s, &nada, porque, None).await?;
    libera(tx).await
}

/// O dinheiro é o mesmo e muda quem recebe a parte: a linha troca de dono, e conta no mês aberto dele.
async fn troca_quem_atendeu(tx: &mut Tx, s: &Sessao, ids: &[Uuid], profissional: Uuid) -> Resposta<()> {
    larga_repasse(tx, s, ids, "Quem atendeu foi corrigido depois do repasse").await?;
    sqlx::query(
        "update producao set profissional_id = $2, fechamento_id = null, repasse_fixo = false, versao = versao + 1 where id = any($1)",
    )
    .bind(ids)
    .bind(profissional)
    .execute(&mut **tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    Ok(())
}

/// Conta o que acontece com o repasse, só para quem vê o dinheiro da clínica. Leia antes de mexer nas linhas.
async fn repasse(
    tx: &mut Tx,
    s: &Sessao,
    ids: &[Uuid],
    antes: &Visita,
    agora: &Visita,
    m: &mut Mudou,
) -> Resposta<()> {
    if !s.permissoes.tem(Permissao::VerFinanceiro) {
        return Ok(());
    }
    let dado: Option<i64> = sqlx::query_scalar(
        "select sum(x.valor)::bigint from ( \
           select l.repasse as valor from repasse_linhas l join repasse_fechamentos f on f.id = l.fechamento_id and f.reaberto_em is null \
             where l.producao_id = any($1) \
           union all select valor from repasse_ajustes where producao_id = any($1) and desfeito_em is null) x",
    )
    .bind(ids)
    .fetch_one(&mut **tx)
    .await?;
    if let Some(v) = dado.filter(|v| *v != 0) {
        m.muda.push(format!(
            "O repasse já fechado de {} não muda: {} voltam como ajuste no mês aberto, e este atendimento conta nele para {}.",
            antes.quem_atende,
            reais(v),
            agora.quem_atende
        ));
    } else if antes.profissional_id != agora.profissional_id {
        m.muda.push(format!("O repasse passa de {} para {}.", antes.quem_atende, agora.quem_atende));
    }
    Ok(())
}

/// A guia da visita foi digitada com o que valia antes.
async fn volta_a_digitar(tx: &mut Tx, compromisso: Uuid) -> Resposta<bool> {
    let r = sqlx::query(
        "update guias set digitada_em = null, digitada_por = null, versao = versao + 1 where compromisso_id = $1 and digitada_em is not null",
    )
    .bind(compromisso)
    .execute(&mut **tx)
    .await?;
    Ok(r.rows_affected() > 0)
}

#[derive(FromRow)]
struct Conta {
    id: Uuid,
    previsto: bool,
    parte: bool,
    valor: i64,
    desconto: i64,
    devolvido: i64,
}

/// Como ficou o que a pessoa paga.
#[derive(Default)]
struct Acerto {
    pago: i64,
    falta: i64,
    credito: i64,
    /// O que passou do preço e não pôde sair do pagamento.
    sobra: i64,
    preso: Option<&'static str>,
}

async fn acerta(
    tx: &mut Tx,
    s: &Sessao,
    compromisso: Uuid,
    antes: Option<i64>,
    novo: i64,
) -> Resposta<Acerto> {
    // Só as contas da visita: o procedimento lançado à mão, o orçamento e o pacote têm preço próprio.
    let contas: Vec<Conta> = sqlx::query_as(
        "select l.id, l.situacao = 'previsto' as previsto, l.parte_de is not null as parte, l.valor, l.desconto, \
           (select coalesce(sum(d.valor), 0)::bigint from lancamentos d where d.estorno_de = l.id and d.situacao <> 'cancelado') as devolvido \
         from lancamentos l where l.compromisso_id = $1 and l.tipo = 'entrada' and l.situacao <> 'cancelado' and l.convenio_id is null \
           and l.estorno_de is null and l.credito_de is null and l.orcamento_id is null and l.pacote_id is null \
           and not exists (select 1 from producao o where o.lancamento_id = coalesce(l.parte_de, l.id) and not o.automatica and o.situacao <> 'cancelado') \
         order by l.id for update of l",
    )
    .bind(compromisso)
    .fetch_all(&mut **tx)
    .await?;
    let pagas: Vec<&Conta> = contas.iter().filter(|c| !c.previsto).collect();
    let abertas: Vec<&Conta> = contas.iter().filter(|c| c.previsto && !c.parte).collect();
    let cheio: i64 = pagas.iter().map(|c| c.valor + c.desconto).sum();
    let devolvido: i64 = pagas.iter().map(|c| c.devolvido).sum();
    // O que voltou foi abatimento do preço de antes, menos a parte que passava dele.
    let passava = (cheio - antes.unwrap_or(cheio)).clamp(0, devolvido);
    let falta = (novo - cheio + passava).max(0);
    match (abertas.split_last(), pagas.first()) {
        (Some((ultima, outras)), _) => {
            for c in outras {
                larga(tx, s, c.id).await?;
            }
            if falta == 0 {
                larga(tx, s, ultima.id).await?;
            } else {
                // O desconto combinado na conta acompanha o preço.
                let desconto = i128::from(ultima.desconto) * i128::from(falta)
                    / i128::from((ultima.valor + ultima.desconto).max(1));
                let desconto = i64::try_from(desconto).unwrap_or(0).clamp(0, falta - 1);
                sqlx::query(
                    "with m as (update lancamentos set valor = $2, desconto = $3, versao = versao + 1 where id = $1 returning id, versao) \
                     select avisa('caixa', id, versao) from m",
                )
                .bind(ultima.id)
                .bind(falta - desconto)
                .bind(desconto)
                .execute(&mut **tx)
                .await
                .map_err(|e| traduz(e.into()))?;
            }
        }
        (None, Some(paga)) if falta > 0 => {
            sqlx::query(
                "with n as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, \
                     compromisso_id, resto_de, criado_por) \
                   select l.clinica_id, $2, l.tipo, t.nome, l.categoria, $3, h.hoje, h.hoje, l.paciente_id, l.compromisso_id, \
                     coalesce(l.parte_de, l.id), $4 \
                   from lancamentos l join compromissos c on c.id = l.compromisso_id join tipos_atendimento t on t.id = c.tipo_id, \
                     (select (now() at time zone $5)::date as hoje) h \
                   where l.id = $1 returning id, versao) select avisa('caixa', id, versao) from n",
            )
            .bind(paga.id)
            .bind(novo_id())
            .bind(falta)
            .bind(s.usuario)
            .bind(&s.clinica.fuso)
            .execute(&mut **tx)
            .await
            .map_err(|e| traduz(e.into()))?;
        }
        _ => {}
    }
    let mut fez =
        Acerto { pago: pagas.iter().map(|c| c.valor - c.devolvido).sum(), falta, ..Acerto::default() };
    let mut sobra = cheio - devolvido - novo;
    if sobra <= 0 {
        return Ok(fez);
    }
    libera(tx).await?;
    // Do último pagamento para o primeiro.
    for c in pagas.iter().rev() {
        let vai = sobra.min(c.valor - c.devolvido);
        if vai <= 0 {
            continue;
        }
        // O pagamento com recibo, com nota ou de um caixa fechado não encolhe: o que passou se devolve.
        sqlx::query("savepoint conta").execute(&mut **tx).await?;
        match vira_credito(tx, s, c, vai).await {
            Ok(()) => {
                sqlx::query("release savepoint conta").execute(&mut **tx).await?;
                fez.credito += vai;
            }
            Err(Erro::Conflito { codigo, .. }) if preso(codigo).is_some() => {
                sqlx::query("rollback to savepoint conta").execute(&mut **tx).await?;
                fez.preso = preso(codigo);
                fez.sobra += vai;
            }
            Err(e) => return Err(e),
        }
        sobra -= vai;
    }
    fez.pago -= fez.credito;
    Ok(fez)
}

fn preso(codigo: &str) -> Option<&'static str> {
    match codigo {
        "tem_recibo" => Some("tem recibo valendo"),
        "tem_nota" => Some("tem nota de serviço"),
        "caixa_fechado" => Some("é de um caixa já fechado"),
        _ => None,
    }
}

/// O dinheiro não sai do caixa nem muda de dia: muda o que ele paga.
async fn vira_credito(tx: &mut Tx, s: &Sessao, c: &Conta, vai: i64) -> Resposta<()> {
    credito::guarda(tx, s.clinica.id, c.id, vai).await?;
    if vai == c.valor {
        return larga(tx, s, c.id).await;
    }
    sqlx::query(
        "with m as (update lancamentos set valor = valor - $2, taxa = least(taxa, valor - $2), versao = versao + 1 \
           where id = $1 returning id, versao) select avisa('caixa', id, versao) from m",
    )
    .bind(c.id)
    .bind(vai)
    .execute(&mut **tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    Ok(())
}

async fn larga(tx: &mut Tx, s: &Sessao, conta: Uuid) -> Resposta<()> {
    sqlx::query(
        "with m as (update lancamentos set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $2, \
             cancelado_motivo = 'O serviço do horário mudou', versao = versao + 1 where id = $1 returning id, versao) \
         select avisa('caixa', id, versao) from m",
    )
    .bind(conta)
    .bind(s.usuario)
    .execute(&mut **tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    Ok(())
}
