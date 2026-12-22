//! A saúde da casa inteira. Cada servidor escreve o próprio minuto no banco, então o painel mostra todos, seja qual
//! for o que respondeu. Nada aqui sabe o que foi pedido nem por quem: são contas.

use std::{
    env,
    time::{Duration, Instant},
};

use axum::{Json, extract::State};
use nucleo::{App, Resposta, medidas::Minuto};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::{Casa, banco, quem::Quem};

const BATIDA: Duration = Duration::from_secs(60);
/// Sem notícia de um servidor por este tempo, ele não está bem.
const SILENCIO_MIN: i64 = 3;

/// Quem sou eu e que versão é esta. A versão vem da etiqueta da imagem: `ghcr.io/x/silvea:abc123` é `abc123`.
fn nome() -> String {
    env::var("SILVEA_SERVIDOR").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "servidor".into())
}
fn versao() -> String {
    let v = env::var("SILVEA_VERSAO").unwrap_or_default();
    let v = v.rsplit_once(':').map_or(v.as_str(), |(_, v)| v);
    if v.is_empty() { "desenvolvimento".into() } else { v.chars().take(40).collect() }
}

/// Corre enquanto o servidor viver.
pub async fn bate_sempre(app: App) {
    let casa = Casa { banco: banco(&app), app };
    let mut recusas = casa.app.limites.recusas();
    let mut relogio = tokio::time::interval(BATIDA);
    let mut n = 0u32;
    loop {
        relogio.tick().await;
        let m = casa.app.medidas.tira();
        let agora = casa.app.limites.recusas();
        if let Err(e) = bate(&casa, &m, agora - recusas).await {
            tracing::warn!(erro = %e, "não deu para anotar a saúde deste minuto");
        }
        recusas = agora;
        if n.is_multiple_of(60)
            && let Err(e) = limpa(&casa).await
        {
            tracing::warn!(erro = %e, "não deu para limpar as medidas antigas");
        }
        n = n.wrapping_add(1);
    }
}

/// O que foi contado até agora, já. Ao parar, para o último minuto não se perder.
pub async fn bate_ja(app: &App) -> Resposta<()> {
    bate(&Casa { banco: banco(app), app: app.clone() }, &app.medidas.tira(), 0).await
}

fn conta(n: impl TryInto<i32>) -> i32 {
    n.try_into().unwrap_or(i32::MAX)
}

