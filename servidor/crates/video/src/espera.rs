//! O recado de um aparelho ao outro. Não há conexão aberta para sempre: cada lado pergunta, e a resposta espera até
//! haver o que dizer. Assim passa por rede de celular, por proxy de empresa e por dois servidores, sem nada especial.
//!
//! O cabeçalho sai na hora e o corpo quando houver novidade. Quem espera não segura vaga de pedido nem conexão do banco.

use std::time::Duration;

use axum::{
    body::{Body, Bytes},
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use futures_util::stream;
use nucleo::{
    App, Erro, Resposta,
    diario::minuto_de_agora,
    eventos::Aviso,
    sessao::{novo_token, resume},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::{
    sync::broadcast::{Receiver, error::RecvError},
    time::{Instant, timeout_at},
};
use uuid::Uuid;

use crate::sala::{Lado, Sala, sala};

const ESPERA: Duration = Duration::from_secs(15);
/// Recados por minuto de cada sala. Uma ligação troca uns 40 no começo e quase nada depois.
const POR_MINUTO: u16 = 240;
const POR_VEZ: usize = 40;

/// Quem fala, com o passe que recebeu ao entrar.
pub struct Falante {
    pub clinica: Uuid,
    pub sala: Uuid,
    pub lado: Lado,
    pub passe: [u8; 32],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manda {
    pub passe: String,
    pub sinais: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ouve {
    pub passe: String,
    /// O último recado que esta tela já leu.
    pub depois: i64,
    /// A versão da sala que esta tela já conhece: se mudou, responde na hora.
    pub versao: i32,
}

pub struct Passe {
    pub claro: String,
    pub resumo: [u8; 32],
}
pub fn novo_passe() -> Resposta<Passe> {
    let (claro, resumo) = novo_token()?;
    Ok(Passe { claro, resumo })
}
pub fn le_passe(p: &str) -> Resposta<[u8; 32]> {
    if p.len() == 64 { Ok(resume(p)) } else { Err(outro_aparelho()) }
}

pub fn outro_aparelho() -> Erro {
    Erro::conflito("outro_aparelho", "O vídeo continuou em outro aparelho ou em outra janela.")
}
pub fn encerrado() -> Erro {
    Erro::conflito("encerrado", "Esta conversa terminou.")
}

/// Marca que este lado está aqui e devolve a sala. Só com o passe em vigor.
macro_rules! presenca {
    ($quando:literal, $passe:literal) => {
        concat!(
            "update videos set ",
            $quando,
            " = now() where id = $1 and ",
            $passe,
            " = $2 and encerrado_em is null returning ",
            sala!()
        )
    };
}

/// A sala, para quem está dentro dela com o passe certo.
async fn dentro(tx: &mut nucleo::banco::Tx, f: &Falante) -> Resposta<Option<Sala>> {
    let q = match f.lado {
        Lado::Paciente => sqlx::query_as(presenca!("visto_paciente", "passe_paciente")),
        Lado::Equipe => sqlx::query_as(presenca!("visto_equipe", "passe_equipe")),
    };
    Ok(q.bind(f.sala).bind(f.passe.as_slice()).fetch_optional(&mut **tx).await?)
}

pub async fn exige_dentro(tx: &mut nucleo::banco::Tx, f: &Falante) -> Resposta<Sala> {
    if let Some(s) = dentro(tx, f).await? {
        return Ok(s);
    }
    let vivo: Option<bool> = sqlx::query_scalar("select encerrado_em is null from videos where id = $1")
        .bind(f.sala)
        .fetch_optional(&mut **tx)
        .await?;
    Err(match vivo {
        None => Erro::NaoEncontrado,
        Some(true) => outro_aparelho(),
        Some(false) => encerrado(),
    })
}

pub async fn manda(app: &App, f: &Falante, sinais: Vec<Value>) -> Resposta<()> {
    if sinais.is_empty() || sinais.len() > POR_VEZ || sinais.iter().any(|s| !s.is_object()) {
        return Err(Erro::invalido("pedido_invalido", "O recado do vídeo veio fora do formato."));
    }
    if !app.freios.passa(f.sala, minuto_de_agora(), POR_MINUTO) {
        return Err(Erro::MuitasTentativas { segundos: 30 });
    }
    let mut tx = app.tx_da_clinica(f.clinica).await?;
    exige_dentro(&mut tx, f).await?;
    sqlx::query(
        "insert into video_sinais (clinica_id, video_id, de, dado) select $1, $2, $3, x.d \
         from unnest($4::jsonb[]) with ordinality x(d, n) order by x.n",
    )
    .bind(f.clinica)
    .bind(f.sala)
    .bind(f.lado.nome())
    .bind(sinais)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        let e = Erro::from(e);
        if e.regra().is_some_and(|r| r.starts_with("video_sinais_dado")) {
            Erro::invalido("pedido_invalido", "O recado do vídeo veio grande demais.")
        } else {
            e
        }
    })?;
    tx.commit().await?;
    Ok(())
}

struct Visto {
    sala: Sala,
    sinais: Vec<(i64, Value)>,
}

/// O que esta tela ainda não leu: só o que o outro lado mandou, na ordem. Cada lado manda um pedido por vez, então
/// nada chega fora dela. Vai na mesma transação que conferiu quem pergunta.
async fn novidades(mut tx: nucleo::banco::Tx, f: &Falante, sala: Sala, depois: i64) -> Resposta<Visto> {
    let sinais = sqlx::query_as(
        "select n, dado from video_sinais where video_id = $1 and de <> $2 and n > $3 order by n limit 200",
    )
    .bind(f.sala)
    .bind(f.lado.nome())
    .bind(depois)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Visto { sala, sinais })
}

/// Volta quando algo desta sala mudou, ou quando os avisos se perderam no caminho.
async fn acorda(avisos: &mut Receiver<Aviso>, sala: Uuid) {
    loop {
        match avisos.recv().await {
            Ok(Aviso::Mudou(e)) if e.id == sala && matches!(e.tipo.as_str(), "video" | "video_sinal") => {
                return;
            }
            Ok(Aviso::Mudou(_)) => {}
            Ok(Aviso::Esqueca | Aviso::Recarregue(_)) | Err(RecvError::Lagged(_)) => return,
            // O servidor está parando: a tela pergunta de novo a outro.
            Err(RecvError::Closed) => return,
        }
    }
}

/// Responde já se há o que dizer. Senão espera, e só olha de novo quando algo desta sala mudou.
async fn responde(
    app: &App,
    f: &Falante,
    o: &Ouve,
    mut avisos: Receiver<Aviso>,
    mut v: Visto,
) -> Resposta<Value> {
    let fim = Instant::now() + ESPERA;
    loop {
        let novidade = !v.sinais.is_empty() || v.sala.versao != o.versao;
        if novidade || timeout_at(fim, acorda(&mut avisos, f.sala)).await.is_err() {
            let depois = v.sinais.last().map_or(o.depois, |s| s.0);
            let sinais: Vec<Value> = v.sinais.into_iter().map(|s| s.1).collect();
            return Ok(json!({ "sala": v.sala.json(), "sinais": sinais, "depois": depois }));
        }
        let mut tx = app.tx_da_clinica(f.clinica).await?;
        let Some(sala) = dentro(&mut tx, f).await? else { return Ok(json!({ "fora": true })) };
        v = novidades(tx, f, sala, o.depois).await?;
    }
}

/// Confere quem pergunta antes de responder qualquer coisa, e depois espera com o cabeçalho já entregue.
pub async fn ouve(app: App, f: Falante, o: Ouve) -> Resposta<Response> {
    // Escuta antes de olhar: o que chegar no meio dos dois não se perde.
    let avisos = app.eventos.escuta(f.clinica);
    let mut tx = app.tx_da_clinica(f.clinica).await?;
    let sala = exige_dentro(&mut tx, &f).await?;
    let visto = novidades(tx, &f, sala, o.depois).await?;
    let corpo = Body::from_stream(stream::once(async move {
        match responde(&app, &f, &o, avisos, visto).await {
            Ok(v) => Ok(Bytes::from(v.to_string())),
            // A conexão cai, e a tela pergunta de novo.
            Err(e) => {
                tracing::warn!(erro = %e, "espera do vídeo parou");
                Err(std::io::Error::other("espera"))
            }
        }
    }));
    let cabecalhos = [
        (header::CONTENT_TYPE, HeaderValue::from_static("application/json")),
        (header::CACHE_CONTROL, HeaderValue::from_static("no-store, no-transform")),
        (header::HeaderName::from_static("x-accel-buffering"), HeaderValue::from_static("no")),
    ];
    Ok((cabecalhos, corpo).into_response())
}
