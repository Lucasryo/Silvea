//! O ano inteiro num papel só, para a declaração do imposto de renda. Conta o que a pessoa pagou de verdade: pelo dia do
//! dinheiro, sem o que voltou para ela e sem o que o convênio pagou. Uma parte para cada um que recebeu: o que entrou no CPF
//! e o que entrou no CNPJ se declaram separados, mesmo no mesmo ano.

use assinatura::{Casa, papeis};
use axum::{Json, extract::State, response::Response};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho},
    registros::so_letras,
    sessao::Quem,
};
use papel::{Pagamento, ParteDoAno, Peca, ReciboAnual};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    recebe::{self, Documento, Parte, Quem as Recebeu},
    recibos::gente,
    tipos::{Dia, do_balcao},
};

#[derive(Deserialize)]
pub struct Ano {
    ano: i32,
    /// De quem é a declaração, quando mais de uma pessoa pagou.
    cpf: Option<String>,
}

#[derive(Serialize, FromRow)]
struct Linha {
    lancamento_id: Uuid,
    dia: Dia,
    descricao: String,
    profissional: Option<String>,
    /// O número do recibo que vale.
    recibo: Option<String>,
    valor: i64,
    pagador: String,
    cpf: Option<String>,
    /// Quem recebeu. Dois que atenderam no mesmo pagamento, os dois.
    #[sqlx(skip)]
    recebeu: Vec<Recebeu>,
}

#[derive(Serialize)]
struct Pagador {
    nome: String,
    cpf: Option<String>,
    total: i64,
}

#[derive(Serialize)]
pub struct DoAno {
    ano: i32,
    /// Um para cada pessoa que pagou: cada uma declara o que é dela.
    pagadores: Vec<Pagador>,
    itens: Vec<Linha>,
}

async fn busca(tx: &mut Tx, s: &Sessao, paciente: Uuid, ano: i32) -> Resposta<(DoAno, Vec<Parte>, String)> {
    if !(2000..2200).contains(&ano) {
        return Err(Erro::invalido("ano_invalido", "Confira o ano."));
    }
    let g = gente(tx, s, paciente).await?;
    let (nome, cpf) = g.paga();
    let mut itens: Vec<Linha> = sqlx::query_as(
        "select l.id as lancamento_id, l.dia, l.descricao, d.nome as profissional, \
             r.ano || '/' || lpad(r.numero::text, 5, '0') as recibo, l.valor - v.voltou as valor, \
             coalesce(r.pagador, $3) as pagador, case when r.id is null then $4 else r.pagador_cpf end as cpf \
         from lancamentos l \
         cross join lateral (select coalesce(sum(x.valor), 0)::bigint as voltou from lancamentos x \
                             where x.estorno_de = l.id and x.situacao = 'confirmado') v \
         left join recibos r on r.id = recibo_deste(l.id) \
         left join compromissos c on c.id = l.compromisso_id \
         left join profissionais d on d.id = coalesce((select x.profissional_id from producao x \
             where x.lancamento_id = case when l.parte_de is null then l.id else l.parte_de end order by x.id limit 1), c.profissional_id) \
         where l.paciente_id = $1 and l.tipo = 'entrada' and l.situacao = 'confirmado' and l.convenio_id is null \
           and l.forma is distinct from 'convenio' and l.dia between make_date($2, 1, 1) and make_date($2, 12, 31) \
           and l.valor > v.voltou order by l.dia, l.id limit 1000",
    )
    .bind(paciente)
    .bind(ano)
    .bind(nome)
    .bind(cpf)
    .fetch_all(&mut **tx)
    .await?;
    let partes =
        recebe::de(tx, &itens.iter().map(|i| (i.lancamento_id, i.valor)).collect::<Vec<_>>()).await?;
    for p in &partes {
        // Vem na ordem do pagamento, e a lista vem na do dia: poucas centenas por pessoa.
        if let Some(i) = itens.iter_mut().find(|i| i.lancamento_id == p.lancamento_id) {
            i.recebeu.push(p.quem());
        }
    }
    let mut pagadores: Vec<Pagador> = vec![];
    for i in &itens {
        // O CPF diz quem é. Sem ele, o nome.
        let mesmo = |p: &&mut Pagador| if i.cpf.is_some() { p.cpf == i.cpf } else { p.nome == i.pagador };
        match pagadores.iter_mut().find(mesmo) {
            Some(p) => p.total += i.valor,
            None => {
                pagadores.push(Pagador { nome: i.pagador.clone(), cpf: i.cpf.clone(), total: i.valor });
            }
        }
    }
    Ok((DoAno { ano, pagadores, itens }, partes, g.chamada))
}

