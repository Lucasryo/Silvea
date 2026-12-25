//! A conversa por vídeo de um horário. O servidor só apresenta um aparelho ao outro: imagem e som vão direto entre
//! eles, cifrados, e nunca passam por aqui. Contrato em `docs/API.md`.
//!
//! - Uma sala por horário. Entra quem atende aquele horário, com o atendimento aberto, e quem tem o link dele, no dia,
//!   depois de conferir quem é e de dizer sim ao termo da área.
//! - Cada lado tem um passe. Entrar de outro aparelho troca o passe, e o primeiro sai: não há terceira pessoa na sala.
//! - Encerrou, a sala não abre mais para o paciente. Os recados entre os aparelhos, que têm endereço de rede, se apagam.
//! - O que fica no prontuário: o sim com o texto lido, onde a pessoa disse estar, a hora de começar e a de acabar.

mod equipe;
mod espera;
mod paciente;
mod rele;
mod sala;
mod termo;

use std::time::{Duration, Instant};

use axum::{
    Router,
    routing::{get, post},
};
pub use espera::Ouve;
use nucleo::{
    App,
    desfazer::{
        Area,
        Rota::{self, Sem},
    },
};
pub use paciente::{Entrada, Recados, Visita, autoriza_foto, entra, manda, ouve, sai, situacao};

pub const MODULO: &str = "telemedicina";

const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/atendimentos/{id}/video", Sem("Encerre o vídeo. O atendimento continua aberto.")),
    ("POST", "/videos/{id}/sinais", Sem("É o acerto entre os dois aparelhos, que se apaga sozinho.")),
    ("POST", "/videos/{id}/ouvir", Sem("Só espera o recado do outro aparelho.")),
    ("POST", "/videos/{id}/comecou", Sem("Anota a hora em que os dois se viram.")),
    ("POST", "/videos/{id}/encerrar", Sem("Abra o vídeo de novo enquanto o atendimento estiver aberto.")),
];

pub fn area() -> Area {
    Area::nova("video", &[], &[], ROTAS)
}

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/videos", get(equipe::do_dia))
        .route("/atendimentos/{id}/video", get(equipe::le).post(equipe::abre))
        .route("/videos/{id}/sinais", post(equipe::manda))
        .route("/videos/{id}/ouvir", post(equipe::ouve))
        .route("/videos/{id}/comecou", post(equipe::comecou))
        .route("/videos/{id}/encerrar", post(equipe::encerra))
}

/// Corre enquanto o servidor viver: a sala que ninguém fechou acaba sozinha, e o que sobrou dos recados some.
pub async fn fecha_as_velhas(app: App) {
    loop {
        let t = Instant::now();
        let r = sqlx::query_scalar::<_, i64>("select fecha_videos_velhos()").fetch_one(&app.banco).await;
        nucleo::diario::rodou("Fechar vídeo esquecido", 1800, r.is_ok(), t.elapsed());
        if r.is_err() {
            tracing::error!("não deu para fechar os vídeos esquecidos");
        }
        tokio::time::sleep(Duration::from_secs(1800)).await;
    }
}
