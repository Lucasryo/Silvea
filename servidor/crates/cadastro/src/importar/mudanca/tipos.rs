//! O que cada lista do sistema antigo pode trazer, com os nomes que cada coluna costuma ter.

use super::super::entende::{AGENDA, Coluna, PACIENTES, PROCEDIMENTOS, col};
use crate::campos::{Tipo, c};

/// As listas, na ordem em que entram: cada uma precisa da anterior.
pub const ORDEM: &[(&str, i16, &str)] = &[
    ("procedimentos", 1, "Serviços e preços"),
    ("pacientes", 2, "Pacientes"),
    ("complemento", 3, "Dados a mais dos pacientes"),
    ("indice", 4, "Lista dos arquivos"),
    ("alergias", 5, "Alergias"),
    ("remedios", 6, "Remédios em uso"),
    ("evolucoes", 7, "Evoluções"),
    ("anotacoes", 8, "Outros registros"),
    ("agenda", 9, "Horários"),
    ("financeiro", 10, "Dinheiro"),
    ("arquivos", 11, "Fotos e PDF"),
    ("fora", 99, "Não reconhecidos"),
];
pub fn ordem(tipo: &str) -> i16 {
    ORDEM.iter().find(|t| t.0 == tipo).map_or(99, |t| t.1)
}
pub fn nome(tipo: &str) -> &'static str {
    ORDEM.iter().find(|t| t.0 == tipo).map_or("", |t| t.2)
}
/// Texto clínico: quem não abre o prontuário mexe na lista sem ler o que está escrito nela.
pub fn e_clinico(tipo: &str) -> bool {
    matches!(tipo, "evolucoes" | "anotacoes" | "alergias" | "remedios")
}

const CODIGO: Coluna = col(
    c("codigo", "Código no sistema antigo", Tipo::Texto(60)),
    false,
    &[
        "codigo do paciente",
        "id do paciente",
        "id paciente",
        "cod paciente",
        "codigo paciente",
        "paciente id",
        "pac id",
        "prontuario",
        "numero do prontuario",
        "n prontuario",
        "num prontuario",
        "patient id",
        "cod do paciente",
        "id cliente",
        "codigo do cliente",
        "codigo cliente",
        "id do cliente",
        "cliente id",
    ],
);
const CPF: Coluna = col(c("cpf", "CPF", Tipo::Cpf), false, &["cpf", "cpf do paciente", "cpf paciente"]);
const PACIENTE: Coluna = col(
    c("paciente", "Paciente", Tipo::Nome),
    false,
    &[
        "paciente",
        "nome do paciente",
        "nome paciente",
        "cliente",
        "nome do cliente",
        "nome cliente",
        "patient name",
        "nome",
    ],
);
const NASCIMENTO: Coluna = col(
    c("nascimento", "Nascimento", Tipo::Passado),
    false,
    &["nascimento", "data de nascimento", "data nascimento", "dt nascimento", "nascimento do paciente"],
);
const DIA: Coluna = col(
    c("dia", "Data", Tipo::Texto(80)),
    false,
    &[
        "data",
        "dia",
        "data do atendimento",
        "data atendimento",
        "data da consulta",
        "data da evolucao",
        "data evolucao",
        "data hora",
        "data e hora",
        "data registro",
        "data do registro",
        "criado em",
        "data de criacao",
        "data criacao",
        "date",
        "data de inclusao",
        "data cadastro",
        "inicio",
    ],
);
const HORA: Coluna = col(
    c("hora", "Hora", Tipo::Texto(20)),
    false,
    &["hora", "horario", "hora do atendimento", "hora inicio"],
);
const AUTOR: Coluna = col(
    c("autor", "Quem escreveu", Tipo::Texto(160)),
    false,
    &[
        "profissional",
        "medico",
        "medica",
        "dentista",
        "autor",
        "usuario",
        "responsavel pelo atendimento",
        "nome do profissional",
        "nome profissional",
        "psicologo",
        "psicologa",
        "nutricionista",
        "fisioterapeuta",
        "veterinario",
        "doutor",
        "criado por",
        "physician name",
    ],
);
const TITULO: Coluna = col(
    c("titulo", "Título", Tipo::Texto(200)),
    false,
    &[
        "titulo",
        "tipo",
        "tipo de registro",
        "modelo",
        "formulario",
        "tipo de atendimento",
        "especialidade",
        "assunto",
    ],
);

