//! Descobre o que é cada coluna e entende cada linha. O que não der para entender é dito em português, com a linha.

use std::collections::HashMap;

use nucleo::registros::{cpf_certo, so_letras};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use time::{Date, Month, OffsetDateTime};

use super::{
    aberto::{self, Assunto, Volta, aberto, assunto_da_coluna, assunto_do_campo, tem_a_forma},
    cabecalho::{self, partes},
    mudanca::tipos::DO_PACIENTE,
    saude,
};
use crate::campos::{Campo, Tipo, c, escreve_dia};
use planilha::{Numerada, dia_do_excel};

/// O campo da coluna que a pessoa disse para não trazer.
pub const FORA: &str = "fora";

/// O que a planilha pode trazer, e por que nomes cada coluna costuma ser chamada.
pub struct Coluna {
    pub campo: Campo,
    pub obrigatorio: bool,
    pub nomes: &'static [&'static str],
}

pub const fn col(campo: Campo, obrigatorio: bool, nomes: &'static [&'static str]) -> Coluna {
    Coluna { campo, obrigatorio, nomes }
}

pub const SEXO: &[&str] = &["feminino", "masculino", "intersexo"];

pub const PACIENTES: &[Coluna] = &[
    col(
        c("nome", "Nome", Tipo::Nome),
        true,
        &[
            "nome",
            "paciente",
            "nome completo",
            "nome do paciente",
            "cliente",
            "nome paciente",
            "nome do cliente",
            "name",
            "full name",
            "patient name",
            "primeiro nome",
            "first name",
            "given name",
        ],
    ),
    col(c("nome_social", "Nome social", Tipo::Nome), false, &["nome social"]),
    col(
        c("cpf", "CPF", Tipo::Cpf),
        false,
        &[
            "cpf",
            "c p f",
            "cpf do paciente",
            "cpf paciente",
            "cpf cnpj",
            "documento",
            "n cpf",
            "numero do cpf",
        ],
    ),
    col(
        c("nascimento", "Nascimento", Tipo::Passado),
        false,
        &[
            "nascimento",
            "data de nascimento",
            "data nascimento",
            "dt nascimento",
            "data nasc",
            "dt nasc",
            "nasc",
            "aniversario",
            "data de nasc",
            "dt de nascimento",
            "dt nascto",
            "data nascto",
            "nascimento do paciente",
            "d n",
            "dn",
            "birth date",
            "birthday",
            "birthdate",
        ],
    ),
    col(
        c("ddd", "DDD do telefone", Tipo::Texto(4)),
        false,
        &[
            "ddd",
            "ddd celular",
            "ddd telefone",
            "ddd 1",
            "ddd do telefone",
            "ddd do celular",
            "cod area",
            "codigo de area",
        ],
    ),
    col(
        c("telefone", "Telefone", Tipo::Telefone),
        false,
        &[
            "telefone",
            "celular",
            "whatsapp",
            "fone",
            "tel",
            "telefone celular",
            "telefone 1",
            "telefone1",
            "contato",
            "telefone principal",
            "celular 1",
            "celular whatsapp",
            "cel whatsapp",
            "cel whats",
            "fone res",
            "tel res",
            "fone residencial",
            "tel residencial",
            "fone cel",
            "tel cel",
            "telefone whatsapp",
            "whats",
            "cel",
            "tel celular",
            "fone celular",
            "telefone movel",
            "numero de telefone",
            "numero do celular",
            "telefone do paciente",
            "telefone residencial",
            "telefone fixo",
            "phone",
            "mobile phone",
            "phone 1 value",
        ],
    ),
    col(
        c("email", "E-mail", Tipo::Email),
        false,
        &["email", "e mail", "correio eletronico", "e mail address", "e mail 1 value", "email 1"],
    ),
    col(
        c("convenio", "Convênio", Tipo::Texto(80)),
        false,
        &[
            "convenio",
            "conv",
            "plano",
            "plano de saude",
            "operadora",
            "nome do convenio",
            "convenio plano",
            "convenio medico",
            "seguradora",
        ],
    ),
    col(
        c("convenio_validade", "Validade do convênio", Tipo::Dia),
        false,
        &[
            "validade",
            "validade do convenio",
            "validade convenio",
            "validade da carteirinha",
            "validade carteirinha",
            "validade carteira",
            "validade da carteira",
            "validade do plano",
        ],
    ),
    col(
        c("carteirinha", "Carteirinha", Tipo::Texto(40)),
        false,
        &[
            "carteirinha",
            "numero da carteirinha",
            "numero carteirinha",
            "num carteirinha",
            "n carteirinha",
            "n da carteirinha",
            "no carteirinha",
            "nr carteirinha",
            "carteirinha do convenio",
            "carteirinha convenio",
            "carteirinha do plano",
            "carteira",
            "numero da carteira",
            "numero carteira",
            "n carteira",
            "n da carteira",
            "carteira do convenio",
            "carteira convenio",
            "carteira do plano",
            "cartao do convenio",
            "cartao convenio",
            "cartao do plano",
            "numero do cartao",
            "matricula",
            "matricula do convenio",
            "matricula convenio",
            "numero do convenio",
            "n convenio",
            "n do convenio",
            "codigo do beneficiario",
            "numero do beneficiario",
        ],
    ),
    col(c("cep", "CEP", Tipo::Cep), false, &["cep", "endereco cep"]),
    col(
        c("rua", "Rua", Tipo::Texto(160)),
        false,
        &["rua", "endereco", "logradouro", "endereco rua", "endereco residencial", "endereco logradouro"],
    ),
    col(
        c("numero", "Número", Tipo::Texto(20)),
        false,
        &["numero", "n", "num", "no", "numero da casa", "numero logradouro", "endereco numero"],
    ),
    col(
        c("complemento", "Complemento", Tipo::Texto(80)),
        false,
        &["complemento", "compl", "complemento logradouro", "endereco complemento"],
    ),
    col(c("bairro", "Bairro", Tipo::Texto(80)), false, &["bairro", "endereco bairro"]),
    col(c("cidade", "Cidade", Tipo::Texto(80)), false, &["cidade", "municipio", "endereco cidade"]),
    col(c("uf", "Estado", Tipo::Uf), false, &["uf", "estado", "endereco uf", "endereco estado"]),
    col(c("mae", "Nome da mãe", Tipo::Nome), false, &["mae", "nome da mae", "nome mae", "filiacao"]),
    col(c("sexo", "Sexo de registro", Tipo::Opcao(SEXO)), false, &["sexo", "genero"]),
    col(
        c("responsavel_nome", "Responsável", Tipo::Nome),
        false,
        &["responsavel", "resp", "nome do responsavel", "responsavel legal", "nome responsavel"],
    ),
    col(
        c("responsavel_cpf", "CPF do responsável", Tipo::Cpf),
        false,
        &["cpf do responsavel", "cpf responsavel"],
    ),
    col(
        c("emergencia_nome", "Contato de emergência", Tipo::Nome),
        false,
        &["contato de emergencia", "emergencia"],
    ),
    col(
        c("emergencia_telefone", "Telefone de emergência", Tipo::Telefone),
        false,
        &["telefone de emergencia", "telefone emergencia"],
    ),
    col(
        c("conheceu", "Como conheceu", Tipo::Texto(80)),
        false,
        &["como conheceu", "origem", "indicacao", "como nos conheceu"],
    ),
    // O recado do balcão não tem nome de coluna: texto livre nasce fechado, e quem traz a planilha diz qual é recado.
    col(c("observacao", "Observação da recepção", Tipo::Texto(500)), false, &[]),
];

