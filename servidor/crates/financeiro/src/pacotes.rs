//! Pacote de sessões que também é dinheiro. O saldo sai sempre da mesma conta: o preço repartido pelas sessões, o que já
//! foi feito, o que já foi pago. A baixa é do banco: atendimento finalizado gasta uma, e o passo desfeito devolve.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    dinheiro::{TETO, divide, id_da_parcela, soma_meses},
    extrato,
    tipos::{Dia, com_historico, confere_dia, escrita, motivo, texto_certo, traduz},
};

async fn abre(app: &App, s: &Sessao) -> Resposta<()> {
    if !s.permissoes.tem(Permissao::VenderPacote) && !s.permissoes.tem(Permissao::VerFinanceiro) {
        return Err(Erro::SemAcesso);
    }
    app.exige_modulo(s, "pacotes").await
}

/// O dinheiro de um pacote, em centavos.
#[derive(Debug, PartialEq, Serialize)]
struct Conta {
    /// Quanto valem as sessões já feitas, pelo preço do pacote.
    feito: i64,
    /// Pago e ainda não atendido: é o que a clínica deve em atendimento, e o que devolve se parar agora.
    a_atender: i64,
    /// Atendido e ainda não pago.
    passou: i64,
}

/// O preço se reparte pelas sessões, e o centavo que sobra fica nas primeiras: feitas todas, a soma é o preço.
fn conta(preco: i64, total: i16, feitas: i64, pago: i64) -> Conta {
    let feitas = usize::try_from(feitas).unwrap_or(0);
    let feito: i64 = divide(preco, total).into_iter().take(feitas).sum();
    Conta { feito, a_atender: (pago - feito).max(0), passou: (feito - pago).max(0) }
}

#[derive(FromRow, Serialize)]
struct Linha {
    id: Uuid,
    versao: i32,
    paciente_id: Uuid,
    paciente: String,
    nome: String,
    tipo_id: Option<Uuid>,
    tipo: Option<String>,
    total: i16,
    /// Já sem o desconto dado numa parcela depois da venda: sem isto, quem quitou ficaria devendo o desconto.
    preco: i64,
    validade: Option<Dia>,
    vendido_em: Dia,
    antes: i16,
    feitas: i64,
    pago: i64,
    /// Parcelas que ainda não entraram.
    a_receber: i64,
    atrasado: i64,
    /// A última sessão feita e a próxima marcada.
    ultima: Option<Dia>,
    proxima: Option<Dia>,
    parado_em: Option<Dia>,
    parado_motivo: Option<String>,
    devolvido: Option<i64>,
    /// Da devolução combinada, o que ainda não saiu do caixa.
    a_devolver: i64,
    /// A validade passou com sessão sobrando.
    venceu: bool,
}

#[derive(Serialize)]
struct Pacote {
    #[serde(flatten)]
    l: Linha,
    #[serde(flatten)]
    conta: Conta,
}

impl From<Linha> for Pacote {
    fn from(l: Linha) -> Self {
        Self { conta: conta(l.preco, l.total, l.feitas, l.pago), l }
    }
}

