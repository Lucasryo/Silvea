//! Orçamento e demonstrativo de repasse em PDF. A conta é a mesma da tela; aqui só se escreve.

use assinatura::{Casa, dados, papeis};
use axum::{extract::State, response::Response};
use nucleo::{
    App, Erro, Permissao, Resposta, auditoria,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use papel::{
    Formato, ItemDinheiro, ItemOrcamento, LinhaRepasse, Orcamento, Peca, Repasse,
    escrita::{em_data, em_momento, em_reais},
};
use serde_json::{Value, json};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::{
    dinheiro::divide,
    orcamentos::{self, Linha},
    repasses::{self, DoMes, Fechado, Item, LinhaPronta},
    tipos::{Hora, Mes},
};

/// Um mês com mais do que isto não é de uma pessoa só. As que ficarem de fora são ditas no papel.
const NO_PAPEL: i64 = 1000;

fn lista(nomes: &[String]) -> String {
    match nomes {
        [] => String::new(),
        [um] => um.clone(),
        [antes @ .., ultimo] => format!("{} e {ultimo}", antes.join(", ")),
    }
}

/// O que explica o item: texto escrito por alguém ou o que a arcada guardou.
fn explica(descricao: &str, d: Option<&Value>) -> Option<String> {
    let d = d?;
    if let Some(t) = d.as_str() {
        return Some(t.trim().to_owned()).filter(|t| !t.is_empty());
    }
    let mut partes = vec![];
    if let Some(n) = d["dente"].as_i64().map(|n| format!("dente {n}"))
        && !descricao.contains(&n)
    {
        partes.push(n);
    }
    let faces: Vec<String> =
        d["faces"].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(Into::into)).collect();
    if !faces.is_empty() {
        partes.push(format!("{} {}", if faces.len() == 1 { "face" } else { "faces" }, lista(&faces)));
    }
    if let Some(v) = d["visita"].as_i64().filter(|v| *v > 1) {
        partes.push(format!("na {v}ª visita"));
    }
    let t = partes.join(", ");
    let mut letras = t.chars();
    letras.next().map(|l| l.to_uppercase().chain(letras).collect())
}

fn como_pagar(total: i64, parcelas: i16) -> Vec<String> {
    let p = divide(total, parcelas);
    match (p.first(), p.last()) {
        _ if total <= 0 => vec![],
        (Some(a), Some(b)) if p.len() > 1 && a == b => vec![format!("{} vezes de {}", p.len(), em_reais(*a))],
        (Some(a), Some(b)) if p.len() > 1 => {
            let n = p.iter().filter(|v| *v == a).count();
            vec![format!("{} vezes: {n} de {} e {} de {}", p.len(), em_reais(*a), p.len() - n, em_reais(*b))]
        }
        _ => vec![format!("À vista, {}", em_reais(total))],
    }
}

/// Em que pé está e a palavra atravessada, quando o papel não pode passar por proposta de pé.
fn situacao(o: &Linha, hoje: Date, dia: impl Fn(Hora) -> String) -> (String, Option<&'static str>) {
    let em = |t: &str, h: Option<Hora>| h.map_or_else(|| t.to_owned(), |h| format!("{t} em {}", dia(h)));
    match &*o.situacao {
        "rascunho" => ("Ainda não enviado".into(), Some("rascunho")),
        "fechado" => (em("Aceito", o.respondido_em), None),
        "cancelado" => ("Cancelado".into(), Some("cancelado")),
        "recusado" => (em("Não aceito", o.respondido_em), Some("recusado")),
        _ => match o.valido_ate.filter(|v| v.0 < hoje) {
            Some(v) => (format!("Venceu em {}: confirme os preços", em_data(v.0)), None),
            None => (em("Enviado", o.enviado_em), None),
        },
    }
}

