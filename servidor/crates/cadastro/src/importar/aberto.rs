//! O que do outro sistema a recepção pode ler. Todo texto livre nasce fechado, só para quem vê prontuário. Abre o que a
//! coluna e o valor provam, os dois, ser de cadastro: a coluna fala só de um assunto do balcão, e o valor tem a forma
//! fechada daquele assunto. O que não se prova fica fechado, mesmo que pareça inofensivo.
//!
//! As listas de gente, bairro e profissão provam forma, e não que um texto é inocente. `fecha` só fecha a mais: nada abre
//! por faltar nela. As palavras de saúde pedem leitura de profissional.

use std::{collections::HashSet, sync::LazyLock};

use super::{
    entende::{dia_e_hora, hora, limpo, numeros, reais},
    saude::{fala_de_saude, talvez_alergia},
};
use nucleo::registros::uf_certa;

/// O assunto de uma coluna do balcão.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Assunto {
    Fone,
    Email,
    Dia,
    /// CPF, RG, CNS, CEP: só números.
    Documento,
    /// Pasta, código, matrícula.
    Codigo,
    Carteirinha,
    Uf,
    Sexo,
    Cidade,
    Bairro,
    Rua,
    Numero,
    Complemento,
    Gente,
    Parentesco,
    Profissao,
    Conheceu,
    Convenio,
    EstadoCivil,
    Sala,
    Servico,
    Dinheiro,
    Hora,
}
use Assunto as A;

/// O que a linha e a casa dizem em volta do valor.
#[derive(Debug, Default, Clone, Copy)]
pub struct Volta<'a> {
    /// Valores que se repetem na coluna: nome de bairro e de convênio se repete, história de alguém não.
    pub repetidos: &'a [String],
    /// Os convênios que a clínica já tem.
    pub convenios: &'a [String],
    /// O nome de quem é a linha: o responsável costuma ter o mesmo sobrenome.
    pub dono: &'a str,
    /// A linha tem rua e cidade, ou CEP, certos.
    pub endereco: bool,
}

fn conjunto(t: &'static str) -> HashSet<&'static str> {
    t.split_whitespace().collect()
}

const LIGA: &[&str] = &["de", "do", "da", "dos", "das", "e", "o", "a", "os", "as"];
/// Palavra que aparece em qualquer coluna e não diz o assunto.
const SOBRA: &[&str] = &[
    "em",
    "linha",
    "paciente",
    "cliente",
    "pessoa",
    "titular",
    "no",
    "n",
    "num",
    "nr",
    "numero",
    "1",
    "2",
    "3",
    "4",
    "principal",
    "outro",
    "outra",
    "completo",
    "completa",
];

/// Assunto, palavras que bastam para ele, e as que só acompanham.
type Regra = (Assunto, &'static [&'static str], &'static [&'static str]);
const COLUNAS: &[Regra] = &[
    (
        A::Fone,
        &[
            "telefone",
            "telefones",
            "tel",
            "fone",
            "fones",
            "celular",
            "celulares",
            "cel",
            "whatsapp",
            "whats",
            "zap",
            "phone",
            "mobile",
            "ddd",
        ],
        &[
            "recado",
            "recados",
            "residencial",
            "res",
            "comercial",
            "com",
            "trabalho",
            "casa",
            "fixo",
            "movel",
            "contato",
            "emergencia",
            "responsavel",
            "mae",
            "pai",
            "para",
        ],
    ),
    (A::Email, &["email", "emails", "mail"], &["pessoal", "contato", "responsavel"]),
    (
        A::Dia,
        &[
            "data",
            "dt",
            "ultima",
            "ult",
            "primeira",
            "nascimento",
            "nasc",
            "aniversario",
            "validade",
            "retorno",
        ],
        &[
            "consulta",
            "visita",
            "atendimento",
            "cadastro",
            "inclusao",
            "retorno",
            "carteirinha",
            "carteira",
            "convenio",
            "plano",
            "nascto",
            "em",
        ],
    ),
    (
        A::Documento,
        &["cpf", "rg", "cns", "cep", "cnh", "cnpj", "identidade", "pis", "nis", "passaporte"],
        &["responsavel", "mae", "pai", "sus", "cartao", "endereco", "c", "p", "f", "que", "tambem"],
    ),
    (
        A::Codigo,
        &["pasta", "codigo", "cod", "id", "matricula", "registro", "prontuario"],
        &["antigo", "ficha", "sistema"],
    ),
    (
        A::Carteirinha,
        &["carteirinha", "carteira", "cartao", "beneficiario"],
        &["convenio", "plano", "matricula", "saude", "codigo"],
    ),
    (A::Uf, &["uf", "estado"], &["endereco"]),
    (A::Sexo, &["sexo", "genero"], &["registro"]),
    (A::Cidade, &["cidade", "municipio", "naturalidade"], &["endereco", "nascimento", "uf"]),
    (A::Bairro, &["bairro"], &["endereco"]),
    (A::Rua, &["rua", "endereco", "logradouro"], &["residencial"]),
    (A::Complemento, &["complemento", "compl"], &["endereco"]),
    (
        A::Gente,
        &[
            "responsavel",
            "resp",
            "mae",
            "pai",
            "conjuge",
            "esposa",
            "esposo",
            "marido",
            "filiacao",
            "emergencia",
            "contato",
            "contatos",
            "nome",
        ],
        &["social", "legal", "financeiro", "para"],
    ),
    (A::Parentesco, &["parentesco", "grau"], &["responsavel"]),
    (A::Profissao, &["profissao", "ocupacao"], &[]),
    (
        A::Conheceu,
        &["conheceu", "origem", "indicacao", "indicado", "indicada", "indicou"],
        &["como", "nos", "por", "quem", "clinica", "cadastro"],
    ),
    (A::Convenio, &["convenio", "conv", "plano", "operadora", "seguradora"], &["saude", "nome", "medico"]),
    (A::EstadoCivil, &["civil"], &["estado"]),
    (A::Sala, &["sala", "consultorio"], &[]),
    (A::Hora, &["hora", "horario"], &["inicio", "consulta"]),
];

/// De que assunto do balcão esta coluna fala, e só dele. `None`: fechada.
pub fn assunto_da_coluna(nome: &str) -> Option<Assunto> {
    let l = limpo(nome).replace("e mail", "email");
    let p: Vec<&str> = l.split(' ').filter(|p| !p.is_empty()).collect();
    // "Nº" sozinho conta as linhas do arquivo.
    if matches!(p.as_slice(), ["n" | "no" | "num" | "nr" | "numero"]) {
        return Some(A::Numero);
    }
    COLUNAS
        .iter()
        .find(|(_, basta, vai)| {
            p.iter().any(|p| basta.contains(p))
                && p.iter()
                    .all(|p| basta.contains(p) || vai.contains(p) || LIGA.contains(p) || SOBRA.contains(p))
        })
        .map(|r| r.0)
}

