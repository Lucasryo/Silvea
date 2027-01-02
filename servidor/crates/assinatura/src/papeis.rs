//! Papel emitido: desenhado, assinado, guardado e entregue. Quem emite é a área dona do assunto; aqui ficam os passos
//! que valem para todas.
//!
//! A ordem importa. Desenhar e assinar demoram, e transação aberta segura conexão e trava paciente:
//!
//! 1. numa transação curta, leia o que vai no papel e confira;
//! 2. fora dela, [`prepara`] desenha e assina;
//! 3. noutra transação, confira que nada mudou, grave a mudança e chame [`grava`].

use std::sync::Arc;

use axum::{
    extract::State,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::Caminho,
    novo_id,
    sessao::{Quem, resume},
};
use papel::{Conferencia, Peca};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::{OffsetDateTime, serde::rfc3339};
use unicode_normalization::{UnicodeNormalization as _, char::is_combining_mark};
use uuid::Uuid;

use crate::{
    certificados::{Assinante, Caneta, Dono},
    dados::{Casa, desenha},
    nuvem, pdf,
};

/// Papel que vai sair.
pub struct Rascunho {
    /// `receita`, `atestado`, `infusao`. É com ele que a tela escolhe o ícone.
    pub tipo: &'static str,
    pub titulo: String,
    /// De onde saiu: `("receita", id)`.
    pub alvo: (&'static str, Uuid),
    pub ordem: i16,
    /// Leva dado de saúde: só quem vê prontuário abre, e a leitura entra no histórico.
    pub clinico: bool,
    pub paciente: Option<String>,
    /// Quem responde pelo papel, como sai nele: "Dra. Marina Falcão, CRM 123456 SP".
    pub emissor: String,
    /// O que o validador do ITI procura. Ver [`crate::saude::marcas`]. Vazio em papel que não é de saúde.
    pub marcas: Vec<(String, String)>,
    pub peca: Peca,
}

/// Papel desenhado, assinado se havia certificado, e ainda só na memória.
pub struct Pronto {
    id: Uuid,
    rascunho: Rascunho,
    em: OffsetDateTime,
    certificado: Option<Uuid>,
    codigo: String,
    segredo: [u8; 32],
    bytes: Vec<u8>,
}

/// Sem 0, O, 1 e I: a pessoa lê do papel e digita.
const LETRAS: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

fn sorteia(n: usize) -> Resposta<String> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).map_err(|e| Erro::Interno(format!("sorteio: {e}")))?;
    // 32 letras cabem certas em um byte: nenhuma sai mais que a outra.
    Ok(b.iter().map(|b| char::from(LETRAS[usize::from(b % 32)])).collect())
}

/// Desenha e assina, um depois do outro. Chame fora de transação.
///
/// # Errors
/// `letra_sem_desenho` e `papel_grande` com a frase para a pessoa, ou servidor cheio. Com o certificado em nuvem, também o
/// que o prestador respondeu. Com erro, nenhum dos papéis saiu.
pub async fn prepara(casa: &Casa, caneta: &Caneta, papeis: Vec<Rascunho>) -> Resposta<Vec<Pronto>> {
    let mut sai = Vec::with_capacity(papeis.len());
    for r in papeis {
        // 40 bits o código, que só acha; 50 o segredo, que abre. Com o limite de tentativas da página, sobra.
        let (codigo, segredo) = (sorteia(8)?, sorteia(10)?);
        let mut f = casa.folha(r.peca.clone());
        f.conferencia = Some(Conferencia {
            endereco: format!("{}/c/{codigo}", casa.endereco),
            codigo: codigo.clone(),
            segredo: segredo.clone(),
        });
        sai.push(Pronto {
            id: novo_id(),
            em: casa.agora,
            certificado: caneta.assinante.as_ref().map(|a| a.certificado),
            codigo,
            segredo: resume(&segredo),
            bytes: desenha(f).await?,
            rascunho: r,
        });
    }
    let Some(a) = &caneta.assinante else { return Ok(sai) };
    match &a.dono {
        Dono::Chave(_) => {
            for p in &mut sai {
                let bytes = std::mem::take(&mut p.bytes);
                p.bytes = assina(bytes, a.clone(), casa.agora, p.rascunho.marcas.clone()).await?;
            }
        }
        Dono::Nuvem(vez) => {
            // Todos numa conversa só: a pessoa espera uma vez, e um que falhe não deixa os outros assinados.
            let l = sai.iter_mut().map(|p| nuvem::Desenhado {
                bytes: std::mem::take(&mut p.bytes),
                codigo: p.codigo.clone(),
                marcas: p.rascunho.marcas.clone(),
            });
            let assinados = nuvem::assina(vez, a, casa.agora, l.collect()).await?;
            for (p, bytes) in sai.iter_mut().zip(assinados) {
                p.bytes = bytes;
            }
        }
    }
    Ok(sai)
}

