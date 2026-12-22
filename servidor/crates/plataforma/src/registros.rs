//! Cada pedido que falhou, foi recusado ou demorou, e um pouco dos normais. A tela filtra, olha ao vivo e acha pelo
//! código que a pessoa leu no erro.

use axum::{Json, extract::State};
use nucleo::{Erro, Resposta, erro::Busca};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{Postgres, QueryBuilder, types::Json as J};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::{Casa, medidas::Periodo, quem::Quem};

const PAGINA: usize = 100;
const NIVEIS: [&str; 6] = ["erro", "lotado", "recusado", "lento", "aviso", "normal"];
const PEDACOS: i32 = 60;

#[derive(Deserialize, Default)]
pub struct Filtro {
    pub periodo: Option<String>,
    /// Um trecho escolhido no gráfico, no lugar do período.
    pub de: Option<String>,
    pub ate: Option<String>,
    /// Separados por vírgula.
    pub nivel: Option<String>,
    pub rota: Option<String>,
    pub servidor: Option<String>,
    pub versao: Option<String>,
    pub codigo: Option<String>,
    pub clinica: Option<Uuid>,
    pub erro: Option<Uuid>,
    pub busca: Option<String>,
    /// Página seguinte: a hora e o número do último que se viu.
    pub cursor: Option<String>,
    /// Ao vivo: só o que chegou depois deste.
    pub depois: Option<String>,
}

fn hora(t: &str) -> Resposta<OffsetDateTime> {
    OffsetDateTime::parse(t, &Rfc3339).map_err(|_| Erro::invalido("hora_invalida", "Esta hora não serve."))
}
fn marca(t: &str) -> Resposta<(OffsetDateTime, Uuid)> {
    let (h, id) = t.split_once('_').ok_or(Erro::NaoEncontrado)?;
    Ok((hora(h)?, id.parse().map_err(|_| Erro::NaoEncontrado)?))
}

/// `3F9A-21BC`, como a pessoa leu na tela, ou o número inteiro: o primeiro e o último pedido que começam assim.
fn do_codigo(t: &str) -> Option<(Uuid, Uuid)> {
    let h: String = t.chars().filter(|c| *c != '-' && !c.is_whitespace()).collect();
    if !(h.len() == 8 || h.len() == 32) || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some((format!("{h:0<32}").parse().ok()?, format!("{h:f<32}").parse().ok()?))
}

/// O filtro sem a página. Tudo entra como parâmetro.
fn onde(b: &mut QueryBuilder<Postgres>, f: &Filtro, de: OffsetDateTime, ate: OffsetDateTime) {
    let codigo = f.busca.as_deref().and_then(do_codigo);
    if let Some((a, z)) = codigo {
        // Quem tem o código não sabe o dia.
        b.push(" where r.id >= ").push_bind(a).push(" and r.id <= ").push_bind(z);
        return;
    }
    b.push(" where r.em > ").push_bind(de).push(" and r.em <= ").push_bind(ate);
    if let Some(n) = &f.nivel {
        b.push(" and r.nivel = any(")
            .push_bind(n.split(',').map(str::to_owned).collect::<Vec<_>>())
            .push(")");
    }
    for (coluna, v) in [
        (" and r.metodo || ' ' || r.rota = ", &f.rota),
        (" and r.servidor = ", &f.servidor),
        (" and r.versao = ", &f.versao),
        (" and r.codigo = ", &f.codigo),
    ] {
        if let Some(v) = v {
            b.push(coluna).push_bind(v);
        }
    }
    if let Some(c) = f.clinica {
        b.push(" and r.clinica_id = ").push_bind(c);
    }
    if let Some(e) = f.erro {
        b.push(" and r.erro_id = ").push_bind(e);
    }
    if let Some(t) = f.busca.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        let t: String = t.to_lowercase().chars().take(80).collect();
        b.push(" and position(").push_bind(t).push(
            " in lower(concat_ws(' ', r.metodo, r.rota, r.codigo, r.texto, r.aparelho, r.origem))) > 0",
        );
    }
}

const LINHA: &str = "r.id, r.em, r.nivel, r.servidor, r.versao, r.metodo, r.rota, r.status, r.ms, r.codigo, r.texto, r.aparelho, r.origem, r.erro_id, \
    case when c.id is not null then jsonb_build_object('id', c.id, 'nome', c.nome) end as clinica";

pub fn janela(f: &Filtro) -> Resposta<(OffsetDateTime, OffsetDateTime)> {
    if let Some(n) = &f.nivel
        && n.split(',').any(|n| !NIVEIS.contains(&n))
    {
        return Err(Erro::invalido("nivel_desconhecido", "Escolha um tipo da lista."));
    }
    let agora = OffsetDateTime::now_utc();
    let ate = f.ate.as_deref().map(hora).transpose()?.unwrap_or(agora + time::Duration::minutes(1));
    let p = Periodo::le(f.periodo.as_deref())?;
    let de =
        f.de.as_deref().map(hora).transpose()?.unwrap_or(agora - time::Duration::seconds(p.segundos.into()));
    if de >= ate {
        return Err(Erro::invalido("periodo_invalido", "O começo precisa vir antes do fim."));
    }
    Ok((de, ate))
}