/// O assunto de um campo que a coluna virou. `None` é texto livre.
pub fn assunto_do_campo(campo: &str) -> Option<Assunto> {
    Some(match campo {
        "telefone" | "emergencia_telefone" | "responsavel_telefone" => A::Fone,
        "ddd" | "duracao" => A::Codigo,
        "email" => A::Email,
        "nascimento" | "convenio_validade" | "dia" | "vence" | "pago_em" => A::Dia,
        "cpf" | "responsavel_cpf" | "cep" => A::Documento,
        "codigo" => A::Codigo,
        "carteirinha" => A::Carteirinha,
        "uf" => A::Uf,
        "sexo" => A::Sexo,
        "cidade" => A::Cidade,
        "bairro" => A::Bairro,
        "rua" => A::Rua,
        "numero" => A::Numero,
        "complemento" => A::Complemento,
        "nome" | "nome_social" | "sobrenome" | "paciente" | "profissional" | "mae" | "responsavel_nome"
        | "emergencia_nome" | "autor" => A::Gente,
        "responsavel_parentesco" => A::Parentesco,
        "conheceu" => A::Conheceu,
        "convenio" => A::Convenio,
        "tipo" => A::Servico,
        "valor" | "valor_pago" | "preco" => A::Dinheiro,
        "hora" => A::Hora,
        _ => return None,
    })
}

/// A recepção lê este valor desta coluna?
pub fn aberto(coluna: &str, v: &str) -> bool {
    assunto_da_coluna(coluna).is_some_and(|a| tem_a_forma(a, v, &Volta::default()))
}

/// A coluna que alguém disse ser do cadastro abre o que tem a forma fechada de algum dado de balcão. A frase continua fechada,
/// porque quem respondeu pode não ter lido todas as linhas.
pub fn do_cadastro(coluna: &str, v: &str) -> bool {
    const DO_BALCAO: &[Assunto] = &[
        A::Fone,
        A::Email,
        A::Dia,
        A::Documento,
        A::Codigo,
        A::Uf,
        A::Cidade,
        A::Bairro,
        A::Rua,
        A::Gente,
        A::Parentesco,
        A::Profissao,
        A::Conheceu,
        A::Convenio,
        A::EstadoCivil,
        A::Sala,
        A::Dinheiro,
        A::Hora,
    ];
    !fecha(coluna) && !fecha(v) && DO_BALCAO.iter().any(|a| tem_a_forma(*a, v, &Volta::default()))
}

/// Número de doença da classificação internacional: F20, F20.0, E11.9.
fn e_cid(p: &str) -> bool {
    let b = p.as_bytes();
    (3..=5).contains(&b.len())
        && b[0].is_ascii_alphabetic()
        && b[1..].iter().filter(|x| x.is_ascii_digit()).count()
            == b[1..].iter().filter(|x| **x != b'.').count()
        && b[1].is_ascii_digit()
        && b[2].is_ascii_digit()
        && b[1..].iter().filter(|x| x.is_ascii_digit()).count() <= 3
}
pub fn tem_cid(v: &str) -> bool {
    let p: Vec<&str> = v.split_whitespace().collect();
    // "F 20", com espaço, é a mesma doença.
    if p.windows(2).any(|d| d[0].len() == 1 && e_cid(&d.concat())) {
        return true;
    }
    v.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.')).any(|p| e_cid(p.trim_matches('.')))
}

