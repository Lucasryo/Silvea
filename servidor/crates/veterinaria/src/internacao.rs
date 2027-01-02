//! O painel da internação. Quem diz o que fazer e de quanto em quanto tempo é a pessoa; daqui sai só a hora do
//! próximo, contada do último que alguém fez.

use axum::{Json, extract::State, http::StatusCode};
use clinico::cita::Cita;
use nucleo::{
    App, Erro,
    Permissao::{ChecarInfusao, EditarProntuario, VerProntuario},
    Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos, novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::tipos::{Hora, entra, talvez, texto};

/// A internação pronta. O cuidado que ninguém fez ainda vence na hora em que entrou na lista.
macro_rules! internado {
    ($resto:literal) => {
        concat!(
            "select jsonb_build_object('id', i.id, 'box', i.box, 'desde', to_jsonb(i.desde), 'motivo', i.motivo, 'por', (select u.nome from usuarios u where u.clinica_id = i.clinica_id and u.id = i.por), \
                 'paciente', jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome), 'especie', a.especie, \
                     'tutor', case when t.id is not null then jsonb_build_object('id', t.id, 'nome', t.nome, 'telefone', t.telefone) end, \
                     'alergias', (select coalesce(jsonb_agg(l.substancia order by l.substancia), '[]') from alergias l \
                         where l.clinica_id = i.clinica_id and l.paciente_id = i.paciente_id and l.retirada_em is null)), \
                 'cuidados', coalesce(c.l, '[]'), 'versao', i.versao, \
                 'alta', case when i.alta_em is not null then jsonb_build_object('quando', to_jsonb(i.alta_em), 'por', (select u.nome from usuarios u where u.clinica_id = i.clinica_id and u.id = i.alta_por), 'nota', i.alta_nota) end) \
             from internacoes i join pacientes p on p.clinica_id = i.clinica_id and p.id = i.paciente_id \
                 left join animais a on a.clinica_id = i.clinica_id and a.paciente_id = i.paciente_id \
                 left join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id \
                 left join lateral (select min(x.proximo) as proximo, jsonb_agg(jsonb_build_object('id', x.id, 'texto', x.texto, 'a_cada_h', x.a_cada_h, \
                         'ultimo', x.ultimo, 'proximo', to_jsonb(x.proximo)) order by x.proximo, x.id) as l \
                     from (select c.id, c.texto, c.a_cada_h, u.ultimo, coalesce(u.quando + c.a_cada_h * interval '1 hour', c.desde) as proximo \
                         from internacao_cuidados c left join lateral ( \
                             select f.quando, jsonb_build_object('quando', to_jsonb(f.quando), 'por', (select u.nome from usuarios u where u.clinica_id = f.clinica_id and u.id = f.por), 'nota', f.nota) as ultimo \
                             from internacao_feitos f where f.clinica_id = c.clinica_id and f.cuidado_id = c.id and f.desfeito_em is null \
                             order by f.quando desc, f.id desc limit 1) u on true \
                         where c.clinica_id = i.clinica_id and c.internacao_id = i.id and c.ativo) x) c on true \
             where i.clinica_id = $1 ",
            $resto
        )
    };
}

/// O cuidado que cita uma alergia do animal diz qual: quem vai dar o remédio vê antes de tocar em "Fiz". Vale a da ficha e
/// a que está escrita em algum texto dele.
async fn destaca(tx: &mut Tx, s: &Sessao, cita: &Cita, i: &mut Value) -> Resposta<()> {
    let Some(animal) = i["paciente"]["id"].as_str().and_then(|p| p.parse().ok()) else { return Ok(()) };
    if i["cuidados"].as_array().is_none_or(Vec::is_empty) {
        return Ok(());
    }
    let alergias = i["paciente"]["alergias"].clone();
    let escritas = cita.escritas(tx, s, animal).await?;
    let alergias: Vec<&str> = alergias
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .chain(escritas.iter().map(String::as_str))
        .collect();
    if alergias.is_empty() {
        return Ok(());
    }
    for c in i["cuidados"].as_array_mut().into_iter().flatten() {
        let bate = cita.em(c["texto"].as_str().unwrap_or_default(), &alergias);
        if !bate.is_empty() {
            c["alergia"] = json!(bate);
        }
    }
    Ok(())
}

async fn le(tx: &mut Tx, s: &Sessao, cita: &Cita, id: Uuid) -> Resposta<Value> {
    let mut i: Value = sqlx::query_scalar(internado!("and i.id = $2"))
        .bind(s.clinica.id)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    destaca(tx, s, cita, &mut i).await?;
    Ok(i)
}

/// Quem está internado agora, o mais atrasado na frente. O painel mostra texto do prontuário de cada um: a leitura fica
/// no histórico, uma por hora.
pub async fn painel(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let cita = Cita::le(&app, &s).await?;
    let mut tx = entra(&app, &s, VerProntuario, "internacao").await?;
    sqlx::query(
        "select anota_leitura($2, paciente_id) from internacoes where clinica_id = $1 and alta_em is null",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    let mut itens: Vec<Value> =
        sqlx::query_scalar(internado!("and i.alta_em is null order by c.proximo nulls last, i.id limit 300"))
            .bind(s.clinica.id)
            .fetch_all(&mut *tx)
            .await?;
    let (agora, boxes): (Hora, Vec<String>) = sqlx::query_as(
        "select now(), array(select box from (select distinct on (sem_acento(box)) box, desde from ( \
             select box, desde from internacoes where clinica_id = $1 order by desde desc limit 500) u \
             order by sem_acento(box), desde desc) b order by sem_acento(box))",
    )
    .bind(s.clinica.id)
    .fetch_one(&mut *tx)
    .await?;
    for i in &mut itens {
        destaca(&mut tx, &s, &cita, i).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "agora": agora, "itens": itens, "boxes": boxes })))
}