/// O que é de saúde na lista de pacientes. Não é campo da ficha: a alergia vai para as alergias e o remédio vira anotação,
/// os dois para quem atende conferir.
pub const DE_SAUDE: &[Coluna] = &[
    col(
        c("alergias", "Alergias", Tipo::Texto(500)),
        false,
        &[
            "alergias",
            "alergia",
            "alergico a",
            "alergia a medicamentos",
            "alergias a medicamentos",
            "alergias conhecidas",
            "alergia conhecida",
            "alergia medicamentosa",
            "alergias medicamentosas",
            "alergico",
            "tem alergia",
            "possui alergia",
            "qual alergia",
            "allergies",
        ],
    ),
    col(
        c("remedios", "Remédios em uso", Tipo::Texto(1000)),
        false,
        &[
            "medicamento",
            "medicamentos",
            "medicamentos em uso",
            "medicamento em uso",
            "medicacao",
            "medicacoes",
            "medicacao em uso",
            "medicacoes em uso",
            "remedio",
            "remedios",
            "remedio em uso",
            "remedios em uso",
            "uso continuo",
            "medicamentos de uso continuo",
            "remedios de uso continuo",
            "medicacao de uso continuo",
        ],
    ),
];

pub const AGENDA: &[Coluna] = &[
    col(
        c("dia", "Dia", Tipo::Dia),
        true,
        &[
            "data",
            "dia",
            "data da consulta",
            "data e hora",
            "inicio",
            "data hora",
            "agendamento",
            "data do agendamento",
        ],
    ),
    col(
        c("hora", "Hora", Tipo::Texto(20)),
        false,
        &["hora", "horario", "hora inicio", "hora de inicio", "hora inicial"],
    ),
    col(
        c("paciente", "Paciente", Tipo::Nome),
        true,
        &["paciente", "nome", "nome do paciente", "cliente", "nome paciente"],
    ),
    col(c("cpf", "CPF", Tipo::Cpf), false, &["cpf", "cpf do paciente"]),
    col(c("telefone", "Telefone", Tipo::Telefone), false, &["telefone", "celular", "whatsapp"]),
    col(
        c("profissional", "Profissional", Tipo::Nome),
        true,
        &["profissional", "medico", "dentista", "doutor", "agenda", "atendente", "medica"],
    ),
    col(
        c("tipo", "Tipo de atendimento", Tipo::Texto(80)),
        true,
        &["tipo", "procedimento", "servico", "tipo de atendimento", "tipo de consulta", "atendimento"],
    ),
    col(
        c("duracao", "Duração em minutos", Tipo::Texto(20)),
        false,
        &["duracao", "duracao min", "minutos", "tempo"],
    ),
    // Como o recado da ficha: a recepção lê a nota do horário, e só a pessoa diz que coluna é ela.
    col(c("nota", "Observação", Tipo::Texto(500)), false, &[]),
];

pub const PROCEDIMENTOS: &[Coluna] = &[
    col(c("nome", "Nome", Tipo::Texto(120)), true, &["nome", "procedimento", "servico", "descricao"]),
    col(
        c("preco", "Preço", Tipo::Texto(40)),
        true,
        &["preco", "valor", "preco particular", "valor particular", "preco de venda", "valor r"],
    ),
];

pub fn campos(tipo: &str) -> Vec<&'static Coluna> {
    match tipo {
        "agenda" => AGENDA.iter().collect(),
        "procedimentos" => PROCEDIMENTOS.iter().collect(),
        // Os de saúde vêm primeiro: na lista de campos, são os que não podem passar despercebidos.
        _ => PACIENTES
            .iter()
            .take(3)
            .chain(DE_SAUDE)
            .chain(PACIENTES.iter().skip(3))
            .chain(DO_PACIENTE)
            .collect(),
    }
}