/// Dois números juntos, como a pressão: 12x8, 120/80.
fn e_medida(p: &str) -> bool {
    p.split_once(['x', 'X', '/']).is_some_and(|(a, b)| {
        [a, b].iter().all(|n| (1..=3).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
            && a.len() + b.len() > 2
    })
}

/// Fecha a mais: doença, remédio, gíria de consultório e palavra que conta um caso. Serve para apertar uma forma e para
/// segurar uma célula da coluna que alguém escolheu como recado. Nunca serve para abrir.
pub fn fecha(v: &str) -> bool {
    const COMECO: &[&str] = &[
        "esquizo",
        "bipola",
        "psico",
        "psiq",
        "surto",
        "surta",
        "panico",
        "suicid",
        "matar",
        "sorolog",
        "soropos",
        "sifil",
        "abort",
        "herpes",
        "hpv",
        "gonorr",
        "clamid",
        "lupus",
        "escleros",
        "leucem",
        "linfom",
        "metast",
        "crack",
        "cocain",
        "maconh",
        "heroin",
        "viciad",
        "dependen",
        "usuari",
        "rivotril",
        "clonaz",
        "diazep",
        "fluox",
        "sertral",
        "ritalin",
        "venvans",
        "litio",
        "quetiap",
        "risper",
        "losart",
        "metform",
        "puran",
        "endometri",
        "bulim",
        "anorex",
        "abus",
        "vitima",
        "violen",
        "estupr",
        "agred",
        "demen",
        "dialis",
        "hemodial",
        "vasectom",
        "laquead",
        "menopaus",
        "menstru",
        "zumbid",
        "insoni",
        "labirint",
        "vertig",
        "toxico",
        "internad",
        "internac",
        "internou",
        "incontin",
        "impoten",
        "erecao",
        "infert",
        "fertiliz",
        "estom",
        "bariatr",
        "protese",
        "amput",
        "paralis",
        "parapleg",
        "tetrapleg",
        "deficien",
        "down",
        "sindrom",
        "transtorn",
        "disturb",
        "neuro",
        "onco",
        "nodul",
        "cisto",
        "mioma",
        "pedra",
        "calcul",
        "ulcer",
        "gastrit",
        "refluxo",
        "hernia",
        "trombo",
        "varic",
        "anemi",
        "hemat",
        "lepr",
        "hansen",
        "covid",
        "dengue",
        "malaria",
        "chagas",
        "pneumo",
        "enfise",
        "dpoc",
        "tosse",
        "gripe",
        "virose",
        "infecc",
        "inflam",
        "fratur",
        "lesao",
        "lesio",
        "acident",
        "trauma",
        "coagul",
        "glicem",
        "glicos",
        "trigli",
        "tratament",
        "terapia",
        "medica",
        "remedi",
        "comprimid",
        "injec",
        "vacin",
        "exame",
        "biops",
        "ultrass",
        "tomogr",
        "ressonan",
        "crise",
        "chor",
        "trist",
        "nervos",
        "irritad",
        "agressiv",
        "bebe",
        "bebid",
        "bebendo",
        "alcool",
        "etilis",
        "fuman",
        "tabag",
        "gest",
        "gravid",
        "parto",
        "cesar",
        "obes",
        "anabol",
        "botox",
        "silicon",
        "prenhe",
        "morre",
        "morte",
        "falec",
        "terminal",
        "paliat",
        "luto",
        "separou",
        "traiu",
        "trai",
        "presidi",
        "preso",
    ];
    const INTEIRA: &[&str] = &[
        "toc", "tea", "tod", "tept", "tag", "avc", "ave", "hiv", "ist", "dst", "uti", "sop", "itu", "dum",
        "has", "dm", "dor", "dores", "mal", "ruim", "pinel", "doido", "doida", "louco", "louca", "maluco",
        "maluca", "zureta", "noia", "noiado", "chapado", "pirado", "pirada", "positivo", "reagente", "trans",
        "travesti", "sonda", "bolsa", "fralda", "bb", "mg", "mcg",
    ];
    let l = limpo(v);
    tem_cid(v)
        || v.split_whitespace().any(e_medida)
        || fala_de_saude(&l)
        || !talvez_alergia("", v).is_empty()
        || l.split(' ').any(|p| INTEIRA.contains(&p) || COMECO.iter().any(|c| p.starts_with(c)))
}

/// Palavra de frase: nome de gente e de lugar não tem verbo nem "não".
fn de_frase(p: &str) -> bool {
    const F: &[&str] = &[
        "com", "sem", "nao", "n", "nem", "nunca", "sempre", "tem", "teve", "ta", "tao", "esta", "estava",
        "foi", "ser", "era", "sao", "toma", "tomar", "faz", "fazer", "fez", "fica", "ficar", "quer",
        "precisa", "pode", "usa", "usar", "vai", "vem", "veio", "voltou", "muito", "muita", "pouco", "mais",
        "menos", "depois", "antes", "quando", "porque", "pq", "que", "se", "mas", "dela", "dele", "minha",
        "meu", "ela", "ele", "ja", "so", "bem", "ainda", "desde", "ate", "para", "pra", "por", "contra",
        "sobre", "disse", "acha", "ver", "cuidado", "atencao", "urgente", "evitar", "avisar", "falar",
        "hoje", "ontem", "anos", "meses", "dias", "semana", "mes", "ano", "em", "no", "na", "nos", "nas",
        "ao", "aos", "um", "uma", "nega", "relata", "refere", "apos",
    ];
    F.contains(&p)
        || (p.len() > 4
            && ["ando", "endo", "indo", "ndo"].iter().any(|f| p.ends_with(f))
            && !NOMES.contains(p))
        || (p.len() > 4 && p.ends_with("ou"))
}

fn palavras(l: &str) -> Vec<&str> {
    l.split(' ').filter(|p| !p.is_empty()).collect()
}
fn so_letras_e_espaco(v: &str) -> bool {
    v.chars().any(char::is_alphabetic) && v.chars().all(|c| c.is_alphabetic() || " .'’-".contains(c))
}
fn com_maiuscula(v: &str) -> bool {
    v.split_whitespace()
        .filter(|p| !LIGA.contains(&limpo(p).as_str()))
        .all(|p| p.chars().next().is_some_and(char::is_uppercase))
}

const PARENTES: &[&str] = &[
    "mae",
    "pai",
    "filho",
    "filha",
    "filhos",
    "irmao",
    "irma",
    "esposo",
    "esposa",
    "marido",
    "mulher",
    "conjuge",
    "companheiro",
    "companheira",
    "namorado",
    "namorada",
    "noivo",
    "noiva",
    "avo",
    "tio",
    "tia",
    "sobrinho",
    "sobrinha",
    "primo",
    "prima",
    "neto",
    "neta",
    "sogro",
    "sogra",
    "genro",
    "nora",
    "cunhado",
    "cunhada",
    "padrasto",
    "madrasta",
    "enteado",
    "enteada",
    "amigo",
    "amiga",
    "vizinho",
    "vizinha",
    "cuidador",
    "cuidadora",
    "responsavel",
    "tutor",
    "tutora",
    "padrinho",
    "madrinha",
    "outro",
    "outra",
    "proprio",
    "propria",
    "ele",
    "mesmo",
];

/// Esta célula é o nome de alguém, e não o de uma coluna.
pub fn nome_e_sobrenome(v: &str) -> bool {
    limpo(v).split(' ').filter(|p| p.len() > 2).count() >= 2 && e_gente(v, "")
}

/// Uma palavra só basta, desde que seja nome: numa lista há quem só tenha o primeiro.
pub fn parece_gente(v: &str) -> bool {
    e_gente(&so_o_nome(v).0, "")
}

/// Mais de uma pessoa na mesma célula: "João, Maria e Pedro Tavares", "Otto Reis / Ana Reis". "Costa e Silva" é sobrenome.
pub fn mais_de_um(v: &str) -> bool {
    let primeira = |t: &str| limpo(t).split(' ').next().unwrap_or("").to_owned();
    let e_nome = |t: &str| {
        let p = primeira(t);
        NOMES.contains(p.as_str()) && !SOBRENOMES.contains(p.as_str())
            || PARENTES.contains(&p.as_str()) && limpo(t).contains(' ')
    };
    let partes: Vec<&str> =
        v.split(['/', '&', '+', ';', '\n']).map(str::trim).filter(|p| !p.is_empty()).collect();
    if partes.len() > 1 && partes.iter().all(|p| e_nome(p)) {
        return true;
    }
    partes.iter().any(|p| {
        let juntos = p.to_lowercase();
        juntos.match_indices(" e ").any(|(i, _)| {
            p.is_char_boundary(i) && p.is_char_boundary(i + 3) && e_nome(&p[i + 3..]) && e_nome(p)
        })
    })
}

/// Nome de gente: começa por um nome conhecido, ou divide sobrenome com o dono da linha, e o resto tem cara de nome.
fn e_gente(v: &str, dono: &str) -> bool {
    let sem_titulo = super::trabalho::sem_titulo(v);
    let l = limpo(v);
    if !so_letras_e_espaco(v) || fecha_nome(&l) {
        return false;
    }
    let dono = limpo(dono);
    let do_dono: Vec<&str> = palavras(&dono).into_iter().skip(1).filter(|p| p.len() > 2).collect();
    let p: Vec<&str> = palavras(&sem_titulo).into_iter().filter(|p| !LIGA.contains(p)).collect();
    if p.is_empty() || p.len() > 8 || p.iter().any(|p| de_frase(p) && !SOBRENOMES.contains(p)) {
        return false;
    }
    let sobrenome = |x: &str| SOBRENOMES.contains(x) || do_dono.contains(&x);
    let conhece = |x: &str| NOMES.contains(x) || sobrenome(x) || x.len() == 1;
    let estranhas = p.iter().filter(|x| !conhece(x)).count();
    let comeca = NOMES.contains(p[0]);
    match (p.len(), estranhas) {
        (1, n) => n == 0 && comeca,
        (_, 0) => comeca || p[1..].iter().any(|x| sobrenome(x)),
        (_, 1) => comeca && com_maiuscula(v) || p[1..].iter().any(|x| sobrenome(x)),
        (n, 2) => n > 2 && com_maiuscula(v) && comeca && p[1..].iter().any(|x| sobrenome(x)),
        _ => false,
    }
}
/// Num nome só fecha palavra de doença inteira: há sobrenome que começa igual a muita coisa.
fn fecha_nome(l: &str) -> bool {
    let so_dor = l.contains("das dores") || l.contains("da dores");
    palavras(l)
        .iter()
        .any(|p| !NOMES.contains(p) && !SOBRENOMES.contains(p) && fecha(p) && !(so_dor && *p == "dores"))
}

/// Telefone, com o parente ou o nome de quem atende ao lado. Devolve o que sobra de letras e quantos números há.
fn fones(v: &str) -> (usize, String) {
    let (mut quantos, mut letras, mut corre) = (0usize, String::new(), String::new());
    let mut fecha_corrida = |corre: &mut String, letras: &mut String| {
        if (8..=13).contains(&numeros(corre).len()) {
            quantos += 1;
        } else if corre.chars().any(|c| c.is_ascii_digit()) {
            letras.push_str(&format!(" #{} ", corre.trim()));
        }
        if !corre.is_empty() {
            letras.push(' ');
        }
        corre.clear();
    };
    for c in v.chars() {
        if c.is_ascii_digit() || " ()+-.".contains(c) {
            corre.push(c);
        } else {
            fecha_corrida(&mut corre, &mut letras);
            letras.push(c);
        }
    }
    fecha_corrida(&mut corre, &mut letras);
    (quantos, letras)
}
fn forma_de_fone(v: &str, dono: &str, sem_numero: bool) -> bool {
    const DE_FONE: &[&str] = &[
        "cel",
        "celular",
        "tel",
        "telefone",
        "fone",
        "fixo",
        "res",
        "residencial",
        "casa",
        "trabalho",
        "trab",
        "comercial",
        "whats",
        "whatsapp",
        "zap",
        "recado",
        "recados",
        "ramal",
        "ou",
        "oi",
        "tim",
        "vivo",
        "claro",
    ];
    let (quantos, letras) = fones(v);
    if quantos == 0 && !sem_numero || quantos > 4 || letras.contains('#') {
        return false;
    }
    letras.split(['/', ';', ',', '|', ':', '(', ')', '\n']).all(|pedaco| {
        let l = limpo(pedaco);
        let resta: Vec<&str> = palavras(&l)
            .into_iter()
            .filter(|p| !PARENTES.contains(p) && !DE_FONE.contains(p) && !LIGA.contains(p))
            .collect();
        resta.is_empty() || {
            let nome: Vec<&str> = pedaco
                .split_whitespace()
                .filter(|p| {
                    let p = limpo(p);
                    !PARENTES.contains(&p.as_str()) && !DE_FONE.contains(&p.as_str())
                })
                .collect();
            e_gente(nome.join(" ").trim_matches(|c: char| !c.is_alphabetic()), dono)
        }
    })
}

/// Só o telefone de dentro de um texto.
pub fn so_o_fone(v: &str) -> Option<String> {
    let mut corre = String::new();
    for c in v.chars().chain(['x']) {
        if c.is_ascii_digit() || " ()+-.".contains(c) {
            corre.push(c);
        } else if (8..=13).contains(&numeros(&corre).len()) {
            break;
        } else {
            corre.clear();
        }
    }
    let t = corre.trim().trim_end_matches(['-', '.', '(', '+']).trim();
    (8..=13).contains(&numeros(t).len()).then(|| t.to_owned())
}

fn cidade(v: &str) -> bool {
    let l = limpo(v);
    let sem_uf = l.rsplit_once(' ').filter(|(_, u)| uf_certa(&u.to_uppercase())).map(|x| x.0);
    MUNICIPIOS.contains(&l) || sem_uf.is_some_and(|c| MUNICIPIOS.contains(c))
}

fn lugar(v: &str, teto: usize) -> bool {
    let l = limpo(v);
    let p = palavras(&l);
    !p.is_empty()
        && p.len() <= teto
        && !fecha(v)
        && !p.iter().any(|p| de_frase(p) && !matches!(*p, "no" | "n"))
}

/// O valor tem a forma deste assunto?
pub fn tem_a_forma(a: Assunto, v: &str, x: &Volta<'_>) -> bool {
    let v = v.trim();
    let l = limpo(v);
    let p = palavras(&l);
    if p.is_empty() {
        return true;
    }
    let digitos = numeros(v).len();
    let letras = v.chars().filter(|c| c.is_alphabetic()).count();
    let so_numero = letras == 0 && digitos > 0 && v.chars().count() <= 40;
    let todas = |l: &[&str]| p.iter().all(|p| l.contains(p) || LIGA.contains(p));
    let repete = |l_: &[String]| l_.iter().any(|r| limpo(r) == l);
    match a {
        A::Fone => forma_de_fone(v, x.dono, false),
        A::Email => v.split(['/', ';', ',', ' ']).filter(|e| !e.is_empty()).all(|e| {
            e.is_ascii()
                && e.split_once('@')
                    .is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.contains('@'))
        }),
        A::Dia => dia_e_hora(v).is_some() || (so_numero && digitos == 8),
        A::Documento => {
            so_numero
                || digitos >= 5
                    && p.iter().all(|p| {
                        p.bytes().all(|b| b.is_ascii_digit())
                            || matches!(*p, "x" | "ssp" | "sesp" | "detran" | "pc" | "sjs" | "mg")
                            || (p.len() == 2 && uf_certa(&p.to_uppercase()))
                            || (p.len() > 2
                                && p[..p.len() - 1].bytes().all(|b| b.is_ascii_digit())
                                && p.ends_with('x'))
                            || (p.len() > 6 && p[2..].bytes().all(|b| b.is_ascii_digit()))
                    })
        }
        A::Codigo => {
            so_numero && v.len() <= 20 && !e_medida(v)
                || !v.contains(' ')
                    && !e_medida(v)
                    && v.len() <= 40
                    && !e_cid(v)
                    && v.chars().all(|c| c.is_ascii_alphanumeric() || "-_/.".contains(c))
                    && (digitos >= 3
                        || v.contains('-') && digitos > 0 && letras <= 4 && digitos + letras >= 4)
        }
        A::Carteirinha => {
            so_numero && digitos >= 3 && !e_medida(v)
                || v.chars().count() <= 40
                    && digitos >= 5
                    && letras <= 6
                    && !tem_cid(v)
                    && !v.split_whitespace().any(e_medida)
                    && v.chars().all(|c| c.is_ascii_alphanumeric() || " .-/".contains(c))
                    && p.iter().all(|p| p.bytes().filter(u8::is_ascii_alphabetic).count() <= 4)
        }
        A::Uf => uf_certa(&v.to_uppercase()) || ESTADOS.contains(&l.as_str()),
        A::Sexo => todas(&["f", "m", "fem", "masc", "feminino", "masculino", "mulher", "homem", "intersexo"]),
        A::Cidade => cidade(v),
        A::Bairro => {
            let comeca = BAIRRO.contains(&p[0]) && p.len() > 1
                || matches!(l.as_str(), "centro" | "zona rural" | "area rural");
            lugar(v, 6)
                && digitos <= 4
                && (comeca
                    || cidade(v)
                    || repete(x.repetidos)
                    || (x.endereco && p.len() <= 4 && com_maiuscula(v)))
        }
        A::Rua => {
            lugar(v, 16)
                && v.chars().count() <= 160
                && (RUA.contains(&p[0]) && p.len() > 1 || (x.endereco && digitos > 0 && com_maiuscula(v)))
        }
        A::Numero => {
            so_numero && v.len() <= 20 && !e_medida(v)
                || matches!(l.as_str(), "s n" | "sn" | "sem numero" | "s no" | "sem n")
                || v.len() <= 10 && digitos > 0 && letras <= 2 && !tem_cid(v) && !e_medida(v)
                || !fecha(v) && todas_de(&p, COMPLEMENTO)
        }
        A::Complemento => {
            lugar(v, 8)
                && (so_numero && digitos <= 5
                    || (letras == 1
                        && digitos > 0
                        && v.len() <= 6
                        && v.starts_with(|c: char| c.is_ascii_digit()))
                    || todas_de(&p, COMPLEMENTO)
                    || (COMPLEMENTO.contains(&p[0]) && p.len() <= 7 && com_maiuscula_ou_numero(v)))
        }
        A::Gente => e_gente(v, x.dono) || forma_de_fone(v, x.dono, true),
        A::Parentesco => todas(PARENTES),
        A::Profissao => {
            let sem_enfeite = |p: &&str| !LIGA.contains(p) && !matches!(*p, "em" | "na" | "no");
            let uteis: Vec<&str> = p.iter().copied().filter(sem_enfeite).collect();
            uteis.len() <= 5
                && uteis.iter().any(|p| PROFISSOES.contains(p))
                && uteis.iter().all(|p| PROFISSOES.contains(p) || PROFISSAO_DE.contains(p))
        }
        A::Conheceu => {
            let de_quem = v
                .split_whitespace()
                .filter(|p| {
                    let p = limpo(p);
                    !COMO_VEIO.contains(&p.as_str()) && !PARENTES.contains(&p.as_str())
                })
                .collect::<Vec<_>>()
                .join(" ");
            let de_quem = de_quem.trim_matches(|c: char| !c.is_alphabetic());
            p.iter().all(|p| COMO_VEIO.contains(p) || PARENTES.contains(p) || LIGA.contains(p))
                || p.len() <= 9 && !de_quem.is_empty() && e_gente(de_quem, "")
        }
        A::Convenio => {
            matches!(l.as_str(), "particular" | "nenhum" | "sem convenio" | "nao tem" | "nao" | "sus")
                || !fecha(v)
                    && v.chars().count() <= 80
                    && (repete(x.convenios)
                        || p.len() <= 6 && repete(x.repetidos)
                        || p.len() <= 6
                            && p.iter().any(|p| OPERADORAS.contains(p))
                            && p.iter().all(|p| {
                                OPERADORAS.contains(p)
                                    || PLANO_DE.contains(p)
                                    || LIGA.contains(p)
                                    || p.bytes().all(|b| b.is_ascii_digit())
                            }))
        }
        A::EstadoCivil => todas(&[
            "solteiro",
            "solteira",
            "casado",
            "casada",
            "divorciado",
            "divorciada",
            "separado",
            "separada",
            "viuvo",
            "viuva",
            "uniao",
            "estavel",
            "s",
            "c",
            "d",
            "v",
        ]),
        A::Sala => {
            v.chars().count() <= 20
                && !fecha(v)
                && todas_de(&p, &["sala", "consultorio", "box", "a", "b", "c", "d"])
        }
        A::Servico => {
            (!fecha(v) && p.len() <= 8 && repete(x.repetidos))
                || todas_de(
                    &p,
                    &[
                        "consulta",
                        "retorno",
                        "parcela",
                        "parcelas",
                        "mensalidade",
                        "pacote",
                        "sinal",
                        "entrada",
                        "orcamento",
                        "pagamento",
                        "recebimento",
                        "cheque",
                        "cortesia",
                        "isento",
                        "vale",
                        "consultas",
                        "sessoes",
                        "procedimentos",
                        "primeira",
                        "1a",
                        "avaliacao",
                        "sessao",
                        "procedimento",
                        "particular",
                        "convenio",
                        "online",
                        "presencial",
                        "teleconsulta",
                        "encaixe",
                        "rotina",
                        "vez",
                        "domiciliar",
                    ],
                )
        }
        A::Dinheiro => reais(&v.replace(['-', '(', ')'], "")).is_some(),
        A::Hora => hora(v).is_some() || dia_e_hora(v).is_some(),
    }
}

