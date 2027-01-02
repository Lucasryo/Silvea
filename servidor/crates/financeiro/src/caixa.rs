//! O caixa: o que entrou, o que saiu e o que está previsto. Previsto só vira dinheiro pela mão de uma pessoa,
//! ou quando o banco da clínica conta o Pix daquela cobrança (`banco`), e dinheiro confirmado não se corrige por cima: cancela com PIN e motivo, e lança de novo.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    desfazer::brl,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    balcao, credito,
    dinheiro::{TETO, divide, id_da_parcela, soma_meses},
    mes, producao, taxas,
    tipos::{
        Dia, Hora, Lista, NomeDoBanco, com_historico, confere_dia, escrita, motivo, texto, texto_certo,
        traduz,
    },
};

const PAGINA: u16 = 100;
/// O mês inteiro de uma clínica grande numa ida só: na internet lenta, cada página é uma espera.
const PAGINA_MAIOR: u16 = 3_000;
const FORMAS: [&str; 7] = ["pix", "credito", "debito", "dinheiro", "boleto", "convenio", "transferencia"];

#[derive(Serialize, FromRow)]
pub struct Lancamento {
    pub id: Uuid,
    pub tipo: String,
    pub situacao: String,
    descricao: String,
    categoria: String,
    pub valor: i64,
    pub taxa: i64,
    pub forma: Option<String>,
    vence_em: Dia,
    /// Quando vencia, se mudou de dia.
    adiado_de: Option<Dia>,
    /// Em que dia conta no caixa: o vencimento e, depois de confirmado, o dia do dinheiro.
    dia: Dia,
    atrasado: bool,
    confirmado_em: Option<Hora>,
    /// Quem confirmou foi o banco da clínica, sem ninguém tocar.
    pelo_banco: bool,
    paciente: NomeDoBanco,
    convenio: NomeDoBanco,
    orcamento_id: Option<Uuid>,
    pub parcela: i16,
    parcelas: i16,
    /// Quanto saiu do valor de tabela no balcão. `valor` já vem sem ele.
    pub desconto: i64,
    /// Quanto deste dinheiro já voltou para quem pagou.
    pub devolvido: i64,
    /// Esta saída devolveu aquela entrada.
    pub estorno_de: Option<Uuid>,
    /// É parte de um pagamento feito em mais de uma forma.
    pub parte_de: Option<Uuid>,
    /// É o que faltou daquela conta, paga a menos.
    resto_de: Option<Uuid>,
    /// É o que sobrou daquela conta, paga a mais: crédito da pessoa.
    credito_de: Option<Uuid>,
    cancelado_motivo: Option<String>,
    /// Cancelado depois que o mês fechou: a saída que nasceu hoje no lugar.
    #[sqlx(skip)]
    #[serde(skip_serializing_if = "Option::is_none")]
    acerto: Option<mes::Acerto>,
    pub versao: i32,
    #[serde(skip)]
    confirmado_por: Option<Uuid>,
    #[serde(skip)]
    cancelado_por: Option<Uuid>,
}

impl Lancamento {
    /// O valor do jeito que o banco escreve: saída é negativa.
    pub fn do_extrato(&self) -> i64 {
        if self.tipo == "entrada" { self.valor } else { -self.valor }
    }
    pub fn de_quem(&self) -> Option<Uuid> {
        self.paciente.as_ref().map(|p| p.0.id)
    }
    pub fn descricao(&self) -> &str {
        &self.descricao
    }
    pub fn vence(&self) -> Dia {
        self.vence_em
    }
    /// Conta de paciente, que ele paga ali na frente. Convênio e saída são de quem cuida do caixa.
    pub fn do_balcao(&self) -> bool {
        self.tipo == "entrada"
            && self.paciente.is_some()
            && self.convenio.is_none()
            && self.parte_de.is_none()
    }
}

