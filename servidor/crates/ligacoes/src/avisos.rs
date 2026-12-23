//! Avisos para outros sistemas: quem ouve o quê, para onde vai e o que já foi. A fila nasce no banco, junto da mudança;
//! quem entrega é `envio`.

use std::time::Duration;

use axum::{Json, extract::State, http::StatusCode};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use nucleo::{
    App, Erro, Resposta,
    banco::Tx,
    cofre::Cofre,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    saida::{self, Url},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    comum::{Hora, Linha, PAGINA, anota, entra, exige, fim, registra},
    envio,
};

pub const PREFIXO: &str = "whsec_";

/// O que dá para ouvir, e como se chama no registro. A lista do banco é a mesma, e um teste compara.
pub const EVENTOS: &[(&str, &str)] = &[
    ("horario.marcado", "Horário marcado"),
    ("horario.mudou", "Horário mudou"),
    ("horario.confirmado", "Horário confirmado"),
    ("horario.desmarcado", "Horário desmarcado"),
    ("paciente.chegou", "Paciente chegou"),
    ("atendimento.encerrado", "Atendimento encerrado"),
    ("paciente.criado", "Paciente criado"),
    ("pagamento.recebido", "Pagamento recebido"),
    ("pagamento.devolvido", "Pagamento devolvido"),
    ("contato.criado", "Contato novo"),
    ("opiniao.recebida", "Opinião recebida"),
    ("documento.emitido", "Documento emitido"),
];

#[must_use]
pub fn nome_do_evento(tipo: &str) -> &'static str {
    EVENTOS.iter().find(|e| e.0 == tipo).map_or("Aviso desfeito", |e| e.1)
}

pub fn assunto(clinica: Uuid, id: Uuid, o_que: &str) -> String {
    format!("aviso/{clinica}/{id}/{o_que}")
}

fn novo_segredo() -> Resposta<String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| Erro::Interno(format!("sorteio: {e}")))?;
    Ok(format!("{PREFIXO}{}", STANDARD.encode(b)))
}

/// O começo e o fim do endereço. O meio costuma ser a senha dele.
fn dica(u: &Url) -> String {
    let host = u.host_str().unwrap_or_default();
    let resto = format!("{}{}", u.path(), u.query().map(|q| format!("?{q}")).unwrap_or_default());
    let f = fim(&resto);
    if f.is_empty() {
        format!("{host}{}", if resto.len() > 1 { "/..." } else { "" })
    } else {
        format!("{host}/...{f}")
    }
    .chars()
    .take(160)
    .collect()
}

#[derive(Serialize, FromRow)]
pub struct Item {
    id: Uuid,
    nome: String,
    #[sqlx(rename = "dica")]
    endereco: String,
    eventos: Vec<String>,
    leva_contato: bool,
    ativo: bool,
    desligado_porque: Option<String>,
    falhando_desde: Option<Hora>,
    /// Até quando o segredo antigo também assina.
    antigo_ate: Option<Hora>,
    quem: String,
    criado_em: Hora,
    certas: i64,
    erradas: i64,
    esperando: i64,
    versao: i32,
}

macro_rules! item {
    ($depois:literal) => {
        concat!(
            "select a.id, a.nome, a.dica, a.eventos, a.leva_contato, a.ativo, a.desligado_porque, a.falhando_desde, \
                    case when a.antigo_ate > now() then a.antigo_ate end as antigo_ate, u.nome as quem, a.criado_em, a.versao, e.* \
             from ligacoes_avisos a join usuarios u on u.clinica_id = a.clinica_id and u.id = a.criado_por, \
             lateral (select count(*) filter (where situacao = 'certa') as certas, count(*) filter (where situacao = 'errada') as erradas, \
                             count(*) filter (where situacao in ('espera', 'mandando')) as esperando \
                      from (select x.situacao from ligacoes_entregas x where x.clinica_id = a.clinica_id and x.aviso_id = a.id \
                              and x.aconteceu_em > now() - interval '24 hours' order by x.id desc limit 1000) z) e ",
            $depois
        )
    };
}