/// Cada palavra é da lista, número ou uma letra solta.
fn todas_de(p: &[&str], l: &[&str]) -> bool {
    p.iter()
        .all(|p| l.contains(p) || LIGA.contains(p) || p.bytes().all(|b| b.is_ascii_digit()) || p.len() == 1)
        && p.iter().any(|p| p.len() > 1 || p.bytes().all(|b| b.is_ascii_digit()))
}
fn com_maiuscula_ou_numero(v: &str) -> bool {
    v.split_whitespace().all(|p| {
        let l = limpo(p);
        LIGA.contains(&l.as_str())
            || COMPLEMENTO.contains(&l.as_str())
            || p.chars().next().is_some_and(|c| c.is_uppercase() || c.is_ascii_digit())
    })
}

/// O nome do arquivo diz que é papel de balcão, e mais nada: "RG frente", "Contrato Ana Souza 2026".
pub fn papel_de_balcao(nome: &str) -> bool {
    const PAPEL: &[&str] = &[
        "rg",
        "cnh",
        "cpf",
        "carteirinha",
        "carteira",
        "comprovante",
        "contrato",
        "autorizacao",
        "boleto",
        "recibo",
    ];
    const VAI: &[&str] = &[
        "frente",
        "verso",
        "residencia",
        "endereco",
        "convenio",
        "plano",
        "identidade",
        "pagamento",
        "assinado",
        "paciente",
        "pag",
        "pagina",
        "copia",
        "scan",
        "digitalizado",
        "novo",
        "antigo",
        "via",
        "pdf",
        "jpg",
        "jpeg",
        "png",
        "webp",
        "sus",
        "pix",
        "saude",
        "img",
    ];
    let l = limpo(nome);
    let p = palavras(&l);
    let resta: Vec<&str> = p
        .iter()
        .copied()
        .filter(|p| {
            !PAPEL.contains(p)
                && !VAI.contains(p)
                && !LIGA.contains(p)
                && !p.bytes().all(|b| b.is_ascii_digit())
        })
        .collect();
    p.iter().any(|p| PAPEL.contains(p))
        && !tem_cid(nome)
        && (resta.is_empty() || e_gente(&resta.join(" "), ""))
}

