//! O Pix que fecha a conta sozinho. A clínica liga o banco dela, escolhido numa lista, e de tempo em tempo a Silvea
//! pergunta o que entrou. O código nasce no banco (`codigos`), ou sai da chave Pix onde ele só deixa ler. Dos dois jeitos
//! leva um número nosso: quando o banco conta um Pix com esse número e o mesmo valor, a conta fecha, sem ninguém tocar. O
//! que não bate espera uma pessoa.
//!
//! Pergunta em vez de esperar o aviso do banco porque assim não depende de endereço público nem de um certificado nosso, e
//! porque aviso que se perde não volta. A pergunta seguinte sempre relê a última hora.

mod codigos;
mod fala;
mod liga;
mod mercado_pago;
mod quais;
mod ultimos;

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    modulos, novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use time::OffsetDateTime;
use tokio::{
    sync::watch,
    task::{AbortHandle, JoinSet},
};
use uuid::Uuid;

use crate::{
    credito::{self, se_parte},
    mes, producao,
    tipos::{Dia, Hora, NomeDoBanco, com_historico, escrita},
};
pub use codigos::{Nasceu, espera, gera, pronto};
use fala::{Banco, Entrou, Recusa};
pub use liga::{desliga, liga, olha_agora, ve};
pub use ultimos::{e_desta, ultimos};

pub const MODULO: &str = "pix_automatico";
const JUNTOS: usize = 8;
const PAUSA: Duration = Duration::from_secs(3);
/// O banco pode contar um Pix com atraso: cada pergunta volta este tanto.
const VOLTA: time::Duration = time::Duration::hours(1);
/// Um pedaço por pergunta. Depois de dias sem falar, alcança o agora em alguns passos.
const PEDACO: time::Duration = time::Duration::hours(24);

/// O módulo vale nesta clínica.
///
/// # Errors
/// Banco de dados fora do ar.
pub async fn ligado(app: &App, clinica: Uuid) -> Resposta<bool> {
    let a = app.ajustes(clinica).await?;
    Ok(modulos::acha(MODULO).is_some_and(|m| modulos::funciona(&a, m)))
}

/// Como está o banco para quem vai mostrar um código, para a tela não prometer o que não vai acontecer.
#[derive(FromRow, Default, Clone, Copy)]
pub struct Vivo {
    /// Está respondendo.
    pub bem: bool,
    /// O código nasce nele.
    pub cria: bool,
    /// Conta também o Pix pago por um código feito aqui, com a chave.
    pub ve_da_chave: bool,
}

/// Alguém abriu um código agora: pelos próximos minutos a pergunta é a cada poucos segundos.
///
/// # Errors
/// Banco de dados fora do ar.
pub async fn esquenta(tx: &mut Tx) -> Resposta<Vivo> {
    // Mesmo quieta, a ligação é olhada de hora em hora: passou disso, ninguém está perguntando.
    let vivo: Option<Vivo> = sqlx::query_as(
        "select falhas = 0 and coalesce(olhou_em > now() - interval '70 minutes', false) as bem, \
           falhas = 0 and coalesce((mostra ->> 'cria')::boolean, false) as cria, \
           coalesce((mostra ->> 'lista')::boolean, true) as ve_da_chave from pix_banco where ligada",
    )
    .fetch_optional(&mut **tx)
    .await?;
    if vivo.is_some() {
        sqlx::query(
            "update pix_banco set quente_ate = now() + interval '15 minutes', \
                proxima_em = least(proxima_em, now() + interval '8 seconds') \
             where ligada and (quente_ate is null or quente_ate < now() + interval '13 minutes')",
        )
        .execute(&mut **tx)
        .await?;
    }
    Ok(vivo.unwrap_or_default())
}

#[derive(FromRow)]
struct Ligacao {
    segredos: Vec<u8>,
    versao: i32,
    lido_ate: OffsetDateTime,
    agora: OffsetDateTime,
    falhas: i32,
    fuso: String,
}

