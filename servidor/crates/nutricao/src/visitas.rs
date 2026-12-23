//! A visita técnica: o roteiro respondido, a conta e o que mudou desde a última. Fechada, é prova do que foi visto no
//! dia, com a assinatura de quem viu, e o banco não deixa mudar.

use std::{collections::BTreeSet, fmt::Write};

use assinatura::{Casa, dados, papeis};
use axum::{Json, extract::State, http::StatusCode, response::Response};
use nucleo::{
    App, Erro, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos, novo_id,
    sessao::Quem,
};
use papel::{Assinatura, Peca, Secao, Texto};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::{
    empresas::{PAGINA, Pendencia, da_visita, em_dia, entra, pode},
    planos::{Assina, assina},
    roteiros::{self, Item, Roteiro},
    tipos::{Dia, Hora, hoje, talvez, texto},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Vale {
    Sim,
    Nao,
    NaoSeAplica,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visto {
    item_id: String,
    vale: Vale,
    nota: Option<String>,
    /// Só no que falta: quem resolve e até quando.
    quem: Option<String>,
    ate: Option<Dia>,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Numeros {
    /// `sim` sobre `sim` mais `nao`. Sem nenhum dos dois, não há conta.
    conforme_pct: Option<i16>,
    sim: usize,
    nao: usize,
    nao_se_aplica: usize,
    sem_resposta: usize,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct DoGrupo {
    id: String,
    nome: String,
    #[serde(flatten)]
    numeros: Numeros,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Conta {
    #[serde(flatten)]
    numeros: Numeros,
    por_grupo: Vec<DoGrupo>,
}

fn acha<'a>(l: &'a [Visto], item: &str) -> Option<&'a Visto> {
    l.iter().find(|v| v.item_id == item)
}

fn numeros(itens: &[&Item], l: &[Visto]) -> Numeros {
    let mut n = Numeros::default();
    for i in itens {
        match acha(l, i.id).map(|v| v.vale) {
            Some(Vale::Sim) => n.sim += 1,
            Some(Vale::Nao) => n.nao += 1,
            Some(Vale::NaoSeAplica) => n.nao_se_aplica += 1,
            None => n.sem_resposta += 1,
        }
    }
    // Para baixo: com um item faltando, nunca diz 100.
    n.conforme_pct = (100 * n.sim).checked_div(n.sim + n.nao).and_then(|p| i16::try_from(p).ok());
    n
}

fn conta(r: &Roteiro, l: &[Visto]) -> Conta {
    let todos: Vec<&Item> = r.itens().map(|(_, i)| i).collect();
    Conta {
        numeros: numeros(&todos, l),
        por_grupo: r
            .grupos
            .iter()
            .map(|g| DoGrupo {
                id: g.id.into(),
                nome: g.nome.into(),
                numeros: numeros(&g.itens.iter().collect::<Vec<_>>(), l),
            })
            .collect(),
    }
}

/// O que era falta e está certo, e o contrário.
fn mudou(antes: &[Visto], agora: &[Visto]) -> (Vec<String>, Vec<String>) {
    let de = |era: Vale, ficou: Vale| {
        antes
            .iter()
            .filter(|a| a.vale == era && acha(agora, &a.item_id).is_some_and(|v| v.vale == ficou))
            .map(|a| a.item_id.clone())
            .collect()
    };
    (de(Vale::Nao, Vale::Sim), de(Vale::Sim, Vale::Nao))
}

/// Como estava na hora de fechar. O roteiro não precisa ir junto: depois de publicado, ele não muda.
#[derive(Serialize, Deserialize)]
struct Fechado {
    conta: Conta,
    por: Assina,
}

#[derive(sqlx::FromRow)]
struct Linha {
    id: Uuid,
    empresa_id: Uuid,
    empresa: String,
    cnpj: Option<String>,
    endereco: Option<String>,
    contato: Option<String>,
    dia: Dia,
    roteiro: String,
    situacao: String,
    respostas: Jsonb<Vec<Visto>>,
    texto: String,
    fechado: Option<Jsonb<Fechado>>,
    profissional_id: Option<Uuid>,
    por: String,
    fechada_em: Option<Hora>,
    versao: i32,
    a_id: Option<Uuid>,
    a_dia: Option<Dia>,
    a_pct: Option<i16>,
    a_respostas: Option<Jsonb<Vec<Visto>>>,
}

/// A visita e a anterior: a que foi guardada ao fechar ou, no rascunho, a última fechada com o mesmo roteiro.
async fn busca(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Linha> {
    sqlx::query_as(
        "select v.id, v.empresa_id, e.nome as empresa, e.cnpj, e.endereco, e.contato, v.dia, v.roteiro, v.situacao, v.respostas, v.texto, \
             v.fechado, v.profissional_id, u.nome as por, v.fechada_em, v.versao, \
             a.id as a_id, a.dia as a_dia, a.conforme_pct as a_pct, a.respostas as a_respostas \
         from visitas_tecnicas v join empresas e on e.clinica_id = v.clinica_id and e.id = v.empresa_id \
         join usuarios u on u.clinica_id = v.clinica_id and u.id = v.criada_por \
         left join lateral (select x.id, x.dia, x.conforme_pct, x.respostas from visitas_tecnicas x \
             where x.clinica_id = v.clinica_id and x.empresa_id = v.empresa_id and x.situacao = 'fechada' and x.id <> v.id \
                 and case when v.situacao = 'fechada' then x.id = v.anterior_id else x.roteiro = v.roteiro and x.dia <= v.dia end \
             order by x.dia desc, x.fechada_em desc limit 1) a on true \
         where v.clinica_id = $1 and v.id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

#[derive(Serialize)]
pub struct Visita {
    id: Uuid,
    empresa: Value,
    dia: Dia,
    roteiro: &'static Roteiro,
    situacao: String,
    respostas: Vec<Visto>,
    texto: String,
    conta: Conta,
    anterior: Option<Value>,
    pendencias: Vec<Pendencia>,
    por: Assina,
    fechada_em: Option<Hora>,
    versao: i32,
}

fn pronta(l: Linha, pendencias: Vec<Pendencia>) -> Resposta<Visita> {
    let anterior = l.a_id.map(|id| {
        let antes = l.a_respostas.map(|r| r.0).unwrap_or_default();
        let (melhoraram, pioraram) = mudou(&antes, &l.respostas);
        json!({ "id": id, "dia": l.a_dia, "conforme_pct": l.a_pct, "melhoraram": melhoraram, "pioraram": pioraram })
    });
    let roteiro = roteiros::acha(&l.roteiro)?;
    let f = l.fechado.map(|f| f.0).unwrap_or_else(|| Fechado {
        conta: conta(roteiro, &l.respostas),
        por: Assina { nome: l.por, conselho: None },
    });
    Ok(Visita {
        id: l.id,
        empresa: json!({ "id": l.empresa_id, "nome": l.empresa }),
        dia: l.dia,
        roteiro,
        situacao: l.situacao,
        respostas: l.respostas.0,
        texto: l.texto,
        conta: f.conta,
        anterior,
        pendencias,
        por: f.por,
        fechada_em: l.fechada_em,
        versao: l.versao,
    })
}

async fn mostra(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Json<Visita>> {
    let l = busca(tx, s, id).await?;
    let p = da_visita(tx, s, l.empresa_id, id).await?;
    pronta(l, p).map(Json)
}

pub async fn ve(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Visita>> {
    let mut tx = entra(&app, &s).await?;
    let v = mostra(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(v)
}

#[derive(Serialize, sqlx::FromRow)]
struct Curta {
    id: Uuid,
    dia: Dia,
    roteiro: String,
    situacao: String,
    conforme_pct: Option<i16>,
    /// Vem do banco como quantos foram vistos, e sai como quantos faltou ver.
    sem_resposta: i32,
    por: String,
    versao: i32,
}

#[derive(Deserialize)]
pub struct Pagina {
    cursor: Option<Uuid>,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(empresa): Caminho<Uuid>,
    Busca(q): Busca<Pagina>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s).await?;
    sqlx::query("select 1 from empresas where clinica_id = $1 and id = $2")
        .bind(s.clinica.id)
        .bind(empresa)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let mut l: Vec<Curta> = sqlx::query_as(
        "select v.id, v.dia, v.roteiro, v.situacao, v.conforme_pct, jsonb_array_length(v.respostas) as sem_resposta, coalesce(f.nome, u.nome) as por, v.versao \
         from visitas_tecnicas v join usuarios u on u.clinica_id = v.clinica_id and u.id = v.criada_por \
         left join profissionais f on f.clinica_id = v.clinica_id and f.id = v.profissional_id \
         where v.clinica_id = $1 and v.empresa_id = $2 and ($3::uuid is null or (v.dia, v.id) < \
             (select c.dia, c.id from visitas_tecnicas c where c.clinica_id = $1 and c.id = $3)) \
         order by v.dia desc, v.id desc limit 31",
    )
    .bind(s.clinica.id)
    .bind(empresa)
    .bind(q.cursor)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    for v in &mut l {
        v.sem_resposta = roteiros::sem_resposta(&v.roteiro, v.sem_resposta)?;
    }
    let cursor = l.last().filter(|_| mais).map(|v| v.id);
    Ok(Json(json!({ "itens": l, "cursor": cursor })))
}

fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some("visita_fechada") => ja_fechada(),
        Some(r) if r.ends_with("_fkey") => Erro::NaoEncontrado,
        _ => e,
    }
}
fn ja_fechada() -> Erro {
    Erro::conflito("ja_fechada", "Esta visita já foi fechada e não muda. Abra outra visita.")
}

fn ja_foi(dia: Dia, hoje: Dia) -> Resposta<Dia> {
    if dia > hoje {
        return Err(Erro::invalido("data_futura", "Este dia ainda não chegou. Confira a data da visita."));
    }
    Ok(dia)
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    dia: Option<Dia>,
    roteiro: Option<String>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(empresa): Caminho<Uuid>,
    Corpo(e): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Visita>)> {
    let mut tx = entra(&app, &s).await?;
    let de = em_dia(&mut tx, &s, empresa).await?;
    let agora = hoje(&mut tx, &s).await?;
    let dia = ja_foi(e.dia.unwrap_or(agora), agora)?;
    let r = e.roteiro.as_deref().map_or_else(|| Ok(roteiros::do_tipo(&de.tipo)), roteiros::acha)?;
    let id = e.id.unwrap_or_else(novo_id);
    let nova = sqlx::query(
        "insert into visitas_tecnicas (clinica_id, id, empresa_id, dia, roteiro, criada_por) values ($1, $2, $3, $4, $5, $6) \
         on conflict do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(empresa)
    .bind(dia)
    .bind(r.id)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected()
        == 1;
    if nova {
        auditoria::registra(&mut tx, &s, "comecou_visita", "visita_tecnica", Some(id), None).await?;
        eventos::publica(&mut tx, s.clinica.id, "empresa", empresa, 1).await?;
    }
    let v = mostra(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, v))
}

#[derive(sqlx::FromRow)]
struct Travada {
    empresa_id: Uuid,
    dia: Dia,
    roteiro: String,
    situacao: String,
    respostas: Jsonb<Vec<Visto>>,
    versao: i32,
}

/// Presa até o fim, ainda em rascunho e na versão certa.
async fn aberta(tx: &mut Tx, s: &Sessao, id: Uuid, versao: i32) -> Resposta<Travada> {
    let v: Travada = sqlx::query_as(
        "select empresa_id, dia, roteiro, situacao, respostas, versao from visitas_tecnicas where clinica_id = $1 and id = $2 for update",
    )
    .bind(s.clinica.id)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if v.situacao != "rascunho" {
        return Err(ja_fechada());
    }
    if v.versao == versao { Ok(v) } else { Err(Erro::VersaoAntiga) }
}

/// Limpo, na ordem do roteiro. Quem e até quando só ficam no que falta.
fn confere(r: &Roteiro, l: Vec<Visto>) -> Resposta<Vec<Visto>> {
    let ordem: Vec<&str> = r.itens().map(|(_, i)| i.id).collect();
    let mut vistos = BTreeSet::new();
    let mut sai = vec![];
    for v in l {
        let Some(n) = ordem.iter().position(|i| *i == v.item_id) else {
            return Err(Erro::invalido(
                "item_desconhecido",
                "Um dos itens não é deste roteiro. Recarregue a tela.",
            ));
        };
        if !vistos.insert(n) {
            return Err(Erro::invalido(
                "item_repetido",
                "Um item veio com duas respostas. Recarregue a tela.",
            ));
        }
        let falta = v.vale == Vale::Nao;
        let v = Visto {
            nota: talvez(v.nota.as_deref(), "a nota do item", 1000)?,
            quem: talvez(v.quem.as_deref().filter(|_| falta), "quem vai resolver", 120)?,
            ate: v.ate.filter(|_| falta),
            ..v
        };
        sai.push((n, v));
    }
    sai.sort_by_key(|(n, _)| *n);
    Ok(sai.into_iter().map(|(_, v)| v).collect())
}

#[derive(Deserialize)]
pub struct Rascunho {
    versao: i32,
    dia: Dia,
    respostas: Vec<Visto>,
    #[serde(default)]
    texto: String,
}

pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Rascunho>,
) -> Resposta<Json<Visita>> {
    let mut tx = entra(&app, &s).await?;
    let v = aberta(&mut tx, &s, id, e.versao).await?;
    let r = roteiros::acha(&v.roteiro)?;
    let respostas = confere(r, e.respostas)?;
    let dia = ja_foi(e.dia, hoje(&mut tx, &s).await?)?;
    sqlx::query(
        "update visitas_tecnicas set dia = $3, respostas = $4, texto = $5, conforme_pct = $6, versao = versao + 1 \
         where clinica_id = $1 and id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(dia)
    .bind(Jsonb(&respostas))
    .bind(texto(&e.texto, "o texto da visita", 0, 8000)?)
    .bind(conta(r, &respostas).numeros.conforme_pct)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    let v = mostra(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(v)
}

#[derive(Deserialize)]
pub struct Versao {
    versao: i32,
}

pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Versao>,
) -> Resposta<StatusCode> {
    let mut tx = entra(&app, &s).await?;
    let v = aberta(&mut tx, &s, id, e.versao).await?;
    auditoria::registra(&mut tx, &s, "apagou_visita", "visita_tecnica", Some(id), None).await?;
    sqlx::query("delete from visitas_tecnicas where clinica_id = $1 and id = $2")
        .bind(s.clinica.id)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(traduz)?;
    eventos::publica(&mut tx, s.clinica.id, "empresa", v.empresa_id, v.versao).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Fecho {
    versao: i32,
    pin: String,
}

/// Congela o que foi visto, com quem assina, e abre uma pendência para cada item que falta. Não tem volta: pede o PIN.
pub async fn fecha(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Fecho>,
) -> Resposta<Json<Visita>> {
    pode(&app, &s).await?;
    app.exige_pin(&s, &e.pin).await?;
    let mut tx = app.tx(&s).await?;
    let v = aberta(&mut tx, &s, id, e.versao).await?;
    if v.respostas.is_empty() {
        return Err(Erro::conflito("vazia", "Nenhum item foi respondido. Responda pelo menos um."));
    }
    let (mut itens, mut textos, mut quens, mut ates) = (vec![], vec![], vec![], vec![]);
    for r in v.respostas.iter().filter(|r| r.vale == Vale::Nao) {
        let (Some(quem), Some(ate)) = (r.quem.as_deref().filter(|q| q.chars().count() > 1), r.ate) else {
            return Err(Erro::invalido(
                "falta_prazo",
                "Cada item que falta precisa de quem vai resolver e até quando.",
            ));
        };
        if ate < v.dia {
            return Err(Erro::invalido("prazo_antes", "Um dos prazos vem antes do dia da visita. Confira."));
        }
        let do_item = roteiros::item(&r.item_id).map_or(r.item_id.as_str(), |i| i.texto);
        // A nota diz o que foi visto ali. Sem ela, vale o texto do roteiro.
        textos.push(r.nota.as_deref().filter(|n| n.chars().count() > 1).unwrap_or(do_item));
        itens.push(r.item_id.as_str());
        quens.push(quem);
        ates.push(ate);
    }
    let (profissional, por) = assina(&mut tx, &s, "fecha a visita técnica").await?;
    let r = roteiros::acha(&v.roteiro)?;
    let fechado = Fechado { conta: conta(r, &v.respostas), por };
    auditoria::registra(&mut tx, &s, "fechou_visita", "visita_tecnica", Some(id), None).await?;
    sqlx::query(
        "update visitas_tecnicas v set situacao = 'fechada', fechada_em = now(), profissional_id = $3, fechado = $4, conforme_pct = $5, \
             anterior_id = (select x.id from visitas_tecnicas x where x.clinica_id = $1 and x.empresa_id = v.empresa_id and x.situacao = 'fechada' \
                 and x.roteiro = v.roteiro and x.dia <= v.dia order by x.dia desc, x.fechada_em desc limit 1), versao = versao + 1 \
         where v.clinica_id = $1 and v.id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(profissional)
    .bind(Jsonb(&fechado))
    .bind(fechado.conta.numeros.conforme_pct)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    let ids: Vec<Uuid> = itens.iter().map(|_| novo_id()).collect();
    sqlx::query(
        "insert into empresa_pendencias as p (clinica_id, id, empresa_id, visita_id, item, texto, quem, ate, criada_por) \
         select $1, u.id, $2, $3, u.item, u.texto, u.quem, u.ate, $4 \
         from unnest($5::uuid[], $6::text[], $7::text[], $8::text[], $9::date[]) u(id, item, texto, quem, ate) \
         on conflict (clinica_id, empresa_id, item) where situacao = 'aberta' and item is not null \
         do update set texto = excluded.texto, quem = excluded.quem, ate = excluded.ate, versao = p.versao + 1",
    )
    .bind(s.clinica.id)
    .bind(v.empresa_id)
    .bind(id)
    .bind(s.usuario)
    .bind(ids)
    .bind(itens)
    .bind(textos)
    .bind(quens)
    .bind(ates)
    .execute(&mut *tx)
    .await?;
    eventos::publica(&mut tx, s.clinica.id, "empresa", v.empresa_id, v.versao + 1).await?;
    let v = mostra(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(v)
}

fn dia(d: Dia) -> String {
    format!("{:02}/{:02}/{}", d.0.day(), u8::from(d.0.month()), d.0.year())
}

fn cnpj(c: &str) -> String {
    match (c.get(..2), c.get(2..5), c.get(5..8), c.get(8..12), c.get(12..)) {
        (Some(a), Some(b), Some(d), Some(e), Some(f)) => format!("{a}.{b}.{d}/{e}-{f}"),
        _ => c.to_owned(),
    }
}

fn quantos(n: usize, um: &str, varios: &str) -> String {
    format!("{n} {}", if n == 1 { um } else { varios })
}

/// O texto de cada parte da folha: primeiro o que falta, que é o que a empresa vai fazer.
fn folha(l: &Linha, r: &Roteiro, c: &Numeros) -> Vec<Secao> {
    let mut sai = vec![];
    let mut poe = |titulo: String, texto: String| {
        if !texto.trim().is_empty() {
            sai.push(Secao { titulo, texto: texto.trim().to_owned() });
        }
    };
    let da_empresa: Vec<String> = [
        l.cnpj.as_deref().map(|c| format!("CNPJ {}", cnpj(c))),
        l.endereco.clone(),
        l.contato.as_ref().map(|c| format!("Contato: {c}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    poe("Empresa".into(), da_empresa.join("\n"));

    let mut t = c.conforme_pct.map_or_else(
        || "Nenhum item deu para dizer se está certo ou se falta.".into(),
        |p| {
            format!("{p}% conforme: {} de {} que se aplicam.", c.sim, quantos(c.sim + c.nao, "item", "itens"))
        },
    );
    if c.nao_se_aplica > 0 {
        let _ = write!(t, " {}.", quantos(c.nao_se_aplica, "não se aplica", "não se aplicam"));
    }
    if c.sem_resposta > 0 {
        let _ = write!(t, " {}.", quantos(c.sem_resposta, "não foi visto", "não foram vistos"));
    }
    poe("Resultado".into(), t);

    let de = |vale: Option<Vale>| {
        r.itens()
            .map(|(_, i)| (i, acha(&l.respostas, i.id)))
            .filter(move |(_, v)| v.map(|v| v.vale) == vale)
            .collect::<Vec<_>>()
    };
    let falta: Vec<String> = de(Some(Vale::Nao))
        .into_iter()
        .map(|(i, v)| {
            let mut t = format!("- {} ({} {}).", i.texto, r.norma.nome, i.onde);
            if let Some(v) = v {
                if let Some(n) = &v.nota {
                    let _ = write!(t, " Visto: {}.", n.trim_end_matches('.'));
                }
                match (&v.quem, v.ate) {
                    (Some(q), Some(a)) => {
                        let _ = write!(t, " Quem resolve: {q}, até {}.", dia(a));
                    }
                    (Some(q), None) => {
                        let _ = write!(t, " Quem resolve: {q}.");
                    }
                    (None, Some(a)) => {
                        let _ = write!(t, " Até {}.", dia(a));
                    }
                    (None, None) => {}
                }
            }
            t
        })
        .collect();
    poe(format!("O que falta acertar, {}", quantos(falta.len(), "item", "itens")), falta.join("\n"));

    if let (Some(d), Some(antes)) = (l.a_dia, &l.a_respostas) {
        let (melhor, pior) = mudou(antes, &l.respostas);
        let nomes = |ids: &[String], como: &str| {
            ids.iter()
                .filter_map(|i| roteiros::item(i))
                .map(|i| format!("- {como}: {}.", i.texto))
                .collect::<Vec<_>>()
        };
        let mut t = match (l.a_pct, c.conforme_pct) {
            (Some(a), Some(b)) => format!("Era {a}% conforme, agora é {b}%."),
            _ => String::new(),
        };
        let l: Vec<String> =
            nomes(&melhor, "Acertou").into_iter().chain(nomes(&pior, "Deixou de estar certo")).collect();
        let _ = if l.is_empty() {
            write!(t, " Nenhum item mudou de lado.")
        } else {
            write!(t, "\n\n{}", l.join("\n"))
        };
        poe(format!("Desde a visita de {}", dia(d)), t);
    }
    poe("Observações".into(), l.texto.clone());

    let simples = |vale: Option<Vale>| {
        de(vale)
            .into_iter()
            .map(|(i, _)| format!("- {} ({}).", i.texto, i.onde))
            .collect::<Vec<_>>()
            .join("\n")
    };
    poe("O que está certo".into(), simples(Some(Vale::Sim)));
    poe("Não se aplica".into(), simples(Some(Vale::NaoSeAplica)));
    poe("Não foi visto nesta visita".into(), simples(None));
    poe("Norma".into(), format!("{}: {}.", r.norma.nome, r.norma.assunto));
    sai
}

pub async fn papel(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Response> {
    let mut tx = entra(&app, &s).await?;
    let l = busca(&mut tx, &s, id).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?;
    let mut profissional = match l.profissional_id {
        Some(p) => Some(dados::profissional(&mut tx, p).await?.papel),
        None => None,
    };
    tx.commit().await?;
    // Quem assina sai como estava na hora de fechar.
    if let (Some(p), Some(f)) = (&mut profissional, &l.fechado) {
        p.nome.clone_from(&f.por.nome);
        p.conselho.clone_from(&f.por.conselho);
    }
    let r = roteiros::acha(&l.roteiro)?;
    let agora = conta(r, &l.respostas).numeros;
    let numeros = l.fechado.as_ref().map_or(&agora, |f| &f.conta.numeros);
    let fechada = l.situacao == "fechada";
    let nome = format!("Visita técnica, {}", l.empresa);
    let peca = Peca::Texto(Texto {
        titulo: "Visita técnica".into(),
        resumo: Some(format!("{}, visita de {}", l.empresa, dia(l.dia))),
        paciente: None,
        profissional,
        texto: String::new(),
        secoes: folha(&l, r, numeros),
        assinatura: if fechada { Assinatura::AMao } else { Assinatura::Nenhuma },
        assinam: if fechada {
            vec![::papel::Linha { nome: None, papel: "Recebi pela empresa".into() }]
        } else {
            vec![]
        },
    });
    let pdf = if fechada { casa.imprime(peca).await? } else { casa.rascunho(peca).await? };
    Ok(papeis::resposta(pdf, &nome))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn visto(item: &str, vale: Vale) -> Visto {
        Visto { item_id: item.into(), vale, nota: None, quem: None, ate: None }
    }

    #[test]
    fn a_conta_so_divide_o_que_foi_visto_e_se_aplica() {
        let r = roteiros::do_tipo("restaurante");
        let total = r.itens().count();
        let vazia = conta(r, &[]);
        assert_eq!((vazia.numeros.conforme_pct, vazia.numeros.sem_resposta), (None, total));
        let l = [
            visto("alim_pia", Vale::Sim),
            visto("alim_luz", Vale::Sim),
            visto("alim_ar", Vale::Nao),
            visto("alim_oleo", Vale::NaoSeAplica),
        ];
        let c = conta(r, &l);
        assert_eq!(c.numeros.conforme_pct, Some(66), "dois de três, para baixo");
        assert_eq!((c.numeros.nao_se_aplica, c.numeros.sem_resposta), (1, total - 4));
        let preparo = c.por_grupo.iter().find(|g| g.id == "alim_preparo").map(|g| g.numeros.conforme_pct);
        assert_eq!(preparo, Some(None), "só o que não se aplica não vira 0 nem 100");
    }

    #[test]
    fn compara_com_a_de_antes() {
        let antes =
            [visto("a", Vale::Nao), visto("b", Vale::Sim), visto("c", Vale::Nao), visto("d", Vale::Sim)];
        let agora = [visto("a", Vale::Sim), visto("b", Vale::Nao), visto("c", Vale::Nao)];
        assert_eq!(mudou(&antes, &agora), (vec!["a".to_owned()], vec!["b".to_owned()]));
    }

    #[test]
    fn resposta_fica_limpa_e_na_ordem() {
        let r = roteiros::do_tipo("restaurante");
        let sujo = Visto { quem: Some("Rosa".into()), ..visto("alim_pia", Vale::Sim) };
        let l = confere(r, vec![sujo, visto("alim_fluxo", Vale::Nao)]).unwrap_or_default();
        assert_eq!(l, [visto("alim_fluxo", Vale::Nao), visto("alim_pia", Vale::Sim)]);
        assert!(confere(r, vec![visto("ind_piso", Vale::Sim)]).is_err());
        assert!(confere(r, vec![visto("alim_pia", Vale::Sim), visto("alim_pia", Vale::Nao)]).is_err());
        assert_eq!(cnpj("11222333000181"), "11.222.333/0001-81");
    }
}