/// O nome sem o que escreveram ao lado dele: "Ana Souza (bipolar)" é Ana Souza. O segundo diz se algo saiu.
pub fn so_o_nome(v: &str) -> (String, bool) {
    let inteiro = v.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut fim = inteiro.len();
    for corte in ["(", "[", "{", " - ", " \u{2013} ", " \u{2014} ", "/", ";", ":", "*", "#", "|", "=", "!"] {
        fim = inteiro.find(corte).filter(|i| *i > 0).map_or(fim, |i| fim.min(i));
    }
    // "Souza, Ana" é um nome ao contrário. "Ana Souza, diabética" não é.
    if let Some(i) = inteiro[..fim].find(',').filter(|i| inteiro[..*i].trim().contains(' ')) {
        fim = i;
    }
    let antes = inteiro[..fim].trim();
    let mut n = 0;
    let fica: Vec<&str> = antes
        .split(' ')
        .take_while(|p| {
            n += 1;
            let l = limpo(p);
            n <= 1 || NOMES.contains(l.as_str()) || SOBRENOMES.contains(l.as_str()) || !doenca_ao_lado(p)
        })
        .collect();
    let nome = fica.join(" ").trim_end_matches([',', '.', '-']).trim().to_owned();
    if nome.chars().filter(|c| c.is_alphabetic()).count() < 2 {
        return (inteiro, false);
    }
    let mudou = limpo(&nome) != limpo(&inteiro);
    (nome, mudou)
}
/// Depois do primeiro nome, a palavra que já não é sobrenome.
fn doenca_ao_lado(p: &str) -> bool {
    let l = limpo(p);
    tem_cid(p)
        || p.chars().any(|c| c.is_ascii_digit())
        || matches!(
            l.as_str(),
            "hiv"
                | "aids"
                | "bipolar"
                | "autista"
                | "gestante"
                | "gravida"
                | "cid"
                | "tea"
                | "toc"
                | "avc"
                | "dm"
                | "has"
                | "nao"
                | "tem"
                | "toma"
                | "usa"
                | "alergico"
                | "alergica"
                | "alcoolatra"
                | "drogado"
                | "drogada"
                | "obito"
                | "falecido"
                | "falecida"
                | "cadeirante"
                | "surdo"
                | "surda"
                | "cego"
                | "cega"
        )
        || ["diabet", "esquizo", "epilep", "hiperten", "soropos", "depress", "psicot", "cancer", "hepatit"]
            .iter()
            .any(|c| l.starts_with(c))
}