/// Uma pergunta ao banco desta clínica, e a baixa do que bater.
///
/// # Errors
/// Banco de dados fora do ar. O banco da clínica fora do ar não é erro: fica anotado na ligação.
pub async fn olha(app: &App, clinica: Uuid) -> Resposta<()> {
    if !ligado(app, clinica).await? {
        let mut tx = app.tx_da_clinica(clinica).await?;
        sqlx::query("update pix_banco set proxima_em = now() + interval '10 minutes'")
            .execute(&mut *tx)
            .await?;
        return Ok(tx.commit().await?);
    }
    let mut tx = app.tx_da_clinica(clinica).await?;
    let l: Option<Ligacao> = sqlx::query_as(
        "select b.segredos, b.versao, b.lido_ate, now() as agora, b.falhas, c.fuso \
         from pix_banco b join clinicas c on c.id = b.clinica_id where b.ligada",
    )
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some(l) = l else { return Ok(()) };
    let segredos = fala::abre(app, clinica, &l.segredos)?;
    let de = l.lido_ate - VOLTA;
    let ate = l.agora.min(de + PEDACO);
    let banco = Banco { app, clinica, versao: l.versao, s: &segredos };
    // Quem não tem lista do que entrou responde código por código, em `cuida`.
    let lista = banco.s.qual().is_ok_and(|q| q.lista);
    let (vieram, ate) = if lista { (banco.entrou(de, ate).await, ate) } else { (Ok(vec![]), l.agora) };
    let vieram = match vieram {
        Ok(v) => v,
        Err(r) => return deu_errado(app, clinica, &l, r).await,
    };
    let pagos: Vec<Uuid> = vieram.iter().filter_map(|e| codigos::do_codigo(&e.marca)).collect();
    for e in novos(app, clinica, vieram).await? {
        chegou(app, clinica, &l.fuso, &e).await?;
    }
    codigos::fecha(app, clinica, &pagos).await?;
    match codigos::cuida(app, clinica, &l.fuso, &banco).await? {
        Ok(resta) => deu_certo(app, clinica, &l, ate, resta).await,
        Err(r) => deu_errado(app, clinica, &l, r).await,
    }
}

async fn deu_certo(app: &App, clinica: Uuid, l: &Ligacao, ate: OffsetDateTime, resta: bool) -> Resposta<()> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    sqlx::query(
        "with m as (update pix_banco set lido_ate = greatest(lido_ate, $2), olhou_em = now(), falhas = 0, erro = null, \
             proxima_em = case when $2 < $3 or $5 then now() when quente_ate > now() then now() + interval '10 seconds' \
               when quente_ate > now() - interval '7 days' then now() + interval '5 minutes' \
               else now() + interval '1 hour' end \
           where ligada and versao = $1 returning clinica_id, versao) \
         select avisa('clinica', clinica_id, versao) from m where $4",
    )
    .bind(l.versao)
    .bind(ate)
    .bind(l.agora)
    .bind(l.falhas > 0)
    .bind(resta)
    .execute(&mut *tx)
    .await?;
    Ok(tx.commit().await?)
}

/// Espera cada vez mais, até uma hora. A tela mostra o porquê, e quem cobra volta a conferir no aplicativo do banco.
async fn deu_errado(app: &App, clinica: Uuid, l: &Ligacao, r: Recusa) -> Resposta<()> {
    let espera = (30_u32 << l.falhas.clamp(0, 7)).min(3600).max(r.espera_s.unwrap_or(0).min(6 * 3600));
    let mut tx = app.tx_da_clinica(clinica).await?;
    sqlx::query(
        "with m as (update pix_banco set olhou_em = now(), falhas = least(falhas + 1, 1000), erro = $2, \
             proxima_em = now() + make_interval(secs => $3) where ligada and versao = $1 returning clinica_id, versao) \
         select avisa('clinica', clinica_id, versao) from m where $4",
    )
    .bind(l.versao)
    .bind(r.diz)
    .bind(f64::from(espera))
    .bind(l.falhas == 0)
    .execute(&mut *tx)
    .await?;
    Ok(tx.commit().await?)
}

/// Do código de volta ao lançamento.
fn da_marca(t: &str) -> Option<Uuid> {
    if t.len() > 25 || !t.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    u128::from_str_radix(t, 36).ok().map(Uuid::from_u128)
}

