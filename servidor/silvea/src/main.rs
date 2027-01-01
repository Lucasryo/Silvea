//! O programa que vai para o servidor. `silvea migrar` atualiza o banco, `silvea` atende, `silvea pronto` diz se já
//! dá para mandar gente e `silvea plataforma` cria quem cuida das clínicas.

mod catalogo;
#[cfg(test)]
mod cobertura;
mod comercio;
mod distancia;
#[cfg(test)]
mod entrega;
mod fichas;
mod instalar;
#[cfg(test)]
mod juntos;
#[cfg(test)]
mod muros;
mod online;
mod ouvido;
#[cfg(test)]
mod planos;
#[cfg(test)]
mod profissoes;
mod rotas;
mod site;
mod vitrine;

use std::{env, error::Error, path::Path, str::FromStr, time::Duration};

use axum::serve::{Listener, ListenerExt};
use nucleo::{
    App, Config,
    banco::{MIGRACOES, conecta, migra},
    cofre::Cofre,
    estado::Rele,
    eventos,
    limites::avisa_recusas,
};
use sqlx::{Connection, PgConnection, migrate::Migrator, postgres::PgConnectOptions};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    signal::unix::{SignalKind, signal},
    sync::watch,
};
use tracing_subscriber::prelude::*;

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
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_env("SILVEA_REGISTRO").unwrap_or_else(|_| "info".into()),
        )
        .with(tracing_subscriber::fmt::layer().json())
        .with(ouvido::Ouvido)
        .init();
    if env::args().nth(1).as_deref() == Some("pronto") {
        return pergunta_pronto().await;
    }
    let banco_url = env::var("SILVEA_BANCO").map_err(|_| "falta SILVEA_BANCO")?;

    if env::args().nth(1).as_deref() == Some("migrar") {
        // Migração usa o dono do esquema. O servidor nunca precisa desta senha.
        let dono = env::var("SILVEA_BANCO_DONO").unwrap_or(banco_url);
        let mut con = PgConnection::connect(&dono).await?;
        // O CI usa a pasta para montar o banco como estava antes e subir as novas por cima.
        match env::var("SILVEA_MIGRACOES") {
            Ok(pasta) => drop(migra(&mut con, &Migrator::new(Path::new(&pasta)).await?).await?),
            Err(_) => {
                let de_depois = migra(&mut con, &MIGRACOES).await?;
                if de_depois.is_empty() {
                    catalogo::grava(&mut con).await?;
                    catalogo::grava_alimentos(&mut con).await?;
                } else {
                    // O catálogo fica como está: o que a versão mais nova gravou é melhor que o daqui.
                    tracing::info!(migracoes = ?de_depois, "o banco já esteve numa versão mais nova, e este programa serve nele");
                }
            }
        }
        tracing::info!("banco em dia");
        return Ok(());
    }

    if env::args().nth(1).as_deref() == Some("plataforma") {
        return cria_da_plataforma(&env::var("SILVEA_BANCO_DONO").unwrap_or(banco_url)).await;
    }

    let config = Config {
        dominio_base: le("SILVEA_DOMINIO", "localhost".to_string())?,
        conexoes: le("SILVEA_CONEXOES", 20)?,
        simultaneos: le("SILVEA_SIMULTANEOS", 256)?,
        cookie_seguro: le("SILVEA_COOKIE_SEGURO", true)?,
        cofre: env::var("SILVEA_COFRE")
            .ok()
            .filter(|v| !v.is_empty())
            .map(|v| Cofre::novo(&v))
            .transpose()?,
        rele: Rele::le(&le("SILVEA_RELE", String::new())?, &le("SILVEA_RELE_SEGREDO", String::new())?)?,
        porta: le("SILVEA_PORTA", 8081)?,
        correio_pasta: env::var_os("SILVEA_CORREIO_PASTA").filter(|v| !v.is_empty()).map(Into::into),
        correio_por_dia: le("SILVEA_CORREIO_DIA", 60)?,
        banco_url,
    };
    if config.cofre.is_none() {
        tracing::warn!("sem SILVEA_COFRE: segundo fator desligado, e ninguém entra na plataforma");
    }
    if config.rele.is_none() {
        tracing::info!("sem SILVEA_RELE: vídeo só entre aparelhos que se alcançam sozinhos");
    }
    if config.correio_pasta.is_some() {
        // Numa pasta do servidor, o link de senha de todo mundo ficaria à mão de quem abrisse o disco.
        if config.cookie_seguro {
            return Err("SILVEA_CORREIO_PASTA só vale no computador de quem desenvolve".into());
        }
        tracing::warn!("o e-mail cai na pasta de SILVEA_CORREIO_PASTA e não sai");
    }
    let ia = ia::do_ambiente()?;
    if let Ok(pem) = env::var("SILVEA_RAIZ_DE_TESTE") {
        // Certificado inventado assinando receita de gente seria falsidade: em servidor de verdade nem sobe.
        if config.cookie_seguro {
            return Err("SILVEA_RAIZ_DE_TESTE só vale no computador de quem desenvolve".into());
        }
        assinatura::aceita_raiz_de_teste(&std::fs::read_to_string(pem)?);
        tracing::warn!("aceitando certificado de teste");
    }
    let banco = conecta(PgConnectOptions::from_str(&config.banco_url)?, config.conexoes).await?;
    let app = App::novo(config, banco);
    // O primeiro papel do dia não paga a abertura das letras.
    tokio::task::spawn_blocking(papel::aquece);
    tokio::spawn(eventos::ouve(app.clone()));
    tokio::spawn(avisa_recusas(app.clone()));
    tokio::spawn(recibos::manda_sempre(app.clone(), rotas::emissor()));
    tokio::spawn(relatorios::fecha_os_dias(app.clone()));
    tokio::spawn(clinico::confere_sempre(app.clone()));
    tokio::spawn(ia::limpa_conversas(app.clone()));
    tokio::spawn(video::fecha_as_velhas(app.clone()));
    tokio::spawn(plataforma::bate_sempre(app.clone()));
    let (para, parou) = watch::channel(false);
    let rotinas = tokio::spawn(operacao::roda_rotinas(app.clone(), parou.clone()));
    tokio::spawn(financeiro::pergunta_ao_banco(app.clone(), parou.clone()));
    let avisos = tokio::spawn(ligacoes::trabalha(app.clone(), parou));

    // Resposta curta sai na hora, sem esperar encher um pacote.
    let porta = TcpListener::bind(("0.0.0.0", app.config.porta)).await?.tap_io(|c| {
        let _ = c.set_nodelay(true);
    });
    tracing::info!(endereco = %porta.local_addr()?, "no ar");
    let web = env::var("SILVEA_WEB").unwrap_or_else(|_| "../web/dist".into());
    // `into_make_service` importa: sem ele o axum copia a tabela de rotas inteira a cada conexão, uns 100 KB por
    // tela aberta, e piora a cada rota nova.
    let servico = rotas::todas(app.clone(), &web, ia).into_make_service();
    axum::serve(porta, servico).with_graceful_shutdown(ate_parar(app.clone(), para)).await?;
    // O aviso que já saiu termina de anotar a resposta. Os 10 segundos de `ate_parar` valem para ele também.
    let _ = avisos.await;
    let _ = rotinas.await;
    let _ = plataforma::bate_ja(&app).await;
    app.banco.close().await;
    Ok(())
}