/// Uma internação, aberta ou encerrada, com tudo o que foi feito nela, do mais novo para o mais antigo.
pub async fn ve(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    let cita = Cita::le(&app, &s).await?;
    let mut tx = entra(&app, &s, VerProntuario, "internacao").await?;
    let mut i = le(&mut tx, &s, &cita, id).await?;
    i["feitos"] = sqlx::query_scalar(
        "select coalesce(jsonb_agg(jsonb_build_object('id', f.id, 'cuidado_id', f.cuidado_id, 'texto', f.texto, 'quando', to_jsonb(f.quando), \
             'por', (select u.nome from usuarios u where u.clinica_id = f.clinica_id and u.id = f.por), 'nota', f.nota, 'valores', f.valores) order by f.quando desc, f.id desc), '[]') \
         from (select anota_leitura($3, i.paciente_id) from internacoes i where i.clinica_id = $1 and i.id = $2) l, internacao_feitos f \
         where f.clinica_id = $1 and f.internacao_id = $2 and f.desfeito_em is null",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(i))
}

/// Todas as vezes que este paciente ficou internado.
pub async fn do_paciente(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    let cita = Cita::le(&app, &s).await?;
    let mut tx = entra(&app, &s, VerProntuario, "internacao").await?;
    sqlx::query("select anota_leitura($3, p.id) from pacientes p where p.clinica_id = $1 and p.id = $2")
        .bind(s.clinica.id)
        .bind(id)
        .bind(s.usuario)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let mut itens: Vec<Value> =
        sqlx::query_scalar(internado!("and i.paciente_id = $2 order by i.desde desc, i.id desc limit 50"))
            .bind(s.clinica.id)
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
    for i in &mut itens {
        destaca(&mut tx, &s, &cita, i).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

#[derive(Deserialize)]
pub struct Cuidado {
    id: Option<Uuid>,
    texto: String,
    a_cada_h: i16,
}

struct Escritos {
    ids: Vec<Uuid>,
    textos: Vec<String>,
    horas: Vec<i16>,
}

fn escritos(l: &[Cuidado]) -> Resposta<Escritos> {
    if l.len() > 40 {
        return Err(Erro::invalido("cuidados_demais", "Cabem até 40 cuidados em cada internação."));
    }
    let mut e = Escritos { ids: vec![], textos: vec![], horas: vec![] };
    for c in l {
        if !(1..=168).contains(&c.a_cada_h) {
            return Err(Erro::invalido(
                "intervalo_invalido",
                "Diga de quantas em quantas horas, de 1 a 168.",
            ));
        }
        e.ids.push(c.id.unwrap_or_else(novo_id));
        e.textos.push(texto(&c.texto, "o cuidado", 2, 300)?);
        e.horas.push(c.a_cada_h);
    }
    let mut unicos = e.ids.clone();
    unicos.sort_unstable();
    unicos.dedup();
    if unicos.len() != e.ids.len() {
        return Err(Erro::invalido("cuidado_repetido", "O mesmo cuidado veio duas vezes."));
    }
    Ok(e)
}

fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some("box_ocupado") => Erro::conflito("box_ocupado", "Este box já está ocupado. Escolha outro."),
        Some("ja_internado") => Erro::conflito("ja_internado", "Este paciente já está internado."),
        // Veio com o id de um cuidado que não é desta internação.
        Some("internacao_cuidados_pkey") => Erro::NaoEncontrado,
        _ => e,
    }
}

