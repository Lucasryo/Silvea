//! Autorizar, receber a volta, ver, encerrar e assinar no papel desta vez.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use nucleo::{
    App, Erro, Resposta, Sessao, auditoria,
    banco::Tx,
    clinica::DoEndereco,
    erro::Corpo,
    eventos,
    limites::la_fora,
    novo_id,
    saida::Url,
    seguro,
    sessao::{Quem, novo_token, resume},
};
use prestadores::{
    Ligado, anota,
    padrao::{Achado, Ida, Passe, da_casa, volta_em},
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;
use x509_parser::pem::Pem;

use super::{MODULO, assunto, cpf_do_cadastro, larga, outra_pessoa, recado, revogado};
use crate::{
    certificado::{self, Lido},
    certificados::{mascara, recusa},
    chave, conferir,
};

/// O quanto dura, à escolha: uma consulta, um turno ou o dia. Mais que isso a sessão da Silvea não dura.
const HORAS: [i16; 3] = [1, 4, 12];
/// Quanto tempo a pessoa tem para autorizar no celular.
const ESPERA_MIN: i32 = 10;

fn hora(t: OffsetDateTime) -> Option<String> {
    t.format(&Rfc3339).ok()
}

#[derive(sqlx::FromRow)]
struct Agora {
    estado: Option<String>,
    prestador: Option<String>,
    vale_ate: Option<OffsetDateTime>,
    id: Option<Uuid>,
    titular: Option<String>,
    documento: Option<String>,
    emissor: Option<String>,
    certificado_ate: Option<OffsetDateTime>,
    de_quem: Option<String>,
}

async fn mostra(app: &App, tx: &mut Tx, s: &Sessao) -> Resposta<Value> {
    let a: Agora = sqlx::query_as(
        "select n.estado, n.prestador, n.vale_ate, c.id, c.titular, c.documento, c.emissor, c.vale_ate as certificado_ate, c.prestador as de_quem \
         from (select $1::uuid as usuario) u \
         left join assinatura_nuvem n on n.sessao = $2 and n.usuario_id = u.usuario and n.vale_ate > now() \
         left join certificados c on c.usuario_id = u.usuario and c.finalidade = 'nuvem' and c.retirado_em is null",
    )
    .bind(s.usuario)
    .bind(s.resumo_token.as_slice())
    .fetch_one(&mut **tx)
    .await?;
    let l = prestadores::ligados(app, tx).await?;
    let nome = |id: &Option<String>| id.as_deref().and_then(prestadores::acha).map(|p| p.nome);
    Ok(json!({
        "prestadores": l.iter().map(|l| json!({ "id": l.qual.id, "nome": l.qual.nome, "como": l.qual.como })).collect::<Vec<_>>(),
        "horas": HORAS,
        "estado": a.estado.as_deref().unwrap_or("nenhuma"),
        "prestador": a.prestador,
        "nome": nome(&a.prestador),
        "vale_ate": a.vale_ate.and_then(hora),
        "certificado": a.id.map(|id| json!({
            "id": id, "titular": a.titular, "documento": a.documento, "emissor": a.emissor,
            "vale_ate": a.certificado_ate.and_then(hora), "prestador": a.de_quem, "nome": nome(&a.de_quem),
        })),
    }))
}

/// `GET /eu/nuvem`.
pub async fn ve(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let v = mostra(&app, &mut tx, &s).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Comeco {
    prestador: String,
    horas: i16,
}

/// `POST /eu/nuvem`: diz para onde ir. Nada vale antes da volta.
pub async fn comeca(
    State(app): State<App>,
    Quem(s): Quem,
    h: HeaderMap,
    Corpo(c): Corpo<Comeco>,
) -> Resposta<Json<Value>> {
    app.exige_modulo(&s, MODULO).await?;
    let cofre = chave::cofre(&app)?;
    if !HORAS.contains(&c.horas) {
        return Err(Erro::invalido("horas_invalidas", "Escolha por quanto tempo vale a autorização."));
    }
    let mut tx = app.tx(&s).await?;
    let l = prestadores::ligados(&app, &mut tx).await?;
    let l = l.into_iter().find(|l| l.qual.id == c.prestador).ok_or(Erro::NaoEncontrado)?;
    let cpf = cpf_do_cadastro(&mut tx, &s).await?.ok_or_else(|| {
        Erro::conflito(
            "falta_cpf",
            "Ponha o seu CPF no cadastro, em Minha conta. É com ele que se confere de quem é o certificado.",
        )
    })?;
    // O endereço por onde a pessoa entrou é o da volta: é nele que está a sessão dela.
    let no_nosso = h.get(header::HOST).and_then(|v| v.to_str().ok()).is_some_and(|v| {
        let v = v.rsplit_once(':').map_or(v, |(n, _)| n);
        v.eq_ignore_ascii_case(&format!("{}.{}", s.clinica.slug, app.config.dominio_base))
    });
    let (sorte, _) = novo_token()?;
    let (verifica, _) = novo_token()?;
    let estado = format!("{}.{}.{sorte}", s.clinica.slug, if no_nosso { "s" } else { "d" });
    let vai = l.ida(&Ida {
        volta: &volta_em(&app, &h),
        estado: &estado,
        verifica: &verifica,
        segundos: i64::from(c.horas) * 3600,
        cpf: &cpf,
    })?;
    larga(&app, &mut tx, &s).await?;
    let ate: OffsetDateTime = sqlx::query_scalar(
        "insert into assinatura_nuvem (clinica_id, sessao, usuario_id, estado, prestador, horas, estado_resumo, verifica, vale_ate) \
         values ($1, $2, $3, 'pedida', $4, $5, $6, $7, now() + make_interval(mins => $8)) returning vale_ate",
    )
    .bind(s.clinica.id)
    .bind(s.resumo_token.as_slice())
    .bind(s.usuario)
    .bind(l.qual.id)
    .bind(c.horas)
    .bind(resume(&estado).as_slice())
    .bind(cofre.fecha(&assunto(&s, "verifica"), verifica.as_bytes())?)
    .bind(ESPERA_MIN)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "vai": vai, "espera_ate": hora(ate) })))
}

