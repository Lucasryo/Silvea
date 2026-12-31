//! Os exames de imagem na tela: os do paciente, os que esperam dono, um inteiro para o visor e os bytes de cada imagem.

use axum::{
    Json,
    body::Body,
    extract::State,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use futures_util::{StreamExt as _, stream};
use nucleo::{
    App, Erro,
    Permissao::{EditarProntuario, VerProntuario},
    Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    casar::{self, Procura, sugestoes},
    chega::PEDACO,
    comum::{Dia, alcanca, anota, da_profissao, entra, entra_quem_liga, exige, leu},
};

const SEM_DONO: i64 = 20;

/// O exame numa linha: o que é, quando foi e a miniatura da primeira imagem. As outras só contam: a miniatura de cada uma
/// é pesada, e uma tomografia tem centenas.
macro_rules! curto {
    ($depois:literal) => {
        concat!(
            "select jsonb_build_object('id', e.id, 'modalidade', e.modalidade, 'descricao', coalesce(p.descricao, e.descricao), 'feito_em', to_jsonb(e.feito_em), \
                 'chegou_em', to_jsonb(e.chegou_em), 'ultima_em', to_jsonb(e.ultima_em), 'casou', e.casou, 'pedido_id', e.pedido_id, 'versao', e.versao, \
                 'aparelho', coalesce(a.nome, e.aparelho), 'tirado', e.tirado_em is not null, \
                 'imagens', i.n, 'quadros', i.quadros, 'capa', case when x.id is not null then jsonb_build_object('id', x.id, 'formato', x.formato, 'quadros', x.quadros, \
                     'dados', case when x.dados ? 'mini' then jsonb_build_object('mini', x.dados -> 'mini') \
                     else x.dados - 'partes' || case when x.dados ? 'partes' then jsonb_build_object('partes', jsonb_build_array(x.dados -> 'partes' -> 0)) else '{}' end end) end, \
                 'marcas', (select count(*) from estudo_marcas m where m.clinica_id = e.clinica_id and m.estudo_id = e.id and m.apagada_em is null)) \
             from estudos e left join imagem_pedidos p on p.clinica_id = e.clinica_id and p.id = e.pedido_id \
             left join imagem_aparelhos a on a.clinica_id = e.clinica_id and a.ae = e.aparelho \
             left join lateral (select count(*) as n, coalesce(sum(y.quadros), 0) as quadros, (array_agg(y.id order by y.numero nulls last, y.id))[1] as capa \
                 from estudo_instancias y where y.clinica_id = e.clinica_id and y.estudo_id = e.id and y.situacao = 'pronto') i on true \
             left join estudo_instancias x on x.clinica_id = e.clinica_id and x.id = i.capa ",
            $depois
        )
    };
}

pub async fn do_paciente(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, VerProntuario).await?;
    leu(&mut tx, &s, paciente).await?;
    let outra = nucleo::areas::de_outra(&mut tx, &s).await?.profissionais;
    let estudos: Vec<Value> = sqlx::query_scalar(concat!(
        curto!("where e.paciente_id = $1 and e.tirado_em is null and"),
        da_profissao!("$2"),
        "order by e.feito_em desc, e.id desc limit 200"
    ))
    .bind(paciente)
    .bind(&outra)
    .fetch_all(&mut *tx)
    .await?;
    let pedidos = crate::pedidos::abertos(&mut tx, paciente, &outra).await?;
    tx.commit().await?;
    Ok(Json(json!({ "estudos": estudos, "pedidos": pedidos })))
}

#[derive(FromRow)]
struct Solto {
    id: Uuid,
    dito: Value,
    duvida: Option<String>,
    modalidade: Option<String>,
    aparelho: Option<String>,
    feito_em: OffsetDateTime,
}

#[derive(Deserialize)]
pub struct Quantos {
    #[serde(default)]
    so_total: bool,
}

