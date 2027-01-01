//! O que falta lançar no Receita Saúde, o recibo eletrônico da Receita Federal de quem atende e recebe no CPF. A Silvea
//! não lança lá: diz o que falta, com o que o aplicativo pede, e guarda o que a pessoa disse que lançou.
//!
//! O recibo é da data do pagamento, um para cada parcela (IN RFB 2.240/2024, art. 3º). O que atrasou pode ser lançado até
//! o último dia de fevereiro do ano seguinte ao do pagamento (ADE Cofis 11/2025), e o que foi lançado errado se cancela em
//! até dez dias (IN RFB 2.240/2024, art. 7º). Lido no manual do Receita Saúde, versão 2.1, outubro de 2025:
//! <https://www.gov.br/receitafederal/pt-br/centrais-de-conteudo/publicacoes/manuais/orientacao-tributaria/receita-saude-2.1.pdf>

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, areas,
    banco::Tx,
    erro::{Busca, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{Date, Month};
use uuid::Uuid;

use crate::tipos::{Dia, de_quem, do_balcao, registra, traduz};

/// As seis profissões da IN RFB 2.240/2024, art. 2º.
const DE_QUEM: &[&str] = &["medica", "odonto", "psicologia", "fisioterapia", "fono", "terapia_ocupacional"];
/// O Receita Saúde passou a ser obrigatório nos pagamentos deste ano em diante.
const COMECO: i32 = 2025;
/// Quantos se marcam de uma vez.
const DE_UMA_VEZ: usize = 500;

/// Até quando se lança o que foi pago neste dia.
fn prazo(pago: Date) -> Date {
    let ano = pago.year() + 1;
    Date::from_calendar_date(ano, Month::February, Month::February.length(ano)).unwrap_or(pago)
}

/// O primeiro dia que ainda se lança: o do ano passado só até o fim de fevereiro.
fn desde(hoje: Date) -> Date {
    let ano = if hoje <= prazo(hoje.replace_year(hoje.year() - 1).unwrap_or(hoje)) {
        hoje.year() - 1
    } else {
        hoje.year()
    };
    Date::from_calendar_date(ano.max(COMECO), Month::January, 1).unwrap_or(hoje)
}

#[derive(FromRow)]
struct Lido {
    lancamento_id: Uuid,
    profissional_id: Option<Uuid>,
    profissional: Option<String>,
    dia: Dia,
    paciente_id: Uuid,
    valor: i64,
    o_que: String,
    pagador: String,
    pagador_cpf: Option<String>,
    paciente: String,
    paciente_cpf: Option<String>,
    outro_paga: bool,
    marca_id: Option<Uuid>,
    lancado: Option<i64>,
    lancado_em: Option<Dia>,
}

impl Lido {
    /// `mudou`: foi lançado com um valor, e depois voltou dinheiro. Na Receita, cancela-se e lança-se o certo.
    fn situacao(&self) -> &'static str {
        match self.lancado {
            None => "falta",
            Some(v) if v == self.valor => "lancado",
            Some(_) => "mudou",
        }
    }
    /// O que o aplicativo da Receita pede e a Silvea ainda não sabe.
    fn falta(&self) -> Vec<&'static str> {
        [
            (self.pagador_cpf.is_none(), "cpf_de_quem_pagou"),
            (self.outro_paga && self.paciente_cpf.is_none(), "cpf_do_paciente"),
            (self.profissional_id.is_none(), "quem_atendeu"),
        ]
        .into_iter()
        .filter_map(|(falta, o_que)| falta.then_some(o_que))
        .collect()
    }
    fn mostra(&self) -> Value {
        json!({
            "lancamento_id": self.lancamento_id, "profissional_id": self.profissional_id, "profissional": self.profissional,
            "dia": self.dia, "paciente_id": self.paciente_id, "paciente": self.paciente, "paciente_cpf": self.paciente_cpf,
            "pagador": self.pagador, "pagador_cpf": self.pagador_cpf, "outro_paga": self.outro_paga, "o_que": self.o_que,
            "valor": self.valor, "marca_id": self.marca_id, "lancado": self.lancado, "lancado_em": self.lancado_em,
            "situacao": self.situacao(), "falta": self.falta(), "ate": Dia(prazo(self.dia.0)),
        })
    }
}

async fn le(tx: &mut Tx, de: Dia, ate: Dia, hoje: Dia, so: Option<&[Uuid]>) -> Resposta<Vec<Lido>> {
    Ok(sqlx::query_as(
        "select r.*, p.nome as profissional from receita_saude($1, $2, $3, $4) r \
         left join profissionais p on p.id = r.profissional_id order by r.dia, r.lancamento_id, r.profissional_id",
    )
    .bind(de)
    .bind(ate)
    .bind(hoje)
    .bind(so)
    .fetch_all(&mut **tx)
    .await?)
}

