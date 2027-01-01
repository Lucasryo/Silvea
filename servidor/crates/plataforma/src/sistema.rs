//! A saúde da casa inteira. Cada servidor escreve o próprio minuto no banco, então o painel mostra todos, seja qual
//! for o que respondeu. Nada aqui sabe o que foi pedido nem por quem: são contas. O registro de acesso que a lei pede
//! sai daqui também, para uma tabela que tela nenhuma lê.

use std::{
    env,
    time::{Duration, Instant},
};

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Resposta,
    banco::Tx,
    medidas::{Acessos, Minuto, Rota},
};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::{
    Casa,
    alertas::{self, Regras, Sinal, grau, sinal},
    assinatura, chamados, correio,
    quem::Quem,
    saude, senhas, tropecos,
};

const BATIDA: Duration = Duration::from_secs(60);

/// Quem sou eu e que versão é esta. A versão vem da etiqueta da imagem: `ghcr.io/x/silvea:abc123` é `abc123`.
pub fn nome() -> String {
    env::var("SILVEA_SERVIDOR").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "servidor".into())
}
pub fn versao() -> String {
    let v = env::var("SILVEA_VERSAO").unwrap_or_default();
    let v = v.rsplit_once(':').map_or(v.as_str(), |(_, v)| v);
    if v.is_empty() { "desenvolvimento".into() } else { v.chars().take(40).collect() }
}

/// Corre enquanto o servidor viver: leva os tropeços a cada poucos segundos, e a cada minuto anota a saúde e confere
/// se algo pede alguém. O correio e a cobrança andam junto, com as mesmas poucas conexões.
pub async fn bate_sempre(app: App) {
    let casa = Casa::nova(&app);
    let leva = async {
        loop {
            tokio::time::sleep(tropecos::LEVA).await;
            if let Err(e) = tropecos::guarda(&casa).await {
                tracing::warn!(erro = %e, "não deu para guardar os tropeços");
            }
        }
    };
    tokio::join!(
        leva,
        minuto_a_minuto(&casa),
        correio::manda_sempre(&casa),
        assinatura::trabalha::cobra_sempre(&casa)
    );
}

async fn minuto_a_minuto(casa: &Casa) {
    let mut recusas = casa.app.limites.recusas();
    let mut relogio = tokio::time::interval(BATIDA);
    let mut n = 0u32;
    loop {
        relogio.tick().await;
        let mut m = casa.app.medidas.tira();
        anda(
            "Guardar o registro de acesso",
            60,
            "não deu para guardar o registro de acesso",
            guarda_acessos(casa, std::mem::take(&mut m.acessos)),
        )
        .await;
        let agora = casa.app.limites.recusas();
        let contou = anda(
            "Anotar a saúde",
            60,
            "não deu para anotar a saúde deste minuto",
            guarda_minuto(casa, m, agora - recusas),
        )
        .await;
        if contou {
            recusas = agora;
        }
        if n.is_multiple_of(10) {
            anda("Fechar as contas do dia", 600, "não deu para fechar as contas do dia", fecha_dias(casa))
                .await;
            anda("Procurar senha dividida", 600, "não deu para procurar senha dividida", senhas::anota(casa))
                .await;
        }
        anda(
            "Ligar chamado ao erro",
            60,
            "não deu para ligar os chamados ao pedido que falhou",
            chamados::liga(casa),
        )
        .await;
        if n.is_multiple_of(60) {
            anda(
                "Anotar a saúde das clínicas",
                3600,
                "não deu para anotar a saúde das clínicas",
                saude::anota(casa),
            )
            .await;
            anda("Apagar medida antiga", 3600, "não deu para limpar as medidas antigas", limpa(casa)).await;
            anda("Fechar os feriados", 3600, "os feriados não fecharam", feriados(casa)).await;
        }
        anda("Conferir os alertas", 60, "não deu para conferir os alertas", alertas::confere(casa)).await;
        n = n.wrapping_add(1);
    }
}