async fn le(tx: &mut Tx, id: Uuid) -> Resposta<Item> {
    sqlx::query_as(item!("where a.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Item> = sqlx::query_as(item!("order by a.id desc limit 100")).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    let eventos: Vec<Value> = EVENTOS.iter().map(|(id, nome)| json!({ "id": id, "nome": nome })).collect();
    Ok(Json(json!({ "itens": itens, "eventos": eventos })))
}

/// Endereço que aponta para a rede de dentro já é recusado na hora de salvar, e de novo a cada envio.
async fn endereco(app: &App, t: &str) -> Resposta<Url> {
    let u = saida::le_endereco(t, saida::solto(app))?;
    match saida::acha(&u, saida::solto(app), Duration::from_secs(4)).await {
        Ok(_) => Ok(u),
        Err(m) => Err(Erro::invalido("endereco_invalido", format!("Não dá para usar: {m}."))),
    }
}

fn eventos(mut l: Vec<String>) -> Resposta<Vec<String>> {
    l.sort_unstable();
    l.dedup();
    if l.is_empty() || !l.iter().all(|e| EVENTOS.iter().any(|x| x.0 == e)) {
        return Err(Erro::invalido("eventos_invalidos", "Escolha do que avisar."));
    }
    Ok(l)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Novo {
    id: Option<Uuid>,
    nome: String,
    endereco: String,
    eventos: Vec<String>,
    #[serde(default)]
    leva_contato: bool,
    pin: String,
}

fn com_segredo(item: Item, segredo: Option<String>) -> Resposta<Json<Value>> {
    let mut v = serde_json::to_value(item).map_err(|e| Erro::Interno(e.to_string()))?;
    v["segredo"] = segredo.map_or(Value::Null, Value::from);
    Ok(Json(v))
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    entra(&app, &s).await?;
    let nome = exige(&n.nome, 2, 60, "Nome")?;
    let eventos = eventos(n.eventos)?;
    let cofre = app.cofre()?;
    let u = endereco(&app, &n.endereco).await?;
    app.exige_pin(&s, &n.pin).await?;
    let id = n.id.unwrap_or_else(novo_id);
    let segredo = novo_segredo()?;
    let mut tx = app.tx(&s).await?;
    let novo = sqlx::query(
        "insert into ligacoes_avisos (clinica_id, id, nome, endereco, dica, eventos, leva_contato, segredo, criado_por) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9) on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&nome)
    .bind(cofre.fecha(&assunto(s.clinica.id, id, "endereco"), u.as_str().as_bytes())?)
    .bind(dica(&u))
    .bind(&eventos)
    .bind(n.leva_contato)
    .bind(cofre.fecha(&assunto(s.clinica.id, id, "segredo"), segredo.as_bytes())?)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        > 0;
    if novo {
        anota(
            &mut tx,
            &s,
            "criou",
            "aviso_fora",
            Some(id),
            json!({ "nome": nome, "eventos": eventos, "leva_contato": n.leva_contato }),
        )
        .await?;
    }
    let item = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, com_segredo(item, novo.then_some(segredo))?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Muda {
    versao: i32,
    nome: Option<String>,
    endereco: Option<String>,
    eventos: Option<Vec<String>>,
    leva_contato: Option<bool>,
    ativo: Option<bool>,
    /// Só para trocar o destino ou passar a mandar nome e telefone.
    pin: Option<String>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Muda>,
) -> Resposta<Json<Item>> {
    entra(&app, &s).await?;
    let nome = m.nome.as_deref().map(|n| exige(n, 2, 60, "Nome")).transpose()?;
    let eventos = m.eventos.map(eventos).transpose()?;
    let u = match m.endereco.as_deref() {
        Some(t) => Some(endereco(&app, t).await?),
        None => None,
    };
    if u.is_some() || m.leva_contato == Some(true) {
        let pin = m.pin.as_deref().ok_or_else(|| Erro::invalido("falta_pin", "Confirme com o seu PIN."))?;
        app.exige_pin(&s, pin).await?;
    }
    let fechado = match &u {
        Some(u) => Some(app.cofre()?.fecha(&assunto(s.clinica.id, id, "endereco"), u.as_str().as_bytes())?),
        None => None,
    };
    let mut tx = app.tx(&s).await?;
    // Ligou de novo, ou mudou o destino: a conta dos cinco dias recomeça.
    let mudou = sqlx::query(
        "update ligacoes_avisos set nome = coalesce($3, nome), endereco = coalesce($4, endereco), dica = coalesce($5, dica), \
             eventos = coalesce($6, eventos), leva_contato = coalesce($7, leva_contato), ativo = coalesce($8, ativo), \
             falhando_desde = case when $8 or $4 is not null then null else falhando_desde end, \
             desligado_porque = case when $8 then null else desligado_porque end, versao = versao + 1 \
         where id = $1 and versao = $2",
    )
    .bind(id)
    .bind(m.versao)
    .bind(&nome)
    .bind(fechado)
    .bind(u.as_ref().map(dica))
    .bind(&eventos)
    .bind(m.leva_contato)
    .bind(m.ativo)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let item = le(&mut tx, id).await?;
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let detalhe = json!({ "nome": item.nome, "mudou_endereco": u.is_some(), "eventos": eventos, "leva_contato": m.leva_contato, "ativo": m.ativo });
    anota(&mut tx, &s, "mudou", "aviso_fora", Some(id), detalhe).await?;
    tx.commit().await?;
    Ok(Json(item))
}

/// Leva junto a fila e a história dele.
pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let nome: String = sqlx::query_scalar("delete from ligacoes_avisos where id = $1 returning nome")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    anota(&mut tx, &s, "apagou", "aviso_fora", Some(id), json!({ "nome": nome })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(FromRow)]
pub struct Fechado {
    pub endereco: Vec<u8>,
    pub segredo: Vec<u8>,
    pub segredo_antigo: Option<Vec<u8>>,
}
pub struct Aberto {
    pub endereco: Url,
    pub segredos: Vec<String>,
}
impl Fechado {
    pub fn abre(&self, cofre: &Cofre, clinica: Uuid, id: Uuid, solto: bool) -> Resposta<Aberto> {
        let texto = |o: &str, b: &[u8]| {
            String::from_utf8(cofre.abre(&assunto(clinica, id, o), b)?)
                .map_err(|_| Erro::Interno("cofre com texto torto".into()))
        };
        let mut segredos = vec![texto("segredo", &self.segredo)?];
        if let Some(a) = &self.segredo_antigo {
            segredos.push(texto("segredo", a)?);
        }
        Ok(Aberto { endereco: saida::le_endereco(&texto("endereco", &self.endereco)?, solto)?, segredos })
    }
}

/// Manda um aviso de teste agora, assinado como os outros, e conta o que houve. Não passa pela fila.
pub async fn testa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let f: Fechado = sqlx::query_as(
        "select endereco, segredo, case when antigo_ate > now() then segredo_antigo end as segredo_antigo from ligacoes_avisos where id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    let a = f.abre(app.cofre()?, s.clinica.id, id, saida::solto(&app))?;
    let corpo = json!({ "type": "aviso.teste", "timestamp": Hora(OffsetDateTime::now_utc()), "data": { "aviso_id": id } }).to_string();
    let r = envio::posta(&app, a.endereco, &a.segredos, novo_id(), corpo).await;
    let (certa, status, ms, erro) = envio::que_foi(&r);
    let mut tx = app.tx(&s).await?;
    let linha = Linha {
        ligacao: "avisos",
        sentido: "saiu",
        o_que: "Aviso de teste",
        certa,
        status,
        ms,
        erro: erro.as_deref(),
    };
    registra(&mut tx, s.clinica.id, linha).await?;
    tx.commit().await?;
    let achou = !matches!(r, Err(saida::Falha::Endereco(_)));
    let respondeu = r.is_ok();
    let texto = erro.clone().unwrap_or_else(|| "Chegou, e o outro lado respondeu que recebeu.".into());
    Ok(Json(json!({ "certo": certa, "texto": texto, "passos": [
        { "nome": "Endereço", "certo": achou, "texto": if achou { "Encontrado, com https." } else { "Não foi encontrado na internet." } },
        { "nome": "Resposta", "certo": respondeu, "texto": match (&r, ms) {
            (Ok(v), Some(ms)) => format!("Respondeu {} em {ms} ms.", v.status),
            _ if matches!(r, Err(saida::Falha::Demorou)) => "Não respondeu em 10 segundos.".into(),
            _ => "Não respondeu.".into() } },
        { "nome": "Aceitou", "certo": certa, "texto": if certa { "O aviso foi aceito." } else { "Para aceitar, o outro lado responde com um número de 200 a 299." } },
    ] })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pin: String,
}

/// Segredo novo. Por um dia os dois assinam, e quem recebe troca sem perder aviso.
pub async fn troca_segredo(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(p): Corpo<Pin>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    app.exige_pin(&s, &p.pin).await?;
    let segredo = novo_segredo()?;
    let fechado = app.cofre()?.fecha(&assunto(s.clinica.id, id, "segredo"), segredo.as_bytes())?;
    let mut tx = app.tx(&s).await?;
    let trocou = sqlx::query(
        "update ligacoes_avisos set segredo_antigo = segredo, antigo_ate = now() + interval '24 hours', segredo = $2, versao = versao + 1 where id = $1",
    )
    .bind(id)
    .bind(fechado)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if trocou == 0 {
        return Err(Erro::NaoEncontrado);
    }
    let item = le(&mut tx, id).await?;
    anota(&mut tx, &s, "trocou_segredo", "aviso_fora", Some(id), json!({ "nome": item.nome })).await?;
    tx.commit().await?;
    com_segredo(item, Some(segredo))
}

#[derive(Serialize, FromRow)]
struct Entrega {
    id: Uuid,
    quando: Hora,
    tipo: String,
    #[sqlx(skip)]
    o_que: &'static str,
    situacao: String,
    status: Option<i16>,
    ms: Option<i32>,
    tentativa: i16,
    erro: Option<String>,
    proxima_em: Option<Hora>,
}

#[derive(Deserialize)]
pub struct Pagina {
    cursor: Option<Uuid>,
}

pub async fn entregas(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Pagina>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    le(&mut tx, id).await?;
    let mut l: Vec<Entrega> = sqlx::query_as(
        "select id, aconteceu_em as quando, tipo, case situacao when 'mandando' then 'espera' else situacao end as situacao, status, ms, tentativa, erro, proxima_em \
         from ligacoes_entregas where aviso_id = $1 and ($2::uuid is null or id < $2) order by id desc limit 51",
    )
    .bind(id)
    .bind(q.cursor)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mais = l.len() > PAGINA as usize;
    l.truncate(PAGINA as usize);
    for e in &mut l {
        e.o_que = nome_do_evento(&e.tipo);
    }
    let cursor = l.last().filter(|_| mais).map(|e| e.id);
    Ok(Json(json!({ "itens": l, "cursor": cursor })))
}

/// Vai de novo agora, com o mesmo id: quem recebe sabe que é a mesma notícia. O que a pessoa desfez não vai.
pub async fn reenvia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let (situacao, ativo): (String, bool) = sqlx::query_as(
        "select e.situacao, a.ativo from ligacoes_entregas e join ligacoes_avisos a on a.clinica_id = e.clinica_id and a.id = e.aviso_id where e.id = $1 for update of e",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if situacao == "retirada" {
        return Err(Erro::conflito(
            "foi_desfeito",
            "O que este aviso contava foi desfeito. Não há o que mandar.",
        ));
    }
    if !ativo {
        return Err(Erro::conflito(
            "aviso_desligado",
            "Este aviso está desligado. Ligue antes de mandar de novo.",
        ));
    }
    if situacao != "mandando" {
        sqlx::query(
            "update ligacoes_entregas set situacao = 'espera', tentativa = 0, proxima_em = now(), mandando_ate = null, terminou_em = null where id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
        anota(&mut tx, &s, "reenviou", "aviso_fora", Some(id), json!({})).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::ACCEPTED)
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_dica_nao_entrega_o_endereco() {
        let d = |u: &str| dica(&u.parse().unwrap());
        assert_eq!(
            d("https://hooks.exemplo.com/services/T0AB/B1CD/segredo-comprido"),
            "hooks.exemplo.com/...rido"
        );
        assert_eq!(d("https://exemplo.com/abc?k=1"), "exemplo.com/...");
        assert_eq!(d("https://exemplo.com"), "exemplo.com");
    }
}