/// O que esta coluna tem de sensível, para a tela dizer ao lado dela: alergia, remédio em uso ou convênio. Vale pelo nome e,
/// na lista de gente, pelo que está escrito. Coluna vazia não diz nada.
fn cuidado<'a>(tipo: &str, nome: &str, mut valores: impl Iterator<Item = &'a str>) -> Option<&'static str> {
    let chave = limpo(nome);
    let pelo_nome = if saude::coluna_que_faz_mal(nome).is_some() {
        Some("alergia")
    } else if saude::coluna_de_remedio_em_uso(nome) || DE_SAUDE[1].nomes.contains(&chave.as_str()) {
        Some("remedio")
    } else if chave == "plano"
        || chave.contains("plano de saude")
        || chave.split(' ').any(|x| {
            x == "conv" || ["conven", "operadora", "carteir", "seguradora"].iter().any(|p| x.starts_with(p))
        })
    {
        Some("convenio")
    } else {
        None
    };
    if let Some(c) = pelo_nome {
        return valores.any(|v| !v.trim().is_empty()).then_some(c);
    }
    (tipo != "procedimentos" && valores.any(|v| !saude::talvez_alergia("", v).is_empty()))
        .then_some("alergia")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Achada {
    pub nome: String,
    pub exemplos: Vec<String>,
    /// Nulo vai para a ficha como estava, com o nome da coluna. `FORA` é o que a pessoa disse para não trazer.
    pub campo: Option<String>,
    /// Por onde se soube: `nome`, `conteudo` ou `pessoa`, quando alguém escolheu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub como: Option<String>,
    /// `alergia`, `remedio` ou `convenio`: o que a tela avisa ao lado da coluna.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cuidado: Option<String>,
    /// Em quantas linhas a coluna tem algo escrito.
    #[serde(default)]
    pub cheias: u32,
    /// Nas colunas de bairro, de convênio e do que foi pago, os nomes que se repetem: é o que prova que são nomes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repetidos: Vec<String>,
}

/// O que a pessoa disse de uma coluna sem campo na ficha. As três ficam escritas com o nome da coluna: o que muda é quem lê.
pub const CADASTRO: &str = "cadastro";
pub const SAUDE: &str = "saude";
pub const GUARDAR: &str = "guardar";
pub fn e_resposta(campo: &str) -> bool {
    matches!(campo, CADASTRO | SAUDE | GUARDAR | FORA)
}
/// Lista em que a coluna sem campo vira texto na ficha de alguém: a dúvida sobre ela é pergunta.
pub fn pergunta_coluna(tipo: &str) -> bool {
    matches!(tipo, "pacientes" | "complemento" | "agenda")
}

/// O recado do balcão e a nota do horário só recebem a coluna que uma pessoa escolheu.
pub fn e_recado(campo: &str) -> bool {
    matches!(campo, "observacao" | "nota")
}

impl Achada {
    /// Ninguém sabe o que é esta coluna, e há algo escrito nela. Nada entra antes de a pessoa dizer, nem que seja "guarde".
    pub fn pergunta(&self, tipo: &str) -> bool {
        pergunta_coluna(tipo)
            && self.cheias > 0
            && self.vale().is_none()
            && self.como.as_deref() != Some("pessoa")
            && assunto_da_coluna(&self.nome).is_none()
    }

    /// O campo que vale. Coluna de recado que ninguém escolheu é coluna sem campo.
    pub fn vale(&self) -> Option<&str> {
        self.campo.as_deref().filter(|c| !e_recado(c) || self.como.as_deref() == Some("pessoa"))
    }

    /// O que quem não abre prontuário lê desta célula: o que se prova do cadastro, e mais nada.
    pub fn mostra(&self, tipo: &str, v: &str) -> Option<String> {
        // Tabela de preços não fala de ninguém.
        if tipo == "procedimentos" {
            return Some(v.to_owned());
        }
        let x = Volta { repetidos: &self.repetidos, ..Volta::default() };
        match self.vale().filter(|c| !e_resposta(c)) {
            Some("nome" | "paciente") => Some(aberto::so_o_nome(v).0),
            Some(c) => assunto_do_campo(c).is_some_and(|a| tem_a_forma(a, v, &x)).then(|| v.to_owned()),
            None => aberto(&self.nome, v).then(|| v.to_owned()),
        }
    }

    /// A coluna como a tela recebe. Sem ver prontuário, o texto livre não vem nem como exemplo: vem só que há algo ali.
    pub fn na_tela(&self, tipo: &str, ve: bool) -> Value {
        let ditos = self.exemplos.iter().filter(|e| !e.is_empty());
        let exemplos: Vec<String> =
            ditos.clone().filter_map(|e| if ve { Some(e.clone()) } else { self.mostra(tipo, e) }).collect();
        let fechada = exemplos.len() < ditos.count();
        json!({ "nome": self.nome, "campo": self.campo, "como": self.como, "cuidado": self.cuidado, "cheias": self.cheias,
            "exemplos": if fechada { vec![] } else { exemplos }, "fechada": fechada, "pergunta": self.pergunta(tipo) })
    }
}

