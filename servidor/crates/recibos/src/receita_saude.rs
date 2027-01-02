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

use crate::{
    receita_arquivo::profissao,
    tipos::{Dia, de_quem, do_balcao, registra, traduz},
};

/// As seis profissões da IN RFB 2.240/2024, art. 2º.
const DE_QUEM: &[&str] = &["medica", "odonto", "psicologia", "fisioterapia", "fono", "terapia_ocupacional"];
/// O Receita Saúde passou a ser obrigatório nos pagamentos deste ano em diante.
const COMECO: i32 = 2025;
/// Quantos se marcam de uma vez: o que cabe num arquivo da Receita.
const DE_UMA_VEZ: usize = 1000;
/// Quantos a lista traz por página, e o máximo que a tela pede de uma vez.
const PAGINA: i64 = 100;
const PAGINA_MAXIMA: i64 = 500;

/// Até quando se lança o que foi pago neste dia.
fn prazo(pago: Date) -> Date {
    let ano = pago.year() + 1;
    Date::from_calendar_date(ano, Month::February, Month::February.length(ano)).unwrap_or(pago)
}

/// O primeiro dia que ainda se lança: o do ano passado só até o fim de fevereiro.
pub(crate) fn desde(hoje: Date) -> Date {
    let ano = if hoje <= prazo(hoje.replace_year(hoje.year() - 1).unwrap_or(hoje)) {
        hoje.year() - 1
    } else {
        hoje.year()
    };
    Date::from_calendar_date(ano.max(COMECO), Month::January, 1).unwrap_or(hoje)
}

#[derive(FromRow)]
pub(crate) struct Lido {
    pub lancamento_id: Uuid,
    pub profissional_id: Option<Uuid>,
    pub profissional: Option<String>,
    pub dia: Dia,
    pub paciente_id: Uuid,
    pub valor: i64,
    pub o_que: String,
    pub pagador: String,
    pub pagador_cpf: Option<String>,
    pub paciente: String,
    pub paciente_cpf: Option<String>,
    pub outro_paga: bool,
    pub marca_id: Option<Uuid>,
    pub lancado: Option<i64>,
    pub lancado_em: Option<Dia>,
}

