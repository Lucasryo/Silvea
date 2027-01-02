//! Devolver o dinheiro e parar de cobrar são um pedido só, e nesta ordem: primeiro a assinatura para lá fora, depois o
//! dinheiro volta. Quem decide devolver é uma pessoa da Silvea. O que o sistema garante é não cobrar de novo quem recebeu
//! tudo de volta, não cobrar clínica encerrada, e chamar alguém quando entrou ou saiu dinheiro sem combinar com o resto.

use nucleo::{Resposta, banco::Tx};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use super::{
    Conta,
    aplica::aplica,
    avisa,
    fornecedor::{Fatura, Foto, Situacao, SituacaoDaFatura},
    stripe,
    trabalha::Deu,
};
use crate::{Casa, clinicas::historia_de};

#[derive(FromRow)]
struct Pedida {
    id: Uuid,
    fatura: String,
    valor: i64,
}

#[derive(Debug, PartialEq, Eq)]
enum Faz {
    Nada,
    /// Para de cobrar agora, e este é o nome que fica no histórico.
    Para(&'static str),
    /// Alguém olha: a cobrança segue, mas voltou dinheiro. O que é, e de que fatura, com quanto quando foi só uma parte.
    Olha(&'static str, String),
}

/// Voltou toda mensalidade que ela pagou: foi embora, e cobrar no mês que vem seria cobrar de quem não quer mais.
pub(super) fn recebeu_tudo(f: &Foto) -> bool {
    let da = |s: SituacaoDaFatura| f.faturas.iter().any(|x| !x.acerto && x.valor > 0 && x.situacao == s);
    da(SituacaoDaFatura::Devolvida) && !da(SituacaoDaFatura::Paga)
}

/// O que a foto pede. `encerrada` é o contrato daqui.
fn pede(f: &Foto, encerrada: bool, devolvendo: bool) -> Faz {
    if f.situacao == Situacao::Cancelada {
        return Faz::Nada;
    }
    if devolvendo {
        return Faz::Para("parou_para_devolver");
    }
    if encerrada {
        return Faz::Para("parou_encerrada");
    }
    let meses: Vec<&Fatura> = f.faturas.iter().filter(|x| !x.acerto && x.valor > 0).collect();
    let devolvida = meses.iter().find(|x| x.situacao == SituacaoDaFatura::Devolvida);
    if recebeu_tudo(f) {
        return Faz::Para("parou_por_devolucao");
    }
    if f.cancela_em.is_some() {
        return Faz::Nada;
    }
    // O acerto de uma troca também pode voltar em parte. Voltou mais, é outro fato, e alguém olha de novo.
    let parte = f.faturas.iter().find(|x| x.situacao == SituacaoDaFatura::Paga && x.devolvido > 0);
    match (devolvida, parte) {
        (None, None) => Faz::Nada,
        (Some(d), None) => Faz::Olha("devolvida", d.fora.clone()),
        (d, Some(p)) => Faz::Olha(
            if d.is_some() { "devolvida" } else { "parte" },
            [d.map(|d| d.fora.as_str()), Some(&p.fora), Some(&p.devolvido.to_string())]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" "),
        ),
    }
}

/// Depois de saber como a assinatura está. Devolve se algo mudou lá fora, e então a foto precisa ser outra.
pub(super) async fn cuida(casa: &Casa, c: &Conta, clinica: Uuid, foto: &Foto) -> Result<(), Deu> {
    let encerrada: bool =
        sqlx::query_scalar("select situacao = 'encerrada' from contratos where clinica_id = $1")
            .bind(clinica)
            .fetch_one(&casa.banco)
            .await?;
    let pedidas: Vec<Pedida> = sqlx::query_as(
        "select id, fatura, valor from assinatura_devolucoes where clinica_id = $1 and situacao = 'pedida' order by pedida_em, id",
    )
    .bind(clinica)
    .fetch_all(&casa.banco)
    .await?;
    let paga = foto.faturas.iter().find(|x| x.situacao == SituacaoDaFatura::Paga);
    let mut mudou = false;
    match pede(foto, encerrada, !pedidas.is_empty()) {
        Faz::Nada => {}
        Faz::Para(acao) => {
            stripe::cancela(&casa.app, c, &foto.fora).await?;
            mudou = true;
            let mut tx = casa.tx().await?;
            historia_de(&mut tx, None, acao, clinica, json!({ "cobrava": foto.valor }), None, None).await?;
            if let (Some(f), "parou_encerrada") = (paga, acao) {
                olha(&mut tx, clinica, "encerrada", &f.fora).await?;
            }
            tx.commit().await?;
        }
        Faz::Olha(o_que, de) => {
            let mut tx = casa.tx().await?;
            olha(&mut tx, clinica, o_que, &de).await?;
            tx.commit().await?;
        }
    }
    for p in &pedidas {
        let r = stripe::devolve(&casa.app, c, &p.fatura, p.id).await;
        let porque = match r {
            Ok(()) => None,
            // Fora do ar, fica pedida: a próxima volta termina.
            Err(f) if !f.de_vez => return Err(f.into()),
            Err(f) => Some(f.porque),
        };
        mudou = true;
        let mut tx = casa.tx().await?;
        sqlx::query(
            "update assinatura_devolucoes set situacao = case when $3::text is null then 'feita' else 'recusada' end, \
               porque = left($3, 200), mudou_em = now() where clinica_id = $1 and id = $2",
        )
        .bind(clinica)
        .bind(p.id)
        .bind(&porque)
        .execute(&mut *tx)
        .await?;
        if porque.is_some() {
            avisa::nao_devolvido(&mut tx, clinica, p.id, p.valor).await?;
        } else {
            sqlx::query(
                "update assinaturas set olhar_visto = true where clinica_id = $1 and $2 = any(string_to_array(olhar_de, ' '))",
            )
                .bind(clinica)
                .bind(&p.fatura)
                .execute(&mut *tx)
                .await?;
        }
        let acao = if porque.is_none() { "devolveu" } else { "nao_devolveu" };
        historia_de(&mut tx, None, acao, clinica, json!({ "valor": p.valor, "porque": porque }), None, None)
            .await?;
        tx.commit().await?;
    }
    if mudou {
        let agora = sqlx::query_scalar("select clock_timestamp()").fetch_one(&casa.banco).await?;
        let foto = stripe::assinatura(&casa.app, c, &foto.fora).await?;
        aplica(casa, clinica, &foto, None, agora).await?;
    }
    Ok(())
}

/// Marca uma vez por fatura: o que alguém já viu não volta.
async fn olha(tx: &mut Tx, clinica: Uuid, o_que: &str, fatura: &str) -> Resposta<()> {
    sqlx::query(
        "update assinaturas set olhar = $2, olhar_de = $3, olhar_desde = now(), olhar_visto = false, versao = versao + 1 \
         where clinica_id = $1 and (olhar, olhar_de) is distinct from ($2, $3)",
    )
    .bind(clinica)
    .bind(o_que)
    .bind(fatura)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Anota o pedido antes de falar com o fornecedor. Devolve quantas mensalidades entraram no pedido.
pub(super) async fn anota(
    tx: &mut Tx,
    clinica: Uuid,
    faturas: &[String],
    motivo: &str,
    por: Uuid,
) -> Resposta<Vec<i64>> {
    Ok(sqlx::query_scalar(
        "insert into assinatura_devolucoes (clinica_id, id, fatura, valor, motivo, por) \
         select f.clinica_id, gen_random_uuid(), f.fora, f.valor - coalesce(f.devolvido, 0), $3, $4 from assinatura_faturas f \
         where f.clinica_id = $1 and f.fora = any($2) and f.situacao = 'paga' and f.valor > coalesce(f.devolvido, 0) \
         on conflict do nothing returning valor",
    )
    .bind(clinica)
    .bind(faturas)
    .bind(motivo)
    .bind(por)
    .fetch_all(&mut **tx)
    .await?)
}

/// O que dispara alerta agora: uma linha por clínica, até alguém dizer que viu.
pub async fn a_olhar(tx: &mut Tx) -> Resposta<Vec<(Uuid, String, String)>> {
    Ok(sqlx::query_as(
        "select a.clinica_id, c.nome, a.olhar from assinaturas a join clinicas c on c.id = a.clinica_id \
         where a.olhar is not null and not a.olhar_visto order by a.olhar_desde limit 50",
    )
    .fetch_all(&mut **tx)
    .await?)
}

pub(super) fn valores(l: &[i64]) -> Value {
    json!({ "quantas": l.len(), "valor": l.iter().sum::<i64>() })
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use time::macros::date;

    use super::*;

    fn foto(situacao: Situacao, l: &[(SituacaoDaFatura, bool)]) -> Foto {
        let faturas = l.iter().enumerate().map(|(i, (s, acerto))| Fatura {
            fora: format!("in_{i}"),
            valor: 1000,
            devolvido: if *s == SituacaoDaFatura::Devolvida { 1000 } else { 0 },
            situacao: *s,
            de: date!(2027 - 01 - 01),
            ate: date!(2027 - 02 - 01),
            acerto: *acerto,
            paga_em: None,
            ver: None,
        });
        Foto {
            fora: "sub_1".into(),
            cliente: "cus_1".into(),
            situacao,
            valor: 1000,
            como: None,
            final_do_cartao: None,
            pago_ate: None,
            cobra_em: None,
            cancela_em: None,
            vira_em: None,
            mudanca: None,
            faturas: faturas.collect(),
        }
    }

    #[test]
    fn quem_recebeu_tudo_de_volta_nao_e_cobrado_de_novo() {
        use SituacaoDaFatura::{Devolvida, Paga};
        let so_uma = foto(Situacao::Ativa, &[(Devolvida, false)]);
        assert_eq!(pede(&so_uma, false, false), Faz::Para("parou_por_devolucao"));
        // O acerto de uma troca no mesmo mês não é mensalidade: devolvida a mensalidade, ela foi embora.
        let com_acerto = foto(Situacao::Ativa, &[(Paga, true), (Devolvida, false)]);
        assert_eq!(pede(&com_acerto, false, false), Faz::Para("parou_por_devolucao"));
        // Devolver um mês de quem já pagou outros é combinado: quem decide se para é uma pessoa.
        let uma_de_duas = foto(Situacao::Ativa, &[(Devolvida, false), (Paga, false)]);
        assert_eq!(pede(&uma_de_duas, false, false), Faz::Olha("devolvida", "in_0".into()));
        let mut vai_acabar = uma_de_duas;
        vai_acabar.cancela_em = Some(date!(2027 - 02 - 01));
        assert_eq!(pede(&vai_acabar, false, false), Faz::Nada);
        // Voltou só uma parte: segue paga e cobrando, e alguém olha. Voltou mais, olha de novo.
        let mut parte = foto(Situacao::Ativa, &[(Paga, false), (Paga, true)]);
        parte.faturas[0].devolvido = 50;
        assert_eq!(pede(&parte, false, false), Faz::Olha("parte", "in_0 50".into()));
        parte.faturas[0].devolvido = 70;
        assert_eq!(pede(&parte, false, false), Faz::Olha("parte", "in_0 70".into()));
        let paga = foto(Situacao::Ativa, &[(Paga, false)]);
        assert_eq!(pede(&paga, false, false), Faz::Nada);
        assert_eq!(pede(&paga, true, false), Faz::Para("parou_encerrada"));
        assert_eq!(pede(&paga, false, true), Faz::Para("parou_para_devolver"));
        assert_eq!(pede(&foto(Situacao::Cancelada, &[(Devolvida, false)]), true, true), Faz::Nada);
    }
}
