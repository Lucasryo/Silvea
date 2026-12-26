//! O Pix que fecha a conta sozinho. A clínica liga a API Pix do banco dela, só para ler, e de tempo em tempo a Silvea
//! pergunta o que entrou. Cada código que sai daqui leva o número da cobrança: quando o banco conta um Pix com esse
//! número e o mesmo valor, a conta fecha, sem ninguém tocar. O que não bate espera uma pessoa.
//!
//! Pergunta em vez de esperar o aviso do banco porque assim não depende de endereço público nem de um certificado nosso, e
//! porque aviso que se perde não volta. A pergunta seguinte sempre relê a última hora.

mod fala;
mod liga;

use std::time::{Duration, Instant};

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
use sqlx::FromRow;
use time::OffsetDateTime;
use tokio::{sync::watch, task::JoinSet};
use uuid::Uuid;

use crate::{
    producao,
    tipos::{Dia, Hora, NomeDoBanco, com_historico, escrita},
};
use fala::{Banco, Entrou, Recusa};
pub use liga::{desliga, liga, olha_agora, ve};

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

/// Alguém abriu um código agora: pelos próximos minutos a pergunta é a cada poucos segundos. Responde se dá para contar
/// com o banco, para a tela não prometer o que não vai acontecer.
///
/// # Errors
/// Banco de dados fora do ar.
pub async fn esquenta(tx: &mut Tx) -> Resposta<bool> {
    // Mesmo quieta, a ligação é olhada de hora em hora: passou disso, ninguém está perguntando.
    let bem: Option<bool> = sqlx::query_scalar(
        "select falhas = 0 and coalesce(olhou_em > now() - interval '70 minutes', false) from pix_banco where ligada",
    )
    .fetch_optional(&mut **tx)
    .await?;
    if bem.is_some() {
        sqlx::query(
            "update pix_banco set quente_ate = now() + interval '15 minutes', \
                proxima_em = least(proxima_em, now() + interval '8 seconds') \
             where ligada and (quente_ate is null or quente_ate < now() + interval '13 minutes')",
        )
        .execute(&mut **tx)
        .await?;
    }
    Ok(bem == Some(true))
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
    match banco.entrou(de, ate).await {
        Ok(vieram) => {
            for e in novos(app, clinica, vieram).await? {
                chegou(app, clinica, &l.fuso, &e).await?;
            }
            deu_certo(app, clinica, &l, ate).await
        }
        Err(r) => deu_errado(app, clinica, &l, r).await,
    }
}

