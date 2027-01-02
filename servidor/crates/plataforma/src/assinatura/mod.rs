//! A mensalidade que a clínica assina. A clínica nasce em teste e paga já de dentro; quem cobra é o fornecedor, na página
//! dele, e o cartão nunca passa por aqui. Quem decide se pagou é a pergunta ao fornecedor: o aviso só apressa a pergunta,
//! e a volta do navegador não libera nada. Só para leitura, quem decide é uma pessoa da Silvea.

mod aplica;
pub mod aumento;
mod avisa;
pub mod chega;
pub mod conta;
pub mod cupons;
mod devolve;
pub mod email;
mod fornecedor;
pub mod mudanca;
pub mod nota;
pub mod painel;
pub mod rotas;
mod stripe;
pub mod trabalha;

pub use conta::{Conta, anota, conta};

use crate::{
    abertura::porta,
    alertas::{Sinal, sinal},
};

/// O que o dinheiro e a venda pedem que alguém veja, para os alertas.
pub async fn sinais(tx: &mut nucleo::banco::Tx) -> nucleo::Resposta<Vec<Sinal>> {
    let olhar = devolve::a_olhar(tx).await?;
    let mut v: Vec<Sinal> = olhar
        .into_iter()
        .map(|(clinica, nome, o_que)| {
            let (titulo, texto) = if o_que == "encerrada" {
                (
                    format!("{nome} está encerrada e pagou"),
                    "As próximas cobranças já pararam. Em Assinaturas, devolva o que entrou ou reabra a clínica.",
                )
            } else if o_que == "parte" {
                (
                    format!("{nome} recebeu uma parte da mensalidade de volta"),
                    "Em Assinaturas, diga que foi combinado, ou pare de cobrar e devolva o resto.",
                )
            } else {
                (
                    format!("{nome} recebeu devolução e continua sendo cobrada"),
                    "Em Assinaturas, pare de cobrar, ou diga que está certo assim.",
                )
            };
            Sinal { chave: format!("{clinica}/{o_que}"), ..sinal("dinheiro_sem_par", titulo, texto) }
        })
        .collect();
    let p = porta(tx, false).await?;
    if let Some(porque) = p.parou {
        let texto = match porque {
            "sem_como_pagar" => "A cobrança está desligada, ou o plano da porta está sem preço.".into(),
            "dia_cheio" => format!("Já nasceram {} clínicas em 24 horas, que é o limite do dia.", p.hoje),
            _ => format!(
                "{} clínicas nasceram em 24 horas e ainda não pagaram. Veja se é gente de verdade.",
                p.sem_pagar
            ),
        };
        v.push(Sinal {
            chave: porque.into(),
            ..sinal("porta_parada", "Quem chega pelo site cai no pedido de acesso", texto)
        });
    }
    Ok(v)
}
