//! A imagem que chega da Ponte. O arquivo passa em pedaços: cada um é somado, lido e gravado, e sai da memória. No fim o
//! sha256 é conferido, o que o arquivo diz de si vira exame, e ele acha o dono ou espera em "Chegou sem dono".

use std::{
    collections::HashMap,
    path::Path as Caminho,
    sync::{LazyLock, Mutex, PoisonError},
    time::Duration,
};

use axum::{
    Json,
    body::{Body, BodyDataStream},
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
};
use futures_util::StreamExt as _;
use nucleo::{App, Erro, Resposta, auditoria, banco::Tx, eventos, novo_id};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use time::{OffsetDateTime, UtcOffset};
use uuid::Uuid;

use crate::{
    casar::{self, Casou, Dito, simples},
    comum::{corta, recusa},
    dicom::{Leitor, Lido, Ruim},
    ponte::DaPonte,
};

pub const MAIOR: u64 = 512 << 20;
/// Meio mega: enche rápido, cabe na memória e uma transação grava em milissegundos.
pub const PEDACO: usize = 512 << 10;
/// Internet de consultório é lenta: o que vale não é o total, é não ficar parada.
const PARADA: Duration = Duration::from_secs(60);
const NO_SERVIDOR: usize = 16;
const POR_CLINICA: usize = 4;

static CHEGANDO: LazyLock<Mutex<HashMap<Uuid, usize>>> = LazyLock::new(Mutex::default);
struct Vaga(Uuid);
impl Vaga {
    fn pega(clinica: Uuid) -> Option<Self> {
        let mut m = CHEGANDO.lock().unwrap_or_else(PoisonError::into_inner);
        if m.values().sum::<usize>() >= NO_SERVIDOR || m.get(&clinica).copied().unwrap_or(0) >= POR_CLINICA {
            return None;
        }
        *m.entry(clinica).or_default() += 1;
        Some(Self(clinica))
    }
}
impl Drop for Vaga {
    fn drop(&mut self) {
        let mut m = CHEGANDO.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(n) = m.get_mut(&self.0) {
            *n -= 1;
            if *n == 0 {
                m.remove(&self.0);
            }
        }
    }
}

#[derive(Deserialize)]
pub struct Etiqueta {
    origem: String,
    aparelho: Option<String>,
    nome: Option<String>,
    pasta: Option<String>,
}

/// Definitivo: a Ponte não manda de novo.
fn nao_serve(t: impl Into<String>) -> Erro {
    Erro::invalido("arquivo_recusado", t)
}

/// Pelo começo do conteúdo. O que o pedido diz que é não conta.
fn formato(b: &[u8]) -> Option<&'static str> {
    if b.get(128..132) == Some(b"DICM") {
        Some("dicom")
    } else if b.starts_with(b"%PDF-") {
        Some("pdf")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else {
        None
    }
}

struct Partes {
    de: BodyDataStream,
    sobra: Vec<u8>,
    total: u64,
}
impl Partes {
    async fn rede(&mut self) -> Resposta<Option<axum::body::Bytes>> {
        let cortou = || recusa(400, "envio_cortado", "O envio parou no meio.", None);
        let b = tokio::time::timeout(PARADA, self.de.next()).await.map_err(|_| cortou())?;
        let Some(b) = b else { return Ok(None) };
        let b = b.map_err(|_| cortou())?;
        self.total += b.len() as u64;
        if self.total > MAIOR {
            return Err(recusa(413, "arquivo_grande", "O arquivo passa de 512 MB.", None));
        }
        Ok(Some(b))
    }
    async fn proxima(&mut self) -> Resposta<Option<Vec<u8>>> {
        while self.sobra.len() < PEDACO {
            let Some(b) = self.rede().await? else { break };
            self.sobra.extend_from_slice(&b);
        }
        if self.sobra.is_empty() {
            return Ok(None);
        }
        let resto = self.sobra.split_off(self.sobra.len().min(PEDACO));
        Ok(Some(std::mem::replace(&mut self.sobra, resto)))
    }
}