/// `$1` é o fuso da clínica.
macro_rules! colunas {
    () => {
        "select l.id, l.tipo, l.situacao, l.descricao, l.categoria, l.valor, l.taxa, l.forma, l.vence_em, l.adiado_de, l.dia, \
            l.situacao = 'previsto' and l.vence_em < (now() at time zone $1)::date as atrasado, l.confirmado_em, l.pelo_banco, \
            case when p.id is not null then jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) end \
              as paciente, \
            case when c.id is not null then jsonb_build_object('id', c.id, 'nome', c.nome) end as convenio, \
            l.orcamento_id, l.parcela, l.parcelas, l.desconto, l.estorno_de, l.parte_de, l.resto_de, l.credito_de, \
            (select coalesce(sum(d.valor), 0)::bigint from lancamentos d where d.estorno_de = l.id \
               and d.situacao <> 'cancelado') as devolvido, l.cancelado_motivo, l.versao, l.confirmado_por, l.cancelado_por \
         from lancamentos l left join pacientes p on p.id = l.paciente_id left join convenios c on c.id = l.convenio_id "
    };
}

#[derive(Deserialize)]
pub struct Periodo {
    de: Dia,
    ate: Dia,
    cursor: Option<Uuid>,
    /// Quantas linhas por página. Sem isto, cem.
    limite: Option<u16>,
    /// Só o que é deste paciente, nas linhas e nas somas.
    paciente_id: Option<Uuid>,
}

#[derive(Serialize, FromRow)]
pub struct Somas {
    entrou: i64,
    saiu: i64,
    a_entrar: i64,
    a_sair: i64,
    /// Taxas de cartão do que entrou. `entrou` é o valor cheio, antes delas.
    taxas: i64,
}

#[derive(Serialize)]
pub struct Caixa {
    #[serde(flatten)]
    lista: Lista<Lancamento>,
    somas: Somas,
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Periodo>) -> Resposta<Json<Caixa>> {
    s.exige(Permissao::VerFinanceiro)?;
    confere_dia(Some(q.de))?;
    confere_dia(Some(q.ate))?;
    if !(0..=366).contains(&(q.ate.0 - q.de.0).whole_days()) {
        return Err(Erro::invalido("periodo_invalido", "Escolha um período de até um ano."));
    }
    let limite = q.limite.unwrap_or(PAGINA).clamp(1, PAGINA_MAIOR);
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as::<_, Lancamento>(concat!(
        colunas!(),
        "where l.dia between $2 and $3 \
           and ($6::uuid is null or l.paciente_id = $6) \
           and ($4::uuid is null or (l.dia, l.id) > (select x.dia, x.id from lancamentos x where x.id = $4)) \
         order by l.dia, l.id limit $5"
    ))
    .bind(&s.clinica.fuso)
    .bind(q.de)
    .bind(q.ate)
    .bind(q.cursor)
    .bind(i64::from(limite) + 1)
    .bind(q.paciente_id)
    .fetch_all(&mut *tx)
    .await?;
    let somas = sqlx::query_as::<_, Somas>(
        "select coalesce(sum(valor) filter (where tipo = 'entrada' and situacao = 'confirmado'), 0)::bigint as entrou, \
                coalesce(sum(valor) filter (where tipo = 'saida' and situacao = 'confirmado'), 0)::bigint as saiu, \
                coalesce(sum(valor) filter (where tipo = 'entrada' and situacao = 'previsto'), 0)::bigint as a_entrar, \
                coalesce(sum(valor) filter (where tipo = 'saida' and situacao = 'previsto'), 0)::bigint as a_sair, \
                coalesce(sum(taxa) filter (where situacao = 'confirmado'), 0)::bigint as taxas \
         from lancamentos where dia between $1 and $2 and ($3::uuid is null or paciente_id = $3)",
    )
    .bind(q.de)
    .bind(q.ate)
    .bind(q.paciente_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Caixa { lista: Lista::corta(itens, limite.into(), |l| l.id), somas }))
}