macro_rules! linhas {
    () => {
        "select p.id, p.versao, p.paciente_id, coalesce(c.nome_social, c.nome) as paciente, p.nome, p.tipo_id, t.nome as tipo, \
        p.total, p.preco - d.desconto as preco, p.validade, p.vendido_em, p.antes, p.antes + u.n as feitas, p.pago_antes + d.pago as pago, d.a_receber, d.atrasado, \
        u.ultima, (select min((k.inicio at time zone $1)::date) from compromissos k where k.paciente_id = p.paciente_id \
             and k.inicio > now() and k.situacao in ('marcado','confirmado') and (p.tipo_id is null or k.tipo_id = p.tipo_id)) as proxima, \
        p.parado_em, p.parado_motivo, p.devolvido, d.a_devolver, \
        coalesce(p.parado_em is null and p.validade < (now() at time zone $1)::date and p.antes + u.n < p.total, false) as venceu \
     from pacotes p join pacientes c on c.id = p.paciente_id left join tipos_atendimento t on t.id = p.tipo_id \
     cross join lateral (select count(*) as n, max(x.dia) as ultima from pacote_usos x where x.pacote_id = p.id and x.vale) u \
     cross join lateral (select \
          coalesce(sum(case l.tipo when 'entrada' then l.valor else -l.valor end) filter (where l.situacao = 'confirmado'), 0)::bigint as pago, \
          coalesce(sum(l.desconto) filter (where l.situacao <> 'cancelado' and l.tipo = 'entrada'), 0)::bigint as desconto, \
          coalesce(sum(l.valor) filter (where l.situacao = 'previsto' and l.tipo = 'entrada'), 0)::bigint as a_receber, \
          coalesce(sum(l.valor) filter (where l.situacao = 'previsto' and l.tipo = 'saida'), 0)::bigint as a_devolver, \
          coalesce(sum(l.valor) filter (where l.situacao = 'previsto' and l.tipo = 'entrada' \
             and l.vence_em < (now() at time zone $1)::date), 0)::bigint as atrasado \
        from (select l.id, l.tipo, l.situacao, l.valor, l.desconto, l.vence_em from lancamentos l where l.pacote_id = p.id \
              union select l.id, l.tipo, l.situacao, l.valor, l.desconto, l.vence_em \
                from lancamentos e join lancamentos l on l.estorno_de = e.id where e.pacote_id = p.id) l) d \
     where ($2::uuid is null or p.id = $2) and ($3::uuid is null or p.paciente_id = $3) and p.vale "
    };
}
const UM: &str = linhas!();
/// Os vivos primeiro, com quem está devendo na frente. Os parados saem da lista depois de três meses, se nada falta receber.
const LISTA: &str = concat!(
    linhas!(),
    "and (coalesce(p.parado_em > (now() at time zone $1)::date - 90, true) or d.a_receber > 0) \
     and not (p.parado_em is null and p.antes + u.n >= p.total and d.a_receber = 0 and coalesce(u.ultima < (now() at time zone $1)::date - 90, false)) \
     order by p.parado_em is not null, d.atrasado > 0 desc, p.vendido_em desc, p.id limit 5000"
);
/// Quantos vão para a tela. A soma é da casa inteira, e conta todos.
const A_VISTA: usize = 500;

async fn le(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Pacote> {
    let l: Option<Linha> = sqlx::query_as(UM)
        .bind(&s.clinica.fuso)
        .bind(id)
        .bind(None::<Uuid>)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(l.ok_or(Erro::NaoEncontrado)?.into())
}

#[derive(Deserialize)]
pub struct DeQuem {
    paciente_id: Option<Uuid>,
}

/// `GET /pacotes-vendidos`: quem está em pacote, com o que falta fazer e o que falta pagar. O total da casa é de quem vê o dinheiro.
pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<DeQuem>) -> Resposta<Json<Value>> {
    abre(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let v: Vec<Linha> = sqlx::query_as(LISTA)
        .bind(&s.clinica.fuso)
        .bind(None::<Uuid>)
        .bind(q.paciente_id)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    let mut itens: Vec<Pacote> = v.into_iter().map(Pacote::from).collect();
    let vivos = || itens.iter().filter(|p| p.l.parado_em.is_none());
    let soma = s.permissoes.tem(Permissao::VerFinanceiro).then(|| {
        json!({
            "a_atender": vivos().map(|p| p.conta.a_atender).sum::<i64>(),
            "passou": vivos().map(|p| p.conta.passou).sum::<i64>(),
            "sessoes": vivos().map(|p| (i64::from(p.l.total) - p.l.feitas).max(0)).sum::<i64>(),
            "a_receber": itens.iter().map(|p| p.l.a_receber).sum::<i64>(),
        })
    });
    let mais = itens.len().saturating_sub(A_VISTA);
    itens.truncate(A_VISTA);
    Ok(Json(json!({ "itens": itens, "soma": soma, "mais": mais })))
}

#[derive(FromRow, Serialize)]
struct Uso {
    id: Uuid,
    versao: i32,
    dia: Dia,
    nota: Option<String>,
    /// Veio do fim de um atendimento.
    sozinha: bool,
    com: Option<String>,
}

#[derive(FromRow, Serialize)]
struct Parcela {
    id: Uuid,
    valor: i64,
    vence_em: Dia,
    situacao: String,
    entrada: bool,
}

/// `GET /pacotes-vendidos/{id}`
pub async fn abre_um(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    abre(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let p = le(&mut tx, &s, id).await?;
    let usos: Vec<Uso> = sqlx::query_as(
        "select u.id, u.versao, u.dia, u.nota, u.compromisso_id is not null as sozinha, f.nome as com from pacote_usos u \
         left join compromissos c on c.id = u.compromisso_id left join profissionais f on f.id = c.profissional_id \
         where u.pacote_id = $1 and u.vale order by u.dia, u.id",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    let parcelas: Vec<Parcela> = sqlx::query_as(
        "select id, valor, vence_em, situacao, tipo = 'entrada' as entrada from lancamentos \
         where pacote_id = $1 and situacao <> 'cancelado' order by vence_em, parcela, id",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "pacote": p, "usos": usos, "parcelas": parcelas })))
}

