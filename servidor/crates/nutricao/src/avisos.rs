//! O que está no plano e bate com uma alergia da ficha. É um aviso: não barra nada, e quem decide é a pessoa.

use serde::Serialize;
use uuid::Uuid;

use crate::{
    despensa::Despensa,
    planos::Refeicao,
    tipos::{limpa, palavras},
};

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
const VAZIAS: [&str; 13] = [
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
    // "Proteína do leite de vaca" não é a vaca atolada.
    "vaca",
];

/// A ficha diz "lactose" e o plano diz "queijo": a palavra não está nos dois, e a alergia está. Tudo sem acento e no
/// singular, como `chaves` devolve. Duas palavras juntas pedem as duas.
struct Familia {
    /// Como se escreve a alergia.
    dita: &'static [&'static str],
    /// O que costuma levar.
    leva: &'static [&'static str],
    grupo: Option<&'static str>,
}

const DO_MAR: &[&str] = &[
    "camarao",
    "caranguejo",
    "siri",
    "lagosta",
    "lagostim",
    "lula",
    "polvo",
    "marisco",
    "mexilhao",
    "ostra",
    "vieira",
    "sururu",
    "vongole",
    "acaraje",
    "vatapa",
    "tacaca",
    "cuxa",
];

#[rustfmt::skip]
const FAMILIAS: [Familia; 8] = [
    Familia {
        dita: &["leite", "lactose", "lacteo", "laticinio", "caseina", "aplv"],
        leva: &["leite", "lacteo", "lactea", "queijo", "iogurte", "requeijao", "ricota", "mozarela", "mussarela", "parmesao",
            "manteiga", "coalhada", "achocolatado", "capuccino", "cappuccino", "chantilly", "sorvete", "pudim", "bolo",
            "estrogonofe", "strogonoff", "whey"],
        grupo: Some("leite e derivados"),
    },
    Familia {
        dita: &["gluten", "trigo", "celiaca", "celiaco", "centeio", "cevada"],
        leva: &["gluten", "trigo", "centeio", "cevada", "malte", "aveia", "pao", "torrada", "biscoito", "bolacha", "wafer",
            "bolo", "macarrao", "lasanha", "pastel", "rosca", "milanesa", "empanado", "empanada", "empada", "coxinha",
            "esfiha", "croissant", "pizza", "panqueca", "tabule", "quibe", "semola", "semolina", "cerveja", "shoyu",
            "yakisoba", "vatapa", "farinha lactea"],
        grupo: None,
    },
    Familia {
        dita: &["ovo", "albumina", "ovoalbumina"],
        leva: &["ovo", "gema", "omelete", "maionese", "quindim", "suspiro", "merengue", "pudim", "bolo", "milanesa",
            "empanado", "panqueca", "salpicao", "pao queijo", "bife cavalo", "virado paulista"],
        grupo: Some("ovos e derivados"),
    },
    Familia { dita: &["soja"], leva: &["soja", "tofu", "shoyu", "misso", "edamame", "tempeh", "yakisoba"], grupo: None },
    Familia { dita: &["amendoim"], leva: &["amendoim", "pacoca", "moleque", "vatapa"], grupo: None },
    Familia {
        dita: &["castanha", "noz", "oleaginosa", "amendoa", "avela", "pistache", "macadamia"],
        leva: &["castanha", "noz", "amendoa", "avela", "pistache", "macadamia", "peca", "vatapa"],
        grupo: None,
    },
    Familia {
        dita: &["peixe", "pescado", "fruto mar"],
        leva: &["peixe", "atum", "sardinha", "bacalhau", "salmao", "tilapia", "merluza", "pescada", "anchova", "aliche"],
        grupo: Some("pescados e frutos do mar"),
    },
    Familia { dita: &["camarao", "crustaceo", "marisco", "molusco", "fruto mar", "caranguejo", "siri", "lagosta", "lula", "polvo"], leva: DO_MAR, grupo: None },
];

