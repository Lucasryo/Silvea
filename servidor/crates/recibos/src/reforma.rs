//! IBS e CBS na nota de serviço: desde quando, com qual classificação e onde o serviço aconteceu. É o único lugar do
//! sistema com estes códigos. As datas moram em `nucleo::prazos`, que o aviso à gerência também lê.
//!
//! Aqui não se calcula imposto: a clínica declara a classificação, e quem calcula e devolve os valores é o governo. A
//! tabela é proposta. Quem confirma é a gerência, com o contador.
//!
//! Fontes, lidas em 25/12/2026:
//! - datas: Ato Conjunto RFB/CGIBS nº 4, de 30/07/2026, art. 1º, III, "d" (serviços da LC 116: 01/10/2026), e § 1º na
//!   redação do Ato Conjunto nº 27, de 22/12/2026 (Simples fora do regime regular: 01/03/2027). Em cgibs.gov.br. A
//!   regra de recusa é a E0855 do Anexo I do leiaute 1.02;
//! - códigos: Anexo VIII, versão 1.02.00, de 26/10/2026, e Anexo VII, em
//!   gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/rtc;
//! - reduções: Lei Complementar 214/2025, arts. 127, 128 e 130 e Anexo III.
//!
//! O que falta reconferir antes de 01/03/2027: a Nota Técnica 009 anuncia campos novos para o Simples (`regApIBSCBSSN`,
//! `cAtvSN`), que ainda não estão no esquema publicado.

pub use nucleo::prazos::{
    IBSCBS_REGULAR as DESDE_REGULAR, IBSCBS_SIMPLES as DESDE_SIMPLES, ibscbs_desde as desde,
};
use nucleo::{Erro, Resposta};
use serde::Serialize;
use time::Date;

/// Uma classificação possível para um serviço.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Classe {
    /// Nomenclatura Brasileira de Serviços, 9 números sem ponto.
    pub nbs: &'static str,
    /// `cClassTrib`: os 3 primeiros são o CST.
    pub classe: &'static str,
    pub nome: &'static str,
    /// O que ela quer dizer para quem não é contador.
    pub efeito: &'static str,
    pub porque: &'static str,
}

const fn saude(nbs: &'static str, nome: &'static str) -> Classe {
    Classe {
        nbs,
        classe: "200029",
        nome,
        efeito: "60% de redução",
        porque: "Serviço de saúde humana, da lista do Anexo III da Lei Complementar 214.",
    }
}
const fn cheia(nbs: &'static str, nome: &'static str, porque: &'static str) -> Classe {
    Classe { nbs, classe: "000001", nome, efeito: "Sem redução", porque }
}
const fn criacao(nbs: &'static str, nome: &'static str) -> Classe {
    Classe {
        nbs,
        classe: "200038",
        nome,
        efeito: "60% de redução",
        porque: "Só para animal de criação, como insumo da agropecuária. Não serve para cão e gato.",
    }
}

const OUTROS: Classe = saude("123019900", "Outros serviços de saúde");
const CLINICA: Classe = saude("123012100", "Clínica médica");
const CIRURGIA: Classe = saude("123011100", "Cirurgia");
const PARTO: Classe = saude("123011200", "Ginecologia e obstetrícia");
const EXAMES: Classe = saude("123019300", "Laboratório");
const IMAGEM: Classe = saude("123019400", "Diagnóstico por imagem");
const ACOMPANHA_PARTO: Classe = saude("123019700", "Assistência ao parto e depois dele");
const MATERIAL: Classe = saude("123019500", "Banco de material biológico");
const HOSPITALAR: Classe = saude("123011900", "Outros serviços de hospital");
const URGENCIA: Classe = saude("123011500", "Urgência");
const PSIQUIATRIA: Classe = saude("123011300", "Psiquiatria");

const HOSPITAL_VET: &str = "Clínica e hospital de animais não estão na lista de saúde humana. A redução das profissões \
                            é de quem presta o serviço de medicina veterinária.";
const BELEZA: &str = "Beleza e bem-estar não estão na lista de saúde humana. Procedimento de saúde feito por médico \
                      sai como Medicina: veja com o contador.";

const VETERINARIO: Classe = Classe {
    nbs: "114051200",
    classe: "200052",
    nome: "Atendimento de animal doméstico",
    efeito: "30% de redução",
    porque: "Profissão com conselho. Empresa só entra se todos os sócios são da profissão e atendem, sem outra empresa \
             no meio nem outra atividade. Se não for o caso, o serviço é o de clínica veterinária.",
};