#[derive(Deserialize)]
pub struct Vender {
    id: Option<Uuid>,
    paciente_id: Uuid,
    nome: String,
    tipo_id: Option<Uuid>,
    total: i16,
    preco: i64,
    validade: Option<Dia>,
    #[serde(default)]
    antes: i16,
    #[serde(default)]
    pago_antes: i64,
    parcelas: Option<u8>,
    vence_em: Option<Dia>,
    /// O orçamento fechado de onde o pacote vem: valem o preço e as parcelas dele, e nada novo é cobrado.
    orcamento_id: Option<Uuid>,
    /// A pessoa tem um orçamento fechado, e esta é outra venda.
    #[serde(default)]
    a_parte: bool,
}

/// O que o orçamento fechado custa, se ele ainda não virou pacote.
async fn do_orcamento(tx: &mut Tx, paciente: Uuid, orcamento: Uuid) -> Resposta<i64> {
    let preco: Option<i64> = sqlx::query_scalar(
        "select total - desconto from orcamentos where id = $1 and paciente_id = $2 and situacao = 'fechado' for update",
    )
    .bind(orcamento)
    .bind(paciente)
    .fetch_optional(&mut **tx)
    .await?;
    let preco = preco.ok_or(Erro::NaoEncontrado)?;
    let ja: bool = sqlx::query_scalar(
        "select exists (select 1 from lancamentos where orcamento_id = $1 and pacote_id is not null and situacao <> 'cancelado')",
    )
    .bind(orcamento)
    .fetch_one(&mut **tx)
    .await?;
    if ja {
        return Err(Erro::conflito("orcamento_com_pacote", "Este orçamento já virou um pacote."));
    }
    Ok(preco)
}

/// O mesmo tratamento já fechado num orçamento: vender o pacote de novo cobraria duas vezes.
async fn ja_fechou(tx: &mut Tx, v: &Vender) -> Resposta<bool> {
    Ok(sqlx::query_scalar(
        "select exists (select 1 from orcamentos o where o.paciente_id = $1 and o.situacao = 'fechado' \
           and o.respondido_em > now() - interval '12 months' \
           and (o.total - o.desconto = $2 or exists (select 1 from orcamento_itens i where i.orcamento_id = o.id and i.quantidade = $3 and i.quantidade > 1)) \
           and exists (select 1 from lancamentos l where l.orcamento_id = o.id and l.situacao <> 'cancelado') \
           and not exists (select 1 from lancamentos l where l.orcamento_id = o.id and l.situacao <> 'cancelado' and l.pacote_id is not null))",
    )
    .bind(v.paciente_id)
    .bind(v.preco)
    .bind(i32::from(v.total))
    .fetch_one(&mut **tx)
    .await?)
}