/// `silvea plataforma <e-mail> <nome>`, com a senha na entrada padrão: cria quem entra em `painel.<base>`, ou troca
/// a senha, zera o segundo fator e fecha as sessões dela. Não há rota para isto: quem alcança a plataforma alcança
/// todas as clínicas.
async fn cria_da_plataforma(dono: &str) -> Result<(), Box<dyn Error>> {
    let email = env::args().nth(2).unwrap_or_default().trim().to_lowercase();
    let nome = env::args().skip(3).collect::<Vec<_>>().join(" ");
    if !email.contains('@') || nome.trim().chars().count() < 2 {
        return Err("use: silvea plataforma <e-mail> <nome>, com a senha na entrada padrão".into());
    }
    // Programa de uma tarefa só: esperar aqui não atrasa ninguém.
    let senha = std::io::read_to_string(std::io::Read::take(std::io::stdin(), 400))?;
    let senha = senha.trim_end_matches(['\r', '\n']).to_owned();
    if !(14..=200).contains(&senha.len()) || senha.to_lowercase().contains(&email) {
        return Err("use uma senha de 14 a 200 letras".into());
    }
    let hash = nucleo::senha::embaralha(senha).await?;
    let mut con = PgConnection::connect(dono).await?;
    sqlx::query(
        "with u as (insert into plataforma_usuarios (id, nome, email, senha_hash) values ($1, $2, $3, $4) \
                    on conflict (email) do update set nome = excluded.nome, senha_hash = excluded.senha_hash, \
                      ativo = true, papel = 'dono' returning id), \
              f as (delete from plataforma_fatores where usuario_id in (select id from u)) \
         delete from plataforma_sessoes where usuario_id in (select id from u)",
    )
    .bind(nucleo::novo_id())
    .bind(nome.trim())
    .bind(&email)
    .bind(hash)
    .execute(&mut con)
    .await?;
    tracing::info!("pessoa da plataforma pronta");
    Ok(())
}

/// `silvea pronto`: a imagem final não tem `curl`, então o próprio programa pergunta se está atendendo.
async fn pergunta_pronto() -> Result<(), Box<dyn Error>> {
    let pergunta = async {
        let mut c = TcpStream::connect(("127.0.0.1", le("SILVEA_PORTA", 8081)?)).await?;
        c.write_all(b"GET /pronto HTTP/1.0\r\n\r\n").await?;
        let mut r = [0u8; 12];
        c.read_exact(&mut r).await?;
        if r.ends_with(b" 200") { Ok(()) } else { Err("ainda não está pronto".into()) }
    };
    tokio::time::timeout(Duration::from_secs(3), pergunta).await?
}

/// Parou de aceitar gente nova e termina o que começou. Tela ao vivo fecha na hora e volta sozinha em outro
/// servidor. O que passar de 10 segundos é cortado.
async fn ate_parar(app: App, para: watch::Sender<bool>) {
    let mut term = match signal(SignalKind::terminate()) {
        Ok(t) => t,
        Err(_) => return std::future::pending().await,
    };
    tokio::select! {
        _ = term.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
    tracing::info!("parando");
    app.eventos.fecha_telas();
    let _ = para.send(true);
    tokio::spawn(async {
        tokio::time::sleep(Duration::from_secs(10)).await;
        std::process::exit(0);
    });
}