const ESTADOS: &[&str] = &[
    "acre",
    "alagoas",
    "amapa",
    "amazonas",
    "bahia",
    "ceara",
    "distrito federal",
    "espirito santo",
    "goias",
    "maranhao",
    "mato grosso",
    "mato grosso do sul",
    "minas gerais",
    "para",
    "paraiba",
    "parana",
    "pernambuco",
    "piaui",
    "rio de janeiro",
    "rio grande do norte",
    "rio grande do sul",
    "rondonia",
    "roraima",
    "santa catarina",
    "sao paulo",
    "sergipe",
    "tocantins",
];
const BAIRRO: &[&str] = &[
    "jardim",
    "jd",
    "vila",
    "vl",
    "parque",
    "pq",
    "conjunto",
    "conj",
    "cj",
    "cidade",
    "residencial",
    "res",
    "setor",
    "st",
    "bairro",
    "centro",
    "santa",
    "santo",
    "sao",
    "sta",
    "sto",
    "nossa",
    "alto",
    "barra",
    "praia",
    "loteamento",
    "nucleo",
    "distrito",
    "zona",
    "morada",
    "recanto",
    "chacara",
    "chacaras",
    "sitio",
    "condominio",
    "cond",
    "campo",
    "lago",
    "ilha",
    "ponta",
    "morro",
    "monte",
    "porto",
    "jardins",
    "colonia",
    "comunidade",
    "povoado",
    "fazenda",
    "asa",
    "super",
    "superquadra",
    "quadra",
    "dom",
    "presidente",
    "coronel",
];
const RUA: &[&str] = &[
    "rua",
    "r",
    "av",
    "avenida",
    "travessa",
    "tv",
    "trav",
    "alameda",
    "al",
    "rod",
    "rodovia",
    "estrada",
    "beco",
    "praca",
    "pc",
    "pca",
    "passagem",
    "psg",
    "quadra",
    "qd",
    "qi",
    "ql",
    "qe",
    "qnd",
    "qnm",
    "sqn",
    "sqs",
    "shis",
    "shin",
    "largo",
    "ladeira",
    "vila",
    "conjunto",
    "conj",
    "cj",
    "sitio",
    "fazenda",
    "ramal",
    "br",
    "km",
    "viela",
    "condominio",
    "cond",
    "residencial",
    "servidao",
    "vicinal",
    "parque",
    "calcada",
    "boulevard",
    "setor",
    "chacara",
    "estr",
];
const COMPLEMENTO: &[&str] = &[
    "apto",
    "apt",
    "ap",
    "apartamento",
    "bloco",
    "bl",
    "casa",
    "cs",
    "fundos",
    "fundo",
    "frente",
    "sala",
    "andar",
    "torre",
    "quadra",
    "qd",
    "lote",
    "lt",
    "cond",
    "condominio",
    "edificio",
    "ed",
    "sobrado",
    "km",
    "conjunto",
    "conj",
    "cj",
    "loja",
    "terreo",
    "cobertura",
    "cob",
    "altos",
    "baixos",
    "esquina",
    "proximo",
    "prox",
    "ao",
    "residencial",
    "res",
    "galpao",
    "chacara",
    "sitio",
    "numero",
    "no",
    "superior",
    "inferior",
    "lado",
    "portao",
    "subsolo",
];
const COMO_VEIO: &[&str] = &[
    "instagram",
    "insta",
    "facebook",
    "face",
    "google",
    "site",
    "internet",
    "indicacao",
    "indicado",
    "indicada",
    "indicou",
    "familiar",
    "familia",
    "parente",
    "parentes",
    "amigos",
    "paciente",
    "pacientes",
    "convenio",
    "plano",
    "placa",
    "fachada",
    "radio",
    "tv",
    "televisao",
    "jornal",
    "revista",
    "panfleto",
    "outdoor",
    "whatsapp",
    "tiktok",
    "youtube",
    "doctoralia",
    "boavista",
    "rede",
    "redes",
    "sociais",
    "social",
    "anuncio",
    "propaganda",
    "boca",
    "passou",
    "frente",
    "mora",
    "perto",
    "medico",
    "medica",
    "dentista",
    "colega",
    "outro",
    "outros",
    "por",
    "pelo",
    "pela",
    "em",
    "no",
    "na",
    "ja",
    "antigo",
    "antiga",
    "cliente",
    "clientes",
    "evento",
    "maps",
    "busca",
    "pesquisa",
    "dr",
    "dra",
    "email",
    "sms",
    "folder",
    "lista",
    "aplicativo",
    "app",
    "online",
    "linkedin",
    "telefone",
];
const OPERADORAS: &[&str] = &[
    "unimed",
    "bradesco",
    "sulamerica",
    "amil",
    "hapvida",
    "notredame",
    "intermedica",
    "gndi",
    "porto",
    "cassi",
    "geap",
    "caixa",
    "postal",
    "postalis",
    "golden",
    "cross",
    "assefaz",
    "prevent",
    "senior",
    "allianz",
    "omint",
    "medservice",
    "careplus",
    "care",
    "fusex",
    "ipasgo",
    "ipsemg",
    "iamspe",
    "samel",
    "petrobras",
    "petrobas",
    "ams",
    "cabesp",
    "economus",
    "mediservice",
    "sompo",
    "capesesp",
    "affego",
    "casembrapa",
    "correios",
    "plan",
    "assim",
    "odontoprev",
    "interodonto",
    "metlife",
    "uniodonto",
    "trasmontano",
    "ameplan",
    "promed",
    "vitallis",
    "desban",
    "planserv",
    "camed",
    "ipe",
    "ipergs",
    "sus",
    "particular",
    "samaritano",
    "biovida",
    "blue",
    "transmontano",
    "fachesf",
    "fiosaude",
    "proasa",
    "saude",
    "aeronautica",
    "marinha",
    "exercito",
];
const PLANO_DE: &[&str] = &[
    "sul",
    "america",
    "seguro",
    "seguros",
    "seguradora",
    "nacional",
    "flex",
    "top",
    "plus",
    "basico",
    "executivo",
    "enfermaria",
    "apartamento",
    "manaus",
    "rio",
    "sp",
    "rj",
    "bh",
    "belem",
    "fortaleza",
    "recife",
    "salvador",
    "norte",
    "nordeste",
    "central",
    "brasil",
    "dental",
    "odonto",
    "empresarial",
    "individual",
    "regional",
    "estadual",
    "one",
    "lincx",
    "ouro",
    "prata",
    "bronze",
    "diamante",
    "convenio",
    "plano",
    "blue",
    "400",
    "med",
    "life",
];

