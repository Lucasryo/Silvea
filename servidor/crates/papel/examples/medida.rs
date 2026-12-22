//! Tempo e memória de desenhar: `cargo run --release -p papel --example medida -- 500`.
//! Cada folha leva um nome diferente, como no dia a dia: sem isso o Typst devolveria a conta já feita.

use std::{error::Error, fs, time::Instant};

fn memoria_mb() -> u64 {
    let s = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kb = s.lines().find_map(|l| l.strip_prefix("VmRSS:")).unwrap_or_default();
    kb.trim().trim_end_matches(" kB").parse::<u64>().unwrap_or(0) / 1024
}

fn main() -> Result<(), Box<dyn Error>> {
    let vezes: usize = std::env::args().nth(1).unwrap_or_else(|| "500".into()).parse()?;
    papel::aquece();
    eprintln!("memória depois de aquecer: {} MB", memoria_mb());
    for (nome, folha) in [
        ("receita", papel::exemplos::receita()),
        ("atestado", papel::exemplos::atestado_afastamento()),
        ("rdo", papel::exemplos::rdo()),
        ("relatório de 3 folhas", papel::exemplos::relatorio_deitado()),
    ] {
        let mut tempos = vec![];
        for n in 0..vezes {
            let mut f = folha.clone();
            f.timbre.subtitulo = Some(format!("Pedido {n}"));
            match &mut f.peca {
                papel::Peca::Receita(r) => r.paciente.nome = format!("Pessoa {n}"),
                papel::Peca::Atestado(a) => a.paciente.nome = format!("Pessoa {n}"),
                _ => {}
            }
            let t = Instant::now();
            papel::desenha(&f)?;
            tempos.push(t.elapsed());
        }
        tempos.sort_unstable();
        let em = |p: usize| tempos.get(tempos.len() * p / 100).copied().unwrap_or_default();
        eprintln!("{nome}: p50 {:?}, p95 {:?}, memória {} MB", em(50), em(95), memoria_mb());
    }
    Ok(())
}