/// Quem não abre prontuário vê o nome e o horário que o aparelho escreveu, e nunca a imagem.
pub async fn sem_dono(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Quantos>,
) -> Resposta<Json<Value>> {
    let mut tx = entra_quem_liga(&app, &s).await?;
    let total: i64 =
        sqlx::query_scalar("select count(*) from estudos where paciente_id is null and tirado_em is null")
            .fetch_one(&mut *tx)
            .await?;
    if q.so_total {
        tx.commit().await?;
        return Ok(Json(json!({ "total": total })));
    }
    let l: Vec<Solto> = sqlx::query_as(
        "select id, dito, duvida, modalidade, aparelho, feito_em from estudos where paciente_id is null and tirado_em is null \
         order by chegou_em desc, id desc limit $1",
    )
    .bind(SEM_DONO)
    .fetch_all(&mut *tx)
    .await?;
    let ids: Vec<Uuid> = l.iter().map(|e| e.id).collect();
    let mut linhas: Vec<Value> =
        sqlx::query_scalar(curto!("where e.id = any($1)")).bind(&ids).fetch_all(&mut *tx).await?;
    let ve = s.permissoes.tem(VerProntuario);
    let procuras: Vec<Procura> = l
        .iter()
        .map(|e| Procura {
            dito: &e.dito,
            duvida: e.duvida.as_deref(),
            modalidade: e.modalidade.as_deref(),
            aparelho: e.aparelho.as_deref(),
            feito_em: e.feito_em,
        })
        .collect();
    let todas = sugestoes(&mut tx, &s.clinica, &procuras).await?;
    let mut itens = Vec::with_capacity(l.len());
    for (e, sugestoes) in l.into_iter().zip(todas) {
        let id = json!(e.id);
        let Some(i) = linhas.iter().position(|v| v["id"] == id) else { continue };
        let mut v = linhas.swap_remove(i);
        if !ve {
            v["capa"] = Value::Null;
        }
        v["dito"] = e.dito;
        v["duvida"] = e.duvida.into();
        v["sugestoes"] = sugestoes.into();
        itens.push(v);
    }
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens, "total": total })))
}

macro_rules! marca {
    ($depois:literal) => {
        concat!(
            "select jsonb_build_object('id', m.id, 'instancia_id', m.instancia_id, 'quadro', m.quadro, 'tipo', m.tipo, 'pontos', m.pontos, 'nome', m.nome, \
                 'valor', m.valor, 'unidade', m.unidade, 'media', m.media, 'desvio', m.desvio, 'quando', to_jsonb(m.criada_em), 'por', u.nome, \
                 'minha', m.feita_por = $2, 'versao', m.versao) \
             from estudo_marcas m join usuarios u on u.clinica_id = m.clinica_id and u.id = m.feita_por ",
            $depois
        )
    };
}
pub(crate) use marca;