/// A pessoa recebe no CPF e é de uma das seis profissões.
async fn usa(tx: &mut Tx) -> Resposta<bool> {
    let casa = areas::da_casa(tx).await?;
    let sem_cnpj: bool = sqlx::query_scalar("select cnpj is null from clinicas where id = clinica_atual()")
        .fetch_one(&mut **tx)
        .await?;
    Ok(sem_cnpj && areas::alguma(&casa, DE_QUEM))
}

async fn hoje(tx: &mut Tx, s: &Sessao) -> Resposta<Dia> {
    Ok(sqlx::query_scalar("select (now() at time zone $1)::date")
        .bind(&s.clinica.fuso)
        .fetch_one(&mut **tx)
        .await?)
}

#[derive(Deserialize)]
pub struct Filtro {
    de: Option<Dia>,
    ate: Option<Dia>,
    /// Só os deste pagamento: é o que a janela do recibo pergunta.
    lancamento_id: Option<Uuid>,
}

/// `GET /receita-saude`: o que falta lançar e o que já foi, do mais antigo ao mais novo. Sem `de`, desde o primeiro dia que
/// ainda se lança.
pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    if f.lancamento_id.is_some() {
        do_balcao(&s).or_else(|_| s.exige(Permissao::VerFinanceiro))?;
    } else {
        s.exige(Permissao::VerFinanceiro)?;
    }
    let mut tx = app.tx(&s).await?;
    let hoje = hoje(&mut tx, &s).await?;
    let (de, ate) = (f.de.unwrap_or(Dia(desde(hoje.0))), f.ate.unwrap_or(hoje));
    if ate < de || (ate.0 - de.0).whole_days() > 800 {
        return Err(Erro::invalido("periodo_invalido", "Escolha um período de até dois anos."));
    }
    let so = f.lancamento_id.map(|l| vec![l]);
    let (usa, v) = (usa(&mut tx).await?, le(&mut tx, de, ate, hoje, so.as_deref()).await?);
    tx.commit().await?;
    let itens: Vec<Value> = v.iter().map(Lido::mostra).collect();
    Ok(Json(json!({ "usa": usa, "de": de, "ate": ate, "itens": itens })))
}

#[derive(Serialize, Default)]
pub struct Aviso {
    /// A clínica recebe no CPF. Sem isto, a tela não diz nada.
    usa: bool,
    falta: usize,
    valor: i64,
    /// Já lançados que mudaram depois, com devolução ou cancelamento.
    mudou: usize,
    /// O prazo do mais antigo que falta.
    ate: Option<Dia>,
    /// Os que faltam são do ano passado: o prazo deles acaba em fevereiro.
    do_ano_passado: usize,
}

