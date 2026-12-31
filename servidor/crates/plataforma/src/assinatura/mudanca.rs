//! Mudar de plano e comprar pessoas a mais, por dentro da clínica. Subir cobra já a diferença dos dias que faltam, e só
//! vale se o cartão passar; descer vale na próxima cobrança, e até lá dá para desistir. A pessoa lê a conta antes, e o
//! que ela confirma é a mesma conta. Quem diz se valeu é o fornecedor: aqui a troca se anota antes de pedir, e `aplica`
//! a conclui, mesmo que a resposta se perca no caminho.

use axum::{Extension, Json, extract::State, http::StatusCode};
use nucleo::{App, Erro, Permissao, Resposta, Sessao, erro::Corpo, novo_id, sessao::Quem};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

use super::{
    Conta, anota,
    aplica::aplica,
    conta,
    cupons::MINIMO,
    fornecedor::{Agora, Falha, NaoTrocou, Troca},
    rotas::{PRAZO, brasilia, conta_a_falha, conta_na_casa, desligada, freia_em, monta},
    stripe,
    trabalha::{Deu, pergunta},
};
use crate::{Casa, termos};

/// A tela pede a conta a cada escolha.
const CONTAS_POR_MINUTO: u16 = 60;
const TROCAS_POR_MINUTO: u16 = 10;
/// Quanto tempo a conta lida continua valendo.
const VALE: Duration = Duration::minutes(15);
const MAIS: i32 = 500;
/// Tão perto da virada do mês ninguém troca de plano. Cobre com folga os prazos de uma troca inteira.
const NA_VIRADA: Duration = Duration::minutes(2);

/// A clínica como está, antes da troca.
#[derive(FromRow)]
struct Hoje {
    contrato: String,
    plano_id: String,
    plano: String,
    /// O plano sozinho, no preço que a clínica paga hoje. Preço que mudou no painel não entra de carona numa troca.
    so_plano: i64,
    a_mais: i32,
    a_mais_valor: i64,
    pessoas: i64,
    /// Combinado à parte com esta clínica, vence o do plano: nulo por dentro é sem limite.
    a_parte: Option<J<Option<i32>>>,
    fora: Option<String>,
    situacao: String,
    valor: Option<i64>,
    volta_para: Option<i64>,
    volta_em: Option<Date>,
    cancela_em: Option<Date>,
    /// O desconto já não alcança a próxima cobrança, e o preço está para voltar ao cheio.
    acabando: bool,
    /// A troca que ainda não terminou: `aberta` ou `marcada`.
    viva: Option<String>,
}

impl Hoje {
    /// Quantas pessoas cabem no plano sem nenhuma a mais.
    fn ate(&self, p: &Quer) -> Option<i32> {
        self.a_parte.as_ref().map_or(p.ate, |a| a.0)
    }
}

#[derive(FromRow)]
struct Quer {
    id: String,
    nome: String,
    ate: Option<i32>,
    preco: i64,
    pessoa: Option<i64>,
}

/// A conta de uma troca, como a pessoa vai ler.
struct Nova {
    hoje: Hoje,
    la: Agora,
    plano: Quer,
    a_mais: i32,
    a_mais_valor: i64,
    ate: Option<i32>,
    cheio: i64,
    por_mes: i64,
    agora: i64,
    /// Nulo é já.
    quando: Option<Date>,
    vira: Date,
    em: OffsetDateTime,
}
impl Nova {
    fn json(&self) -> Value {
        json!({
            "plano": { "id": self.plano.id, "nome": self.plano.nome }, "a_mais": self.a_mais, "ate": self.ate,
            "por_mes": self.por_mes, "cheio": self.cheio,
            "desconto_ate": self.hoje.volta_em.filter(|_| self.por_mes < self.cheio).map(|d| d.to_string()),
            "agora": self.agora, "quando": self.quando.map(|d| d.to_string()), "cobra_em": self.vira.to_string(),
            "em": self.em.unix_timestamp(),
        })
    }
}

/// O que as pessoas a mais somam por mês. No mesmo plano, quem já comprou segue no preço que tem, e só a nova entra no de
/// hoje; em outro plano, todas ficam no preço dele. Nada, quando o plano não vende.
fn das_a_mais(tem: (i32, i64), quer: i32, mesmo: bool, pessoa: Option<i64>) -> Option<i64> {
    let (n, valor) = if mesmo { tem } else { (0, 0) };
    if quer <= n {
        return Some(if n == 0 { 0 } else { valor * i64::from(quer) / i64::from(n) });
    }
    Some(valor + pessoa? * i64::from(quer - n))
}