async fn poe_cuidados(tx: &mut Tx, s: &Sessao, internacao: Uuid, e: Escritos) -> Resposta<()> {
    sqlx::query(
        "insert into internacao_cuidados (clinica_id, internacao_id, id, texto, a_cada_h) \
         select $1, $2, * from unnest($3::uuid[], $4::text[], $5::smallint[])",
    )
    .bind(s.clinica.id)
    .bind(internacao)
    .bind(e.ids)
    .bind(e.textos)
    .bind(e.horas)
    .execute(&mut **tx)
    .await
    .map_err(traduz)?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    paciente_id: Uuid,
    #[serde(rename = "box")]
    lugar: String,
    motivo: String,
    #[serde(default)]
    cuidados: Vec<Cuidado>,
}

fn lugar(t: &str) -> Resposta<String> {
    texto(&t.split_whitespace().collect::<Vec<_>>().join(" "), "o box", 1, 40)
}

pub async fn interna(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let cita = Cita::le(&app, &s).await?;
    let mut tx = entra(&app, &s, EditarProntuario, "internacao").await?;
    let id = n.id.unwrap_or_else(novo_id);
    let ja: Option<bool> = sqlx::query_scalar(
        "select exists (select 1 from internacoes i where i.clinica_id = $1 and i.id = $3) from pacientes p \
         where p.clinica_id = $1 and p.id = $2 and p.junto_de is null",
    )
    .bind(s.clinica.id)
    .bind(n.paciente_id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    if !ja.ok_or(Erro::NaoEncontrado)? {
        sqlx::query("insert into internacoes (clinica_id, id, paciente_id, box, motivo, por) values ($1, $2, $3, $4, $5, $6)")
            .bind(s.clinica.id)
            .bind(id)
            .bind(n.paciente_id)
            .bind(lugar(&n.lugar)?)
            .bind(texto(&n.motivo, "o motivo", 2, 2000)?)
            .bind(s.usuario)
            .execute(&mut *tx)
            .await
            .map_err(traduz)?;
        poe_cuidados(&mut tx, &s, id, escritos(&n.cuidados)?).await?;
        auditoria::registra(&mut tx, &s, "internou", "internacao", Some(id), None).await?;
        eventos::publica(&mut tx, s.clinica.id, "internacao", id, 1).await?;
    }
    let i = le(&mut tx, &s, &cita, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(i)))
}

