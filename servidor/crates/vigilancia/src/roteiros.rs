//! As normas que a tela cita e os roteiros que saem delas. Só entra o que foi aberto no texto oficial, com o artigo
//! ao lado e o dia da conferência. Cada pergunta resume o artigo; quem quer a letra abre o endereço.

use nucleo::areas;
use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Norma {
    pub id: &'static str,
    pub nome: &'static str,
    pub assunto: &'static str,
    pub situacao: &'static str,
    /// Dia em que alguém abriu o texto e viu se continuava valendo.
    pub conferida_em: &'static str,
    pub endereco: &'static str,
}

macro_rules! rdc {
    ($id:literal, $numero:literal, $ano:literal, $ato:literal, $assunto:literal) => {
        Norma {
            id: $id,
            nome: concat!("RDC ", $numero, "/", $ano),
            assunto: $assunto,
            situacao: "vigente",
            conferida_em: "2026-12-22",
            endereco: concat!(
                "https://anvisalegis.datalegis.net/action/ActionDatalegis.php?acao=abrirTextoAto&link=S&tipo=RDC\
                 &orgao=RDC/DC/ANVISA/MS&cod_modulo=134&cod_menu=1696&numeroAto=",
                $ato,
                "&seqAto=000&valorAno=",
                $ano
            ),
        }
    };
}

pub const VACINACAO: Norma = rdc!("rdc197", "197", "2017", "00000197", "Serviços de vacinação humana");
pub const FUNCIONAMENTO: Norma =
    rdc!("rdc63", "63", "2011", "00000063", "Boas práticas de funcionamento em serviços de saúde");
pub const RESIDUOS: Norma = rdc!("rdc222", "222", "2018", "00000222", "Resíduos de serviços de saúde");
pub const ESTERILIZACAO: Norma =
    rdc!("rdc15", "15", "2012", "00000015", "Processamento de produtos para saúde");
pub const PRAGAS: Norma = rdc!("rdc622", "622", "2022", "00000622", "Controle de vetores e pragas urbanas");
pub const REDE_DE_FRIO: Norma = Norma {
    id: "rede_de_frio",
    nome: "Manual de Rede de Frio, 6ª edição, 2025",
    assunto: "Ministério da Saúde, Programa Nacional de Imunizações",
    situacao: "vigente",
    conferida_em: "2026-12-22",
    endereco: "https://goias.gov.br/saude/wp-content/uploads/sites/34/vigilancia-em-saude/infopefi/Manual%20de%20Rede%20de%20Frio%202025.pdf",
};
pub const NORMAS: [Norma; 6] = [VACINACAO, REDE_DE_FRIO, ESTERILIZACAO, FUNCIONAMENTO, RESIDUOS, PRAGAS];

pub struct Pergunta {
    pub id: &'static str,
    pub texto: &'static str,
    pub onde: &'static str,
}

pub struct Roteiro {
    pub id: &'static str,
    pub nome: &'static str,
    /// Para quem vale, dito antes de começar.
    pub vale: &'static str,
    pub norma: Norma,
    /// Aparece só com este módulo ligado.
    pub modulo: Option<&'static str>,
    /// De que profissões é. Vazio, de todas.
    pub areas: &'static [&'static str],
    pub itens: &'static [Pergunta],
}

/// A RDC 15 deixa estas profissões fora do alcance dela: para elas o roteiro é um guia, não uma obrigação.
const SO_DE_GUIA: &[&str] = &["odonto", "veterinaria"];

impl Roteiro {
    #[must_use]
    pub fn serve(&self, areas: &[String]) -> bool {
        self.areas.is_empty() || areas::alguma(areas, self.areas)
    }

    /// Para quem vale, dito a esta clínica e sem falar das outras profissões.
    #[must_use]
    pub fn vale_para(&self, areas: &[String]) -> &'static str {
        let de_fora = areas::da_clinica(areas).iter().all(|a| SO_DE_GUIA.contains(&a.id));
        if self.id == "esterilizacao" && de_fora {
            "Esta norma não obriga a sua clínica. Use como guia, se quiser."
        } else {
            self.vale
        }
    }
}

const fn p(id: &'static str, onde: &'static str, texto: &'static str) -> Pergunta {
    Pergunta { id, texto, onde }
}