/// O exame inteiro para o visor. Mandar a mesma imagem de novo não a repete: vale a que chegou por último.
async fn inteiro(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Value> {
    let mut v: Value = sqlx::query_scalar(
        "select jsonb_build_object('id', e.id, 'modalidade', e.modalidade, 'descricao', coalesce(p.descricao, e.descricao), 'feito_em', to_jsonb(e.feito_em), \
             'chegou_em', to_jsonb(e.chegou_em), 'aparelho', coalesce(a.nome, e.aparelho), 'casou', e.casou, 'dito', e.dito, 'duvida', e.duvida, \
             'tirado', e.tirado_em is not null, 'pedido', case when p.id is not null then jsonb_build_object('id', p.id, 'descricao', p.descricao, 'indicacao', p.indicacao) end, \
             'paciente', case when x.id is not null then jsonb_build_object('id', x.id, 'nome', coalesce(x.nome_social, x.nome), 'nascimento', x.nascimento) end, \
             'versao', e.versao) \
         from estudos e left join imagem_pedidos p on p.clinica_id = e.clinica_id and p.id = e.pedido_id \
         left join imagem_aparelhos a on a.clinica_id = e.clinica_id and a.ae = e.aparelho \
         left join pacientes x on x.clinica_id = e.clinica_id and x.id = e.paciente_id where e.id = $1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let series: Vec<Value> = sqlx::query_scalar(
        "with i as (select distinct on (serie_id, coalesce(uid, id::text)) * from estudo_instancias where estudo_id = $1 and situacao = 'pronto' \
             order by serie_id, coalesce(uid, id::text), chegou_em desc, id desc) \
         select jsonb_build_object('id', r.id, 'numero', r.numero, 'modalidade', r.modalidade, 'descricao', r.descricao, \
             'imagens', (select coalesce(jsonb_agg(jsonb_build_object('id', i.id, 'numero', i.numero, 'formato', i.formato, 'quadros', i.quadros, \
                 'tamanho', i.tamanho, 'nome', i.nome, 'dados', i.dados) order by i.numero nulls last, i.id), '[]') from i where i.serie_id = r.id)) \
         from estudo_series r where r.estudo_id = $1 order by r.numero nulls last, r.id",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    let marcas: Vec<Value> = sqlx::query_scalar(marca!(
        "where m.estudo_id = $1 and m.apagada_em is null order by m.criada_em, m.id limit 500"
    ))
    .bind(id)
    .bind(s.usuario)
    .fetch_all(&mut **tx)
    .await?;
    v["series"] = series.into();
    v["marcas"] = marcas.into();
    Ok(v)
}

pub async fn um(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, VerProntuario).await?;
    alcanca(&mut tx, &s, id).await?;
    let v = inteiro(&mut tx, &s, id).await?;
    if let Some(p) = v["paciente"]["id"].as_str().and_then(|p| p.parse().ok()) {
        leu(&mut tx, &s, p).await?;
    }
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(FromRow)]
struct Preso {
    paciente_id: Option<Uuid>,
    versao: i32,
    tirado: bool,
    dito: Value,
}
async fn prende(tx: &mut Tx, s: &Sessao, id: Uuid, versao: i32) -> Resposta<Preso> {
    alcanca(tx, s, id).await?;
    let e: Preso = sqlx::query_as(
        "select paciente_id, versao, tirado_em is not null as tirado, dito from estudos where id = $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if e.versao == versao { Ok(e) } else { Err(Erro::VersaoAntiga) }
}

#[derive(Deserialize)]
pub struct Ligar {
    versao: i32,
    paciente_id: Uuid,
    pedido_id: Option<Uuid>,
    motivo: Option<String>,
    /// A tela já mostrou que o aparelho disse outra pessoa, e quem liga confirmou.
    #[serde(default)]
    confere: bool,
}

/// Dizer de quem é, ou trocar de pessoa. Trocar mexe no prontuário de duas pessoas: pede quem escreve nele, e o motivo.
pub async fn liga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(l): Corpo<Ligar>,
) -> Resposta<Json<Value>> {
    let mut tx = entra_quem_liga(&app, &s).await?;
    let e = prende(&mut tx, &s, id, l.versao).await?;
    if e.tirado {
        return Err(Erro::conflito("exame_tirado", "Este exame foi tirado. Traga de volta antes de ligar."));
    }
    let troca = e.paciente_id.is_some_and(|p| p != l.paciente_id);
    let motivo = if troca {
        s.exige(EditarProntuario)?;
        Some(exige(l.motivo.as_deref().unwrap_or(""), 3, 300, "Motivo")?)
    } else {
        None
    };
    let dela: (String, Option<String>, Option<Dia>) = sqlx::query_as(
        "select nome, nome_social, nascimento from pacientes where id = $1 and junto_de is null",
    )
    .bind(l.paciente_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    // Quem troca de pessoa já escreveu o motivo. Quem diz de quem é pela primeira vez vê a diferença antes.
    if !troca
        && !l.confere
        && let Some(diz) =
            casar::outra_pessoa(&e.dito, [Some(&dela.0), dela.1.as_deref()], dela.2.map(|d| d.0))
    {
        return Err(Erro::conflito("outra_pessoa", diz));
    }
    if l.pedido_id.is_some() {
        sqlx::query("select 1 from imagem_pedidos where id = $1 and paciente_id = $2 and (profissional_id = any($3)) is not true")
            .bind(l.pedido_id)
            .bind(l.paciente_id)
            .bind(nucleo::areas::de_outra(&mut tx, &s).await?.profissionais)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    }
    sqlx::query(
        "update estudos set paciente_id = $2, pedido_id = $3, casou = 'pessoa', casado_em = now(), casado_por = $4, duvida = null, versao = versao + 1 \
         where id = $1",
    )
    .bind(id)
    .bind(l.paciente_id)
    .bind(l.pedido_id)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    let acao = if troca { "trocou" } else { "ligou" };
    let d = json!({ "de": e.paciente_id, "para": l.paciente_id, "motivo": motivo });
    anota(&mut tx, &s, ("imagem", acao), id, d, ("imagem", l.paciente_id)).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "versao": e.versao + 1, "paciente_id": l.paciente_id })))
}

#[derive(Deserialize)]
pub struct ComMotivo {
    versao: i32,
    motivo: String,
}

/// Não é desta pessoa, e ainda não se sabe de quem é: volta a esperar dono.
pub async fn solta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(l): Corpo<ComMotivo>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, EditarProntuario).await?;
    let motivo = exige(&l.motivo, 3, 300, "Motivo")?;
    let e = prende(&mut tx, &s, id, l.versao).await?;
    if e.paciente_id.is_none() {
        return Err(Erro::conflito("ja_sem_dono", "Este exame já está sem dono."));
    }
    sqlx::query(
        "update estudos set paciente_id = null, pedido_id = null, casou = null, casado_em = null, casado_por = null, versao = versao + 1 where id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let d = json!({ "de": e.paciente_id, "motivo": motivo });
    anota(&mut tx, &s, ("imagem", "soltou"), id, d, ("imagem", id)).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "versao": e.versao + 1 })))
}

