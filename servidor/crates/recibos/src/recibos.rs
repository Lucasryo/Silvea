//! Recibo e comprovante de estorno. O número sai do banco, um atrás do outro, e o cancelado continua na lista: quem
//! confere a série não acha buraco. Recibo dado não muda. Errou, cancela e refaz, e o novo diz qual ele refez.

use assinatura::{
    Caneta, Casa, dados,
    papeis::{self, Rascunho},
};
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    correio::avisa_sobre,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    registros::{cpf_certo, so_letras},
    sessao::Quem,
};
use papel::{Estorno, ItemDinheiro, Peca, Profissional, Recibo, escrita};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as NoBanco};
use uuid::Uuid;

use crate::{
    recebe::{self, Documento, Recebeu},
    tipos::{Dia, Hora, Lista, com_pin, de_quem, do_balcao, exige, motivo, registra, traduz},
};

const PAGINA: u16 = 50;
/// O mês inteiro de uma clínica grande numa ida só, como no caixa.
const PAGINA_MAIOR: u16 = 3_000;
/// Quantos pagamentos cabem num recibo só.
const PAGAMENTOS: usize = 50;

#[derive(Deserialize)]
pub struct Pagador {
    nome: Option<String>,
    cpf: Option<String>,
}

impl Pagador {
    fn confere(self) -> Resposta<(String, Option<String>)> {
        let nome = exige(self.nome, 3, 160, "Quem pagou")?;
        let cpf = self.cpf.map(|c| so_letras(&c)).filter(|c| !c.is_empty());
        if cpf.as_ref().is_some_and(|c| !cpf_certo(c)) {
            return Err(Erro::invalido("cpf_invalido", "Confira o CPF de quem pagou."));
        }
        Ok((nome, cpf))
    }
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    /// Os pagamentos do caixa. De um pagamento dividido em formas, basta uma parte: as outras vêm junto.
    lancamentos: Vec<Uuid>,
    /// Sem isto, é o paciente, ou o responsável quando ele é menor de idade.
    pagador: Option<Pagador>,
}

#[derive(Serialize, FromRow)]
pub struct Item {
    pub id: Uuid,
    tipo: String,
    numero: String,
    paciente_id: Option<Uuid>,
    paciente: Option<String>,
    pagador: String,
    pagador_cpf: Option<String>,
    valor: i64,
    pago_em: Dia,
    emitido_em: Hora,
    emitido_por: Option<String>,
    cancelado_em: Option<Hora>,
    cancelado_motivo: Option<String>,
    refaz: Option<Uuid>,
    refeito_por: Option<Uuid>,
    lancamentos: Vec<Uuid>,
    versao: i32,
    /// Saiu no nome de quem não recebeu: cancele e refaça. O papel não muda sozinho.
    #[sqlx(skip)]
    recebeu_outro: Option<DeOutro>,
    #[serde(skip)]
    dados: NoBanco<Escrito>,
}

/// O que o recibo diz e quem foi.
#[derive(Serialize)]
struct DeOutro {
    diz: String,
    foi: String,
}

macro_rules! colunas {
    () => {
        "select r.id, r.tipo, r.ano || '/' || lpad(r.numero::text, 5, '0') as numero, r.paciente_id, \
            coalesce(p.nome_social, p.nome) as paciente, r.pagador, r.pagador_cpf, r.valor, r.pago_em, r.emitido_em, \
            u.nome as emitido_por, r.cancelado_em, r.cancelado_motivo, r.refaz, \
            (select x.id from recibos x where x.refaz = r.id order by x.id desc limit 1) as refeito_por, \
            (select array_agg(l.lancamento_id order by l.lancamento_id) from recibo_lancamentos l where l.recibo_id = r.id) \
              as lancamentos, r.versao, r.dados \
         from recibos r left join pacientes p on p.id = r.paciente_id left join usuarios u on u.id = r.emitido_por "
    };
}