pub async fn recebe(
    State(app): State<App>,
    p: DaPonte,
    Path(sha): Path<String>,
    Query(e): Query<Etiqueta>,
    h: HeaderMap,
    corpo: Body,
) -> Resposta<(StatusCode, Json<Value>)> {
    let sha = le_sha(&sha).ok_or_else(|| nao_serve("O sha256 do endereço não é um sha256."))?;
    if !["dicom", "pasta"].contains(&e.origem.as_str()) {
        return Err(nao_serve("A origem é dicom ou pasta."));
    }
    let diz: u64 = h
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse().ok())
        .ok_or_else(|| recusa(411, "sem_tamanho", "Diga o tamanho do arquivo em content-length.", None))?;
    if diz > MAIOR {
        return Err(recusa(413, "arquivo_grande", "O arquivo passa de 512 MB.", None));
    }
    if diz == 0 {
        return Err(nao_serve("O arquivo está vazio."));
    }
    let clinica = p.clinica.id;
    let mut partes = Partes { de: corpo.into_data_stream(), sobra: vec![], total: 0 };
    if let Some(r) = ja_esta(&app, clinica, &sha).await? {
        // Lê o resto antes de responder: cortar no meio faria a Ponte achar que falhou.
        while partes.rede().await?.is_some() {}
        return Ok(r);
    }
    let _vaga = Vaga::pega(clinica).ok_or_else(|| {
        recusa(503, "cheio", "Muitas imagens chegando agora. Tente de novo em instantes.", Some(5))
    })?;
    let id = novo_id();
    let mut tx = app.tx_da_clinica(clinica).await?;
    sqlx::query("select tira_imagens_pela_metade($1)").bind(id).execute(&mut *tx).await?;
    let fuso: i32 = sqlx::query_scalar(
        "with n as (insert into estudo_instancias (clinica_id, id) values ($1, $2)) \
         select extract(epoch from (now() at time zone $3) - (now() at time zone 'UTC'))::int",
    )
    .bind(clinica)
    .bind(id)
    .bind(&p.clinica.fuso)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let fuso = UtcOffset::from_whole_seconds(fuso).unwrap_or(UtcOffset::UTC);
    let r = Box::pin(guarda(&app, clinica, id, (&sha, diz, fuso), &e, &mut partes)).await;
    if r.is_err() {
        let mut tx = app.tx_da_clinica(clinica).await?;
        sqlx::query("select tira_imagens_pela_metade($1)").bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
    }
    r
}