/// As classificações do Anexo VIII para o serviço da lista nacional. A primeira é a proposta. Vazio é serviço sem
/// classificação conferida: plano de saúde e acolhimento.
#[must_use]
pub fn classes(servico: &str) -> &'static [Classe] {
    match servico.get(..4).unwrap_or_default() {
        "0401" => const { &[saude("123012200", "Médico especializado")] },
        "0402" if servico == "040205" || servico == "040204" => &[IMAGEM, EXAMES],
        "0402" => &[EXAMES, IMAGEM],
        "0403" if servico == "040301" => {
            &[HOSPITALAR, CIRURGIA, PARTO, PSIQUIATRIA, URGENCIA, CLINICA, EXAMES]
        }
        "0403" if servico == "040302" => &[EXAMES],
        "0403" => &[CLINICA, CIRURGIA, PARTO, PSIQUIATRIA, URGENCIA, HOSPITALAR, EXAMES],
        "0404" => &[CIRURGIA],
        "0405" | "0407" | "0409" | "0410" | "0413" | "0414" | "0415" => &[OUTROS],
        "0406" => const { &[saude("123019100", "Enfermagem"), ACOMPANHA_PARTO] },
        "0408" if servico == "040802" => const { &[saude("123019200", "Fisioterapia")] },
        "0408" => &[OUTROS],
        "0411" => &[PARTO, ACOMPANHA_PARTO],
        "0412" => const { &[saude("123012300", "Odontologia")] },
        "0416" => const { &[saude("123019800", "Psicologia")] },
        "0418" => &[CLINICA],
        "0419" | "0420" => &[MATERIAL],
        "0421" => const { &[saude("123019600", "Ambulância")] },
        "0501" => const { &[VETERINARIO, criacao("114052200", "Atendimento de animal de criação")] },
        "0502" => {
            const {
                &[
                    cheia("114051200", "Atendimento de animal doméstico", HOSPITAL_VET),
                    cheia("114051100", "Hospital e internação de animal doméstico", HOSPITAL_VET),
                    criacao("114052200", "Atendimento de animal de criação"),
                    criacao("114052100", "Hospital de animal de criação"),
                ]
            }
        }
        "0503" => {
            const {
                &[
                    cheia("114059000", "Laboratório veterinário", HOSPITAL_VET),
                    criacao("114059000", "Laboratório para animal de criação"),
                ]
            }
        }
        "0507" => {
            const {
                &[
                    cheia("114051200", "Atendimento móvel de animal doméstico", HOSPITAL_VET),
                    criacao("114052200", "Atendimento móvel de animal de criação"),
                ]
            }
        }
        "0508" => const { &[cheia("114056000", "Banho, tosa, guarda e adestramento", HOSPITAL_VET)] },
        "0601" => {
            const {
                &[
                    cheia("126021000", "Cabelo e barba", BELEZA),
                    cheia("126022000", "Unhas e tratamento cosmético", BELEZA),
                ]
            }
        }
        "0602" => {
            const {
                &[
                    cheia("126022000", "Tratamento cosmético", BELEZA),
                    cheia("126029000", "Outros tratamentos de beleza", BELEZA),
                    cheia("126023000", "Bem-estar físico", BELEZA),
                ]
            }
        }
        "0603" => const { &[cheia("126023000", "Bem-estar físico", BELEZA)] },
        "0605" => {
            const {
                &[
                    cheia("126023000", "Bem-estar físico", BELEZA),
                    cheia("126029000", "Outros tratamentos de beleza", BELEZA),
                ]
            }
        }
        _ => &[],
    }
}

#[must_use]
pub fn acha(servico: &str, nbs: &str, classe: &str) -> Option<&'static Classe> {
    classes(servico).iter().find(|c| c.nbs == nbs && c.classe == classe)
}

/// O indicador da operação (`cIndOp`): de quem é a cidade do imposto. `onde` é `clinica`, `fora` ou `distancia`. Nada
/// quando a tabela do governo não aceita aquele serviço daquele jeito.
#[must_use]
pub fn indicador(servico: &str, onde: &str) -> Option<&'static str> {
    let item = servico.get(..4)?;
    // Prótese sob encomenda conta sempre pela cidade de quem compra.
    if item == "0414" {
        return Some("100301");
    }
    let bicho = item.starts_with("05") || item == "0419";
    match onde {
        "clinica" => Some(if bicho { "050101" } else { "030101" }),
        "fora" if matches!(item, "0501" | "0507" | "0508") => Some("050102"),
        "fora" if !bicho => Some("030102"),
        "distancia" if matches!(item, "0401" | "0402" | "0407" | "0409" | "0410" | "0415" | "0416") => {
            Some("100301")
        }
        _ => None,
    }
}

/// Os jeitos de atender que o serviço aceita, na ordem da tela.
pub fn onde(servico: &str) -> impl Iterator<Item = &'static str> {
    let s = servico.to_owned();
    ["clinica", "fora", "distancia"].into_iter().filter(move |o| indicador(&s, o).is_some())
}

