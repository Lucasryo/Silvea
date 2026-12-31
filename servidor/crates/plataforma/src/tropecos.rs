//! O que deu errado sai da memória de cada servidor e vira erro com nome. Também é por aqui que a tela conta que
//! quebrou no navegador de alguém. Do que chega, só entra o que `nucleo::diario` deixa passar.

use std::time::Duration;

use axum::{
    extract::State,
    http::{HeaderMap, Method, StatusCode},
};
use nucleo::{
    App, Erro, Resposta,
    clinica::DoEndereco,
    diario::{self, Leva, Origem, Registro},
    erro::Corpo,
    medidas::aparelho,
    novo_id,
    sessao::exige_marca,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{Casa, quem::no_painel, sistema};

/// De quanto em quanto tempo o que está na memória vai para o banco.
pub const LEVA: Duration = Duration::from_secs(3);
/// Tela quebrada em laço: cada servidor ouve isto por minuto de cada clínica.
const POR_MINUTO: u16 = 30;

#[derive(Deserialize)]
pub struct Tropeco {
    texto: String,
    #[serde(default)]
    onde: String,
    pilha: Option<String>,
}

fn ouve(app: &App, h: &HeaderMap, clinica: Option<Uuid>, t: &Tropeco) -> StatusCode {
    let agora = diario::minuto_de_agora();
    if !app.freios.passa(clinica.unwrap_or_default(), agora, POR_MINUTO) {
        return StatusCode::NO_CONTENT;
    }
    let texto = diario::limpa(&t.texto);
    let nome = !t.onde.is_empty()
        && t.onde.len() <= 60
        && t.onde.bytes().all(|b| b.is_ascii_lowercase() || matches!(b, b'-' | b'_' | b'/'));
    let onde = if nome { t.onde.as_str() } else { "tela" };
    let texto = if texto.is_empty() { "quebrou sem dizer por quê".to_owned() } else { texto };
    let pilha = t.pilha.as_deref().and_then(diario::limpa_pilha);
    let erro = app.diario.tropeco(Origem::Tela, &texto, onde, pilha.as_deref(), clinica);
    app.diario.anota(
        Registro {
            id: novo_id(),
            nivel: "erro",
            metodo: "TELA".into(),
            rota: onde.into(),
            status: 0,
            ms: 0,
            codigo: Some("tela_quebrou"),
            texto: Some(texto),
            clinica,
            aparelho: aparelho(h),
            origem: None,
            erro: Some(erro),
        },
        agora,
    );
    StatusCode::NO_CONTENT
}

/// `POST /tropeco`: a tela da clínica quebrou. Vale também antes de entrar.
pub async fn da_clinica(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
    Corpo(t): Corpo<Tropeco>,
) -> Resposta<StatusCode> {
    exige_marca(&Method::POST, &h)?;
    Ok(ouve(&app, &h, Some(c.id), &t))
}
/// `POST /plataforma/tropeco`: a tela deste painel quebrou.
pub async fn do_painel(
    State(casa): State<Casa>,
    h: HeaderMap,
    Corpo(t): Corpo<Tropeco>,
) -> Resposta<StatusCode> {
    no_painel(&casa, &h)?;
    exige_marca(&Method::POST, &h)?;
    Ok(ouve(&casa.app, &h, None, &t))
}

/// O que aconteceu fora de pedido entra na mesma leva.
fn junta_soltos(app: &App) {
    let agora = diario::minuto_de_agora();
    for s in diario::tira_soltos() {
        let erro = app.diario.tropeco(Origem::Tarefa, &s.texto, &s.alvo, None, s.clinica);
        app.diario.anota(
            Registro {
                id: novo_id(),
                nivel: if s.grave { "erro" } else { "aviso" },
                metodo: "TAREFA".into(),
                rota: s.alvo,
                status: 0,
                ms: 0,
                codigo: None,
                texto: Some(s.texto),
                clinica: s.clinica,
                aparelho: None,
                origem: None,
                erro: Some(erro),
            },
            agora,
        );
    }
}

/// Leva para o banco o que juntou desde a última vez.
pub async fn guarda(casa: &Casa) -> Resposta<()> {
    junta_soltos(&casa.app);
    let l = casa.app.diario.tira();
    if l.registros.is_empty() && l.erros.is_empty() {
        return Ok(());
    }
    let r = leva(casa, &l).await;
    if r.as_ref().is_err_and(passa) {
        casa.app.diario.devolve(l);
    }
    r
}

/// O banco fora do ar passa, e o que deu errado nessa hora é o que mais interessa. Recusa dele não passa: a mesma leva
/// voltaria para sempre.
pub fn passa(e: &Erro) -> bool {
    match e {
        Erro::Banco(sqlx::Error::Database(d)) => {
            d.code().is_some_and(|c| ["08", "53", "57"].iter().any(|x| c.starts_with(x)))
        }
        Erro::Banco(_) => true,
        _ => false,
    }
}

async fn leva(casa: &Casa, l: &Leva) -> Resposta<()> {
    let versao = sistema::versao();
    let mut tx = casa.tx().await?;
    // Sempre na mesma ordem: dois servidores escrevendo juntos não se travam.
    let mut erros: Vec<_> = l.erros.iter().collect();
    erros.sort_unstable_by_key(|e| e.0);
    let col = |f: fn(&diario::Ocorrencia) -> String| erros.iter().map(|(_, o)| f(o)).collect::<Vec<_>>();
    let ids: Vec<(Vec<u8>, Uuid)> = sqlx::query_as(
        "insert into plataforma_erros as e (id, impressao, origem, titulo, onde, pilha, vezes, versao_primeira, versao_ultima) \
         select i, m, o, t, d, p, v, $8, $8 from unnest($1::uuid[], $2::bytea[], $3::text[], $4::text[], $5::text[], $6::text[], $7::int[]) \
           x(i, m, o, t, d, p, v) order by m \
         on conflict (impressao) do update set vezes = e.vezes + excluded.vezes, ultima = now(), \
           versao_ultima = excluded.versao_ultima, pilha = coalesce(excluded.pilha, e.pilha), \
           voltou_em = case when e.estado = 'resolvido' and e.resolvido_na is distinct from excluded.versao_ultima then now() else e.voltou_em end, \
           versao = e.versao + (e.estado = 'resolvido' and e.resolvido_na is distinct from excluded.versao_ultima)::int, \
           estado = case when e.estado = 'resolvido' and e.resolvido_na is distinct from excluded.versao_ultima then 'aberto' else e.estado end \
         returning e.impressao, e.id",
    )
    .bind(erros.iter().map(|_| novo_id()).collect::<Vec<_>>())
    .bind(erros.iter().map(|e| e.0.to_vec()).collect::<Vec<_>>())
    .bind(col(|o| o.origem.nome().into()))
    .bind(col(|o| o.titulo.chars().take(400).collect()))
    .bind(col(|o| o.onde.chars().take(200).collect()))
    .bind(erros.iter().map(|(_, o)| o.pilha.as_deref().map(|p| p.chars().take(2000).collect())).collect::<Vec<Option<String>>>())
    .bind(erros.iter().map(|(_, o)| i32::try_from(o.vezes).unwrap_or(i32::MAX)).collect::<Vec<_>>())
    .bind(&versao)
    .fetch_all(&mut *tx)
    .await?;
    let de = |m: &[u8; 32]| ids.iter().find(|(i, _)| i.as_slice() == m).map(|(_, id)| *id);
    let mut horas: Vec<(Uuid, i32)> = erros
        .iter()
        .filter_map(|(m, o)| Some((de(m)?, i32::try_from(o.vezes).unwrap_or(i32::MAX))))
        .collect();
    horas.sort_unstable();
    sqlx::query(
        "insert into plataforma_erros_horas as h (erro_id, hora, vezes) \
         select e, date_trunc('hour', now()), v from unnest($1::uuid[], $2::int[]) x(e, v) \
         on conflict (erro_id, hora) do update set vezes = h.vezes + excluded.vezes",
    )
    .bind(horas.iter().map(|h| h.0).collect::<Vec<_>>())
    .bind(horas.iter().map(|h| h.1).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;
    let mut casas: Vec<(Uuid, Uuid, i32)> = erros
        .iter()
        .filter_map(|(m, o)| Some((de(m)?, o)))
        .flat_map(|(e, o)| {
            o.clinicas.iter().map(move |(c, n)| (e, *c, i32::try_from(*n).unwrap_or(i32::MAX)))
        })
        .collect();
    casas.sort_unstable();
    sqlx::query(
        "insert into plataforma_erros_clinicas as k (erro_id, clinica_id, vezes) \
         select e, c, v from unnest($1::uuid[], $2::uuid[], $3::int[]) x(e, c, v) \
         on conflict (erro_id, clinica_id) do update set vezes = k.vezes + excluded.vezes, ultima = now()",
    )
    .bind(casas.iter().map(|c| c.0).collect::<Vec<_>>())
    .bind(casas.iter().map(|c| c.1).collect::<Vec<_>>())
    .bind(casas.iter().map(|c| c.2).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;

    let r = &l.registros;
    if !r.is_empty() {
        let servidor = sistema::nome();
        let mut b = sqlx::QueryBuilder::new(
            "insert into plataforma_registros (id, nivel, servidor, versao, metodo, rota, status, ms, codigo, texto, \
               clinica_id, aparelho, origem, erro_id) ",
        );
        b.push_values(r, |mut v, r| {
            v.push_bind(r.id)
                .push_bind(r.nivel)
                .push_bind(&servidor)
                .push_bind(&versao)
                .push_bind(&r.metodo)
                .push_bind(&r.rota)
                .push_bind(i16::try_from(r.status).unwrap_or(0))
                .push_bind(i32::try_from(r.ms).unwrap_or(i32::MAX))
                .push_bind(r.codigo)
                .push_bind(&r.texto)
                .push_bind(r.clinica)
                .push_bind(&r.aparelho)
                .push_bind(&r.origem)
                .push_bind(r.erro.as_ref().and_then(de));
        });
        b.push(" on conflict (id) do nothing");
        b.build().execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use nucleo::Config;
    use sqlx::postgres::PgPoolOptions;

    use super::*;

    #[tokio::test]
    async fn sem_o_banco_o_que_deu_errado_espera() {
        let url = "postgres://ninguem@127.0.0.1:1/nada";
        let app = App::novo(Config::de_teste(url.into()), PgPoolOptions::new().connect_lazy(url).unwrap());
        let casa = Casa::nova(&app);
        let clinica = novo_id();
        let quebra = || app.diario.tropeco(Origem::Tela, "x", "agenda", None, Some(clinica));
        let qual = quebra();
        assert!(guarda(&casa).await.is_err());
        quebra();
        let l = app.diario.tira();
        assert_eq!((l.erros[&qual].vezes, l.erros[&qual].clinicas[&clinica]), (2, 2));
    }
}