fn le_sha(t: &str) -> Option<[u8; 32]> {
    if t.len() != 64 || !t.is_ascii() {
        return None;
    }
    let mut b = [0u8; 32];
    for (i, x) in b.iter_mut().enumerate() {
        *x = u8::from_str_radix(&t[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(b)
}

async fn ja_esta(app: &App, clinica: Uuid, sha: &[u8; 32]) -> Resposta<Option<(StatusCode, Json<Value>)>> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    let ha: Option<(Uuid, bool)> = sqlx::query_as(
        "select i.id, e.paciente_id is not null from estudo_instancias i join estudos e on e.clinica_id = i.clinica_id and e.id = i.estudo_id \
         where i.sha256 = $1 and i.situacao = 'pronto'",
    )
    .bind(sha.as_slice())
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(ha.map(|(id, casou)| (StatusCode::OK, Json(json!({ "id": id, "casou": casou })))))
}

async fn guarda(
    app: &App,
    clinica: Uuid,
    id: Uuid,
    (sha, diz, fuso): (&[u8; 32], u64, UtcOffset),
    e: &Etiqueta,
    partes: &mut Partes,
) -> Resposta<(StatusCode, Json<Value>)> {
    let ruim = |r: Ruim| nao_serve(r.0);
    let (mut conta, mut n, mut leitor, mut que) = (Sha256::new(), 0, None, "");
    while let Some(b) = partes.proxima().await? {
        if n == 0 {
            que = formato(&b).ok_or_else(|| {
                nao_serve("Só entram imagem DICOM, PDF, JPG e PNG, e este arquivo não é nenhum deles.")
            })?;
            leitor = (que == "dicom").then(Leitor::default);
        }
        conta.update(&b);
        if let Some(l) = &mut leitor {
            l.come(&b).map_err(ruim)?;
        }
        let mut tx = app.tx_da_clinica(clinica).await?;
        sqlx::query(
            "insert into estudo_pedacos (clinica_id, instancia_id, n, bytes) values ($1, $2, $3, $4)",
        )
        .bind(clinica)
        .bind(id)
        .bind(n)
        .bind(&b)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        n += 1;
    }
    if partes.total != diz || conta.finalize().as_slice() != sha {
        // O caminho estragou o arquivo, não o aparelho: mandar de novo resolve.
        return Err(recusa(
            400,
            "envio_errado",
            "O arquivo chegou diferente do que saiu. Mande de novo.",
            None,
        ));
    }
    let c = match leitor {
        Some(l) => do_aparelho(l.fecha(fuso).map_err(ruim)?, e),
        None => da_pasta(que, sha, e, fuso),
    };
    let mut tx = app.tx_da_clinica(clinica).await?;
    let casou = Box::pin(poe(&mut tx, clinica, id, &c)).await?;
    let fim = sqlx::query(
        "update estudo_instancias set situacao = 'pronto', estudo_id = $2, serie_id = $3, uid = $4, numero = $5, formato = $6, tamanho = $7, \
             pedacos = $8, sha256 = $9, nome = $10, quadros = $11, dados = $12, chegou_em = now() where id = $1",
    )
    .bind(id)
    .bind(casou.estudo)
    .bind(casou.serie)
    .bind(&c.instancia)
    .bind(c.numero)
    .bind(que)
    .bind(i64::try_from(partes.total).unwrap_or(i64::MAX))
    .bind(n)
    .bind(sha.as_slice())
    .bind(e.nome.as_deref().map(|n| corta(n, 200)).filter(|n| !n.is_empty()))
    .bind(c.quadros)
    .bind(&c.dados)
    .execute(&mut *tx)
    .await;
    if let Err(x) = fim {
        let x = Erro::from(x);
        // O mesmo arquivo veio duas vezes ao mesmo tempo, e a outra terminou antes.
        if x.regra() == Some("instancia_pelo_sha") {
            drop(tx);
            limpa(app, clinica, id).await?;
            return ja_esta(app, clinica, sha).await?.ok_or(x);
        }
        return Err(x);
    }
    eventos::publica(&mut tx, clinica, "imagem", casou.paciente.unwrap_or(casou.estudo), 0).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "casou": casou.paciente.is_some() }))))
}

async fn limpa(app: &App, clinica: Uuid, id: Uuid) -> Resposta<()> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    sqlx::query("select tira_imagens_pela_metade($1)").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

/// O que se guarda de um arquivo, venha de onde vier.
struct Chegou {
    uid: String,
    dito: Dito,
    origem: &'static str,
    modalidade: Option<String>,
    descricao: Option<String>,
    aparelho: Option<String>,
    feito_em: OffsetDateTime,
    serie: String,
    serie_numero: Option<i32>,
    serie_descricao: Option<String>,
    instancia: String,
    numero: Option<i32>,
    quadros: i32,
    dados: Value,
}

fn agora_ou_antes(q: Option<OffsetDateTime>) -> OffsetDateTime {
    // Relógio de aparelho adiantado não põe exame no futuro.
    let agora = OffsetDateTime::now_utc();
    q.filter(|q| *q <= agora + time::Duration::hours(24)).unwrap_or(agora)
}

