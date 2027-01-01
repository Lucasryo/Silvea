//! Pagou a menos ou a mais. O que faltou vira uma conta aberta, ligada à que fechou. O que sobrou fica de crédito da
//! pessoa: já está no caixa, no dia em que entrou, e paga outra conta sem contar de novo.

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
use sqlx::{FromRow, types::Json as J};
use uuid::Uuid;

use crate::{
    balcao,
    caixa::{self, Confirmar, Lancamento, barra},
    corrige::libera,
    dinheiro::reparte,
    producao,
    tipos::{Dia, com_historico, escrita, traduz},
};

/// A conta `l` aceita ser paga em pedaços. Convênio e mensalidade do clube são contas de outro cuidado: ali decide gente.
macro_rules! se_parte {
    () => {
        "(l.tipo = 'entrada' and l.paciente_id is not null and l.convenio_id is null and l.parte_de is null \
           and not exists (select 1 from clube_mensalidades m where m.lancamento_id = l.id))"
    };
}
pub(crate) use se_parte;

/// Corta a conta aberta: ela fica com `paga`, e o que falta nasce ao lado, para o mesmo dia. O desconto e o atendimento
/// de quem produziu se repartem junto. Devolve a que falta. Quem chama já prendeu a conta e viu que ela se parte.
pub async fn parte(tx: &mut Tx, clinica: Uuid, conta: Uuid, paga: i64) -> Resposta<Uuid> {
    let (valor, desconto): (i64, i64) =
        sqlx::query_as("select valor, desconto from lancamentos where id = $1 and situacao = 'previsto'")
            .bind(conta)
            .fetch_one(&mut **tx)
            .await?;
    let falta = valor - paga;
    if paga <= 0 || falta <= 0 {
        return Err(Erro::Interno("conta partida fora do valor dela".into()));
    }
    let descontos = reparte(desconto, valor, &[paga, falta]);
    let (d_paga, d_falta) = (descontos[0], descontos[1]);
    let nova = novo_id();
    // Parcela de orçamento e de pacote tem número: a que falta vem depois das que já existem.
    sqlx::query(
        "with c as (select * from lancamentos where id = $2), \
           q as (select max(x.parcela)::smallint + 1 as n from c join lancamentos x on x.orcamento_id = c.orcamento_id or x.pacote_id = c.pacote_id), \
           n as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, desconto, vence_em, dia, paciente_id, \
                   orcamento_id, pacote_id, compromisso_id, parcela, parcelas, resto_de, criado_por) \
                 select $1, $3, c.tipo, c.descricao, c.categoria, $5, $7, c.vence_em, c.dia, c.paciente_id, \
                   c.orcamento_id, c.pacote_id, c.compromisso_id, coalesce(q.n, c.parcela), greatest(coalesce(q.n, 1), c.parcelas), c.id, c.criado_por \
                 from c, q returning id, versao), \
           m as (update lancamentos set valor = $4, desconto = $6, versao = versao + 1 where id = $2) \
         select avisa('caixa', n.id, n.versao) from n",
    )
    .bind(clinica)
    .bind(conta)
    .bind(nova)
    .bind(paga)
    .bind(falta)
    .bind(d_paga)
    .bind(d_falta)
    .execute(&mut **tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    producao::muda_de_conta(tx, clinica, &[conta], &[(conta, paga + d_paga), (nova, falta + d_falta)])
        .await?;
    Ok(nova)
}

/// A conta da clínica veio com outro valor: a de luz nunca é a que se previu. Ela passa a valer o que saiu, sem resto.
/// Repasse e devolução têm conta feita em outro lugar, e só se pagam inteiros.
async fn acerta(tx: &mut Tx, conta: Uuid, saiu: i64) -> Resposta<bool> {
    let mudou = sqlx::query(
        "update lancamentos set valor = $2, versao = versao + 1 where id = $1 and tipo = 'saida' and situacao = 'previsto' \
           and paciente_id is null and pacote_id is null and repasse_de is null and estorno_de is null and parte_de is null \
           and categoria not in ('repasses', 'devolucoes')",
    )
    .bind(conta)
    .bind(saiu)
    .execute(&mut **tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    Ok(mudou.rows_affected() == 1)
}

/// O dinheiro entra na conta `l`, já presa por quem chama. Veio menos: ela fecha com o que veio, e o que falta continua
/// aberto. Veio mais: ela fecha, e a sobra é crédito da pessoa. Convênio e mensalidade só se pagam
/// inteiros.
pub async fn quita(tx: &mut Tx, s: &Sessao, l: &Lancamento, c: &Confirmar) -> Resposta<Lancamento> {
    let veio = c.valor.unwrap_or(l.valor);
    // Conta que mudou, ou que já entrou: quem confirma sabe dizer o que houve.
    if veio == l.valor || l.situacao != "previsto" || l.versao != c.versao {
        return caixa::confirma_em(tx, s, l.id, c, None).await;
    }
    if l.tipo == "saida" && acerta(tx, l.id, veio).await? {
        let certo =
            Confirmar { versao: c.versao + 1, forma: c.forma.clone(), taxa: c.taxa, valor: Some(veio) };
        return caixa::confirma_em(tx, s, l.id, &certo, None).await;
    }
    let aceita: bool =
        sqlx::query_scalar(concat!("select ", se_parte!(), " from lancamentos l where l.id = $1"))
            .bind(l.id)
            .fetch_one(&mut **tx)
            .await?;
    if !aceita {
        return Err(Erro::conflito("conta_inteira", "Esta conta só se recebe inteira."));
    }
    let mut certo = Confirmar { versao: c.versao, forma: c.forma.clone(), taxa: c.taxa, valor: None };
    if veio < l.valor {
        parte(tx, s.clinica.id, l.id, veio).await?;
        certo.versao += 1;
    }
    let paga = caixa::confirma_em(tx, s, l.id, &certo, None).await?;
    if veio > l.valor {
        guarda(tx, s.clinica.id, l.id, veio - l.valor).await?;
    }
    Ok(paga)
}

/// A conta que entrou, com `falta` (a que ficou aberta com o resto) e `credito` (o que veio a mais).
pub async fn com_o_resto(tx: &mut Tx, l: &Lancamento) -> Resposta<Value> {
    let mut v = serde_json::to_value(l).map_err(|e| Erro::Interno(e.to_string()))?;
    let ficou = como_ficou(tx, l.id).await?;
    v["falta"] = ficou["falta"].clone();
    v["credito"] = ficou["credito"].clone();
    Ok(v)
}

/// O que sobrou de um pagamento que já fechou a conta. Fica no caixa, no mesmo dia, em nome da pessoa.
pub async fn guarda(tx: &mut Tx, clinica: Uuid, conta: Uuid, sobra: i64) -> Resposta<()> {
    sqlx::query(
        "with n as (insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, \
             confirmado_em, confirmado_por, pelo_banco, paciente_id, credito_de, criado_por) \
           select $1, $3, 'entrada', 'confirmado', left('Crédito: ' || l.descricao, 200), l.categoria, $4, l.forma, l.dia, l.dia, \
             l.confirmado_em, l.confirmado_por, l.pelo_banco, l.paciente_id, l.id, l.criado_por \
           from lancamentos l where l.id = $2 returning id, versao) select avisa('caixa', n.id, n.versao) from n",
    )
    .bind(clinica)
    .bind(conta)
    .bind(novo_id())
    .bind(sobra)
    .execute(&mut **tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    Ok(())
}

pub async fn saldo(tx: &mut Tx, paciente: Uuid) -> Resposta<i64> {
    Ok(sqlx::query_scalar("select credito_da_pessoa($1)").bind(paciente).fetch_one(&mut **tx).await?)
}

/// O que houve com uma conta que se pagou: `{valor, entrou, falta, credito}`. `falta` é a conta que ficou aberta, e
/// `credito`, o que entrou a mais.
pub async fn como_ficou(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    Ok(sqlx::query_scalar::<_, J<Value>>(
        "select jsonb_build_object('valor', l.valor, 'entrou', l.situacao = 'confirmado', \
           'falta', (select jsonb_build_object('id', r.id, 'valor', r.valor, 'versao', r.versao) from lancamentos r \
             where r.resto_de = l.id and r.situacao = 'previsto' limit 1), \
           'credito', (select coalesce(sum(k.valor), 0) from lancamentos k where k.credito_de = l.id and k.situacao = 'confirmado')) \
         from lancamentos l where l.id = $1",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?
    .0)
}

/// `GET /caixa/{id}/caiu`: o que aconteceu com a conta que o código mostrava, e em `saldo` o crédito que a pessoa pode usar nela.
pub async fn caiu(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    balcao::exige(&s)?;
    let mut tx = app.tx(&s).await?;
    let l = caixa::le(&mut tx, &s.clinica.fuso, id).await?;
    if !s.permissoes.tem(Permissao::EditarFinanceiro) && !l.do_balcao() {
        return Err(Erro::SemAcesso);
    }
    let mut v = como_ficou(&mut tx, id).await?;
    let aceita: bool =
        sqlx::query_scalar(concat!("select ", se_parte!(), " from lancamentos l where l.id = $1"))
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    v["saldo"] = match l.de_quem().filter(|_| aceita) {
        Some(p) => json!(saldo(&mut tx, p).await?),
        None => json!(0),
    };
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(FromRow)]
struct Credito {
    id: Uuid,
    valor: i64,
    forma: Option<String>,
    dia: Dia,
    resta: i64,
}

#[derive(Deserialize)]
pub struct Usar {
    versao: i32,
}

/// `POST /caixa/{id}/credito`: a conta aberta se paga com o crédito da pessoa, até onde ele der. O dinheiro não entra de
/// novo: sai do crédito e passa a ser desta conta, no dia em que caiu. Quem atendeu conta como recebido hoje.
pub async fn usa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(u): Corpo<Usar>,
) -> Resposta<Json<Value>> {
    balcao::exige(&s)?;
    let mut tx = app.tx(&s).await?;
    // Trava num comando e lê em outro: quem esperou precisa ver o que a outra pessoa gravou.
    let pode: Option<(bool, Option<Uuid>)> = sqlx::query_as(concat!(
        "select ",
        se_parte!(),
        ", l.paciente_id from lancamentos l where l.id = $1 for update of l"
    ))
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (se_parte, paciente) = pode.ok_or(Erro::NaoEncontrado)?;
    let l = caixa::le(&mut tx, &s.clinica.fuso, id).await?;
    if !s.permissoes.tem(Permissao::EditarFinanceiro) && !l.do_balcao() {
        return Err(Erro::SemAcesso);
    }
    if l.situacao != "previsto" || l.versao != u.versao {
        return Err(barra(&l, u.versao));
    }
    let Some(paciente) = paciente.filter(|_| se_parte) else {
        return Err(Erro::conflito(
            "credito_nao_serve",
            "O crédito não paga esta conta. Receba de outro jeito.",
        ));
    };
    let creditos: Vec<Credito> = sqlx::query_as(
        "select l.id, l.valor, l.forma, l.dia, l.valor - (select coalesce(sum(d.valor), 0)::bigint from lancamentos d \
             where d.estorno_de = l.id and d.situacao <> 'cancelado') as resta \
         from lancamentos l where l.paciente_id = $1 and l.credito_de is not null and l.situacao = 'confirmado' \
         order by l.dia, l.id for update of l",
    )
    .bind(paciente)
    .fetch_all(&mut *tx)
    .await?;
    libera(&mut tx).await?;
    let hoje: Dia = sqlx::query_scalar("select (now() at time zone $1)::date")
        .bind(&s.clinica.fuso)
        .fetch_one(&mut *tx)
        .await?;
    // O dinheiro é o mesmo e fica no dia dele: mês fechado não muda de soma.
    mesmo_dinheiro(&mut tx, true).await?;
    let (mut conta, mut falta) = (Some(id), l.valor);
    for k in creditos.iter().filter(|k| k.resta > 0) {
        let Some(esta) = conta else { break };
        let agora = k.resta.min(falta);
        conta = if agora < falta { Some(parte(&mut tx, s.clinica.id, esta, agora).await?) } else { None };
        falta -= agora;
        let lancado = lancado_na_receita(&mut tx, k).await?;
        encolhe(&mut tx, s.usuario, k, agora, l.descricao()).await?;
        let cheio: i64 = sqlx::query_scalar(
            "update lancamentos set situacao = 'confirmado', forma = $2, taxa = 0, confirmado_em = now(), confirmado_por = $3, \
                dia = $4, versao = versao + 1 where id = $1 and situacao = 'previsto' returning valor + desconto",
        )
        .bind(esta)
        .bind(k.forma.as_deref().unwrap_or("pix"))
        .bind(s.usuario)
        .bind(k.dia)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| traduz(e.into()))?;
        producao::recebe(&mut tx, esta, cheio, 0, hoje).await?;
        if let Some(em) = lancado {
            leva_a_marca(&mut tx, &s, k, esta, em, hoje).await?;
        }
    }
    mesmo_dinheiro(&mut tx, false).await?;
    let usado = l.valor - falta;
    if usado == 0 {
        return Err(Erro::conflito("sem_credito", "Esta pessoa não tem crédito agora."));
    }
    escrita(
        concat!(
            "with m as (select id, versao, jsonb_build_object('valor', $4::bigint) as detalhe from lancamentos where id = $3)",
            com_historico!("usou_credito", "caixa")
        ),
        &s,
    )
    .bind(id)
    .bind(usado)
    .fetch_one(&mut *tx)
    .await?;
    let resta = match conta {
        Some(c) => Some(caixa::le(&mut tx, &s.clinica.fuso, c).await?),
        None => None,
    };
    let (paga, sobra) = (caixa::le(&mut tx, &s.clinica.fuso, id).await?, saldo(&mut tx, paciente).await?);
    tx.commit().await?;
    Ok(Json(json!({ "lancamento": paga, "usado": usado, "falta": resta, "credito": sobra })))
}

pub async fn mesmo_dinheiro(tx: &mut Tx, sim: bool) -> Resposta<()> {
    sqlx::query("select set_config('app.mesmo_dinheiro', $1, true)")
        .bind(if sim { "sim" } else { "" })
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// O dia em que este crédito foi lançado no Receita Saúde, se foi e se o valor ainda é o de lá.
async fn lancado_na_receita(tx: &mut Tx, k: &Credito) -> Resposta<Option<Dia>> {
    Ok(sqlx::query_scalar(
        "select min(lancado_em) from receita_saude_marcas where lancamento_id = $1 having sum(valor) = $2",
    )
    .bind(k.id)
    .bind(k.resta)
    .fetch_optional(&mut **tx)
    .await?)
}

/// O recibo da Receita foi do dinheiro, e ele só trocou de conta: a marca vai junto, e ninguém lança duas vezes.
async fn leva_a_marca(tx: &mut Tx, s: &Sessao, k: &Credito, conta: Uuid, em: Dia, hoje: Dia) -> Resposta<()> {
    sqlx::query(
        "insert into receita_saude_marcas (clinica_id, id, lancamento_id, profissional_id, valor, lancado_em, por) \
         select $1, id_em_ordem(), r.lancamento_id, r.profissional_id, r.valor, $4, $2 \
         from receita_saude($5, $5, $6, array[$3]::uuid[]) r where r.valor > 0 on conflict do nothing",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(conta)
    .bind(em)
    .bind(k.dia)
    .bind(hoje)
    .execute(&mut **tx)
    .await?;
    for sql in [
        "update receita_saude_marcas m set valor = r.valor from receita_saude($2, $2, $3, array[$1]::uuid[]) r \
         where r.marca_id = m.id and r.valor > 0",
        "delete from receita_saude_marcas m using receita_saude($2, $2, $3, array[$1]::uuid[]) r \
         where r.marca_id = m.id and r.valor = 0",
    ] {
        sqlx::query(sql).bind(k.id).bind(k.dia).bind(hoje).execute(&mut **tx).await?;
    }
    Ok(())
}

/// Tira do crédito o que ele acabou de pagar. Inteiro, ele sai: o dinheiro agora é da outra conta.
async fn encolhe(tx: &mut Tx, quem: Uuid, k: &Credito, usado: i64, em: &str) -> Resposta<()> {
    let q = if usado == k.valor {
        sqlx::query(
            "with m as (update lancamentos set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $2, \
                 cancelado_motivo = left('Usado em ' || $3, 200), versao = versao + 1 where id = $1 returning id, versao) \
             select avisa('caixa', id, versao) from m",
        )
        .bind(k.id)
        .bind(quem)
        .bind(em)
    } else {
        sqlx::query(
            "with m as (update lancamentos set valor = valor - $2, versao = versao + 1 where id = $1 returning id, versao) \
             select avisa('caixa', id, versao) from m",
        )
        .bind(k.id)
        .bind(usado)
    };
    q.execute(&mut **tx).await.map_err(|e| traduz(e.into()))?;
    Ok(())
}
