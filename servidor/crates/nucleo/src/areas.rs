//! As áreas da saúde que a Silvea atende. Cada uma muda a palavra da tela, a ficha e as ferramentas; o resto é igual.

use serde::Serialize;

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
    a("nutricao", "Nutrição", "Medidas, plano alimentar, trocas e lista de compras.", &["CRN"], &["nutricao", "modelos_especialidade"]),
    AreaDaSaude { palavras: BICHO, ..a("veterinaria", "Veterinária", "Animais e tutores, vacinas, dose por peso e internação.", &["CRMV"], &["veterinaria", "vacinas", "internacao", "modelos_especialidade"]) },
    a("psicologia", "Psicologia", "Sessões, escalas e a anotação que só o autor abre.", &["CRP"], &["sessoes_fisio", "nota_sigilosa", "modelos_especialidade"]),
    a("fisioterapia", "Fisioterapia", "Sessões contadas, dor, amplitude e força no tempo.", &["CREFITO"], &["sessoes_fisio", "modelos_especialidade"]),
    a("fono", "Fonoaudiologia", "Sessões, fala e deglutição no tempo.", &["CRFA"], &["sessoes_fisio", "modelos_especialidade"]),
    a("terapia_ocupacional", "Terapia ocupacional", "Sessões e atividades do dia no tempo.", &["CREFITO"], &["sessoes_fisio", "modelos_especialidade"]),
    a("estetica", "Estética", "Mapa de aplicação com lote, sessões e pele no tempo.", &["CRBM", "CRF"], &["mapa_aplicacao", "sessoes_fisio", "modelos_especialidade"]),
    a("podologia", "Podologia", "A ficha do pé e as sessões.", &[], &["sessoes_fisio", "modelos_especialidade"]),
];

#[must_use]
pub fn acha(id: &str) -> Option<&'static AreaDaSaude> {
    AREAS.iter().find(|a| a.id == id)
}

/// A primeira área que reconhece o conselho. CREFITO serve a duas: a gerência diz quando for a outra.
#[must_use]
pub fn do_conselho(sigla: &str) -> Option<&'static AreaDaSaude> {
    AREAS.iter().find(|a| a.conselho.iter().any(|c| c.eq_ignore_ascii_case(sigla.trim())))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modulos;

    #[test]
    fn cada_area_so_liga_o_que_existe() {
        for (i, a) in AREAS.iter().enumerate() {
            assert!(AREAS[i + 1..].iter().all(|b| b.id != a.id), "{} repetida", a.id);
            for m in a.modulos {
                assert!(modulos::acha(m).is_some_and(|m| m.padrao != modulos::Padrao::EmBreve), "{m}");
            }
        }
        assert_eq!(do_conselho("crfa").map(|a| a.id), Some("fono"));
        assert_eq!(do_conselho("CRMV").map(|a| a.palavras.uns), Some("animais"));
        assert!(do_conselho("OAB").is_none());
    }
}