type Pergunta = Query<HashMap<String, String>>;

/// `GET /nuvem/volta`, o endereço que se cadastra no prestador. É um só para todas as clínicas: lê no estado de qual se
/// trata e manda para lá. Só leva a endereço nosso, e não decide nada.
pub async fn repassa(State(app): State<App>, h: HeaderMap, Query(q): Pergunta) -> Response {
    let Some(onde) = destino(&app, &h, &q).await else {
        let m = (StatusCode::BAD_REQUEST, "Este endereço só recebe a volta de quem autoriza uma assinatura.");
        return m.into_response();
    };
    (StatusCode::SEE_OTHER, [(header::LOCATION, onde), (header::REFERRER_POLICY, sem_rastro())])
        .into_response()
}

fn sem_rastro() -> HeaderValue {
    HeaderValue::from_static("no-referrer")
}

async fn destino(app: &App, h: &HeaderMap, q: &HashMap<String, String>) -> Option<HeaderValue> {
    let estado = q.get("state")?;
    let partes: Vec<&str> = estado.split('.').collect();
    let [slug, porta, sorte] = partes[..] else { return None };
    let certo = (1..=40).contains(&slug.len())
        && slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && sorte.len() == 64
        && sorte.bytes().all(|b| b.is_ascii_hexdigit());
    if !certo {
        return None;
    }
    let c = app.clinica_do_endereco(format!("{slug}.{}", app.config.dominio_base)).await.ok()??;
    let base = if porta == "d" {
        let mut tx = app.tx_da_clinica(c.id).await.ok()?;
        let d: Option<String> = sqlx::query_scalar("select dominio from clinicas where id = $1")
            .bind(c.id)
            .fetch_one(&mut *tx)
            .await
            .ok()?;
        tx.commit().await.ok()?;
        format!("http{}://{}", if app.config.cookie_seguro { "s" } else { "" }, d?)
    } else {
        da_casa(app, h, Some(&c.slug))
    };
    let mut u: Url = format!("{base}/api/v1/eu/nuvem/volta").parse().ok()?;
    for nome in ["state", "code", "error"] {
        if let Some(v) = q.get(nome).filter(|v| v.len() <= 2048) {
            u.query_pairs_mut().append_pair(nome, v);
        }
    }
    HeaderValue::from_str(u.as_str()).ok()
}

