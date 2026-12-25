//! O que voltou atrás no dia, tirado do histórico. Número que muda sem explicação vira briga no fim do mês.

use nucleo::{Permissao, Resposta, Sessao, banco::Tx};
use papel::escrita::{em_hora, em_reais};
use serde::Serialize;
use serde_json::Value;
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    forma::{Dia, Hora, trecho},
    palavras::fez,
};

const NO_MAXIMO: i64 = 200;

#[derive(Debug, Serialize)]
pub struct Desfeito {
    pub quando: Hora,
    pub quem: Option<String>,
    /// "Falta desfeita: 10:20, Dra. Marina". Nunca diz o nome do paciente: quem lê o RDO nem sempre pode ver.
    pub o_que: String,
    pub motivo: Option<String>,
}

#[derive(FromRow)]
struct Linha {
    quando: Hora,
    quem: Option<String>,
    acao: String,
    alvo: String,
    detalhe: Option<Value>,
    /// A situação de antes, quando a ação é um passo do atendimento.
    antes: Option<String>,
    inicio: Option<OffsetDateTime>,
    profissional: Option<String>,
    descricao: Option<String>,
    valor: Option<i64>,
    /// No histórico, ou no passo do botão Desfazer.
    motivo: Option<String>,
}

/// Assunto de dinheiro só aparece para quem vê o caixa.
fn de_dinheiro(alvo: &str) -> bool {
    matches!(alvo, "caixa" | "repasse" | "orcamento" | "clube" | "producao" | "recibo" | "nota")
}

/// O que o botão Desfazer voltou. O que não está aqui sai com o nome da ação, que ainda se lê.
fn pelo_botao(alvo: &str, acao: &str) -> String {
    let t = match (alvo, acao) {
        ("compromisso", "marcou") => "Marcação desfeita",
        ("compromisso", "mudou_de_lugar" | "trocou") => "Mudança de horário desfeita",
        ("compromisso", "mudou_o_tipo") => "Troca do tipo de atendimento desfeita",
        ("compromisso", "mudou_o_convenio") => "Troca de convênio desfeita",
        ("compromisso", "confirmou") => "Confirmação desfeita",
        ("compromisso", "chegou") => "Chegada desfeita",
        ("compromisso", "comecou") => "Entrada no atendimento desfeita",
        ("compromisso", "finalizou") => "Fim do atendimento desfeito",
        ("compromisso", "faltou") => "Falta desfeita",
        ("compromisso", "cancelou") => "Cancelamento desfeito",
        ("caixa", "lancou") => "Lançamento desfeito",
        ("caixa", "confirmou" | "recebeu") => "Recebimento desfeito",
        ("caixa", "conciliou") => "Extrato levado ao caixa, desfeito",
        ("extrato", "trouxe") => "Extrato retirado",
        ("extrato", "ensinou") => "Explicação do extrato desfeita",
        ("extrato", "repete" | "nao_repete") => "Conta que se repete, desfeita",
        ("extrato", "combinou") => "Taxa combinada desfeita",
        ("caixa", "cancelou") => "Estorno desfeito",
        ("caixa", "devolveu") => "Devolução desfeita",
        ("caixa", "trocou_a_forma" | "dividiu") => "Troca da forma de pagamento desfeita",
        ("caixa", "deu_desconto") => "Desconto desfeito",
        ("producao", "lancou") => "Atendimento lançado, desfeito",
        ("repasse", "fechou") => "Fechamento do repasse desfeito",
        ("repasse", "ajustou") => "Ajuste do repasse desfeito",
        ("orcamento", "enviou") => "Envio do orçamento desfeito",
        ("orcamento", "respondeu") => "Resposta do orçamento desfeita",
        ("bloqueio", "bloqueou") => "Bloqueio da agenda desfeito",
        _ => return format!("Desfeito: {}", fez(alvo, acao)),
    };
    t.into()
}

/// O nome do que voltou atrás, ou nada quando a ação só andou para a frente.
fn nome(l: &Linha) -> Option<String> {
    let para = |c: &str| l.detalhe.as_ref().and_then(|d| d[c].as_str()).unwrap_or_default().to_owned();
    let t = match (&*l.alvo, &*l.acao) {
        (_, "mudou_a_situacao") => match (l.antes.as_deref().unwrap_or("marcado"), &*para("para")) {
            ("cancelado", _) => "Cancelamento desfeito",
            ("faltou", _) => "Falta desfeita",
            ("finalizado", _) => "Fim do atendimento desfeito",
            ("atendimento", "marcado" | "confirmado" | "chegou") => "Entrada no atendimento desfeita",
            ("chegou", "marcado" | "confirmado") => "Chegada desfeita",
            ("confirmado", "marcado") => "Confirmação desfeita",
            _ => return None,
        },
        ("compromisso", "voltou") => "Passo do atendimento desfeito",
        ("compromisso", "reabriu") => "Horário reaberto",
        ("caixa", "cancelou") if para("era") == "previsto" => "Conta cancelada antes de entrar",
        ("caixa", "cancelou") => "Dinheiro cancelado",
        ("caixa", "devolveu") => "Dinheiro devolvido",
        ("clube", "cancelou_plano") => "Plano cancelado",
        ("clube", "reabriu_plano") => "Cancelamento de plano desfeito",
        ("clube", "desfez_uso") => "Uso do plano desfeito",
        ("repasse", "reabriu") => "Mês de repasse reaberto",
        (_, "tirou_o_bloqueio") => "Bloqueio da agenda tirado",
        (_, "tirou_feriado") => "Feriado tirado",
        (_, "desfez_importacao") => "Importação desfeita",
        (_, "desfez_mudanca") => "Mudança de sistema desfeita",
        (_, "separou_fichas") => "Fichas separadas de novo",
        (_, "desfez") => {
            return Some(pelo_botao(&l.alvo, &para("acao")));
        }
        _ => return None,
    };
    Some(t.into())
}