fn conflito<T>(codigo: &'static str, texto: &str) -> Result<T, Deu> {
    Err(Erro::conflito(codigo, texto).into())
}

async fn hoje(casa: &Casa, clinica: Uuid) -> Result<Hoje, Deu> {
    let h: Option<Hoje> = sqlx::query_as(
        "select k.situacao as contrato, k.plano_id, p.nome as plano, coalesce(a.volta_para, a.valor, 0) - k.a_mais_valor as so_plano, k.a_mais, k.a_mais_valor, \
           (select u.usuarios from uso_da_clinica(k.clinica_id) u) as pessoas, \
           limite_a_parte(k.clinica_id, 'pessoas') as a_parte, \
           a.fora, a.situacao, a.valor, a.volta_para, a.volta_em, a.cancela_em, \
           (a.volta_em < coalesce(a.cobra_em, (now() at time zone 'America/Sao_Paulo')::date)) is true as acabando, \
           (select m.situacao from assinatura_mudancas m where m.clinica_id = k.clinica_id and m.situacao in ('aberta', 'marcada')) as viva \
         from contratos k join planos p on p.id = k.plano_id join assinaturas a on a.clinica_id = k.clinica_id where k.clinica_id = $1",
    )
    .bind(clinica)
    .fetch_optional(&casa.banco)
    .await?;
    let Some(h) = h.filter(|h| h.fora.is_some() && !matches!(h.situacao.as_str(), "espera" | "cancelada"))
    else {
        return conflito(
            "sem_assinatura",
            "A clínica ainda não tem assinatura. Assine primeiro em Meu plano.",
        );
    };
    match h.viva.as_deref() {
        Some("marcada") => {
            return conflito(
                "ja_marcada",
                "Já há uma troca de plano marcada. Desista dela para escolher outra.",
            );
        }
        Some(_) => return Err(conferindo().into()),
        None => {}
    }
    if matches!(h.contrato.as_str(), "suspensa" | "encerrada") {
        return conflito(
            "clinica_suspensa",
            "A clínica está só para leitura. Fale com a Silvea antes de mudar o plano.",
        );
    }
    if h.situacao == "atrasada" {
        return conflito(
            "atrasada",
            "Há uma mensalidade em aberto. Acerte o pagamento antes de mudar o plano.",
        );
    }
    if h.cancela_em.is_some() {
        return Err(vai_acabar().into());
    }
    if h.acabando {
        return Err(virando(casa, clinica).await?.into());
    }
    Ok(h)
}

fn vai_acabar() -> Erro {
    Erro::conflito(
        "vai_acabar",
        "A assinatura está marcada para terminar. Volte com ela antes de mudar o plano.",
    )
}

fn conferindo() -> Erro {
    Erro::conflito(
        "conferindo",
        "Ainda estamos conferindo a última troca. Se passou, o plano muda sozinho em alguns minutos.",
    )
}

/// Aqui ainda não se sabe do que acabou de mudar lá, ou está para mudar: a pergunta vem logo.
async fn virando(casa: &Casa, clinica: Uuid) -> Resposta<Erro> {
    sqlx::query("update assinaturas set proxima_em = least(proxima_em, now()) where clinica_id = $1")
        .bind(clinica)
        .execute(&casa.banco)
        .await?;
    Ok(Erro::conflito(
        "conferindo",
        "A cobrança deste mês está sendo conferida agora. Tente de novo em alguns minutos.",
    ))
}

/// Em cima da hora de o mês virar, a troca chegaria depois da fatura nova, e a clínica pagaria pelo plano errado.
fn em_cima(la: &Agora) -> bool {
    la.vira - OffsetDateTime::now_utc() < NA_VIRADA
}

fn conta_mudou() -> Erro {
    Erro::conflito("conta_mudou", "O valor mudou desde que você abriu. Confira de novo antes de confirmar.")
}