/// `GET /eu/nuvem/volta`: a página em que a pessoa cai depois do celular. Funciona sem JavaScript, em aba própria.
pub async fn volta(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    quem: Result<Quem, Erro>,
    h: HeaderMap,
    Query(q): Pergunta,
) -> Response {
    let foi = match quem {
        Ok(Quem(s)) => Box::pin(recebe(&app, &s, &h, &q)).await,
        Err(e) => Err(e),
    };
    let (st, titulo, texto, sub) = match foi {
        Ok(t) => (StatusCode::OK, "Pronto".to_owned(), t, "vale"),
        Err(Erro::SemSessao) => (
            StatusCode::UNAUTHORIZED,
            "Entre de novo".to_owned(),
            "A sua sessão na Silvea acabou, ou é outro navegador. Nada foi autorizado: entre e autorize outra vez.".to_owned(),
            "nao",
        ),
        Err(Erro::Conflito { mensagem, .. } | Erro::Invalido { mensagem, .. }) => {
            (StatusCode::CONFLICT, "Não foi desta vez".to_owned(), mensagem, "nao")
        }
        Err(e) => {
            let st = e.into_response().status();
            (st, "Não foi desta vez".to_owned(), "Nada foi autorizado. Volte à Silvea e tente de novo.".to_owned(), "nao")
        }
    };
    let miolo = format!(
        "<div class=\"selo {sub}\"><b>{titulo}</b><p>{}</p></div><a class=\"botao\" href=\"/\">Voltar para a Silvea</a>\
         <p class=\"fino\">Se a Silvea continua aberta em outra aba, pode fechar esta.</p>",
        seguro(&texto)
    );
    conferir::pagina_da_casa(&c, st, "Assinatura pelo celular", "Autorização para assinar.", &miolo)
}

#[derive(sqlx::FromRow)]
struct Pedida {
    prestador: String,
    horas: i16,
    verifica: Vec<u8>,
}

async fn recebe(app: &App, s: &Sessao, h: &HeaderMap, q: &HashMap<String, String>) -> Resposta<String> {
    app.exige_modulo(s, MODULO).await?;
    let velho = || {
        Erro::conflito(
            "pedido_velho",
            "Este pedido não vale mais, ou já foi usado. Nada foi autorizado. Volte à Silvea e autorize de novo.",
        )
    };
    let estado = q.get("state").ok_or_else(velho)?;
    let mut tx = app.tx(s).await?;
    // Uma vez só: quem repete a volta não acha mais nada. Estado errado não gasta o pedido certo.
    let p: Pedida = sqlx::query_as(
        "delete from assinatura_nuvem where sessao = $1 and usuario_id = $2 and estado = 'pedida' and estado_resumo = $3 \
           and vale_ate > now() returning prestador, horas, verifica",
    )
    .bind(s.resumo_token.as_slice())
    .bind(s.usuario)
    .bind(resume(estado).as_slice())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(velho)?;
    let cpf = cpf_do_cadastro(&mut tx, s).await?.ok_or_else(outra_pessoa)?;
    let l = prestadores::ligados(app, &mut tx).await?;
    tx.commit().await?;
    let l = l.into_iter().find(|l| l.qual.id == p.prestador).ok_or_else(velho)?;
    let Some(codigo) = q.get("code").filter(|_| !q.contains_key("error")) else {
        return Err(Erro::conflito(
            "nuvem_recusada",
            format!(
                "A autorização não foi dada no {}. Nada mudou. Se foi sem querer, volte à Silvea e tente de novo.",
                l.qual.nome
            ),
        ));
    };
    let verifica = app.cofre()?.abre(&assunto(s, "verifica"), &p.verifica)?;
    let verifica = String::from_utf8(verifica).map_err(|_| Erro::Interno("prova da nuvem".into()))?;
    let foi = la_fora(l.troca(app, codigo, &verifica, &volta_em(app, h), &cpf)).await;
    anota(app, s.clinica.id, l.qual, foi.as_ref().err().copied()).await;
    let passe = foi.map_err(|t| recado(l.qual, t))?.map_err(|_| outra_pessoa())?;
    match Box::pin(guarda(app, s, &l, &passe, p.horas, &cpf)).await {
        Ok(ate) => Ok(format!(
            "O {} assina por você nesta entrada até {ate}. Cada papel ainda pede o seu PIN. Saiu da Silvea, acaba na hora.",
            l.qual.nome
        )),
        Err(e) => {
            la_fora(l.solta(app, &passe.texto)).await;
            Err(e)
        }
    }
}

