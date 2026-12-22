//! Chaves para outra ferramenta ler: o painel de métricas, o cofre de auditoria, a planilha. Só leem, só o que a chave
//! diz, e vencem. O texto aparece uma vez; aqui fica o resumo.

use std::fmt::Write as _;

use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{HeaderValue, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
};
use nucleo::{
    Erro, Resposta,
    diario::minuto_de_agora,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::{novo_token, resume},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::{historia, medido},
    gente::exige_codigo,
    quem::{Manda, Quem, no_painel},
};

const ALCANCES: [&str; 4] = ["metricas", "auditoria", "erros", "clinicas"];
/// Por minuto, em cada servidor.
const CABEM: u16 = 120;

pub async fn lista(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let l: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select c.id, c.nome, c.comeco, c.alcance, u.nome as quem, c.criada_em, c.expira_em, c.usada_em, c.usos, \
           c.cortada_em, c.cortada_em is null and c.expira_em > now() as vale from plataforma_chaves c join plataforma_usuarios u on u.id = c.criada_por \
         order by c.cortada_em is not null, c.expira_em < now(), c.criada_em desc limit 100) x",
    )
    .fetch_one(&casa.banco)
    .await?;
    Ok(Json(json!({ "itens": l })))
}

#[derive(Deserialize)]
pub struct Nova {
    nome: String,
    alcance: Vec<String>,
    dias: i32,
    codigo: String,
}

pub async fn cria(
    State(casa): State<Casa>,
    Manda(q): Manda,
    Corpo(n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let nome = medido(&n.nome, 2, 60, "Nome")?;
    let mut alcance: Vec<&str> = ALCANCES.into_iter().filter(|a| n.alcance.iter().any(|x| x == a)).collect();
    alcance.dedup();
    if alcance.is_empty() || alcance.len() != n.alcance.len() {
        return Err(Erro::invalido("alcance_invalido", "Escolha o que a chave pode ler."));
    }
    if !(1..=366).contains(&n.dias) {
        return Err(Erro::invalido("prazo_invalido", "A chave vale de um dia a um ano."));
    }
    exige_codigo(&casa, &q, &n.codigo).await?;
    let chave = format!("slv_{}", novo_token()?.0);
    let id = novo_id();
    let mut tx = casa.tx().await?;
    sqlx::query(
        "insert into plataforma_chaves (id, nome, resumo, comeco, alcance, criada_por, expira_em) \
         values ($1, $2, $3, $4, $5, $6, now() + make_interval(days => $7))",
    )
    .bind(id)
    .bind(&nome)
    .bind(resume(&chave).as_slice())
    .bind(&chave[..8])
    .bind(&alcance)
    .bind(q.id)
    .bind(n.dias)
    .execute(&mut *tx)
    .await?;
    historia(&mut tx, &q, "criou_chave", None, json!({ "nome": nome, "alcance": alcance, "dias": n.dias }))
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "chave": chave }))))
}