#[derive(Deserialize)]
pub struct Quais {
    de: Dia,
    ate: Dia,
    tipo: String,
    situacao: String,
}

#[derive(Serialize)]
pub struct Maiores {
    quantos: i64,
    soma: i64,
    itens: Vec<Lancamento>,
}

/// A conta inteira de um período e as cinco maiores linhas dela. Quem pergunta "quem está devendo" precisa do
/// total de verdade, não do que coube na primeira página.
pub async fn maiores(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Quais>,
) -> Resposta<Json<Maiores>> {
    s.exige(Permissao::VerFinanceiro)?;
    confere_dia(Some(q.de))?;
    confere_dia(Some(q.ate))?;
    if !(0..=366).contains(&(q.ate.0 - q.de.0).whole_days()) {
        return Err(Erro::invalido("periodo_invalido", "Escolha um período de até um ano."));
    }
    if !matches!(q.tipo.as_str(), "entrada" | "saida")
        || !matches!(q.situacao.as_str(), "previsto" | "confirmado")
    {
        return Err(Erro::invalido("pedido_invalido", "O endereço veio incompleto."));
    }
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as::<_, Lancamento>(concat!(
        colunas!(),
        // As cinco primeiro, o nome de cada uma depois.
        "where l.id in (select m.id from lancamentos m where m.dia between $2 and $3 and m.tipo = $4 and m.situacao = $5 \
             order by m.valor desc, m.id limit 5) order by l.valor desc, l.id"
    ))
    .bind(&s.clinica.fuso)
    .bind(q.de)
    .bind(q.ate)
    .bind(&q.tipo)
    .bind(&q.situacao)
    .fetch_all(&mut *tx)
    .await?;
    let (quantos, soma) = sqlx::query_as(
        "select count(*), coalesce(sum(valor), 0)::bigint from lancamentos \
         where dia between $1 and $2 and tipo = $3 and situacao = $4",
    )
    .bind(q.de)
    .bind(q.ate)
    .bind(&q.tipo)
    .bind(&q.situacao)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Maiores { quantos, soma, itens }))
}