static MUNICIPIOS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    // A lista do IBGE, a mesma que vai para o banco.
    include_str!("../../../../../banco/migracoes/0041_municipios.sql")
        .split(['\'', ';'])
        .filter_map(|x| {
            x.split_once(' ').filter(|(n, _)| n.len() == 5 && n.bytes().all(|b| b.is_ascii_digit()))
        })
        .map(|(_, nome)| limpo(nome))
        .filter(|n| !n.is_empty())
        .collect()
});

static PROFISSOES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    conjunto(
        "professor professora advogado advogada medico medica enfermeiro enfermeira dentista engenheiro engenheira
        arquiteto arquiteta contador contadora administrador administradora vendedor vendedora comerciante comerciario
        comerciaria motorista motoboy taxista caminhoneiro caminhoneira pedreiro pintor pintora eletricista encanador
        marceneiro carpinteiro serralheiro soldador mecanico mecanica cozinheiro cozinheira padeiro padeira confeiteiro
        confeiteira garcom garconete atendente recepcionista secretario secretaria auxiliar assistente analista tecnico
        tecnica gerente diretor diretora coordenador coordenadora supervisor supervisora estagiario estagiaria estudante
        aposentado aposentada pensionista autonomo autonoma empresario empresaria empreendedor empreendedora lar
        domestica diarista faxineiro faxineira baba porteiro porteira vigilante vigia seguranca policial militar
        bombeiro soldado sargento tenente capitao major coronel bancario bancaria economista jornalista publicitario
        publicitaria designer fotografo fotografa musico musica ator atriz artista artesao artesa costureira costureiro
        cabeleireiro cabeleireira manicure pedicure barbeiro esteticista maquiadora maquiador farmaceutico farmaceutica
        nutricionista fisioterapeuta fonoaudiologo fonoaudiologa psicologo psicologa veterinario veterinaria biologo
        biologa quimico quimica fisico fisica matematico programador programadora desenvolvedor desenvolvedora servidor
        servidora funcionario funcionaria juiz juiza promotor promotora procurador procuradora defensor defensora
        delegado delegada escrivao escriva perito perita corretor corretora agricultor agricultora pescador pescadora
        lavrador lavradora pecuarista agronomo agronoma feirante ambulante operador operadora operario operaria
        metalurgico industriario industriaria zelador zeladora jardineiro jardineira piloto comissario comissaria
        marinheiro pastor padre freira pedagogo pedagoga bibliotecario bibliotecaria historiador geografo sociologo
        desempregado desempregada consultor consultora representante promoter caixa balconista estoquista repositor
        repositora entregador entregadora tradutor tradutora escritor escritora pesquisador pesquisadora cientista
        despachante leiloeiro topografo desenhista gari copeira copeiro lojista socio socia menor"
    )
});
const PROFISSAO_DE: &[&str] = &[
    "civil",
    "publico",
    "publica",
    "federal",
    "estadual",
    "municipal",
    "escolar",
    "escola",
    "administrativo",
    "administrativa",
    "administracao",
    "enfermagem",
    "geral",
    "gerais",
    "servicos",
    "servico",
    "producao",
    "vendas",
    "loja",
    "mecanico",
    "eletrico",
    "eletricista",
    "eletrotecnico",
    "informatica",
    "ti",
    "sistemas",
    "computacao",
    "financeiro",
    "financeira",
    "rh",
    "contabil",
    "marketing",
    "projetos",
    "obras",
    "obra",
    "limpeza",
    "logistica",
    "aplicativo",
    "onibus",
    "taxi",
    "particular",
    "universitario",
    "universitaria",
    "ensino",
    "medio",
    "fundamental",
    "infantil",
    "matematica",
    "portugues",
    "historia",
    "ingles",
    "educacao",
    "maquinas",
    "maquina",
    "imoveis",
    "seguros",
    "rural",
    "industrial",
    "laboratorio",
    "cozinha",
    "executivo",
    "executiva",
    "comercial",
    "tecnico",
    "tecnica",
    "judiciario",
    "tributario",
    "aposentado",
    "aposentada",
    "agronomo",
    "florestal",
    "ambiental",
    "quimico",
    "telemarketing",
    "call",
    "center",
    "bar",
    "restaurante",
];