fn do_aparelho(l: Lido, e: &Etiqueta) -> Chegou {
    let aparelho = e.aparelho.as_deref().map(|a| corta(a, 16)).filter(|a| !a.is_empty()).or(l.maquina);
    Chegou {
        uid: l.estudo,
        dito: Dito {
            nome: l.nome,
            codigo: l.codigo,
            nascimento: l.nascimento,
            sexo: l.sexo,
            acesso: l.acesso,
        },
        origem: if e.origem == "pasta" { "pasta" } else { "dicom" },
        modalidade: l.modalidade,
        descricao: l.descricao,
        aparelho,
        feito_em: agora_ou_antes(l.feito_em),
        serie: l.serie,
        serie_numero: l.serie_numero,
        serie_descricao: l.serie_descricao,
        instancia: l.instancia,
        numero: l.numero,
        quadros: l.quadros,
        dados: l.dados,
    }
}

/// PDF e foto soltos numa pasta não dizem de quem são. O nome da subpasta ou do arquivo vira pista, e nunca casa sozinho.
fn da_pasta(que: &str, sha: &[u8; 32], e: &Etiqueta, fuso: UtcOffset) -> Chegou {
    let nome = e.nome.as_deref().unwrap_or("").replace('\\', "/");
    let (sub, arquivo) = nome.rsplit_once('/').unwrap_or(("", &nome));
    let limpo = |t: &str| corta(&t.replace(['_', '-', '.', '/'], " "), 120);
    let tronco = Caminho::new(arquivo).file_stem().and_then(|t| t.to_str()).unwrap_or("");
    let pista = if casar::palavras(sub).is_empty() { limpo(tronco) } else { limpo(sub) };
    let agora = OffsetDateTime::now_utc();
    let hoje = agora.to_offset(fuso).date();
    let hexa: String = sha[..8].iter().map(|b| format!("{b:02x}")).collect();
    let pasta = e.pasta.as_deref().map(|p| corta(p, 40)).unwrap_or_default();
    // A subpasta do dia é um exame só; arquivo solto é um exame por arquivo.
    let uid = if sub.is_empty() {
        format!("arquivo/{hexa}")
    } else {
        format!("pasta/{pasta}/{}/{hoje}", simples(&corta(sub, 100)))
    };
    Chegou {
        uid,
        dito: Dito { nome: (!casar::palavras(&pista).is_empty()).then_some(pista), ..Dito::default() },
        origem: "pasta",
        modalidade: Some(if que == "pdf" { "DOC" } else { "OT" }.into()),
        descricao: Some(limpo(tronco)).filter(|t| !t.is_empty()),
        aparelho: e.aparelho.as_deref().map(|a| corta(a, 16)).filter(|a| !a.is_empty()),
        feito_em: agora,
        serie: "arquivos".into(),
        serie_numero: None,
        serie_descricao: None,
        instancia: hexa,
        numero: None,
        quadros: 1,
        dados: json!({ "quadros": 1 }),
    }
}

struct Lugar {
    estudo: Uuid,
    serie: Uuid,
    paciente: Option<Uuid>,
}