pub async fn le(tx: &mut Tx, fuso: &str, id: Uuid) -> Resposta<Lancamento> {
    sqlx::query_as(concat!(colunas!(), "where l.id = $2"))
        .bind(fuso)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

pub fn confere_forma(f: Option<&str>) -> Resposta<()> {
    if f.is_some_and(|f| !FORMAS.contains(&f)) {
        return Err(Erro::invalido("forma_invalida", "Escolha uma das formas de pagamento."));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Lancar {
    id: Option<Uuid>,
    tipo: String,
    descricao: String,
    categoria: Option<String>,
    valor: i64,
    vence_em: Dia,
    forma: Option<String>,
    paciente_id: Option<Uuid>,
    convenio_id: Option<Uuid>,
    compromisso_id: Option<Uuid>,
    /// `valor` é o total: o servidor divide.
    parcelas: Option<i16>,
    /// Atendimentos que este pagamento cobre. Só em entrada de uma parcela.
    #[serde(default)]
    producao: Vec<Uuid>,
    /// O dinheiro já saiu ou já entrou, no dia de `vence_em`: lança e confirma num pedido só.
    #[serde(default)]
    pago: bool,
}

pub async fn lanca(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Lancar>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarFinanceiro)?;
    let parcelas = n.parcelas.unwrap_or(1);
    let descricao = texto_certo(n.descricao, 2, 200, "Descrição")?;
    let categoria = match texto(n.categoria, 40, "Categoria")? {
        Some(c) if c.chars().count() < 2 => {
            return Err(Erro::invalido("falta_texto", "Confira a categoria."));
        }
        c => c.unwrap_or_else(|| "outros".into()),
    };
    confere_forma(n.forma.as_deref())?;
    confere_dia(Some(n.vence_em))?;
    if !matches!(n.tipo.as_str(), "entrada" | "saida") {
        return Err(Erro::invalido("tipo_invalido", "Diga se é entrada ou saída."));
    }
    if !(1..=TETO).contains(&n.valor) {
        return Err(Erro::invalido("valor_invalido", "Confira o valor."));
    }
    if !(1..=24).contains(&parcelas) || i64::from(parcelas) > n.valor {
        return Err(Erro::invalido("parcelas_demais", "São de 1 a 24 parcelas, de um centavo ou mais."));
    }
    if !n.producao.is_empty() && (n.tipo != "entrada" || parcelas != 1 || n.producao.len() > 500) {
        return Err(Erro::invalido(
            "producao_invalida",
            "Só uma entrada, em uma parcela, cobre atendimentos.",
        ));
    }
    if n.pago && (parcelas != 1 || n.forma.is_none()) {
        return Err(Erro::invalido(
            "pago_sem_forma",
            "Para lançar o que já foi pago, diga como, numa parcela só.",
        ));
    }
    let pago = n.forma.clone().filter(|_| n.pago);
    let id = n.id.unwrap_or_else(novo_id);
    let linhas: Vec<Value> = divide(n.valor, parcelas)
        .into_iter()
        .zip(1usize..)
        .map(|(valor, i)| {
            let vence = soma_meses(n.vence_em.0, i32::try_from(i - 1).unwrap_or(0));
            json!({ "id": if i == 1 { id } else { id_da_parcela(id, i) }, "valor": valor, "parcela": i, "vence": Dia(vence) })
        })
        .collect();
    let ids: Vec<Uuid> = (1..=linhas.len()).map(|i| if i == 1 { id } else { id_da_parcela(id, i) }).collect();
    let mut tx = app.tx(&s).await?;
    if pago.is_some() {
        // O passo leva o nome do que mais pesa: voltar atrás tira dinheiro do caixa.
        sqlx::query("select nomeia_passo('confirmou', 'caixa', $1)").bind(id).execute(&mut *tx).await?;
    }
    let novas = escrita(
        concat!(
            "with m as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, forma, vence_em, dia, \
                          paciente_id, convenio_id, compromisso_id, parcela, parcelas, criado_por) \
                        select $1, x.id, $4, $5, $6, x.valor, $7, x.vence, x.vence, $8, $9, $10, x.parcela, $11, $2 \
                        from jsonb_to_recordset($3) x(id uuid, valor bigint, parcela smallint, vence date) \
                        order by x.parcela on conflict (clinica_id, id) do nothing \
                        returning id, versao, jsonb_build_object('tipo', tipo, 'valor', valor, 'vence_em', vence_em) \
                          as detalhe)",
            com_historico!("lancou", "caixa")
        ),
        &s,
    )
    .bind(Value::from(linhas))
    .bind(n.tipo)
    .bind(descricao)
    .bind(categoria)
    .bind(n.forma)
    .bind(n.paciente_id)
    .bind(n.convenio_id)
    .bind(n.compromisso_id)
    .bind(parcelas)
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    if !novas.is_empty() && !n.producao.is_empty() {
        producao::cobre(&mut tx, id, n.valor, &n.producao).await?;
    }
    if let (Some(forma), false) = (pago, novas.is_empty()) {
        let l = le(&mut tx, &s.clinica.fuso, id).await?;
        let taxa = if l.tipo == "entrada" {
            Some(taxas::desta_venda(&mut tx, &forma, l.valor, None).await?)
        } else {
            None
        };
        credito::quita(
            &mut tx,
            &s,
            &l,
            &Confirmar { versao: l.versao, forma, taxa, valor: None, dia: Some(n.vence_em) },
        )
        .await?;
    }
    let itens =
        sqlx::query_as::<_, Lancamento>(concat!(colunas!(), "where l.id = any($2) order by l.parcela"))
            .bind(&s.clinica.fuso)
            .bind(ids)
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "itens": itens }))))
}