impl Lido {
    /// `mudou`: foi lançado com um valor, e depois voltou dinheiro. Na Receita, cancela-se e lança-se o certo.
    pub fn situacao(&self) -> &'static str {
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

/// Os destes pagamentos, com os nomes.
async fn le(tx: &mut Tx, hoje: Dia, so: &[Uuid]) -> Resposta<Vec<Lido>> {
    Ok(sqlx::query_as(
        "select r.*, p.nome as profissional from receita_saude('2000-01-01', $1, $1, $2) r \
         left join profissionais p on p.id = r.profissional_id order by r.dia, r.lancamento_id, r.profissional_id",
    )
    .bind(hoje)
    .bind(so)
    .fetch_all(&mut **tx)
    .await?)
}

/// O que falta lançar de uma pessoa no período, o que mudou depois de lançado e o que ninguém disse de quem é. Só estes
/// levam nome e CPF.
pub(crate) async fn falta_de(tx: &mut Tx, de: Dia, ate: Dia, hoje: Dia, quem: Uuid) -> Resposta<Vec<Lido>> {
    Ok(sqlx::query_as(
        "select t.lancamento_id, t.profissional_id, p.nome as profissional, t.dia, t.paciente_id, t.valor, \
           coalesce(t.o_que, q.descricao) as o_que, q.pagador, q.pagador_cpf, q.paciente, q.paciente_cpf, q.outro_paga, \
           t.marca_id, t.lancado, t.lancado_em \
         from receita_partes($1, $2) t cross join lateral quem_pagou(t.lancamento_id, t.paciente_id, $3) q \
         left join profissionais p on p.id = t.profissional_id \
         where (t.profissional_id = $4 or t.profissional_id is null) and t.lancado is distinct from t.valor order by t.dia, t.lancamento_id",
    )
    .bind(de)
    .bind(ate)
    .bind(hoje)
    .bind(quem)
    .fetch_all(&mut **tx)
    .await?)
}

/// A casa é de uma das seis profissões e recebeu no CPF em algum dia do período, ou já lançou pagamento dele.
pub(crate) async fn usa(tx: &mut Tx, de: Dia, ate: Dia) -> Resposta<bool> {
    let casa = areas::da_casa(tx).await?;
    let no_cpf: bool = sqlx::query_scalar(
        "select dias_no_cpf() && daterange($1, $2, '[]') or exists (select 1 from receita_saude_marcas m \
             join lancamentos l on l.id = m.lancamento_id where l.dia between $1 and $2)",
    )
    .bind(de)
    .bind(ate)
    .fetch_one(&mut **tx)
    .await?;
    Ok(no_cpf && areas::alguma(&casa, DE_QUEM))
}

pub(crate) async fn hoje(tx: &mut Tx, s: &Sessao) -> Resposta<Dia> {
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
    /// `falta`, do mais antigo ao mais novo, com o que mudou, ou `lancado`, do mais novo ao mais antigo.
    ver: Option<String>,
    depois: Option<String>,
    quantos: Option<i64>,
}

/// Onde a página parou: o dia, o pagamento e quem atendeu, que é nulo quando ninguém sabe.
type Onde = (Dia, Uuid, Uuid);

fn le_onde(c: &str) -> Resposta<Onde> {
    let mut v = c.split('_');
    let onde = (|| {
        let dia = serde_json::from_value(Value::from(v.next()?)).ok()?;
        Some((dia, v.next()?.parse().ok()?, v.next()?.parse().ok()?))
    })();
    onde.filter(|_| v.next().is_none())
        .ok_or_else(|| Erro::invalido("cursor_invalido", "A lista mudou. Abra de novo."))
}

fn onde(x: &Lido) -> String {
    let dia = json!(x.dia);
    let quem = x.profissional_id.unwrap_or_default();
    format!("{}_{}_{quem}", dia.as_str().unwrap_or_default(), x.lancamento_id)
}

#[derive(FromRow)]
struct Conta {
    falta: i64,
    lancados: i64,
    vieram_pagos: i64,
    vieram_valor: i64,
    arquivos: sqlx::types::Json<Vec<Arquivo>>,
}

/// Um arquivo por ano e por quem atendeu, com quantos faltam lançar.
#[derive(Serialize, Deserialize)]
struct Arquivo {
    ano: String,
    profissional_id: Uuid,
    profissional: String,
    quantos: i64,
    #[serde(skip_serializing)]
    area: Option<String>,
    #[serde(skip_serializing)]
    conselho: Option<String>,
}

/// `GET /receita-saude`: o que falta lançar ou o que já foi, em páginas, com quantos são. Sem `de`, desde o primeiro dia que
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
    let usa = usa(&mut tx, de, ate).await?;
    if let Some(l) = f.lancamento_id {
        let v = le(&mut tx, hoje, &[l]).await?;
        tx.commit().await?;
        let itens: Vec<Value> = v.iter().filter(|x| x.dia >= de && x.dia <= ate).map(Lido::mostra).collect();
        return Ok(Json(json!({ "usa": usa, "de": de, "ate": ate, "itens": itens })));
    }
    let feitos = match f.ver.as_deref() {
        None | Some("falta") => false,
        Some("lancado") => true,
        _ => return Err(Erro::invalido("ver_invalido", "Escolha o que falta ou o que já foi lançado.")),
    };
    let (dia, lancamento, quem) = f
        .depois
        .as_deref()
        .map(le_onde)
        .transpose()?
        .map_or((None, None, None), |o| (Some(o.0), Some(o.1), Some(o.2)));
    let cabem = f.quantos.unwrap_or(PAGINA).clamp(1, PAGINA_MAXIMA);
    // Nome e CPF se buscam só para as linhas da página.
    let mut v: Vec<Lido> = sqlx::query_as(
        "with v as (select t.*, coalesce(t.profissional_id, '00000000-0000-0000-0000-000000000000') as quem from receita_partes($1, $2) t \
             where (t.lancado is not distinct from t.valor) = $4), \
           pagina as (select * from v where $5::date is null or case when $4 then (dia, lancamento_id, quem) < ($5, $6, $7) \
                else (dia, lancamento_id, quem) > ($5, $6, $7) end \
             order by case when $4 then dia end desc, case when $4 then lancamento_id end desc, case when $4 then quem end desc, \
               dia, lancamento_id, quem limit $8) \
         select t.lancamento_id, t.profissional_id, p.nome as profissional, t.dia, t.paciente_id, t.valor, \
           coalesce(t.o_que, q.descricao) as o_que, q.pagador, q.pagador_cpf, q.paciente, q.paciente_cpf, q.outro_paga, \
           t.marca_id, t.lancado, t.lancado_em \
         from pagina t cross join lateral quem_pagou(t.lancamento_id, t.paciente_id, $3) q \
         left join profissionais p on p.id = t.profissional_id order by t.dia, t.lancamento_id, t.quem",
    )
    .bind(de)
    .bind(ate)
    .bind(hoje)
    .bind(feitos)
    .bind(dia)
    .bind(lancamento)
    .bind(quem)
    .bind(cabem + 1)
    .fetch_all(&mut *tx)
    .await?;
    // A conta vai só na primeira página: as outras a tela já tem.
    let conta: Option<Conta> = if f.depois.is_some() {
        None
    } else {
        Some(
            sqlx::query_as(
                "with v as materialized (select t.profissional_id, extract(year from t.dia)::int::text as ano, t.lancado, t.valor \
                   from receita_partes($1, $2) t), \
                 a as (select v.ano, v.profissional_id, p.nome as profissional, p.area, p.conselho, count(*) as quantos \
                   from v join profissionais p on p.id = v.profissional_id where v.lancado is null group by 1, 2, 3, 4, 5) \
                 select (select count(*) from v where v.lancado is distinct from v.valor) as falta, \
                   (select count(*) from v where v.lancado = v.valor) as lancados, \
                   w.quantos as vieram_pagos, w.valor as vieram_valor, \
                   coalesce((select jsonb_agg(to_jsonb(a) order by a.ano, a.profissional) from a), '[]') as arquivos \
                 from (select count(*) as quantos, coalesce(sum(l.valor), 0)::bigint as valor from lancamentos l \
                   where l.dia between $1 and $2 and l.trazido_de is not null and l.tipo = 'entrada' and l.situacao = 'confirmado' \
                     and l.paciente_id is not null and l.convenio_id is null and l.forma is distinct from 'convenio' \
                     and ja_veio_pago(l) and l.dia <@ (select dias_no_cpf())) w",
            )
            .bind(de)
            .bind(ate)
            .fetch_one(&mut *tx)
            .await?,
        )
    };
    let casa = areas::da_casa(&mut tx).await?;
    tx.commit().await?;
    if feitos {
        v.reverse();
    }
    let mais = v.len() as i64 > cabem;
    v.truncate(cabem as usize);
    let proximo = v.last().filter(|_| mais).map(onde);
    let itens: Vec<Value> = v.iter().map(Lido::mostra).collect();
    let mut r = json!({ "usa": usa, "de": de, "ate": ate, "itens": itens, "proximo": proximo });
    if let Some(c) = conta {
        r["falta"] = c.falta.into();
        r["lancados"] = c.lancados.into();
        // Entrou no caixa e no recibo do ano, e não aqui: o papel é do sistema de onde veio.
        r["vieram_pagos"] = json!({ "quantos": c.vieram_pagos, "valor": c.vieram_valor });
        let tem = |a: &Arquivo| profissao(a.area.as_deref(), a.conselho.as_deref(), &casa).is_some();
        r["arquivos"] = json!(c.arquivos.0.into_iter().filter(tem).collect::<Vec<_>>());
    }
    Ok(Json(r))
}

