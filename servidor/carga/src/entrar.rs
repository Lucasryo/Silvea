//! Oito da manhã: todo mundo digita a senha no mesmo segundo, com gente já trabalhando.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use reqwest::Method;
use serde_json::json;

use crate::{
    Opcoes, Resultado, SENHA, Sorte,
    medida::{Pedidor, Pessoa, falha, micros, ms, novo, tranca},
};

pub async fn entrar(o: &Opcoes) -> Resultado<bool> {
    let pessoas: u32 = o.pega("pessoas", 1200)?;
    let clinicas: u32 = o.pega("clinicas", 30)?;
    let dentro: u32 = o.pega("dentro", 200)?;
    let limite: f64 = o.pega("limite-p95-ms", 50.0)?;
    let p = Arc::new(Pedidor::novo(
        &o.pega("alvo", "http://127.0.0.1:8081".to_owned())?,
        o.pega("dominio", "localhost".to_owned())?,
        Duration::from_secs(3),
    )?);
    p.confere_no_ar().await?;

    // Quem já está dentro: um pedido por segundo cada, antes e durante a fila.
    let acabou = Arc::new(AtomicU64::new(0));
    let mut quem_esta = tokio::task::JoinSet::new();
    for i in 0..dentro {
        let (p, acabou) = (p.clone(), acabou.clone());
        quem_esta.spawn(async move {
            let eu = Pessoa::nova(i, clinicas);
            let mut s = Sorte::nova(u64::from(i) + 7);
            tokio::time::sleep(Duration::from_millis(s.ate(2000))).await;
            while acabou.load(Relaxed) == 0 {
                p.pede(&eu, "quem já está dentro", Method::GET, "/eu", None, None).await?;
                tokio::time::sleep(Duration::from_millis(500 + s.ate(1000))).await;
            }
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
        });
    }
    tokio::time::sleep(Duration::from_secs(4)).await;

    let (ate_dentro, voltas) = (Arc::new(std::sync::Mutex::new(novo()?)), Arc::new(AtomicU64::new(0)));
    let comeco = Instant::now();
    let mut fila = tokio::task::JoinSet::new();
    for i in 0..pessoas {
        let (p, ate_dentro, voltas) = (p.clone(), ate_dentro.clone(), voltas.clone());
        fila.spawn(async move {
            let mut eu = Pessoa::nova(i, clinicas);
            eu.cookie.clear();
            let mut s = Sorte::nova(u64::from(i) + 99);
            tokio::time::sleep(Duration::from_millis(s.ate(1000))).await;
            let chegou = Instant::now();
            let corpo = json!({ "email": eu.email(), "senha": SENHA });
            for _ in 0..20 {
                let v = p.pede(&eu, "entrar", Method::POST, "/entrar", Some(&corpo), None).await?;
                if v.codigo == 503 {
                    // A tela espera o que o servidor pediu e tenta sozinha.
                    voltas.fetch_add(1, Relaxed);
                    tokio::time::sleep(Duration::from_millis(v.espera * 1000 + s.ate(500))).await;
                    continue;
                }
                if !falha(v.codigo) {
                    tranca(&ate_dentro).record(micros(chegou.elapsed()))?;
                }
                break;
            }
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
        });
    }
    while let Some(r) = fila.join_next().await {
        r??;
    }
    let durou = comeco.elapsed().as_secs_f64();
    let memoria = p.pronto().await.and_then(|v| v["memoria_mb"].as_u64()).unwrap_or(0);
    acabou.store(1, Relaxed);
    while let Some(r) = quem_esta.join_next().await {
        r??;
    }

    p.mostra(durou, limite)?;
    let h = tranca(&ate_dentro);
    println!(
        "entraram {} de {pessoas} em {durou:.1} s ({:.0} por segundo); até estar dentro: p50 {:.1} s, p95 {:.1} s, última {:.1} s; {} pedidos para voltar depois",
        h.len(),
        h.len() as f64 / durou,
        ms(&h, 0.5) / 1000.0,
        ms(&h, 0.95) / 1000.0,
        h.max() as f64 / 1e6,
        voltas.load(Relaxed)
    );
    let (p95, erros) = {
        let l = tranca(&p.linhas);
        l.get("quem já está dentro").map_or((f64::MAX, 1), |l| (l.p95(), l.erros()))
    };
    println!("quem já estava dentro: p95 {p95:.1} ms (meta {limite:.0}), erros {erros}");
    if memoria > 0 {
        println!("servidor: {memoria} MB");
    }
    let bom = h.len() == u64::from(pessoas) && p95 <= limite && erros == 0;
    println!("{}", if bom { "dentro das metas" } else { "FORA DAS METAS" });
    Ok(bom)
}