/// Escolhe o plano e o preço dele, sem falar com ninguém de fora.
async fn escolhe(
    casa: &Casa,
    clinica: Uuid,
    h: &Hoje,
    plano: &str,
    a_mais: i32,
) -> Result<(Quer, i64, i64), Deu> {
    let p: Option<Quer> = sqlx::query_as(
        "select p.id, p.nome, limite_do_contrato(k, p, 'pessoas') as ate, p.preco, p.pessoa_a_mais as pessoa \
           from planos p join contratos k on k.clinica_id = $3 where p.id = $1 and (p.no_site or p.id = $2)",
    )
    .bind(plano)
    .bind(&h.plano_id)
    .bind(clinica)
    .fetch_optional(&casa.banco)
    .await?;
    let mesmo = plano == h.plano_id;
    let Some(p) = p.filter(|p| mesmo || p.preco > 0) else {
        return Err(Erro::invalido("plano_desconhecido", "Este plano não está à venda.").into());
    };
    if mesmo && a_mais == h.a_mais {
        return Err(Erro::invalido("nada_mudou", "Este já é o plano da clínica.").into());
    }
    let nao_vende = || Erro::invalido("sem_pessoa_a_mais", "Este plano não vende pessoas a mais.");
    if !(0..=MAIS).contains(&a_mais) {
        return Err(Erro::invalido("sem_pessoa_a_mais", format!("Escolha até {MAIS} pessoas a mais.")).into());
    }
    // Sem limite, no plano ou no que foi combinado com a clínica, a pessoa a mais não compra nada.
    let pessoa = p.pessoa.filter(|_| h.ate(&p).is_some());
    let das = das_a_mais((h.a_mais, h.a_mais_valor), a_mais, mesmo, pessoa).ok_or_else(nao_vende)?;
    let so_plano = if mesmo { h.so_plano } else { p.preco };
    Ok((p, das, so_plano + das))
}

fn nao_cabe(pessoas: i64, ate: i32, vende: bool) -> Erro {
    let faltam = pessoas - i64::from(ate);
    let (cabem, quantas) =
        if ate == 1 { ("cabe", "1 pessoa".into()) } else { ("cabem", format!("{ate} pessoas")) };
    let saida = if vende {
        format!("Ponha mais {faltam} ou encerre um acesso")
    } else {
        "Encerre um acesso ou escolha outro plano".into()
    };
    Erro::conflito(
        "plano_nao_cabe",
        format!("A clínica tem {pessoas} pessoas com acesso, e neste plano {cabem} {quantas}. {saida}."),
    )
}

async fn faz_a_conta(
    casa: &Casa,
    c: &Conta,
    clinica: Uuid,
    pedido: (&str, i32),
    em: OffsetDateTime,
) -> Result<Nova, Deu> {
    let h = hoje(casa, clinica).await?;
    let (plano, a_mais_valor, cheio) = escolhe(casa, clinica, &h, pedido.0, pedido.1).await?;
    let ate = h.ate(&plano).map(|n| n + pedido.1);
    if let Some(n) = ate.filter(|n| h.pessoas > i64::from(*n)) {
        return Err(nao_cabe(h.pessoas, n, plano.pessoa.is_some()).into());
    }
    let (Some(fora), Some(valor)) = (&h.fora, h.valor) else { return Err(conta_mudou().into()) };
    // O desconto que está valendo continua, no mesmo valor e até o mesmo dia.
    let por_mes = cheio - h.volta_para.map_or(0, |v| (v - valor).max(0));
    if por_mes < MINIMO {
        return Err(Erro::invalido(
            "valor_baixo",
            "Com o desconto de agora não sobra o que cobrar neste plano. Fale com a Silvea.",
        )
        .into());
    }
    let la = stripe::agora(&casa.app, c, fora).await?;
    if la.para {
        return Err(vai_acabar().into());
    }
    if la.valor != valor || (h.situacao == "marcada") != la.testa || em_cima(&la) {
        return Err(virando(casa, clinica).await?.into());
    }
    let vira = la.vira.to_offset(brasilia()).date();
    let (agora, quando) = if la.testa {
        (0, None)
    } else if por_mes > valor {
        (stripe::diferenca(&casa.app, c, &la, por_mes, em).await?, None)
    } else {
        (0, Some(vira))
    };
    Ok(Nova {
        hoje: h,
        la,
        plano,
        a_mais: pedido.1,
        a_mais_valor,
        ate,
        cheio,
        por_mes,
        agora,
        quando,
        vira,
        em,
    })
}

async fn no_prazo<T>(f: impl Future<Output = Result<T, Deu>>) -> Result<T, Deu> {
    tokio::time::timeout(PRAZO, f).await.unwrap_or_else(|_| Err(Deu::La(demorou())))
}