#[derive(Serialize, FromRow, Default)]
pub struct Aviso {
    /// A clínica recebeu no CPF dentro do prazo. Sem isto, a tela não diz nada.
    usa: bool,
    falta: i64,
    valor: i64,
    /// Já lançados que mudaram depois, com devolução ou cancelamento.
    mudou: i64,
    /// O prazo do mais antigo que falta.
    ate: Option<Dia>,
    /// Os que faltam são do ano passado: o prazo deles acaba em fevereiro.
    do_ano_passado: i64,
}

/// `GET /receita-saude/aviso`: quantos faltam. Quem recebeu tudo no CNPJ recebe zero, sem conta nenhuma.
pub async fn aviso(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Aviso>> {
    s.exige(Permissao::VerFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    let hoje = hoje(&mut tx, &s).await?;
    if !usa(&mut tx, Dia(desde(hoje.0)), hoje).await? {
        tx.commit().await?;
        return Ok(Json(Aviso::default()));
    }
    let mut a: Aviso = sqlx::query_as(
        "select true as usa, count(*) filter (where t.lancado is null) as falta, \
           coalesce(sum(t.valor) filter (where t.lancado is null), 0)::bigint as valor, \
           count(*) filter (where t.lancado <> t.valor) as mudou, min(t.dia) filter (where t.lancado is null) as ate, \
           count(*) filter (where t.lancado is null and t.dia < date_trunc('year', $2::date)) as do_ano_passado \
         from receita_partes($1, $2) t",
    )
    .bind(Dia(desde(hoje.0)))
    .bind(hoje)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    a.ate = a.ate.map(|d| Dia(prazo(d.0)));
    Ok(Json(a))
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
        return Err(Erro::invalido("nada_escolhido", "Escolha de 1 a 1.000 pagamentos."));
    }
    let mut tx = app.tx(&s).await?;
    let hoje = hoje(&mut tx, &s).await?;
    let em = m.lancado_em.unwrap_or(hoje);
    let ids: Vec<Uuid> = m.itens.iter().map(|i| i.lancamento_id).collect();
    // Prende o pagamento: quem devolve ao mesmo tempo espera, e a marca não nasce com o valor de antes.
    sqlx::query(
        "select 1 from lancamentos where id in (with recursive j as (select unnest($1::uuid[]) as id union select l.id from j \
             join lancamentos l on coalesce(l.parte_de, l.credito_de, l.veio_de) = j.id) select id from j) order by id for share",
    )
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    let v = le(&mut tx, hoje, &ids).await?;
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
    let v = le(&mut tx, hoje, &ids).await?;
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
        return Err(Erro::invalido("nada_escolhido", "Escolha de 1 a 1.000 pagamentos."));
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