async fn deu_certo(app: &App, clinica: Uuid, l: &Ligacao, ate: OffsetDateTime) -> Resposta<()> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    sqlx::query(
        "with m as (update pix_banco set lido_ate = greatest(lido_ate, $2), olhou_em = now(), falhas = 0, erro = null, \
             proxima_em = case when $2 < $3 then now() when quente_ate > now() then now() + interval '10 seconds' \
               when quente_ate > now() - interval '7 days' then now() + interval '5 minutes' \
               else now() + interval '1 hour' end \
           where ligada and versao = $1 returning clinica_id, versao) \
         select avisa('clinica', clinica_id, versao) from m where $4",
    )
    .bind(l.versao)
    .bind(ate)
    .bind(l.agora)
    .bind(l.falhas > 0)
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
    let vieram: Vec<(Uuid, Entrou)> =
        vieram.into_iter().filter_map(|e| Some((da_marca(&e.marca)?, e))).collect();
    if vieram.is_empty() {
        return Ok(vec![]);
    }
    let mut tx = app.tx_da_clinica(clinica).await?;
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
    tipo: String,
    situacao: String,
    forma: Option<String>,
    valor: i64,
    desconto: i64,
    /// Já há um Pix que fechou esta conta.
    tem: bool,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Fim {
    Baixa,
    JaEstava,
    Confere(&'static str),
}

fn decide(c: &Conta, e: &Entrou) -> Fim {
    match &*c.situacao {
        _ if e.devolvido => Fim::Confere("devolvido"),
        "previsto" if c.valor == e.valor => Fim::Baixa,
        "previsto" => Fim::Confere("valor"),
        // Alguém viu cair antes e confirmou na mão: é o mesmo dinheiro.
        "confirmado" if !c.tem && c.valor == e.valor && c.forma.as_deref() == Some("pix") => Fim::JaEstava,
        "confirmado" => Fim::Confere("ja_paga"),
        _ => Fim::Confere("cancelada"),
    }
}

async fn chegou(app: &App, clinica: Uuid, fuso: &str, (id, e): &(Uuid, Entrou)) -> Resposta<()> {
    // Conta em mês de repasse já fechado não aceita o dia de lá: entra hoje. Se nem assim, uma pessoa decide.
    for (dia_dele, trava) in [(true, None), (false, None), (false, Some("mes_fechado"))] {
        match registra(app, clinica, fuso, *id, e, dia_dele, trava).await {
            Err(e) if e.regra() == Some("mes_fechado") => {}
            r => return r,
        }
    }
    Ok(())
}

async fn registra(
    app: &App,
    clinica: Uuid,
    fuso: &str,
    id: Uuid,
    e: &Entrou,
    dia_dele: bool,
    trava: Option<&'static str>,
) -> Resposta<()> {
    let mut tx = app.tx_do_paciente(clinica).await?;
    let c: Option<Conta> = sqlx::query_as(
        "select l.tipo, l.situacao, l.forma, l.valor, l.desconto, \
           exists (select 1 from pix_entrou x where x.lancamento_id = l.id and x.situacao <> 'conferir') as tem \
         from lancamentos l where l.id = $1 for update of l",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(c) = c.filter(|c| c.tipo == "entrada") else { return Ok(()) };
    let fim = trava.map_or_else(|| decide(&c, e), Fim::Confere);
    let (situacao, porque) = match fim {
        Fim::Baixa => ("baixou", None),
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
        Fim::Baixa => {
            let dia: Dia = sqlx::query_scalar(
                "with m as (update lancamentos set situacao = 'confirmado', forma = 'pix', taxa = 0, confirmado_em = now(), \
                     confirmado_por = null, pelo_banco = true, versao = versao + 1, \
                     dia = case when $4 then least(($5 at time zone $3)::date, (now() at time zone $3)::date) \
                           else (now() at time zone $3)::date end \
                   where id = $2 and situacao = 'previsto' returning id, versao, dia, valor), \
                 h as (insert into auditoria (clinica_id, id, acao, alvo, alvo_id, detalhe) \
                   select $1, id_em_ordem(), 'confirmou', 'caixa', m.id, \
                     jsonb_build_object('valor', m.valor, 'taxa', 0, 'forma', 'pix', 'por', 'banco') from m) \
                 select m.dia from m, lateral (select avisa('caixa', m.id, m.versao)) a",
            )
            .bind(clinica)
            .bind(id)
            .bind(fuso)
            .bind(dia_dele)
            .bind(e.quando)
            .fetch_one(&mut *tx)
            .await?;
            producao::recebe(&mut tx, id, c.valor + c.desconto, 0, dia).await?;
        }
        Fim::Confere(_) => {
            sqlx::query("select avisa('caixa', $1, 0)").bind(id).execute(&mut *tx).await?;
        }
        Fim::JaEstava => {}
    }
    Ok(tx.commit().await?)
}

/// Uma volta: as clínicas em que está na hora. Devolve quantas foram.
///
/// # Errors
/// Banco de dados fora do ar.
pub async fn uma_volta(app: &App) -> Resposta<usize> {
    let vez: Vec<Uuid> = sqlx::query_scalar("select clinica from pix_na_vez($1)")
        .bind(i32::try_from(JUNTOS).unwrap_or(1))
        .fetch_all(&app.banco)
        .await?;
    let n = vez.len();
    let mut juntos = JoinSet::new();
    for c in vez {
        let app = app.clone();
        juntos.spawn(async move {
            if let Err(e) = olha(&app, c).await {
                tracing::warn!(erro = %e, "a pergunta ao banco de uma clínica não andou");
            }
        });
    }
    while juntos.join_next().await.is_some() {}
    Ok(n)
}

/// Roda enquanto o servidor estiver no ar. Dois servidores não perguntam pela mesma clínica: quem pega marca a vez.
pub async fn olha_sempre(app: App, mut parou: watch::Receiver<bool>) {
    while !*parou.borrow() {
        let t = Instant::now();
        let r = uma_volta(&app).await;
        nucleo::diario::rodou("Perguntar ao banco dos Pix", 60, r.is_ok(), t.elapsed());
        if let Err(e) = &r {
            tracing::warn!(erro = %e, "a fila das perguntas ao banco não abriu");
        }
        let cheio = r.is_ok_and(|n| n >= JUNTOS);
        tokio::select! {
            () = tokio::time::sleep(if cheio { Duration::from_millis(50) } else { PAUSA }) => {}
            r = parou.changed() => if r.is_err() { break },
        }
    }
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

/// `GET /pix/conferir`: o que o banco contou e não bateu com a conta. `parou` é o que o banco disse, se ele não responde.
pub async fn estranhos(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Estranho> = sqlx::query_as(
        "select x.id, x.lancamento_id, x.valor, l.valor as era, l.dia, x.entrou_em, x.porque, l.descricao, x.versao, \
           case when p.id is not null then jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) end as paciente \
         from pix_entrou x join lancamentos l on l.id = x.lancamento_id left join pacientes p on p.id = l.paciente_id \
         where x.situacao = 'conferir' and x.visto_em is null order by x.entrou_em desc limit 100",
    )
    .fetch_all(&mut *tx)
    .await?;
    let banco: Option<(Option<String>, Option<Hora>)> = sqlx::query_as(
        "select case when falhas > 0 then erro end, certificado_ate from pix_banco where ligada",
    )
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let (parou, certificado_ate) = banco.unwrap_or_default();
    Ok(Json(json!({ "itens": itens, "parou": parou, "certificado_ate": certificado_ate })))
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
                 where clinica_id = $1 and id = $3 and versao = $4 and situacao = 'conferir' and visto_em is null \
                 returning id, versao, jsonb_build_object('valor', valor, 'porque', porque) as detalhe)",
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
        for t in ["***", "+1", "pedido-12", &"z".repeat(26), &"z".repeat(25), ""] {
            assert_eq!(da_marca(t), None, "{t}");
        }
    }

    #[test]
    fn so_fecha_sozinho_o_que_bate_inteiro() {
        let c = |situacao: &str, forma: Option<&str>, tem| Conta {
            tipo: "entrada".into(),
            situacao: situacao.into(),
            forma: forma.map(str::to_owned),
            valor: 40_000,
            desconto: 0,
            tem,
        };
        let e = |valor, devolvido| Entrou {
            numero: "E1".into(),
            marca: "x".into(),
            valor,
            quando: OffsetDateTime::UNIX_EPOCH,
            devolvido,
        };
        assert_eq!(decide(&c("previsto", None, false), &e(40_000, false)), Fim::Baixa);
        assert_eq!(decide(&c("previsto", None, false), &e(39_999, false)), Fim::Confere("valor"));
        assert_eq!(decide(&c("previsto", None, false), &e(40_000, true)), Fim::Confere("devolvido"));
        assert_eq!(decide(&c("confirmado", Some("pix"), false), &e(40_000, false)), Fim::JaEstava);
        assert_eq!(decide(&c("confirmado", Some("pix"), true), &e(40_000, false)), Fim::Confere("ja_paga"));
        assert_eq!(
            decide(&c("confirmado", Some("dinheiro"), false), &e(40_000, false)),
            Fim::Confere("ja_paga")
        );
        assert_eq!(decide(&c("cancelado", None, false), &e(40_000, false)), Fim::Confere("cancelada"));
    }
}
