//! Tela ao vivo fica aberta o dia inteiro. Sem vigia, quem perdeu o acesso continuaria recebendo nome de
//! paciente até fechar o navegador.

use std::{
    sync::{Arc, PoisonError},
    time::Duration,
};

use axum::{
    body::Body,
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use futures_util::StreamExt;
use tokio::{sync::broadcast::Receiver, time::Instant};

use crate::{App, Erro, Resposta, Sessao, eventos::Corte, sessao::Quem};

/// Abas e aparelhos da mesma pessoa. Acima disso é defeito ou abuso.
const TELAS_POR_PESSOA: u32 = 12;
/// Sem aviso nenhum, confere mesmo assim: a sessão vence, e um aviso pode se perder.
const CONFERE: Duration = Duration::from_secs(240);

struct Conta(App, Arc<Sessao>);

impl Conta {
    fn nova(app: &App, s: &Arc<Sessao>) -> Resposta<Self> {
        let mut m = app.eventos.por_pessoa.lock().unwrap_or_else(PoisonError::into_inner);
        let n = m.entry(s.usuario).or_insert(0);
        if *n >= TELAS_POR_PESSOA {
            return Err(Erro::Cheio);
        }
        *n += 1;
        drop(m);
        Ok(Self(app.clone(), s.clone()))
    }
}

impl Drop for Conta {
    fn drop(&mut self) {
        let mut m = self.0.eventos.por_pessoa.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(n) = m.get_mut(&self.1.usuario) {
            *n -= 1;
            if *n == 0 {
                m.remove(&self.1.usuario);
            }
        }
    }
}

/// Camada da rota ao vivo: fecha a tela na hora em que o acesso acaba ou o servidor vai parar.
///
/// # Errors
/// `SemSessao`, ou `Cheio` com telas demais da mesma pessoa.
pub async fn vigia(
    State(app): State<App>,
    Quem(s): Quem,
    pedido: Request,
    segue: Next,
) -> Resposta<Response> {
    let conta = Conta::nova(&app, &s)?;
    let cortes = app.eventos.ouve_cortes();
    // Confere de novo depois de começar a ouvir: um corte entre as duas coisas passaria batido.
    app.acha_sessao(s.clinica.clone(), s.resumo_token).await?;
    let (partes, corpo) = segue.run(pedido).await.into_parts();
    let corpo = corpo.into_data_stream().take_until(Box::pin(ate_cortar(conta, cortes)));
    Ok(Response::from_parts(partes, Body::from_stream(corpo)))
}

async fn ate_cortar(conta: Conta, mut cortes: Receiver<Corte>) {
    let Conta(app, s) = &conta;
    // Cada tela confere num momento um pouco diferente, para não irem juntas ao banco.
    let espera = CONFERE + Duration::from_millis(u64::from(s.resumo_token[0]) * 250);
    let mut prazo = Instant::now() + espera;
    loop {
        match tokio::time::timeout_at(prazo, cortes.recv()).await {
            Ok(Ok(Corte::Parando)) => return,
            Ok(Ok(Corte::Pessoa(c, u))) if (c, u) != (s.clinica.id, s.usuario) => continue,
            _ => prazo = Instant::now() + espera,
        }
        // Banco fora do ar não fecha a tela. Só a resposta clara de que a sessão acabou.
        if matches!(app.acha_sessao(s.clinica.clone(), s.resumo_token).await, Err(Erro::SemSessao)) {
            return;
        }
    }
}