/// Os campos de cada coluna, na ordem, já sem o recado que ninguém escolheu.
pub fn mapa(lista: &[&'static Coluna], colunas: &[Achada]) -> Vec<Option<&'static Coluna>> {
    colunas.iter().map(|a| a.vale().and_then(|c| lista.iter().find(|x| x.campo.id == c).copied())).collect()
}

/// Os nomes que aparecem em pelo menos três linhas desta coluna.
fn repetidos<'a>(nome: &str, campo: Option<&str>, valores: impl Iterator<Item = &'a str>) -> Vec<String> {
    let assunto = campo.and_then(assunto_do_campo).or_else(|| assunto_da_coluna(nome));
    if !matches!(assunto, Some(Assunto::Bairro | Assunto::Convenio))
        && !matches!(campo, Some("categoria" | "descricao"))
    {
        return vec![];
    }
    let mut vezes = HashMap::<String, u32>::new();
    for v in valores.filter(|v| !v.trim().is_empty() && v.chars().count() <= 60) {
        *vezes.entry(limpo(v)).or_default() += 1;
    }
    let mut l: Vec<(String, u32)> = vezes.into_iter().filter(|(v, n)| *n >= 3 && !aberto::fecha(v)).collect();
    l.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    l.into_iter().take(300).map(|x| x.0).collect()
}

/// Minúscula, sem acento e sem sinal, com um espaço só. Serve para comparar nome de coluna.
pub fn limpo(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for l in t.chars().flat_map(char::to_lowercase) {
        let l = match l {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            // Letra sobrescrita: "nº".
            'º' | 'ª' => continue,
            l if l.is_alphanumeric() => l,
            _ => ' ',
        };
        if l != ' ' || (!s.is_empty() && !s.ends_with(' ')) {
            s.push(l);
        }
    }
    s.truncate(s.trim_end().len());
    s
}

pub fn numeros(t: &str) -> String {
    t.chars().filter(char::is_ascii_digit).collect()
}

/// O Excel come o zero da frente: 05299822472 vira 5299822472.
pub fn com_zeros(t: &str, n: usize, menos: usize) -> String {
    let d = so_letras(t);
    if d.len() < n && d.len() + menos >= n && d.bytes().all(|b| b.is_ascii_digit()) {
        format!("{d:0>n$}")
    } else {
        d
    }
}

/// Esta célula tem jeito de quê?
pub fn parece(t: &str) -> Option<&'static str> {
    let d = numeros(t);
    if t.contains('@') && t.contains('.') && !t.contains(' ') {
        return Some("email");
    }
    if cpf_certo(&com_zeros(t, 11, 2)) {
        return Some("cpf");
    }
    if t.len() == 9 && t.as_bytes()[5] == b'-' && d.len() == 8 {
        return Some("cep");
    }
    if dia_e_hora(t).is_some_and(|(_, _)| !t.bytes().all(|b| b.is_ascii_digit())) {
        return Some("dia");
    }
    if hora(t).is_some() && t.contains(':') {
        return Some("hora");
    }
    if (10..=13).contains(&d.len()) && t.chars().all(|c| c.is_ascii_digit() || " ()+-.".contains(c)) {
        return Some("telefone");
    }
    let l = limpo(t);
    if l.split(' ').count() >= 2 && l.chars().all(|c| c.is_alphabetic() || c == ' ') && l.len() < 80 {
        return Some("nome");
    }
    None
}

/// Tira o cabeçalho e diz o que é cada coluna: primeiro pelo nome, depois pelo que está escrito nela. Relatório costuma
/// começar com o nome da clínica e o período: o cabeçalho é a primeira linha com dois nomes de coluna.
pub fn reconhece(tipo: &str, mut t: Numerada) -> (Vec<Achada>, Numerada, Vec<String>) {
    const OLHA: usize = 30;
    let campos = campos(tipo);
    let largura = t.iter().map(|l| l.1.len()).max().unwrap_or(0);
    let primeira = t.first().map(|l| l.1.clone()).unwrap_or_default();
    let onde = t
        .iter()
        .take(OLHA)
        .position(|l| conhecidas(&campos, &l.1) >= 2)
        .or_else(|| (conhecidas(&campos, &primeira) > 0).then_some(0))
        .or_else(|| t.iter().take(OLHA).position(|l| conhecidas(&campos, &l.1) > 0 && !tem_dado(&l.1)))
        // Lista sem cabeçalho: a primeira linha já é alguém.
        .or_else(|| {
            (!tem_dado(&primeira) && !primeira.iter().any(|v| aberto::nome_e_sobrenome(v))).then_some(0)
        });
    let (mut nomes, acima) = onde.map_or_else(Default::default, |i| {
        let c = cabecalho::monta(&t, i, &|l| conhecidas(&campos, l));
        t.drain(..c.sai);
        (c.nomes, c.acima)
    });
    nomes.resize(largura, String::new());
    let nomes = nomes
        .into_iter()
        .enumerate()
        .map(|(i, n)| if n.trim().is_empty() { format!("Coluna {}", i + 1) } else { n })
        .collect();
    (acha_colunas(tipo, &campos, nomes, &t), t, acima)
}

/// O campo que o nome da coluna diz. "Cel / WhatsApp" e "Convênio (plano)" são um só quando as partes dizem o mesmo.
pub fn campo_do_nome<'a>(campos: &[&'a Coluna], nome: &str) -> Option<&'a Coluna> {
    let acha = |n: &str| {
        let chave = limpo(n);
        // "Telefones" e "Convênios" são o mesmo nome no plural.
        let um = chave
            .split(' ')
            .map(|p| if p.len() > 4 { p.strip_suffix('s').unwrap_or(p) } else { p })
            .collect::<Vec<_>>()
            .join(" ");
        campos.iter().find(|c| c.nomes.contains(&chave.as_str()) || c.nomes.contains(&um.as_str())).copied()
    };
    if let (Some(cima), baixo) = partes(nome) {
        // Os dois nomes juntos dizem mais do que o de baixo: "Responsável" em cima de "Nome" não é o nome do paciente.
        if let Some(c) = acha(&format!("{baixo} {cima}"))
            .or_else(|| acha(&format!("{cima} {baixo}")))
            .or_else(|| acha(&format!("{baixo} do {cima}")))
            .or_else(|| acha(&format!("{baixo} da {cima}")))
            .or_else(|| acha(&format!("{baixo} de {cima}")))
        {
            return Some(c);
        }
        if saude::coluna_que_faz_mal(cima) == Some(true)
            && !limpo(cima).contains("remed")
            && !limpo(cima).contains("medic")
        {
            return campos.iter().find(|c| c.campo.id == "alergias").copied();
        }
        let de_outro = [
            "resp", "mae", "pai", "conjuge", "espos", "marido", "emerg", "medic", "profis", "filia", "indica",
        ];
        if limpo(cima).split(' ').any(|p| de_outro.iter().any(|x| p.starts_with(x)))
            && saude::coluna_de_remedio_em_uso(nome).eq(&false)
        {
            return None;
        }
        return campo_do_nome(campos, baixo);
    }
    let ha = |id: &str| campos.iter().find(|c| c.campo.id == id).copied();
    if let Some(c) = acha(nome) {
        return Some(c);
    }
    if let Some(c) = ha("alergias").filter(|_| saude::e_a_coluna_de_alergia(nome)) {
        return Some(c);
    }
    if let Some(c) = ha("remedios").filter(|_| saude::coluna_de_remedio_em_uso(nome)) {
        return Some(c);
    }
    let mut partes = nome.split(['/', '(', ')', '-', '|']).filter(|p| !limpo(p).is_empty()).map(acha);
    let primeira = partes.next()??;
    partes.all(|p| p.is_some_and(|p| p.campo.id == primeira.campo.id)).then_some(primeira)
}