/// Acha ou cria o exame e a série. Só o exame que nasce agora procura dono: o que alguém soltou fica solto.
async fn poe(tx: &mut Tx, clinica: Uuid, id: Uuid, c: &Chegou) -> Resposta<Lugar> {
    // Vinte imagens do mesmo exame chegam juntas: uma de cada vez cria.
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 90))")
        .bind(format!("{clinica}/{}", c.uid))
        .execute(&mut **tx)
        .await?;
    let dele = c.dito.chave();
    let ha: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "update estudos set ultima_em = now(), modalidade = coalesce(modalidade, $3), descricao = coalesce(descricao, $4) \
         where md5(uid) = md5($1) and md5(dele) = md5($2) returning id, paciente_id",
    )
    .bind(&c.uid)
    .bind(&dele)
    .bind(&c.modalidade)
    .bind(&c.descricao)
    .fetch_optional(&mut **tx)
    .await?;
    let (estudo, paciente) = if let Some(ha) = ha {
        ha
    } else {
        let casou = if c.origem == "dicom" { casar::sozinho(tx, &c.uid, &c.dito).await? } else { Casou::Nao };
        let (paciente, pedido, duvida) = match casou {
            Casou::Sim { paciente, pedido } => (Some(paciente), Some(pedido), None),
            Casou::Duvida(d) => (None, None, Some(d)),
            Casou::Nao => (None, None, None),
        };
        let estudo = novo_id();
        sqlx::query(
            "insert into estudos (clinica_id, id, uid, dele, dito, origem, modalidade, descricao, aparelho, feito_em, paciente_id, pedido_id, \
                 casou, casado_em, duvida) \
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, case when $11::uuid is not null then 'sozinho' end, \
                 case when $11::uuid is not null then now() end, $13)",
        )
        .bind(clinica)
        .bind(estudo)
        .bind(&c.uid)
        .bind(&dele)
        .bind(c.dito.json())
        .bind(c.origem)
        .bind(&c.modalidade)
        .bind(&c.descricao)
        .bind(&c.aparelho)
        .bind(c.feito_em)
        .bind(paciente)
        .bind(pedido)
        .bind(duvida)
        .execute(&mut **tx)
        .await?;
        if let Some(p) = paciente {
            let d = json!({ "estudo": estudo, "pedido": pedido });
            auditoria::registra_de(tx, clinica, None, "chegou_imagem", "paciente", Some(p), Some(d)).await?;
        }
        (estudo, paciente)
    };
    let serie: Uuid = sqlx::query_scalar(
        "with ha as (select id from estudo_series where estudo_id = $3 and md5(uid) = md5($4)), \
         nova as (insert into estudo_series (clinica_id, id, estudo_id, uid, numero, modalidade, descricao) \
             select $1, $2, $3, $4, $5, $6, $7 where not exists (select 1 from ha) returning id) \
         select id from ha union all select id from nova",
    )
    .bind(clinica)
    .bind(id)
    .bind(estudo)
    .bind(&c.serie)
    .bind(c.serie_numero)
    .bind(&c.modalidade)
    .bind(&c.serie_descricao)
    .fetch_one(&mut **tx)
    .await?;
    Ok(Lugar { estudo, serie, paciente })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    #[test]
    fn a_vaga_volta_e_uma_clinica_nao_toma_todas() {
        let c = Uuid::from_u128(0x90);
        let v: Vec<_> = (0..POR_CLINICA).map(|_| Vaga::pega(c).unwrap()).collect();
        assert!(Vaga::pega(c).is_none());
        assert!(Vaga::pega(Uuid::from_u128(0x91)).is_some(), "a vizinha entra");
        drop(v);
        assert!(Vaga::pega(c).is_some());
    }

    #[test]
    fn a_pista_vem_da_subpasta_ou_do_arquivo() {
        let e = |n: &str| Etiqueta {
            origem: "pasta".into(),
            aparelho: None,
            nome: Some(n.into()),
            pasta: Some("p1".into()),
        };
        let c = |n: &str| da_pasta("pdf", &[7; 32], &e(n), UtcOffset::UTC);
        assert_eq!(c("Nair Coelho/ecg-01.pdf").dito.nome.as_deref(), Some("Nair Coelho"));
        assert_eq!(c("NAIR_COELHO_20261221.pdf").dito.nome.as_deref(), Some("NAIR COELHO 20261221"));
        assert_eq!(c("000123.pdf").dito.nome, None);
        assert_eq!(c("Nair Coelho/a.pdf").uid, c("Nair Coelho/b.pdf").uid, "a subpasta do dia é um exame só");
        assert!(c("a.pdf").uid.starts_with("arquivo/"));
    }
}