/// Só o que é cobrança desta clínica e ainda não foi visto. O resto do que entra na conta não é assunto nosso, e não fica
/// guardado.
async fn novos(app: &App, clinica: Uuid, vieram: Vec<Entrou>) -> Resposta<Vec<(Uuid, Entrou)>> {
    if vieram.is_empty() {
        return Ok(vec![]);
    }
    let mut tx = app.tx_da_clinica(clinica).await?;
    let marcas: Vec<Option<&str>> = vieram.iter().map(|e| Some(&*e.marca)).collect();
    let contas = codigos::das_marcas(&mut tx, &marcas).await?;
    let vieram: Vec<(Uuid, Entrou)> =
        contas.into_iter().zip(vieram).filter_map(|(c, e)| Some((c?, e))).collect();
    let nossos: Vec<Uuid> = sqlx::query_scalar("select id from lancamentos where id = any($1)")
        .bind(vieram.iter().map(|v| v.0).collect::<Vec<_>>())
        .fetch_all(&mut *tx)
        .await?;
    let vistos: Vec<String> = sqlx::query_scalar("select numero from pix_entrou where numero = any($1)")
        .bind(vieram.iter().map(|v| v.1.numero.clone()).collect::<Vec<_>>())
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(vieram.into_iter().filter(|(id, e)| nossos.contains(id) && !vistos.contains(&e.numero)).collect())
}

#[derive(FromRow)]
struct Conta {
    situacao: String,
    forma: Option<String>,
    valor: i64,
    /// Já há um Pix que fechou esta conta.
    tem: bool,
    /// Aceita entrar em pedaços, ou a mais.
    parte: bool,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Fim {
    Baixa,
    /// Entrou menos: a conta fecha com o que veio, e o que falta continua aberto.
    Menos,
    /// Entrou mais: a conta fecha, e o que sobrou fica de crédito da pessoa.
    Mais,
    JaEstava,
    Confere(&'static str),
}

fn decide(c: &Conta, valor: i64, devolvido: bool) -> Fim {
    match &*c.situacao {
        _ if devolvido => Fim::Confere("devolvido"),
        "previsto" if c.valor == valor => Fim::Baixa,
        "previsto" if c.parte && valor < c.valor => Fim::Menos,
        "previsto" if c.parte => Fim::Mais,
        "previsto" => Fim::Confere("valor"),
        // Alguém viu cair antes e confirmou na mão: é o mesmo dinheiro.
        "confirmado" if !c.tem && c.valor == valor && c.forma.as_deref() == Some("pix") => Fim::JaEstava,
        "confirmado" => Fim::Confere("ja_paga"),
        _ => Fim::Confere("cancelada"),
    }
}

/// Prende a conta deste código. Se ela já foi paga a menos, quem vale é a que ficou com o que falta: a pessoa paga o resto
/// lendo o mesmo código.
async fn prende(tx: &mut Tx, id: Uuid) -> Resposta<Option<(Uuid, Conta)>> {
    sqlx::query("select 1 from lancamentos where id = $1 for update").bind(id).execute(&mut **tx).await?;
    let id: Option<Uuid> = sqlx::query_scalar(
        "with recursive r as (select id, situacao, 0 as n from lancamentos where id = $1 \
           union all select l.id, l.situacao, r.n + 1 from r join lancamentos l on l.resto_de = r.id \
             where r.situacao = 'confirmado' and l.situacao <> 'cancelado' and r.n < 50) \
         select id from r order by n desc limit 1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let c: Option<Conta> = sqlx::query_as(concat!(
        "select l.situacao, l.forma, l.valor, ",
        se_parte!(),
        " as parte, exists (select 1 from pix_entrou x where x.lancamento_id = l.id and x.situacao <> 'conferir') as tem \
         from lancamentos l where l.id = $1 and l.tipo = 'entrada' for update of l"
    ))
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(id.zip(c))
}

/// O Pix que chegou, e quando.
struct Veio<'a> {
    valor: i64,
    quando: OffsetDateTime,
    fuso: &'a str,
    /// Conta no dia em que caiu. Senão, hoje.
    no_dia: bool,
    /// Quem disse de qual conta é. Sem ninguém, foi o código.
    por: Option<Uuid>,
}