const DO_PACIENTE: &[Coluna] = &[
    col(
        c("codigo", "Código no sistema antigo", Tipo::Texto(60)),
        false,
        &[
            "id",
            "codigo",
            "cod",
            "pac id",
            "id paciente",
            "id do paciente",
            "codigo do paciente",
            "codigo paciente",
            "cod paciente",
            "prontuario",
            "numero do prontuario",
            "n prontuario",
            "num prontuario",
            "patient id",
            "id cliente",
            "codigo cliente",
        ],
    ),
    col(
        c("sobrenome", "Sobrenome", Tipo::Texto(120)),
        false,
        &["sobrenome", "last name", "family name", "ultimo nome"],
    ),
    col(
        c("alergias", "Alergias", Tipo::Texto(500)),
        false,
        &["alergias", "alergia", "alergico a", "alergia a medicamentos", "alergias a medicamentos"],
    ),
    col(
        c("remedios", "Remédios em uso", Tipo::Texto(1000)),
        false,
        &[
            "medicamentos",
            "medicamentos em uso",
            "medicamento em uso",
            "medicacao",
            "medicacoes",
            "medicacao em uso",
            "medicacoes em uso",
            "remedios",
            "remedios em uso",
            "uso continuo",
            "medicamentos de uso continuo",
        ],
    ),
    col(
        c("responsavel_parentesco", "Parentesco do responsável", Tipo::Texto(40)),
        false,
        &["parentesco", "parentesco do responsavel", "grau de parentesco"],
    ),
    col(
        c("responsavel_telefone", "Telefone do responsável", Tipo::Telefone),
        false,
        &["telefone do responsavel", "telefone responsavel", "celular do responsavel"],
    ),
];

const DA_AGENDA: &[Coluna] = &[
    CODIGO,
    col(
        c("situacao", "Situação", Tipo::Texto(60)),
        false,
        &["situacao", "status", "situacao do agendamento", "status do agendamento"],
    ),
];