/// `POST /pacotes-vendidos`: a venda e as parcelas nascem juntas. O que já foi pago antes da Silvea não volta ao caixa.
pub async fn vende(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(mut v): Corpo<Vender>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VenderPacote)?;
    app.exige_modulo(&s, "pacotes").await?;
    let nome = texto_certo(std::mem::take(&mut v.nome), 2, 120, "Nome")?;
    let id = v.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let ja: bool = sqlx::query_scalar("select exists (select 1 from pacotes where id = $1)")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if ja {
        let p = le(&mut tx, &s, id).await?;
        tx.commit().await?;
        return Ok(Json(json!(p)));
    }
    if let Some(o) = v.orcamento_id {
        v.preco = do_orcamento(&mut tx, v.paciente_id, o).await?;
        v.pago_antes = 0;
        v.parcelas = None;
    } else if !v.a_parte && ja_fechou(&mut tx, &v).await? {
        return Err(Erro::conflito(
            "orcamento_fechado",
            "Esta pessoa já fechou um orçamento deste tratamento. Use o orçamento, ou diga que é outra venda.",
        ));
    }
    let parcelas = v.parcelas.unwrap_or(1);
    let falta = v.preco - v.pago_antes;
    if !(1..=200).contains(&v.total) || !(0..=v.total).contains(&v.antes) {
        return Err(Erro::invalido(
            "sessoes_invalidas",
            "Confira o número de sessões e quantas já foram feitas.",
        ));
    }
    if !(1..=TETO).contains(&v.preco) || !(0..=v.preco).contains(&v.pago_antes) {
        return Err(Erro::invalido("valor_invalido", "Confira o preço e o que já foi pago."));
    }
    if !(1..=24).contains(&parcelas) || (falta > 0 && i64::from(parcelas) > falta) {
        return Err(Erro::invalido("parcelas_demais", "São de 1 a 24 parcelas, de um centavo ou mais."));
    }
    confere_dia(v.vence_em)?;
    let hoje = extrato::hoje(&mut tx, &s).await?;
    if v.validade.is_some_and(|d| d.0 < hoje || (d.0 - hoje).whole_days() > 366 * 5) {
        return Err(Erro::invalido("dia_invalido", "A validade vai de hoje até cinco anos à frente."));
    }
    let vence = v.vence_em.map_or(hoje, |d| d.0);
    let linhas: Vec<Value> = if falta > 0 && v.orcamento_id.is_none() { divide(falta, i16::from(parcelas)) } else { vec![] }
        .into_iter()
        .zip(1usize..)
        .map(|(valor, i)| {
            json!({ "id": id_da_parcela(id, i), "valor": valor, "parcela": i, "vence": Dia(soma_meses(vence, i32::try_from(i - 1).unwrap_or(0))) })
        })
        .collect();
    escrita(
        concat!(
            "with n as (insert into pacotes (clinica_id, id, paciente_id, nome, tipo_id, total, preco, validade, vendido_em, antes, pago_antes, criado_por) \
                          values ($1, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $2) on conflict (clinica_id, id) do nothing returning *), \
                  l as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, pacote_id, parcela, parcelas, criado_por) \
                          select $1, x.id, 'entrada', n.nome, 'pacotes', x.valor, x.vence, x.vence, n.paciente_id, n.id, x.parcela, $14, $2 \
                          from n, jsonb_to_recordset($13) x(id uuid, valor bigint, parcela smallint, vence date)), \
                  m as (select id, versao, jsonb_build_object('nome', nome, 'total', total, 'valor', preco) as detalhe from n)",
            com_historico!("vendeu", "pacote_vendido")
        ),
        &s,
    )
    .bind(id)
    .bind(v.paciente_id)
    .bind(&nome)
    .bind(v.tipo_id)
    .bind(v.total)
    .bind(v.preco)
    .bind(v.validade)
    .bind(Dia(hoje))
    .bind(v.antes)
    .bind(v.pago_antes)
    .bind(Value::from(linhas))
    .bind(i16::from(parcelas))
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    if let Some(o) = v.orcamento_id {
        // As parcelas do orçamento passam a pagar este pacote. O dinheiro é um só.
        sqlx::query(
            "update lancamentos set pacote_id = $2, versao = versao + 1 \
             where orcamento_id = $1 and tipo = 'entrada' and situacao <> 'cancelado' and pacote_id is null",
        )
        .bind(o)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    let p = le(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(json!(p)))
}

#[derive(Deserialize)]
pub struct Validade {
    versao: i32,
    validade: Option<Dia>,
}

