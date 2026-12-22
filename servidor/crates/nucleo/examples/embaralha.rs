//! Gera o resumo de uma senha para `banco/exemplo.sql`: `cargo run -p nucleo --example embaralha -- senha`
#![allow(clippy::print_stdout)]
#[tokio::main]
async fn main() -> Result<(), nucleo::Erro> {
    for s in std::env::args().skip(1) {
        println!("{}", nucleo::senha::embaralha(s).await?);
    }
    Ok(())
}
