//! A entrega dos avisos: assina, manda, espera dez segundos e conta o que houve. Nenhuma transação fica aberta enquanto
//! o outro lado pensa. A assinatura segue o Standard Webhooks (github.com/standard-webhooks).

use std::time::{Duration, Instant};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use hmac::{Hmac, KeyInit as _, Mac as _};
use nucleo::{
    App, Erro, Resposta, auditoria,
    saida::{self, Falha, Method, Pedido, Url, Veio, header},
};
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::FromRow;
use time::OffsetDateTime;
use tokio::{sync::watch, task::JoinSet};
use uuid::Uuid;

use crate::{
    avisos::{Fechado, PREFIXO},
    chega,
    comum::{Hora, MODULO, ligado},
    whatsapp,
};

pub const PRAZO: Duration = Duration::from_secs(10);
const PAUSA: Duration = Duration::from_secs(2);
/// Quantos pedidos para fora este servidor faz ao mesmo tempo.
const JUNTOS: usize = 32;
/// Quanto esperar depois de cada falha, em segundos. Acabou a lista, a entrega acabou.
const ESPERAS: [i64; 7] = [5, 5 * 60, 30 * 60, 2 * 3600, 5 * 3600, 10 * 3600, 24 * 3600];

/// `webhook-signature` de um segredo. Nada quando o segredo não é dos nossos.
#[must_use]
pub fn assina(segredo: &str, id: &str, hora: i64, corpo: &str) -> Option<String> {
    let chave = STANDARD.decode(segredo.strip_prefix(PREFIXO)?).ok()?;
    let mut m = Hmac::<Sha256>::new_from_slice(&chave).ok()?;
    m.update(format!("{id}.{hora}.").as_bytes());
    m.update(corpo.as_bytes());
    Some(format!("v1,{}", STANDARD.encode(m.finalize().into_bytes())))
}

/// O id é o mesmo em toda tentativa e a hora é a de agora: quem recebe descarta a repetida e recusa a velha.
pub async fn posta(app: &App, u: Url, segredos: &[String], id: Uuid, corpo: String) -> Result<Veio, Falha> {
    let hora = OffsetDateTime::now_utc().unix_timestamp();
    let id = id.to_string();
    let assinaturas: Vec<String> = segredos.iter().filter_map(|s| assina(s, &id, hora, &corpo)).collect();
    let mut h = header::HeaderMap::new();
    let mut poe = |nome: &'static str, v: &str| {
        if let Ok(v) = header::HeaderValue::from_str(v) {
            h.insert(nome, v);
        }
    };
    poe("content-type", "application/json; charset=utf-8");
    poe("user-agent", "Silvea-Avisos/1");
    poe("webhook-id", &id);
    poe("webhook-timestamp", &hora.to_string());
    poe("webhook-signature", &assinaturas.join(" "));
    if assinaturas.is_empty() {
        return Err(Falha::Montagem);
    }
    saida::manda(
        app,
        u,
        Pedido { metodo: Method::POST, cabecalhos: h, corpo: corpo.into_bytes(), prazo: PRAZO, le: 0 },
    )
    .await
}

/// O resultado em palavras. O corpo da resposta não entra: pode trazer qualquer coisa.
pub fn que_foi(r: &Result<Veio, Falha>) -> (bool, Option<i16>, Option<i32>, Option<String>) {
    match r {
        Ok(v) => {
            let erro = match v.status {
                200..=299 => None,
                300..=399 => Some(format!("Respondeu {}, que é um desvio. Use o endereço final.", v.status)),
                401 | 403 => Some(format!("Respondeu {}: o outro lado recusou a entrada.", v.status)),
                404 => Some("Respondeu 404: o endereço não existe lá.".into()),
                410 => Some("Respondeu 410: o outro lado não quer mais receber.".into()),
                n => Some(format!("Respondeu {n}.")),
            };
            (v.certo(), i16::try_from(v.status).ok(), i32::try_from(v.ms).ok(), erro)
        }
        Err(Falha::Endereco(m)) => (false, None, None, Some(format!("Não saiu: {m}."))),
        Err(Falha::Demorou) => (false, None, None, Some("Não respondeu em 10 segundos.".into())),
        Err(Falha::Caiu) => (false, None, None, Some("A conexão caiu antes da resposta.".into())),
        Err(Falha::Montagem) => (false, None, None, Some("O aviso não pôde ser montado.".into())),
    }
}

