//! Som em texto pelo `whisper-server`, do projeto aberto whisper.cpp, numa máquina da própria clínica ou de quem
//! hospeda o Silvea. O som não vai para empresa nenhuma de fora.

use std::time::Duration;

use futures_util::future::BoxFuture;
use reqwest::multipart::{Form, Part};
use serde::Deserialize;

use crate::porta::{Fala, Falha, Ouvido};

pub struct Whisper {
    cliente: reqwest::Client,
    endereco: String,
}

impl Whisper {
    /// `base` é o endereço do `whisper-server`, como `http://ouvido:8080`.
    ///
    /// # Errors
    /// Quando o cliente não monta.
    pub fn novo(base: &str) -> Result<Self, String> {
        let cliente = reqwest::Client::builder()
            // Um pedaço tem 15 segundos de som. Máquina que leva mais de um minuto não dá conta da consulta.
            .timeout(Duration::from_secs(60))
            .no_proxy()
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { cliente, endereco: format!("{}/inference", base.trim_end_matches('/')) })
    }
}

#[derive(Deserialize)]
struct Ouviu {
    #[serde(default)]
    segments: Vec<Pedaco>,
}

/// Tempo em segundos.
#[derive(Deserialize)]
struct Pedaco {
    start: f64,
    end: f64,
    text: String,
    #[serde(default)]
    no_speech_prob: f64,
}

impl Ouvido for Whisper {
    fn ouve(&self, wav: Vec<u8>) -> BoxFuture<'_, Result<Vec<Fala>, Falha>> {
        Box::pin(async move {
            let som =
                Part::bytes(wav).file_name("pedaco.wav").mime_str("audio/wav").map_err(|_| Falha::Torto)?;
            let form = Form::new()
                .part("file", som)
                .text("language", "pt")
                .text("temperature", "0")
                .text("response_format", "verbose_json");
            let r = self.cliente.post(&self.endereco).multipart(form).send().await.map_err(|e| {
                tracing::error!(demorou = e.is_timeout(), "o ouvido não respondeu");
                if e.is_timeout() { Falha::Ocupado } else { Falha::Fora }
            })?;
            if !r.status().is_success() {
                tracing::error!(status = r.status().as_u16(), "o ouvido recusou o som");
                return Err(Falha::Fora);
            }
            let o: Ouviu = r.json().await.map_err(|_| Falha::Torto)?;
            Ok(falas(o))
        })
    }
}

/// No silêncio o modelo inventa legenda de vídeo. O que ele mesmo diz que não é fala sai, e o que vem entre
/// colchetes também: é som de fundo descrito, não alguém falando.
fn falas(o: Ouviu) -> Vec<Fala> {
    #[allow(clippy::cast_possible_truncation)]
    let ms = |s: f64| (s.clamp(0.0, 3600.0) * 1000.0) as i32;
    o.segments
        .into_iter()
        .filter(|p| p.no_speech_prob < 0.6)
        .map(|p| Fala { de: ms(p.start), ate: ms(p.end), texto: p.text.trim().to_owned() })
        .filter(|f| {
            f.texto.chars().any(char::is_alphanumeric)
                && !(f.texto.starts_with(['[', '(']) && f.texto.ends_with([']', ')']))
                && !f.texto.to_lowercase().contains("amara.org")
        })
        .collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn silencio_nao_vira_fala() {
        let p = |t: &str, n| Pedaco { start: 1.0, end: 2.5, text: t.into(), no_speech_prob: n };
        let o = Ouviu {
            segments: vec![
                p(" Dói quando eu subo escada. ", 0.01),
                p("[Música]", 0.1),
                p("Legendas pela comunidade Amara.org", 0.2),
                p("Obrigado.", 0.9),
                p(" ... ", 0.0),
            ],
        };
        assert_eq!(falas(o), [Fala { de: 1000, ate: 2500, texto: "Dói quando eu subo escada.".into() }]);
    }
}