async fn bate(casa: &Casa, m: &Minuto, recusas: u64) -> Resposta<()> {
    let app = &casa.app;
    let t = Instant::now();
    // No grupo de quem atende: se ele estiver sem conexão livre, é isso que as pessoas estão sentindo.
    sqlx::query("select 1").execute(&app.banco).await?;
    let banco_ms = conta(t.elapsed().as_millis());
    let mut tx = casa.tx().await?;
    sqlx::query(
        "insert into plataforma_pulsos as p (servidor, minuto, versao, pedidos, falhas, recusas, lentos, p95_ms, \
           banco_ms, telas, vagas_livres, conexoes, conexoes_livres, memoria_mb) \
         values ($1, date_trunc('minute', now()), $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) \
         on conflict (minuto, servidor) do update set versao = excluded.versao, pedidos = p.pedidos + excluded.pedidos, \
           falhas = p.falhas + excluded.falhas, recusas = p.recusas + excluded.recusas, \
           lentos = p.lentos + excluded.lentos, p95_ms = greatest(p.p95_ms, excluded.p95_ms), \
           banco_ms = greatest(p.banco_ms, excluded.banco_ms), telas = excluded.telas, \
           vagas_livres = excluded.vagas_livres, conexoes = excluded.conexoes, \
           conexoes_livres = excluded.conexoes_livres, memoria_mb = excluded.memoria_mb",
    )
    .bind(nome())
    .bind(versao())
    .bind(conta(m.pedidos))
    .bind(conta(m.falhas))
    .bind(conta(recusas))
    .bind(conta(m.lentos))
    .bind(conta(m.p95()))
    .bind(banco_ms)
    .bind(conta(app.eventos.telas()))
    .bind(conta(app.limites.livres()))
    .bind(conta(app.banco.size()))
    .bind(conta(app.banco.num_idle()))
    .bind(memoria_mb().await)
    .execute(&mut *tx)
    .await?;
    // Sempre na mesma ordem: dois servidores escrevendo juntos não se travam.
    let mut rotas: Vec<(&String, i32)> = m.rotas.iter().map(|(r, n)| (r, conta(*n))).collect();
    rotas.sort();
    sqlx::query(
        "insert into plataforma_falhas as f (hora, rota, quantas) \
         select date_trunc('hour', now()), left(r, 200), n from unnest($1::text[], $2::int[]) x(r, n) \
         on conflict (hora, rota) do update set quantas = f.quantas + excluded.quantas, ultima = now()",
    )
    .bind(rotas.iter().map(|r| r.0.as_str()).collect::<Vec<_>>())
    .bind(rotas.iter().map(|r| r.1).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;
    let mut casas: Vec<(Uuid, i32, i32)> =
        m.clinicas.iter().map(|(c, (p, f))| (*c, conta(*p), conta(*f))).collect();
    casas.sort_unstable();
    sqlx::query(
        "insert into plataforma_uso_horas as h (clinica_id, hora, pedidos, falhas) \
         select c, date_trunc('hour', now()), p, f from unnest($1::uuid[], $2::int[], $3::int[]) x(c, p, f) \
         on conflict (clinica_id, hora) do update set pedidos = h.pedidos + excluded.pedidos, \
           falhas = h.falhas + excluded.falhas",
    )
    .bind(casas.iter().map(|c| c.0).collect::<Vec<_>>())
    .bind(casas.iter().map(|c| c.1).collect::<Vec<_>>())
    .bind(casas.iter().map(|c| c.2).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;
    let mut pessoas: Vec<(Uuid, Uuid)> = m.pessoas.iter().copied().collect();
    pessoas.sort_unstable();
    sqlx::query(
        "insert into plataforma_uso_dias (clinica_id, dia, usuario_id) \
         select c, (now() at time zone 'America/Sao_Paulo')::date, u from unnest($1::uuid[], $2::uuid[]) x(c, u) \
         on conflict do nothing",
    )
    .bind(pessoas.iter().map(|p| p.0).collect::<Vec<_>>())
    .bind(pessoas.iter().map(|p| p.1).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn limpa(casa: &Casa) -> Resposta<()> {
    let mut tx = casa.tx().await?;
    for sql in [
        "delete from plataforma_pulsos where minuto < now() - interval '8 days'",
        "delete from plataforma_falhas where hora < now() - interval '30 days'",
        "delete from plataforma_uso_horas where hora < now() - interval '60 days'",
        "delete from plataforma_uso_dias where dia < current_date - 400",
    ] {
        sqlx::query(sql).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn memoria_mb() -> Option<i32> {
    let t = tokio::fs::read_to_string("/proc/self/status").await.ok()?;
    let kb: i32 =
        t.lines().find_map(|l| l.strip_prefix("VmRSS:"))?.split_whitespace().next()?.parse().ok()?;
    Some(kb / 1024)
}

/// Um servidor, como estava no último minuto que contou.
#[derive(FromRow, Serialize)]
struct Servidor {
    servidor: String,
    versao: String,
    calado_min: i64,
    pedidos: i32,
    falhas: i32,
    recusas: i32,
    p95_ms: i32,
    banco_ms: i32,
    telas: i32,
    vagas_livres: i32,
    conexoes: i32,
    conexoes_livres: i32,
    memoria_mb: Option<i32>,
}

/// Cinco minutos de todos os servidores somados.
#[derive(FromRow, Serialize)]
struct Trecho {
    i: i32,
    pedidos: i64,
    falhas: i64,
    recusas: i64,
    p95_ms: i32,
    telas: i64,
}

#[derive(FromRow)]
struct Marca {
    nome: String,
    #[sqlx(rename = "quando")]
    em: OffsetDateTime,
    certo: bool,
    detalhe: Option<String>,
    numero: Option<i32>,
}

#[derive(FromRow)]
struct Banco {
    tamanho_mb: i64,
    abertas: i64,
    cabem: i32,
    cresceu: bool,
    parada: bool,
}

/// O que pede alguém agora. `mal` é para já; `olhar` é para hoje.
#[derive(Serialize, Debug, PartialEq, Eq)]
struct Alerta {
    nivel: &'static str,
    titulo: String,
    texto: String,
    /// O recurso que parece ter causado, quando é o caso: a tela oferece parar ali mesmo.
    recurso: Option<String>,
}

fn alerta(nivel: &'static str, titulo: impl Into<String>, texto: impl Into<String>) -> Alerta {
    Alerta { nivel, titulo: titulo.into(), texto: texto.into(), recurso: None }
}

fn dos_servidores(l: &[Servidor], ultimos: &[Trecho]) -> Vec<Alerta> {
    let mut v = vec![];
    for s in l.iter().filter(|s| s.calado_min >= SILENCIO_MIN) {
        let outros = l.iter().any(|o| o.calado_min < SILENCIO_MIN);
        v.push(alerta(
            "mal",
            format!("{} parou de dar notícia", s.servidor),
            format!(
                "Há {} minutos. {}",
                s.calado_min,
                if outros {
                    "O outro está atendendo sozinho."
                } else {
                    "Nenhum outro está respondendo por ele."
                }
            ),
        ));
    }
    if l.iter().filter(|s| s.calado_min < SILENCIO_MIN).any(|s| s.versao != l[0].versao) {
        v.push(alerta(
            "olhar",
            "Os servidores estão em versões diferentes",
            "Normal durante uma troca. Se passar de dez minutos, a troca parou no meio.",
        ));
    }
    let soma = |f: fn(&Trecho) -> i64| ultimos.iter().map(f).sum::<i64>();
    let (pedidos, falhas, recusas) = (soma(|t| t.pedidos), soma(|t| t.falhas), soma(|t| t.recusas));
    if recusas > 0 {
        v.push(alerta(
            "mal",
            "Teve gente recusada por lotação",
            format!("{recusas} pedidos nos últimos 15 minutos. Falta máquina para este movimento."),
        ));
    }
    // Uma falha solta é defeito para consertar; muitas são incêndio.
    if falhas >= 5 && falhas * 100 >= pedidos {
        v.push(alerta(
            "mal",
            "Muitos pedidos falhando",
            format!("{falhas} de {pedidos} nos últimos 15 minutos. Veja abaixo onde."),
        ));
    }
    v
}

fn das_copias(marcas: &[Marca], b: &Banco, agora: OffsetDateTime) -> Vec<Alerta> {
    let mut v = vec![];
    let idade = |n: &str| marcas.iter().find(|m| m.nome == n).map(|m| ((agora - m.em).whole_hours(), m));
    match idade("copia") {
        Some((h, _)) if h > 26 => v.push(alerta(
            "mal",
            "Sem cópia nova fora da máquina",
            format!("A última saiu há {h} horas. Toda noite deveria sair uma."),
        )),
        _ => {}
    }
    if b.parada {
        v.push(alerta(
            "mal",
            "A cópia contínua travou",
            "O que está sendo escrito agora só existe nesta máquina. Confira o depósito e a chave dele.",
        ));
    }
    match idade("prova") {
        Some((h, m)) if !m.certo => v.push(alerta(
            "mal",
            "A última cópia não voltou na prova",
            format!("Há {h} horas. Cópia que não volta não serve: rode a prova de novo."),
        )),
        Some((h, _)) if h > 8 * 24 => v.push(alerta(
            "olhar",
            "Faz mais de uma semana que ninguém prova a cópia",
            "A prova roda sozinha aos domingos. Ela pode ter parado.",
        )),
        _ => {}
    }
    match idade("vigia") {
        Some((h, _)) if h >= 1 => v.push(alerta(
            "olhar",
            "A vigia parou de olhar",
            format!("Ela olha a máquina a cada cinco minutos, e a última vez foi há {h} horas."),
        )),
        Some((_, m)) if !m.certo => {
            v.push(alerta("mal", "A vigia achou um problema", m.detalhe.clone().unwrap_or_default()));
        }
        Some((_, Marca { numero: Some(n), .. })) if *n >= 75 => {
            v.push(alerta(
                "olhar",
                format!("Disco com {n}% em uso"),
                "Em 85% a vigia passa a avisar todo dia.",
            ));
        }
        _ => {}
    }
    if b.abertas * 10 > i64::from(b.cabem) * 9 {
        v.push(alerta(
            "olhar",
            "O banco está quase sem conexão livre",
            format!("{} de {} em uso.", b.abertas, b.cabem),
        ));
    }
    v
}

/// Mudança seguida de falha: a causa mais comum de sistema que piora é o que acabou de ser liberado.
#[derive(FromRow)]
struct Suspeito {
    modulo: String,
    alcance: String,
    porcentagem: i16,
    ap: i64,
    af: i64,
    dp: i64,
    df: i64,
}

fn do_suspeito(s: &Suspeito) -> Option<Alerta> {
    let nome = nucleo::modulos::acha(&s.modulo)?.nome;
    // Três vezes mais falhas por pedido, e pelo menos dez, para um tropeço sozinho não acusar ninguém.
    let piorou = s.df >= 10 && s.df * s.ap.max(1) > 3 * s.af.max(1) * s.dp.max(1);
    piorou.then(|| Alerta {
        nivel: "mal",
        titulo: format!("As falhas subiram depois de liberar {nome}"),
        texto: format!(
            "Foi para {} e, desde então, {} de {} pedidos falharam. No dia antes, {} de {}. Pode ser coincidência.",
            if s.alcance == "todas" { "todas as clínicas".into() } else { format!("{}% das clínicas", s.porcentagem) },
            s.df,
            s.dp,
            s.af,
            s.ap
        ),
        recurso: Some(s.modulo.clone()),
    })
}

pub async fn sistema(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let agora: OffsetDateTime = sqlx::query_scalar("select now()").fetch_one(&mut *tx).await?;
    let servidores: Vec<Servidor> = sqlx::query_as(
        "select distinct on (servidor) servidor, versao, \
           (extract(epoch from now() - minuto) / 60)::bigint as calado_min, pedidos, falhas, recusas, p95_ms, banco_ms, \
           telas, vagas_livres, conexoes, conexoes_livres, memoria_mb \
         from plataforma_pulsos where minuto > now() - interval '24 hours' order by servidor, minuto desc",
    )
    .fetch_all(&mut *tx)
    .await?;
    // 288 pedaços de cinco minutos. As telas são por servidor: soma a média de cada um.
    let linha: Vec<Trecho> = sqlx::query_as(
        "with s as (select (extract(epoch from now() - minuto) / 300)::int as i, servidor, sum(pedidos) as pedidos, \
              sum(falhas) as falhas, sum(recusas) as recusas, max(p95_ms) as p95_ms, round(avg(telas)) as telas \
            from plataforma_pulsos where minuto > now() - interval '24 hours' group by 1, 2) \
         select 288 - i as i, sum(pedidos)::bigint as pedidos, sum(falhas)::bigint as falhas, sum(recusas)::bigint as recusas, \
           max(p95_ms) as p95_ms, sum(telas)::bigint as telas from s where i < 288 group by i order by 1",
    )
    .fetch_all(&mut *tx)
    .await?;
    let marcas: Vec<Marca> =
        sqlx::query_as("select nome, quando, certo, detalhe, numero from plataforma_marcas")
            .fetch_all(&mut *tx)
            .await?;
    let b: Banco = sqlx::query_as(
        "select pg_database_size(current_database()) / 1048576 as tamanho_mb, \
           (select count(*) from pg_stat_activity where datname = current_database()) as abertas, \
           current_setting('max_connections')::int as cabem, \
           current_setting('archive_mode') <> 'off' as cresceu, \
           coalesce((select last_failed_time > coalesce(last_archived_time, 'epoch') \
              and last_failed_time > now() - interval '10 minutes' from pg_stat_archiver), false) as parada",
    )
    .fetch_one(&mut *tx)
    .await?;
    let falhas: Vec<(String, i64, OffsetDateTime)> = sqlx::query_as(
        "select rota, sum(quantas)::bigint, max(ultima) from plataforma_falhas \
         where hora > now() - interval '24 hours' group by rota order by 2 desc, 1 limit 12",
    )
    .fetch_all(&mut *tx)
    .await?;
    let movimento: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(x), '[]') from ( \
           select c.id, c.nome, coalesce(h.pedidos, 0) as pedidos, coalesce(h.falhas, 0) as falhas, \
             coalesce(h.agora, false) as agora, \
             (select count(*) from plataforma_uso_dias d where d.clinica_id = c.id \
                and d.dia = (now() at time zone 'America/Sao_Paulo')::date) as pessoas \
           from (select clinica_id, sum(pedidos) as pedidos, sum(falhas) as falhas, \
                   bool_or(hora >= date_trunc('hour', now())) as agora from plataforma_uso_horas \
                 where hora > now() - interval '24 hours' group by clinica_id) h \
           join clinicas c on c.id = h.clinica_id order by h.pedidos desc, c.nome limit 100) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    let fatos: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(x order by x.quando), '[]') from ( \
           (select h.quando, h.acao, u.nome as quem, c.nome as clinica, h.detalhe from plataforma_historico h \
              left join plataforma_usuarios u on u.id = h.usuario_id left join clinicas c on c.id = h.clinica_id \
              where h.quando > now() - interval '24 hours' and h.acao in ('mudou_recurso', 'mudou_recurso_da_clinica', \
                'mudou_contrato', 'criou_clinica', 'mudou_plano', 'avisou') order by h.id desc limit 40) \
           union all \
           (select min(minuto), 'subiu_versao', null, null, jsonb_build_object('versao', versao) \
              from plataforma_pulsos where minuto > now() - interval '24 hours' group by versao \
              having min(minuto) > (select min(minuto) from plataforma_pulsos \
                                     where minuto > now() - interval '24 hours'))) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    let suspeitos: Vec<Suspeito> = sqlx::query_as(
        "select r.modulo, r.alcance, r.porcentagem, \
           coalesce(sum(p.pedidos) filter (where p.minuto < r.mudou_em), 0)::bigint as ap, \
           coalesce(sum(p.falhas) filter (where p.minuto < r.mudou_em), 0)::bigint as af, \
           coalesce(sum(p.pedidos) filter (where p.minuto >= r.mudou_em), 0)::bigint as dp, \
           coalesce(sum(p.falhas) filter (where p.minuto >= r.mudou_em), 0)::bigint as df \
         from recursos r join plataforma_pulsos p on p.minuto > r.mudou_em - interval '24 hours' \
         where r.alcance <> 'nenhuma' and r.mudou_em > now() - interval '24 hours' \
         group by r.modulo, r.alcance, r.porcentagem",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let ultimos = &linha[linha.partition_point(|t| t.i <= 285)..];
    let mut alertas = dos_servidores(&servidores, ultimos);
    alertas.extend(das_copias(&marcas, &b, agora));
    alertas.extend(suspeitos.iter().filter_map(do_suspeito));
    alertas.sort_by_key(|a| a.nivel != "mal");
    let quando = |t: OffsetDateTime| t.format(&Rfc3339).ok();
    let marcas: serde_json::Map<String, Value> = marcas
        .iter()
        .map(|m| {
            let v =
                json!({ "quando": quando(m.em), "certo": m.certo, "detalhe": m.detalhe, "numero": m.numero });
            (m.nome.clone(), v)
        })
        .collect();
    Ok(Json(json!({
        "agora": quando(agora), "alertas": alertas, "servidores": servidores, "linha": linha, "fatos": fatos,
        "marcas": marcas, "movimento": movimento,
        "banco": { "tamanho_mb": b.tamanho_mb, "conexoes": b.abertas, "cabem": b.cabem, "copia_ligada": b.cresceu },
        "falhas": falhas.into_iter().map(|(rota, n, t)| json!({ "rota": rota, "quantas": n, "ultima": quando(t) }))
            .collect::<Vec<_>>(),
    })))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn servidor(nome: &str, calado_min: i64, versao: &str) -> Servidor {
        Servidor {
            servidor: nome.into(),
            versao: versao.into(),
            calado_min,
            pedidos: 10,
            falhas: 0,
            recusas: 0,
            p95_ms: 10,
            banco_ms: 1,
            telas: 1,
            vagas_livres: 1,
            conexoes: 1,
            conexoes_livres: 1,
            memoria_mb: None,
        }
    }
    fn trecho(pedidos: i64, falhas: i64, recusas: i64) -> Trecho {
        Trecho { i: 288, pedidos, falhas, recusas, p95_ms: 10, telas: 0 }
    }

    #[test]
    fn so_avisa_o_que_pede_alguem() {
        let bom = [servidor("silvea1", 0, "a"), servidor("silvea2", 1, "a")];
        assert_eq!(dos_servidores(&bom, &[trecho(1000, 4, 0)]), []);
        assert_eq!(dos_servidores(&[], &[]), []);
        let v =
            dos_servidores(&[servidor("silvea1", 0, "a"), servidor("silvea2", 9, "a")], &[trecho(100, 9, 2)]);
        assert_eq!(v.len(), 3, "{v:?}");
        assert!(v[0].titulo.starts_with("silvea2") && v[0].texto.contains("atendendo sozinho"));
        assert_eq!(dos_servidores(&[servidor("a", 0, "a"), servidor("b", 0, "b")], &[])[0].nivel, "olhar");
    }

    #[test]
    fn copia_velha_e_prova_que_falhou() {
        let agora = OffsetDateTime::now_utc();
        let marca = |nome: &str, horas, certo, numero| Marca {
            nome: nome.into(),
            em: agora - time::Duration::hours(horas),
            certo,
            detalhe: Some("silvea2 está fora do ar".into()),
            numero,
        };
        let b = |parada| Banco { tamanho_mb: 1, abertas: 3, cabem: 60, cresceu: true, parada };
        let bem = [
            marca("copia", 3, true, None),
            marca("prova", 30, true, None),
            marca("vigia", 0, true, Some(40)),
        ];
        assert_eq!(das_copias(&bem, &b(false), agora), []);
        assert_eq!(das_copias(&[], &b(false), agora), [], "máquina de quem desenvolve não tem cópia");
        let mal =
            [marca("copia", 40, true, None), marca("prova", 5, false, None), marca("vigia", 0, false, None)];
        let v = das_copias(&mal, &b(true), agora);
        assert_eq!(v.len(), 4, "{v:?}");
        assert_eq!(v[3].texto, "silvea2 está fora do ar");
    }

    #[test]
    fn suspeita_so_com_falha_de_sobra() {
        let s = |ap, af, dp, df| Suspeito {
            modulo: "estoque".into(),
            alcance: "parte".into(),
            porcentagem: 30,
            ap,
            af,
            dp,
            df,
        };
        assert!(do_suspeito(&s(10_000, 2, 1000, 9)).is_none(), "nove é pouco");
        assert!(do_suspeito(&s(10_000, 100, 1000, 12)).is_none(), "já falhava assim antes");
        let a = do_suspeito(&s(10_000, 5, 1000, 40)).unwrap();
        assert!(a.recurso.as_deref() == Some("estoque") && a.texto.contains("30% das clínicas"), "{a:?}");
    }

    #[test]
    fn versao_e_a_etiqueta_da_imagem() {
        assert!(!versao().is_empty() && !nome().is_empty());
    }
}