#[derive(Deserialize)]
pub struct Confirmar {
    pub versao: i32,
    pub forma: String,
    /// O que a maquininha tirou. Sem dizer, no cartão vale a taxa combinada; zero dito é zero.
    pub taxa: Option<i64>,
    /// Quanto entrou de verdade. Sem isto, a conta inteira. Menos: o resto fica numa conta aberta. Mais: a sobra é crédito
    /// da pessoa.
    pub valor: Option<i64>,
    /// O dia em que o dinheiro entrou ou saiu, quando não foi hoje.
    pub dia: Option<Dia>,
}

impl Confirmar {
    pub fn nova(versao: i32, forma: String, taxa: i64) -> Self {
        Self { versao, forma, taxa: Some(taxa), valor: None, dia: None }
    }
    pub fn e_pix(&self) -> bool {
        self.forma == "pix"
    }
    pub fn confere(&self) -> Resposta<()> {
        confere_forma(Some(&self.forma))?;
        if !(0..=TETO).contains(&self.taxa.unwrap_or(0)) {
            return Err(Erro::invalido("taxa_maior", "Confira a taxa."));
        }
        if self.valor.is_some_and(|v| !(1..=TETO).contains(&v)) {
            return Err(Erro::invalido("valor_invalido", "Diga quanto entrou."));
        }
        confere_dia(self.dia)
    }
}

/// Por que o lançamento não mudou.
pub fn barra(l: &Lancamento, versao: i32) -> Erro {
    if l.versao != versao {
        return Erro::VersaoAntiga;
    }
    let nome = if l.situacao == "confirmado" { "confirmado" } else { "cancelado" };
    Erro::conflito("passo_invalido", format!("Este lançamento já está {nome}."))
}

pub async fn confirma(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(mut c): Corpo<Confirmar>,
) -> Resposta<Json<Value>> {
    balcao::exige(&s)?;
    c.confere()?;
    let mut tx = app.tx(&s).await?;
    // Trava num comando e lê em outro: quem esperou precisa ver o que a outra pessoa gravou.
    sqlx::query("select 1 from lancamentos where id = $1 for update").bind(id).execute(&mut *tx).await?;
    let antes = le(&mut tx, &s.clinica.fuso, id).await?;
    if !s.permissoes.tem(Permissao::EditarFinanceiro) && !antes.do_balcao() {
        return Err(Erro::SemAcesso);
    }
    // No cartão da clínica, numa conta a pagar, quem paga a taxa é quem vende.
    if antes.tipo == "entrada" {
        c.taxa = Some(taxas::desta_venda(&mut tx, &c.forma, c.valor.unwrap_or(antes.valor), c.taxa).await?);
    }
    let l = credito::quita(&mut tx, &s, &antes, &c).await?;
    let v = credito::com_o_resto(&mut tx, &l).await?;
    tx.commit().await?;
    Ok(Json(v))
}

