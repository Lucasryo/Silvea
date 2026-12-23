//! As áreas da saúde que a Silvea atende. Cada uma muda a palavra da tela, a ficha e as ferramentas; o resto é igual.

use serde::Serialize;

use crate::{
    Erro, Resposta,
    modulos::{self, Ajustes},
};

/// Como a tela chama quem é atendido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Palavras {
    pub um: &'static str,
    pub uns: &'static str,
    pub este: &'static str,
    pub novo: &'static str,
    /// Quem responde por ele, quando é outra pessoa.
    pub responsavel: Option<&'static str>,
}

const GENTE: Palavras = Palavras {
    um: "paciente",
    uns: "pacientes",
    este: "este paciente",
    novo: "Novo paciente",
    responsavel: None,
};
const BICHO: Palavras = Palavras {
    um: "animal",
    uns: "animais",
    este: "este animal",
    novo: "Novo animal",
    responsavel: Some("tutor"),
};

#[derive(Debug, Clone, Copy, Serialize)]
pub struct AreaDaSaude {
    pub id: &'static str,
    pub nome: &'static str,
    pub texto: &'static str,
    /// As siglas do conselho de quem trabalha nela.
    pub conselho: &'static [&'static str],
    /// O que a clínica desta área costuma ligar.
    pub modulos: &'static [&'static str],
    #[serde(skip)]
    pub palavras: Palavras,
}

const fn a(
    id: &'static str,
    nome: &'static str,
    texto: &'static str,
    conselho: &'static [&'static str],
    modulos: &'static [&'static str],
) -> AreaDaSaude {
    AreaDaSaude { id, nome, texto, conselho, modulos, palavras: GENTE }
}

#[rustfmt::skip]
pub const AREAS: &[AreaDaSaude] = &[
    a("medica", "Médica", "Consulta, exame, receita e o corpo em 3D.", &["CRM", "COREN"], &["modelos_especialidade", "vacinas"]),
    a("odonto", "Odontologia", "A boca em 3D, o plano por visita e o orçamento.", &["CRO"], &["arcada_3d", "modelos_especialidade"]),
    a("nutricao", "Nutrição", "Medidas, plano alimentar, trocas e lista de compras.", &["CRN"], &["nutricao", "grupos", "empresas", "fotos_comparadas", "para_casa", "modelos_especialidade"]),
    AreaDaSaude { palavras: BICHO, ..a("veterinaria", "Veterinária", "Animais e tutores, vacinas, dose por peso e internação.", &["CRMV"], &["veterinaria", "vacinas", "internacao", "cirurgia_animal", "fotos_comparadas", "para_casa", "modelos_especialidade"]) },
    a("psicologia", "Psicologia", "Sessões, escalas e a anotação que só o autor abre.", &["CRP"], &["sessoes_fisio", "nota_sigilosa", "mapa_relacoes", "para_casa", "modelos_especialidade"]),
    a("fisioterapia", "Fisioterapia", "Sessões contadas, dor, amplitude e força no tempo.", &["CREFITO"], &["sessoes_fisio", "fotos_comparadas", "para_casa", "modelos_especialidade"]),
    a("fono", "Fonoaudiologia", "Sessões, fala e deglutição no tempo.", &["CRFA"], &["sessoes_fisio", "para_casa", "modelos_especialidade"]),
    a("terapia_ocupacional", "Terapia ocupacional", "Sessões e atividades do dia no tempo.", &["CREFITO"], &["sessoes_fisio", "para_casa", "modelos_especialidade"]),
    a("estetica", "Estética", "Mapa de aplicação com lote, sessões e pele no tempo.", &["CRBM", "CRF"], &["mapa_aplicacao", "sessoes_fisio", "fotos_comparadas", "para_casa", "modelos_especialidade"]),
    a("podologia", "Podologia", "A ficha do pé e as sessões.", &[], &["sessoes_fisio", "mapa_pe", "fotos_comparadas", "para_casa", "modelos_especialidade"]),
];

#[must_use]
pub fn acha(id: &str) -> Option<&'static AreaDaSaude> {
    AREAS.iter().find(|a| a.id == id)
}

/// `CRM 123456 SP` vira `CRM`. O campo curto só tem a sigla.
fn sigla(conselho: &str) -> &str {
    let t = conselho.trim();
    t.find(|c: char| !c.is_alphabetic()).map_or(t, |i| &t[..i])
}

/// As áreas da clínica, a principal primeiro. Quem nunca teve área escolhida é médica.
#[must_use]
pub fn da_clinica(escolhidas: &[String]) -> Vec<&'static AreaDaSaude> {
    let l: Vec<_> = escolhidas.iter().filter_map(|a| acha(a)).collect();
    if l.is_empty() { vec![&AREAS[0]] } else { l }
}

/// A área de quem está na sessão: a que a gerência disse, senão a do conselho, na ordem da clínica quando ele serve
/// a duas. Só vale área que a clínica tem; fora disso, e para quem não atende, vale a principal dela.
#[must_use]
pub fn da_pessoa(dita: Option<&str>, conselho: Option<&str>, escolhidas: &[String]) -> &'static AreaDaSaude {
    reconhece(dita, conselho, escolhidas).unwrap_or_else(|| da_clinica(escolhidas)[0])
}