/// Quantas células desta linha têm nome de coluna.
pub fn conhecidas(campos: &[&Coluna], linha: &[String]) -> usize {
    // Letra sozinha é resposta, "S" ou "N", e não nome de coluna. E o mesmo campo duas vezes é um só.
    let mut ids: Vec<&str> = (linha.iter().filter(|l| limpo(l).len() > 1))
        .filter_map(|l| campo_do_nome(campos, l).map(|c| c.campo.id))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids.len()
}
/// Cabeçalho não tem CPF, e-mail nem data. Se tem, a planilha começa direto nos dados.
pub fn tem_dado(linha: &[String]) -> bool {
    linha.iter().any(|l| matches!(parece(l), Some("cpf" | "email" | "dia" | "telefone" | "cep")))
}

/// Campos em que duas colunas do arquivo somam, e nenhuma apaga a outra.
pub fn junta(campo: &str) -> bool {
    matches!(campo, "alergias" | "remedios")
}

/// O nome da coluna vai inteiro para a ficha: é ele que diz de que fala o que está escrito.
const NOME_MAX: usize = 300;

/// O que é cada coluna, pelos nomes e por uma amostra das linhas.
pub fn acha_colunas(tipo: &str, campos: &[&Coluna], nomes: Vec<String>, t: &Numerada) -> Vec<Achada> {
    let mut usados: Vec<&str> = vec![];
    let id_da = |n: &str| campo_do_nome(campos, n).map(|c| c.campo.id);
    let ruas: Vec<usize> = (0..nomes.len()).filter(|i| id_da(&nomes[*i]) == Some("rua")).collect();
    // "Nº" na frente de tudo conta as linhas. O da casa vem logo depois da rua, ou ao menos não é 1, 2, 3.
    let e_contagem = |i: usize| {
        let v: Vec<i64> = t.iter().filter_map(|l| l.1.get(i)?.trim().parse().ok()).collect();
        !v.is_empty() && v.windows(2).all(|p| p[1] > p[0])
    };
    let nomes_de_antes = nomes.clone();
    let e_da_casa = |i: usize| {
        limpo(&nomes_de_antes[i]).len() > 7
            || i > 0 && ruas.contains(&(i - 1))
            || !ruas.is_empty() && !e_contagem(i)
    };
    let mut achadas: Vec<Achada> = nomes
        .into_iter()
        .enumerate()
        .map(|(i, nome)| {
            let exemplos: Vec<String> = t
                .iter()
                .filter_map(|l| l.1.get(i).filter(|v| !v.is_empty()))
                .take(3)
                .map(|v| v.chars().take(60).collect())
                .collect();
            // Duas colunas de alergia, ou de remédio, são uma resposta só. Nos outros campos vale a primeira.
            let campo = campo_do_nome(campos, &nome)
                .filter(|c| junta(c.campo.id) || !usados.contains(&c.campo.id))
                .filter(|c| tipo != "pacientes" || c.campo.id != "numero" || e_da_casa(i));
            usados.extend(campo.map(|c| c.campo.id));
            let valores = || t.iter().filter_map(|l| l.1.get(i).map(String::as_str));
            Achada {
                cuidado: cuidado(tipo, &nome, valores()).map(str::to_owned),
                nome: nome.chars().take(NOME_MAX).collect(),
                exemplos,
                campo: campo.map(|c| c.campo.id.to_owned()),
                como: campo.map(|_| "nome".into()),
                cheias: u32::try_from(valores().filter(|v| !v.is_empty()).count()).unwrap_or(u32::MAX),
                repetidos: vec![],
            }
        })
        .collect();
    // O celular recebe mensagem, e o fixo não: com os dois no arquivo, o telefone da ficha é o celular.
    let e_celular = |n: &str| ["cel", "whats", "movel", "mobile"].iter().any(|p| limpo(n).contains(p));
    if let Some(fixo) =
        achadas.iter().position(|a| a.campo.as_deref() == Some("telefone") && !e_celular(&a.nome))
        && let Some(celular) = achadas.iter().position(|a| {
            a.campo.is_none()
                && e_celular(&a.nome)
                && campo_do_nome(campos, &a.nome).is_some_and(|c| c.campo.id == "telefone")
        })
    {
        achadas[celular].campo = achadas[fixo].campo.take();
        achadas[celular].como = achadas[fixo].como.take();
    }
    for (i, a) in achadas.iter_mut().enumerate().filter(|(_, a)| a.campo.is_none()) {
        let (mut total, mut jeitos) = (0u32, HashMap::<&str, u32>::new());
        for v in t.iter().filter_map(|l| l.1.get(i).filter(|v| !v.is_empty())).take(50) {
            total += 1;
            if let Some(j) = parece(v) {
                *jeitos.entry(j).or_default() += 1;
            }
        }
        let Some((jeito, n)) = jeitos.into_iter().max_by_key(|(_, n)| *n) else { continue };
        if n * 10 < total * 8 {
            continue;
        }
        let campo = match (tipo, jeito) {
            ("procedimentos" | "financeiro" | "fora" | "arquivos", _) => continue,
            // Data sem nome numa lista de pacientes pode ser a última consulta: a pessoa escolhe.
            ("pacientes" | "complemento", "dia" | "hora") => continue,
            ("pacientes", "nome") => "nome",
            (_, "nome") => "paciente",
            (_, j) => j,
        };
        if campos.iter().any(|c| c.campo.id == campo) && !usados.contains(&campo) {
            usados.push(campo);
            a.campo = Some(campo.to_owned());
            a.como = Some("conteudo".into());
        }
    }
    for (i, a) in achadas.iter_mut().enumerate() {
        let valores = t.iter().filter_map(|l| l.1.get(i).map(String::as_str));
        a.repetidos = repetidos(&a.nome, a.campo.as_deref(), valores);
    }
    achadas
}