/// Marca que o dinheiro entrou, dentro de uma transação já aberta. Sem `dia`, conta hoje.
pub async fn confirma_em(
    tx: &mut Tx,
    s: &Sessao,
    id: Uuid,
    c: &Confirmar,
    dia: Option<Dia>,
) -> Resposta<Lancamento> {
    let nova = escrita(
        concat!(
            "with m as (update lancamentos set situacao = 'confirmado', forma = $5, taxa = $6, confirmado_em = now(), \
                          confirmado_por = $2, dia = coalesce($8, (now() at time zone $7)::date), versao = versao + 1 \
                        where id = $3 and versao = $4 and situacao = 'previsto' \
                        returning id, versao, jsonb_build_object('valor', valor, 'taxa', taxa, 'forma', forma, 'dia', dia) as detalhe)",
            com_historico!("confirmou", "caixa")
        ),
        s,
    )
    .bind(id)
    .bind(c.versao)
    .bind(&c.forma)
    .bind(c.taxa.unwrap_or(0))
    .bind(&s.clinica.fuso)
    .bind(dia)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let l = le(tx, &s.clinica.fuso, id).await?;
    if nova.is_none() {
        // Dois cliques: o segundo encontra o que o primeiro fez.
        let repetido = l.situacao == "confirmado"
            // Pago a menos, a conta mudou duas vezes: encolheu e entrou.
            && (l.versao == c.versao + 1 || c.valor == Some(l.valor) && l.versao == c.versao + 2)
            && l.confirmado_por == Some(s.usuario)
            && dia.is_none_or(|d| d == l.dia)
            && (l.forma.as_deref(), l.taxa) == (Some(c.forma.as_str()), c.taxa.unwrap_or(0));
        // O banco confirmou enquanto a pessoa olhava: é o mesmo dinheiro, e não há o que corrigir.
        let foi_o_banco = l.situacao == "confirmado" && l.pelo_banco && c.forma == "pix";
        if !repetido && !foi_o_banco {
            return Err(barra(&l, c.versao));
        }
    } else if l.tipo == "entrada" {
        producao::recebe(tx, id, l.valor + l.desconto, l.taxa, l.dia).await?;
    }
    Ok(l)
}

/// O imposto que o convênio reteve é parte do pagamento dele: sozinho não sai, e a pessoa decide olhando o valor inteiro.
async fn imposto_so_sai_junto(tx: &mut Tx, l: &Lancamento) -> Resposta<()> {
    let inteiro: Option<(String, i64, i64)> = sqlx::query_as(
        "select r.descricao, (select sum(x.valor)::bigint from lancamentos x where (x.id = r.id or x.parte_de = r.id) and x.situacao = 'confirmado'), \
             r.valor from lancamentos e join lancamentos r on r.id = e.parte_de \
         where (e.id = $1 and e.retido_em is not null or e.retido_em = $1) and e.situacao = 'confirmado' and r.situacao = 'confirmado' limit 1",
    )
    .bind(l.id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((descricao, inteiro, caiu)) = inteiro else { return Ok(()) };
    Err(Erro::conflito(
        "imposto_retido",
        format!(
            "Este imposto é parte do pagamento {descricao}, de {}. Para corrigir o imposto, cancele o pagamento, que entrou \
             por {}, e registre de novo: cancelar só o imposto deixaria o saldo errado.",
            brl(inteiro),
            brl(caiu)
        ),
    ))
}

/// O pagamento a menos do convênio e a diferença que veio depois são uma conta só. Devolve de que pagamentos este trouxe a
/// diferença.
async fn de_recusas(tx: &mut Tx, raiz: Uuid) -> Resposta<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "select distinct origem_id from glosas where situacao = 'recuperada' and origem_id is not null and lancamento_id = $1",
    )
    .bind(raiz)
    .fetch_all(&mut **tx)
    .await?)
}

