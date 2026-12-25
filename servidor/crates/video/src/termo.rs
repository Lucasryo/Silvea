//! O que o paciente lê antes de dizer sim. O texto muda com a profissão, porque a regra de cada conselho pede coisas
//! diferentes, e vai inteiro para o prontuário junto com a hora do sim.
//!
//! De onde veio cada ponto (lido em 25/12/2026):
//! - Todas: Lei 14.510/2022. Consentimento livre, direito de recusar e de ser atendido pessoalmente.
//! - Medicina: Resolução CFM 2.314/2022, artigos 3, 6 e 15.
//! - Odontologia: Resolução CFO-SEC 278/2025.
//! - Veterinária: Resolução CFMV 1.465/2022. Só depois de consulta presencial, e nunca em urgência.
//! - Psicologia: Resolução CFP 9/2024. Dizer os recursos usados e como se guarda o sigilo.
//! - Nutrição: Resolução CFN 760/2023. Possibilidades, limites e fragilidades.
//! - Fonoaudiologia: Resolução CFFa 580/2020. O que se faz se a tecnologia falhar.
//! - Fisioterapia e terapia ocupacional: Resolução COFFITO 619/2025.
//!
//! O texto ainda precisa da leitura de um advogado: nenhuma tela diz que a clínica está conforme.

use nucleo::sessao::resume;
use serde_json::{Value, json};

pub struct Quem<'a> {
    pub clinica: &'a str,
    pub area: &'a str,
    pub nome: &'a str,
    pub conselho: Option<&'a str>,
}

pub struct Termo {
    pub pontos: Vec<(&'static str, String)>,
}

/// Como a profissão chama a conversa: "a consulta", "a sessão".
pub fn ato(area: &str) -> &'static str {
    match area {
        "psicologia" | "fisioterapia" | "fono" | "terapia_ocupacional" => "sessão",
        _ => "consulta",
    }
}

/// Só na veterinária: o conselho pede que o animal já tenha sido atendido pessoalmente.
pub fn pede_presencial(area: &str) -> bool {
    area == "veterinaria"
}

pub fn do_atendimento(q: &Quem) -> Termo {
    let ato = ato(q.area);
    let bicho = q.area == "veterinaria";
    let quem = q.conselho.map_or_else(|| q.nome.to_owned(), |c| format!("{}, {c}", q.nome));
    let limite = match q.area {
        "veterinaria" => {
            "Por vídeo não dá para examinar o animal com as mãos. Só serve para animal que já foi atendido pessoalmente. Se for preciso, vão pedir para você trazer ele.".into()
        }
        "psicologia" => {
            "Por vídeo, parte do que se percebe numa sala se perde. Fique num lugar em que ninguém ouça. Se a sessão a distância não servir para você, vão dizer e combinar outro jeito.".into()
        }
        "odonto" => {
            "Por vídeo não dá para examinar a boca de perto nem fazer tratamento. Se for preciso, vão pedir para você vir ao consultório.".into()
        }
        "nutricao" => {
            "Por vídeo não dá para tirar todas as medidas. O que você disser de peso e de altura vale como dito por você. Se for preciso, vão pedir para você vir pessoalmente.".into()
        }
        "fisioterapia" | "terapia_ocupacional" => {
            "Por vídeo não dá para examinar com as mãos nem segurar você num exercício. Faça só o que for pedido e pare se doer. Se for preciso, vão pedir para você vir pessoalmente.".into()
        }
        "fono" => {
            "Por vídeo o som muda, e parte do exame não dá para fazer. Se for preciso, vão pedir para você vir pessoalmente.".into()
        }
        _ => String::from(
            "Por vídeo não dá para fazer o exame físico completo. Se for preciso ver você de perto, vão pedir uma consulta presencial.",
        ),
    };
    let urgencia = match q.area {
        "veterinaria" => {
            "Vídeo não serve para urgência. Animal que não respira bem, sangra, convulsiona ou não levanta: leve agora a um hospital veterinário."
        }
        "psicologia" => {
            "Vídeo não serve para urgência. Em risco de vida, ligue 192. Para conversar agora, a qualquer hora, ligue 188."
        }
        _ => "Vídeo não serve para urgência. Dor forte no peito, falta de ar ou desmaio: ligue 192.",
    };
    Termo {
        pontos: vec![
            ("Quem atende", format!("{quem}, pela {}.", q.clinica)),
            (
                "Como funciona",
                "A imagem e o som vão cifrados de um aparelho ao outro, ao vivo. Ninguém grava, e nada disso fica guardado na clínica.".into(),
            ),
            ("Até onde o vídeo vai", limite),
            ("Quando não esperar", urgencia.into()),
            (
                "Você decide",
                format!(
                    "Você pode recusar, parar a qualquer momento ou pedir {} presencial. Dizer não aqui não tira o seu direito de ser {}.",
                    if ato == "sessão" { "uma sessão" } else { "uma consulta" },
                    if bicho { "recebido com ele" } else { "atendido" }
                ),
            ),
            (
                "O que fica guardado",
                format!(
                    "No prontuário fica que a {ato} foi por vídeo, a hora de começar e de acabar, onde você disse que estava e este aceite. Foto, só com o seu sim a cada uma."
                ),
            ),
            (
                "Se a conexão cair",
                "A tela tenta voltar sozinha. Se não voltar, a clínica liga para o telefone do seu cadastro e vocês combinam como continuar.".into(),
            ),
        ],
    }
}

impl Termo {
    /// Como fica no prontuário.
    pub fn texto(&self) -> String {
        self.pontos.iter().map(|(t, x)| format!("{t}\n{x}")).collect::<Vec<_>>().join("\n\n")
    }
    pub fn resumo(&self) -> [u8; 32] {
        resume(&self.texto())
    }
    pub fn na_tela(&self) -> Value {
        let l: Vec<_> = self.pontos.iter().map(|(t, x)| json!({ "titulo": t, "texto": x })).collect();
        json!({ "pontos": l, "resumo": hexa(&self.resumo()) })
    }
}

pub fn hexa(b: &[u8]) -> String {
    use std::fmt::Write as _;
    b.iter().fold(String::with_capacity(b.len() * 2), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

#[cfg(test)]
mod testes {
    use nucleo::modulos::DE_VIDEO;

    use super::*;

    #[test]
    fn cada_area_diz_o_limite_dela_e_nenhuma_promete() {
        let mut limites = std::collections::BTreeSet::new();
        for area in DE_VIDEO {
            let t = do_atendimento(&Quem {
                clinica: "Lumiar",
                area,
                nome: "Marina Falcão",
                conselho: Some("CRM 1 SP"),
            });
            let x = t.texto();
            limites.insert(t.pontos[2].1.clone());
            assert!(
                x.contains("Marina Falcão, CRM 1 SP") && x.contains("recusar") && x.contains("Ninguém grava")
            );
            assert!(x.len() < 6000 && !x.contains(['\u{2014}', '\u{2013}', '!']), "{area}");
            assert!(!x.to_lowercase().contains("resolução"), "a tela não afirma conformidade: {area}");
        }
        assert!(limites.len() >= 7, "fisioterapia e terapia ocupacional dividem o conselho e a frase");
    }

    #[test]
    fn mudou_uma_letra_muda_o_resumo() {
        let q =
            |nome| do_atendimento(&Quem { clinica: "Lumiar", area: "medica", nome, conselho: None }).resumo();
        assert_ne!(q("Marina"), q("Mariana"));
        assert_eq!(hexa(&[0, 171]), "00ab");
    }
}