fn demorou() -> Falha {
    Falha { porque: "quem cobra não respondeu a tempo".into(), de_vez: false }
}

#[derive(Deserialize)]
pub struct Pedida {
    plano: String,
    a_mais: i32,
}

/// `POST /assinatura/mudar/conta`: quanto sai agora, quanto fica por mês e desde quando. Não muda nada.
pub async fn ve_a_conta(
    State(app): State<App>,
    Extension(casa): Extension<Casa>,
    Quem(s): Quem,
    Corpo(p): Corpo<Pedida>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let c = conta(&casa).await?.ok_or_else(desligada)?;
    freia_em(&app, &s, "conta", CONTAS_POR_MINUTO)?;
    let r = no_prazo(faz_a_conta(&casa, &c, s.clinica.id, (&p.plano, p.a_mais), OffsetDateTime::now_utc()));
    Ok(Json(conta_a_falha(&casa, &s, r.await).await?.json()))
}

#[derive(Deserialize)]
pub struct Confirmada {
    plano: String,
    a_mais: i32,
    /// Os três da conta que a pessoa leu.
    em: i64,
    agora: i64,
    por_mes: i64,
    termos: String,
}

/// `POST /assinatura/mudar`
pub async fn muda(
    State(app): State<App>,
    Extension(casa): Extension<Casa>,
    Quem(s): Quem,
    Corpo(p): Corpo<Confirmada>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let c = conta(&casa).await?.ok_or_else(desligada)?;
    if p.termos != termos::versao() {
        return Err(Erro::conflito("termos_mudaram", "Os termos mudaram. Leia de novo antes de continuar."));
    }
    freia_em(&app, &s, "mudar", TROCAS_POR_MINUTO)?;
    let agora = OffsetDateTime::now_utc();
    let em = OffsetDateTime::from_unix_timestamp(p.em)
        .ok()
        .filter(|em| (agora - VALE..=agora).contains(em))
        .ok_or_else(conta_mudou)?;
    let r = no_prazo(faz_a_conta(&casa, &c, s.clinica.id, (&p.plano, p.a_mais), em)).await;
    let n = conta_a_falha(&casa, &s, r).await?;
    if (n.agora, n.por_mes) != (p.agora, p.por_mes) {
        return Err(conta_mudou());
    }
    let id = anota_a_troca(&casa, &s, &n).await?;
    let t = Troca {
        id,
        nome: no_recibo(&n.plano.nome, n.a_mais),
        valor: n.por_mes,
        cobra: (n.quando.is_none() && !n.la.testa).then_some(n.em),
    };
    let r = tokio::time::timeout(PRAZO, stripe::troca(&app, &c, &n.la, &t)).await;
    match r.unwrap_or_else(|_| Err(NaoTrocou::Talvez(demorou()))) {
        Ok(()) => {}
        Err(NaoTrocou::Cartao) => {
            recusada(&casa, id).await?;
            return Err(Erro::conflito(
                "cartao_recusou",
                "O cartão não passou. Nada mudou. Troque o cartão e tente de novo.",
            ));
        }
        Err(NaoTrocou::Recusado(f)) => {
            recusada(&casa, id).await?;
            tracing::warn!(clinica = %s.clinica.id, porque = %f.porque, "a troca de plano foi recusada");
            anota(&casa, Some(&f.porque)).await?;
            return Err(nao_mudou("Não deu para mudar o plano agora. Nada foi cobrado e nada mudou."));
        }
        Err(NaoTrocou::Talvez(f)) => {
            tracing::warn!(clinica = %s.clinica.id, porque = %f.porque, "não se sabe se a troca de plano valeu");
            anota(&casa, Some(&f.porque)).await?;
            return Err(nao_mudou(
                "O pagamento ainda não respondeu. Se passou, o plano muda sozinho em alguns minutos. Não peça de novo.",
            ));
        }
    }
    let como = |plano: &str, a_mais: i32| json!({ "plano": plano, "a_mais": a_mais });
    let d = json!({ "de": como(&n.hoje.plano, n.hoje.a_mais), "para": como(&n.plano.nome, n.a_mais),
        "em": n.quando.map(|d| d.to_string()) });
    conta_na_casa(&app, &s, "mudou_de_plano", d).await?;
    conclui(&casa, &c, s.clinica.id, &n.la.fora).await?;
    Ok(Json(monta(&casa, s.clinica.id).await?))
}

