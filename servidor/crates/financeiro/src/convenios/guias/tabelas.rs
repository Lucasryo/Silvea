//! As tabelas de domínio que a guia usa, da Representação de Conceitos em Saúde do Padrão TISS, versão 202611, da ANS.

pub type Opcoes = &'static [(&'static str, &'static str)];

pub const CONSELHOS: Opcoes = &[
    ("01", "CRESS"),
    ("02", "COREN"),
    ("03", "CRF"),
    ("04", "CRFA"),
    ("05", "CREFITO"),
    ("06", "CRM"),
    ("07", "CRN"),
    ("08", "CRO"),
    ("09", "CRP"),
    ("10", "Outros"),
    ("11", "CRBIO"),
    ("12", "CRBM"),
    ("13", "CREF"),
    ("14", "CRMV"),
    ("15", "CRTR"),
];
pub const SIM_NAO: Opcoes = &[("N", "Não"), ("S", "Sim")];
pub const ACIDENTE: Opcoes = &[("9", "Não é acidente"), ("0", "Trabalho"), ("1", "Trânsito"), ("2", "Outro")];
pub const CONSULTA: Opcoes =
    &[("1", "Primeira consulta"), ("2", "Retorno"), ("3", "Pré-natal"), ("4", "Por encaminhamento")];
pub const ATENDIMENTO: Opcoes = &[
    ("23", "Exame"),
    ("02", "Pequena cirurgia"),
    ("13", "Pequeno atendimento"),
    ("03", "Outras terapias"),
    ("04", "Consulta"),
    ("01", "Remoção"),
];
pub const REGIME: Opcoes = &[
    ("01", "Ambulatorial"),
    ("02", "Domiciliar"),
    ("03", "Internação"),
    ("04", "Pronto-socorro"),
    ("05", "Telessaúde"),
];
pub const COBERTURA: Opcoes = &[("01", "Gestante"), ("02", "Pré-operatório"), ("03", "Pós-operatório")];
pub const OCUPACIONAL: Opcoes = &[
    ("01", "Admissional"),
    ("02", "Demissional"),
    ("03", "Periódico"),
    ("04", "Retorno ao trabalho"),
    ("05", "Mudança de função"),
    ("06", "Promoção à saúde"),
];
pub const CARATER: Opcoes = &[("1", "Eletivo"), ("2", "Urgência ou emergência")];
pub const PROCEDIMENTO: Opcoes = &[
    ("22", "TUSS, procedimentos"),
    ("00", "Tabela própria da operadora"),
    ("18", "TUSS, diárias e taxas"),
    ("19", "TUSS, materiais"),
    ("20", "TUSS, medicamentos"),
];
pub const CBO: Opcoes = &[
    ("225125", "Médico clínico"),
    ("225170", "Médico generalista"),
    ("225130", "Médico de família e comunidade"),
    ("225142", "Médico da estratégia de saúde da família"),
    ("225105", "Médico acupunturista"),
    ("225110", "Médico alergista e imunologista"),
    ("225151", "Médico anestesiologista"),
    ("225115", "Médico angiologista"),
    ("225154", "Médico antroposófico"),
    ("225290", "Médico cancerologista cirúrgico"),
    ("225122", "Médico cancerologista pediátrico"),
    ("225120", "Médico cardiologista"),
    ("225210", "Médico cirurgião cardiovascular"),
    ("225295", "Médico cirurgião da mão"),
    ("225215", "Médico cirurgião de cabeça e pescoço"),
    ("225220", "Médico cirurgião do aparelho digestivo"),
    ("225225", "Médico cirurgião geral"),
    ("225230", "Médico cirurgião pediátrico"),
    ("225235", "Médico cirurgião plástico"),
    ("225240", "Médico cirurgião torácico"),
    ("225203", "Médico em cirurgia vascular"),
    ("225135", "Médico dermatologista"),
    ("225140", "Médico do trabalho"),
    ("225310", "Médico em endoscopia"),
    ("225145", "Médico em medicina de tráfego"),
    ("225150", "Médico em medicina intensiva"),
    ("225315", "Médico em medicina nuclear"),
    ("225320", "Médico em radiologia e diagnóstico por imagem"),
    ("225155", "Médico endocrinologista e metabologista"),
    ("225160", "Médico fisiatra"),
    ("225165", "Médico gastroenterologista"),
    ("225175", "Médico geneticista"),
    ("225180", "Médico geriatra"),
    ("225250", "Médico ginecologista e obstetra"),
    ("225185", "Médico hematologista"),
    ("225340", "Médico hemoterapeuta"),
    ("225345", "Médico hiperbarista"),
    ("225195", "Médico homeopata"),
    ("225103", "Médico infectologista"),
    ("225255", "Médico mastologista"),
    ("225109", "Médico nefrologista"),
    ("225260", "Médico neurocirurgião"),
    ("225350", "Médico neurofisiologista clínico"),
    ("225112", "Médico neurologista"),
    ("225118", "Médico nutrologista"),
    ("225265", "Médico oftalmologista"),
    ("225121", "Médico oncologista clínico"),
    ("225270", "Médico ortopedista e traumatologista"),
    ("225275", "Médico otorrinolaringologista"),
    ("225325", "Médico patologista"),
    ("225335", "Médico patologista clínico"),
    ("225124", "Médico pediatra"),
    ("225127", "Médico pneumologista"),
    ("225280", "Médico coloproctologista"),
    ("225133", "Médico psiquiatra"),
    ("225355", "Médico radiologista intervencionista"),
    ("225330", "Médico radioterapeuta"),
    ("225136", "Médico reumatologista"),
    ("225139", "Médico sanitarista"),
    ("225285", "Médico urologista"),
    ("223505", "Enfermeiro"),
    ("223208", "Cirurgião dentista clínico geral"),
    ("223605", "Fisioterapeuta geral"),
    ("223810", "Fonoaudiólogo"),
    ("223710", "Nutricionista"),
    ("251510", "Psicólogo clínico"),
];