fn mes(t: &str) -> Option<u8> {
    const M: [&str; 12] =
        ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
    t.parse()
        .ok()
        .or_else(|| M.iter().position(|m| t.get(..3) == Some(m)).and_then(|i| u8::try_from(i + 1).ok()))
}

/// `21/12/2026`, `21-12-26`, `2026-12-21`, `21.12.2026 10:30`, `21 de dezembro de 2026` ou o número do Excel.
pub fn dia_e_hora(t: &str) -> Option<(Date, Option<(u8, u8)>)> {
    let t = t.trim();
    if t.len() == 5 && t.bytes().all(|b| b.is_ascii_digit()) {
        let n: f64 = t.parse().ok()?;
        return dia_do_excel(n, false).filter(|_| n > 3000.0).map(|d| (d.date(), None));
    }
    let limpa = t.to_lowercase().replace(" de ", "/");
    let (dia, resto) = limpa.split_once([' ', 't']).map_or((limpa.as_str(), ""), |(a, b)| (a, b.trim()));
    let p: Vec<&str> = dia.split(['/', '-', '.']).collect();
    let [a, b, z] = p.as_slice() else { return None };
    let (d, m, ano) = if a.len() == 4 { (*z, *b, *a) } else { (*a, *b, *z) };
    let ano: i32 = match ano.len() {
        4 => ano.parse().ok()?,
        // 26 é 2026, 58 é 1958: dez anos à frente é o teto.
        2 => {
            let n: i32 = ano.parse().ok()?;
            let agora = OffsetDateTime::now_utc().year();
            if 2000 + n > agora + 10 { 1900 + n } else { 2000 + n }
        }
        _ => return None,
    };
    let data = Date::from_calendar_date(ano, Month::try_from(mes(m)?).ok()?, d.parse().ok()?).ok()?;
    let h = resto.trim_start_matches(|c: char| !c.is_ascii_digit());
    if h.is_empty() { Some((data, None)) } else { hora(h).map(|h| (data, Some(h))) }
}

/// `10:30`, `10h30`, `10h`, `10:30:00`, `9`.
pub fn hora(t: &str) -> Option<(u8, u8)> {
    let t = t.trim().to_lowercase().replace("hs", "h").replace("min", "");
    let mut p = t.trim_end_matches('h').split([':', 'h']);
    let h: u8 = p.next()?.trim().parse().ok()?;
    let m: u8 = p.next().map_or(Some(0), |m| m.trim().parse().ok())?;
    let segundos = p.next().is_none_or(|s| s.trim().parse::<f32>().is_ok());
    (h < 24 && m < 60 && segundos).then_some((h, m))
}

/// Quantos minutos: "30", "30 min", "1h30" e "00:30", que é meia hora, e não meia-noite e meia.
pub fn duracao(t: &str) -> Option<i32> {
    let t = t.trim().to_lowercase();
    let m = if t.contains([':', 'h']) {
        hora(&t).map(|(h, m)| i32::from(h) * 60 + i32::from(m))
    } else {
        t.trim_end_matches(|c: char| c.is_alphabetic() || c == '.' || c == '\'').trim().parse().ok()
    };
    m.filter(|m| (5..=720).contains(m))
}

/// `R$ 1.234,56`, `1234.56`, `1.234` ou `80`, em centavos.
pub fn reais(t: &str) -> Option<i64> {
    let t: String =
        t.chars().filter(|c| !c.is_whitespace()).collect::<String>().replace("R$", "").replace("r$", "");
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || ",.".contains(c)) {
        return None;
    }
    // O último sinal seguido de um ou dois números separa os centavos. Os outros são de milhar.
    let (inteiro, cent) = match t.rfind([',', '.']) {
        Some(i) if (1..=2).contains(&(t.len() - i - 1)) => (&t[..i], &t[i + 1..]),
        Some(i) if t.len() - i - 1 != 3 => return None,
        _ => (t.as_str(), ""),
    };
    let i: i64 = numeros(inteiro).parse().ok().filter(|i| *i < 10_000_000)?;
    let c: i64 = if cent.is_empty() { 0 } else { format!("{cent:0<2}").parse().ok()? };
    Some(i * 100 + c)
}

/// Uma linha entendida. `erro` não deixa entrar; `avisos` conta o que ficou de fora.
#[derive(Debug, Default)]
pub struct Linha {
    pub dados: Map<String, Value>,
    pub avisos: Vec<String>,
    pub erro: Option<String>,
    /// Colunas cujo valor não coube no campo. Na mudança ele vai para uma anotação, com o nome da coluna.
    pub sobra: Vec<usize>,
}

