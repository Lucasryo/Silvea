//! Acertar um pagamento sem perder a conta: devolver, trocar a forma, dividir em formas e dar desconto.
//! Nenhuma delas apaga nem reescreve o que entrou. Todas têm volta, pelo motor de desfazer.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    caixa::{Lancamento, confere_forma, le, sem_recuperado},
    dinheiro::TETO,
    producao,
    tipos::{com_historico, escrita, motivo, traduz},
};

/// Por que este pagamento não aceita a mudança.
fn precisa(l: &Lancamento, versao: i32, situacao: &str, senao: &str) -> Resposta<()> {
    if l.versao != versao {
        return Err(Erro::VersaoAntiga);
    }
    if l.situacao != situacao || l.estorno_de.is_some() {
        return Err(Erro::conflito("passo_invalido", senao.to_owned()));
    }
    Ok(())
}

/// Prende o pagamento e diz às outras telas que ele mudou. Quem chegou com a versão velha para aqui.
async fn prende(tx: &mut Tx, id: Uuid, versao: i32) -> Resposta<()> {
    let r = sqlx::query("update lancamentos set versao = versao + 1 where id = $1 and versao = $2")
        .bind(id)
        .bind(versao)
        .execute(&mut **tx)
        .await?;
    if r.rows_affected() == 1 { Ok(()) } else { Err(Erro::VersaoAntiga) }
}

/// Confere o PIN sem segurar nada no banco.
async fn com_pin(app: &App, s: &Sessao, pin: Option<String>, porque: &'static str) -> Resposta<()> {
    let pin = pin.ok_or_else(|| Erro::invalido("falta_pin", porque))?;
    app.exige_pin(s, &pin).await
}

async fn olha(app: &App, s: &Sessao, id: Uuid) -> Resposta<Lancamento> {
    let mut tx = app.tx(s).await?;
    let l = le(&mut tx, &s.clinica.fuso, id).await?;
    tx.commit().await?;
    Ok(l)
}

#[derive(Deserialize)]
pub struct Devolver {
    versao: i32,
    /// O id da saída. Mandar de novo o mesmo não devolve duas vezes.
    id: Option<Uuid>,
    /// Sem isto, tudo o que ainda não voltou.
    valor: Option<i64>,
    forma: String,
    pin: Option<String>,
    motivo: Option<String>,
}