/// O serviço que se propõe à clínica pela primeira área dela, com o porquê.
#[must_use]
pub fn servico_da(area: &str) -> Option<&'static str> {
    Some(match area {
        "medica" => "040303",
        "odonto" => "041201",
        "nutricao" => "041001",
        "psicologia" => "041601",
        "fisioterapia" => "040802",
        "fono" => "040803",
        "terapia_ocupacional" => "040801",
        "veterinaria" => "050202",
        "estetica" => "060201",
        // Podologia aparece em itens diferentes conforme a cidade: aqui não se propõe nada.
        _ => return None,
    })
}

/// O item da lista de serviços que cada área usa: uma profissão não escolhe serviço da outra. Estética usa os dois,
/// porque há médico e biomédico nela, e a podologia também, porque a cidade é que diz.
#[must_use]
pub fn itens_da(area: &str) -> &'static [&'static str] {
    match area {
        "veterinaria" => &["05"],
        "estetica" | "podologia" => &["06", "04"],
        _ => &["04"],
    }
}

/// O que a nota declara de IBS e CBS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declara {
    pub nbs: String,
    pub classe: String,
    pub indicador: &'static str,
}

/// O que esta nota leva. Nada antes do dia da clínica. No dia dela em diante, sem classificação confirmada, não sai:
/// o governo recusaria.
pub fn declara(
    (simples, regular): (&str, bool),
    servico: &str,
    escolhida: Option<(&str, &str)>,
    competencia: Date,
    onde: &str,
) -> Resposta<Option<Declara>> {
    if competencia < desde(simples, regular) {
        return Ok(None);
    }
    let (nbs, classe) = escolhida.ok_or_else(|| {
        Erro::conflito(
            "falta_classificacao",
            "Falta confirmar a classificação do IBS e da CBS. Sem ela o governo recusa a nota.",
        )
    })?;
    let indicador = indicador(servico, onde).ok_or_else(|| {
        Erro::conflito(
            "onde_nao_serve",
            "O serviço da clínica não aceita este lugar de atendimento na tabela do governo. Escolha outro lugar, ou \
             veja o serviço com o contador.",
        )
    })?;
    Ok(Some(Declara { nbs: nbs.into(), classe: classe.into(), indicador }))
}

#[cfg(test)]
mod testes {
    use time::macros::date;

    use super::*;

    #[test]
    fn cada_regime_tem_o_seu_dia() {
        let c = Some(("123012100", "200029"));
        let vai = |s: &str, r: bool, d: Date| declara((s, r), "040303", c, d, "clinica").unwrap().is_some();
        for (simples, regular, vespera, dia) in [
            ("nao", false, date!(2026 - 09 - 30), date!(2026 - 10 - 01)),
            ("me_epp", true, date!(2026 - 09 - 30), date!(2026 - 10 - 01)),
            ("me_epp", false, date!(2027 - 02 - 28), date!(2027 - 03 - 01)),
            ("mei", false, date!(2027 - 02 - 28), date!(2027 - 03 - 01)),
        ] {
            assert!(!vai(simples, regular, vespera), "{simples} {regular} {vespera}");
            assert!(vai(simples, regular, dia), "{simples} {regular} {dia}");
        }
        // Sem confirmar: antes sai, depois não.
        let sem = |d| declara(("me_epp", false), "040303", None, d, "clinica").map(|x| x.is_some());
        assert!(!sem(date!(2027 - 02 - 28)).unwrap());
        assert!(sem(date!(2027 - 03 - 01)).is_err());
    }

    #[test]
    fn a_tabela_fecha_com_o_leiaute() {
        for item in 401..=606 {
            for sub in 1..=5 {
                let s = format!("{item:04}{sub:02}");
                for c in classes(&s) {
                    assert!(c.nbs.len() == 9 && c.nbs.bytes().all(|b| b.is_ascii_digit()), "{s} {}", c.nbs);
                    assert!(matches!(c.classe, "000001" | "200029" | "200038" | "200052"), "{s}");
                    assert!(onde(&s).next().is_some(), "{s}");
                    // Gente é saúde, bicho e beleza nunca são.
                    assert_eq!(s.starts_with("04"), c.classe == "200029", "{s}");
                }
            }
        }
        for a in nucleo::areas::AREAS {
            let Some(s) = servico_da(a.id) else {
                assert_eq!(a.id, "podologia", "{} sem serviço", a.id);
                continue;
            };
            assert!(!classes(s).is_empty(), "{}", a.id);
            assert!(itens_da(a.id).iter().any(|i| s.starts_with(i)), "{}", a.id);
        }
    }

    #[test]
    fn onde_acontece_muda_o_indicador() {
        assert_eq!(indicador("041601", "distancia"), Some("100301"));
        assert_eq!(indicador("040303", "distancia"), None, "clínica não tem linha à distância no Anexo VIII");
        assert_eq!(indicador("050202", "clinica"), Some("050101"));
        assert_eq!(indicador("050202", "fora"), None);
        assert_eq!(indicador("050101", "fora"), Some("050102"));
        assert_eq!(indicador("060201", "fora"), Some("030102"));
    }
}
