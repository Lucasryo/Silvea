//! Os modelos que já vêm prontos, por área. Texto nosso, curto, na estrutura que a norma de cada conselho pede. Todos
//! passam pela leitura de um profissional e de um advogado antes de valer; `conferir` marca os que a Silvea não achou
//! em norma nenhuma, ou em que deixou de fora algo que o modelo oficial tem.

use serde::Serialize;
use uuid::Uuid;

/// De onde vem o que o modelo pede.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Norma {
    pub nome: &'static str,
    pub link: &'static str,
    /// De que profissão ela é. Vazia vale para todas que usam a folha.
    #[serde(skip)]
    pub areas: &'static [&'static str],
}

pub struct Pronto {
    pub id: Uuid,
    pub tipo: &'static str,
    pub nome: &'static str,
    pub texto: &'static str,
    pub assina: &'static str,
    /// Vazio serve a todas.
    pub areas: &'static [&'static str],
    pub normas: &'static [Norma],
    pub conferir: bool,
}

const fn p(
    n: u128,
    areas: &'static [&'static str],
    tipo: &'static str,
    nome: &'static str,
    assina: &'static str,
    texto: &'static str,
) -> Pronto {
    // O mesmo id em toda clínica: a chave da tabela começa pela clínica, então não se misturam.
    Pronto {
        id: Uuid::from_u128(0x0193_0000_0000_7000_8000_5113_ea00_0000 + n),
        tipo,
        nome,
        texto,
        assina,
        areas,
        normas: &[],
        conferir: true,
    }
}

impl Pronto {
    const fn pela(self, normas: &'static [Norma]) -> Self {
        Self { normas, conferir: false, ..self }
    }
    const fn conferir(self) -> Self {
        Self { conferir: true, ..self }
    }
}

const fn norma(nome: &'static str, link: &'static str) -> Norma {
    Norma { nome, link, areas: &[] }
}

impl Norma {
    const fn de(self, areas: &'static [&'static str]) -> Self {
        Self { areas, ..self }
    }
    /// A norma de um conselho só se mostra a quem é dele.
    #[must_use]
    pub fn serve(&self, areas: &[&str]) -> bool {
        self.areas.is_empty() || self.areas.iter().any(|a| areas.contains(a))
    }
}

const CFMV: Norma =
    norma("Resolução CFMV 1321/2020", "https://manual.cfmv.gov.br/arquivos/resolucao/1321.pdf");
const CFMV_1653: Norma =
    norma("Resolução CFMV 1653/2025", "https://manual.cfmv.gov.br/arquivos/resolucao/1653.pdf");
const BICHO: &[Norma] = &[CFMV, CFMV_1653];
const CFP_6: Norma = norma(
    "Resolução CFP 6/2019",
    "https://site.cfp.org.br/wp-content/uploads/2019/09/Resolu%C3%A7%C3%A3o-CFP-n-06-2019-comentada.pdf",
);
const CFP_13: Norma = norma(
    "Resolução CFP 13/2022",
    "https://site.cfp.org.br/resolucao-sobre-psicoterapia-e-publicada-no-diario-oficial-da-uniao/",
);
const CFN_306: Norma =
    norma("Resolução CFN 306/2003", "https://cfn.org.br/wp-content/uploads/resolucoes/Res_306_2003.htm");
const COFFITO_414: Norma =
    norma("Resolução COFFITO 414/2012", "https://www.coffito.gov.br/nsite/?p=3177").de(&["fisioterapia"]);
const COFFITO_415: Norma = norma("Resolução COFFITO 415/2012", "https://www.coffito.gov.br/nsite/?p=3178")
    .de(&["terapia_ocupacional"]);
const COFFITO_424: Norma =
    norma("Resolução COFFITO 424/2013", "https://www.coffito.gov.br/nsite/?p=3187").de(&["fisioterapia"]);