/// Devolve o dinheiro, inteiro ou em parte. A entrada continua onde estava; nasce uma saída ligada a ela.
pub async fn devolve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(d): Corpo<Devolver>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    confere_forma(Some(&d.forma))?;
    let porque = motivo(d.motivo)?;
    let nova = d.id.unwrap_or_else(novo_id);
    let l = olha(&app, &s, id).await?;
    if d.id.is_some() && l.versao == d.versao + 1 {
        // Dois cliques: o segundo encontra a devolução que o primeiro fez.
        let ja = olha(&app, &s, nova).await;
        if let Ok(ja) = ja
            && ja.estorno_de == Some(id)
        {
            return Ok(Json(json!({ "pagamento": l, "devolucao": ja })));
        }
    }
    if l.tipo != "entrada" {
        return Err(Erro::conflito("passo_invalido", "Só se devolve dinheiro que entrou."));
    }
    precisa(
        &l,
        d.versao,
        "confirmado",
        "Este dinheiro ainda não entrou, ou já foi cancelado. Não há o que devolver.",
    )?;
    let valor = d.valor.unwrap_or(l.valor - l.devolvido);
    if valor > l.valor - l.devolvido {
        return Err(Erro::invalido("estorno_maior", "A devolução passa do que ainda resta deste pagamento."));
    }
    if valor < 1 {
        return Err(Erro::invalido("valor_invalido", "Confira o valor da devolução."));
    }
    com_pin(&app, &s, d.pin, "Mexer em dinheiro que já entrou pede o PIN.").await?;
    let mut tx = app.tx(&s).await?;
    prende(&mut tx, id, d.versao).await?;
    if sqlx::query_scalar("select exists (select 1 from glosas where lancamento_id = $1 and origem_id is not null and situacao = 'recuperada')")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?
    {
        return Err(Erro::conflito(
            "tem_recuperado",
            "Este dinheiro é de uma recusa recuperada do convênio. Cancele o pagamento, e a recusa volta para a fila.",
        ));
    }
    if valor == l.valor - l.devolvido {
        sem_recuperado(&mut tx, l.parte_de.unwrap_or(id)).await?;
    }
    escrita(
        concat!(
            "with o as (select * from lancamentos where id = $3), \
                  n as (insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, \
                          dia, confirmado_em, confirmado_por, paciente_id, convenio_id, compromisso_id, estorno_de, criado_por) \
                        select $1, $4, 'saida', 'confirmado', left('Devolução: ' || o.descricao, 200), 'devolucoes', $5, $6, \
                          h.hoje, h.hoje, now(), $2, o.paciente_id, o.convenio_id, o.compromisso_id, o.id, $2 \
                        from o, (select (now() at time zone $7)::date as hoje) h returning id, valor, forma), \
                  m as (select $3::uuid as id, $9::int as versao, jsonb_build_object('devolucao', n.id, 'valor', n.valor, \
                          'forma', n.forma, 'motivo', $8::text) as detalhe from n)",
            com_historico!("devolveu", "caixa")
        ),
        &s,
    )
    .bind(id)
    .bind(nova)
    .bind(valor)
    .bind(&d.forma)
    .bind(&s.clinica.fuso)
    .bind(&porque)
    .bind(d.versao + 1)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let raiz = l.parte_de.unwrap_or(id);
    let feitos = producao::da_pessoa(&mut tx, raiz).await?;
    producao::acerta(&mut tx, &s, raiz, Some(nova), false, &format!("Pagamento devolvido: {porque}")).await?;
    producao::devolvidos(&mut tx, &s.clinica.fuso, &feitos).await?;
    let pagamento = le(&mut tx, &s.clinica.fuso, id).await?;
    let devolucao = le(&mut tx, &s.clinica.fuso, nova).await?;
    tx.commit().await?;
    Ok(Json(json!({ "pagamento": pagamento, "devolucao": devolucao })))
}

fn confere_taxa(taxa: i64, valor: i64) -> Resposta<()> {
    if (0..=valor).contains(&taxa) {
        Ok(())
    } else {
        Err(Erro::invalido("taxa_maior", "A taxa passa do valor."))
    }
}

#[derive(Deserialize)]
pub struct Trocar {
    versao: i32,
    forma: String,
    /// A taxa da forma nova. Pix e dinheiro costumam ser zero.
    #[serde(default)]
    taxa: i64,
    motivo: Option<String>,
}

/// O dinheiro entrou, só que por outro caminho: era Pix e saiu como cartão. Valor, dia e quem recebeu ficam.
pub async fn troca_forma(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(t): Corpo<Trocar>,
) -> Resposta<Json<Lancamento>> {
    s.exige(Permissao::EditarFinanceiro)?;
    confere_forma(Some(&t.forma))?;
    let porque = motivo(t.motivo)?;
    let mut tx = app.tx(&s).await?;
    let l = le(&mut tx, &s.clinica.fuso, id).await?;
    if l.versao == t.versao + 1 && l.forma.as_deref() == Some(&t.forma) && l.taxa == t.taxa {
        tx.commit().await?;
        return Ok(Json(l));
    }
    precisa(&l, t.versao, "confirmado", "Só se troca a forma de dinheiro já confirmado.")?;
    confere_taxa(t.taxa, l.valor)?;
    libera(&mut tx).await?;
    escrita(
        concat!(
            "with v as (select forma, taxa from lancamentos where id = $3), \
                  m as (update lancamentos l set forma = $5, taxa = $6, versao = l.versao + 1 from v \
                        where l.id = $3 and l.versao = $4 \
                        returning l.id, l.versao, jsonb_build_object('de', v.forma, 'para', l.forma, 'taxa', l.taxa, \
                          'motivo', $7::text) as detalhe)",
            com_historico!("trocou_a_forma", "caixa")
        ),
        &s,
    )
    .bind(id)
    .bind(t.versao)
    .bind(&t.forma)
    .bind(t.taxa)
    .bind(&porque)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?
    .ok_or(Erro::VersaoAntiga)?;
    if l.tipo == "entrada" && l.taxa != t.taxa {
        producao::acerta(&mut tx, &s, l.parte_de.unwrap_or(id), None, true, &porque).await?;
    }
    let l = le(&mut tx, &s.clinica.fuso, id).await?;
    tx.commit().await?;
    Ok(Json(l))
}