static NOMES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    conjunto(
        "abel abigail abner abraao adalberto adalgisa adao adelaide adelia adelino adelson ademar ademir adenilson
        adilson admilson adolfo adriana adriane adriano adrielly afonso agatha agenor agnaldo agnes agostinho aguinaldo aida
        ailton airton alan alana alba alberto alcides alcione aldair aldo alessandra alessandro alex alexandra alexandre
        alexia alexsandro alfredo alice alicia aline alisson allan almir aloisio altair aluisio alvaro alzira amadeu amalia
        amanda amaro amelia amilton ana analice ananda anderson andre andrea andreia andressa andrew angela angelica angelina
        angelo anita anna antenor anthony antonia antonieta antonio aparecida aparecido ariadne ariana ariane ariel aristides
        arlete arlindo armando arnaldo arthur artur ary augusta augusto aurea aurelio aurora barbara beatriz belmiro benedita
        benedito benicio benjamin bento berenice bernadete bernardo bernardete bia bianca brenda breno brian bruna bruno bryan
        caio camila camile camilla camilo candida candido carina carla carlos carlota carmelita carmem carmen carol carolina
        caroline cassandra cassia cassiano cassio catarina catia cauã caua cecilia celia celina celio celso cesar charles
        chico cibele cicera cicero cinthia cintia clara clarice clarissa claudia claudineia claudinei claudio claudiomar
        clebe cleber cleide cleiton clelia clementina cleonice cleusa clovis conceicao cosme cremilda cristian cristiana
        cristiane cristiano cristina dafne daiana daiane dalila dalva damiana damiao daniel daniela daniele danilo danielle
        dario darlene davi david dayane debora deise deivid delfina denilson denis denise deolinda derci desiree diana dias
        diego dilma dilson dinah diogo dione dirce dirceu djalma djanira domingos donato dora doralice douglas dulce dylan
        eder edgar edilene edilson edimar edina edir edite edith edivaldo edmar edmilson edmundo edna edson eduarda eduardo
        edvaldo efigenia elaine elcio eleonora elena eli eliana eliane elias eliel eliete elisa elisabete elisabeth elisangela
        eliseu eliza elizabete elizabeth elizete eloa eloisa elsa elton elza elvira emanuel emanuele emanuelly emerson emilia
        emiliano emilio emily enzo erasmo erica erick erico erika ermelinda ernesto esmeralda estela ester esther eugenia
        eugenio eunice eva evaldo evandro evelin evelyn everaldo everton ezequiel fabiana fabiane fabiano fabio fabiola fabricio
        fatima felicia felipe fernanda fernando filipe filomena flavia flavio flor flora florinda francielle francisca
        francisco franklin frederico gabriel gabriela gabriele gabrielly genesio geni genilson genival george georgina geovana
        geraldo geralda gerson getulio geysa gil gilberto gilda gildo gilmar gilson gilvan giovana giovanna giovanni gisele giselle
        gislaine glaucia glaucio glauco gleice gleison gloria graca graziela gregorio greice guilherme guilhermina gustavo haroldo
        heitor helder helen helena helio heloisa henrique hercules herica hilda hilton hugo humberto iago iara iasmin icaro ieda
        igor ilda ilma inacio ines ingrid ione iolanda iracema iracy irene irineu iris irma isa isaac isabel isabela isabella
        isabelle isadora isaias isaque isis ismael israel italo itamar ivan ivana ivanete ivani ivete ivo ivone izabel izabella
        jaciara jacira jackson jacqueline jacques jade jaime jair jairo jamile janaina jandira jane janete janice jaqueline
        jean jeferson jefferson jennifer jeremias jessica jesus jhonatan joabe joana joanna joao joaquim joaquina jocelia joel
        joelma joelson joice jonas jonatan jonatas jonathan jorge jorgina josafa jose josefa josefina joselia joselito josiane
        josias josue josy jovelina joyce juan juca jucelino judite julia juliana juliane juliano julio jupira juraci jurandir
        jussara justina kaio kaique kamila karen karina karine karla karoline katia kauan kaua kauane keila kelly kelvin kenia
        kenzo kevin laercio laila lais lara larissa laura lauro lavinia lazaro lea leandra leandro leda leia leila leo leonardo
        leonel leonor leonora leopoldo leticia levi lia lidia ligia lila lilian liliana liliane lina linda lindalva lindomar
        lisandra livia liz lorena lorenzo lourdes lourenco lourival luan luana luca lucas lucca lucelia lucia luciana luciane
        luciano lucila lucilene lucimar lucinda lucineia lucio lucrecia luis luisa luiz luiza luna luzia lygia madalena magali
        magda magno maicon maira maisa manoel manoela manuel manuela mara marcela marcelo marcia marcio marco marcos margareth
        margarete margarida maria mariana mariane mariangela mariano marielle marilda marilene marilia marilu marina marinalva
        mario marisa maristela marize marlene marli marlon marlucia marta martha martim martin matheus mateus matilde mauricio
        mauro maximiliano maya mayara mayra meire melina melissa mercedes michel michele michelle miguel mikaela mila milena
        milton mirela mirian miriam moacir moises monica monique murilo nadia nadir nair nara natalia natalie natalina natanael
        nathalia nathan nayara neide neila nelci nelson nelma nestor neusa neuza newton nicolas nicole nicolau nilce nilda nilo
        nilson nilton nilza nina nivaldo noemi noemia norberto norma odair odete odilon odilia olavo olga olinda olivia omar
        ondina orlando oscar osmar osvaldo oswaldo otavio otto ottavio pablo paloma pamela patricia patrick paula paulina paulo pedro
        penelope peterson pietra pietro poliana priscila priscilla quiteria rachel rafael rafaela raiane raimunda raimundo raissa
        ramiro ramon raquel raul rayane rebeca regiane regina reginaldo regis reinaldo rejane renan renata renato rhuan ricardo
        rita roberta roberto robson rodolfo rodrigo roger rogeria rogerio romario romeu romulo ronaldo ronan rosa rosalia
        rosalina rosana rosane rosangela rosaria rosario rose roseli rosemary rosemeire rosiane rosilda rosilene rosimeire
        rosinha rubens rui ruth ruy sabrina salete salome salvador samanta samantha samara samira samuel sandra sandro sara
        sarah saulo sebastiana sebastiao selma sergio severina severino sheila sidnei sidney silas silmara silvana silvania
        silveria silverio silvia silvio simao simone sofia solange sonia sophia stefany stella stephanie suelen sueli suely
        susana suzana suzane taina tainara tais talita tamara tamires tania tarcisio tatiana tatiane telma teo teodoro teresa
        tereza teresinha terezinha thais thales thalita thamires theo thiago tiago tomas tomaz ueslei ulisses umberto uriel valdeci
        valdemar valdete valdir valdirene valdomiro valentim valentina valeria valmir valter vanda vanderlei vanderson vanessa
        vania vanusa vera veronica vicente vicentina victor victoria vilma vilmar vinicius violeta virginia vitor vitoria
        vivian viviane wagner waldemar waldir wallace walter wanda wanderley wanessa washington welington wellington wendel
        wesley william willian wilma wilson yago yan yara yasmin yolanda yuri zaira zelia zelma zenaide zilda zoe zuleica
        zulmira caetano inara noemi tainá nico sofia"
    )
});
static SOBRENOMES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    conjunto(
        "silva santos souza sousa oliveira pereira lima carvalho ferreira rodrigues almeida costa gomes martins araujo
        ribeiro alves barbosa rocha dias nunes mendes freitas cardoso teixeira correia correa moreira cavalcante cavalcanti
        vieira monteiro moura machado ramos reis campos castro pinto andrade fernandes lopes marques borges batista nascimento
        melo mello miranda santana guimaraes coelho cunha siqueira sampaio tavares brito bastos farias fonseca pires barros
        medeiros menezes azevedo duarte morais moraes nogueira aguiar xavier macedo neves leite queiroz rezende resende franco
        assis paiva peixoto viana vianna amaral amorim bezerra toledo viveiros sales salles braga camargo figueiredo leal magalhaes
        matos mattos matias motta mota muniz novaes pacheco parente passos pessoa porto prado quintela rangel rego sa saraiva
        serra simoes soares torres trindade valente valenca vargas vasconcelos vaz veloso veiga ventura vidal vilela villela
        bittencourt bueno caldas camara carneiro carmo chaves cordeiro coutinho cruz damasceno domingues dutra esteves evangelista
        falcao fagundes feitosa ferraz ferrari fontes furtado galvao garcia godoy goes goncalves gouveia gusmao jesus junior
        neto filho sobrinho segundo lacerda lemos linhares lira lisboa lobato lobo luz maciel maia malta marinho medina meira
        meireles messias mesquita montenegro moraes negrao nobrega noronha pedrosa penha pimenta pimentel pinheiro portela
        prates proenca rosa sena seixas severo sobral tenorio teles telles uchoa valadares varela vasques verissimo zanetti
        conti rossi russo bianchi romano colombo ricci marino greco bruno gallo conte mancini lombardi moretti barbieri
        schmidt schneider muller mueller weber meyer fischer becker hoffmann klein wagner tanaka yamamoto suzuki sato saito
        nakamura watanabe kobayashi ito kato takahashi kim lee park chen wang zhang haddad khoury nassar salim abreu aragao
        arantes arruda avila bandeira barreto barroso bessa bonfim brandao brandt calixto cabral caldeira campelo candido
        cerqueira cesar conceicao couto crispim custodio delgado dantas esposito espindola fialho flores fraga gama gaspar
        gonzaga guedes guerra henriques holanda jardim lage lins lourenco luna macena madeira mariano mascarenhas mata mendonca
        milanez modesto mourao moutinho nery nobre ornelas pacifico padilha palma palmeira paes pais patricio pedroso pena
        penteado peres perez pontes quadros quaresma rabelo raposo ruas sanches sarmento soeiro sodre souto tavora teodoro
        tinoco valle vale vales vasco vital zampieri falcão veiga prata rocha monte bentes cabral chagas assuncao gurgel aquino
        nóbrega barata batalha salgado salgueiro sardinha benevides botelho brasil alencar alcantara"
    )
});

#[cfg(test)]
mod testes;