const COFFITO_464: Norma = norma(
    "Resolução COFFITO 464/2016",
    "https://coffito.gov.br/nsite/wp-content/uploads/2016/08/DOU-25-5-2016-Res.-464-e-465-p-83.pdf",
)
.de(&["fisioterapia"]);
const CFFA_645: Norma = norma(
    "Resolução CFFa 645/2021",
    "https://fonoaudiologia.org.br/resolucoes/resolucoes_html/CFFa_N_645_21.htm",
)
.de(&["fono"]);
const LEI_13643: Norma =
    norma("Lei 13.643/2018", "https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13643.htm");
const CODIGO_CIVIL: Norma =
    norma("Código Civil, artigo 20", "https://www.planalto.gov.br/ccivil_03/leis/2002/l10406compilada.htm");

const GENTE: &[&str] =
    &["medica", "odonto", "nutricao", "fisioterapia", "fono", "terapia_ocupacional", "estetica", "podologia"];
const NUTRI: &[&str] = &["nutricao"];
const VET: &[&str] = &["veterinaria"];
const PSI: &[&str] = &["psicologia"];
const REABILITA: &[&str] = &["fisioterapia", "fono", "terapia_ocupacional"];
const ESTETICA: &[&str] = &["estetica"];
const PE: &[&str] = &["podologia"];

/// Quem é o animal e quem responde por ele: o artigo 3º da CFMV 1321 pede os dois em todo documento.
macro_rules! animal {
    () => {
        "Animal: [nome do animal]\nEspécie: [espécie]. Raça: [raça]. Sexo: [sexo do animal]. Idade: [idade do animal].\n\
         Pelagem e sinais: [pelagem]. Microchip: [microchip]. Peso: [peso do animal].\n\
         Responsável: [nome do tutor], CPF [CPF do tutor], [endereço do tutor].\n\n"
    };
}
/// Fecho de todo termo de veterinária.
macro_rules! duas_vias {
    () => {
        "\n\nObservações do responsável: [observações do responsável].\n\n\
         Feito em duas vias: uma fica com quem atende e a outra com o responsável pelo animal."
    };
}
/// O que a Resolução CFP 6/2019 deixa escrever no fim, para o papel não ser usado para outra coisa.
macro_rules! sigilo {
    () => {
        "\n\nEste documento é sigiloso, extrajudicial e serve só para a finalidade escrita nele. Quem o emite não \
         responde pelo uso que se faça dele depois da entrega."
    };
}
/// As cinco partes do relatório psicológico, que o multiprofissional repete.
macro_rules! identifica {
    ($titulo:literal, $quem:literal) => {
        concat!(
            "1. Identificação\nTítulo: ",
            $titulo,
            "\nPessoa atendida: [nome do paciente]\nQuem pediu: [quem pediu]\nFinalidade: [finalidade]\n",
            $quem,
            ": [profissional], [registro]\n\n"
        )
    };
}