/// `PUT /pacotes-vendidos/{id}`: a validade muda, para mais ou para menos. Vazia, não vence.
pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Validade>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VenderPacote)?;
    app.exige_modulo(&s, "pacotes").await?;
    confere_dia(v.validade)?;
    let mut tx = app.tx(&s).await?;
    let vendido = le(&mut tx, &s, id).await?.l.vendido_em;
    if v.validade.is_some_and(|d| d < vendido) {
        return Err(Erro::invalido("dia_invalido", "A validade não pode ser antes do dia da venda."));
    }
    let nova = escrita(
        concat!(
            "with m as (update pacotes p set validade = $5, versao = p.versao + 1 from (select validade from pacotes where id = $3) a \
                        where p.id = $3 and p.versao = $4 and p.parado_em is null \
                        returning p.id, p.versao, jsonb_build_object('de', a.validade, 'para', p.validade) as detalhe)",
            com_historico!("mudou", "pacote_vendido")
        ),
        &s,
    )
    .bind(id)
    .bind(v.versao)
    .bind(v.validade)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let p = le(&mut tx, &s, id).await?;
    if nova.is_none() && (p.l.versao, p.l.validade) != (v.versao + 1, v.validade) {
        return Err(Erro::VersaoAntiga);
    }
    tx.commit().await?;
    Ok(Json(json!(p)))
}

#[derive(Deserialize)]
pub struct Usar {
    id: Option<Uuid>,
    dia: Dia,
    nota: Option<String>,
}

/// `POST /pacotes-vendidos/{id}/usos`: a sessão que não passou pela agenda.
pub async fn usa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(u): Corpo<Usar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VenderPacote)?;
    app.exige_modulo(&s, "pacotes").await?;
    let nota = u.nota.map(|t| texto_certo(t, 1, 200, "Nota")).transpose()?;
    let uso = u.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let hoje = extrato::hoje(&mut tx, &s).await?;
    if u.dia.0 > hoje || (hoje - u.dia.0).whole_days() > 366 {
        return Err(Erro::invalido("dia_invalido", "A sessão foi hoje ou em um dia do último ano."));
    }
    // Dois cliques ao mesmo tempo esperam um pelo outro aqui.
    sqlx::query("select 1 from pacotes where id = $1 for update").bind(id).execute(&mut *tx).await?;
    let antes = le(&mut tx, &s, id).await?;
    let ja: bool = sqlx::query_scalar("select exists (select 1 from pacote_usos where id = $1)")
        .bind(uso)
        .fetch_one(&mut *tx)
        .await?;
    if ja {
        tx.commit().await?;
        return Ok(Json(json!(antes)));
    }
    if antes.l.parado_em.is_some() || antes.l.feitas >= i64::from(antes.l.total) {
        return Err(Erro::conflito("pacote_acabou", "Este pacote não tem mais sessão para usar."));
    }
    escrita(
        concat!(
            "with n as (insert into pacote_usos (clinica_id, id, pacote_id, dia, nota, por) values ($1, $4, $3, $5, $6, $2) returning dia), \
                  m as (update pacotes p set versao = p.versao + 1 from n where p.id = $3 \
                        returning p.id, p.versao, jsonb_build_object('dia', n.dia) as detalhe)",
            com_historico!("usou", "pacote_vendido")
        ),
        &s,
    )
    .bind(id)
    .bind(uso)
    .bind(u.dia)
    .bind(nota)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let p = le(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(json!(p)))
}

#[derive(Deserialize)]
pub struct Tirar {
    versao: i32,
}