/// `GET /receita-saude/aviso`: quantos faltam. Quem tem CNPJ recebe zero, sem conta nenhuma.
pub async fn aviso(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Aviso>> {
    s.exige(Permissao::VerFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    if !usa(&mut tx).await? {
        tx.commit().await?;
        return Ok(Json(Aviso::default()));
    }
    let hoje = hoje(&mut tx, &s).await?;
    let v = le(&mut tx, Dia(desde(hoje.0)), hoje, hoje, None).await?;
    tx.commit().await?;
    let falta: Vec<&Lido> = v.iter().filter(|x| x.situacao() == "falta").collect();
    Ok(Json(Aviso {
        usa: true,
        falta: falta.len(),
        valor: falta.iter().map(|x| x.valor).sum(),
        mudou: v.iter().filter(|x| x.situacao() == "mudou").count(),
        ate: falta.first().map(|x| Dia(prazo(x.dia.0))),
        do_ano_passado: falta.iter().filter(|x| x.dia.0.year() < hoje.0.year()).count(),
    }))
}

#[derive(Deserialize)]
struct Um {
    lancamento_id: Uuid,
    profissional_id: Option<Uuid>,
    /// O que a tela mostrou e a pessoa digitou na Receita.
    valor: i64,
}

#[derive(Deserialize)]
pub struct Marcar {
    itens: Vec<Um>,
    /// O dia em que a pessoa lançou. Sem isto, hoje.
    lancado_em: Option<Dia>,
}

/// `POST /receita-saude`: a pessoa diz que lançou. Marcar de novo o que mudou troca o valor guardado.
pub async fn marca(State(app): State<App>, Quem(s): Quem, Corpo(m): Corpo<Marcar>) -> Resposta<Json<Value>> {
    do_balcao(&s)?;
    if m.itens.is_empty() || m.itens.len() > DE_UMA_VEZ {
        return Err(Erro::invalido("nada_escolhido", "Escolha de 1 a 500 pagamentos."));
    }
    let mut tx = app.tx(&s).await?;
    let hoje = hoje(&mut tx, &s).await?;
    let em = m.lancado_em.unwrap_or(hoje);
    let ids: Vec<Uuid> = m.itens.iter().map(|i| i.lancamento_id).collect();
    // Prende o pagamento: quem devolve ao mesmo tempo espera, e a marca não nasce com o valor de antes.
    sqlx::query("select 1 from lancamentos where id = any($1) or parte_de = any($1) order by id for share")
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    let tudo = Dia(Date::from_calendar_date(2000, Month::January, 1).unwrap_or(hoje.0));
    let v = le(&mut tx, tudo, hoje, hoje, Some(&ids)).await?;
    let mut certos = vec![];
    for i in &m.itens {
        let x = v
            .iter()
            .find(|x| x.lancamento_id == i.lancamento_id && x.profissional_id == i.profissional_id)
            .ok_or(Erro::NaoEncontrado)?;
        if x.valor != i.valor || x.valor == 0 {
            return Err(Erro::conflito(
                "valor_mudou",
                "O valor de um pagamento mudou desde que a tela abriu. Confira antes de marcar.",
            ));
        }
        if em > hoje || em < x.dia {
            return Err(Erro::invalido(
                "dia_invalido",
                "O dia do lançamento fica entre o do pagamento e hoje.",
            ));
        }
        if (x.lancado, x.lancado_em) != (Some(x.valor), Some(em)) {
            certos.push(json!({ "id": x.marca_id.unwrap_or_else(novo_id), "lancamento_id": x.lancamento_id,
                "profissional_id": x.profissional_id, "valor": x.valor }));
        }
    }
    if let Some(primeiro) = certos.first().and_then(|c| c["id"].as_str()).and_then(|i| i.parse().ok()) {
        let (quantos, valor) = (certos.len(), certos.iter().filter_map(|c| c["valor"].as_i64()).sum::<i64>());
        sqlx::query(
            "insert into receita_saude_marcas (clinica_id, id, lancamento_id, profissional_id, valor, lancado_em, por) \
             select $1, x.id, x.lancamento_id, x.profissional_id, x.valor, $3, $2 \
             from jsonb_to_recordset($4) x(id uuid, lancamento_id uuid, profissional_id uuid, valor bigint) \
             on conflict (clinica_id, lancamento_id, profissional_id) do update \
               set valor = excluded.valor, lancado_em = excluded.lancado_em, por = excluded.por",
        )
        .bind(s.clinica.id)
        .bind(s.usuario)
        .bind(em)
        .bind(Value::from(certos))
        .execute(&mut *tx)
        .await
        .map_err(traduz)?;
        let detalhe = json!({ "quantos": quantos, "valor": valor, "lancado_em": em });
        registra(&mut tx, de_quem(&s), "lancou", ("receita_saude", primeiro, 1), detalhe).await?;
    }
    let v = le(&mut tx, tudo, hoje, hoje, Some(&ids)).await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": v.iter().map(Lido::mostra).collect::<Vec<_>>() })))
}

#[derive(Deserialize)]
pub struct Desmarcar {
    /// Os `marca_id`.
    ids: Vec<Uuid>,
}

/// `POST /receita-saude/desmarcar`: marcou por engano, ou cancelou lá. O pagamento volta a faltar, ou some se voltou inteiro.
pub async fn desmarca(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(d): Corpo<Desmarcar>,
) -> Resposta<Json<Value>> {
    do_balcao(&s)?;
    if d.ids.is_empty() || d.ids.len() > DE_UMA_VEZ {
        return Err(Erro::invalido("nada_escolhido", "Escolha de 1 a 500 pagamentos."));
    }
    let mut tx = app.tx(&s).await?;
    let foram: Vec<(Uuid, i64)> =
        sqlx::query_as("delete from receita_saude_marcas where id = any($1) returning id, valor")
            .bind(&d.ids)
            .fetch_all(&mut *tx)
            .await?;
    let Some(primeira) = foram.first() else { return Err(Erro::NaoEncontrado) };
    let detalhe = json!({ "quantos": foram.len(), "valor": foram.iter().map(|f| f.1).sum::<i64>() });
    registra(&mut tx, de_quem(&s), "tirou", ("receita_saude", primeira.0, 1), detalhe).await?;
    tx.commit().await?;
    Ok(Json(json!({ "tirou": foram.len() })))
}

#[cfg(test)]
mod testes {
    use time::macros::date;

    use super::*;

    #[test]
    fn o_prazo_e_o_fim_de_fevereiro_do_ano_seguinte() {
        // O exemplo do manual da Receita, e um ano bissexto.
        assert_eq!(prazo(date!(2025 - 06 - 10)), date!(2026 - 02 - 28));
        assert_eq!(prazo(date!(2027 - 12 - 31)), date!(2028 - 02 - 29));
        assert_eq!(desde(date!(2027 - 02 - 28)), date!(2026 - 01 - 01));
        assert_eq!(desde(date!(2027 - 03 - 01)), date!(2027 - 01 - 01));
        assert_eq!(desde(date!(2028 - 02 - 29)), date!(2027 - 01 - 01));
        assert_eq!(desde(date!(2025 - 01 - 15)), date!(2025 - 01 - 01));
    }
}