/// O que tem nome de uma coisa e é outra: leite de coco não é leite, manteiga de amendoim não é manteiga, pão de queijo
/// não leva trigo, noz-moscada não é noz.
const FINGE: [(&str, &[&str]); 5] = [
    ("leite", &["coco", "soja", "amendoa", "arroz", "aveia", "castanha"]),
    ("manteiga", &["amendoim", "cacau", "coco"]),
    ("queijo", &["soja", "tofu"]),
    ("pao", &["queijo"]),
    ("noz", &["moscada"]),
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

/// Todas as palavras de `frase` estão em `c`?
fn tem(c: &[String], frase: &str) -> bool {
    frase.split(' ').all(|p| c.iter().any(|x| x == p))
}

/// As palavras do alimento, sem as que fingem. "Pão com queijo" tem pão; "pão de queijo", não.
fn sem_fingir(texto: &str) -> Vec<String> {
    let l: Vec<String> = palavras(texto).iter().filter(|p| p.len() > 2).map(|p| raiz(p)).collect();
    let finge = |i: usize| {
        FINGE.iter().any(|(nome, de)| l[i] == *nome && l.get(i + 1).is_some_and(|d| de.contains(&d.as_str())))
    };
    (0..l.len()).filter(|i| !finge(*i)).map(|i| l[i].clone()).collect()
}

/// O que a ficha diz, já com as famílias a que pertence.
struct Alergia<'a> {
    escrita: &'a str,
    chaves: Vec<String>,
    familias: Vec<&'static Familia>,
}

impl<'a> Alergia<'a> {
    fn le(escrita: &'a str) -> Option<Self> {
        let chaves = chaves(escrita);
        let familias = FAMILIAS.iter().filter(|f| f.dita.iter().any(|d| tem(&chaves, d))).collect();
        (!chaves.is_empty()).then_some(Self { escrita, chaves, familias })
    }

    /// Alguma palavra que importa está nos dois, ou o alimento é da família do que a ficha diz.
    fn bate(&self, texto: &str, grupo: &str) -> bool {
        let todas = chaves(texto);
        let c = sem_fingir(texto);
        let grupo = limpa(grupo);
        self.chaves.iter().any(|a| todas.contains(a))
            || self.familias.iter().any(|f| {
                f.leva.iter().any(|l| tem(if l.contains(' ') { &todas } else { &c }, l))
                    // Quem não come peixe pode comer camarão: o marisco tem a família dele.
                    || (f.grupo == Some(grupo.as_str()) && !DO_MAR.iter().any(|m| tem(&c, m)))
            })
    }
}