/// Teste do aparelho, imagem repetida. Some da lista com quem, quando e por quê. Os bytes ficam: prontuário não se apaga.
pub async fn tira(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(l): Corpo<ComMotivo>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, EditarProntuario).await?;
    let motivo = exige(&l.motivo, 3, 300, "Motivo")?;
    let e = prende(&mut tx, &s, id, l.versao).await?;
    if e.tirado {
        return Err(Erro::conflito("exame_tirado", "Este exame já foi tirado."));
    }
    sqlx::query("update estudos set tirado_em = now(), tirado_por = $2, tirado_motivo = $3, versao = versao + 1 where id = $1")
        .bind(id)
        .bind(s.usuario)
        .bind(&motivo)
        .execute(&mut *tx)
        .await?;
    anota(&mut tx, &s, ("imagem", "tirou"), id, json!({ "motivo": motivo }), ("imagem", id)).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "versao": e.versao + 1 })))
}

#[derive(Deserialize)]
pub struct Pedaco {
    /// Do byte `de`, tantos. É assim que o visor pega só os quadros que vai mostrar.
    de: Option<u64>,
    n: Option<u64>,
}

#[derive(FromRow)]
struct Arquivo {
    formato: String,
    tamanho: i64,
    estudo_id: Uuid,
    paciente_id: Option<Uuid>,
}

pub async fn arquivo(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Pedaco>,
) -> Resposta<Response> {
    let mut tx = entra(&app, &s, VerProntuario).await?;
    let a: Arquivo = sqlx::query_as(
        "select i.formato, i.tamanho, i.estudo_id, e.paciente_id from estudo_instancias i \
         join estudos e on e.clinica_id = i.clinica_id and e.id = i.estudo_id where i.id = $1 and i.situacao = 'pronto'",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    alcanca(&mut tx, &s, a.estudo_id).await?;
    if let Some(p) = a.paciente_id {
        leu(&mut tx, &s, p).await?;
    }
    tx.commit().await?;
    let tamanho = u64::try_from(a.tamanho).unwrap_or(0);
    let de = q.de.unwrap_or(0);
    let ate = q.n.map_or(tamanho, |n| de.saturating_add(n)).min(tamanho);
    if de >= ate {
        return Err(Erro::invalido("fora_do_arquivo", "Este pedaço não existe no arquivo."));
    }
    let tipo = match a.formato.as_str() {
        "dicom" => "application/dicom",
        "pdf" => "application/pdf",
        "jpg" => "image/jpeg",
        "png" => "image/png",
        _ => return Err(Erro::Interno("formato".into())),
    };
    let (clinica, passo) = (s.clinica.id, PEDACO as u64);
    // Um pedaço por vez: quem baixa devagar não segura conexão nem memória. O `fuse` é porque a compressão lê de novo
    // depois do fim.
    let pedacos = stream::unfold(de, move |aqui| {
        let app = app.clone();
        async move {
            (aqui < ate).then_some(())?;
            let n = aqui / passo;
            let fim = ate.min((n + 1) * passo);
            let r = le(&app, clinica, id, n, (aqui % passo, fim - aqui)).await;
            // No erro a conexão cai, e o navegador sabe que veio pela metade.
            let segue = if r.is_ok() { fim } else { ate };
            Some((r.map_err(|_| std::io::Error::other("arquivo")), segue))
        }
    });
    let mut r = Body::from_stream(pedacos.fuse()).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(tipo));
    h.insert(header::CONTENT_LENGTH, HeaderValue::from(ate - de));
    // Nunca abre como página: baixa. Se alguém abrir assim mesmo, nada dentro dele roda.
    let nome =
        format!("attachment; filename=\"imagem.{}\"", if a.formato == "dicom" { "dcm" } else { &a.formato });
    h.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&nome).map_err(|_| Erro::Interno("nome do arquivo".into()))?,
    );
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'none'; sandbox"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    Ok(r)
}

async fn le(app: &App, clinica: Uuid, id: Uuid, n: u64, (de, quantos): (u64, u64)) -> Resposta<Vec<u8>> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    let i = |v: u64| i32::try_from(v).map_err(|_| Erro::Interno("pedaço".into()));
    let b: Option<Vec<u8>> = sqlx::query_scalar(
        "select substring(bytes from $3 for $4) from estudo_pedacos where instancia_id = $1 and n = $2",
    )
    .bind(id)
    .bind(i(n)?)
    .bind(i(de + 1)?)
    .bind(i(quantos)?)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    b.filter(|b| b.len() as u64 == quantos).ok_or_else(|| Erro::Interno("falta um pedaço do arquivo".into()))
}