/// Faz, mede e deixa dito que rodou. Diz se deu certo.
async fn anda(
    nome: &'static str,
    cada_s: u32,
    falhou: &'static str,
    f: impl Future<Output = Resposta<()>>,
) -> bool {
    let t = Instant::now();
    let r = f.await;
    nucleo::diario::rodou(nome, cada_s, r.is_ok(), t.elapsed());
    if let Err(e) = &r {
        tracing::warn!(erro = %e, "{falhou}");
    }
    r.is_ok()
}

async fn guarda_minuto(casa: &Casa, m: Minuto, recusas: u64) -> Resposta<()> {
    let r = bate(casa, &m, recusas).await;
    if r.as_ref().is_err_and(tropecos::passa) {
        casa.app.medidas.volta(m);
    }
    r
}

/// O que foi contado até agora, já. Ao parar, para o último minuto não se perder.
pub async fn bate_ja(app: &App) -> Resposta<()> {
    let casa = Casa::nova(app);
    let mut m = app.medidas.tira();
    guarda_acessos(&casa, std::mem::take(&mut m.acessos)).await?;
    guarda_minuto(&casa, m, 0).await?;
    tropecos::guarda(&casa).await
}
/// A limpeza de cada hora, já. Para os testes não esperarem o relógio.
#[doc(hidden)]
pub async fn limpa_ja(app: &App) -> Resposta<()> {
    limpa(&Casa::nova(app)).await
}
/// Os feriados do ano que virou, já. Para os testes não esperarem o relógio.
#[doc(hidden)]
pub async fn feriados_ja(app: &App) -> Resposta<()> {
    feriados(&Casa::nova(app)).await
}
/// O que cada minuto confere, já. Para os testes não esperarem o relógio.
#[doc(hidden)]
pub async fn confere_ja(app: &App) -> Resposta<()> {
    let casa = Casa::nova(app);
    fecha_dias(&casa).await?;
    chamados::liga(&casa).await?;
    saude::anota(&casa).await?;
    senhas::anota(&casa).await?;
    alertas::confere(&casa).await
}

fn conta(n: impl TryInto<i32>) -> i32 {
    n.try_into().unwrap_or(i32::MAX)
}

