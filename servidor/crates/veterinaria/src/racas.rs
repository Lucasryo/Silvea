//! Raças comuns no Brasil, para completar enquanto a pessoa escreve. Fora da lista também entra: é só texto.

use axum::Json;
use axum::extract::State;
use nucleo::{App, Permissao, Resposta, erro::Busca, sessao::Quem};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tipos::{da_busca, limpa};

const RACAS: &[(&str, &[&str])] = &[
    (
        "cao",
        &[
            "Sem raça definida",
            "Akita",
            "American Bully",
            "Australian Cattle Dog",
            "Basset Hound",
            "Beagle",
            "Bernese",
            "Bichon Frisé",
            "Border Collie",
            "Boston Terrier",
            "Boxer",
            "Bull Terrier",
            "Bulldog Francês",
            "Bulldog Inglês",
            "Cane Corso",
            "Cavalier King Charles",
            "Chihuahua",
            "Chow Chow",
            "Cocker Spaniel",
            "Dachshund",
            "Dálmata",
            "Dobermann",
            "Dogue Alemão",
            "Fila Brasileiro",
            "Fox Paulistinha",
            "Golden Retriever",
            "Husky Siberiano",
            "Jack Russell",
            "Labrador",
            "Lhasa Apso",
            "Maltês",
            "Pastor Alemão",
            "Pastor Belga",
            "Pequinês",
            "Pinscher",
            "Pit Bull",
            "Poodle",
            "Pug",
            "Rottweiler",
            "Samoieda",
            "Schnauzer",
            "Shar-pei",
            "Shiba",
            "Shih-tzu",
            "Spitz Alemão",
            "Staffordshire",
            "São Bernardo",
            "Weimaraner",
            "West Highland Terrier",
            "Yorkshire",
        ],
    ),
    (
        "gato",
        &[
            "Sem raça definida",
            "Abissínio",
            "Angorá",
            "Azul Russo",
            "Bengal",
            "British Shorthair",
            "Exótico",
            "Himalaio",
            "Maine Coon",
            "Norueguês da Floresta",
            "Persa",
            "Ragdoll",
            "Sagrado da Birmânia",
            "Scottish Fold",
            "Siamês",
            "Siberiano",
            "Sphynx",
        ],
    ),
    (
        "ave",
        &[
            "Agapornis",
            "Arara",
            "Cacatua",
            "Calopsita",
            "Canário",
            "Galinha",
            "Mandarim",
            "Papagaio",
            "Periquito-australiano",
            "Ring neck",
        ],
    ),
    (
        "roedor",
        &[
            "Camundongo",
            "Chinchila",
            "Gerbil",
            "Hamster anão",
            "Hamster sírio",
            "Porquinho-da-índia",
            "Rato",
            "Twister",
        ],
    ),
    (
        "coelho",
        &[
            "Sem raça definida",
            "Angorá",
            "Fuzzy Lop",
            "Holandês",
            "Lion Head",
            "Mini Lop",
            "Nova Zelândia",
            "Rex",
        ],
    ),
    (
        "reptil",
        &["Cágado", "Cobra do milho", "Gecko leopardo", "Iguana", "Jabuti", "Jiboia", "Teiú", "Tigre-d'água"],
    ),
    (
        "cavalo",
        &[
            "Sem raça definida",
            "Appaloosa",
            "Árabe",
            "Brasileiro de Hipismo",
            "Campolina",
            "Crioulo",
            "Lusitano",
            "Mangalarga",
            "Mangalarga Marchador",
            "Paint Horse",
            "Pônei",
            "Puro-sangue Inglês",
            "Quarto de Milha",
        ],
    ),
    (
        "bovino",
        &[
            "Sem raça definida",
            "Angus",
            "Brahman",
            "Canchim",
            "Gir",
            "Girolando",
            "Guzerá",
            "Hereford",
            "Holandesa",
            "Jersey",
            "Nelore",
            "Senepol",
            "Simental",
            "Tabapuã",
        ],
    ),
];

/// As que têm, em qualquer palavra, o começo de cada palavra buscada.
fn acha(especie: Option<&str>, busca: &str) -> Vec<&'static str> {
    let b = da_busca(busca);
    let mut l: Vec<&str> = RACAS
        .iter()
        .filter(|(e, _)| especie.is_none_or(|x| x == *e))
        .flat_map(|(_, l)| *l)
        .copied()
        .filter(|r| {
            let r = limpa(r);
            b.iter().all(|b| r.split(|c: char| !c.is_alphanumeric()).any(|p| p.starts_with(b.as_str())))
        })
        .collect();
    let mut vistas = std::collections::HashSet::new();
    l.retain(|r| vistas.insert(*r));
    l
}

#[derive(Deserialize)]
pub struct Procura {
    especie: Option<String>,
    #[serde(default)]
    busca: String,
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Procura>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFichaPaciente)?;
    app.exige_modulo(&s, "veterinaria").await?;
    Ok(Json(json!({ "itens": acha(q.especie.as_deref(), &q.busca) })))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn acha_por_qualquer_palavra_sem_acento() {
        assert_eq!(acha(Some("cao"), "frances"), ["Bulldog Francês"]);
        assert_eq!(acha(Some("cao"), "ALEMAO"), ["Dogue Alemão", "Pastor Alemão", "Spitz Alemão"]);
        assert_eq!(acha(Some("gato"), "sem"), ["Sem raça definida"]);
        assert_eq!(acha(None, "sem raca"), ["Sem raça definida"], "uma vez só");
        assert!(acha(Some("outro"), "").is_empty());
    }

    #[test]
    fn a_lista_nao_repete() {
        for (e, l) in RACAS {
            let mut v = l.to_vec();
            v.sort_unstable();
            v.dedup();
            assert_eq!(v.len(), l.len(), "{e}");
        }
    }
}