/// Fecha a conta com o que chegou, e cuida do que faltou ou sobrou.
async fn fecha(tx: &mut Tx, clinica: Uuid, id: Uuid, c: &Conta, v: &Veio<'_>) -> Resposta<()> {
    if v.valor < c.valor {
        credito::parte(tx, clinica, id, v.valor).await?;
    }
    let (dia, cheio): (Dia, i64) = sqlx::query_as(
        "with m as (update lancamentos set situacao = 'confirmado', forma = 'pix', taxa = 0, confirmado_em = now(), \
             confirmado_por = $6, pelo_banco = $6 is null, versao = versao + 1, \
             dia = case when $4 then least(($5 at time zone $3)::date, (now() at time zone $3)::date) \
                   else (now() at time zone $3)::date end \
           where id = $2 and situacao = 'previsto' returning id, versao, dia, valor, desconto), \
         h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
           select $1, id_em_ordem(), $6, 'confirmou', 'caixa', m.id, jsonb_strip_nulls(jsonb_build_object('valor', $7::bigint, \
             'conta', nullif($8::bigint, $7::bigint), 'taxa', 0, 'forma', 'pix', 'por', case when $6 is null then 'banco' end)) from m) \
         select m.dia, m.valor + m.desconto from m, lateral (select avisa('caixa', m.id, m.versao)) a",
    )
    .bind(clinica)
    .bind(id)
    .bind(v.fuso)
    .bind(v.no_dia)
    .bind(v.quando)
    .bind(v.por)
    .bind(v.valor)
    .bind(c.valor)
    .fetch_one(&mut **tx)
    .await?;
    producao::recebe(tx, id, cheio, 0, dia).await?;
    if v.valor > c.valor {
        credito::guarda(tx, clinica, id, v.valor - c.valor).await?;
    }
    Ok(())
}

async fn chegou(app: &App, clinica: Uuid, fuso: &str, (id, e): &(Uuid, Entrou)) -> Resposta<()> {
    // Conta em mês já fechado, do repasse ou do caixa, não aceita o dia de lá: entra hoje. Se nem assim, uma pessoa decide.
    for (no_dia, trava) in [(true, None), (false, None), (false, Some("mes_fechado"))] {
        let v = Veio { valor: e.valor, quando: e.quando, fuso, no_dia, por: None };
        match registra(app, clinica, *id, e, &v, trava).await {
            Err(e) if mes::e_de_mes_fechado(&e) => {}
            r => return r,
        }
    }
    Ok(())
}

async fn registra(
    app: &App,
    clinica: Uuid,
    id: Uuid,
    e: &Entrou,
    v: &Veio<'_>,
    trava: Option<&'static str>,
) -> Resposta<()> {
    let mut tx = app.tx_do_paciente(clinica).await?;
    let Some((id, c)) = prende(&mut tx, id).await? else { return Ok(()) };
    let fim = trava.map_or_else(|| decide(&c, e.valor, e.devolvido), Fim::Confere);
    let (situacao, porque) = match fim {
        Fim::Baixa | Fim::Menos | Fim::Mais => ("baixou", None),
        Fim::JaEstava => ("ja_estava", None),
        Fim::Confere(p) => ("conferir", Some(p)),
    };
    let nova: Option<Uuid> = sqlx::query_scalar(
        "insert into pix_entrou (clinica_id, id, numero, lancamento_id, valor, entrou_em, situacao, porque) \
         values ($1, $2, $3, $4, $5, $6, $7, $8) on conflict (clinica_id, numero) do nothing returning id",
    )
    .bind(clinica)
    .bind(novo_id())
    .bind(&e.numero)
    .bind(id)
    .bind(e.valor)
    .bind(e.quando)
    .bind(situacao)
    .bind(porque)
    .fetch_optional(&mut *tx)
    .await?;
    if nova.is_none() {
        return Ok(());
    }
    match fim {
        Fim::Baixa | Fim::Menos | Fim::Mais => fecha(&mut tx, clinica, id, &c, v).await?,
        Fim::Confere(_) => {
            sqlx::query("select avisa('caixa', $1, 0)").bind(id).execute(&mut *tx).await?;
        }
        Fim::JaEstava => {}
    }
    Ok(tx.commit().await?)
}

/// As conversas que este servidor tem abertas, e de qual clínica é cada uma.
#[derive(Default)]
struct NaMao {
    juntos: JoinSet<()>,
    quem: HashMap<Uuid, AbortHandle>,
}

impl NaMao {
    /// Quantas ainda cabem. A conversa que acabou, mesmo mal, já abriu a vaga dela.
    fn cabem(&mut self) -> usize {
        while self.juntos.try_join_next().is_some() {}
        self.quem.retain(|_, q| !q.is_finished());
        JUNTOS.saturating_sub(self.quem.len())
    }