/// O que a lei manda guardar por seis meses. Falhou, volta para a conta e vai no minuto seguinte.
async fn guarda_acessos(casa: &Casa, acessos: Acessos) -> Resposta<()> {
    if acessos.is_empty() {
        return Ok(());
    }
    let l: Vec<_> = acessos.iter().collect();
    let r = sqlx::query("select guarda_acessos($1, $2, $3, $4, $5, $6)")
        .bind(l.iter().map(|(q, _)| q.clinica).collect::<Vec<_>>())
        .bind(l.iter().map(|(q, _)| q.usuario).collect::<Vec<_>>())
        .bind(l.iter().map(|(q, _)| q.rede.to_string()).collect::<Vec<_>>())
        .bind(l.iter().map(|(_, v)| v.primeira).collect::<Vec<_>>())
        .bind(l.iter().map(|(_, v)| v.ultima).collect::<Vec<_>>())
        .bind(l.iter().map(|(_, v)| conta(v.vezes)).collect::<Vec<_>>())
        .execute(&casa.banco)
        .await;
    if let Err(e) = r {
        casa.app.medidas.devolve(acessos);
        return Err(e.into());
    }
    Ok(())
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
    let mut todas: Vec<(&String, &Rota)> = m.rotas.iter().collect();
    todas.sort_by_key(|r| r.0);
    let col = |f: fn(&Rota) -> i64| todas.iter().map(|(_, r)| f(r)).collect::<Vec<_>>();
    // Lista de listas não cabe num parâmetro: vai cada uma como texto, `{1,2,3}`.
    let faixas = todas.iter().map(|(_, r)| format!("{:?}", r.faixas).replace('[', "{").replace(']', "}"));
    sqlx::query(
        "insert into plataforma_rotas_horas as h (hora, rota, pedidos, falhas, recusados, soma_ms, faixas) \
         select date_trunc('hour', now()), left(r, 200), p, f, x, s, a::int[] \
         from unnest($1::text[], $2::bigint[], $3::bigint[], $4::bigint[], $5::bigint[], $6::text[]) v(r, p, f, x, s, a) \
         on conflict (hora, rota) do update set pedidos = h.pedidos + excluded.pedidos, falhas = h.falhas + excluded.falhas, \
           recusados = h.recusados + excluded.recusados, soma_ms = h.soma_ms + excluded.soma_ms, \
           faixas = (select array_agg(a + b order by i) from unnest(h.faixas, excluded.faixas) with ordinality z(a, b, i))",
    )
    .bind(todas.iter().map(|r| r.0.as_str()).collect::<Vec<_>>())
    .bind(col(|r| r.pedidos.into()))
    .bind(col(|r| r.falhas.into()))
    .bind(col(|r| r.recusados.into()))
    .bind(col(|r| r.soma_ms.try_into().unwrap_or(i64::MAX)))
    .bind(faixas.collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;
    let mut tarefas: Vec<_> = nucleo::diario::tira_tarefas().into_iter().collect();
    tarefas.sort_by_key(|t| t.0);
    sqlx::query(
        "insert into plataforma_tarefas as t (nome, servidor, certo, ms, cada_s, falhas) \
         select n, $1, c, m, s, (not c)::int from unnest($2::text[], $3::bool[], $4::int[], $5::int[]) x(n, c, m, s) \
         on conflict (nome, servidor) do update set ultima = now(), certo = excluded.certo, ms = excluded.ms, \
           cada_s = excluded.cada_s, falhas = case when excluded.certo then 0 else t.falhas + 1 end",
    )
    .bind(nome())
    .bind(tarefas.iter().map(|t| t.0).collect::<Vec<_>>())
    .bind(tarefas.iter().map(|t| t.1.certo).collect::<Vec<_>>())
    .bind(tarefas.iter().map(|t| conta(t.1.ms)).collect::<Vec<_>>())
    .bind(tarefas.iter().map(|t| conta(t.1.cada_s)).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;
    let rotas: Vec<(&String, i32)> =
        todas.iter().filter(|r| r.1.falhas > 0).map(|(r, n)| (*r, conta(n.falhas))).collect();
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

/// O que vence, e quando. Os prazos do que é de gente estão na página de privacidade.
const VENCE: [(&str, &str); 13] = [
    ("plataforma_pulsos", "minuto < now() - interval '35 days'"),
    ("plataforma_rotas_horas", "hora < now() - interval '35 days'"),
    // O pedido comum serve para ver como anda agora; o que falhou, para achar a causa depois.
    (
        "plataforma_registros",
        "(nivel = 'normal' and em < now() - interval '2 days') \
         or (nivel in ('recusado', 'aviso') and em < now() - interval '14 days') or em < now() - interval '30 days'",
    ),
    ("plataforma_erros_horas", "hora < now() - interval '30 days'"),
    ("plataforma_erros", "ultima < now() - interval '180 days'"),
    ("plataforma_tarefas", "ultima < now() - interval '7 days'"),
    ("plataforma_dias", "dia < current_date - 400"),
    ("plataforma_falhas", "hora < now() - interval '30 days'"),
    ("plataforma_uso_horas", "hora < now() - interval '60 days'"),
    ("plataforma_uso_dias", "dia < current_date - 400"),
    ("plataforma_saude_dias", "dia < current_date - 400"),
    // Quem só olhou, ou pediu contato, e não virou clínica.
    ("abertura_visitas", "clinica_id is null and em < now() - interval '90 days'"),
    ("abertura_pedidos", "em < now() - interval '90 days'"),
];
/// Quantas linhas saem de cada vez, cada vez na sua transação.
const PARTE: u64 = 5000;
/// Atraso grande se paga em várias horas, e não numa noite só.
const PARTES: u32 = 100;

/// Em partes, cada uma por si: uma que falha não desfaz as outras nem as impede, e nenhuma segura a mesa de ninguém.
async fn limpa(casa: &Casa) -> Resposta<()> {
    let mut falhou = None;
    for (tabela, vence) in VENCE {
        let sql = format!(
            "delete from {tabela} where ctid = any(array(select ctid from {tabela} where {vence} limit {PARTE}))"
        );
        for _ in 0..PARTES {
            match sqlx::query(sqlx::AssertSqlSafe(sql.clone())).execute(&casa.banco).await {
                Ok(r) if r.rows_affected() >= PARTE => {}
                Ok(_) => break,
                Err(e) => {
                    falhou.get_or_insert(e);
                    break;
                }
            }
        }
    }
    if let Err(e) = sqlx::query("select apaga_acessos()").execute(&casa.banco).await {
        falhou.get_or_insert(e);
    }
    for _ in 0..PARTES {
        match sqlx::query_scalar::<_, i32>("select esvazia_passos(500)").fetch_one(&casa.banco).await {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                falhou.get_or_insert(e);
                break;
            }
        }
    }
    falhou.map_or(Ok(()), |e| Err(e.into()))
}

/// Os feriados nacionais deste ano e do próximo, fechados na agenda de quem ainda não os tem. Ver `feriados_de_cada_ano`.
async fn feriados(casa: &Casa) -> Resposta<()> {
    let faltou: i32 = sqlx::query_scalar("select feriados_de_cada_ano(now())").fetch_one(&casa.banco).await?;
    if faltou > 0 {
        return Err(Erro::Interno(format!("{faltou} clínicas ficaram sem")));
    }
    Ok(())
}

/// Fecha hoje e ontem. Buraco de mais de dois minutos sem nenhum servidor dando notícia é tempo fora do ar.
async fn fecha_dias(casa: &Casa) -> Resposta<()> {
    sqlx::query(
        "with d as (select dia, dia::timestamp at time zone 'America/Sao_Paulo' as abre, \
                      (dia + 1)::timestamp at time zone 'America/Sao_Paulo' as fecha \
                    from (select (now() at time zone 'America/Sao_Paulo')::date - g as dia from generate_series(0, 1) g) x), \
              um as (select min(minuto) as em from plataforma_pulsos), \
              p as (select d.dia, d.abre, d.fecha, p.minuto, sum(p.pedidos) as pedidos, sum(p.falhas) as falhas, \
                      sum(p.recusas) as recusas, max(p.p95_ms) as p95 \
                    from d join plataforma_pulsos p on p.minuto >= d.abre and p.minuto < d.fecha group by 1, 2, 3, 4), \
              g as (select *, extract(epoch from minuto - coalesce(lag(minuto) over (partition by dia order by minuto), \
                      greatest(abre, (select em from um)))) / 60 as pulo from p), \
              s as (select dia, min(abre) as abre, min(fecha) as fecha, max(minuto) as fim, sum(pedidos)::bigint as pedidos, \
                      sum(falhas)::bigint as falhas, sum(recusas)::bigint as recusas, \
                      percentile_disc(0.95) within group (order by p95) filter (where pedidos > 0) as p95, \
                      sum(greatest(0, pulo - 2)) as fora from g group by dia), \
              c as (select *, extract(epoch from least(now(), fecha) - greatest(abre, (select em from um))) / 60 as esperados, \
                      fora + case when fecha <= now() then greatest(0, extract(epoch from fecha - fim) / 60 - 2) else 0 end as total from s) \
         insert into plataforma_dias (dia, pedidos, falhas, recusas, p95_ms, no_ar, esperados, banco_mb) \
         select dia, pedidos, falhas, recusas, coalesce(p95, 0), greatest(0, ceil(esperados) - floor(total))::int, ceil(esperados)::int, \
           (pg_database_size(current_database()) / 1048576)::int from c where esperados > 0 \
         on conflict (dia) do update set pedidos = excluded.pedidos, falhas = excluded.falhas, recusas = excluded.recusas, \
           p95_ms = excluded.p95_ms, no_ar = excluded.no_ar, esperados = excluded.esperados, \
           banco_mb = case when excluded.dia < current_date then plataforma_dias.banco_mb else excluded.banco_mb end",
    )
    .execute(&casa.banco)
    .await?;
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
    /// Há quantos minutos está nesta versão. Mais de um dia não importa.
    #[serde(skip)]
    versao_ha: Option<i64>,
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

fn dos_servidores(l: &[Servidor], ultimos: &[Trecho], r: &Regras) -> Vec<Sinal> {
    let mut v = vec![];
    let silencio = r.limite("servidor_calado");
    for s in l.iter().filter(|s| s.calado_min >= silencio) {
        let outros = l.iter().any(|o| o.calado_min < silencio);
        v.push(Sinal {
            chave: s.servidor.clone(),
            ..sinal(
                "servidor_calado",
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
            )
        });
    }
    let vivos: Vec<&Servidor> = l.iter().filter(|s| s.calado_min < silencio).collect();
    if vivos.iter().any(|s| s.versao != vivos[0].versao)
        && vivos.iter().map(|s| s.versao_ha.unwrap_or(1440)).min().unwrap_or(0)
            >= r.limite("versoes_misturadas")
    {
        v.push(sinal(
            "versoes_misturadas",
            "Os servidores estão em versões diferentes",
            "Normal durante uma troca, que leva poucos minutos. Esta parou no meio.",
        ));
    }
    let soma = |f: fn(&Trecho) -> i64| ultimos.iter().map(f).sum::<i64>();
    let (pedidos, falhas, recusas) = (soma(|t| t.pedidos), soma(|t| t.falhas), soma(|t| t.recusas));
    if recusas >= r.limite("lotacao") {
        v.push(Sinal {
            grau: grau(recusas, r.limite("lotacao")),
            ..sinal(
                "lotacao",
                "Teve gente recusada por lotação",
                format!("{recusas} pedidos nos últimos 15 minutos. Falta máquina para este movimento."),
            )
        });
    }
    // Uma falha solta é defeito para consertar; muitas são incêndio.
    if falhas >= 5 && falhas * 100 >= pedidos * r.limite("falhas") {
        v.push(Sinal {
            grau: grau(falhas * 100 / pedidos.max(1), r.limite("falhas")),
            ..sinal(
                "falhas",
                "Muitos pedidos falhando",
                format!("{falhas} de {pedidos} nos últimos 15 minutos. Em Erros está o que falhou."),
            )
        });
    }
    let lento = ultimos.iter().map(|t| i64::from(t.p95_ms)).min().unwrap_or(0);
    if pedidos >= 50 && ultimos.len() >= 2 && lento >= r.limite("lentidao") {
        v.push(Sinal {
            grau: grau(lento, r.limite("lentidao")),
            ..sinal(
                "lentidao",
                "O sistema está lento",
                format!(
                    "Faz 15 minutos que uma de cada vinte respostas passa de {lento} ms. Em Rotas está qual."
                ),
            )
        });
    }
    v
}

/// O nome do problema, sem o que muda de uma olhada para outra: o que vem depois dos dois pontos e os números soltos. "disco
/// com 86% em uso" e "disco com 87% em uso" são o mesmo; `silvea1` e `silvea2`, não.
fn qual_problema(texto: &str) -> String {
    let mut antes = ' ';
    texto
        .split(':')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|&c| {
            let numero = c.is_ascii_digit() && !antes.is_alphanumeric();
            if !numero {
                antes = c;
            }
            !numero
        })
        .take(80)
        .collect()
}

fn das_copias(marcas: &[Marca], b: &Banco, agora: OffsetDateTime, r: &Regras) -> Vec<Sinal> {
    let mut v = vec![];
    let idade = |n: &str| marcas.iter().find(|m| m.nome == n).map(|m| ((agora - m.em).whole_hours(), m));
    match idade("copia") {
        Some((h, _)) if h > r.limite("copia_atrasada") => v.push(Sinal {
            grau: grau(h, r.limite("copia_atrasada")),
            ..sinal(
                "copia_atrasada",
                "Sem cópia nova fora da máquina",
                format!(
                    "A última saiu há {h} {}. Toda noite deveria sair uma.",
                    crate::saude::plural(h, "hora", "horas")
                ),
            )
        }),
        _ => {}
    }
    if b.parada {
        v.push(sinal(
            "copia_parada",
            "A cópia contínua travou",
            "O que está sendo escrito agora só existe nesta máquina. Confira o depósito e a chave dele.",
        ));
    }
    match idade("prova") {
        Some((h, m)) if !m.certo => v.push(sinal(
            "prova_falhou",
            "A última cópia não voltou na prova",
            format!("Há {h} horas. Cópia que não volta não serve: rode a prova de novo."),
        )),
        Some((h, _)) if h > r.limite("prova_velha") * 24 => v.push(sinal(
            "prova_velha",
            "Faz mais de uma semana que ninguém prova a cópia",
            "A prova roda sozinha aos domingos. Ela pode ter parado.",
        )),
        _ => {}
    }
    match idade("vigia") {
        Some((h, _)) if h >= 1 => v.push(sinal(
            "vigia_parada",
            "A vigia parou de olhar",
            format!(
                "Ela olha a máquina a cada cinco minutos, e a última vez foi há {h} {}.",
                crate::saude::plural(h, "hora", "horas")
            ),
        )),
        Some((_, m)) if !m.certo => {
            v.extend(m.detalhe.as_deref().unwrap_or("Ela não disse o quê.").split("; ").map(|t| Sinal {
                chave: qual_problema(t),
                ..sinal("vigia_achou", "A vigia achou um problema", t)
            }));
        }
        Some((_, Marca { numero: Some(n), .. })) if i64::from(*n) >= r.limite("disco") => {
            v.push(sinal("disco", format!("Disco com {n}% em uso"), "Cheio, o banco para de gravar."));
        }
        _ => {}
    }
    if b.abertas * 100 > i64::from(b.cabem) * r.limite("conexoes") {
        v.push(sinal(
            "conexoes",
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

fn do_suspeito(s: &Suspeito) -> Option<Sinal> {
    let nome = nucleo::modulos::acha(&s.modulo)?.nome;
    // Três vezes mais falhas por pedido, e pelo menos dez, para um tropeço sozinho não acusar ninguém.
    let piorou = s.df >= 10 && s.df * s.ap.max(1) > 3 * s.af.max(1) * s.dp.max(1);
    piorou.then(|| Sinal {
        chave: s.modulo.clone(),
        recurso: Some(s.modulo.clone()),
        ..sinal(
            "recurso_suspeito",
            format!("As falhas subiram depois de liberar {nome}"),
            format!(
                "Foi para {} e, desde então, {} de {} pedidos falharam. No dia antes, {} de {}. Pode ser coincidência.",
                if s.alcance == "todas" {
                    "todas as clínicas".into()
                } else {
                    format!("{}% das clínicas", s.porcentagem)
                },
                s.df,
                s.dp,
                s.af,
                s.ap
            ),
        )
    })
}

/// O que os alertas e a tela olham.
pub struct Foto {
    pub agora: OffsetDateTime,
    servidores: Vec<Servidor>,
    linha: Vec<Trecho>,
    marcas: Vec<Marca>,
    banco: Banco,
    suspeitos: Vec<Suspeito>,
}

impl Foto {
    pub fn sinais(&self, r: &Regras) -> Vec<Sinal> {
        let ultimos = &self.linha[self.linha.partition_point(|t| t.i <= 285)..];
        let mut v = dos_servidores(&self.servidores, ultimos, r);
        v.extend(das_copias(&self.marcas, &self.banco, self.agora, r));
        v.extend(self.suspeitos.iter().filter_map(do_suspeito));
        v
    }
}

pub async fn foto(tx: &mut Tx) -> Resposta<Foto> {
    let agora: OffsetDateTime = sqlx::query_scalar("select now()").fetch_one(&mut **tx).await?;
    // Primeiro o último minuto de cada um, e só então desde quando está na versão: junto, a conta sairia para cada minuto do dia.
    let servidores: Vec<Servidor> = sqlx::query_as(
        "select servidor, versao, (extract(epoch from now() - minuto) / 60)::bigint as calado_min, pedidos, falhas, recusas, \
           p95_ms, banco_ms, telas, vagas_livres, conexoes, conexoes_livres, memoria_mb, \
           (extract(epoch from now() - (select max(x.minuto) from plataforma_pulsos x where x.servidor = p.servidor \
              and x.versao <> p.versao and x.minuto > now() - interval '24 hours')) / 60)::bigint as versao_ha \
         from (select distinct on (servidor) * from plataforma_pulsos where minuto > now() - interval '24 hours' \
           order by servidor, minuto desc) p order by servidor",
    )
    .fetch_all(&mut **tx)
    .await?;
    // 288 pedaços de cinco minutos. As telas são por servidor: soma a média de cada um.
    let linha: Vec<Trecho> = sqlx::query_as(
        "with s as (select (extract(epoch from now() - minuto) / 300)::int as i, servidor, sum(pedidos) as pedidos, \
              sum(falhas) as falhas, sum(recusas) as recusas, max(p95_ms) as p95_ms, round(avg(telas)) as telas \
            from plataforma_pulsos where minuto > now() - interval '24 hours' group by 1, 2) \
         select 288 - i as i, sum(pedidos)::bigint as pedidos, sum(falhas)::bigint as falhas, sum(recusas)::bigint as recusas, \
           max(p95_ms) as p95_ms, sum(telas)::bigint as telas from s where i < 288 group by i order by 1",
    )
    .fetch_all(&mut **tx)
    .await?;
    let marcas: Vec<Marca> =
        sqlx::query_as("select nome, quando, certo, detalhe, numero from plataforma_marcas")
            .fetch_all(&mut **tx)
            .await?;
    let b: Banco = sqlx::query_as(
        "select pg_database_size(current_database()) / 1048576 as tamanho_mb, \
           (select count(*) from pg_stat_activity where datname = current_database()) as abertas, \
           current_setting('max_connections')::int as cabem, \
           current_setting('archive_mode') <> 'off' as cresceu, \
           coalesce((select last_failed_time > coalesce(last_archived_time, 'epoch') \
              and last_failed_time > now() - interval '10 minutes' from pg_stat_archiver), false) as parada",
    )
    .fetch_one(&mut **tx)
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
    .fetch_all(&mut **tx)
    .await?;
    Ok(Foto { agora, servidores, linha, marcas, banco: b, suspeitos })
}

pub async fn sistema(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let f = foto(&mut tx).await?;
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
    let alertas = alertas::agora(&mut tx, &f).await?;
    tx.commit().await?;
    let quando = |t: OffsetDateTime| t.format(&Rfc3339).ok();
    let marcas: serde_json::Map<String, Value> = f
        .marcas
        .iter()
        .map(|m| {
            let v =
                json!({ "quando": quando(m.em), "certo": m.certo, "detalhe": m.detalhe, "numero": m.numero });
            (m.nome.clone(), v)
        })
        .collect();
    Ok(Json(json!({
        "agora": quando(f.agora), "alertas": alertas, "servidores": f.servidores, "linha": f.linha, "fatos": fatos,
        "marcas": marcas, "movimento": movimento,
        "banco": { "tamanho_mb": f.banco.tamanho_mb, "conexoes": f.banco.abertas, "cabem": f.banco.cabem, "copia_ligada": f.banco.cresceu },
        "falhas": falhas.into_iter().map(|(rota, n, t)| json!({ "rota": rota, "quantas": n, "ultima": quando(t) }))
            .collect::<Vec<_>>(),
    })))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[tokio::test]
    async fn sem_o_banco_o_minuto_volta_para_a_conta() {
        let url = "postgres://ninguem@127.0.0.1:1/nada";
        let espera = std::time::Duration::from_millis(50);
        let banco = sqlx::postgres::PgPoolOptions::new().acquire_timeout(espera).connect_lazy(url).unwrap();
        let app = App::novo(nucleo::Config::de_teste(url.into()), banco);
        let mut m = Minuto::default();
        (m.pedidos, m.falhas) = (5, 3);
        m.rotas.insert("GET /agenda".into(), Rota { pedidos: 5, falhas: 3, ..Rota::default() });
        app.medidas.volta(m);
        assert!(bate_ja(&app).await.is_err());
        let m = app.medidas.tira();
        assert_eq!(
            (m.pedidos, m.falhas, m.rotas["GET /agenda"].falhas),
            (5, 3, 3),
            "a queda não some do painel"
        );
    }

    fn servidor(nome: &str, calado_min: i64, versao: &str) -> Servidor {
        Servidor {
            servidor: nome.into(),
            versao: versao.into(),
            versao_ha: Some(30),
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

    /// Roda a cada minuto: com dois servidores e um dia inteiro anotado, lê o dia umas poucas vezes, e não uma vez por minuto dele.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn a_foto_le_o_dia_poucas_vezes(dono: sqlx::PgPool) {
        sqlx::raw_sql(
            "insert into plataforma_pulsos (servidor, minuto, versao, pedidos, falhas, recusas, lentos, p95_ms, banco_ms, telas, \
               vagas_livres, conexoes, conexoes_livres) \
             select s, date_trunc('minute', now()) - make_interval(mins => g), case when s = 'dois' and g >= 90 then 'v1' else 'v2' end, \
               10, 0, 0, 0, 20, 1, 1, 1, 1, 1 from generate_series(0, 1430) g, unnest(array['um', 'dois']) s; \
             analyze plataforma_pulsos",
        )
        .execute(&dono)
        .await
        .unwrap();
        let mut tx = dono.begin().await.unwrap();
        let f = foto(&mut tx).await.unwrap();
        let [dois, um] = f.servidores.as_slice() else { panic!("{}", f.servidores.len()) };
        assert_eq!((&*dois.versao, &*um.versao, um.versao_ha), ("v2", "v2", None));
        assert!(dois.versao_ha.is_some_and(|h| (90..93).contains(&h)), "{:?}", dois.versao_ha);
        let lidos: i64 = sqlx::query_scalar(
            "select (seq_tup_read + coalesce(idx_tup_fetch, 0))::bigint from pg_stat_xact_user_tables where relname = 'plataforma_pulsos'",
        )
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        assert!(lidos < 100_000, "leu {lidos} linhas");
    }

    fn trecho(pedidos: i64, falhas: i64, recusas: i64) -> Trecho {
        Trecho { i: 288, pedidos, falhas, recusas, p95_ms: 10, telas: 0 }
    }

    #[test]
    fn so_avisa_o_que_pede_alguem() {
        let r = Regras::default();
        let bom = [servidor("silvea1", 0, "a"), servidor("silvea2", 1, "a")];
        assert_eq!(dos_servidores(&bom, &[trecho(1000, 4, 0)], &r), []);
        assert_eq!(dos_servidores(&[], &[], &r), []);
        let v = dos_servidores(
            &[servidor("silvea1", 0, "a"), servidor("silvea2", 9, "a")],
            &[trecho(100, 9, 2)],
            &r,
        );
        assert_eq!(v.len(), 3, "{v:?}");
        assert!(v[0].titulo.starts_with("silvea2") && v[0].texto.contains("atendendo sozinho"));
        assert_eq!(
            dos_servidores(&[servidor("a", 0, "a"), servidor("b", 0, "b")], &[], &r)[0].regra,
            "versoes_misturadas"
        );
    }

    #[test]
    fn copia_velha_e_prova_que_falhou() {
        let (agora, r) = (OffsetDateTime::now_utc(), Regras::default());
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
        assert_eq!(das_copias(&bem, &b(false), agora, &r), []);
        assert_eq!(das_copias(&[], &b(false), agora, &r), [], "máquina de quem desenvolve não tem cópia");
        let mal =
            [marca("copia", 40, true, None), marca("prova", 5, false, None), marca("vigia", 0, false, None)];
        let v = das_copias(&mal, &b(true), agora, &r);
        assert_eq!(v.len(), 4, "{v:?}");
        assert_eq!(v[3].texto, "silvea2 está fora do ar");
    }

    #[test]
    fn cada_problema_da_vigia_e_um_e_o_numero_nao_faz_outro() {
        let (agora, r) = (OffsetDateTime::now_utc(), Regras::default());
        let acha = |detalhe: &str| {
            let m = Marca {
                nome: "vigia".into(),
                em: agora,
                certo: false,
                detalhe: Some(detalhe.into()),
                numero: Some(86),
            };
            let b = Banco { tamanho_mb: 1, abertas: 3, cabem: 60, cresceu: true, parada: false };
            das_copias(&[m], &b, agora, &r).into_iter().map(|s| s.chave).collect::<Vec<_>>()
        };
        let dois = acha("disco com 86% em uso; silvea2 está fora do ar");
        assert_eq!(dois.len(), 2, "{dois:?}");
        assert_eq!(acha("disco com 87% em uso; silvea2 está fora do ar: exited"), dois);
        assert_ne!(acha("silvea1 está fora do ar"), acha("silvea2 está fora do ar"));
        assert_eq!(acha("a reserva está atrasada: 75s"), acha("a reserva está atrasada: 300 MB"));
        assert!(acha(&"ç".repeat(300))[0].chars().count() <= 80);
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
}