/// A lista inteira do Ministério do Trabalho, só com os números. A de cima é a que se oferece para escolher; código de fora
/// dela vale se está nesta.
const OCUPACOES: &str = include_str!("cbo.txt");

pub fn ocupacao_existe(codigo: &str) -> bool {
    OCUPACOES.lines().filter(|l| !l.starts_with('#')).flat_map(str::split_whitespace).any(|c| c == codigo)
}

/// Cada tabela com o nome que o campo usa. Vai uma vez só na resposta.
pub const TODAS: &[(&str, Opcoes)] = &[
    ("conselho", CONSELHOS),
    ("sim_nao", SIM_NAO),
    ("acidente", ACIDENTE),
    ("consulta", CONSULTA),
    ("atendimento", ATENDIMENTO),
    ("regime", REGIME),
    ("cobertura", COBERTURA),
    ("ocupacional", OCUPACIONAL),
    ("carater", CARATER),
    ("procedimento", PROCEDIMENTO),
    ("cbo", CBO),
];

pub fn da(nome: &str) -> Opcoes {
    TODAS.iter().find(|t| t.0 == nome).map_or(&[], |t| t.1)
}
pub fn diz(nome: &str, codigo: &str) -> Option<&'static str> {
    da(nome).iter().find(|o| o.0 == codigo).map(|o| o.1)
}

/// O CBO que combina com as especialidades escritas na ficha de quem atende. É palpite: quem confirma é a pessoa.
pub fn cbo_da_especialidade(especialidade: &str) -> Option<&'static str> {
    let raiz = |t: &str| {
        let t = sem_acento(t);
        // "Cardiologia" e "cardiologista", "Ortopedia" e "ortopedista": as primeiras letras bastam, menos em nome curto.
        t.trim_start_matches("medico ")
            .trim_start_matches("em ")
            .trim_start_matches("medicina ")
            .trim_start_matches("do ")
            .chars()
            .take(8)
            .collect::<String>()
    };
    let e = sem_acento(especialidade);
    if e.trim().chars().count() < 5 {
        return None;
    }
    if e.starts_with("clinica medica") || e.starts_with("medicina interna") || e.starts_with("clinica geral")
    {
        return Some("225125");
    }
    if e.starts_with("medicina de familia") {
        return Some("225130");
    }
    CBO.iter().find(|o| o.1.starts_with("Médico") && raiz(o.1) == raiz(especialidade)).map(|o| o.0)
}

fn sem_acento(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_especialidade_escrita_acha_a_ocupacao() {
        for (e, c) in [
            ("Clínica médica", Some("225125")),
            ("Cardiologia", Some("225120")),
            ("Ortopedia e traumatologia", Some("225270")),
            ("Gastroenterologia", Some("225165")),
            ("Ginecologia e obstetrícia", Some("225250")),
            ("Dermatologia", Some("225135")),
            ("Acupuntura", Some("225105")),
            ("Medicina do trabalho", Some("225140")),
            ("Medicina intensiva", Some("225150")),
            ("Medicina do sono", None),
            ("Dor", None),
        ] {
            assert_eq!(cbo_da_especialidade(e), c, "{e}");
        }
    }

    #[test]
    fn so_vale_ocupacao_que_existe() {
        assert!(CBO.iter().all(|o| ocupacao_existe(o.0)));
        assert!(ocupacao_existe("223905") && ocupacao_existe("322205"), "fora da lista curta, e existe");
        for nao in ["999999", "000000", "22512", "2002", "", "CBO", "225120 "] {
            assert!(!ocupacao_existe(nao), "{nao}");
        }
    }

    #[test]
    fn nenhum_codigo_repete() {
        for (nome, t) in TODAS {
            let v: std::collections::BTreeSet<_> = t.iter().map(|o| o.0).collect();
            assert_eq!(v.len(), t.len(), "{nome}");
        }
    }
}