/// O número de tempo que começa todo código novo. O histórico não tem índice por hora, e tem por código.
fn a_partir_de(t: OffsetDateTime) -> Uuid {
    let ms = u128::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap_or(0);
    Uuid::from_u128(ms << 80)
}

pub async fn do_dia(tx: &mut Tx, s: &Sessao, dia: Dia) -> Resposta<Vec<Desfeito>> {
    let t = trecho(tx, &s.clinica.fuso, dia, dia).await?;
    // Folga de uma hora para relógio de servidor adiantado; quem decide é `quando`.
    let folga = time::Duration::HOUR;
    let linhas: Vec<Linha> = sqlx::query_as(
        "with h as materialized (select * from auditoria where id >= $1 and id < $2 and quando >= $3 and quando < $4 \
             and acao in ('mudou_a_situacao', 'voltou', 'reabriu', 'cancelou', 'devolveu', 'cancelou_plano', 'reabriu_plano', \
               'desfez_uso', 'tirou_o_bloqueio', 'tirou_feriado', 'desfez_importacao', 'desfez_mudanca', 'separou_fichas', 'desfez')) \
         select h.quando, u.nome as quem, h.acao, h.alvo, h.detalhe, a.para as antes, c.inicio, p.curto as profissional, \
             l.descricao, l.valor, coalesce(h.detalhe ->> 'motivo', volta.motivo) as motivo \
         from h left join usuarios u on u.id = h.usuario_id \
         left join lateral (select a.detalhe ->> 'para' as para from auditoria a \
             where h.acao = 'mudou_a_situacao' and a.alvo_id = h.alvo_id and a.id < h.id and a.acao = 'mudou_a_situacao' \
             order by a.id desc limit 1) a on true \
         left join compromissos c on h.alvo = 'compromisso' and c.id = h.alvo_id \
         left join profissionais p on p.id = c.profissional_id \
         left join lancamentos l on h.alvo = 'caixa' and l.id = h.alvo_id \
         left join passos ida on h.acao = 'desfez' and ida.id = (h.detalhe ->> 'passo')::uuid \
         left join passos volta on volta.id = ida.desfeito_por \
         order by h.quando, h.id",
    )
    .bind(a_partir_de(t.i_de - folga))
    .bind(a_partir_de(t.i_ate + folga))
    .bind(t.i_de)
    .bind(t.i_ate)
    .fetch_all(&mut **tx)
    .await?;
    let ve_dinheiro = s.permissoes.tem(Permissao::VerFinanceiro);
    let fuso = t.deslocamento(dia);
    Ok(linhas
        .into_iter()
        .filter(|l| ve_dinheiro || !de_dinheiro(&l.alvo))
        .filter_map(|l| {
            let mut o_que = nome(&l)?;
            let hora = l.inicio.map(|i| em_hora(i.to_offset(fuso).time()));
            let resto: Vec<String> =
                [hora, l.profissional, l.descricao, l.valor.map(em_reais)].into_iter().flatten().collect();
            if !resto.is_empty() {
                o_que = format!("{o_que}: {}", resto.join(", "));
            }
            let motivo = l.motivo.filter(|m| !m.trim().is_empty());
            Some(Desfeito { quando: l.quando, quem: l.quem, o_que, motivo })
        })
        .take(usize::try_from(NO_MAXIMO).unwrap_or(0))
        .collect())
}

#[cfg(test)]
mod testes {
    use serde_json::json;

    use super::*;

    fn linha(alvo: &str, acao: &str, antes: Option<&str>, detalhe: Value) -> Linha {
        Linha {
            quando: Hora(OffsetDateTime::UNIX_EPOCH),
            quem: None,
            acao: acao.into(),
            alvo: alvo.into(),
            detalhe: Some(detalhe),
            antes: antes.map(Into::into),
            inicio: None,
            profissional: None,
            descricao: None,
            valor: None,
            motivo: None,
        }
    }

    #[test]
    fn so_o_que_voltou_atras_aparece() {
        let passo = |antes, para: &str| {
            nome(&linha("compromisso", "mudou_a_situacao", antes, json!({ "para": para })))
        };
        for (antes, para) in [
            (None, "chegou"),
            (None, "cancelado"),
            (Some("confirmado"), "chegou"),
            (Some("chegou"), "faltou"),
            (Some("atendimento"), "finalizado"),
        ] {
            assert_eq!(passo(antes, para), None, "{antes:?} {para}");
        }
        assert_eq!(passo(Some("chegou"), "confirmado").as_deref(), Some("Chegada desfeita"));
        assert_eq!(passo(Some("faltou"), "chegou").as_deref(), Some("Falta desfeita"));
        assert_eq!(passo(Some("cancelado"), "marcado").as_deref(), Some("Cancelamento desfeito"));
        assert_eq!(nome(&linha("tarefa", "reabriu", None, json!({}))), None);
        let d = nome(&linha("orcamento", "desfez", None, json!({ "acao": "mudou" })));
        assert_eq!(d.as_deref(), Some("Desfeito: Mudou um orçamento"));
        let d = nome(&linha("compromisso", "desfez", None, json!({ "acao": "chegou" })));
        assert_eq!(d.as_deref(), Some("Chegada desfeita"));
    }

    #[test]
    fn o_codigo_novo_cabe_entre_os_limites_do_dia() {
        let agora = OffsetDateTime::now_utc();
        let id = nucleo::novo_id();
        assert!(a_partir_de(agora - time::Duration::SECOND) < id);
        assert!(id < a_partir_de(agora + time::Duration::SECOND * 5));
    }
}