/// Trava a internação aberta: alta e cuidado feito não se cruzam.
async fn trava(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<i32> {
    let (versao, saiu): (i32, bool) = sqlx::query_as(
        "select versao, alta_em is not null from internacoes where clinica_id = $1 and id = $2 for update",
    )
    .bind(s.clinica.id)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if saiu {
        return Err(Erro::conflito(
            "ja_teve_alta",
            "Este paciente já teve alta. A internação não muda mais.",
        ));
    }
    Ok(versao)
}

#[derive(Deserialize)]
pub struct Mudar {
    versao: i32,
    #[serde(rename = "box")]
    lugar: Option<String>,
    motivo: Option<String>,
    cuidados: Option<Vec<Cuidado>>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    let cita = Cita::le(&app, &s).await?;
    let mut tx = entra(&app, &s, EditarProntuario, "internacao").await?;
    if trava(&mut tx, &s, id).await? != m.versao {
        return Err(Erro::VersaoAntiga);
    }
    let versao: i32 = sqlx::query_scalar(
        "update internacoes set box = coalesce($3, box), motivo = coalesce($4, motivo), versao = versao + 1 \
         where clinica_id = $1 and id = $2 returning versao",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(m.lugar.as_deref().map(lugar).transpose()?)
    .bind(m.motivo.as_deref().map(|t| texto(t, "o motivo", 2, 2000)).transpose()?)
    .fetch_one(&mut *tx)
    .await
    .map_err(traduz)?;
    if let Some(l) = m.cuidados {
        let mut e = escritos(&l)?;
        let velhos: Vec<Uuid> = sqlx::query_scalar(
            "with n as (select * from unnest($3::uuid[], $4::text[], $5::smallint[]) as n(id, texto, a_cada_h)), \
                  sai as (update internacao_cuidados c set ativo = false where c.clinica_id = $1 and c.internacao_id = $2 and c.ativo \
                      and not exists (select 1 from n where n.id = c.id)), \
                  fica as (update internacao_cuidados c set texto = n.texto, a_cada_h = n.a_cada_h, ativo = true from n \
                      where c.clinica_id = $1 and c.internacao_id = $2 and c.id = n.id \
                        and (c.texto, c.a_cada_h, c.ativo) is distinct from (n.texto, n.a_cada_h, true)) \
             select c.id from internacao_cuidados c join n using (id) where c.clinica_id = $1 and c.internacao_id = $2",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(&e.ids)
        .bind(&e.textos)
        .bind(&e.horas)
        .fetch_all(&mut *tx)
        .await?;
        let novo: Vec<bool> = e.ids.iter().map(|i| !velhos.contains(i)).collect();
        let (mut a, mut b, mut c) = (novo.iter(), novo.iter(), novo.iter());
        e.ids.retain(|_| a.next() == Some(&true));
        e.textos.retain(|_| b.next() == Some(&true));
        e.horas.retain(|_| c.next() == Some(&true));
        if !e.ids.is_empty() {
            poe_cuidados(&mut tx, &s, id, e).await?;
        }
    }
    auditoria::registra(&mut tx, &s, "mudou_internacao", "internacao", Some(id), None).await?;
    eventos::publica(&mut tx, s.clinica.id, "internacao", id, versao).await?;
    let i = le(&mut tx, &s, &cita, id).await?;
    tx.commit().await?;
    Ok(Json(i))
}

#[derive(Default, Deserialize)]
pub struct Feito {
    id: Option<Uuid>,
    nota: Option<String>,
    valores: Option<Map<String, Value>>,
}

pub async fn fiz(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((id, cuidado)): Caminho<(Uuid, Uuid)>,
    Corpo(f): Corpo<Feito>,
) -> Resposta<Json<Value>> {
    // Quem cuida do box é a enfermagem, que checa mas não escreve no prontuário.
    let quem = if s.permissoes.tem(ChecarInfusao) { ChecarInfusao } else { EditarProntuario };
    let cita = Cita::le(&app, &s).await?;
    let mut tx = entra(&app, &s, quem, "internacao").await?;
    let versao = trava(&mut tx, &s, id).await?;
    let nota = talvez(f.nota.as_deref(), "a nota", 1, 2000)?;
    if f.valores.as_ref().is_some_and(|v| v.len() > 30 || json!(v).to_string().len() > 4000) {
        return Err(Erro::invalido("valores_demais", "São números demais para um cuidado só."));
    }
    // O mesmo toque que chegou duas vezes, com o mesmo id, conta uma. O segundo clique da mesma pessoa no mesmo cuidado,
    // com a mesma anotação e em menos de um minuto, também: ninguém dá o mesmo remédio de novo em segundos.
    let feito: Option<bool> = sqlx::query_scalar(
        "with c as (select id, texto from internacao_cuidados where clinica_id = $1 and internacao_id = $2 and id = $3 and ativo), \
              n as (insert into internacao_feitos (clinica_id, id, internacao_id, cuidado_id, texto, por, nota, valores) \
                  select $1, $4, $2, c.id, c.texto, $5, $6, $7 from c where not exists (select from internacao_feitos f \
                      where f.clinica_id = $1 and f.cuidado_id = c.id and f.por = $5 and f.desfeito_em is null \
                          and f.quando > now() - interval '1 minute' and f.nota is not distinct from $6 and f.valores is not distinct from $7) \
                  on conflict do nothing returning 1) \
         select exists (select 1 from n) from c",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(cuidado)
    .bind(f.id.unwrap_or_else(novo_id))
    .bind(s.usuario)
    .bind(nota)
    .bind(f.valores.filter(|v| !v.is_empty()).map(Jsonb))
    .fetch_optional(&mut *tx)
    .await?;
    if feito.ok_or(Erro::NaoEncontrado)? {
        auditoria::registra(&mut tx, &s, "fez_cuidado", "internacao", Some(id), None).await?;
        eventos::publica(&mut tx, s.clinica.id, "internacao", id, versao).await?;
    }
    let i = le(&mut tx, &s, &cita, id).await?;
    tx.commit().await?;
    Ok(Json(i))
}

#[derive(Deserialize)]
pub struct Alta {
    versao: i32,
    nota: Option<String>,
}

pub async fn alta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(a): Corpo<Alta>,
) -> Resposta<Json<Value>> {
    let cita = Cita::le(&app, &s).await?;
    let mut tx = entra(&app, &s, EditarProntuario, "internacao").await?;
    if trava(&mut tx, &s, id).await? != a.versao {
        return Err(Erro::VersaoAntiga);
    }
    let nota = a.nota.as_deref().map(|t| texto(t, "a nota da alta", 0, 4000)).transpose()?;
    let versao: i32 = sqlx::query_scalar(
        "update internacoes set alta_em = now(), alta_por = $3, alta_nota = $4, versao = versao + 1 \
         where clinica_id = $1 and id = $2 returning versao",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .bind(nota.filter(|n| !n.is_empty()))
    .fetch_one(&mut *tx)
    .await?;
    auditoria::registra(&mut tx, &s, "deu_alta", "internacao", Some(id), None).await?;
    eventos::publica(&mut tx, s.clinica.id, "internacao", id, versao).await?;
    let i = le(&mut tx, &s, &cita, id).await?;
    tx.commit().await?;
    Ok(Json(i))
}