#[derive(Deserialize)]
pub struct Filtro {
    paciente_id: Option<Uuid>,
    lancamento_id: Option<Uuid>,
    /// Pelo dia do dinheiro.
    de: Option<Dia>,
    ate: Option<Dia>,
    cursor: Option<Uuid>,
    /// Quantos por página. Sem isto, cinquenta.
    limite: Option<u16>,
    /// Só os que saíram no nome de quem não recebeu. A página pode vir curta: quem diz se há mais é o cursor.
    #[serde(default)]
    outro: bool,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Lista<Item>>> {
    // O balcão abre o recibo de uma pessoa. A lista inteira diz quanto a clínica recebeu.
    if f.paciente_id.is_some() || f.lancamento_id.is_some() {
        do_balcao(&s).or_else(|_| s.exige(Permissao::VerFinanceiro))?;
    } else {
        s.exige(Permissao::VerFinanceiro)?;
    }
    let limite = f.limite.unwrap_or(PAGINA).clamp(1, PAGINA_MAIOR);
    let mut tx = app.tx(&s).await?;
    // Quem recebe sempre no mesmo CNPJ só confere o papel que diz outra coisa.
    let sempre = if f.outro { recebe::so_um_cnpj(&mut tx).await? } else { None };
    let mut itens: Vec<Item> = sqlx::query_as(concat!(
        colunas!(),
        "where ($1::uuid is null or r.paciente_id = $1) \
           and ($2::uuid is null or r.id in (select x.recibo_id from recibo_lancamentos x where x.lancamento_id = $2) or r.id = recibo_deste($2)) \
           and ($3::date is null or r.pago_em >= $3) and ($4::date is null or r.pago_em <= $4) \
           and ($5::uuid is null or r.id < $5) \
           and (not $7 or (r.cancelado_em is null and r.dados ?| array['cnpj', 'recebedores', 'recebeu'] \
             and ($8::text is null or r.dados->>'cnpj' is distinct from $8))) order by r.id desc limit $6"
    ))
    .bind(f.paciente_id)
    .bind(f.lancamento_id)
    .bind(f.de)
    .bind(f.ate)
    .bind(f.cursor)
    .bind(i64::from(limite) + 1)
    .bind(f.outro)
    .bind(sempre)
    .fetch_all(&mut *tx)
    .await?;
    confere_quem_recebeu(&mut tx, &mut itens).await?;
    tx.commit().await?;
    let mut l = Lista::corta(itens, limite.into(), |i| i.id);
    if f.outro {
        l.itens.retain(|i| i.recebeu_outro.is_some());
    }
    Ok(Json(l))
}

async fn le(tx: &mut Tx, id: Uuid) -> Resposta<Item> {
    let mut r: Item = sqlx::query_as(concat!(colunas!(), "where r.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    confere_quem_recebeu(tx, std::slice::from_mut(&mut r)).await?;
    Ok(r)
}

/// Aponta o recibo que saiu no nome de quem não recebeu. Numa ida só, e só dos que valem.
async fn confere_quem_recebeu(tx: &mut Tx, v: &mut [Item]) -> Resposta<()> {
    let valem = || v.iter().filter(|r| r.cancelado_em.is_none() && r.dados.0.documento().is_some());
    let mut ids: Vec<Uuid> = valem().flat_map(|r| r.lancamentos.iter().copied()).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Ok(());
    }
    let partes = recebe::de(tx, &ids.into_iter().map(|id| (id, 1)).collect::<Vec<_>>()).await?;
    for r in v.iter_mut().filter(|r| r.cancelado_em.is_none()) {
        let Some(escrito) = r.dados.0.documento() else { continue };
        let dele: Vec<_> =
            partes.iter().filter(|p| r.lancamentos.contains(&p.lancamento_id)).cloned().collect();
        // O que ninguém sabe de quem foi não acusa o papel.
        if dele.iter().any(|p| p.nome.is_none() && p.cnpj.is_none()) {
            continue;
        }
        let foi = match Documento::sem_exigir(&dele) {
            Some(d) if d.outro(&escrito) => d.diz(),
            Some(_) => continue,
            None => "parte no CPF e parte no CNPJ".into(),
        };
        r.recebeu_outro = Some(DeOutro { diz: escrito.diz(), foi });
    }
    Ok(())
}

pub async fn um(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Item>> {
    do_balcao(&s).or_else(|_| s.exige(Permissao::VerFinanceiro))?;
    let mut tx = app.tx(&s).await?;
    let r = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(r))
}

/// O que o papel diz além das colunas, como saiu.
#[derive(Clone, Serialize, Deserialize)]
struct Escrito {
    /// Quando quem pagou não é o paciente.
    paciente: Option<String>,
    itens: Vec<(String, i64)>,
    formas: Vec<(String, i64)>,
    profissional: Option<(String, Option<String>)>,
    por: String,
    /// Só no estorno.
    de_que: Option<String>,
    motivo: Option<String>,
    /// Uma pessoa só, do jeito que os recibos de antes guardavam.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recebeu: Option<Recebeu>,
    /// O CNPJ do dia, ou as pessoas que receberam no CPF.
    #[serde(flatten)]
    em: Documento,
}

impl Escrito {
    /// Quem recebeu, como o papel saiu. Vazio no que é de antes de o papel guardar isto.
    fn documento(&self) -> Option<Documento> {
        let mut d = self.em.clone();
        if d.recebedores.is_empty() {
            d.recebedores.extend(self.recebeu.clone());
        }
        (d.cnpj.is_some() || !d.recebedores.is_empty()).then_some(d)
    }
}

#[derive(FromRow)]
pub(crate) struct Pago {
    pub id: Uuid,
    tipo: String,
    situacao: String,
    descricao: String,
    /// O que ficou, sem o que já foi devolvido.
    pub valor: i64,
    forma: Option<String>,
    pub dia: Dia,
    pub paciente_id: Option<Uuid>,
    estorno_de: Option<Uuid>,
    parcela: i16,
    parcelas: i16,
    profissional_id: Option<Uuid>,
}

/// Os pagamentos pedidos e as outras partes de cada um. Confere que são dinheiro da mesma pessoa.
pub(crate) async fn pagos(tx: &mut Tx, ids: &[Uuid]) -> Resposta<Vec<Pago>> {
    if ids.is_empty() || ids.len() > PAGAMENTOS {
        return Err(Erro::invalido("pagamentos_invalidos", "Escolha de 1 a 50 pagamentos."));
    }
    let l: Vec<Pago> = sqlx::query_as(
        "with raiz as (select coalesce(parte_de, id) as id from lancamentos where id = any($1)), \
              deles as (select id from raiz union select x.id from raiz r join lancamentos x on x.parte_de = r.id) \
         select l.id, l.tipo, l.situacao, l.descricao, l.forma, l.dia, l.paciente_id, l.estorno_de, l.parcela, l.parcelas, \
             l.valor - (select coalesce(sum(d.valor), 0)::bigint from lancamentos d where d.estorno_de = l.id \
                        and d.situacao <> 'cancelado') as valor, \
             coalesce((select x.profissional_id from producao x where x.lancamento_id = case when l.parte_de is null then l.id else l.parte_de end \
                       order by x.id limit 1), c.profissional_id) as profissional_id \
         from lancamentos l left join compromissos c on c.id = l.compromisso_id \
         where l.id = any($1 || array(select id from deles)) and (l.id = any($1) or l.situacao <> 'cancelado') \
         order by l.dia, l.id",
    )
    .bind(ids)
    .fetch_all(&mut **tx)
    .await?;
    if ids.iter().any(|id| !l.iter().any(|x| x.id == *id)) {
        return Err(Erro::NaoEncontrado);
    }
    if l.iter().any(|x| x.situacao != "confirmado") {
        return Err(Erro::conflito(
            "nao_entrou",
            "Confirme o recebimento antes: papel é só de dinheiro que entrou.",
        ));
    }
    if l.iter().any(|x| x.paciente_id != l[0].paciente_id) {
        return Err(Erro::invalido("pessoas_diferentes", "Estes pagamentos são de pessoas diferentes."));
    }
    if l.iter().any(|x| x.dia.0.year() != l[0].dia.0.year()) {
        return Err(Erro::invalido(
            "anos_diferentes",
            "Estes pagamentos são de anos diferentes, e o imposto de renda conta por ano. Faça um papel para cada.",
        ));
    }
    let l: Vec<Pago> = l.into_iter().filter(|x| x.valor > 0).collect();
    if l.is_empty() {
        return Err(Erro::conflito("ja_devolvido", "Este dinheiro já foi devolvido inteiro."));
    }
    Ok(l)
}

pub(crate) fn so_entrada(l: &[Pago]) -> bool {
    l.iter().all(|x| x.tipo == "entrada")
}

/// Quem paga, com o nome do documento: é o que a Receita confere. Pelo animal, paga o tutor.
#[derive(FromRow)]
pub(crate) struct Gente {
    pub nome: String,
    /// Como a pessoa quer ser chamada.
    pub chamada: String,
    pub cpf: Option<String>,
    /// Não paga por si: é criança, ou é um animal.
    menor: bool,
    /// Do animal, é o tutor.
    responsavel_nome: Option<String>,
    responsavel_cpf: Option<String>,
}

impl Gente {
    pub fn paga(&self) -> (String, Option<String>) {
        match &self.responsavel_nome {
            Some(n) if self.menor => (n.clone(), self.responsavel_cpf.clone()),
            _ => (self.nome.clone(), self.cpf.clone()),
        }
    }
}

pub(crate) async fn gente(tx: &mut Tx, s: &Sessao, paciente: Uuid) -> Resposta<Gente> {
    sqlx::query_as(
        "select p.nome, coalesce(p.nome_social, p.nome) as chamada, p.cpf, \
             t.id is not null or coalesce(p.nascimento > (now() at time zone $2)::date - interval '18 years', false) as menor, \
             coalesce(t.nome, f.responsavel_nome) as responsavel_nome, \
             case when t.id is null then f.responsavel_cpf else t.cpf end as responsavel_cpf \
         from pacientes p left join pacientes_ficha f on f.paciente_id = p.id \
         left join animais a on a.paciente_id = p.id left join tutores t on t.id = a.tutor_id where p.id = $1",
    )
    .bind(paciente)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

fn da_forma(f: Option<&str>) -> &'static str {
    match f {
        Some("pix") => "Pix",
        Some("credito") => "Cartão de crédito",
        Some("debito") => "Cartão de débito",
        Some("dinheiro") => "Dinheiro",
        Some("boleto") => "Boleto",
        Some("convenio") => "Convênio",
        Some("transferencia") => "Transferência",
        _ => "Outra forma",
    }
}

/// Grava o recibo numa transação aberta. O número nasce aqui, e volta se ela não terminar.
async fn emite(
    tx: &mut Tx,
    s: &Sessao,
    id: Uuid,
    ids: &[Uuid],
    pagador: Option<(String, Option<String>)>,
    refaz: Option<Uuid>,
) -> Resposta<()> {
    let l = pagos(tx, ids).await?;
    let estorno = l[0].estorno_de;
    if estorno.is_some() && l.len() > 1 || estorno.is_none() && !so_entrada(&l) {
        return Err(Erro::invalido(
            "nao_e_recebimento",
            "Recibo é do que a clínica recebeu. De uma devolução, faça um comprovante para cada.",
        ));
    }
    let gente = match l[0].paciente_id {
        Some(p) => Some(gente(tx, s, p).await?),
        None => None,
    };
    let (nome, cpf) = pagador
        .or_else(|| gente.as_ref().map(Gente::paga))
        .ok_or_else(|| Erro::invalido("falta_pagador", "Diga quem pagou."))?;
    // Só quando foi uma pessoa que atendeu: com duas, o papel não escolhe.
    let com = l[0].profissional_id.filter(|p| l.iter().all(|x| x.profissional_id == Some(*p)));
    let profissional = match com {
        Some(p) => Some(dados::profissional(tx, p).await?.papel),
        None => None,
    };
    let (de_que, motivo) = match estorno {
        Some(de) => {
            let (a, b): (String, Option<String>) = sqlx::query_as(
                "select coalesce((select 'ao recibo ' || r.ano || '/' || lpad(r.numero::text, 5, '0') || ', de ' \
                                    || to_char(r.pago_em, 'DD/MM/YYYY') \
                                  from recibos r where r.id = recibo_deste(l.id)), \
                                 'ao pagamento de ' || to_char(l.dia, 'DD/MM/YYYY')), \
                        (select h.detalhe ->> 'motivo' from auditoria h where h.alvo_id = l.id and h.acao in ('devolveu', 'acertou') \
                           and h.detalhe ->> 'devolucao' = $2 order by h.id desc limit 1) \
                 from lancamentos l where l.id = $1",
            )
            .bind(de)
            .bind(l[0].id.to_string())
            .fetch_one(&mut **tx)
            .await?;
            (Some(a), b)
        }
        None => (None, None),
    };
    let mut formas: Vec<(String, i64)> = vec![];
    let mut itens: Vec<(String, i64)> = vec![];
    for x in &l {
        let soma =
            |onde: &mut Vec<(String, i64)>, nome: String| match onde.iter_mut().find(|(n, _)| *n == nome) {
                Some((_, v)) => *v += x.valor,
                None => onde.push((nome, x.valor)),
            };
        soma(&mut formas, da_forma(x.forma.as_deref()).to_owned());
        // Pagamento em duas formas é uma coisa só, paga de dois jeitos.
        soma(
            &mut itens,
            if x.parcelas > 1 {
                format!("{}, parcela {} de {}", x.descricao, x.parcela, x.parcelas)
            } else {
                x.descricao.clone()
            },
        );
    }
    let valor: i64 = l.iter().map(|x| x.valor).sum();
    let partes = recebe::de(tx, &l.iter().map(|x| (x.id, x.valor)).collect::<Vec<_>>()).await?;
    let em = Documento::de(&partes)?;
    let escrito = Escrito {
        paciente: gente.as_ref().filter(|g| g.nome != nome).map(|g| g.chamada.clone()),
        itens,
        formas,
        profissional: profissional.map(|p| (p.nome, p.conselho)),
        por: s.nome.clone(),
        de_que,
        motivo,
        recebeu: None,
        em,
    };
    let numero: String = sqlx::query_scalar(
        "insert into recibos (clinica_id, id, tipo, paciente_id, pagador, pagador_cpf, valor, pago_em, dados, refaz, \
             emitido_por) values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) \
         returning ano || '/' || lpad(numero::text, 5, '0')",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(if estorno.is_some() { "estorno" } else { "recibo" })
    .bind(l[0].paciente_id)
    .bind(&nome)
    .bind(cpf)
    .bind(valor)
    .bind(l.iter().map(|x| x.dia).max())
    .bind(NoBanco(&escrito))
    .bind(refaz)
    .bind(s.usuario)
    .fetch_one(&mut **tx)
    .await
    .map_err(traduz)?;
    sqlx::query(
        "insert into recibo_lancamentos (clinica_id, recibo_id, lancamento_id, valor) \
         select $1, $2, x.id, x.valor from unnest($3::uuid[], $4::bigint[]) x(id, valor)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(l.iter().map(|x| x.id).collect::<Vec<_>>())
    .bind(l.iter().map(|x| x.valor).collect::<Vec<_>>())
    .execute(&mut **tx)
    .await
    .map_err(traduz)?;
    if estorno.is_none() && l[0].paciente_id.is_some() {
        avisa_sobre(tx, "recibo", id).await?;
    }
    let detalhe = json!({ "numero": numero, "valor": valor, "refaz": refaz });
    registra(tx, de_quem(s), "emitiu", ("recibo", id, 1), detalhe).await
}

/// Quem já mandou este pedido recebe a mesma resposta.
async fn ja_existe(tx: &mut Tx, id: Option<Uuid>) -> Resposta<Option<Item>> {
    let Some(id) = id else { return Ok(None) };
    match le(tx, id).await {
        Ok(r) => Ok(Some(r)),
        Err(Erro::NaoEncontrado) => Ok(None),
        Err(e) => Err(e),
    }
}

pub async fn cria(State(app): State<App>, Quem(s): Quem, Corpo(n): Corpo<Novo>) -> Resposta<Response> {
    do_balcao(&s)?;
    let pagador = n.pagador.map(Pagador::confere).transpose()?;
    let mut tx = app.tx(&s).await?;
    if let Some(r) = ja_existe(&mut tx, n.id).await? {
        tx.commit().await?;
        return Ok(Json(r).into_response());
    }
    let id = n.id.unwrap_or_else(novo_id);
    emite(&mut tx, &s, id, &n.lancamentos, pagador, None).await?;
    let r = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(r)).into_response())
}

#[derive(Deserialize)]
pub struct Refaz {
    id: Option<Uuid>,
    pagador: Option<Pagador>,
}

#[derive(Deserialize)]
pub struct Cancela {
    versao: i32,
    motivo: Option<String>,
    pin: Option<String>,
    /// Com isto, o novo nasce na mesma hora, com os mesmos pagamentos.
    refazer: Option<Refaz>,
}

/// Cancela e, se pedido, já refaz. O número do cancelado não volta para a fila: fica na lista, dizendo que não vale.
pub async fn cancela(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Cancela>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    let porque = motivo(c.motivo, 5)?;
    let (novo, pagador) = match c.refazer {
        Some(r) => (Some(r.id.unwrap_or_else(novo_id)), r.pagador.map(Pagador::confere).transpose()?),
        None => (None, None),
    };
    com_pin(&app, &s, c.pin).await?;
    let mut tx = app.tx(&s).await?;
    let antes = le(&mut tx, id).await?;
    if antes.cancelado_em.is_some() {
        // Dois cliques: o segundo encontra o que o primeiro fez.
        if antes.versao == c.versao + 1 && (novo.is_none() || novo == antes.refeito_por) {
            let refeito = ja_existe(&mut tx, novo).await?;
            tx.commit().await?;
            return Ok(Json(json!({ "recibo": antes, "novo": refeito })));
        }
        return Err(Erro::conflito("ja_cancelado", "Este recibo já está cancelado."));
    }
    let mudou = sqlx::query(
        "update recibos set cancelado_em = now(), cancelado_por = $3, cancelado_motivo = $4, versao = versao + 1 \
         where id = $1 and versao = $2",
    )
    .bind(id)
    .bind(c.versao)
    .bind(s.usuario)
    .bind(&porque)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    if mudou.rows_affected() == 0 {
        return Err(Erro::VersaoAntiga);
    }
    papeis::cancela(&mut tx, "recibo", id).await?;
    let detalhe = json!({ "numero": antes.numero, "motivo": porque, "refeito_por": novo });
    registra(&mut tx, de_quem(&s), "cancelou", ("recibo", id, c.versao + 1), detalhe).await?;
    let refeito = match novo {
        Some(n) => {
            // O crédito que estava no cancelado pode ter pago outra conta: o novo diz o dinheiro onde ele está.
            let ids: Vec<Uuid> = sqlx::query_scalar(
                "select l.id from lancamentos l where l.situacao = 'confirmado' and l.paciente_id is not distinct from $3 \
                   and (l.id = any($1) or l.recibo_de = $2) order by l.dia, l.id",
            )
            .bind(&antes.lancamentos)
            .bind(id)
            .bind(antes.paciente_id)
            .fetch_all(&mut *tx)
            .await?;
            // Mantém quem pagou, a menos que seja isso que estava errado.
            let quem = pagador.unwrap_or_else(|| (antes.pagador.clone(), antes.pagador_cpf.clone()));
            emite(&mut tx, &s, n, &ids, Some(quem), Some(id)).await?;
            Some(le(&mut tx, n).await?)
        }
        None => None,
    };
    let r = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(json!({ "recibo": r, "novo": refeito })))
}

#[derive(Deserialize)]
pub struct Via {
    /// 2 é a segunda via, e o papel diz isso.
    #[serde(default)]
    via: u8,
}

/// `GET /recibos/{id}/pdf`. Na primeira vez desenha e guarda; depois entrega o mesmo arquivo. O cancelado sai com
/// "cancelado" atravessado, e não ganha código de conferência novo.
pub async fn pdf(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(v): Busca<Via>,
) -> Resposta<Response> {
    do_balcao(&s).or_else(|_| s.exige(Permissao::VerFinanceiro))?;
    let segunda = v.via == 2;
    let ordem = i16::from(segunda);
    let mut tx = app.tx(&s).await?;
    let r = le(&mut tx, id).await?;
    let nome = format!("{}-{}", r.tipo, r.numero);
    if r.cancelado_em.is_none()
        && let Some(b) = papeis::bytes(&mut tx, "recibo", id, ordem).await?
    {
        tx.commit().await?;
        return Ok(papeis::resposta(b, &nome));
    }
    let NoBanco(mut e) = r.dados.clone();
    // O recibo de antes, sem isto escrito, leva o de quem recebeu naquele dia. Não se sabendo, sai como saía.
    let em = match e.documento() {
        Some(d) => d,
        None => {
            let dele: Vec<(Uuid, i64)> =
                sqlx::query_as("select lancamento_id, valor from recibo_lancamentos where recibo_id = $1")
                    .bind(id)
                    .fetch_all(&mut *tx)
                    .await?;
            Documento::de(&recebe::de(&mut tx, &dele).await?).unwrap_or_default()
        }
    };
    let mut casa = Casa::busca(&mut tx, &app, &s).await?;
    tx.commit().await?;
    // Recebido no CPF, o papel não leva o CNPJ que a clínica tem hoje.
    if em.cnpj.is_some() || !em.recebedores.is_empty() {
        casa.timbre.cnpj.clone_from(&em.cnpj);
    }
    e.em = em;
    let peca = peca(&r, e, segunda);
    if r.cancelado_em.is_some() {
        let folha = papel::Folha { marca: Some("cancelado".into()), ..casa.folha(peca) };
        return Ok(papeis::resposta(imprime(folha).await?, &nome));
    }
    let rascunho = Rascunho {
        tipo: "recibo",
        titulo: match &*r.tipo {
            "estorno" => format!("Comprovante de estorno {}", r.numero),
            _ if segunda => format!("Recibo {}, segunda via", r.numero),
            _ => format!("Recibo {}", r.numero),
        },
        alvo: ("recibo", id),
        ordem,
        clinico: false,
        paciente: Some(r.pagador.clone()),
        emissor: s.clinica.nome.clone(),
        marcas: vec![],
        peca,
    };
    let prontos = Box::pin(papeis::prepara(&casa, &Caneta::de_tinta(), vec![rascunho])).await?;
    let mut tx = app.tx(&s).await?;
    // Enquanto desenhava, alguém pode ter cancelado: prende a linha antes de guardar.
    let vale: bool = sqlx::query_scalar("select cancelado_em is null from recibos where id = $1 for share")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if !vale {
        return Err(Erro::conflito("ja_cancelado", "Este recibo acabou de ser cancelado."));
    }
    match papeis::grava(&mut tx, &s, &prontos).await {
        Ok(()) => tx.commit().await?,
        // Outra tela pediu o mesmo papel no mesmo instante: vale o dela, que já está guardado.
        Err(e) if e.regra() == Some("papeis_do_alvo") => tx.rollback().await?,
        Err(e) => return Err(e),
    }
    let mut tx = app.tx(&s).await?;
    let b = papeis::bytes(&mut tx, "recibo", id, ordem).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(papeis::resposta(b, &nome))
}

pub(crate) async fn imprime(f: papel::Folha) -> Resposta<Vec<u8>> {
    Box::pin(papel::imprime(f)).await.map_err(|e| match e {
        papel::Erro::LetraSemDesenho(_) => Erro::invalido("letra_sem_desenho", e.to_string()),
        papel::Erro::Grande => Erro::invalido("papel_grande", e.to_string()),
        papel::Erro::Ocupado => Erro::Cheio,
        papel::Erro::Modelo(_) => Erro::Interno(e.to_string()),
    })
}

fn peca(r: &Item, e: Escrito, segunda_via: bool) -> Peca {
    let itens = |v: Vec<(String, i64)>| -> Vec<ItemDinheiro> {
        v.into_iter().map(|(nome, valor)| ItemDinheiro { nome, valor }).collect()
    };
    if r.tipo == "estorno" {
        return Peca::Estorno(Estorno {
            numero: r.numero.clone(),
            para: r.pagador.clone(),
            cpf: r.pagador_cpf.clone(),
            valor: r.valor,
            de_que: e.de_que.unwrap_or_else(|| format!("ao pagamento de {}", escrita::em_data(r.pago_em.0))),
            motivo: e.motivo.unwrap_or_else(|| "Devolução ao paciente".into()),
            forma: e.formas.into_iter().map(|(f, _)| f).collect::<Vec<_>>().join(", "),
            prazo: None,
            pedido_por: e.por,
            autorizado_por: None,
            recebedores: e.em.recebedores.into_iter().map(Into::into).collect(),
        });
    }
    Peca::Recibo(Recibo {
        numero: r.numero.clone(),
        segunda_via,
        de: r.pagador.clone(),
        cpf: r.pagador_cpf.clone(),
        paciente: e.paciente,
        valor: r.valor,
        itens: itens(e.itens),
        formas: itens(e.formas),
        pago_em: r.pago_em.0,
        profissional: e.profissional.map(|(nome, conselho)| Profissional {
            nome,
            conselho,
            ..Default::default()
        }),
        por: e.por,
        recebedores: e.em.recebedores.into_iter().map(Into::into).collect(),
    })
}