/// O mesmo, sem chutar: nada quando nem a gerência nem o conselho dizem uma área que a clínica tem.
#[must_use]
pub fn reconhece(
    dita: Option<&str>,
    conselho: Option<&str>,
    escolhidas: &[String],
) -> Option<&'static AreaDaSaude> {
    let casa = da_clinica(escolhidas);
    let s = conselho.map(sigla).unwrap_or_default();
    casa.iter()
        .find(|a| dita == Some(a.id))
        .or_else(|| casa.iter().find(|a| a.conselho.iter().any(|c| c.eq_ignore_ascii_case(s))))
        .copied()
}

/// Os ids que o painel mandou, sem repetir e na ordem.
///
/// # Errors
/// `area_desconhecida`, ou `sem_area` quando não veio nenhuma.
pub fn escolhidas(ids: &[String]) -> Resposta<Vec<&'static AreaDaSaude>> {
    let mut l: Vec<&'static AreaDaSaude> = vec![];
    for id in ids {
        let a = acha(id).ok_or_else(|| {
            Erro::invalido("area_desconhecida", "Uma das áreas não existe. Recarregue a tela.")
        })?;
        if !l.iter().any(|x| x.id == a.id) {
            l.push(a);
        }
    }
    if l.is_empty() {
        return Err(Erro::invalido("sem_area", "Escolha pelo menos uma área."));
    }
    Ok(l)
}

/// Como a clínica trabalha. Muda a tela, não o que o servidor deixa fazer. O primeiro é o de quem não disse.
pub const JEITOS: &[&str] = &["equipe", "sozinho"];

/// # Errors
/// `jeito_desconhecido`.
pub fn jeito(j: &str) -> Resposta<&'static str> {
    JEITOS
        .iter()
        .find(|x| **x == j)
        .copied()
        .ok_or_else(|| Erro::invalido("jeito_desconhecido", "Escolha se trabalha sozinho ou com equipe."))
}

/// Dos módulos destas áreas, os que falta ligar e os que a clínica não alcança.
#[must_use]
pub fn falta_ligar(areas: &[&AreaDaSaude], ajustes: &Ajustes) -> (Vec<&'static str>, Vec<&'static str>) {
    let (mut liga, mut fora) = (vec![], vec![]);
    for id in areas.iter().flat_map(|a| a.modulos) {
        let Some(m) = modulos::acha(id) else { continue };
        if liga.contains(id) || fora.contains(id) {
            continue;
        }
        if ajustes.get(*id).is_some_and(|a| a.fora.is_some()) {
            fora.push(*id);
        } else if modulos::estado(ajustes, m) == "desligado" {
            liga.push(*id);
        }
    }
    (liga, fora)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    #[test]
    fn cada_area_so_liga_o_que_existe() {
        for (i, a) in AREAS.iter().enumerate() {
            assert!(AREAS[i + 1..].iter().all(|b| b.id != a.id), "{} repetida", a.id);
            for m in a.modulos {
                assert!(modulos::acha(m).is_some_and(|m| m.padrao != modulos::Padrao::EmBreve), "{m}");
            }
        }
        assert_eq!(acha("veterinaria").map(|a| a.palavras.uns), Some("animais"));
    }

    /// A área liga os módulos dela sozinha: nenhum pode precisar de outro que ela não liga.
    #[test]
    fn modulo_de_area_nao_precisa_de_outro() {
        for a in AREAS {
            for m in a.modulos {
                let baixo = modulos::acha(m).and_then(|m| m.depende);
                assert!(baixo.is_none_or(|b| a.modulos.contains(&b)), "{}: {m}", a.id);
            }
        }
    }

    #[test]
    fn a_area_da_pessoa_so_vale_se_a_clinica_tem() {
        let da = |dita: Option<&str>, conselho: Option<&str>, casa: &[&str]| {
            let casa: Vec<String> = casa.iter().map(|a| (*a).to_owned()).collect();
            da_pessoa(dita, conselho, &casa).id
        };
        assert_eq!(da(None, None, &[]), "medica");
        assert_eq!(da(None, Some("CRN 1234"), &[]), "medica", "sem escolha, nada se inventa");
        assert_eq!(da(None, Some("CRN 1234"), &["medica"]), "medica");
        assert_eq!(da(None, Some("crn-3/1234"), &["medica", "nutricao"]), "nutricao");
        assert_eq!(da(None, Some("CRFa 2-1234"), &["fisioterapia", "fono"]), "fono");
        assert_eq!(da(None, Some("COREN 5"), &["veterinaria"]), "veterinaria");
        assert_eq!(da(None, Some("OAB 1"), &["psicologia", "medica"]), "psicologia");
        assert_eq!(da(None, Some(""), &["podologia"]), "podologia");
        // CREFITO serve a duas: vale a que a clínica tem, na ordem dela, e a gerência diz a outra.
        assert_eq!(da(None, Some("CREFITO-3/1234"), &["terapia_ocupacional"]), "terapia_ocupacional");
        let duas = ["fisioterapia", "terapia_ocupacional"];
        assert_eq!(da(None, Some("CREFITO 3"), &duas), "fisioterapia");
        assert_eq!(da(Some("terapia_ocupacional"), Some("CREFITO 3"), &duas), "terapia_ocupacional");
        assert_eq!(da(Some("estetica"), Some("CREFITO 3"), &duas), "fisioterapia");
    }

    #[test]
    fn escolha_sem_repetir_e_sem_inventar() {
        let ids = |l: &[&str]| escolhidas(&l.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>());
        let certas: Vec<_> = ids(&["fono", "medica", "fono"]).unwrap().iter().map(|a| a.id).collect();
        assert_eq!(certas, ["fono", "medica"]);
        assert!(ids(&[]).is_err() && ids(&["astrologia"]).is_err());
    }
}
