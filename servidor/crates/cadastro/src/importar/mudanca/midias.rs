//! Fotos e PDF que entram na ficha. O pacote se abre uma vez por leva, e cada arquivo passa pela memória sozinho.

use std::io::Read as _;

use nucleo::{App, Erro, Resposta, clinica::Clinica, novo_id};
use sha2::{Digest as _, Sha256};
use tokio::sync::mpsc;
use uuid::Uuid;
use zip::ZipArchive;

use super::{
    abre::MIDIA_MAX,
    anda::{Mudanca, Parte},
    pedacos::Pedacos,
    quem::sem_extensao,
};
use crate::{
    anexos::formato,
    guarda::{self, PEDACO},
};

const LOTE: i64 = 30;

#[derive(sqlx::FromRow)]
struct Linha {
    n: i32,
    #[sqlx(json)]
    celulas: Vec<String>,
    de_quem: Option<Uuid>,
    alvo_id: Option<Uuid>,
    tipo: Option<String>,
    porque: Option<String>,
}

type Lido = (usize, Result<Vec<u8>, String>);

pub async fn lote(app: &App, c: &Clinica, m: &Mudanca, p: &Parte) -> Resposta<i64> {
    let mut tx = app.tx_da_clinica(c.id).await?;
    let mut l: Vec<Linha> = sqlx::query_as(
        "select n, celulas, de_quem, alvo_id, dados->>'tipo' as tipo, porque from importacao_linhas \
         where importacao_id = $1 and situacao = 'nova' and n > $2 order by n limit $3",
    )
    .bind(p.id)
    .bind(p.passou)
    .bind(LOTE)
    .fetch_all(&mut *tx)
    .await?;
    let Some(ultima) = l.last().map(|l| l.n) else { return Ok(0) };
    // O id nasce antes do arquivo: se o servidor cair no meio, o mesmo arquivo recomeça, e não entra duas vezes.
    for x in &mut l {
        x.alvo_id.get_or_insert_with(novo_id);
    }
    sqlx::query("update importacao_linhas l set alvo_id = x.id from unnest($2::int[], $3::uuid[]) x(n, id) where l.importacao_id = $1 and l.n = any($2) and l.n = x.n")
        .bind(p.id)
        .bind(l.iter().map(|l| l.n).collect::<Vec<_>>())
        .bind(l.iter().map(|l| l.alvo_id).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    let tamanhos: Vec<(Uuid, i64)> = sqlx::query_as(
        "select id, tamanho from mudanca_arquivos where mudanca_id = $1 and situacao = 'lido'",
    )
    .bind(m.id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    // De que arquivo e em que lugar dele está cada um, na ordem: o pacote só se abre de novo quando muda.
    let onde: Vec<(Option<Uuid>, i32)> = l
        .iter()
        .map(|l| {
            (
                l.celulas.get(2).and_then(|a| a.parse().ok()),
                l.celulas.get(3).and_then(|i| i.parse().ok()).unwrap_or(-1),
            )
        })
        .collect();
    let (manda, mut chega) = mpsc::channel::<Lido>(1);
    let (app2, clinica) = (app.clone(), c.id);
    let leitura = tokio::task::spawn_blocking(move || {
        let mut aberto: Option<(Uuid, ZipArchive<Pedacos>)> = None;
        for (i, (arquivo, lugar)) in onde.into_iter().enumerate() {
            let r = arquivo.ok_or_else(|| PERDIDO.to_owned()).and_then(|a| {
                let tamanho = tamanhos
                    .iter()
                    .find(|t| t.0 == a)
                    .map(|t| u64::try_from(t.1).unwrap_or(0))
                    .ok_or(PERDIDO)?;
                let novo = || Pedacos::novo(app2.clone(), clinica, a, tamanho);
                let mut b = vec![];
                if lugar < 0 {
                    novo().take(MIDIA_MAX + 1).read_to_end(&mut b).map_err(|_| QUEBRADO)?;
                } else {
                    if aberto.as_ref().is_none_or(|z| z.0 != a) {
                        aberto = Some((a, ZipArchive::new(novo()).map_err(|_| QUEBRADO)?));
                    }
                    let z = &mut aberto.as_mut().ok_or(QUEBRADO)?.1;
                    let peca = z.by_index(usize::try_from(lugar).unwrap_or(0)).map_err(|_| QUEBRADO)?;
                    peca.take(MIDIA_MAX + 1).read_to_end(&mut b).map_err(|_| QUEBRADO)?;
                }
                match () {
                    () if b.is_empty() => Err("O arquivo está vazio.".into()),
                    () if b.len() as u64 > MIDIA_MAX => {
                        Err("O arquivo passa de 15 MB. Diminua e envie pela ficha.".into())
                    }
                    () => Ok(b),
                }
            });
            if manda.blocking_send((i, r)).is_err() {
                return;
            }
        }
    });
    while let Some((i, r)) = chega.recv().await {
        let feito = match r {
            Ok(b) => guarda_um(app, c, m, &l[i], b).await?,
            Err(porque) => Err(porque),
        };
        let mut tx = app.tx_da_clinica(c.id).await?;
        let (situacao, porque, alvo) = match feito {
            Ok(None) => ("entrou", l[i].porque.clone(), l[i].alvo_id),
            Ok(Some(ja)) => ("repete", Some(ja.to_owned()), None),
            Err(porque) => ("erro", Some(porque), None),
        };
        // O caminho fica: é por ele que a prova diz qual arquivo é qual.
        sqlx::query("update importacao_linhas set situacao = $3, porque = $4, alvo_id = $5 where importacao_id = $1 and n = $2")
            .bind(p.id)
            .bind(l[i].n)
            .bind(situacao)
            .bind(porque)
            .bind(alvo)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }
    leitura.await.map_err(|e| Erro::Interno(e.to_string()))?;
    let mut tx = app.tx_da_clinica(c.id).await?;
    sqlx::query("update importacoes set passou = $2 where id = $1")
        .bind(p.id)
        .bind(ultima)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(l.len() as i64)
}

const PERDIDO: &str = "O arquivo não está mais no pacote.";
const QUEBRADO: &str = "Está quebrado dentro do pacote.";

/// `Some` diz que este mesmo arquivo já estava na ficha. O erro de dentro é da pessoa, com a frase pronta; o de fora é do banco, e a leva tenta de novo.
async fn guarda_um(
    app: &App,
    c: &Clinica,
    m: &Mudanca,
    l: &Linha,
    b: Vec<u8>,
) -> Resposta<Result<Option<&'static str>, String>> {
    let Some(formato) = formato(&b) else {
        return Ok(Err("O conteúdo não é PDF, JPG, PNG nem WebP, apesar do nome.".into()));
    };
    let caminho = l.celulas.first().map_or("", String::as_str);
    let titulo: String = sem_extensao(caminho.rsplit('/').next().unwrap_or(caminho))
        .chars()
        .filter(|c| !c.is_control())
        .take(160)
        .collect();
    let titulo = if titulo.trim().is_empty() { "Arquivo".to_owned() } else { titulo.trim().to_owned() };
    let Some(id) = l.alvo_id else { return Ok(Err(PERDIDO.into())) };
    let mut tx = app.tx_da_clinica(c.id).await?;
    sqlx::query("select tira_envios_pela_metade($1)").bind(id).execute(&mut *tx).await?;
    let sha = Sha256::digest(&b);
    // O pacote mais novo traz as fotos de antes outra vez. O que alguém tirou da ficha também não volta sozinho.
    let ja: Option<bool> = sqlx::query_scalar(
        "select a.situacao = 'pronto' from anexos a join pacientes p on p.id = $1 and a.paciente_id = coalesce(p.junto_de, p.id) \
         where a.situacao <> 'subindo' and a.tamanho = $2 and a.sha256 = $3 and a.id <> $4 order by 1 desc limit 1",
    )
    .bind(l.de_quem)
    .bind(i32::try_from(b.len()).unwrap_or(i32::MAX))
    .bind(sha.as_slice())
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(esta) = ja {
        tx.commit().await?;
        return Ok(Ok(Some(if esta {
            "Este arquivo já está na ficha."
        } else {
            "Já esteve na ficha, e alguém tirou."
        })));
    }
    let nova = sqlx::query(
        "insert into anexos (clinica_id, id, paciente_id, tipo, titulo, enviado_por) \
         select $1, $2, coalesce(p.junto_de, p.id), $4, $5, $6 from pacientes p where p.id = $3 on conflict (clinica_id, id) do nothing",
    )
    .bind(c.id)
    .bind(id)
    .bind(l.de_quem)
    .bind(l.tipo.as_deref().unwrap_or("exame"))
    .bind(titulo)
    .bind(m.quem)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if nova == 0 {
        // Entrou inteiro antes de o servidor cair, ou a ficha não existe.
        let pronto: Option<bool> = sqlx::query_scalar("select situacao = 'pronto' from anexos where id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
        return Ok(if pronto == Some(true) {
            Ok(None)
        } else {
            Err("A ficha desta pessoa não entrou.".into())
        });
    }
    tx.commit().await?;
    let mut n = 0;
    for p in b.chunks(PEDACO) {
        guarda::poe(app, c.id, id, n, p).await?;
        n += 1;
    }
    let mut tx = app.tx_da_clinica(c.id).await?;
    let r = sqlx::query("update anexos set situacao = 'pronto', formato = $2, tamanho = $3, pedacos = $4, sha256 = $5 where id = $1")
        .bind(id)
        .bind(formato)
        .bind(i32::try_from(b.len()).unwrap_or(i32::MAX))
        .bind(n)
        .bind(sha.as_slice())
        .execute(&mut *tx)
        .await;
    match r {
        Ok(_) => tx.commit().await?,
        Err(sqlx::Error::Database(e)) if e.constraint().is_some_and(|r| r.starts_with("limite_")) => {
            drop(tx);
            let mut tx = app.tx_da_clinica(c.id).await?;
            sqlx::query("select tira_envios_pela_metade($1)").bind(id).execute(&mut *tx).await?;
            tx.commit().await?;
            return Ok(Err("O espaço de arquivos do plano acabou.".into()));
        }
        Err(e) => return Err(e.into()),
    }
    Ok(Ok(None))
}
