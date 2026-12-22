//! O programa que vai para o servidor. `silvea migrar` atualiza o banco, `silvea` atende.

mod rotas;

use std::{env, error::Error, str::FromStr, time::Duration};

use nucleo::{
    App, Config,
    banco::{MIGRACOES, conecta},
    eventos,
};
use sqlx::{Connection, PgConnection, postgres::PgConnectOptions};
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
};

#[global_allocator]
static MEMORIA: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn le<T: FromStr>(nome: &str, padrao: T) -> Result<T, String> {
    match env::var(nome) {
        Ok(v) => v.parse().map_err(|_| format!("{nome} tem um valor que não serve")),
        Err(_) => Ok(padrao),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("SILVEA_REGISTRO").unwrap_or_else(|_| "info".into()),
        )
        .init();
    let banco_url = env::var("SILVEA_BANCO").map_err(|_| "falta SILVEA_BANCO")?;

    if env::args().nth(1).as_deref() == Some("migrar") {
        // Migração usa o dono do esquema. O servidor nunca precisa desta senha.
        let dono = env::var("SILVEA_BANCO_DONO").unwrap_or(banco_url);
        let mut con = PgConnection::connect(&dono).await?;
        MIGRACOES.run(&mut con).await?;
        tracing::info!("banco em dia");
        return Ok(());
    }

    let config = Config {
        dominio_base: le("SILVEA_DOMINIO", "localhost".to_string())?,
        conexoes: le("SILVEA_CONEXOES", 20)?,
        simultaneos: le("SILVEA_SIMULTANEOS", 256)?,
        cookie_seguro: le("SILVEA_COOKIE_SEGURO", true)?,
        banco_url,
    };
    let banco = conecta(PgConnectOptions::from_str(&config.banco_url)?, config.conexoes).await?;
    let app = App::novo(config, banco);
    tokio::spawn(eventos::ouve(app.clone()));

    let porta = TcpListener::bind(("0.0.0.0", le("SILVEA_PORTA", 8081)?)).await?;
    tracing::info!(endereco = %porta.local_addr()?, "no ar");
    let web = env::var("SILVEA_WEB").unwrap_or_else(|_| "../web/dist".into());
    axum::serve(porta, rotas::todas(app.clone(), &web)).with_graceful_shutdown(ate_parar()).await?;
    app.banco.close().await;
    Ok(())
}

/// Parou de aceitar gente nova e termina o que começou. Tela com evento aberto é cortada em 10 segundos e
/// volta sozinha em outro servidor.
async fn ate_parar() {
    let mut term = match signal(SignalKind::terminate()) {
        Ok(t) => t,
        Err(_) => return std::future::pending().await,
    };
    tokio::select! {
        _ = term.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
    tracing::info!("parando");
    tokio::spawn(async {
        tokio::time::sleep(Duration::from_secs(10)).await;
        std::process::exit(0);
    });
}