fn nao_mudou(texto: &'static str) -> Erro {
    Erro::Recusa {
        status: StatusCode::SERVICE_UNAVAILABLE,
        codigo: "cobranca_fora",
        mensagem: texto.into(),
        espera: None,
    }
}

fn no_recibo(plano: &str, a_mais: i32) -> String {
    match a_mais {
        0 => format!("Silvea, plano {plano}"),
        1 => format!("Silvea, plano {plano}, com 1 pessoa a mais"),
        n => format!("Silvea, plano {plano}, com {n} pessoas a mais"),
    }
}

/// Fica escrito antes de pedir: se o servidor cair no meio, a próxima pergunta sabe o que procurar. Entra uma por vez, e
/// só se a clínica ainda estiver como na conta.
async fn anota_a_troca(casa: &Casa, s: &Sessao, n: &Nova) -> Resposta<Uuid> {
    let clinica = s.clinica.id;
    let id = novo_id();
    let h = &n.hoje;
    let mut tx = casa.tx().await?;
    let igual: Option<bool> = sqlx::query_scalar(
        "select (k.plano_id, k.a_mais, k.a_mais_valor) = ($2, $3, $4) from contratos k where k.clinica_id = $1 for update",
    )
    .bind(clinica)
    .bind(&h.plano_id)
    .bind(h.a_mais)
    .bind(h.a_mais_valor)
    .fetch_optional(&mut *tx)
    .await?;
    let mesma = sqlx::query(
        "update assinaturas set proxima_em = least(proxima_em, now() + interval '20 seconds') \
         where clinica_id = $1 and fora = $2 and valor = $3 and volta_para is not distinct from $4 \
           and (volta_em < coalesce(cobra_em, (now() at time zone 'America/Sao_Paulo')::date)) is not true",
    )
    .bind(clinica)
    .bind(&n.la.fora)
    .bind(h.valor)
    .bind(h.volta_para)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if igual != Some(true) || mesma != 1 {
        return Err(conta_mudou());
    }
    let entrou = sqlx::query(
        "insert into assinatura_mudancas (id, clinica_id, usuario_id, de_plano, de_a_mais, de_valor, de_volta_para, plano_id, a_mais, \
           a_mais_valor, cheio, valor, agora, vale_em, termos, termos_resumo) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16) \
         on conflict (clinica_id) where situacao in ('aberta', 'marcada') do nothing",
    )
    .bind(id)
    .bind(clinica)
    .bind(s.usuario)
    .bind(&h.plano_id)
    .bind(h.a_mais)
    .bind(h.valor)
    .bind(h.volta_para)
    .bind(&n.plano.id)
    .bind(n.a_mais)
    .bind(n.a_mais_valor)
    .bind(n.cheio)
    .bind(n.por_mes)
    .bind(n.agora)
    .bind(n.quando)
    .bind(termos::versao())
    .bind(termos::resumo().as_slice())
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if entrou == 0 {
        return Err(conferindo());
    }
    // A mesma fila de quem cria acesso: dali em diante o teto é o menor dos dois planos.
    sqlx::query("select pg_advisory_xact_lock(hashtextextended('limite/pessoas/' || $1::uuid, 0))")
        .bind(clinica)
        .execute(&mut *tx)
        .await?;
    let pessoas: i64 = sqlx::query_scalar("select u.usuarios from uso_da_clinica($1) u")
        .bind(clinica)
        .fetch_one(&mut *tx)
        .await?;
    if let Some(ate) = n.ate.filter(|a| pessoas > i64::from(*a)) {
        return Err(nao_cabe(pessoas, ate, n.plano.pessoa.is_some()));
    }
    tx.commit().await?;
    Ok(id)
}

async fn recusada(casa: &Casa, id: Uuid) -> Resposta<()> {
    sqlx::query(
        "update assinatura_mudancas set situacao = 'recusada', mudou_em = now() where id = $1 and situacao = 'aberta'",
    )
    .bind(id)
    .execute(&casa.banco)
    .await?;
    Ok(())
}

/// Lá já valeu: pergunta e deixa igual aqui. Não respondeu, a volta de sempre termina sozinha logo depois.
async fn conclui(casa: &Casa, c: &Conta, clinica: Uuid, fora: &str) -> Resposta<()> {
    let agora = sqlx::query_scalar("select clock_timestamp()").fetch_one(&casa.banco).await?;
    match tokio::time::timeout(PRAZO, stripe::assinatura(&casa.app, c, fora)).await {
        Ok(Ok(foto)) => aplica(casa, clinica, &foto, None, agora).await,
        _ => Ok(()),
    }
}