#[derive(FromRow)]
struct Entrega {
    aviso_id: Uuid,
    tipo: String,
    dados: Value,
    aconteceu_em: Hora,
    tentativa: i16,
    ativo: bool,
    contato: Option<Value>,
    #[sqlx(flatten)]
    fechado: Fechado,
}

pub(crate) enum Vez {
    Entrega(Uuid, Uuid),
    Mensagem(Uuid, Uuid),
    Chegou(Uuid, String, String),
}

/// O que está na hora, de todas as clínicas. Cada servidor leva o que o outro não pegou.
async fn pega(app: &App, cabem: usize) -> Resposta<Vec<Vez>> {
    let n = i32::try_from(cabem).unwrap_or(1);
    let mut vez: Vec<Vez> =
        sqlx::query_as::<_, (Uuid, Uuid)>("select clinica, entrega from entregas_para_mandar($1)")
            .bind(n)
            .fetch_all(&app.banco)
            .await?
            .into_iter()
            .map(|(c, e)| Vez::Entrega(c, e))
            .collect();
    let poucos = (n / 2).max(1);
    vez.extend(
        sqlx::query_as::<_, (Uuid, Uuid)>("select clinica, mensagem from mensagens_para_mandar($1)")
            .bind(poucos)
            .fetch_all(&app.banco)
            .await?
            .into_iter()
            .map(|(c, m)| Vez::Mensagem(c, m)),
    );
    vez.extend(
        sqlx::query_as::<_, (Uuid, String, String)>(
            "select clinica, ligacao, evento from chegou_para_tratar($1)",
        )
        .bind(poucos)
        .fetch_all(&app.banco)
        .await?
        .into_iter()
        .map(|(c, l, e)| Vez::Chegou(c, l, e)),
    );
    Ok(vez)
}

async fn faz(app: App, v: Vez) {
    let r = match &v {
        Vez::Entrega(c, e) => entrega(&app, *c, *e).await,
        Vez::Mensagem(c, m) => whatsapp::manda(&app, *c, *m).await,
        Vez::Chegou(c, l, e) => chega::trata(&app, *c, l, e).await,
    };
    if let Err(e) = r {
        tracing::warn!(erro = %e, "uma ligação não andou");
    }
}

/// Uma volta inteira: pega o que está na hora e espera acabar. Devolve quantos foram.
pub async fn uma_volta(app: &App) -> Resposta<usize> {
    let vez = pega(app, JUNTOS).await?;
    let n = vez.len();
    let mut juntos = JoinSet::new();
    for v in vez {
        juntos.spawn(faz(app.clone(), v));
    }
    while juntos.join_next().await.is_some() {}
    Ok(n)
}

/// Roda enquanto o servidor estiver no ar. `parou` virou verdade: não pega mais nada e termina o que começou. O que for
/// cortado no meio volta para a fila sozinho, quando o prazo de quem pegou vence.
pub async fn trabalha(app: App, mut parou: watch::Receiver<bool>) {
    let mut juntos: JoinSet<()> = JoinSet::new();
    let mut limpou = Instant::now();
    while !*parou.borrow() {
        let cabem = JUNTOS - juntos.len();
        let t = Instant::now();
        let mut pegou = 0;
        if cabem > 0 {
            let r = pega(&app, cabem).await;
            nucleo::diario::rodou("Entregar os avisos", 30, r.is_ok(), t.elapsed());
            match r {
                Ok(vez) => {
                    pegou = vez.len();
                    for v in vez {
                        juntos.spawn(faz(app.clone(), v));
                    }
                }
                Err(e) => tracing::warn!(erro = %e, "a fila dos avisos não abriu"),
            }
        }
        if limpou.elapsed() > Duration::from_secs(600) {
            limpou = Instant::now();
            if let Err(e) = sqlx::query("select limpa_ligacoes()").execute(&app.banco).await {
                tracing::warn!(erro = %Erro::from(e), "o registro das ligações não foi limpo");
            }
        }
        // Veio cheio: há mais esperando, e a vaga abre quando um acabar.
        let cheio = pegou > 0 && juntos.len() >= JUNTOS;
        tokio::select! {
            () = tokio::time::sleep(if pegou > 0 && !cheio { Duration::from_millis(50) } else { PAUSA }) => {}
            Some(_) = juntos.join_next(), if cheio => {}
            r = parou.changed() => if r.is_err() { break },
        }
        while juntos.try_join_next().is_some() {}
    }
    while juntos.join_next().await.is_some() {}
}