    /// Pega até `cabem` clínicas em que está na hora, sem esperar pelas que já estão na mão. Devolve quantas a fila deu.
    async fn pega(&mut self, app: &App, cabem: usize) -> Resposta<usize> {
        if cabem == 0 {
            return Ok(0);
        }
        let vez: Vec<Uuid> = sqlx::query_scalar("select clinica from pix_na_vez($1)")
            .bind(i32::try_from(cabem).unwrap_or(1))
            .fetch_all(&app.banco)
            .await?;
        let n = vez.len();
        for c in vez {
            // Conversa que passa dos 90 segundos da vez volta para a fila sem ter acabado: a de antes ainda vale.
            if self.quem.get(&c).is_some_and(|q| !q.is_finished()) {
                continue;
            }
            let app = app.clone();
            let q = self.juntos.spawn(async move {
                if let Err(e) = olha(&app, c).await {
                    tracing::warn!(erro = %e, "a pergunta ao banco de uma clínica não andou");
                }
            });
            self.quem.insert(c, q);
        }
        Ok(n)
    }

    async fn termina(&mut self) {
        while self.juntos.join_next().await.is_some() {}
    }
}

/// Uma volta inteira: as clínicas em que está na hora, até a última acabar. Devolve quantas foram.
///
/// # Errors
/// Banco de dados fora do ar.
pub async fn uma_volta(app: &App) -> Resposta<usize> {
    let mut mao = NaMao::default();
    let n = mao.pega(app, JUNTOS).await?;
    mao.termina().await;
    Ok(n)
}

/// Roda enquanto o servidor estiver no ar. Dois servidores não perguntam pela mesma clínica: quem pega marca a vez. Banco
/// lento ocupa só a vaga dele: as outras clínicas seguem no ritmo delas.
pub async fn olha_sempre(app: App, mut parou: watch::Receiver<bool>) {
    let mut mao = NaMao::default();
    while !*parou.borrow() {
        let t = Instant::now();
        let cabem = mao.cabem();
        let r = mao.pega(&app, cabem).await;
        nucleo::diario::rodou("Perguntar ao banco dos Pix", 60, r.is_ok(), t.elapsed());
        if let Err(e) = &r {
            tracing::warn!(erro = %e, "a fila das perguntas ao banco não abriu");
        }
        // Veio tudo que cabia: há mais esperando, e a vaga abre quando uma conversa acabar.
        let cheio = mao.cabem() == 0;
        let ha_mais = !cheio && r.is_ok_and(|n| n >= cabem);
        tokio::select! {
            () = tokio::time::sleep(if ha_mais { Duration::from_millis(50) } else { PAUSA }) => {}
            Some(_) = mao.juntos.join_next(), if cheio => {}
            r = parou.changed() => if r.is_err() { break },
        }
    }
    mao.termina().await;
}

#[derive(Serialize, FromRow)]
pub struct Estranho {
    id: Uuid,
    lancamento_id: Uuid,
    /// Quanto caiu.
    valor: i64,
    /// Quanto era a conta.
    era: i64,
    /// O dia da conta no caixa: é o mês em que ela aparece.
    dia: Dia,
    entrou_em: Hora,
    porque: String,
    descricao: String,
    paciente: NomeDoBanco,
    versao: i32,
}

/// `GET /pix/conferir`: o que o banco contou e não bateu com a conta, o que ficou faltando e o que sobrou de crédito. `parou` é o que o banco disse, se ele não responde.
pub async fn estranhos(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Estranho> = sqlx::query_as(
        "select x.id, x.lancamento_id, x.valor, l.valor as era, l.dia, x.entrou_em, coalesce(x.porque, 'desfeita') as porque, l.descricao, x.versao, \
           case when p.id is not null then jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) end as paciente \
         from pix_entrou x join lancamentos l on l.id = x.lancamento_id left join pacientes p on p.id = l.paciente_id \
         where (x.situacao = 'conferir' or x.situacao = 'baixou' and l.situacao <> 'confirmado') and x.visto_em is null \
         order by x.entrou_em desc limit 100",
    )
    .fetch_all(&mut *tx)
    .await?;
    let (faltas, creditos): (J<Value>, J<Value>) = sqlx::query_as(
        "with n as (select l.*, jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) as paciente, \
             credito_da_pessoa(p.id) as saldo from lancamentos l join pacientes p on p.id = l.paciente_id \
           where (l.resto_de is not null and l.situacao = 'previsto') or (l.credito_de is not null and l.situacao = 'confirmado')) \
         select (select coalesce(jsonb_agg(jsonb_build_object('id', f.id, 'valor', f.valor, 'veio', o.valor, 'do_credito', o.veio_de is not null, 'descricao', f.descricao, \
             'dia', f.dia, 'paciente', f.paciente, 'credito', f.saldo, 'versao', f.versao) order by f.id desc), '[]') \
             from (select * from n where resto_de is not null order by id desc limit 50) f join lancamentos o on o.id = f.resto_de and o.situacao = 'confirmado'), \
           (select coalesce(jsonb_agg(jsonb_build_object('id', k.id, 'valor', k.resta, 'descricao', k.descricao, \
             'dia', k.dia, 'paciente', k.paciente) order by k.id desc), '[]') \
             from (select n.*, n.valor - (select coalesce(sum(d.valor), 0) from lancamentos d where d.estorno_de = n.id \
               and d.situacao <> 'cancelado') as resta from n where credito_de is not null order by id desc limit 50) k where k.resta > 0)",
    )
    .fetch_one(&mut *tx)
    .await?;
    let banco: Option<(Option<String>, Option<Hora>)> = sqlx::query_as(
        "select case when falhas > 0 then erro end, certificado_ate from pix_banco where ligada",
    )
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let (parou, certificado_ate) = banco.unwrap_or_default();
    Ok(Json(json!({
        "itens": itens, "faltas": faltas, "creditos": creditos, "parou": parou, "certificado_ate": certificado_ate,
    })))
}