#[rustfmt::skip]
pub const PRONTOS: &[Pronto] = &[
    // Os cinco primeiros são os do protótipo aprovado.
    p(1, &["medica", "odonto", "fisioterapia", "fono"], "atestado", "Atestado", "profissional", "Atesto que [nome do paciente] esteve em consulta nesta clínica em [data], das [hora de chegada] às [hora de saída], e precisa de [dias de afastamento] de afastamento."),
    p(2, &["medica", "odonto", "veterinaria"], "exame", "Pedido de exame", "profissional", "Solicito para [nome do paciente]:\n[exames]\n\nMotivo: [motivo]."),
    p(3, &["medica", "odonto", "nutricao", "fisioterapia", "fono", "terapia_ocupacional"], "termo", "Termo de consentimento", "os_dois", "Eu, [nome do paciente], ouvi de [profissional] a explicação sobre [procedimento]. Entendi os riscos, tirei minhas dúvidas e concordo. Sei que posso mudar de ideia antes de começar."),
    p(4, GENTE, "declaracao", "Declaração de comparecimento", "recepcao", "Declaramos que [nome do paciente] compareceu à [clínica] em [data], das [hora de chegada] às [hora de saída]."),
    p(5, &["medica", "odonto", "nutricao", "psicologia", "fisioterapia", "fono", "terapia_ocupacional", "estetica"], "encaminhamento", "Encaminhamento", "profissional", "Encaminho [nome do paciente] para avaliação com [especialidade].\n\nResumo: [resumo].\n\nFico à disposição, [profissional]."),

    // Nutrição
    p(101, NUTRI, "outro", "Relatório nutricional", "profissional", "Paciente: [nome do paciente]\nAcompanhamento desde [início do acompanhamento].\n\nMotivo do acompanhamento: [motivo].\n\nMedidas e exames que contam: [medidas e exames].\n\nAvaliação nutricional: [avaliação nutricional].\n\nConduta e plano: [conduta].\n\nEvolução até aqui: [evolução].\n\nPróximos passos: [próximos passos]."),
    p(102, NUTRI, "exame", "Pedido de exame laboratorial", "profissional", "Solicito para [nome do paciente] os exames abaixo, necessários para a avaliação e o acompanhamento nutricional:\n[exames]\n\nMotivo: [motivo].").pela(&[CFN_306]),
    p(103, NUTRI, "outro", "Orientação nutricional", "profissional", "Para [nome do paciente], até a próxima consulta:\n\n[orientações]\n\nSe aparecer [sinais de alerta], fale com a clínica antes de seguir."),
    p(104, NUTRI, "termo", "Termo de avaliação física", "os_dois", "Eu, [nome do paciente], concordo em fazer a avaliação física com [profissional], que pode medir peso, altura, circunferências, dobras da pele e [outras medidas].\n\nSei como cada medida é feita, que parte dela pede roupa leve e contato com a pele, e que posso ter comigo alguém de confiança. Posso parar a qualquer momento, sem prejuízo do atendimento.\n\nAvisei sobre gestação, marca-passo, cirurgia recente ou o que mais possa mudar a medida: [avisos de saúde].\n\nOs números entram no meu prontuário, e só quem me atende lê."),

    // Veterinária
    p(201, VET, "atestado", "Atestado sanitário", "profissional", concat!(animal!(), "Atesto que examinei nesta data o animal identificado acima. No exame clínico ele apresentou bom estado geral de saúde, e estão atendidas as medidas sanitárias definidas pelo serviço veterinário oficial, quando aplicáveis.\n\nImunizações: [imunizações].\n\nOutras observações: [observações].\n\n[data]")).pela(BICHO),
    p(202, VET, "atestado", "Atestado de vacinação", "profissional", concat!(animal!(), "Atesto que o animal identificado acima recebeu a vacina [nome da vacina] em [data da vacinação].\n\nPartida: [número da partida]. Fabricante: [fabricante]. Dose: [dose].\nFabricação: [data de fabricação]. Validade: [data de validade].\n\nPróxima dose: [próxima dose].")).pela(BICHO),
    p(203, VET, "termo", "Termo de internação", "os_dois", concat!(animal!(), "Autorizo a internação e o tratamento [clínico ou depois da cirurgia] do animal identificado acima, sob a responsabilidade de [profissional], [registro].\n\nMotivo da internação: [motivo da internação].\nTratamento proposto: [tratamento proposto].\n\nO veterinário me explicou o estado do animal e os riscos dele e do tratamento: [riscos]. Tirei minhas dúvidas.\n\nQuero ser avisado por: [contato do responsável].", duas_vias!())).pela(BICHO).conferir(),
    p(204, VET, "termo", "Termo de cirurgia e anestesia", "os_dois", concat!(animal!(), "Autorizo a cirurgia [cirurgia] e a anestesia [anestesia] no animal identificado acima, feitas por [profissional], [registro].\n\nO veterinário me explicou os riscos da cirurgia e da anestesia, durante e depois: [riscos]. Entendi, tirei minhas dúvidas e sei que posso desistir antes de começar.\n\nJejum e remédios em uso: [jejum e remédios].", duas_vias!())).pela(BICHO).conferir(),
    p(205, VET, "termo", "Termo de eutanásia", "os_dois", concat!(animal!(), "Estou ciente dos motivos que levam à eutanásia: [motivos]. Reconheço que esta é a minha escolha para cessar o sofrimento do animal e autorizo o procedimento, feito por [profissional], [registro].\n\nO veterinário me explicou o método que será usado, [método], e que este é um processo irreversível.\n\nDestino do corpo: [destino do corpo].", duas_vias!())).pela(BICHO).conferir(),
    p(206, VET, "atestado", "Atestado de óbito", "profissional", concat!(animal!(), "Atesto o óbito do animal identificado acima, em [cidade e estado], [local do óbito], no dia [dia do óbito], às [hora do óbito].\n\nProvável causa da morte: [provável causa].\n\nNotificação obrigatória: [notificação obrigatória].\n\nOrientação para o destino do corpo, pelas regras sanitárias e ambientais: [destino do corpo].\n\nFeito em duas vias: uma fica com quem atende e a outra com o responsável pelo animal.")).pela(BICHO),
    p(207, VET, "termo", "Termo de saída sem alta", "os_dois", concat!(animal!(), "Retiro o animal identificado acima antes da alta, por minha decisão. O veterinário [profissional], [registro], não recomenda a saída.\n\nEstado do animal agora: [quadro geral].\nRiscos de tirá-lo do acompanhamento: [riscos].\n\nEntendi o estado dele e os riscos, e sei que posso trazê-lo de volta.\n\nSe o responsável não quiser assinar, assinam duas testemunhas que viram a recusa: [testemunhas].", duas_vias!())).pela(BICHO).conferir(),
    p(208, VET, "encaminhamento", "Encaminhamento do animal", "profissional", concat!(animal!(), "Encaminho o animal identificado acima para avaliação com [especialidade].\n\nResumo: [resumo].\nExames e tratamentos já feitos: [exames e tratamentos].\nAlergias e remédios em uso: [alergias e remédios].\n\nFico à disposição, [profissional].")).pela(BICHO).conferir(),
    p(209, VET, "declaracao", "Declaração de presença do responsável", "recepcao", "Declaramos que [nome do tutor] esteve na [clínica] em [data], das [hora de chegada] às [hora de saída], acompanhando o atendimento de [nome do animal]."),

    // Psicologia
    p(301, PSI, "declaracao", "Declaração", "profissional", "Declaro, para fins de [finalidade], que [nome do paciente] compareceu a atendimento psicológico na [clínica], em [data], das [hora de chegada] às [hora de saída].\n\nFrequência do acompanhamento: [dias, horários e duração].\n\n[profissional], [registro]").pela(&[CFP_6]),
    p(302, PSI, "atestado", "Atestado Psicológico", "profissional", concat!("Atesto, a pedido de [quem pediu] e para fins de [finalidade], com base em avaliação psicológica realizada por mim, que [nome do paciente] apresenta [condições psicológicas], o que [o que isso pede].", sigilo!())).pela(&[CFP_6]),
    p(303, PSI, "outro", "Relatório Psicológico", "profissional", concat!(identifica!("Relatório Psicológico", "Autoria"), "2. Descrição da demanda\n[demanda]\n\n3. Procedimento\n[procedimento]\n\n4. Análise\n[análise]\n\n5. Conclusão\n[conclusão]", sigilo!())).pela(&[CFP_6]),
    p(304, PSI, "outro", "Relatório Multiprofissional", "profissional", concat!(identifica!("Relatório Multiprofissional", "Autoria em psicologia"), "Outros profissionais, com o registro de cada um: [outros profissionais]\n\n2. Descrição da demanda\n[demanda]\n\n3. Procedimento, o de cada profissional em separado\n[procedimento]\n\n4. Análise, a de cada profissional em separado\n[análise]\n\n5. Conclusão\n[conclusão]", sigilo!())).pela(&[CFP_6]),
    p(305, PSI, "outro", "Laudo Psicológico", "profissional", concat!(identifica!("Laudo Psicológico", "Autoria"), "2. Descrição da demanda\n[demanda]\n\n3. Procedimento\n[procedimento e instrumentos]\n\n4. Análise\n[análise]\n\n5. Conclusão\n[conclusão]\n\n6. Referências\n[referências]", sigilo!())).pela(&[CFP_6]),
    p(306, PSI, "outro", "Parecer Psicológico", "profissional", concat!("1. Identificação\nTítulo: Parecer Psicológico\nPessoa ou instituição de que trata: [de quem ou de que trata]\nQuem pediu: [quem pediu]\nFinalidade: [finalidade]\nAutoria: [profissional], [registro]\n\n2. Descrição da demanda\n[pergunta a responder]\n\n3. Análise\n[análise]\n\n4. Conclusão\n[conclusão]\n\n5. Referências\n[referências]", sigilo!())).pela(&[CFP_6]),
    p(307, PSI, "termo", "Contrato terapêutico", "os_dois", "Entre [nome do paciente] e [profissional], [registro].\n\n1. Objetivo: [objetivo do trabalho].\n2. Como acontece: [presencial ou pela internet], [frequência], com sessões de [tempo de sessão].\n3. Honorários e forma de pagamento: [honorários].\n4. Falta e remarcação: [falta e remarcação].\n5. Direitos e deveres: cada um pode encerrar o trabalho a qualquer momento, e a conversa de encerramento faz parte dele. [outros combinados]\n6. O trabalho não promete resultado certo.\n7. Sigilo: o que é dito aqui fica aqui, com as exceções do Código de Ética, que está à disposição para ler. O atendimento é registrado, como o conselho pede, e a pessoa pode pedir acesso ao prontuário.").pela(&[CFP_13]),

    // Fisioterapia, fonoaudiologia e terapia ocupacional
    p(401, REABILITA, "outro", "Relatório de evolução", "profissional", "Paciente: [nome do paciente]\nAtendimentos de [período], com [profissional], [registro].\n\nComo chegou: [avaliação inicial].\n\nO que foi feito: [recursos e técnicas].\n\nInstrumentos e datas das avaliações: [instrumentos e datas].\n\nComo está agora: [evolução].\n\nConclusão e o que ainda falta: [conclusão].\n\nEncaminhamentos: [encaminhamentos].").pela(&[COFFITO_414, COFFITO_464, COFFITO_415, CFFA_645]),
    p(402, REABILITA, "outro", "Plano de tratamento", "profissional", "Paciente: [nome do paciente]\n\nObjetivos: [objetivos].\n\nRecursos, métodos e técnicas: [recursos e técnicas].\n\nQuantidade provável de atendimentos: [quantidade de atendimentos], [frequência].\n\nReavaliação em [data da reavaliação].\n\nO plano pode mudar conforme a evolução, e a mudança é conversada antes.").pela(&[COFFITO_414, COFFITO_415]),
    p(403, REABILITA, "outro", "Orientação para casa", "profissional", "Para [nome do paciente] fazer em casa:\n\n[exercícios e cuidados]\n\nQuantas vezes: [quantas vezes].\n\nPare e fale com a clínica se aparecer [sinais de alerta]."),

    // Estética
    p(501, ESTETICA, "termo", "Termo de consentimento do procedimento", "os_dois", "Eu, [nome do paciente], vou fazer [procedimento] com [profissional], em [região do corpo].\n\nRecebi por escrito e entendi: a técnica, os produtos e o lote [produtos], o orçamento [orçamento], o que esperar [o que esperar] e os riscos mais comuns [riscos].\n\nAvisei sobre gestação, amamentação, alergias, doenças e remédios em uso: [avisos de saúde].\n\nSei que o resultado muda de pessoa para pessoa, recebi os cuidados para depois e posso mudar de ideia antes de começar.").pela(&[LEI_13643]).conferir(),
    p(502, ESTETICA, "outro", "Cuidados depois do procedimento", "profissional", "[nome do paciente] fez [procedimento] em [data].\n\nNas primeiras 24 horas: [primeiras 24 horas].\n\nNos dias seguintes: [dias seguintes].\n\nEvite: [o que evitar].\n\nÉ esperado: [o que é esperado].\n\nFale com a clínica na hora, ou procure um pronto-socorro, se aparecer [sinais de alerta]."),
    p(503, &["estetica", "podologia", "fisioterapia"], "termo", "Autorização de uso de imagem", "paciente", "Eu, [nome do paciente], autorizo a [clínica] a usar as fotos e os vídeos do meu atendimento em [onde podem aparecer], por [prazo].\n\nMeu rosto e o que me identifica: [podem ou não podem aparecer].\n\nAs imagens não são vendidas nem usadas para outra coisa. Não recebo nem pago por isso, meu atendimento não depende desta autorização, e posso retirá-la quando quiser. O que já foi publicado sai do ar a partir do meu pedido.").pela(&[CODIGO_CIVIL, COFFITO_424]).conferir(),

    // Podologia
    p(601, PE, "termo", "Termo de consentimento podológico", "os_dois", "Eu, [nome do paciente], concordo com o atendimento podológico: [procedimento].\n\nAvisei sobre diabetes, problema de circulação, perda de sensibilidade, uso de anticoagulante e alergias: [avisos de saúde].\n\n[profissional] me explicou o que será feito, os cuidados depois e os riscos: [riscos]. Tirei minhas dúvidas e sei que o podólogo encaminha ao médico o que não é da podologia."),
    p(602, PE, "outro", "Cuidados com os pés em casa", "profissional", "Para [nome do paciente]:\n\n[cuidados]\n\nOlhe os pés todos os dias, inclusive a sola e entre os dedos. Seque bem, use calçado que não aperte e não corte calo em casa.\n\nProcure atendimento médico logo se aparecer ferida, bolha, calor, inchaço, mudança de cor, secreção ou [outros sinais]."),
    p(603, PE, "encaminhamento", "Encaminhamento do pé de risco", "profissional", "Encaminho [nome do paciente] para avaliação médica com [especialidade], com prioridade [prioridade].\n\nO que foi visto: [achados], no pé [direito, esquerdo ou os dois].\nDiabetes: [diabetes]. Sensibilidade: [sensibilidade]. Pulsos e circulação: [circulação]. Ferida ou amputação antes: [histórico].\n\nO que já foi feito: [o que foi feito].\n\nFico à disposição, [profissional]."),
];