/// `GET /pacientes/{id}/pagamentos?ano=2026`: o que vai no papel, para conferir antes.
pub async fn pagamentos(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Ano>,
) -> Resposta<Json<DoAno>> {
    do_balcao(&s).or_else(|_| s.exige(Permissao::VerFinanceiro))?;
    let mut tx = app.tx(&s).await?;
    let (d, ..) = busca(&mut tx, &s, id, q.ano).await?;
    tx.commit().await?;
    Ok(Json(d))
}

/// `GET /pacientes/{id}/recibo-anual?ano=2026&cpf=`: o PDF. Feito na hora, com os números de agora: não fica guardado.
pub async fn pdf(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Ano>,
) -> Resposta<Response> {
    do_balcao(&s).or_else(|_| s.exige(Permissao::VerFinanceiro))?;
    let mut tx = app.tx(&s).await?;
    let (d, partes, paciente) = busca(&mut tx, &s, id, q.ano).await?;
    let mut casa = Casa::busca(&mut tx, &app, &s).await?;
    tx.commit().await?;
    let pedido = q.cpf.map(|c| so_letras(&c)).filter(|c| !c.is_empty());
    let mut quem = d.pagadores.into_iter().filter(|p| pedido.is_none() || p.cpf == pedido);
    let p = quem.next().ok_or_else(|| {
        Erro::conflito("sem_pagamento", format!("Não há pagamento desta pessoa em {}.", d.ano))
    })?;
    if quem.next().is_some() {
        return Err(Erro::conflito(
            "mais_de_um_pagador",
            "Mais de uma pessoa pagou neste ano. Escolha de quem é a declaração.",
        ));
    }
    let deste = |i: &Linha| if p.cpf.is_some() { i.cpf == p.cpf } else { i.pagador == p.nome };
    let mut do_ano: Vec<(Documento, ParteDoAno)> = vec![];
    for i in d.itens.iter().filter(|i| deste(i)) {
        for x in partes.iter().filter(|x| x.lancamento_id == i.lancamento_id && x.valor > 0) {
            let em = Documento::de(std::slice::from_ref(x))?;
            let pago = Pagamento {
                dia: i.dia.0,
                paciente: paciente.clone(),
                o_que: i.descricao.clone(),
                profissional: x.nome.clone().or_else(|| i.profissional.clone()),
                recibo: i.recibo.clone(),
                valor: x.valor,
            };
            match do_ano.iter_mut().find(|(d, _)| !d.outro(&em)) {
                Some((_, p)) => {
                    p.total += x.valor;
                    p.pagamentos.push(pago);
                }
                None => {
                    let p = ParteDoAno {
                        recebedor: em.recebedores.first().cloned().map(Into::into),
                        cnpj: em.cnpj.clone(),
                        pagamentos: vec![pago],
                        total: x.valor,
                    };
                    do_ano.push((em, p));
                }
            }
        }
    }
    let partes: Vec<ParteDoAno> = do_ano.into_iter().map(|(_, p)| p).collect();
    // No alto, o CNPJ só se o ano inteiro entrou nele. Empresa que ainda não disse o seu sai como sempre.
    casa.timbre.cnpj = match partes.as_slice() {
        [uma] => uma.cnpj.clone(),
        _ => None,
    };
    let peca = Peca::ReciboAnual(ReciboAnual {
        ano: d.ano,
        total: p.total,
        partes,
        de: p.nome,
        cpf: p.cpf,
        por: s.nome.clone(),
    });
    Ok(papeis::resposta(casa.imprime(peca).await?, &format!("recibo-anual-{}", d.ano)))
}
