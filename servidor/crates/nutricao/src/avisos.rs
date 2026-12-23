//! O que está no plano e bate com uma alergia da ficha. É um aviso: não barra nada, e quem decide é a pessoa.

use serde::Serialize;
use uuid::Uuid;

use crate::{despensa::Despensa, planos::Refeicao, tipos::palavras};

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Aviso {
    pub refeicao_id: Uuid,
    pub item_id: Uuid,
    /// O alimento, ou a troca, que levou o aviso.
    pub alimento: String,
    /// O que bateu: o alérgeno da receita, um ingrediente ou o próprio nome.
    pub por: String,
    /// Como está escrito na ficha.
    pub alergia: String,
}

/// Dizem o tipo da alergia, não a comida.
const VAZIAS: [&str; 12] = [
    "alergia",
    "alergico",
    "alergica",
    "intolerancia",
    "intolerante",
    "proteina",
    "proteinas",
    "derivados",
    "alimento",
    "alimentos",
    "para",
    "com",
];

/// "Camarões" e "camarão" são a mesma comida.
fn raiz(p: &str) -> String {
    for (fim, vira) in [("oes", "ao"), ("aes", "ao"), ("res", "r"), ("zes", "z"), ("s", "")] {
        if p.len() > fim.len()
            && let Some(t) = p.strip_suffix(fim)
        {
            return format!("{t}{vira}");
        }
    }
    p.to_owned()
}

fn chaves(t: &str) -> Vec<String> {
    palavras(t).iter().filter(|p| p.len() > 2 && !VAZIAS.contains(&p.as_str())).map(|p| raiz(p)).collect()
}

/// Alguma palavra que importa está nos dois.
fn bate(alergia: &[String], texto: &str) -> bool {
    let c = chaves(texto);
    alergia.iter().any(|a| c.contains(a))
}

pub fn avisos(refeicoes: &[Refeicao], d: &Despensa, alergias: &[String]) -> Vec<Aviso> {
    let alergias: Vec<(&String, Vec<String>)> =
        alergias.iter().map(|a| (a, chaves(a))).filter(|(_, c)| !c.is_empty()).collect();
    let mut sai: Vec<Aviso> = Vec::new();
    for r in refeicoes {
        for i in &r.itens {
            for id in std::iter::once(i.alimento_id).chain(i.trocas.iter().map(|t| t.alimento_id)) {
                let Some(a) = d.0.get(&id) else { continue };
                let textos = a
                    .receita
                    .iter()
                    .flat_map(|r| &r.alergenos)
                    .map(String::as_str)
                    .chain(std::iter::once(a.nome.as_str()))
                    .chain(a.partes.iter().map(|p| p.ingrediente.nome.as_str()));
                for (alergia, c) in &alergias {
                    if let Some(por) = textos.clone().find(|t| bate(c, t)) {
                        sai.push(Aviso {
                            refeicao_id: r.id,
                            item_id: i.id,
                            alimento: a.nome.clone(),
                            por: por.to_owned(),
                            alergia: (*alergia).clone(),
                        });
                    }
                }
            }
        }
    }
    sai
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn acha_a_mesma_comida_escrita_de_outro_jeito() {
        for (alergia, texto) in [
            ("Camarão", "Camarões à baiana"),
            ("Proteína do leite de vaca", "Leite"),
            ("AMENDOIM", "Paçoca, amendoim"),
            ("nozes", "Noz, crua"),
        ] {
            assert!(bate(&chaves(alergia), texto), "{alergia} e {texto}");
        }
        for (alergia, texto) in
            [("Penicilina", "Pão francês"), ("Proteína do ovo", "Proteína de soja"), ("Uva", "Luva")]
        {
            assert!(!bate(&chaves(alergia), texto), "{alergia} e {texto}");
        }
        assert!(chaves("Intolerância alimentos").is_empty());
    }
}
