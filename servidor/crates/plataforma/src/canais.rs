//! Para onde o alerta sai: um canal do Slack, do Discord ou qualquer endereço que receba JSON. O aviso diz o que foi e
//! aponta para o painel. Nunca leva nome de clínica. Quem confere o endereço é `nucleo::saida`.

use std::time::Duration;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    saida::{self, Falha, Method, Pedido, acha, header, le_endereco, solto},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::{historia, medido},
    quem::{Opera, Quem},
};

const PRAZO: Duration = Duration::from_secs(6);

/// Um aviso na hora de sair, com o que se sabe do incidente agora.
#[derive(sqlx::FromRow)]
struct Aviso {
    envio: Uuid,
    canal: Uuid,
    que: String,
    id: Uuid,
    regra: String,
    nivel: String,
    titulo: String,
    texto: String,
    minutos: i64,
    visto: bool,
}

#[derive(sqlx::FromRow)]
struct Canal {
    id: Uuid,
    tipo: String,
    segredo: Vec<u8>,
}

fn assunto(id: Uuid) -> String {
    format!("canal/{id}")
}

/// 1 minuto, 45 minutos, 3 horas, 2 dias.
fn ha(minutos: i64) -> String {
    use crate::saude::plural;
    let (n, um, muitos) = match minutos.max(1) {
        m @ ..120 => (m, "minuto", "minutos"),
        m @ 120..2880 => (m / 60, "hora", "horas"),
        m => (m / 1440, "dia", "dias"),
    };
    format!("{n} {}", plural(n, um, muitos))
}

fn corpo(tipo: &str, a: &Aviso, base: &str) -> Value {
    let painel = format!("https://painel.{base}/plataforma/#alertas/{}", a.id);
    let fechou = a.que == "fechou";
    let texto = if fechou {
        format!("Resolvido, depois de {}: {}\n{painel}", ha(a.minutos), a.titulo)
    } else {
        let como = match (a.que.as_str(), a.visto, a.nivel.as_str()) {
            ("lembra", true, _) => format!("Continua, há {}", ha(a.minutos)),
            ("lembra", false, _) => format!("Continua, há {}, e ninguém disse que viu", ha(a.minutos)),
            (_, _, "mal") => "Precisa de alguém agora".into(),
            _ => "Para olhar hoje".into(),
        };
        format!("{como}: {}\n{}\n{painel}", a.titulo, a.texto)
    };
    match tipo {
        "slack" => json!({ "text": texto }),
        "discord" => json!({ "content": texto, "allowed_mentions": { "parse": [] } }),
        _ => json!({ "text": texto, "titulo": a.titulo, "texto": a.texto, "nivel": a.nivel, "regra": a.regra,
            "situacao": if fechou { "resolvido" } else { "aberto" }, "lembrete": a.que == "lembra", "incidente": a.id, "painel": painel }),
    }
}

async fn fala(casa: &Casa, c: &Canal, corpo: &Value) -> Result<(), String> {
    let endereco = casa
        .app
        .cofre()
        .and_then(|k| k.abre(&assunto(c.id), &c.segredo))
        .map_err(|_| "o endereço não abriu")?;
    let endereco = String::from_utf8(endereco).map_err(|_| "o endereço não abriu")?;
    let u = le_endereco(&endereco, solto(&casa.app)).map_err(|_| "o endereço não serve")?;
    let json = header::HeaderValue::from_static("application/json");
    let p = Pedido {
        metodo: Method::POST,
        cabecalhos: header::HeaderMap::from_iter([(header::CONTENT_TYPE, json)]),
        corpo: corpo.to_string().into_bytes(),
        prazo: PRAZO,
        le: 0,
    };
    match saida::manda(&casa.app, u, p).await {
        Ok(r) if r.certo() => Ok(()),
        Ok(r) => Err(format!("o canal respondeu {}", r.status)),
        Err(Falha::Endereco(e)) => Err(e.into()),
        Err(Falha::Montagem) => Err("o servidor não montou o pedido".into()),
        Err(Falha::Demorou) => Err("o canal não respondeu a tempo".into()),
        Err(Falha::Caiu) => Err("não deu para falar com o canal".into()),
    }
}

async fn anota(casa: &Casa, id: Uuid, r: &Result<(), String>) -> Resposta<()> {
    sqlx::query(
        "update plataforma_canais set ultimo_em = now(), ultimo_erro = left($2, 200), \
           falhas = case when $2 is null then 0 else falhas + 1 end where id = $1",
    )
    .bind(id)
    .bind(r.as_ref().err())
    .execute(&casa.banco)
    .await?;
    Ok(())
}

