//! O plano no papel: a comida e as trocas, como no celular. Sem caloria nem meta.

use std::fmt::Write;

use assinatura::{Casa, dados, papeis};
use axum::{extract::State, response::Response};
use nucleo::{App, Permissao, Resposta, erro::Caminho, sessao::Quem};
use papel::{Assinatura, Peca, Secao, Texto};
use uuid::Uuid;

use crate::{
    despensa::Despensa,
    planos::{self, Item, Refeicao},
};

/// Vírgula, e sem zero à toa: 1,5 e 2.
fn numero(v: f64) -> String {
    let t = format!("{v:.1}");
    t.strip_suffix(".0").map_or_else(|| t.replace('.', ","), str::to_owned)
}

/// "2 colher de sopa (50 g)" ou só "50 g".
fn quanto(gramas: f64, medida: Option<&str>, quantidade: Option<f64>) -> String {
    match (medida, quantidade) {
        (Some(m), Some(q)) => format!("{} {m} ({} g)", numero(q), numero(gramas)),
        (Some(m), None) => format!("{m} ({} g)", numero(gramas)),
        _ => format!("{} g", numero(gramas)),
    }
}

fn linha(i: &Item) -> String {
    let mut t = format!("- {}, {}", i.nome, quanto(i.gramas, i.medida.as_deref(), i.quantidade));
    if !i.trocas.is_empty() {
        let l: Vec<String> = i
            .trocas
            .iter()
            .map(|t| format!("{}, {}", t.nome, quanto(t.gramas, t.medida.as_deref(), t.quantidade)))
            .collect();
        let _ = write!(t, ". No lugar, pode ser: {}", l.join("; "));
    }
    t
}

fn secao(r: &Refeicao) -> Secao {
    let titulo = r.hora.as_ref().map_or_else(|| r.nome.clone(), |h| format!("{}, {h}", r.nome));
    let mut texto = r.itens.iter().map(linha).collect::<Vec<_>>().join("\n");
    if let Some(n) = &r.nota {
        let _ = write!(texto, "\n\n{n}");
    }
    Secao { titulo, texto: texto.trim().to_owned() }
}

/// A obra pede para ser citada onde os números dela aparecem.
fn fontes(d: &Despensa) -> Option<String> {
    let mut f: Vec<&str> = d.0.values().filter(|a| !a.proprio).map(|a| a.fonte.as_str()).collect();
    f.sort_unstable();
    f.dedup();
    (!f.is_empty()).then(|| format!("Alimentos: {}.", f.join("; ")))
}

pub async fn ve(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Response> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, "nutricao").await?;
    let mut tx = app.tx(&s).await?;
    let l = planos::busca(&mut tx, &s, id).await?;
    let d = l.despensa(&mut tx).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?;
    let paciente = match l.paciente_id {
        Some(p) => Some(dados::paciente(&mut tx, p, casa.hoje()).await?.papel),
        None => None,
    };
    let profissional = match l.profissional_id {
        Some(p) => Some(dados::profissional(&mut tx, p).await?.papel),
        None => None,
    };
    tx.commit().await?;

    let mut secoes: Vec<Secao> =
        l.refeicoes.iter().filter(|r| !r.itens.is_empty() || r.nota.is_some()).map(secao).collect();
    if !l.orientacoes.is_empty() {
        secoes.push(Secao { titulo: "Orientações".into(), texto: l.orientacoes.clone() });
    }
    if let Some(f) = fontes(&d) {
        secoes.push(Secao { titulo: "Fonte".into(), texto: f });
    }
    let dia = |d: Option<crate::tipos::Dia>| {
        d.map(|d| format!("{:02}/{:02}/{}", d.0.day(), u8::from(d.0.month()), d.0.year()))
    };
    let resumo = match (dia(l.de), dia(l.ate)) {
        (Some(de), Some(ate)) => Some(format!("De {de} a {ate}")),
        (Some(de), None) => Some(format!("A partir de {de}")),
        _ => None,
    };
    let assinatura = if profissional.is_some() { Assinatura::AMao } else { Assinatura::Nenhuma };
    let peca = Peca::Texto(Texto {
        titulo: l.nome.clone(),
        resumo,
        paciente,
        profissional,
        texto: String::new(),
        secoes,
        assinatura,
        assinam: vec![],
    });
    let pdf = match l.situacao.as_str() {
        "valendo" => casa.imprime(peca).await?,
        "encerrado" => casa.imprime_com(Some("encerrado"), peca).await?,
        _ => casa.rascunho(peca).await?,
    };
    Ok(papeis::resposta(pdf, &l.nome))
}
