//! As marcas que o validador do ITI procura em documento de saúde.
//!
//! Lista de `https://validar.iti.gov.br/guia-desenvolvedor.html`. Valor vazio no tipo do documento é como fazem as
//! implementações que passam lá.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Documento {
    Receita,
    Atestado,
    PedidoExame,
    LaudoLaboratorial,
    RegistroDeAtendimento,
    RelatorioMedico,
}

/// Marcas do documento e de quem assina. `conselho` é a sigla. Conselho que a lista não tem fica de fora: marca
/// errada é pior que nenhuma.
#[must_use]
pub fn marcas(
    d: Documento,
    conselho: &str,
    numero: &str,
    uf: &str,
    especialidade: &str,
) -> Vec<(String, String)> {
    let tipo = match d {
        Documento::Receita => 1,
        Documento::Atestado => 2,
        Documento::PedidoExame => 3,
        Documento::LaudoLaboratorial => 4,
        Documento::RegistroDeAtendimento => 6,
        Documento::RelatorioMedico => 11,
    };
    let limpo = |t: &str| t.chars().filter(char::is_ascii_alphanumeric).collect::<String>();
    let mut sai = vec![(format!("2.16.76.1.12.1.{tipo}"), String::new())];
    let conta = match conselho {
        "CRM" => 2,
        "CRO" => 12,
        _ => return sai,
    };
    // Especialidade só vai como código. Texto livre, com acento, o validador não espera.
    let especialidade =
        Some(limpo(especialidade)).filter(|e| e.len() == especialidade.len()).unwrap_or_default();
    for (n, v) in [(1, limpo(numero)), (2, limpo(uf)), (3, especialidade)] {
        sai.push((format!("2.16.76.1.4.2.{conta}.{n}"), v));
    }
    if d == Documento::Receita {
        // Lugar de quem vai entregar o remédio: a farmácia preenche na assinatura dela.
        sai.extend((1..=3).map(|n| (format!("2.16.76.1.4.2.3.{n}"), String::new())));
    }
    sai
}