#[cfg(test)]
mod testes {
    use std::collections::BTreeSet;

    use nucleo::areas::AREAS;

    use super::*;

    #[test]
    fn cada_area_tem_as_suas_folhas() {
        let ids: BTreeSet<Uuid> = PRONTOS.iter().map(|p| p.id).collect();
        assert_eq!(ids.len(), PRONTOS.len(), "id repetido");
        for p in PRONTOS {
            assert!(p.areas.iter().all(|a| AREAS.iter().any(|x| x.id == *a)), "{}", p.nome);
            assert!(p.conferir || !p.normas.is_empty(), "{}: sem norma, alguém confere", p.nome);
            assert!(p.normas.iter().all(|n| n.link.starts_with("https://")), "{}", p.nome);
            assert!(!p.texto.contains(['\u{2014}', '\u{2013}']) && !p.texto.contains("  "), "{}", p.nome);
        }
        for a in AREAS {
            let dela: Vec<_> = PRONTOS.iter().filter(|p| p.areas.contains(&a.id)).collect();
            assert!(dela.len() >= 5, "{}: {}", a.id, dela.len());
            // Quem faz a folha escolhe pelo nome: a norma de outro conselho não aparece para ela.
            for p in &dela {
                for n in p.normas.iter().filter(|n| n.serve(&[a.id])) {
                    let de_quem = [
                        ("CRP", "CFP"),
                        ("CRN", "CFN"),
                        ("CRMV", "CFMV"),
                        ("CREFITO", "COFFITO"),
                        ("CREFONO", "CFFa"),
                    ];
                    let outro =
                        de_quem.iter().any(|(c, sigla)| n.nome.contains(sigla) && !a.conselho.contains(c));
                    assert!(!outro, "{}: {} em {}", a.id, n.nome, p.nome);
                }
            }
            let nomes: BTreeSet<_> = dela.iter().map(|p| p.nome).collect();
            assert_eq!(nomes.len(), dela.len(), "{}: dois com o mesmo nome", a.id);
        }
    }
}