const EVOLUCOES: &[Coluna] = &[
    CODIGO,
    CPF,
    PACIENTE,
    NASCIMENTO,
    DIA,
    HORA,
    AUTOR,
    TITULO,
    col(
        c("texto", "O que está escrito", Tipo::Texto(300_000)),
        true,
        &[
            "evolucao",
            "evolucao html",
            "evolucoes",
            "texto",
            "conteudo",
            "anamnese",
            "registro",
            "historico",
            "descricao",
            "anotacao",
            "anotacoes",
            "observacao",
            "observacoes",
            "prontuario eletronico",
            "relato",
            "notas",
            "nota",
            "valor",
            "resposta",
            "historia clinica",
            "prescricao",
            "texto da evolucao",
            "descricao da evolucao",
            "text",
            "content",
        ],
    ),
    col(
        c("arquivo", "Arquivo ligado", Tipo::Texto(400)),
        false,
        &["documento", "uri", "arquivo", "anexo", "caminho"],
    ),
];
const ANOTACOES: &[Coluna] = &[CODIGO, CPF, PACIENTE, NASCIMENTO, DIA, HORA, AUTOR, TITULO];
const ALERGIAS: &[Coluna] = &[
    CODIGO,
    CPF,
    PACIENTE,
    NASCIMENTO,
    col(
        c("substancia", "Alergia a quê", Tipo::Texto(500)),
        true,
        &[
            "alergia",
            "alergias",
            "substancia",
            "alergeno",
            "alergico a",
            "agente",
            "descricao",
            "medicamento",
        ],
    ),
    col(
        c("reacao", "Reação", Tipo::Texto(300)),
        false,
        &["reacao", "sintoma", "sintomas", "manifestacao", "observacao", "observacoes"],
    ),
    col(c("gravidade", "Gravidade", Tipo::Texto(60)), false, &["gravidade", "severidade", "intensidade"]),
];
const REMEDIOS: &[Coluna] = &[
    CODIGO,
    CPF,
    PACIENTE,
    NASCIMENTO,
    DIA,
    AUTOR,
    col(
        c("remedio", "Remédio", Tipo::Texto(1000)),
        true,
        &[
            "medicamento",
            "remedio",
            "medicacao",
            "medicamentos",
            "remedios",
            "medicacoes",
            "nome do medicamento",
            "farmaco",
            "descricao",
        ],
    ),
    col(
        c("dose", "Como usa", Tipo::Texto(500)),
        false,
        &["posologia", "dose", "dosagem", "como usa", "uso", "frequencia", "modo de usar"],
    ),
];
const COMPLEMENTO: &[Coluna] = &[CODIGO, PACIENTE];
const INDICE: &[Coluna] = &[
    CODIGO,
    CPF,
    PACIENTE,
    NASCIMENTO,
    DIA,
    TITULO,
    col(
        c("arquivo", "Arquivo", Tipo::Texto(400)),
        true,
        &[
            "arquivo",
            "uri",
            "caminho",
            "nome do arquivo",
            "nome arquivo",
            "anexo",
            "documento",
            "imagem",
            "foto",
            "path",
            "file",
            "filename",
            "url",
            "endereco do arquivo",
        ],
    ),
];
const FINANCEIRO: &[Coluna] = &[
    CODIGO,
    CPF,
    PACIENTE,
    NASCIMENTO,
    col(
        c("valor", "Valor", Tipo::Texto(40)),
        true,
        &[
            "valor",
            "valor total",
            "valor r",
            "valor da parcela",
            "valor parcela",
            "total",
            "valor bruto",
            "valor cobrado",
            "valor do pagamento",
            "preco",
        ],
    ),
    col(
        c("vence", "Vencimento", Tipo::Texto(40)),
        false,
        &[
            "vencimento",
            "data de vencimento",
            "data vencimento",
            "dt vencimento",
            "data do vencimento",
            "vence em",
            "data prevista",
        ],
    ),
    col(
        c("pago_em", "Pago em", Tipo::Texto(40)),
        false,
        &[
            "data de pagamento",
            "data pagamento",
            "data do pagamento",
            "dt pagamento",
            "pago em",
            "data do recebimento",
            "data recebimento",
            "data de recebimento",
            "recebido em",
            "data da baixa",
            "data baixa",
        ],
    ),
    col(
        c("valor_pago", "Valor pago", Tipo::Texto(40)),
        false,
        &["valor pago", "valor recebido", "pago", "recebido", "total pago"],
    ),
    col(
        c("dia", "Data", Tipo::Texto(40)),
        false,
        &["data", "dia", "data do lancamento", "data lancamento", "data emissao", "emissao", "competencia"],
    ),
    col(
        c("situacao", "Situação", Tipo::Texto(60)),
        false,
        &["situacao", "status", "situacao do pagamento", "status do pagamento"],
    ),
    col(
        c("forma", "Forma de pagamento", Tipo::Texto(80)),
        false,
        &[
            "forma de pagamento",
            "forma pagamento",
            "forma",
            "meio",
            "meio de pagamento",
            "forma de recebimento",
            "tipo de pagamento",
        ],
    ),
    col(
        c("mao", "Entrada ou saída", Tipo::Texto(40)),
        false,
        &["tipo", "tipo de lancamento", "entrada saida", "natureza", "operacao", "debito credito"],
    ),
    col(
        c("descricao", "Descrição", Tipo::Texto(500)),
        false,
        &[
            "descricao",
            "historico",
            "procedimento",
            "procedimentos",
            "referente",
            "referente a",
            "servico",
            "item",
            "observacao",
            "observacoes",
        ],
    ),
    col(
        c("categoria", "Categoria", Tipo::Texto(80)),
        false,
        &["categoria", "plano de contas", "plano contas", "conta", "centro de custo"],
    ),
    col(c("fornecedor", "Fornecedor", Tipo::Texto(160)), false, &["fornecedor", "favorecido", "recebedor"]),
    col(
        c("numero", "Número da conta", Tipo::Texto(60)),
        false,
        &[
            "id",
            "codigo",
            "numero",
            "nosso numero",
            "id do lancamento",
            "numero do recibo",
            "recibo",
            "id lancamento",
            "numero do documento",
        ],
    ),
];

/// Todos os campos de uma lista. Os que ligam a linha à pessoa vêm primeiro: na dúvida, o nome da coluna é deles.
pub fn campos(tipo: &str) -> Vec<&'static Coluna> {
    match tipo {
        "pacientes" => DO_PACIENTE.iter().chain(PACIENTES).collect(),
        // O nome aqui é de quem já está na outra lista, e não obriga ninguém a existir de novo.
        "complemento" => COMPLEMENTO
            .iter()
            .chain(&DO_PACIENTE[2..])
            .chain(PACIENTES.iter().filter(|c| c.campo.id != "nome"))
            .collect(),
        "agenda" => DA_AGENDA.iter().chain(AGENDA).collect(),
        "procedimentos" => PROCEDIMENTOS.iter().collect(),
        "indice" => INDICE.iter().collect(),
        "alergias" => ALERGIAS.iter().collect(),
        "remedios" => REMEDIOS.iter().collect(),
        "evolucoes" => EVOLUCOES.iter().collect(),
        "anotacoes" => ANOTACOES.iter().collect(),
        "financeiro" => FINANCEIRO.iter().collect(),
        _ => vec![],
    }
}

/// Sem isto a lista não entra. Na agenda, tipo e profissional podem faltar: a mudança tem outro jeito de saber.
pub fn obrigatorio(tipo: &str, c: &Coluna) -> bool {
    c.obrigatorio && !(tipo == "agenda" && matches!(c.campo.id, "tipo" | "profissional" | "paciente"))
}