/// Põe na fila de cada canal o que ele pediu para receber, na mesma transação que marcou o incidente como avisado: se ela
/// não fechar, ninguém foi avisado, e se fechar, o aviso existe até chegar.
pub async fn enfileira(tx: &mut Tx, que: &str, incidentes: &[Uuid]) -> Resposta<()> {
    if incidentes.is_empty() {
        return Ok(());
    }
    // Acabou: o que ainda não tinha saído sobre ele não interessa mais, e o de agora conta a história inteira.
    sqlx::query(
        "delete from plataforma_envios where incidente_id = any($1) and ($2 = 'fechou') <> (que = 'fechou')",
    )
    .bind(incidentes)
    .bind(que)
    .execute(&mut **tx)
    .await?;
    // Muita coisa de uma vez vira ruído: as mais graves contam, e o painel tem todas. Lembrar do que nem chegou seria dizer
    // a mesma coisa duas vezes.
    sqlx::query(
        "insert into plataforma_envios (canal_id, incidente_id, que, vale_ate) \
         select c.id, i.id, $2, now() + case $2 when 'lembra' then interval '2 hours' else interval '1 day' end \
         from plataforma_canais c cross join lateral (select i.id from plataforma_incidentes i \
           where i.id = any($1) and (c.nivel = 'olhar' or i.nivel = 'mal') order by i.nivel, i.id limit 5) i where c.ativo \
           and ($2 <> 'lembra' or not exists (select from plataforma_envios e where e.canal_id = c.id and e.incidente_id = i.id)) \
         on conflict (canal_id, incidente_id, que) do update set tentativas = 0, proxima_em = now(), vale_ate = excluded.vale_ate",
    )
    .bind(incidentes)
    .bind(que)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// O que está na hora, a cada minuto. Um canal que não responde não atrasa os outros nem derruba quem chamou, e o que era
/// dele fica para depois: um minuto, dois, quatro, até de meia em meia hora.
pub async fn entrega(casa: &Casa) -> Resposta<()> {
    sqlx::query("delete from plataforma_envios where vale_ate < now()").execute(&casa.banco).await?;
    // Quem pega empurra a hora: se este servidor morrer no meio, outro tenta daqui a pouco. Fechou e reabriu antes de
    // sair: o que não é mais verdade espera, e vence.
    let vez: Vec<Aviso> = sqlx::query_as(
        "with v as (update plataforma_envios set tentativas = tentativas + 1, \
             proxima_em = now() + least(interval '1 minute' * 2 ^ least(tentativas, 5), interval '30 minutes') \
           where id in (select e.id from plataforma_envios e join plataforma_canais c on c.id = e.canal_id and c.ativo \
             where e.proxima_em <= now() order by e.proxima_em limit 50 for update of e skip locked) \
           returning id, canal_id, incidente_id, que) \
         select v.id as envio, v.canal_id as canal, v.que, i.id, i.regra, i.nivel, i.titulo, i.texto, i.viu_em is not null as visto, \
           (extract(epoch from coalesce(i.fechou_em, now()) - i.abriu_em) / 60)::bigint as minutos \
         from v join plataforma_incidentes i on i.id = v.incidente_id and (v.que = 'fechou') = (i.fechou_em is not null) order by v.canal_id, i.nivel, i.id",
    )
    .fetch_all(&casa.banco)
    .await?;
    if vez.is_empty() {
        return Ok(());
    }
    let canais: Vec<Canal> =
        sqlx::query_as("select id, tipo, segredo from plataforma_canais where ativo order by id")
            .fetch_all(&casa.banco)
            .await?;
    let base = &casa.app.config.dominio_base;
    for c in &canais {
        for a in vez.iter().filter(|a| a.canal == c.id) {
            let r = fala(casa, c, &corpo(&c.tipo, a, base)).await;
            anota(casa, c.id, &r).await?;
            if r.is_err() {
                break;
            }
            sqlx::query("delete from plataforma_envios where id = $1")
                .bind(a.envio)
                .execute(&casa.banco)
                .await?;
        }
    }
    Ok(())
}

pub async fn lista(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let l: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select id, nome, tipo, dica, nivel, ativo, ultimo_em, ultimo_erro, versao \
           from plataforma_canais order by nome) x",
    )
    .fetch_one(&casa.banco)
    .await?;
    Ok(Json(json!({ "itens": l })))
}

#[derive(Deserialize)]
pub struct Novo {
    nome: String,
    tipo: String,
    endereco: String,
    nivel: String,
}

fn confere_nivel(n: &str) -> Resposta<()> {
    if matches!(n, "mal" | "olhar") {
        Ok(())
    } else {
        Err(Erro::invalido("nivel_desconhecido", "Escolha o que o canal recebe."))
    }
}