async fn entrega(app: &App, clinica: Uuid, id: Uuid) -> Resposta<()> {
    // Antes da transação, como em `whatsapp::manda`.
    let ligadas = ligado(app, clinica, MODULO).await?;
    let mut tx = app.tx_da_clinica(clinica).await?;
    // `offset 0` tira o paciente do aviso antes de procurar. Sem ele, cada entrega lê a lista de pacientes inteira.
    let e: Option<Entrega> = sqlx::query_as(
        "select e.aviso_id, e.tipo, e.dados, e.aconteceu_em, e.tentativa, a.ativo, a.endereco, a.segredo, \
                case when a.antigo_ate > now() then a.segredo_antigo end as segredo_antigo, \
                case when a.leva_contato then coalesce( \
                  (select jsonb_build_object('nome', coalesce(p.nome_social, p.nome), 'telefone', p.telefone) \
                     from (select (e.dados ->> 'paciente_id')::uuid as id offset 0) q join pacientes p on p.id = q.id), \
                  (select jsonb_build_object('nome', c.nome, 'telefone', c.telefone) from contatos c where c.id = (e.dados ->> 'contato_id')::uuid)) end as contato \
         from ligacoes_entregas e join ligacoes_avisos a on a.clinica_id = e.clinica_id and a.id = e.aviso_id \
         where e.id = $1 and e.situacao = 'mandando'",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(mut e) = e else { return Ok(()) };
    if !e.ativo || !ligadas {
        sqlx::query("update ligacoes_entregas set situacao = 'retirada', erro = 'O aviso foi desligado antes de sair.', proxima_em = null, mandando_ate = null, terminou_em = now() where id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(());
    }
    tx.commit().await?;
    if let Some(c) = e.contato.take() {
        e.dados["contato"] = c;
    }
    let corpo = json!({ "type": e.tipo, "timestamp": e.aconteceu_em, "data": e.dados }).to_string();
    let r = match app.cofre().and_then(|c| e.fechado.abre(c, clinica, e.aviso_id, saida::solto(app))) {
        Ok(a) => posta(app, a.endereco, &a.segredos, id, corpo).await,
        // Sem a chave do cofre não há segredo nem endereço: espera como qualquer falha, e a tela diz.
        Err(_) => Err(Falha::Montagem),
    };
    guarda(app, clinica, id, &e, &r).await
}

/// Um décimo para mais ou para menos: cem entregas que caíram juntas não voltam juntas.
fn com_folga(s: i64) -> i64 {
    let mut b = [0u8; 1];
    let _ = getrandom::fill(&mut b);
    s * (90 + i64::from(b[0]) * 20 / 255) / 100
}

async fn guarda(app: &App, clinica: Uuid, id: Uuid, e: &Entrega, r: &Result<Veio, Falha>) -> Resposta<()> {
    let (certa, status, ms, erro) = que_foi(r);
    let nao_quer = status == Some(410);
    // Pediu mais tempo, damos mais tempo. Menos do que a nossa conta, não.
    let pediu = r.as_ref().ok().and_then(|v| v.espera_s).map_or(0, |s| i64::from(s).min(24 * 3600));
    let proxima = if certa || nao_quer {
        None
    } else {
        usize::try_from(e.tentativa - 1).ok().and_then(|i| ESPERAS.get(i)).map(|s| com_folga(*s).max(pediu))
    };
    let situacao = match (certa, proxima) {
        (true, _) => "certa",
        (_, Some(_)) => "espera",
        _ => "errada",
    };
    let mut tx = app.tx_da_clinica(clinica).await?;
    // Só quem ainda tem a vez: se o prazo venceu e outro pegou, vale o que o outro contar.
    let minha = sqlx::query(
        "with e as (update ligacoes_entregas set situacao = $2, status = $4, ms = $5, erro = left($6, 200), mandando_ate = null, \
                       proxima_em = now() + make_interval(secs => $7), terminou_em = case when $2 <> 'espera' then now() end \
                    where id = $1 and situacao = 'mandando' and tentativa = $3 returning 1) \
         select conta_ligacao('avisos', $2 = 'certa', $6) from e",
    )
    .bind(id)
    .bind(situacao)
    .bind(e.tentativa)
    .bind(status)
    .bind(ms)
    .bind(&erro)
    .bind(proxima.map(|s| s as f64))
    .fetch_optional(&mut *tx)
    .await?
    .is_some();
    if minha {
        let cansou: Option<bool> = sqlx::query_scalar(
            "update ligacoes_avisos set falhando_desde = case when $2 then null else coalesce(falhando_desde, now()) end \
             where id = $1 and ativo and ($2 = (falhando_desde is not null) or not $2) \
             returning coalesce(falhando_desde < now() - interval '5 days', false)",
        )
        .bind(e.aviso_id)
        .bind(certa)
        .fetch_optional(&mut *tx)
        .await?;
        let porque = match (nao_quer, cansou) {
            (true, _) => Some("O outro lado respondeu que não quer mais receber."),
            (_, Some(true)) => Some("Cinco dias seguidos sem uma entrega que desse certo."),
            _ => None,
        };
        if let Some(p) = porque {
            desliga(&mut tx, clinica, e.aviso_id, p).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Desliga e deixa uma tarefa para a gerência: aviso que para calado é pior do que aviso que nunca existiu.
async fn desliga(tx: &mut nucleo::banco::Tx, clinica: Uuid, aviso: Uuid, porque: &str) -> Resposta<()> {
    let nome: Option<String> = sqlx::query_scalar(
        "with a as (update ligacoes_avisos set ativo = false, desligado_porque = $2, versao = versao + 1 where id = $1 and ativo returning clinica_id, id, nome, criado_por), \
              e as (update ligacoes_entregas x set situacao = 'errada', erro = 'O aviso foi desligado.', proxima_em = null, terminou_em = now() \
                    from a where x.aviso_id = a.id and x.situacao = 'espera'), \
              t as (insert into tarefas (clinica_id, id, texto, de, para_cargo, prazo) \
                    select a.clinica_id, $3, 'O aviso ' || a.nome || ' foi desligado. ' || $2 || ' Veja em Ligações.', a.criado_por, 'Gerencia', now() + interval '1 day' from a returning id, versao), \
              v as (select avisa('tarefa', t.id, t.versao) from t) \
         select nome from a, v",
    )
    .bind(aviso)
    .bind(porque)
    .bind(nucleo::novo_id())
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(nome) = nome {
        auditoria::registra_de(
            tx,
            clinica,
            None,
            "desligou_sozinho",
            "aviso_fora",
            Some(aviso),
            Some(json!({ "nome": nome, "porque": porque })),
        )
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    /// O exemplo publicado na especificação e nas bibliotecas de referência do Standard Webhooks.
    #[test]
    fn assina_como_a_especificacao() {
        let s = assina(
            "whsec_C2FVsBQIhrscChlQIMV+b5sSYspob7oD",
            "msg_27UH4WbU6Z5A5EzD8u03UvzRbpk",
            1_649_367_553,
            r#"{"email":"test@example.com","username":"test_user"}"#,
        );
        assert_eq!(s.as_deref(), Some("v1,tZ1I4/hDygAJgO5TYxiSd6Sd0kDW6hPenDe+bTa3Kkw="));
        assert_eq!(assina("sem-prefixo", "a", 1, "{}"), None);
    }

    #[test]
    fn a_espera_cresce_e_nunca_volta_junto() {
        for s in ESPERAS {
            assert!((s * 9 / 10..=s * 11 / 10).contains(&com_folga(s)), "{s}");
        }
    }
}
