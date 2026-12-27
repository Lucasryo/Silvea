//! A IA do Silvea: sugere com a fonte ao lado, a pessoa decide, e tudo fica anotado. Também ouve a consulta, com o
//! sim do paciente. O fornecedor fica atrás de `porta.rs`.

mod aberto;
mod ajuda;
mod assistente;
mod claude;
mod confere;
mod conversa;
mod fora;
mod gravacoes;
mod jeito;
mod marcas;
mod nomes;
mod numeros;
mod organiza;
mod ouvido;
mod pedidos;
pub mod porta;

use std::{env, sync::Arc, time::Duration};

use axum::{
    Extension, Router,
    routing::{get, post, put},
};
use nucleo::App;
pub use porta::Ia;
use porta::{Cabeca, Ouvido};

pub fn rotas(ia: Ia) -> Router<App> {
    Router::new()
        .route("/ia", get(pedidos::situacao))
        .route("/ia/acordo", put(pedidos::acorda))
        .route("/ia/pedidos", get(pedidos::lista))
        .route("/ia/pedidos/{id}", get(pedidos::le))
        .route("/ia/pedidos/{id}/decidir", post(pedidos::decide))
        .route("/ia/perguntas", post(numeros::pergunta))
        .route("/ia/conversa", post(conversa::le))
        .route("/assistente/jeito", get(jeito::le).put(jeito::guarda))
        .route("/assistente/conversas", get(assistente::lista))
        .route("/assistente/conversas/{id}", get(assistente::le).delete(assistente::apaga))
        .route("/assistente/conversas/{id}/falas", post(assistente::fala))
        .route("/assistente/conversas/{id}/voltar", post(assistente::volta))
        .route("/atendimentos/{id}/organizar", post(organiza::organiza))
        .route("/atendimentos/{id}/ajuda-ia", put(ajuda::conta))
        .route("/atendimentos/{id}/gravacoes", get(gravacoes::ultima).post(gravacoes::comeca))
        .route("/gravacoes/{id}", get(gravacoes::le).delete(gravacoes::apaga))
        .route("/gravacoes/{id}/pedacos/{n}", put(gravacoes::pedaco))
        .route("/gravacoes/{id}/parar", post(gravacoes::para))
        .layer(Extension(ia))
}

/// O que o servidor tem, pelas variáveis de ambiente. Nada configurado é um servidor sem IA, e tudo bem.
///
/// # Errors
/// Quando uma variável está lá e não serve.
pub fn do_ambiente() -> Result<Ia, String> {
    // Já instalado por outra parte do programa: vale o que está lá. É a mesma biblioteca da conexão com o banco.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let le = |n: &str| env::var(n).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    let cabeca: Option<Arc<dyn Cabeca>> = match (le("SILVEA_IA_CHAVE"), le("SILVEA_IA_MODELO")) {
        // Com endereço, é um fornecedor de modelo aberto, ou máquina nossa.
        (Some(c), Some(m)) => Some(match le("SILVEA_IA_ENDERECO") {
            Some(u) => Arc::new(aberto::Aberto::novo(&u, c, m, le("SILVEA_IA_MAIS").as_deref())?),
            None => Arc::new(claude::Claude::novo(c, m)?),
        }),
        (None, None) => None,
        _ => return Err("SILVEA_IA_CHAVE e SILVEA_IA_MODELO andam juntas".into()),
    };
    let ouvido: Option<Arc<dyn Ouvido>> = match le("SILVEA_OUVIDO") {
        Some(u) => Some(Arc::new(ouvido::Whisper::novo(&u)?)),
        None => None,
    };
    let mut ia = Ia::nova(cabeca, ouvido);
    // Dólares por milhão de sinais, entrada e saída: "3,15". O mesmo número é milésimo de dólar por mil.
    if let Some(p) = le("SILVEA_IA_PRECOS") {
        ia.precos = precos(&p).ok_or("SILVEA_IA_PRECOS é entrada e saída, como 3,15")?;
    }
    Ok(ia)
}

fn precos(t: &str) -> Option<(i64, i64)> {
    let (a, b) = t.split_once(',')?;
    #[allow(clippy::cast_possible_truncation)]
    let v = |x: &str| {
        x.trim()
            .parse::<f64>()
            .ok()
            .filter(|n| (0.0..10_000.0).contains(n))
            .map(|n| (n * 1000.0).round() as i64)
    };
    Some((v(a)?, v(b)?))
}

/// Corre enquanto o servidor viver: a conversa escrita não fica para sempre.
pub async fn limpa_conversas(app: App) {
    loop {
        let t = std::time::Instant::now();
        let r = sqlx::query_scalar::<_, i64>("select apaga_conversas_velhas()").fetch_one(&app.banco).await;
        nucleo::diario::rodou("Apagar conversa antiga", 3600, r.is_ok(), t.elapsed());
        match r {
            Ok(0) => {}
            Ok(n) => tracing::info!(conversas = n, "conversas antigas apagadas"),
            Err(_) => tracing::error!("não deu para apagar as conversas antigas"),
        }
        let t = std::time::Instant::now();
        let r = limpa_assistente(&app).await;
        nucleo::diario::rodou("Apagar conversa antiga do Assistente", 3600, r.is_ok(), t.elapsed());
        match r {
            Ok(0) => {}
            Ok(n) => tracing::info!(conversas = n, "conversas antigas do Assistente apagadas"),
            Err(_) => tracing::error!("não deu para apagar as conversas antigas do Assistente"),
        }
        tokio::time::sleep(Duration::from_secs(3600)).await;
    }
}

/// Aos poucos, para nenhuma ida ao banco demorar. O teto de voltas é só para nunca prender a rotina.
async fn limpa_assistente(app: &App) -> Result<i64, sqlx::Error> {
    let mut total = 0;
    for _ in 0..200 {
        let n: i64 =
            sqlx::query_scalar("select apaga_conversas_do_assistente()").fetch_one(&app.banco).await?;
        total += n;
        if n == 0 {
            break;
        }
    }
    Ok(total)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn preco_vira_conta_certa() {
        let mut ia = Ia::nova(None, None);
        ia.precos = precos("3, 15").unwrap_or_default();
        let r = porta::Respondeu { valor: serde_json::Value::Null, entrada: 2000, saida: 1000 };
        // 2 mil a US$ 3 o milhão é 0,006; mil a US$ 15 é 0,015: 21 mil milionésimos.
        assert_eq!(ia.custo(&r), 21_000);
        assert_eq!(precos("três"), None);
    }
}