/// O valor do jeito que a ficha espera, antes de passar pela mesma regra da tela.
pub fn ajeita(campo: &Campo, v: &str) -> Value {
    match campo.tipo {
        Tipo::Cpf => json!(com_zeros(v, 11, 2)),
        Tipo::Cep => json!(com_zeros(v, 8, 1)),
        Tipo::Passado | Tipo::Dia => {
            json!(dia_e_hora(v).map_or_else(|| v.to_owned(), |(d, _)| escreve_dia(d)))
        }
        Tipo::Opcao(_) => json!(match limpo(v).as_str() {
            "f" | "fem" | "feminino" | "mulher" => "feminino",
            "m" | "masc" | "masculino" | "homem" => "masculino",
            "intersexo" => "intersexo",
            _ => v,
        }),
        // Duas vezes o mesmo telefone na célula, ou um com o nome da pessoa ao lado: fica o primeiro.
        Tipo::Telefone => json!(v.split(['/', ';', ',']).next().unwrap_or(v).trim()),
        _ => json!(v),
    }
}

pub fn recado(e: &nucleo::Erro) -> String {
    match e {
        nucleo::Erro::Invalido { mensagem, .. } => mensagem.clone(),
        _ => "não deu para entender.".into(),
    }
}

/// Número sem o código da área: oito ou nove algarismos.
pub fn sem_ddd(t: &str) -> bool {
    !t.trim_start().starts_with('+') && matches!(numeros(t).trim_start_matches('0').len(), 8 | 9)
}

/// Muito sistema guarda o DDD em outra coluna, às vezes com o zero da frente. O que já veio com o dele não muda.
fn poe_ddd(l: &mut Linha, ddd: &str) {
    let ddd = ddd.trim_start_matches('0');
    if ddd.len() == 2
        && let Some(t) = l.dados.get("telefone").and_then(Value::as_str).filter(|t| sem_ddd(t))
    {
        let certo = format!("({ddd}) {t}");
        l.dados.insert("telefone".into(), json!(certo));
    }
}

/// `mapa` diz, para cada coluna do arquivo, que campo ela é. Campo opcional que não serve fica de fora com aviso:
/// perder um telefone torto é melhor que perder o paciente. O obrigatório vira erro.
pub fn entende(tipo: &str, mapa: &[Option<&Coluna>], celulas: &[String]) -> Linha {
    let mut l = Linha::default();
    for (i, c, v) in
        mapa.iter().zip(celulas).enumerate().filter_map(|(i, (c, v))| c.map(|c| (i, c, v.trim())))
    {
        let campo = &c.campo;
        if v.is_empty() || v == "-" {
            continue;
        }
        if tipo == "agenda" && campo.id == "dia" {
            match dia_e_hora(v) {
                Some((d, h)) => {
                    l.dados.insert("dia".into(), json!(escreve_dia(d)));
                    if let Some((h, m)) = h {
                        l.dados.entry("hora").or_insert(json!(format!("{h:02}:{m:02}")));
                    }
                }
                None => l.erro = Some("Não entendi a data. Use 21/12/2026.".into()),
            }
            continue;
        }
        if tipo == "agenda" && campo.id == "hora" {
            // A coluna de hora manda na hora que veio junto da data.
            match hora(v).or_else(|| dia_e_hora(v).and_then(|x| x.1)) {
                Some((h, m)) => {
                    l.dados.insert("hora".into(), json!(format!("{h:02}:{m:02}")));
                }
                None => l.erro = Some("Não entendi a hora. Use 10:30.".into()),
            }
            continue;
        }
        if campo.id == "duracao" {
            match duracao(v) {
                Some(n) => {
                    l.dados.insert("duracao".into(), json!(n));
                }
                None => {
                    l.avisos.push("Duração fora do comum: vale a do tipo de atendimento.".into());
                    l.sobra.push(i);
                }
            }
            continue;
        }
        if campo.id == "preco" {
            match reais(v) {
                Some(n) => {
                    l.dados.insert("preco".into(), json!(n));
                }
                None => l.erro = Some("Não entendi o preço. Use 1234,56.".into()),
            }
            continue;
        }
        if campo.id == "convenio"
            && matches!(limpo(v).as_str(), "particular" | "nenhum" | "nao tem" | "sem convenio")
        {
            continue;
        }
        match campo.arruma(&ajeita(campo, v)) {
            Ok(Value::Null) => {}
            Ok(v) => {
                l.dados.insert(campo.id.into(), v);
            }
            Err(e) if c.obrigatorio => l.erro = Some(recado(&e)),
            Err(e) => {
                let fim = if matches!(tipo, "pacientes" | "complemento") {
                    "Ficou na ficha como estava, fora do campo."
                } else {
                    "Ficou em branco."
                };
                l.avisos.push(format!("{} {fim}", recado(&e)));
                l.sobra.push(i);
            }
        }
    }
    if let Some(ddd) = l.dados.remove("ddd") {
        poe_ddd(&mut l, &numeros(ddd.as_str().unwrap_or_default()));
    }
    // Dado a mais de quem já está em outra lista não precisa trazer o nome de novo.
    if l.erro.is_none()
        && tipo != "complemento"
        && let Some(c) = campos(tipo).into_iter().find(|c| c.obrigatorio && !l.dados.contains_key(c.campo.id))
    {
        l.erro = Some(format!("Falta {}.", c.campo.nome.to_lowercase()));
    }
    if tipo == "agenda" && l.erro.is_none() && !l.dados.contains_key("hora") {
        l.erro = Some("Falta a hora.".into());
    }
    l
}