/// `POST /pacotes-vendidos/{id}/usos/{uso}/tirar`: a sessão volta para o saldo.
pub async fn tira(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((id, uso)): Caminho<(Uuid, Uuid)>,
    Corpo(t): Corpo<Tirar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VenderPacote)?;
    app.exige_modulo(&s, "pacotes").await?;
    let mut tx = app.tx(&s).await?;
    let nova = escrita(
        concat!(
            "with n as (update pacote_usos set vale = false, versao = versao + 1 where id = $4 and pacote_id = $3 and versao = $5 and vale returning dia), \
                  m as (update pacotes p set versao = p.versao + 1 from n where p.id = $3 \
                        returning p.id, p.versao, jsonb_build_object('dia', n.dia) as detalhe)",
            com_historico!("devolveu", "pacote_vendido")
        ),
        &s,
    )
    .bind(id)
    .bind(uso)
    .bind(t.versao)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let p = le(&mut tx, &s, id).await?;
    if nova.is_none() {
        let ja: Option<bool> =
            sqlx::query_scalar("select vale from pacote_usos where id = $1 and pacote_id = $2")
                .bind(uso)
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?;
        if ja.ok_or(Erro::NaoEncontrado)? {
            return Err(Erro::VersaoAntiga);
        }
    }
    tx.commit().await?;
    Ok(Json(json!(p)))
}

#[derive(Deserialize)]
pub struct Parar {
    versao: i32,
    /// O que a clínica devolve. A tela propõe `a_atender`, e o contrato manda.
    devolver: i64,
    motivo: String,
}

/// De quais pagamentos sai a devolução. Um só, o mais novo em que ela couber: quem paga faz uma transferência só, e o extrato
/// acha. Não coube em nenhum, sai dos mais novos primeiro. O que sobra foi pago antes da Silvea e não tem de onde sair.
/// Cada pagamento é (id, o que ainda resta dele), do mais novo ao mais velho.
fn de_onde_volta(devolver: i64, pagos: &[(Uuid, i64)]) -> Vec<(Option<Uuid>, i64)> {
    if let Some(p) = pagos.iter().find(|p| p.1 >= devolver) {
        return if devolver > 0 { vec![(Some(p.0), devolver)] } else { vec![] };
    }
    let mut falta = devolver;
    let mut v = vec![];
    for (id, resta) in pagos.iter().filter(|p| p.1 > 0) {
        let parte = falta.min(*resta);
        if parte > 0 {
            v.push((Some(*id), parte));
        }
        falta -= parte;
    }
    if falta > 0 {
        v.push((None, falta));
    }
    v
}