pub fn avisos(refeicoes: &[Refeicao], d: &Despensa, alergias: &[String]) -> Vec<Aviso> {
    let alergias: Vec<Alergia> = alergias.iter().filter_map(|a| Alergia::le(a)).collect();
    let mut sai: Vec<Aviso> = Vec::new();
    for r in refeicoes {
        for i in &r.itens {
            for id in std::iter::once(i.alimento_id).chain(i.trocas.iter().map(|t| t.alimento_id)) {
                let Some(a) = d.0.get(&id) else { continue };
                let textos = a
                    .receita
                    .iter()
                    .flat_map(|r| &r.alergenos)
                    .map(|t| (t.as_str(), ""))
                    .chain(std::iter::once((a.nome.as_str(), a.grupo.as_str())))
                    .chain(a.partes.iter().map(|p| (p.ingrediente.nome.as_str(), p.grupo.as_str())));
                for alergia in &alergias {
                    if let Some((por, _)) = textos.clone().find(|(t, g)| alergia.bate(t, g)) {
                        sai.push(Aviso {
                            refeicao_id: r.id,
                            item_id: i.id,
                            alimento: a.nome.clone(),
                            por: por.to_owned(),
                            alergia: alergia.escrita.to_owned(),
                        });
                    }
                }
            }
        }
    }
    sai
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    fn bate(alergia: &str, texto: &str, grupo: &str) -> bool {
        Alergia::le(alergia).is_some_and(|a| a.bate(texto, grupo))
    }

    /// Nome e grupo dos alimentos que o produto usa.
    fn de_verdade() -> Vec<(&'static str, &'static str)> {
        include_str!("../../../../banco/catalogo/alimentos.tsv")
            .lines()
            .filter_map(|l| {
                let mut c = l.split('\t');
                Some((c.next()?, c.next()?))
            })
            .collect()
    }

    #[test]
    fn acha_a_mesma_comida_escrita_de_outro_jeito() {
        for (alergia, texto) in [
            ("Camarão", "Camarões à baiana"),
            ("Proteína do leite de vaca", "Leite"),
            ("AMENDOIM", "Paçoca, amendoim"),
            ("nozes", "Noz, crua"),
        ] {
            assert!(bate(alergia, texto, ""), "{alergia} e {texto}");
        }
        assert!(bate("Glúten", "Pão com queijo", "") && !bate("Glúten", "Pão de queijo", ""));
        for (alergia, texto) in
            [("Penicilina", "Pão francês"), ("Proteína do ovo", "Proteína de soja"), ("Uva", "Luva")]
        {
            assert!(!bate(alergia, texto, ""), "{alergia} e {texto}");
        }
        assert!(Alergia::le("Intolerância alimentos").is_none());
    }

    /// A ficha diz a substância ou a família, e o plano diz a comida.
    #[test]
    fn avisa_pela_familia_da_comida() {
        for (alergia, texto) in [
            ("Lactose", "Queijo, minas, frescal"),
            ("Intolerância à lactose", "Iogurte, natural"),
            ("Proteína do leite de vaca", "Queijo, ricota"),
            ("APLV", "Leite, condensado"),
            ("Laticínios", "Estrogonofe de frango"),
            ("Glúten", "Pão, trigo, francês"),
            ("Doença celíaca", "Macarrão, instantâneo"),
            ("trigo", "Frango, filé, à milanesa"),
            ("Ovos", "Maionese, tradicional com ovos"),
            ("Ovo", "Omelete, de queijo"),
            ("Ovo", "Pão, de queijo, assado"),
            ("Soja", "Shoyu"),
            ("Amendoim", "Pé-de-moleque, amendoim"),
            ("Oleaginosas", "Castanha-de-caju, torrada, salgada"),
            ("Castanhas", "Noz, crua"),
            ("Frutos do mar", "Camarão à baiana"),
            ("Frutos do mar", "Tucunaré, filé, congelado, cru"),
            ("Crustáceos", "Caranguejo, cozido"),
            ("Peixe", "Tucunaré, filé, congelado, cru"),
        ] {
            let grupo = de_verdade().into_iter().find(|(n, _)| *n == texto).map(|(_, g)| g);
            assert!(bate(alergia, texto, grupo.unwrap()), "{alergia} e {texto}");
        }
        for (alergia, texto) in [
            ("Lactose", "Leite, de coco"),
            ("Lactose", "Soja, queijo (tofu)"),
            ("Proteína do leite de vaca", "Vaca atolada"),
            ("Glúten", "Pão, de queijo, assado"),
            ("Glúten", "Farinha, de arroz, enriquecida"),
            ("Peixe", "Camarão, Rio Grande, grande, cozido"),
            ("Camarão", "Salmão, sem pele, fresco, cru"),
            ("Amendoim", "Castanha-do-Brasil, crua"),
            ("Ovo", "Arroz, integral, cozido"),
        ] {
            let grupo = de_verdade().into_iter().find(|(n, _)| *n == texto).map(|(_, g)| g);
            assert!(!bate(alergia, texto, grupo.unwrap()), "{alergia} e {texto}");
        }
    }

    /// Grupo que muda de nome no catálogo calaria o aviso sem ninguém ver.
    #[test]
    fn o_grupo_da_familia_existe_no_catalogo() {
        for g in FAMILIAS.iter().filter_map(|f| f.grupo) {
            assert!(de_verdade().iter().any(|(_, x)| limpa(x) == g), "{g}");
        }
    }
}