#[derive(FromRow)]
struct Marcada {
    fora: String,
    de_plano: String,
    de_a_mais: i32,
    /// O preço de antes da troca, com o desconto que vale hoje: ele pode ter acabado ou mudado enquanto ela esperava.
    de_valor: i64,
    vale_em: Date,
    acabando: bool,
}

/// `DELETE /assinatura/mudar`: desiste da troca marcada. Nada foi cobrado por ela, e nada é cobrado agora.
pub async fn desiste(
    State(app): State<App>,
    Extension(casa): Extension<Casa>,
    Quem(s): Quem,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let nada = || Erro::conflito("nada_marcado", "Não há troca de plano marcada.");
    let clinica = s.clinica.id;
    let c = conta(&casa).await?.ok_or_else(desligada)?;
    let m: Marcada = sqlx::query_as(
        "select a.fora, p.nome as de_plano, m.de_a_mais, m.vale_em, \
           greatest($2, coalesce(m.de_volta_para, m.de_valor) - case when a.volta_em is null then 0 else greatest(0, a.volta_para - a.valor) end) as de_valor, \
           (a.volta_em < coalesce(a.cobra_em, (now() at time zone 'America/Sao_Paulo')::date)) is true as acabando \
         from assinatura_mudancas m \
           join planos p on p.id = m.de_plano join assinaturas a on a.clinica_id = m.clinica_id \
         where m.clinica_id = $1 and m.situacao = 'marcada' and a.fora is not null",
    )
    .bind(clinica)
    .bind(MINIMO)
    .fetch_optional(&casa.banco)
    .await?
    .ok_or_else(nada)?;
    freia_em(&app, &s, "mudar", TROCAS_POR_MINUTO)?;
    let la = conta_a_falha(&casa, &s, no_prazo(async { Ok(stripe::agora(&app, &c, &m.fora).await?) }).await)
        .await?;
    if la.vira.to_offset(brasilia()).date() > m.vale_em {
        // O mês virou agora: a troca já vale.
        pergunta(&casa, clinica).await?;
        return Err(nada());
    }
    if m.acabando || em_cima(&la) {
        return Err(virando(&casa, clinica).await?);
    }
    // Outro número na assinatura, e a troca marcada deixa de ser a que vale lá.
    let t =
        Troca { id: novo_id(), nome: no_recibo(&m.de_plano, m.de_a_mais), valor: m.de_valor, cobra: None };
    let r = no_prazo(async {
        stripe::troca(&app, &c, &la, &t).await.map_err(|n| match n {
            NaoTrocou::Recusado(f) | NaoTrocou::Talvez(f) => Deu::La(f),
            NaoTrocou::Cartao => {
                Deu::La(Falha { porque: "o Stripe recusou o pedido (402)".into(), de_vez: true })
            }
        })
    });
    conta_a_falha(&casa, &s, r.await).await?;
    conta_na_casa(&app, &s, "desistiu_da_troca", json!({})).await?;
    conclui(&casa, &c, clinica, &m.fora).await?;
    Ok(Json(monta(&casa, clinica).await?))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn quem_ja_comprou_segue_no_preco_que_tem() {
        // Tinha duas a 30 cada; hoje custa 50.
        let tem = (2, 60);
        assert_eq!(das_a_mais(tem, 3, true, Some(50)), Some(110));
        assert_eq!(das_a_mais(tem, 1, true, Some(50)), Some(30));
        assert_eq!(das_a_mais(tem, 0, true, None), Some(0), "sair sempre pode");
        assert_eq!(das_a_mais(tem, 3, true, None), None, "o plano parou de vender");
        assert_eq!(das_a_mais(tem, 2, false, Some(40)), Some(80), "em outro plano, o preço é o dele");
        assert_eq!(das_a_mais(tem, 0, false, None), Some(0));
        assert_eq!(das_a_mais((0, 0), 1, true, None), None);
    }

    #[test]
    fn o_recibo_diz_quantas() {
        assert_eq!(no_recibo("Rede", 0), "Silvea, plano Rede");
        assert_eq!(no_recibo("Rede", 1), "Silvea, plano Rede, com 1 pessoa a mais");
        assert_eq!(no_recibo("Rede", 4), "Silvea, plano Rede, com 4 pessoas a mais");
    }
}