/// `POST /pacotes-vendidos/{id}/parar`: o já atendido e não pago continua a receber, nas parcelas que vencem primeiro. O resto
/// das parcelas abertas sai do caixa, e a devolução entra como conta a pagar, ligada ao
/// pagamento que ela devolve: é assim que recibo, nota e declaração do ano sabem que o dinheiro voltou.
pub async fn para(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(d): Corpo<Parar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    app.exige_modulo(&s, "pacotes").await?;
    let porque = motivo(Some(d.motivo))?;
    let mut tx = app.tx(&s).await?;
    let hoje = extrato::hoje(&mut tx, &s).await?;
    // Quem recebe uma parcela agora espera: a conta do que fica sai do que já entrou.
    sqlx::query(
        "select 1 from lancamentos where pacote_id = $1 and situacao = 'previsto' order by id for update",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let antes = le(&mut tx, &s, id).await?;
    if antes.l.parado_em.is_some() && antes.l.versao == d.versao + 1 && antes.l.devolvido == Some(d.devolver)
    {
        return Ok(Json(json!(antes)));
    }
    if !(0..=antes.l.pago.max(0)).contains(&d.devolver) {
        return Err(Erro::invalido("devolve_demais", "Não dá para devolver mais do que a pessoa pagou."));
    }
    let pagos: Vec<(Uuid, i64)> = sqlx::query_as(
        "select l.id, l.valor - (select coalesce(sum(d.valor), 0) from lancamentos d where d.estorno_de = l.id and d.situacao <> 'cancelado')::bigint \
         from lancamentos l where l.pacote_id = $1 and l.tipo = 'entrada' and l.situacao = 'confirmado' order by l.dia desc, l.id desc for update",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    // Quem devolve dinheiro não cobra ao mesmo tempo.
    let fica = if d.devolver == 0 { antes.conta.passou } else { 0 };
    let voltas: Vec<Value> = de_onde_volta(d.devolver, &pagos)
        .into_iter()
        .map(|(de, valor)| json!({ "id": novo_id(), "de": de, "valor": valor }))
        .collect();
    let nova = escrita(
        concat!(
            "with n as (update pacotes p set parado_em = $5, parado_motivo = $6, devolvido = $7, versao = p.versao + 1 \
                        where p.id = $3 and p.versao = $4 and p.parado_em is null returning p.*), \
                  f as (select l.id, least(l.valor, greatest($9 - (sum(l.valor) over (order by l.vence_em, l.parcela, l.id) - l.valor), 0))::bigint as fica \
                        from lancamentos l join n on l.pacote_id = n.id where l.situacao = 'previsto' and l.tipo = 'entrada'), \
                  a as (update lancamentos l set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $2, \
                          cancelado_motivo = 'O pacote parou', versao = l.versao + 1 \
                        from f where l.id = f.id and f.fica = 0 and l.situacao = 'previsto'), \
                  r as (update lancamentos l set valor = f.fica, taxa = least(l.taxa, f.fica), versao = l.versao + 1 \
                        from f where l.id = f.id and f.fica > 0 and f.fica < l.valor and l.situacao = 'previsto'), \
                  v as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, pacote_id, estorno_de, criado_por) \
                          select $1, x.id, 'saida', 'Devolver do pacote ' || n.nome, 'devolucoes', x.valor, $5, $5, n.paciente_id, n.id, x.de, $2 \
                          from n, jsonb_to_recordset($8) x(id uuid, de uuid, valor bigint)), \
                  m as (select id, versao, jsonb_build_object('motivo', parado_motivo, 'valor', devolvido) as detalhe from n)",
            com_historico!("parou", "pacote_vendido")
        ),
        &s,
    )
    .bind(id)
    .bind(d.versao)
    .bind(Dia(hoje))
    .bind(&porque)
    .bind(d.devolver)
    .bind(Value::from(voltas))
    .bind(fica)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    if nova.is_none() {
        return Err(Erro::VersaoAntiga);
    }
    // A sessão ligada a uma parcela que saiu do caixa larga dela. O repasse dela espera, e não entra sozinho.
    sqlx::query(
        "update producao p set lancamento_id = null, desconto = greatest(p.desconto - p.abatido, 0), abatido = 0, \
            desconto_nome = nullif(p.desconto_nome, 'Abatido no pagamento'), versao = p.versao + 1 \
         from lancamentos l where l.id = p.lancamento_id and l.pacote_id = $1 and l.situacao = 'cancelado' and p.situacao = 'aguarda'",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let p = le(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(json!(p)))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_devolucao_sai_do_pagamento_em_que_couber() {
        let (a, b) = (Uuid::now_v7(), Uuid::now_v7());
        let pagos = [(b, 30_000), (a, 50_000)];
        assert_eq!(de_onde_volta(20_000, &pagos), [(Some(b), 20_000)]);
        assert_eq!(de_onde_volta(40_000, &pagos), [(Some(a), 40_000)], "uma transferência só");
        assert_eq!(de_onde_volta(70_000, &pagos), [(Some(b), 30_000), (Some(a), 40_000)]);
        assert_eq!(de_onde_volta(90_000, &pagos), [(Some(b), 30_000), (Some(a), 50_000), (None, 10_000)]);
        assert!(de_onde_volta(0, &pagos).is_empty() && de_onde_volta(0, &[]).is_empty());
    }

    #[test]
    fn o_que_se_deve_em_atendimento_fecha_no_centavo() {
        // Mil reais em três sessões: 333,34 a primeira, e as três juntas somam o preço.
        assert_eq!(conta(100_000, 3, 0, 100_000), Conta { feito: 0, a_atender: 100_000, passou: 0 });
        assert_eq!(conta(100_000, 3, 1, 100_000), Conta { feito: 33_334, a_atender: 66_666, passou: 0 });
        assert_eq!(conta(100_000, 3, 3, 100_000), Conta { feito: 100_000, a_atender: 0, passou: 0 });
        // Pagou a primeira de duas parcelas e já fez duas sessões: atendeu mais do que recebeu.
        assert_eq!(conta(100_000, 3, 2, 50_000), Conta { feito: 66_667, a_atender: 0, passou: 16_667 });
        assert_eq!(conta(100_000, 3, 9, 0).feito, 100_000);
    }
}