/// O pagamento que já teve a diferença recebida não sai antes dela: a linha voltaria a cobrar o valor cheio.
pub async fn sem_recuperado(tx: &mut Tx, raiz: Uuid) -> Resposta<()> {
    let veio: bool = sqlx::query_scalar(
        "select exists (select 1 from glosas where situacao = 'recuperada' and origem_id = $1)",
    )
    .bind(raiz)
    .fetch_one(&mut **tx)
    .await?;
    if veio {
        return Err(Erro::conflito(
            "tem_recuperado",
            "O convênio já pagou a diferença de uma recusa deste pagamento. Cancele antes o que foi recuperado.",
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Cancelar {
    versao: i32,
    /// Obrigatório quando o dinheiro já tinha sido confirmado.
    pin: Option<String>,
    motivo: Option<String>,
    /// Junto com esta, as que ainda vêm do mesmo lançamento: a conta que a clínica deixou de ter.
    #[serde(default)]
    seguintes: bool,
}

/// As parcelas depois desta, do mesmo lançamento. O número de cada uma nasce do da primeira: não há como pegar a de outra
/// conta parecida. Orçamento, pacote e plano da clínica têm a própria tela para parar.
async fn as_seguintes(tx: &mut Tx, l: &Lancamento) -> Resposta<Vec<Uuid>> {
    let primeiras: Vec<Uuid> = sqlx::query_scalar(
        "select p.id from lancamentos l join lancamentos p on p.parcela = 1 and p.parcelas = l.parcelas and p.tipo = l.tipo \
           and p.criado_por = l.criado_por \
         where l.id = $1 and l.parcelas > 1 and l.orcamento_id is null and l.pacote_id is null \
           and not exists (select 1 from clube_mensalidades m where m.lancamento_id = l.id)",
    )
    .bind(l.id)
    .fetch_all(&mut **tx)
    .await?;
    let n = usize::try_from(l.parcela).unwrap_or(1);
    let e_esta = |p: &Uuid| if n == 1 { *p == l.id } else { id_da_parcela(*p, n) == l.id };
    let primeira = primeiras.into_iter().find(e_esta).ok_or_else(|| {
        Erro::conflito(
            "sem_seguintes",
            "As próximas desta conta não se cancelam juntas. Cancele uma por uma.",
        )
    })?;
    Ok((n + 1..=usize::try_from(l.parcelas).unwrap_or(1)).map(|i| id_da_parcela(primeira, i)).collect())
}

pub async fn cancela(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Cancelar>,
) -> Resposta<Json<Lancamento>> {
    s.exige(Permissao::EditarFinanceiro)?;
    let porque = motivo(c.motivo)?;
    let mut tx = app.tx(&s).await?;
    let antes = le(&mut tx, &s.clinica.fuso, id).await?;
    if antes.situacao == "cancelado" && antes.versao == c.versao + 1 && antes.cancelado_por == Some(s.usuario)
    {
        tx.commit().await?;
        return Ok(Json(antes));
    }
    if antes.situacao == "confirmado" && antes.versao == c.versao + 1 && antes.devolvido == antes.valor {
        // O segundo clique no cancelamento de mês fechado encontra o acerto que o primeiro fez.
        let acerto = mes::o_acerto(&mut tx, id, s.usuario).await?;
        if acerto.is_some() && mes::fechado(&mut tx, antes.dia).await? {
            tx.commit().await?;
            return Ok(Json(Lancamento { acerto, ..antes }));
        }
    }
    if antes.situacao == "cancelado" || antes.versao != c.versao {
        return Err(barra(&antes, c.versao));
    }
    if antes.estorno_de.is_some() {
        return Err(Erro::conflito(
            "e_devolucao",
            "Isto é uma devolução. Para voltar atrás, desfaça o passo dela.",
        ));
    }
    imposto_so_sai_junto(&mut tx, &antes).await?;
    if antes.situacao == "confirmado" {
        // Conferir PIN é conta pesada: nunca com a transação aberta.
        tx.commit().await?;
        let pin = c.pin.ok_or_else(|| {
            Erro::invalido("falta_pin", "Este dinheiro já entrou na conta. Confirme com o PIN.")
        })?;
        app.exige_pin(&s, &pin).await?;
        tx = app.tx(&s).await?;
        if mes::fechado(&mut tx, antes.dia).await? {
            mes::acerta(&mut tx, &s, &antes, c.versao, &porque).await?;
            let mut l = le(&mut tx, &s.clinica.fuso, id).await?;
            l.acerto = mes::o_acerto(&mut tx, id, s.usuario).await?;
            tx.commit().await?;
            return Ok(Json(l));
        }
    }
    // Pagamento em mais de uma forma é um pagamento só: cancela inteiro.
    let raiz = antes.parte_de.unwrap_or(id);
    sem_recuperado(&mut tx, raiz).await?;
    let origens = de_recusas(&mut tx, raiz).await?;
    escrita(
        concat!(
            "with m as (update lancamentos set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $2, \
                          cancelado_motivo = $6, versao = versao + 1 \
                        where id = $3 and versao = $4 and situacao = $5 \
                        returning id, versao, jsonb_build_object('era', $5::text, 'motivo', cancelado_motivo, \
                          'valor', valor) as detalhe)",
            com_historico!("cancelou", "caixa")
        ),
        &s,
    )
    .bind(id)
    .bind(c.versao)
    .bind(&antes.situacao)
    .bind(&porque)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?
    .ok_or(Erro::VersaoAntiga)?;
    if c.seguintes && antes.situacao == "previsto" {
        let ids = as_seguintes(&mut tx, &antes).await?;
        escrita(
            concat!(
                "with m as (update lancamentos set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $2, \
                              cancelado_motivo = $4, versao = versao + 1 \
                            where id = any($3) and situacao = 'previsto' \
                            returning id, versao, jsonb_build_object('era', 'previsto', 'motivo', cancelado_motivo, \
                              'valor', valor) as detalhe)",
                com_historico!("cancelou", "caixa")
            ),
            &s,
        )
        .bind(ids)
        .bind(&porque)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| traduz(e.into()))?;
    }
    if antes.situacao == "confirmado" {
        sqlx::query(
            "update lancamentos set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $2, \
                cancelado_motivo = $3, versao = versao + 1 \
             where situacao = 'confirmado' and (id = $1 or parte_de = $1)",
        )
        .bind(raiz)
        .bind(s.usuario)
        .bind(&porque)
        .execute(&mut *tx)
        .await
        .map_err(|e| traduz(e.into()))?;
    }
    if antes.tipo == "entrada" {
        if antes.situacao == "previsto" && antes.resto_de.is_some() {
            producao::perdoa(&mut tx, raiz).await?;
        }
        producao::estorna(&mut tx, &s, raiz, &porque).await?;
        for origem in origens {
            producao::acerta(&mut tx, &s, origem, None, false, &format!("Pagamento estornado: {porque}"))
                .await?;
        }
    }
    let l = le(&mut tx, &s.clinica.fuso, id).await?;
    tx.commit().await?;
    Ok(Json(l))
}

#[derive(Deserialize)]
pub struct Adiar {
    versao: i32,
    para: Dia,
}

/// `POST /caixa/{id}/adiar`: a conta esperada muda de dia, e o vencimento de origem continua escrito nela.
pub async fn adia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(a): Corpo<Adiar>,
) -> Resposta<Json<Lancamento>> {
    s.exige(Permissao::EditarFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    let hoje = crate::extrato::hoje(&mut tx, &s).await?;
    if !(0..=366).contains(&(a.para.0 - hoje).whole_days()) {
        return Err(Erro::invalido("dia_invalido", "Escolha um dia de hoje até um ano à frente."));
    }
    let nova = escrita(
        concat!(
            "with m as (update lancamentos l set vence_em = $5, dia = $5, \
                          adiado_de = nullif(coalesce(l.adiado_de, l.vence_em), $5), versao = l.versao + 1 \
                        from (select vence_em from lancamentos where id = $3) a \
                        where l.id = $3 and l.versao = $4 and l.situacao = 'previsto' \
                        returning l.id, l.versao, jsonb_build_object('de', a.vence_em, 'para', l.vence_em, 'valor', l.valor) as detalhe)",
            com_historico!("adiou", "caixa")
        ),
        &s,
    )
    .bind(id)
    .bind(a.versao)
    .bind(a.para)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let l = le(&mut tx, &s.clinica.fuso, id).await?;
    if nova.is_none() && (l.situacao != "previsto" || l.vence_em != a.para || l.versao != a.versao + 1) {
        return Err(barra(&l, a.versao));
    }
    tx.commit().await?;
    Ok(Json(l))
}