/// Não volta: quem precisar de novo ganha outra.
pub async fn corta(
    State(casa): State<Casa>,
    Manda(q): Manda,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    let mut tx = casa.tx().await?;
    let nome: Option<String> = sqlx::query_scalar(
        "update plataforma_chaves set cortada_em = now() where id = $1 and cortada_em is null returning nome",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    historia(&mut tx, &q, "cortou_chave", None, json!({ "nome": nome.ok_or(Erro::NaoEncontrado)? })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Quem lê de fora, com `Authorization: Bearer slv_...`.
pub struct Chave {
    id: Uuid,
    alcance: Vec<String>,
}
impl Chave {
    fn exige(&self, a: &str) -> Resposta<()> {
        if self.alcance.iter().any(|x| x == a) { Ok(()) } else { Err(Erro::SemAcesso) }
    }
}
impl FromRequestParts<Casa> for Chave {
    type Rejection = Erro;
    async fn from_request_parts(p: &mut Parts, casa: &Casa) -> Resposta<Self> {
        no_painel(casa, &p.headers)?;
        let t = p
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .filter(|t| t.len() == 68 && t.starts_with("slv_"))
            .ok_or(Erro::SemSessao)?;
        let c: Option<(Uuid, Vec<String>)> = sqlx::query_as(
            "update plataforma_chaves set usada_em = now(), usos = usos + 1 where resumo = $1 and cortada_em is null and expira_em > now() returning id, alcance",
        )
        .bind(resume(t).as_slice())
        .fetch_optional(&casa.banco)
        .await?;
        let (id, alcance) = c.ok_or(Erro::SemSessao)?;
        if !casa.app.freios.passa(id, minuto_de_agora(), CABEM) {
            return Err(Erro::MuitasTentativas { segundos: 60 });
        }
        Ok(Self { id, alcance })
    }
}

/// `GET /plataforma/leitura`: o que esta chave alcança.
pub async fn eu(c: Chave) -> Json<Value> {
    Json(json!({ "chave": c.id, "alcance": c.alcance }))
}

type DoServidor = (String, String, bool, i32, i32, i32, i32, i32, i32, Option<i32>);

/// `GET /plataforma/leitura/metricas`, no texto que o Prometheus lê.
pub async fn metricas(State(casa): State<Casa>, c: Chave) -> Resposta<Response> {
    c.exige("metricas")?;
    let mut tx = casa.tx().await?;
    let l: Vec<DoServidor> = sqlx::query_as(
        "select distinct on (servidor) servidor, versao, minuto > now() - interval '3 minutes', pedidos, falhas, recusas, p95_ms, banco_ms, telas, memoria_mb \
         from plataforma_pulsos where minuto > now() - interval '24 hours' and minuto < date_trunc('minute', now()) order by servidor, minuto desc",
    )
    .fetch_all(&mut *tx)
    .await?;
    let n: J<Value> = sqlx::query_scalar(
        "select jsonb_build_object('banco', pg_database_size(current_database()), 'erros', (select count(*) from plataforma_erros where estado = 'aberto'), \
           'mal', (select count(*) from plataforma_incidentes where fechou_em is null and nivel = 'mal'), \
           'olhar', (select count(*) from plataforma_incidentes where fechou_em is null and nivel = 'olhar'), \
           'copia', (select extract(epoch from now() - quando)::bigint from plataforma_marcas where nome = 'copia'), \
           'situacoes', (select coalesce(jsonb_object_agg(situacao, q), '{}') from (select situacao, count(*) as q from contratos group by 1) s))",
    )
    .fetch_one(&mut *tx)
    .await?;
    let m = crate::medidas::meta(&mut tx).await?;
    tx.commit().await?;
    let mut t = String::with_capacity(4000);
    let mut serie = |nome: &str, ajuda: &str, v: Vec<(String, String)>| {
        // Escrever num texto em memória não falha.
        let _ = write!(t, "# HELP silvea_{nome} {ajuda}\n# TYPE silvea_{nome} gauge\n");
        for (rotulos, v) in v {
            let _ = writeln!(t, "silvea_{nome}{rotulos} {v}");
        }
    };
    let limpo = |t: &str| t.replace(['\\', '"', '\n'], "");
    let por = |f: &dyn Fn(usize) -> Option<String>| {
        l.iter()
            .enumerate()
            .filter_map(|(i, s)| Some((format!("{{servidor=\"{}\"}}", limpo(&s.0)), f(i)?)))
            .collect::<Vec<_>>()
    };
    serie(
        "servidor_no_ar",
        "1 se deu notícia nos últimos 3 minutos",
        l.iter()
            .map(|s| {
                (
                    format!("{{servidor=\"{}\",versao=\"{}\"}}", limpo(&s.0), limpo(&s.1)),
                    u8::from(s.2).to_string(),
                )
            })
            .collect(),
    );
    serie("pedidos_no_minuto", "Pedidos no último minuto fechado", por(&|i| Some(l[i].3.to_string())));
    serie(
        "falhas_no_minuto",
        "Pedidos que falharam no último minuto fechado",
        por(&|i| Some(l[i].4.to_string())),
    );
    serie(
        "recusas_no_minuto",
        "Recusados por lotação no último minuto fechado",
        por(&|i| Some(l[i].5.to_string())),
    );
    serie(
        "resposta_p95_ms",
        "95 de cada 100 pedidos couberam neste tempo",
        por(&|i| Some(l[i].6.to_string())),
    );
    serie("banco_ms", "Quanto o banco leva para responder", por(&|i| Some(l[i].7.to_string())));
    serie("telas", "Telas abertas", por(&|i| Some(l[i].8.to_string())));
    serie(
        "memoria_bytes",
        "Memória do servidor",
        por(&|i| l[i].9.map(|m| (i64::from(m) * 1_048_576).to_string())),
    );
    let so = |v: &Value| if v.is_null() { vec![] } else { vec![(String::new(), v.to_string())] };
    serie("banco_bytes", "Tamanho do banco", so(&n["banco"]));
    serie("erros_abertos", "Erros diferentes sem resolver", so(&n["erros"]));
    serie(
        "incidentes_abertos",
        "Incidentes abertos",
        ["mal", "olhar"].map(|x| (format!("{{nivel=\"{x}\"}}"), n[x].to_string())).into(),
    );
    serie("copia_idade_segundos", "Há quanto tempo saiu a última cópia", so(&n["copia"]));
    serie(
        "disponibilidade_30_dias",
        "Parte do tempo atendida bem, de 0 a 1",
        vec![(String::new(), format!("{:.6}", m.bom()))],
    );
    serie(
        "clinicas",
        "Clínicas por situação",
        n["situacoes"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| (format!("{{situacao=\"{k}\"}}"), v.to_string()))
            .collect(),
    );
    let mut r = t.into_response();
    r.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"));
    Ok(r)
}

#[derive(Deserialize)]
pub struct Depois {
    /// O número da última linha que a ferramenta já guardou.
    #[serde(default)]
    depois: i64,
}

/// `GET /plataforma/leitura/auditoria?depois=120`: em ordem, com o elo inteiro, para guardar fora daqui.
pub async fn auditoria(State(casa): State<Casa>, c: Chave, Busca(f): Busca<Depois>) -> Resposta<Json<Value>> {
    c.exige("auditoria")?;
    let l: Vec<J<Value>> = sqlx::query_scalar(
        "select to_jsonb(x) from (select h.n, h.id, h.quando, u.email as quem, h.acao, h.clinica_id, h.detalhe, h.origem, h.aparelho, encode(h.elo, 'hex') as elo \
           from plataforma_historico h left join plataforma_usuarios u on u.id = h.usuario_id where h.n > $1 order by h.n limit 500) x",
    )
    .bind(f.depois)
    .fetch_all(&casa.banco)
    .await?;
    let ultimo = l.last().map_or(json!(f.depois), |v| v["n"].clone());
    Ok(Json(json!({ "itens": l, "depois": ultimo, "mais": l.len() == 500 })))
}

/// `GET /plataforma/leitura/erros`
pub async fn erros(State(casa): State<Casa>, c: Chave) -> Resposta<Json<Value>> {
    c.exige("erros")?;
    let l: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select id, origem, titulo, onde, primeira, ultima, vezes, versao_primeira, versao_ultima, estado, voltou_em \
           from plataforma_erros where estado = 'aberto' order by ultima desc limit 200) x",
    )
    .fetch_one(&casa.banco)
    .await?;
    Ok(Json(json!({ "itens": l })))
}

/// `GET /plataforma/leitura/clinicas`
pub async fn clinicas(State(casa): State<Casa>, c: Chave) -> Resposta<Json<Value>> {
    c.exige("clinicas")?;
    Ok(Json(json!({ "itens": crate::uso::linhas(&casa).await? })))
}