#[derive(Deserialize)]
pub struct Visto {
    versao: i32,
}

/// `POST /pix/conferir/{id}`: uma pessoa viu e resolveu por fora daqui, no caixa ou com quem pagou.
pub async fn confere(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Visto>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    let versao = escrita(
        concat!(
            "with m as (update pix_entrou set visto_em = now(), visto_por = $2, versao = versao + 1 \
                 where clinica_id = $1 and id = $3 and versao = $4 and visto_em is null \
                   and (situacao = 'conferir' or situacao = 'baixou' and exists (select 1 from lancamentos l \
                     where l.id = lancamento_id and l.situacao <> 'confirmado')) \
                 returning id, versao, jsonb_build_object('valor', valor, 'porque', coalesce(porque, 'desfeita')) as detalhe)",
            com_historico!("conferiu_pix", "pix")
        ),
        &s,
    )
    .bind(id)
    .bind(v.versao)
    .fetch_optional(&mut *tx)
    .await?;
    if versao.is_none() {
        let ha: bool = sqlx::query_scalar("select exists (select 1 from pix_entrou where id = $1)")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        return Err(if ha { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    }
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "versao": versao })))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_marca_volta_ao_lancamento_e_marca_de_fora_nao_acha_nada() {
        let id = novo_id();
        assert_eq!(da_marca(&crate::pix::marca(id)), Some(id));
        assert_eq!(da_marca(&crate::pix::marca(id).to_uppercase()), Some(id), "há banco que muda a letra");
        let c = novo_id();
        assert_eq!(codigos::do_codigo(&c.simple().to_string()), Some(c));
        assert_eq!(da_marca(&c.simple().to_string()), None, "os dois números não se confundem");
        for t in ["***", "+1", "pedido-12", &"z".repeat(26), &"z".repeat(25), ""] {
            assert_eq!(da_marca(t), None, "{t}");
        }
    }

    #[test]
    fn cada_pix_tem_um_destino() {
        let c = |situacao: &str, forma: Option<&str>, tem| Conta {
            situacao: situacao.into(),
            forma: forma.map(str::to_owned),
            valor: 40_000,
            tem,
            parte: true,
        };
        let aberta = c("previsto", None, false);
        assert_eq!(decide(&aberta, 40_000, false), Fim::Baixa);
        assert_eq!(decide(&aberta, 39_999, false), Fim::Menos);
        assert_eq!(decide(&aberta, 40_001, false), Fim::Mais);
        assert_eq!(decide(&aberta, 40_000, true), Fim::Confere("devolvido"));
        let inteira = Conta { parte: false, ..aberta };
        assert_eq!(decide(&inteira, 40_000, false), Fim::Baixa);
        assert_eq!(decide(&inteira, 39_999, false), Fim::Confere("valor"));
        assert_eq!(decide(&c("confirmado", Some("pix"), false), 40_000, false), Fim::JaEstava);
        assert_eq!(decide(&c("confirmado", Some("pix"), true), 40_000, false), Fim::Confere("ja_paga"));
        assert_eq!(decide(&c("confirmado", Some("dinheiro"), false), 40_000, false), Fim::Confere("ja_paga"));
        assert_eq!(decide(&c("cancelado", None, false), 40_000, false), Fim::Confere("cancelada"));
    }
}