pub async fn cria(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let nome = medido(&n.nome, 2, 60, "Nome")?;
    confere_nivel(&n.nivel)?;
    if !matches!(n.tipo.as_str(), "slack" | "discord" | "outro") {
        return Err(Erro::invalido("tipo_desconhecido", "Escolha o tipo do canal."));
    }
    let u = le_endereco(&n.endereco, solto(&casa.app))?;
    acha(&u, solto(&casa.app), PRAZO)
        .await
        .map_err(|e| Erro::invalido("endereco_invalido", format!("Não serve: {e}.")))?;
    let texto = u.as_str();
    let fim: String = texto.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    let dica: String =
        format!("{}, termina em {fim}", u.host_str().unwrap_or_default()).chars().take(120).collect();
    let id = novo_id();
    let mut tx = casa.tx().await?;
    sqlx::query("insert into plataforma_canais (id, nome, tipo, segredo, dica, nivel) values ($1, $2, $3, $4, $5, $6)")
        .bind(id)
        .bind(&nome)
        .bind(&n.tipo)
        .bind(casa.app.cofre()?.fecha(&assunto(id), texto.as_bytes())?)
        .bind(&dica)
        .bind(&n.nivel)
        .execute(&mut *tx)
        .await?;
    historia(&mut tx, &q, "pos_canal", None, json!({ "nome": nome })).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

#[derive(Deserialize)]
pub struct Muda {
    versao: i32,
    ativo: Option<bool>,
    nivel: Option<String>,
}

pub async fn muda(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Muda>,
) -> Resposta<StatusCode> {
    if let Some(n) = &m.nivel {
        confere_nivel(n)?;
    }
    let mut tx = casa.tx().await?;
    let nome: Option<String> = sqlx::query_scalar(
        "update plataforma_canais set ativo = coalesce($3, ativo), nivel = coalesce($4, nivel), versao = versao + 1 \
         where id = $1 and versao = $2 returning nome",
    )
    .bind(id)
    .bind(m.versao)
    .bind(m.ativo)
    .bind(&m.nivel)
    .fetch_optional(&mut *tx)
    .await?;
    let nome = nome.ok_or(Erro::VersaoAntiga)?;
    historia(&mut tx, &q, "mudou_canal", None, json!({ "nome": nome, "ativo": m.ativo, "nivel": m.nivel }))
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn tira(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    let mut tx = casa.tx().await?;
    let nome: Option<String> =
        sqlx::query_scalar("delete from plataforma_canais where id = $1 returning nome")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    historia(&mut tx, &q, "tirou_canal", None, json!({ "nome": nome.ok_or(Erro::NaoEncontrado)? })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Manda um aviso de mentira, para saber se chega antes de precisar.
pub async fn prova(
    State(casa): State<Casa>,
    Opera(_q): Opera,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    let c: Canal = sqlx::query_as("select id, tipo, segredo from plataforma_canais where id = $1")
        .bind(id)
        .fetch_optional(&casa.banco)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let texto = "Este é um teste do painel da Silvea. Se você está lendo, os alertas chegam aqui.";
    let v = match c.tipo.as_str() {
        "discord" => json!({ "content": texto }),
        _ => json!({ "text": texto }),
    };
    let r = fala(&casa, &c, &v).await;
    anota(&casa, id, &r).await?;
    Ok(Json(json!({ "chegou": r.is_ok(), "erro": r.err() })))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn o_aviso_diz_o_que_foi_e_aponta_o_painel() {
        let a = Aviso {
            envio: novo_id(),
            canal: novo_id(),
            que: "abriu".into(),
            id: novo_id(),
            regra: "falhas".into(),
            nivel: "mal".into(),
            titulo: "Muitos pedidos falhando".into(),
            texto: "9 de 100.".into(),
            minutos: 0,
            visto: false,
        };
        let diz = |a: &Aviso| corpo("slack", a, "silvea.exemplo")["text"].as_str().unwrap().to_owned();
        let t = diz(&a);
        assert!(
            t.starts_with("Precisa de alguém agora: Muitos")
                && t.contains("https://painel.silvea.exemplo/plataforma/#alertas/"),
            "{t}"
        );
        let a = Aviso { que: "lembra".into(), minutos: 150, ..a };
        assert!(diz(&a).starts_with("Continua, há 2 horas, e ninguém disse que viu: Muitos"));
        assert!(diz(&Aviso { visto: true, ..a }).starts_with("Continua, há 2 horas: Muitos"));
    }

    #[test]
    fn o_resolvido_diz_quanto_durou() {
        assert_eq!(
            [1, 119, 120, 2879, 4320].map(ha),
            ["1 minuto", "119 minutos", "2 horas", "47 horas", "3 dias"]
        );
    }
}