pub async fn orcamento(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Response> {
    s.exige(Permissao::VenderPacote)?;
    let mut tx = app.tx(&s).await?;
    let o = orcamentos::le(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    if o.pede_aprovacao().is_some() {
        return Err(Erro::conflito(
            "falta_aprovacao",
            "O desconto deste orçamento espera aprovação. O papel sai depois dela.",
        ));
    }
    let casa = Casa::busca(&mut tx, &app, &s).await?;
    let paciente = dados::paciente(&mut tx, o.linha.paciente.id, casa.hoje()).await?.papel;
    let profissional = match o.linha.profissional_id {
        Some(p) => Some(dados::profissional(&mut tx, p).await?.por_escrito()),
        None => None,
    };
    auditoria::registra(&mut tx, &s, "imprimiu", "orcamento", Some(id), None).await?;
    tx.commit().await?;

    let l = &o.linha;
    let dia = |h: Hora| em_data(h.0.to_offset(casa.agora.offset()).date());
    let (pe, marca) = situacao(l, casa.hoje(), dia);
    let nome = format!("orcamento {}", paciente.nome);
    let peca = Orcamento {
        numero: None,
        situacao: Some(format!("{}. {pe}.", l.titulo.trim().trim_end_matches('.'))),
        paciente,
        profissional,
        itens: o
            .itens
            .0
            .iter()
            .map(|i| ItemOrcamento {
                nome: i.descricao.clone(),
                detalhe: explica(&i.descricao, i.detalhe.as_ref()),
                vezes: u32::try_from(i.quantidade).unwrap_or(0),
                valor: i.preco,
                total: i.preco * i64::from(i.quantidade),
            })
            .collect(),
        soma: l.total,
        desconto: l.desconto,
        total: l.total - l.desconto,
        formas: como_pagar(l.total - l.desconto, l.parcelas),
        vale_ate: l.valido_ate.map(|d| d.0),
        observacao: None,
    };
    Ok(papeis::resposta(casa.imprime_com(marca, Peca::Orcamento(peca)).await?, &nome))
}

pub async fn repasse(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<DoMes>,
) -> Resposta<Response> {
    repasses::entra(&app, &s, id).await?;
    let mut tx = app.tx(&s).await?;
    // As linhas vêm primeiro: é nelas que a pessoa de outra clínica para, com 404.
    let linhas = repasses::le_linhas(&mut tx, id, q.mes, None, NO_PAPEL).await?.prontas(q.mes);
    let (item, fechado) = repasses::de_um(&mut tx, &s, q.mes, id).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?.em(Formato::A4);
    let profissional = dados::profissional(&mut tx, id).await?.papel;
    let d = json!({ "mes": q.mes });
    auditoria::registra(&mut tx, &s, "imprimiu", "repasse", Some(id), Some(d)).await?;
    tx.commit().await?;
    let nome = format!("repasse {} {}", q.mes, profissional.nome);
    let peca = demonstrativo(profissional, q.mes, &linhas, &item, fechado.as_ref(), casa.agora);
    Ok(papeis::resposta(casa.imprime(Peca::Repasse(peca)).await?, &nome))
}

fn demonstrativo(
    profissional: papel::Profissional,
    mes: Mes,
    linhas: &[LinhaPronta],
    item: &Item,
    fechado: Option<&Fechado>,
    agora: OffsetDateTime,
) -> Repasse {
    let r = &item.resumo;
    // Regra fixa paga pelo atendimento feito, então a linha entra mesmo antes do dinheiro.
    let conta = |l: &&LinhaPronta| l.entrou || l.repasse != 0;
    let mut regras: Vec<String> = vec![];
    for u in linhas.iter().filter(conta).filter_map(|l| l.regra.as_ref()) {
        let t = format!("{}: {}", u.nome, u.palavras);
        if !regras.contains(&t) {
            regras.push(t);
        }
    }
    let mut notas = vec![];
    let espera = linhas.iter().filter(|l| l.retido != 0).count();
    if espera > 0 {
        notas.push(format!(
            "{} de repasse {} de {espera} {} que não {} neste mês. Entra no mês em que o dinheiro entrar.",
            em_reais(r.retido),
            if espera == 1 { "vem" } else { "vêm" },
            if espera == 1 { "atendimento" } else { "atendimentos" },
            if espera == 1 { "foi pago" } else { "foram pagos" },
        ));
    }
    let sem = linhas.iter().filter(|l| l.regra.is_none()).count();
    if sem > 0 {
        notas.push(if sem == 1 {
            "1 atendimento ainda não tem regra de repasse, e ficou fora da conta.".into()
        } else {
            format!("{sem} atendimentos ainda não têm regra de repasse, e ficaram fora da conta.")
        });
    }
    let faltam = r.linhas - i64::try_from(linhas.len()).unwrap_or(0);
    if faltam > 0 {
        notas.push(format!("A lista mostra as primeiras linhas. Outras {faltam} estão na soma e na tela."));
    }
    let palavras =
        |u: &str| if u.contains("por atendimento") { "valor fixo".to_owned() } else { u.to_owned() };
    Repasse {
        profissional,
        periodo: {
            let (mut letras, ano) = (mes.nome().chars(), mes.to_string());
            let nome: String =
                letras.next().map(|l| l.to_uppercase().chain(letras).collect()).unwrap_or_default();
            format!("{nome} de {}", ano.split('-').next().unwrap_or_default())
        },
        regra: Some(if regras.is_empty() {
            "Conta sobre o recebido, já sem taxas e descontos.".into()
        } else {
            format!("Sobre o recebido, já sem taxas e descontos. {}.", regras.join("; "))
        }),
        linhas: linhas
            .iter()
            .filter(conta)
            .map(|l| LinhaRepasse {
                dia: l.dia.0,
                paciente: l.paciente.nome.clone(),
                o_que: match &l.convenio {
                    Some(c) => format!("{}, {}", l.procedimento.nome, c.nome),
                    None => l.procedimento.nome.clone(),
                },
                recebido: l.base,
                parte: l.regra.as_ref().map_or_else(|| "sem regra".into(), |u| palavras(&u.palavras)),
                valor: l.repasse,
            })
            .collect(),
        produzido: r.repasse,
        ajustes: item
            .ajustes
            .iter()
            .map(|a| ItemDinheiro { nome: a.motivo.clone(), valor: a.valor })
            .collect(),
        total: r.a_receber,
        situacao: Some(match fechado {
            Some(f) => {
                format!("Mês fechado em {} por {}", em_momento(f.em.0.to_offset(agora.offset())), f.por)
            }
            None => format!("Mês aberto, conta de {}. Pode mudar até fechar", em_data(agora.date())),
        }),
        notas,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_item_se_explica_sem_repetir() {
        let arcada = json!({ "dente": 46, "faces": ["O", "D"], "visita": 2, "tratamento": "rest" });
        assert_eq!(
            explica("Restauração, dente 46", Some(&arcada)).as_deref(),
            Some("Faces O e D, na 2ª visita")
        );
        assert_eq!(explica("Restauração", Some(&json!({ "dente": 46 }))).as_deref(), Some("Dente 46"));
        assert_eq!(explica("Coroa, dente 46", Some(&json!({ "dente": 46, "faces": [] }))), None);
        assert_eq!(explica("Consulta", Some(&json!("Com retorno"))).as_deref(), Some("Com retorno"));
        assert_eq!(explica("Consulta", None), None);
    }

    #[test]
    fn as_parcelas_escritas_somam_o_total() {
        let r = em_reais;
        assert_eq!(como_pagar(120_000, 1), [format!("À vista, {}", r(120_000))]);
        assert_eq!(como_pagar(120_000, 3), [format!("3 vezes de {}", r(40_000))]);
        assert_eq!(como_pagar(10_000, 3), [format!("3 vezes: 1 de {} e 2 de {}", r(3334), r(3333))]);
        assert!(como_pagar(0, 1).is_empty());
    }
}