#[cfg(test)]
mod testes {
    use super::*;

    fn tabela(t: &[&[&str]]) -> Numerada {
        t.iter().map(|l| (1, l.iter().map(|c| (*c).to_owned()).collect())).collect()
    }
    fn mapa(l: &[Achada]) -> Vec<Option<&str>> {
        l.iter().map(|a| a.campo.as_deref()).collect()
    }

    #[test]
    fn coluna_que_faz_falta_se_acha_pelo_jeito_de_dizer() {
        let c = |n: &str, v: &str| cuidado("pacientes", n, [v].into_iter());
        for n in ["Não pode tomar", "Intolerâncias", "Reação a medicamentos", "Contraindicações", "ALERGIA 2"]
        {
            assert_eq!(c(n, "dipirona"), Some("alergia"), "{n}");
        }
        assert_eq!(c("Obs", "Alérgica a iodo"), Some("alergia"));
        assert_eq!(c("Medicamentos de uso contínuo", "Losartana"), Some("remedio"));
        assert_eq!((c("Carteirinha", "123"), c("Plano", "Amil")), (Some("convenio"), Some("convenio")));
        // Vazia não faz falta, e palavra parecida não pergunta à toa.
        assert_eq!(
            (c("Não pode tomar", " "), c("Pasta azul", "A1"), c("Indicado por", "alergista")),
            (None, None, None)
        );
    }

    #[test]
    fn reconhece_por_nome_e_por_conteudo() {
        let (a, l, _) = reconhece(
            "pacientes",
            tabela(&[
                &["Nome do Paciente", "C.P.F.", "Dt. Nasc.", "Nº", "xyz", "Contato 2", "Última consulta"],
                &[
                    "Ana Souza",
                    "529.982.247-25",
                    "01/02/1980",
                    "10",
                    "ana@x.exemplo",
                    "(11) 90000-0000",
                    "01/02/2024",
                ],
            ]),
        );
        assert_eq!(
            mapa(&a),
            [
                Some("nome"),
                Some("cpf"),
                Some("nascimento"),
                // "Nº" sem rua antes dele conta as linhas.
                None,
                Some("email"),
                Some("telefone"),
                None
            ]
        );
        assert_eq!((l.len(), a[0].exemplos[0].as_str()), (1, "Ana Souza"));
        // Sem cabeçalho.
        let (a, l, _) =
            reconhece("pacientes", tabela(&[&["Ana Souza", "52998224725"], &["Bia Lima", "11144477735"]]));
        assert_eq!((mapa(&a), l.len(), a[0].nome.as_str()), (vec![Some("nome"), Some("cpf")], 2, "Coluna 1"));
        let (a, _, _) = reconhece(
            "agenda",
            tabela(&[&["Data", "Hora", "Paciente", "Médico", "Tipo"], &["", "", "", "", ""]]),
        );
        assert_eq!(
            mapa(&a),
            [Some("dia"), Some("hora"), Some("paciente"), Some("profissional"), Some("tipo")]
        );
    }

    #[test]
    fn dia_hora_e_dinheiro() {
        let d = |t: &str| dia_e_hora(t).map(|(d, h)| (escreve_dia(d), h));
        for t in ["21/12/2026", "21-12-26", "2026-12-21", "21.12.2026", "46377", "21 de dezembro de 2026"] {
            assert_eq!(d(t), Some(("2026-12-21".into(), None)), "{t}");
        }
        assert_eq!(d("21/12/2026 10h30"), Some(("2026-12-21".into(), Some((10, 30)))));
        assert_eq!(d("2026-12-21T10:30:00"), Some(("2026-12-21".into(), Some((10, 30)))));
        assert_eq!(d("01/02/58").unwrap().0, "1958-02-01");
        for t in ["31/02/2020", "21/13/2026", "abc", "", "1/2", "21/12/2026 25:00"] {
            assert_eq!(d(t), None, "{t}");
        }
        assert_eq!(
            [hora("9h"), hora("09:05:00"), hora("10h30min"), hora("24:00"), hora("x")],
            [Some((9, 0)), Some((9, 5)), Some((10, 30)), None, None]
        );
        for (t, n) in [
            ("R$ 1.234,56", 123_456),
            ("1234.56", 123_456),
            ("1.234", 123_400),
            ("80", 8000),
            ("80,5", 8050),
            ("1,234.50", 123_450),
        ] {
            assert_eq!(reais(t), Some(n), "{t}");
        }
        assert!(["", "-10", "dez", "1.2345", "R$"].iter().all(|t| reais(t).is_none()));
    }

    #[test]
    fn linha_torta_entra_com_aviso_e_sem_nome_nao_entra() {
        let campos: Vec<Option<&Coluna>> = ["nome", "cpf", "telefone", "sexo", "convenio", "cep"]
            .iter()
            .map(|id| PACIENTES.iter().find(|c| c.campo.id == *id))
            .collect();
        let l = |v: [&str; 6]| entende("pacientes", &campos, &v.map(str::to_owned));
        let a = l(["Ana Souza", "191", "(11) 90000-0000 / 3333", "F", "Particular", "1310100"]);
        assert!(a.erro.is_none() && a.avisos.len() == 1, "{a:?}");
        assert_eq!(
            Value::Object(a.dados),
            json!({ "nome": "Ana Souza", "telefone": "(11) 90000-0000", "sexo": "feminino", "cep": "01310100" })
        );
        assert_eq!(l(["Ana Souza", "529982247-25", "", "", "", ""]).dados["cpf"], "52998224725");
        assert_eq!(l(["", "52998224725", "", "", "", ""]).erro.unwrap(), "Falta nome.");
        assert_eq!(com_zeros("0191", 11, 2), "0191");
        assert_eq!(com_zeros("1234567890", 11, 2), "01234567890");
    }
}