pub const ROTEIROS: [Roteiro; 5] = [
    Roteiro {
        id: "funcionamento",
        nome: "A clínica por inteiro",
        vale: "Vale para todo serviço de saúde.",
        norma: FUNCIONAMENTO,
        modulo: None,
        areas: &[],
        itens: &[
            p("licenca", "Art. 10", "A licença sanitária está em dia e à vista do público?"),
            p("contratos", "Art. 11", "Todo serviço terceirizado tem contrato, e a empresa está regular?"),
            p("cnes", "Art. 13", "O cadastro no CNES está atualizado?"),
            p("rt", "Art. 14", "Há responsável técnico e substituto, e a troca foi avisada à vigilância?"),
            p("formacao", "Art. 31", "O registro da formação de cada profissional está à mão?"),
            p(
                "capacitacao",
                "Art. 32",
                "As capacitações estão registradas, com data, horário, carga, conteúdo e instrutor?",
            ),
            p("predio", "Art. 36", "O prédio está conservado, organizado e limpo, por dentro e por fora?"),
            p("agua", "Art. 39", "A caixa d'água foi limpa nos últimos seis meses, com registro?"),
            p("manutencao", "Art. 42", "A manutenção do prédio está em dia?"),
            p(
                "imunizacao",
                "Art. 43",
                "A equipe foi orientada sobre as vacinas de quem trabalha com risco biológico?",
            ),
            p("saude", "Art. 44", "A avaliação de saúde de quem trabalha aqui está em dia e registrada?"),
            p(
                "epi",
                "Art. 47",
                "Há equipamento de proteção para todos, e ninguém sai do trabalho vestido com ele?",
            ),
            p("rotinas", "Art. 51", "As rotinas estão escritas, atuais e ao alcance de toda a equipe?"),
            p("limpeza", "Art. 52", "Os ambientes estão limpos, sem resíduo e sem cheiro?"),
            p("estofado", "Art. 56", "Maca, colchonete e estofado são laváveis e estão sem rasgo?"),
            p(
                "maos",
                "Art. 59",
                "Há onde e com que higienizar as mãos, para equipe, pacientes e acompanhantes?",
            ),
            p(
                "pragas",
                "Art. 63",
                "O controle de pragas é contínuo, e o químico é feito por empresa licenciada?",
            ),
            p("comida", "Art. 64", "Os postos de atendimento estão sem comida, nem guardada?"),
        ],
    },
    Roteiro {
        id: "vacina",
        nome: "Sala de vacina",
        vale: "Vale para quem aplica vacina em gente.",
        norma: VACINACAO,
        modulo: None,
        areas: &["medica"],
        itens: &[
            p("licenca", "Art. 4", "A licença inclui a atividade de vacinação?"),
            p("calendario", "Art. 6", "O calendário de vacinação do SUS está à vista de quem chega?"),
            p("rt", "Art. 7", "Há responsável técnico e substituto?"),
            p("sempre", "Art. 8", "Há profissional habilitado durante todo o horário de vacinação?"),
            p("capacitacao", "Art. 9", "A equipe foi capacitada nos temas da norma, com registro?"),
            p(
                "exclusiva",
                "Art. 10, III, f",
                "A geladeira é só de vacina e tem termômetro com máxima e mínima?",
            ),
            p("caixa", "Art. 10, III", "Há caixa térmica fácil de limpar, com termômetro de cabo extensor?"),
            p(
                "descarte",
                "Art. 10, III, h",
                "Há recipiente para perfurocortante e para resíduo biológico na sala?",
            ),
            p("anvisa", "Art. 10, § 2", "A geladeira está regularizada na Anvisa?"),
            p("luz", "Art. 11, I", "Há um plano para a vacina quando falta luz?"),
            p(
                "registro",
                "Art. 11, II",
                "A máxima e a mínima são registradas todo dia, com instrumento calibrado?",
            ),
            p(
                "transporte",
                "Art. 12",
                "No transporte, a mínima e a máxima são registradas do começo ao fim?",
            ),
            p("intercorrencia", "Art. 13", "A equipe consegue atender uma intercorrência na hora?"),
            p("origem", "Art. 15, III", "O documento da origem de cada vacina está à mão?"),
            p("notifica", "Art. 15, IV e V", "Evento adverso e erro de vacinação são notificados?"),
        ],
    },
    Roteiro {
        id: "geladeira",
        nome: "Geladeira de vacina",
        vale: "Boas práticas do Ministério da Saúde para câmara refrigerada.",
        norma: REDE_DE_FRIO,
        modulo: None,
        areas: &["medica", "veterinaria"],
        itens: &[
            p("parede", "Pág. 66", "Há pelo menos 15 cm livres em volta do equipamento?"),
            p(
                "identificada",
                "Pág. 67",
                "O equipamento está identificado, com o mapa do que há em cada compartimento?",
            ),
            p("pvps", "Pág. 67", "O que vence primeiro está na frente?"),
            p("leitura", "Pág. 67", "A temperatura é lida no começo e no fim da jornada, todo dia?"),
            p("fechamento", "Pág. 67", "No fim do dia, alguém confere porta, alarme e energia?"),
            p(
                "limpeza",
                "Pág. 67",
                "A limpeza interna é mensal, e nunca em véspera de feriado ou no fim da jornada?",
            ),
            p(
                "calibracao",
                "Pág. 67",
                "A calibração foi feita por laboratório da Rede Brasileira de Calibração?",
            ),
        ],
    },
    Roteiro {
        id: "residuos",
        nome: "Resíduos",
        vale: "Vale para quem gera resíduo de saúde.",
        norma: RESIDUOS,
        modulo: None,
        areas: &[],
        itens: &[
            p("plano", "Art. 5", "O plano de gerenciamento de resíduos existe e é o desta clínica?"),
            p("atual", "Art. 7", "O plano foi revisto no prazo que o responsável definiu?"),
            p("copia", "Art. 9", "Há uma cópia do plano à disposição de quem pedir?"),
            p("separa", "Art. 11", "O resíduo é separado na hora em que nasce?"),
            p("saco", "Art. 13", "Nenhum saco passa de dois terços?"),
            p("troca", "Art. 14", "O saco do grupo A é trocado com dois terços ou em até 48 horas?"),
            p("tampa", "Art. 27", "Guardado, o saco fica dentro de coletor com a tampa fechada?"),
            p("agulha", "Art. 86", "Agulha e lâmina vão para recipiente rígido, com tampa e identificado?"),
            p(
                "tresquartos",
                "Art. 87",
                "O coletor de perfurocortante é trocado com três quartos, sem esvaziar à mão?",
            ),
            p("educacao", "Art. 91", "A equipe recebe educação continuada sobre resíduos?"),
        ],
    },
    Roteiro {
        id: "esterilizacao",
        nome: "Esterilização",
        vale: "A norma não alcança consultório individual, endoscopia nem diálise. Quem está fora dela pode usar como guia, se quiser.",
        norma: ESTERILIZACAO,
        modulo: Some("esterilizacao"),
        areas: &[],
        itens: &[
            p("pop", "Art. 24", "Cada etapa tem um procedimento escrito, divulgado e à mão?"),
            p("guarda", "Art. 26", "Os registros ficam guardados por pelo menos cinco anos?"),
            p("anual", "Art. 37 a 39", "Qualificação e calibração foram feitas no último ano?"),
            p("conserto", "Art. 40", "Cada conserto está registrado, por equipamento?"),
            p("limpeza", "Art. 65", "Tudo passa por limpeza antes de esterilizar?"),
            p(
                "embalagem",
                "Art. 79",
                "Nenhuma embalagem é de papel kraft, papel toalha, jornal ou alumínio?",
            ),
            p(
                "rotulo",
                "Art. 85",
                "Toda embalagem tem produto, lote, data, data limite, método e quem preparou?",
            ),
            p("estufa", "Art. 92", "Ninguém usa estufa para esterilizar?"),
            p(
                "bowie",
                "Art. 93",
                "Se há bomba de vácuo, o teste Bowie e Dick é feito no primeiro ciclo do dia?",
            ),
            p("quimico", "Art. 96", "Cada carga leva integrador químico classe 5 ou 6 em pacote de desafio?"),
            p("fisico", "Art. 97", "Tempo, temperatura e pressão são registrados a cada ciclo?"),
            p("implante", "Art. 98", "Carga com implante só sai com o biológico negativo?"),
            p("biologico", "Art. 99", "O indicador biológico é feito todo dia?"),
            p("guardado", "Art. 101", "O material fica em lugar limpo, seco e sem sol?"),
        ],
    },
];

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn todo_roteiro_diz_de_onde_veio_e_quando_foi_conferido() {
        let mut nomes = HashSet::new();
        for r in &ROTEIROS {
            assert!(nomes.insert(r.id) && NORMAS.iter().any(|n| n.id == r.norma.id), "{}", r.id);
            assert!(r.norma.endereco.starts_with("https://") && r.norma.conferida_em.len() == 10);
            let mut ids = HashSet::new();
            for i in r.itens {
                assert!(ids.insert(i.id), "{} repete {}", r.id, i.id);
                assert!(i.texto.ends_with('?') && !i.onde.is_empty(), "{} {}", r.id, i.id);
                assert!(!i.texto.contains(['\u{2013}', '\u{2014}', '!']), "{}", i.texto);
            }
        }
    }
}