struct Escolhido {
    apelido: String,
    lido: Lido,
    cadeia: Vec<Vec<u8>>,
}

/// O certificado desta pessoa, que assina e está em dia. Havendo mais de um, o que dura mais.
fn escolhe(l: Vec<Achado>, cpf: &str) -> Resposta<Escolhido> {
    let agora = OffsetDateTime::now_utc();
    let (mut melhor, mut porque): (Option<Escolhido>, Option<Erro>) = (None, None);
    for a in l.into_iter().take(20) {
        let mut ders: Vec<Vec<u8>> =
            Pem::iter_from_buffer(a.pem.as_bytes()).filter_map(Result::ok).map(|p| p.contents).collect();
        if ders.is_empty() || a.apelido.chars().count() > 300 {
            continue;
        }
        let folha = ders.remove(0);
        let Ok(lido) = certificado::le(&folha) else { continue };
        if lido.cnpj.is_some() || lido.cpf.as_deref() != Some(cpf) {
            porque.get_or_insert_with(outra_pessoa);
            continue;
        }
        let cadeia = match certificado::cadeia(&folha, &ders, agora)
            .and_then(|c| certificado::serve_a_chave(&folha).map(|()| c))
        {
            Ok(c) => c,
            Err(e) => {
                porque = Some(recusa(&e));
                continue;
            }
        };
        if melhor.as_ref().is_none_or(|m| m.lido.vale_ate < lido.vale_ate) {
            melhor = Some(Escolhido { apelido: a.apelido, lido, cadeia });
        }
    }
    melhor.ok_or_else(|| {
        porque.unwrap_or_else(|| {
            Erro::conflito(
                "sem_certificado",
                "Não achamos um certificado seu nesta autorização. Nada foi autorizado.",
            )
        })
    })
}

/// Confere o certificado e guarda a autorização. Devolve até que horas vale, na hora da clínica.
async fn guarda(app: &App, s: &Sessao, l: &Ligado, passe: &Passe, horas: i16, cpf: &str) -> Resposta<String> {
    let achados = la_fora(l.certificados(app, &passe.texto)).await;
    if let Err(t) = achados {
        anota(app, s.clinica.id, l.qual, Some(t)).await;
    }
    let achados = achados.map_err(|t| recado(l.qual, t))?;
    let e = escolhe(achados, cpf)?;
    revogado::confere(app, &e.cadeia).await?;
    let fechado = app.cofre()?.fecha(&assunto(s, "passe"), passe.texto.as_bytes())?;
    let segundos = passe.segundos.min(i64::from(horas) * 3600);
    let mut tx = app.tx(s).await?;
    let vivo: Option<(Uuid, bool)> = sqlx::query_as(
        "select id, serie = $2 and prestador = $3 and cadeia[1] = $4 from certificados \
         where usuario_id = $1 and finalidade = 'nuvem' and retirado_em is null for update",
    )
    .bind(s.usuario)
    .bind(&e.lido.serie)
    .bind(l.qual.id)
    .bind(e.cadeia.first())
    .fetch_optional(&mut *tx)
    .await?;
    let id = match vivo {
        Some((id, true)) => id,
        outro => {
            if let Some((velho, _)) = outro {
                retira(&mut tx, velho).await?;
            }
            let id = novo_id();
            sqlx::query(
                "insert into certificados (clinica_id, id, finalidade, usuario_id, titular, documento, emissor, serie, vale_de, \
                     vale_ate, cadeia, posto_por, prestador) values ($1, $2, 'nuvem', $3, $4, $5, $6, $7, $8, $9, $10, $3, $11)",
            )
            .bind(s.clinica.id)
            .bind(id)
            .bind(s.usuario)
            .bind(&e.lido.titular)
            .bind(mascara(&e.lido))
            .bind(&e.lido.emissor)
            .bind(&e.lido.serie)
            .bind(e.lido.vale_de)
            .bind(e.lido.vale_ate)
            .bind(&e.cadeia)
            .bind(l.qual.id)
            .execute(&mut *tx)
            .await?;
            id
        }
    };
    // Nunca passa do fim da sessão, nem do que o prestador deu, nem do que a pessoa escolheu.
    let ate: Option<String> = sqlx::query_scalar(
        "with foi as (insert into assinatura_nuvem (clinica_id, sessao, usuario_id, estado, prestador, passe, certificado_id, apelido, vale_ate) \
           select s.clinica_id, s.token_hash, s.usuario_id, 'viva', $3, $4, $5, $6, least(now() + make_interval(secs => $7), s.expira_em) \
             from sessoes s where s.token_hash = $1 and s.usuario_id = $2 and s.expira_em > now() \
           on conflict (clinica_id, sessao) do update set estado = 'viva', prestador = excluded.prestador, passe = excluded.passe, \
             certificado_id = excluded.certificado_id, apelido = excluded.apelido, vale_ate = excluded.vale_ate, \
             horas = null, estado_resumo = null, verifica = null, criada_em = now() \
           returning vale_ate) \
         select to_char(vale_ate at time zone $8, 'HH24:MI') from foi",
    )
    .bind(s.resumo_token.as_slice())
    .bind(s.usuario)
    .bind(l.qual.id)
    .bind(fechado)
    .bind(id)
    .bind(&e.apelido)
    .bind(f64::from(i32::try_from(segundos).unwrap_or(i32::MAX)))
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut *tx)
    .await?;
    let ate = ate.ok_or(Erro::SemSessao)?;
    let d = json!({ "prestador": l.qual.nome, "ate": ate, "serie": e.lido.serie });
    auditoria::registra(&mut tx, s, "autorizou_nuvem", "certificado", Some(id), Some(d)).await?;
    eventos::publica(&mut tx, s.clinica.id, "certificado", id, 1).await?;
    tx.commit().await?;
    Ok(ate)
}