async fn assina(
    bytes: Vec<u8>,
    a: Arc<Assinante>,
    em: OffsetDateTime,
    marcas: Vec<(String, String)>,
) -> Resposta<Vec<u8>> {
    let faz = move || {
        let Dono::Chave(chave) = &a.dono else {
            return Err(Erro::Interno("assinatura: sem chave aqui".into()));
        };
        let p =
            pdf::Pedido { chave, cadeia: &a.cadeia, titular: &a.titular, em, marcas: &marcas, carimbo: None };
        pdf::assina(&bytes, &p).map_err(|e| Erro::Interno(format!("assinatura: {e}")))
    };
    tokio::task::spawn_blocking(faz).await.map_err(|e| Erro::Interno(e.to_string()))?
}

/// Guarda os papéis. Vai na mesma transação da mudança que eles registram: ou vão todos, ou nenhum.
///
/// # Errors
/// Quando o banco recusa.
pub async fn grava(tx: &mut Tx, s: &Sessao, prontos: &[Pronto]) -> Resposta<()> {
    for p in prontos {
        let r = &p.rascunho;
        sqlx::query(
            "with p as (insert into papeis (clinica_id, id, tipo, titulo, alvo, alvo_id, ordem, clinico, paciente, \
                 emissor, emitido_por, emitido_em, certificado_id, codigo, segredo_hash, tamanho, hash) \
                 values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)) \
             insert into papel_bytes (clinica_id, papel_id, bytes) values ($1, $2, $18)",
        )
        .bind(s.clinica.id)
        .bind(p.id)
        .bind(r.tipo)
        .bind(&r.titulo)
        .bind(r.alvo.0)
        .bind(r.alvo.1)
        .bind(r.ordem)
        .bind(r.clinico)
        .bind(&r.paciente)
        .bind(&r.emissor)
        .bind(s.usuario)
        .bind(p.em)
        .bind(p.certificado)
        .bind(&p.codigo)
        .bind(p.segredo.as_slice())
        .bind(i32::try_from(p.bytes.len()).unwrap_or(i32::MAX))
        .bind(Sha256::digest(&p.bytes).as_slice())
        .bind(&p.bytes)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

/// O que saiu daqui não vale mais. A página de conferência passa a dizer isso na hora.
///
/// # Errors
/// Quando o banco recusa.
pub async fn cancela(tx: &mut Tx, alvo: &'static str, alvo_id: Uuid) -> Resposta<()> {
    sqlx::query(
        "update papeis set cancelado_em = now() where alvo = $1 and alvo_id = $2 and cancelado_em is null",
    )
    .bind(alvo)
    .bind(alvo_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Papel na resposta da receita, do documento ou da folha.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Papel {
    pub id: Uuid,
    pub tipo: String,
    pub titulo: String,
    pub ordem: i16,
    /// Assinado com certificado. `false` é para assinar à mão.
    pub digital: bool,
    pub codigo: String,
    #[serde(with = "rfc3339")]
    pub emitido_em: OffsetDateTime,
    #[serde(with = "rfc3339::option", default)]
    pub cancelado_em: Option<OffsetDateTime>,
}

/// # Errors
/// Quando o banco recusa.
pub async fn do_alvo(tx: &mut Tx, alvo: &'static str, alvo_id: Uuid) -> Resposta<Vec<Papel>> {
    Ok(sqlx::query_as(
        "select id, tipo, titulo, ordem, certificado_id is not null as digital, codigo, emitido_em, cancelado_em \
         from papeis where alvo = $1 and alvo_id = $2 order by ordem limit 50",
    )
    .bind(alvo)
    .bind(alvo_id)
    .fetch_all(&mut **tx)
    .await?)
}

/// Os bytes, para quem já conferiu a permissão e anotou a leitura. `None` quando não há esse papel.
///
/// # Errors
/// Quando o banco recusa.
pub async fn bytes(tx: &mut Tx, alvo: &'static str, alvo_id: Uuid, ordem: i16) -> Resposta<Option<Vec<u8>>> {
    Ok(sqlx::query_scalar(
        "select b.bytes from papeis p join papel_bytes b on b.papel_id = p.id \
         where p.alvo = $1 and p.alvo_id = $2 and p.ordem = $3 order by p.cancelado_em nulls first limit 1",
    )
    .bind(alvo)
    .bind(alvo_id)
    .bind(ordem)
    .fetch_optional(&mut **tx)
    .await?)
}

/// O nome do arquivo que a pessoa guarda: "Orçamento, Ângela" vira "orcamento-angela".
fn arquivo(nome: &str) -> String {
    let limpo: String = nome
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { ' ' })
        .collect();
    let limpo: String = limpo.split_whitespace().collect::<Vec<_>>().join("-").chars().take(60).collect();
    let limpo = limpo.trim_end_matches('-');
    if limpo.is_empty() { "silvea".into() } else { limpo.into() }
}

/// Resposta com o PDF: abre na aba, ninguém no caminho guarda, e só a própria clínica põe dentro de uma tela.
#[must_use]
pub fn resposta(bytes: Vec<u8>, nome: &str) -> Response {
    let nome = arquivo(nome);
    let mut r = bytes.into_response();
    let h = r.headers_mut();
    for (n, v) in [
        (header::CONTENT_TYPE, "application/pdf"),
        (header::CACHE_CONTROL, "private, no-store"),
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; object-src 'self'; style-src 'unsafe-inline'; frame-ancestors 'self'",
        ),
    ] {
        h.insert(n, HeaderValue::from_static(v));
    }
    if let Ok(v) = HeaderValue::from_str(&format!("inline; filename=\"{nome}.pdf\"")) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    r
}

/// `GET /papeis/{id}`: o arquivo exato que saiu, mesmo cancelado.
pub async fn le(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Response> {
    s.exige(Permissao::VerDocumentos).or_else(|_| s.exige(Permissao::VerProntuario))?;
    let ve = s.exige(Permissao::VerProntuario).is_ok();
    let mut tx = app.tx(&s).await?;
    let outra = nucleo::areas::de_outra(&mut tx, &s).await?;
    // Papel clínico de outra profissão não existe para quem pede. Quem não pode ler recebe a recusa sem que o arquivo saia do banco. A leitura entra no mesmo comando.
    type Achado = (bool, String, String, Option<Vec<u8>>, Option<i32>);
    let (clinico, tipo, codigo, bytes, _): Achado = sqlx::query_as(
        "select p.clinico, p.tipo, p.codigo, \
             case when $2 or not p.clinico then (select b.bytes from papel_bytes b where b.papel_id = p.id) end, \
             case when $2 and p.clinico then anota_leitura($3, case p.alvo \
                 when 'receita' then (select r.paciente_id from receitas r where r.id = p.alvo_id) \
                 when 'infusao' then (select i.paciente_id from infusoes i where i.id = p.alvo_id) \
                 when 'atendimento' then (select a.paciente_id from atendimentos a where a.id = p.alvo_id) \
                 when 'documento' then (select d.paciente_id from documentos d where d.id = p.alvo_id) end) end \
         from papeis p where p.id = $1 and (not p.clinico or (case p.alvo \
             when 'receita' then (select r.profissional_id from receitas r where r.id = p.alvo_id) \
             when 'infusao' then (select i.profissional_id from infusoes i where i.id = p.alvo_id) \
             when 'atendimento' then (select a.profissional_id from atendimentos a where a.id = p.alvo_id) \
             when 'documento' then (select d.profissional_id from documentos d where d.id = p.alvo_id) end = any($4)) is not true)",
    )
    .bind(id)
    .bind(ve)
    .bind(s.usuario)
    .bind(outra.profissionais)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if clinico && !ve {
        return Err(Erro::SemAcesso);
    }
    if !clinico {
        s.exige(Permissao::VerDocumentos)?;
    }
    tx.commit().await?;
    let bytes = bytes.ok_or_else(|| Erro::Interno("papel sem arquivo".into()))?;
    Ok(resposta(bytes, &format!("{tipo}-{codigo}")))
}

#[cfg(test)]
mod testes {
    use super::arquivo;

    #[test]
    fn nome_do_arquivo_sem_acento_e_sem_traco_dobrado() {
        assert_eq!(arquivo("Orçamento, Ângela"), "orcamento-angela");
        assert_eq!(arquivo("  Recibo 2026/00418 (2ª via) "), "recibo-2026-00418-2-via");
        assert_eq!(arquivo("..."), "silvea");
        let longo = arquivo(&"São João ".repeat(20));
        assert!(longo.len() <= 60 && !longo.ends_with('-') && !longo.contains("--"), "{longo}");
    }
}