/// Dinheiro confirmado não muda por cima. Estas rotas corrigem a forma, e o banco confere que é só ela.
pub async fn libera(tx: &mut Tx) -> Resposta<()> {
    sqlx::query("select set_config('app.corrige', 'sim', true)").execute(&mut **tx).await?;
    Ok(())
}

#[derive(Deserialize)]
struct Parte {
    forma: String,
    valor: i64,
    #[serde(default)]
    taxa: i64,
}

#[derive(Deserialize)]
pub struct Dividir {
    versao: i32,
    partes: Vec<Parte>,
    motivo: Option<String>,
}

/// Metade no Pix, metade no cartão. O primeiro lançamento encolhe e os outros nascem ligados a ele: o total do
/// caixa não muda um centavo.
pub async fn divide(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(d): Corpo<Dividir>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    let porque = motivo(d.motivo)?;
    if !(2..=6).contains(&d.partes.len()) || d.partes.iter().any(|p| !(1..=TETO).contains(&p.valor)) {
        return Err(Erro::invalido("partes_invalidas", "Divida em 2 a 6 formas, cada uma com o seu valor."));
    }
    for p in &d.partes {
        confere_forma(Some(&p.forma))?;
        confere_taxa(p.taxa, p.valor)?;
    }
    let mut tx = app.tx(&s).await?;
    let l = le(&mut tx, &s.clinica.fuso, id).await?;
    precisa(&l, d.versao, "confirmado", "Confirme o recebimento antes de dividir em formas.")?;
    if l.parte_de.is_some() {
        return Err(Erro::conflito(
            "ja_dividido",
            "Este já é parte de um pagamento dividido. Desfaça a divisão antes.",
        ));
    }
    if l.devolvido > 0 {
        return Err(Erro::conflito(
            "ja_devolvido",
            "Parte deste dinheiro já foi devolvida. Desfaça a devolução antes.",
        ));
    }
    if d.partes.iter().map(|p| p.valor).sum::<i64>() != l.valor {
        return Err(Erro::invalido("soma_diferente", "As formas precisam somar o valor do pagamento."));
    }
    libera(&mut tx).await?;
    let partes: Vec<Value> = d
        .partes
        .iter()
        .enumerate()
        .map(|(i, p)| {
            json!({ "id": if i == 0 { id } else { novo_id() }, "n": i, "forma": p.forma, "valor": p.valor, "taxa": p.taxa })
        })
        .collect();
    escrita(
        concat!(
            "with x as (select * from jsonb_to_recordset($5) x(id uuid, n int, forma text, valor bigint, taxa bigint)), \
                  o as (update lancamentos l set forma = x.forma, valor = x.valor, taxa = x.taxa, versao = l.versao + 1 \
                        from x where l.id = $3 and l.versao = $4 and x.n = 0 returning l.*), \
                  n as (insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, taxa, forma, \
                          vence_em, dia, confirmado_em, confirmado_por, pelo_banco, paciente_id, convenio_id, compromisso_id, orcamento_id, \
                          pacote_id, parcela, parcelas, parte_de, criado_por) \
                        select $1, x.id, o.tipo, o.situacao, o.descricao, o.categoria, x.valor, x.taxa, x.forma, o.vence_em, \
                          o.dia, o.confirmado_em, o.confirmado_por, o.pelo_banco, o.paciente_id, o.convenio_id, o.compromisso_id, \
                          o.orcamento_id, o.pacote_id, o.parcela, o.parcelas, o.id, $2 \
                        from o, x where x.n > 0 order by x.n), \
                  m as (select o.id, o.versao, jsonb_build_object('partes', $5, 'motivo', $6::text) as detalhe from o)",
            com_historico!("dividiu", "caixa")
        ),
        &s,
    )
    .bind(id)
    .bind(d.versao)
    .bind(Value::from(partes))
    .bind(&porque)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?
    .ok_or(Erro::VersaoAntiga)?;
    if l.tipo == "entrada" && d.partes.iter().map(|p| p.taxa).sum::<i64>() != l.taxa {
        producao::acerta(&mut tx, &s, id, None, true, &porque).await?;
    }
    let itens = da_familia(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

async fn da_familia(tx: &mut Tx, s: &Sessao, raiz: Uuid) -> Resposta<Vec<Lancamento>> {
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "select id from lancamentos where id = $1 or (parte_de = $1 and situacao <> 'cancelado') order by id <> $1, id",
    )
    .bind(raiz)
    .fetch_all(&mut **tx)
    .await?;
    let mut itens = Vec::with_capacity(ids.len());
    for id in ids {
        itens.push(le(tx, &s.clinica.fuso, id).await?);
    }
    Ok(itens)
}

#[derive(Deserialize)]
pub struct Descontar {
    versao: i32,
    /// O desconto inteiro sobre o valor cheio, não a diferença. Zero tira.
    valor: i64,
    pin: Option<String>,
    motivo: Option<String>,
}

/// Desconto no balcão, antes de receber. Depois que o dinheiro entrou, o caminho é devolver.
pub async fn desconta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(d): Corpo<Descontar>,
) -> Resposta<Json<Lancamento>> {
    s.exige(Permissao::EditarFinanceiro)?;
    let porque = motivo(d.motivo)?;
    let l = olha(&app, &s, id).await?;
    if l.versao == d.versao + 1 && l.desconto == d.valor {
        return Ok(Json(l));
    }
    if l.tipo != "entrada" {
        return Err(Erro::conflito("passo_invalido", "Desconto é só no que a clínica recebe."));
    }
    precisa(
        &l,
        d.versao,
        "previsto",
        "Este pagamento já foi confirmado. Para baixar o valor, devolva uma parte.",
    )?;
    if !(0..l.valor + l.desconto).contains(&d.valor) {
        return Err(Erro::invalido("desconto_maior", "O desconto precisa ser menor que o valor."));
    }
    com_pin(&app, &s, d.pin, "Baixar o valor de uma conta pede o seu PIN.").await?;
    let mut tx = app.tx(&s).await?;
    escrita(
        concat!(
            "with m as (update lancamentos set valor = valor + desconto - $5, desconto = $5, versao = versao + 1 \
                        where id = $3 and versao = $4 and situacao = 'previsto' \
                        returning id, versao, jsonb_build_object('desconto', desconto, 'valor', valor, 'motivo', $6::text) as detalhe)",
            com_historico!("deu_desconto", "caixa")
        ),
        &s,
    )
    .bind(id)
    .bind(d.versao)
    .bind(d.valor)
    .bind(&porque)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?
    .ok_or(Erro::VersaoAntiga)?;
    producao::acerta(&mut tx, &s, id, None, false, &porque).await?;
    let l = le(&mut tx, &s.clinica.fuso, id).await?;
    tx.commit().await?;
    Ok(Json(l))
}