async fn retira(tx: &mut Tx, id: Uuid) -> Resposta<()> {
    sqlx::query("update certificados set retirado_em = now(), versao = versao + 1 where id = $1 and finalidade = 'nuvem'")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Encerrar {
    /// Não usar mais este certificado: a próxima assinatura volta a ser como era antes dele.
    #[serde(default)]
    esquece: bool,
}

/// `DELETE /eu/nuvem`: acaba agora. Não pede PIN: é só tirar poder de si.
pub async fn encerra(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Encerrar>,
) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let mut mudou = larga(&app, &mut tx, &s).await?;
    let id: Option<Uuid> = sqlx::query_scalar(
        "select id from certificados where usuario_id = $1 and finalidade = 'nuvem' and retirado_em is null for update",
    )
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(id) = id.filter(|_| e.esquece) {
        // O que outra sessão autorizou com ele também acaba.
        sqlx::query("delete from assinatura_nuvem where certificado_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        retira(&mut tx, id).await?;
        mudou = true;
    }
    if mudou {
        let acao = if e.esquece { "tirou_certificado" } else { "parou_nuvem" };
        auditoria::registra(&mut tx, &s, acao, "certificado", id, None).await?;
        if let Some(id) = id {
            eventos::publica(&mut tx, s.clinica.id, "certificado", id, 0).await?;
        }
    }
    let v = mostra(&app, &mut tx, &s).await?;
    tx.commit().await?;
    Ok(Json(v))
}

/// `POST /eu/nuvem/papel`: nesta entrada, o papel sai com a linha para assinar à mão. Autorizar de novo desfaz.
pub async fn no_papel(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    larga(&app, &mut tx, &s).await?;
    sqlx::query(
        "insert into assinatura_nuvem (clinica_id, sessao, usuario_id, estado, vale_ate) \
         select clinica_id, token_hash, usuario_id, 'papel', expira_em from sessoes where token_hash = $1",
    )
    .bind(s.resumo_token.as_slice())
    .execute(&mut *tx)
    .await?;
    auditoria::registra(&mut tx, &s, "assina_no_papel", "certificado", None, None).await?;
    let v = mostra(&app, &mut tx, &s).await?;
    tx.commit().await?;
    Ok(Json(v))
}