pub async fn lista(State(casa): State<Casa>, _q: Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    let (de, ate) = janela(&f)?;
    let mut tx = casa.tx().await?;
    let mut b = QueryBuilder::new(format!(
        "select to_jsonb(x) from (select {LINHA} from plataforma_registros r left join clinicas c on c.id = r.clinica_id"
    ));
    onde(&mut b, &f, de, ate);
    if let Some(c) = f.cursor.as_deref() {
        let (h, id) = marca(c)?;
        b.push(" and (r.em, r.id) < (").push_bind(h).push(", ").push_bind(id).push(")");
    }
    if let Some(c) = f.depois.as_deref() {
        let (h, id) = marca(c)?;
        b.push(" and (r.em, r.id) > (").push_bind(h).push(", ").push_bind(id).push(")");
    }
    b.push(" order by r.em desc, r.id desc limit ").push_bind(PAGINA as i64 + 1).push(") x");
    let mut l: Vec<J<Value>> = b.build_query_scalar().fetch_all(&mut *tx).await?;
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let texto = |v: &J<Value>| Some(format!("{}_{}", v["em"].as_str()?, v["id"].as_str()?));
    let cursor = l.last().filter(|_| mais).and_then(texto);
    let mut r = json!({ "itens": l, "cursor": cursor, "topo": l.first().and_then(texto) });
    // O gráfico e as opções são do filtro inteiro: mudam com ele, não com a página.
    if f.cursor.is_none() && f.depois.is_none() {
        let passo = ((ate - de).as_seconds_f64() / f64::from(PEDACOS)).max(1.0);
        let mut b = QueryBuilder::new("select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select least(");
        b.push_bind(PEDACOS - 1)
            .push(", floor(extract(epoch from r.em - ")
            .push_bind(de)
            .push(")::float8 / ")
            .push_bind(passo);
        b.push(")::int) as i, r.nivel, count(*) as n from plataforma_registros r");
        onde(&mut b, &f, de, ate);
        b.push(" group by 1, 2) x");
        let pilhas: J<Value> = b.build_query_scalar().fetch_one(&mut *tx).await?;
        r["pilhas"] = pilhas.0;
        r["de"] = json!(de.format(&Rfc3339).ok());
        r["ate"] = json!(ate.format(&Rfc3339).ok());
        r["pedacos"] = json!(PEDACOS);
        for (nome, coluna) in [
            ("rota", "r.metodo || ' ' || r.rota"),
            ("clinica", "c.nome"),
            ("codigo", "r.codigo"),
            ("servidor", "r.servidor"),
            ("versao", "r.versao"),
            ("aparelho", "r.aparelho"),
        ] {
            let id = if nome == "clinica" { "r.clinica_id::text" } else { coluna };
            let mut b = QueryBuilder::new(format!(
                "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select {id} as v, {coluna} as t, count(*) as n from plataforma_registros r \
                   left join clinicas c on c.id = r.clinica_id"
            ));
            onde(&mut b, &f, de, ate);
            b.push(format!(" and {coluna} is not null group by 1, 2 order by 3 desc, 2 limit 8) x"));
            let v: J<Value> = b.build_query_scalar().fetch_one(&mut *tx).await?;
            r["opcoes"][nome] = v.0;
        }
    }
    tx.commit().await?;
    Ok(Json(r))
}

/// Para a planilha: as mesmas linhas, sem página.
pub async fn linhas(casa: &Casa, f: &Filtro, teto: i64) -> Resposta<Vec<J<Value>>> {
    let (de, ate) = janela(f)?;
    let mut b = QueryBuilder::new(format!(
        "select to_jsonb(x) from (select {LINHA} from plataforma_registros r left join clinicas c on c.id = r.clinica_id"
    ));
    onde(&mut b, f, de, ate);
    b.push(" order by r.em desc, r.id desc limit ").push_bind(teto).push(") x");
    Ok(b.build_query_scalar().fetch_all(&casa.banco).await?)
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn codigo_da_tela_acha_o_pedido() {
        let id = Uuid::parse_str("3f9a21bc-1111-4abc-8def-0123456789ab").unwrap();
        for t in ["3F9A-21BC", "3f9a21bc", " 3f9a-21bc ", &id.to_string()] {
            let (a, z) = do_codigo(t).unwrap();
            assert!(a <= id && id <= z, "{t}");
        }
        for t in ["3f9a", "agenda", "3f9a21bz", ""] {
            assert!(do_codigo(t).is_none(), "{t}");
        }
    }
}
