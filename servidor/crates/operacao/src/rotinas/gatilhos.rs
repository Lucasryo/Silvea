//! O que uma rotina pode ser, em listas fechadas: o que aconteceu, até onde ela vai sozinha, os passos com que nasce e
//! as palavras de cada um. A frase sai daqui. Nada disto roda texto escrito por alguém.

use nucleo::{Erro, Resposta, areas};
use serde::{Deserialize, Serialize};

use crate::tipos::exige_texto;

/// Nome que a coluna `acao` guarda nas regras que o relógio cumpre.
pub const ACAO: &str = "rotina";
/// Fim de toda mensagem que convida. A pessoa que escreve não tira.
pub const SAIDA: &str = "Para não receber mais, responda SAIR.";
pub const PASSOS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nivel {
    /// Diz o que faria. Não cria nada.
    Mostra,
    /// Deixa a mensagem escrita, esperando o sim.
    Prepara,
    Sozinha,
}

impl Nivel {
    pub fn nome(self) -> &'static str {
        match self {
            Self::Mostra => "mostra",
            Self::Prepara => "prepara",
            Self::Sozinha => "sozinha",
        }
    }
    pub fn de(t: &str) -> Self {
        match t {
            "sozinha" => Self::Sozinha,
            "prepara" => Self::Prepara,
            _ => Self::Mostra,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fazer {
    /// Para o paciente, ou para o tutor.
    Mensagem,
    /// Para alguém da equipe.
    Tarefa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Para {
    Recepcao,
    /// Quem atende aquele caso. Sem acesso ao sistema, vai para a recepção.
    Quem,
    Financeiro,
    Gerencia,
}

impl Para {
    pub fn cargo(self) -> &'static str {
        match self {
            Self::Recepcao | Self::Quem => "Recepcao",
            Self::Financeiro => "Financeiro",
            Self::Gerencia => "Gerencia",
        }
    }
    fn nome(self) -> &'static str {
        match self {
            Self::Recepcao => "a recepção",
            Self::Quem => "quem atende",
            Self::Financeiro => "o financeiro",
            Self::Gerencia => "a gerência",
        }
    }
}

/// Um passo do caminho. Ou é um dia com hora, `dias` e `hora`, ou é tanto tempo do acontecido, `min`. Negativo é antes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Passo {
    /// O número do passo nesta rotina. Não muda quando a ordem muda: é por ele que se sabe o que já foi feito.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dias: Option<i16>,
    /// Minutos desde a meia-noite, na hora da clínica.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hora: Option<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i32>,
    pub fazer: Fazer,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub para: Option<Para>,
    /// Vazio usa o texto da casa, com as palavras da profissão.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texto: Option<String>,
}

impl Passo {
    pub const fn no_dia(dias: i16, hora: i16, fazer: Fazer, para: Option<Para>) -> Self {
        Self { n: None, dias: Some(dias), hora: Some(hora), min: None, fazer, para, texto: None }
    }
    pub const fn em(min: i32, fazer: Fazer, para: Option<Para>) -> Self {
        Self { n: None, dias: None, hora: None, min: Some(min), fazer, para, texto: None }
    }
    /// Para pôr os passos em ordem sem saber a hora do acontecido: faz de conta que foi ao meio-dia.
    pub fn ordem(&self) -> i32 {
        self.min.unwrap_or_else(|| {
            i32::from(self.dias.unwrap_or(0)) * 1440 + i32::from(self.hora.unwrap_or(720)) - 720
        })
    }
    pub fn quando(&self) -> String {
        if let Some(m) = self.min {
            let lado = if m < 0 { "antes" } else { "depois" };
            return format!("{} {lado}", tempo(m.abs()));
        }
        let (d, h) = (self.dias.unwrap_or(0), relogio(self.hora.unwrap_or(0)));
        match d {
            0 => format!("no mesmo dia, às {h}"),
            -1 => format!("no dia anterior, às {h}"),
            1 => format!("no dia seguinte, às {h}"),
            d if d < 0 => format!("{} dias antes, às {h}", -d),
            d => format!("{d} dias depois, às {h}"),
        }
    }
    pub fn faz(&self, v: &Voz) -> String {
        match (self.fazer, self.para) {
            (Fazer::Mensagem, _) => format!("mensagem para o {}", v.dono),
            (Fazer::Tarefa, p) => format!("tarefa para {}", p.unwrap_or(Para::Recepcao).nome()),
        }
    }
}

pub fn relogio(n: i16) -> String {
    if n % 60 == 0 { format!("{}h", n / 60) } else { format!("{}h{:02}", n / 60, n % 60) }
}

pub fn tempo(n: i32) -> String {
    let q = |n: i32, um: &str, uns: &str| format!("{n} {}", if n == 1 { um } else { uns });
    match n {
        n if n >= 2880 && n % 1440 == 0 => q(n / 1440, "dia", "dias"),
        n if n < 60 => q(n, "minuto", "minutos"),
        n if n % 60 == 0 => q(n / 60, "hora", "horas"),
        n => format!("{} e {}", q(n / 60, "hora", "horas"), q(n % 60, "minuto", "minutos")),
    }
}

/// Como a casa fala: paciente ou tutor, consulta ou sessão.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Voz {
    pub um: &'static str,
    /// Quem recebe a mensagem.
    pub dono: &'static str,
    pub ato: &'static str,
}

impl Voz {
    pub fn da(casa: &[String]) -> Self {
        let l = areas::da_clinica(casa);
        let bicho = l.iter().all(|a| a.palavras.responsavel.is_some());
        let consulta = l.iter().any(|a| matches!(a.id, "medica" | "odonto" | "nutricao" | "veterinaria"));
        Self {
            um: if bicho { "animal" } else { "paciente" },
            dono: if bicho { "tutor" } else { "paciente" },
            ato: if consulta { "consulta" } else { "sessão" },
        }
    }
}

/// Para que lado do acontecido os passos podem ficar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Lado {
    Antes,
    Depois,
    /// Só o tempo corrido desde o acontecido, sem escolher o dia.
    Logo,
    Dois,
}

pub struct Gatilho {
    pub id: &'static str,
    pub nome: &'static str,
    /// Para que serve, em uma linha.
    pub serve: &'static str,
    /// `Quando ...`. `{um}` e `{ato}` trocam por profissão.
    quando: &'static str,
    /// O que encerra o caminho antes do fim.
    pub para_quando: &'static str,
    pub lado: Lado,
    /// Até onde ela pode ir sem ninguém. Dinheiro e saúde esperam sempre o sim.
    pub teto: Nivel,
    pub porque_teto: Option<&'static str>,
    /// Convite, e não aviso: só para quem deu permissão para novidades.
    pub convite: bool,
    /// Fala com a equipe, nunca com o paciente.
    pub de_casa: bool,
    /// O assunto com que a mensagem entra na fila.
    pub assunto: &'static str,
    pub modulo: Option<&'static str>,
    /// Passou deste tanto da hora do passo, já não faz sentido: o servidor que caiu não acorda mandando recado velho.
    pub validade_min: i64,
    /// Como se diz o que voltou, um e muitos. Vazio é que não dá para provar.
    pub voltou: Option<(&'static str, &'static str)>,
    pub passos: &'static [Passo],
    textos: &'static [&'static str],
    /// O que a tarefa diz para a equipe.
    tarefa: &'static str,
}

use Fazer::{Mensagem as M, Tarefa as T};
use Nivel::{Prepara, Sozinha};

const DINHEIRO: Option<&str> = Some("É dinheiro. A Silvea escreve, e alguém da equipe manda.");
const SAUDE: Option<&str> = Some("O preparo é orientação de saúde. Alguém confere antes de sair.");

#[rustfmt::skip]
pub const GATILHOS: &[Gatilho] = &[
    Gatilho {
        id: "r_confirma", nome: "Confirmação em dois toques",
        serve: "Pergunta na véspera, pergunta de novo e, sem resposta, pede para alguém ligar.",
        quando: "o {um} não confirmou a {ato}", para_quando: "a pessoa confirma, desmarca, muda de horário ou responde",
        lado: Lado::Antes, teto: Sozinha, porque_teto: None, convite: false, de_casa: false, assunto: "confirmacao",
        modulo: None, validade_min: 1440, voltou: Some(("confirmou", "confirmaram")),
        passos: &[Passo::no_dia(-1, 960, M, None), Passo::em(-180, M, None), Passo::em(-90, T, Some(Para::Recepcao))],
        textos: &[
            "Olá, {nome}. Aqui é da {clinica}. A {ato}{de} com {quem} é {dia}, às {hora}. Podemos confirmar? É só responder SIM. Se precisar mudar, nos diga.",
            "Oi, {nome}. Falta só a sua confirmação da {ato}{de} {dia}, às {hora}, com {quem}. Podemos contar com você?",
        ],
        tarefa: "Ligar para {paciente}: a {ato} é {dia}, às {hora}, com {quem}, e ninguém confirmou.",
    },
    Gatilho {
        id: "r_falta", nome: "Recuperar quem faltou",
        serve: "Chama quem faltou para remarcar, em até três dias, sem cobrança no tom.",
        quando: "o {um} faltou e não remarcou", para_quando: "a pessoa remarca ou responde",
        lado: Lado::Depois, teto: Sozinha, porque_teto: None, convite: false, de_casa: false, assunto: "retorno",
        modulo: None, validade_min: 2880, voltou: Some(("remarcou", "remarcaram")),
        passos: &[Passo::no_dia(1, 600, M, None), Passo::no_dia(3, 600, M, None)],
        textos: &[
            "Olá, {nome}. Aqui é da {clinica}. Sentimos a falta{de} no último horário. Está tudo bem? Se quiser, achamos outro horário com {quem}.",
            "Oi, {nome}. Ainda dá para remarcar a {ato}{de} com {quem}. Diga um dia que fica bom para você.",
        ],
        tarefa: "Ligar para {paciente}: faltou à {ato} com {quem} e ainda não remarcou.",
    },
    Gatilho {
        id: "r_vaga", nome: "Preencher o horário que abriu",
        serve: "Alguém desmarcou: oferece a vaga para a lista de espera, uma pessoa por vez.",
        quando: "abre um horário e há gente na espera", para_quando: "o horário é ocupado ou a pessoa sai da espera",
        lado: Lado::Logo, teto: Sozinha, porque_teto: None, convite: false, de_casa: false, assunto: "aviso",
        modulo: None, validade_min: 90, voltou: Some(("ficou com a vaga", "ficaram com a vaga")),
        passos: &[Passo::em(5, M, None), Passo::em(65, M, None), Passo::em(125, M, None)],
        textos: &["Olá, {nome}. Aqui é da {clinica}. Abriu um horário{para} com {quem} {dia}, às {hora}. Quer ficar com ele? Vale para quem responder primeiro."],
        tarefa: "Oferecer a {paciente} o horário que abriu {dia}, às {hora}, com {quem}.",
    },
    Gatilho {
        id: "r_retorno", nome: "Retorno que venceu",
        serve: "Quem atendeu pediu para voltar, o prazo chegou e ninguém marcou.",
        quando: "o prazo de voltar chega e o {um} não marcou", para_quando: "a pessoa marca ou responde",
        lado: Lado::Dois, teto: Sozinha, porque_teto: None, convite: false, de_casa: false, assunto: "retorno",
        modulo: Some("retorno_no_prazo"), validade_min: 2880, voltou: Some(("marcou", "marcaram")),
        passos: &[Passo::no_dia(0, 600, M, None), Passo::no_dia(10, 600, M, None)],
        textos: &[
            "Olá, {nome}. Aqui é da {clinica}. {quem} pediu para ver você de novo por estes dias{animal}. Que dia fica bom?",
            "Oi, {nome}. O retorno{de} com {quem} ainda está sem data. Quer que a gente veja um horário?",
        ],
        tarefa: "Ligar para {paciente}: o retorno com {quem} venceu e não foi marcado.",
    },
    Gatilho {
        id: "r_orcamento", nome: "Orçamento parado",
        serve: "O orçamento foi e ninguém respondeu: pergunta se ficou dúvida.",
        quando: "o orçamento fica sem resposta", para_quando: "a pessoa responde, fecha ou recusa",
        lado: Lado::Depois, teto: Prepara, porque_teto: DINHEIRO, convite: false, de_casa: false, assunto: "aviso",
        modulo: None, validade_min: 2880, voltou: Some(("fechou", "fecharam")),
        passos: &[Passo::no_dia(3, 600, M, None), Passo::no_dia(10, 600, M, None)],
        textos: &[
            "Olá, {nome}. Aqui é da {clinica}. Ficou alguma dúvida sobre o orçamento que enviamos? Se quiser, conversamos com calma.",
            "Oi, {nome}. O orçamento{de} continua valendo. Quer seguir, mudar alguma coisa ou deixar para depois?",
        ],
        tarefa: "Falar com {paciente} sobre o orçamento sem resposta.",
    },
    Gatilho {
        id: "r_conta", nome: "Conta em aberto, com jeito",
        serve: "A conta venceu: um lembrete gentil, sem valor escrito e sem ameaça.",
        quando: "uma conta do {um} vence e continua aberta", para_quando: "a pessoa paga ou responde",
        lado: Lado::Depois, teto: Prepara, porque_teto: DINHEIRO, convite: false, de_casa: false, assunto: "aviso",
        modulo: None, validade_min: 2880, voltou: Some(("pagou", "pagaram")),
        passos: &[Passo::no_dia(3, 600, M, None), Passo::no_dia(12, 600, T, Some(Para::Financeiro))],
        textos: &["Olá, {nome}. Aqui é da {clinica}. Passando só para lembrar da conta que venceu em {data}. Se já acertou, pode esquecer este recado. Se preferir combinar outro jeito, é só dizer."],
        tarefa: "Conversar com {paciente} sobre a conta que venceu em {data}.",
    },
    Gatilho {
        id: "r_aniversario", nome: "Aniversário",
        serve: "Um parabéns simples, só para quem deu permissão para novidades.",
        quando: "é aniversário do {um}", para_quando: "o dia acaba",
        lado: Lado::Depois, teto: Sozinha, porque_teto: None, convite: true, de_casa: false, assunto: "campanha",
        modulo: None, validade_min: 600, voltou: None,
        passos: &[Passo::no_dia(0, 570, M, None)],
        textos: &["{nome}, hoje é dia de festa{para}. Toda a equipe da {clinica} deseja um ótimo aniversário."],
        tarefa: "Dar os parabéns a {paciente}: hoje é aniversário.",
    },
    Gatilho {
        id: "r_preparo", nome: "Preparo antes de vir",
        serve: "Manda antes o preparo que você escreveu no tipo de atendimento.",
        quando: "o {um} tem horário que pede preparo", para_quando: "a pessoa desmarca ou muda de horário",
        lado: Lado::Antes, teto: Prepara, porque_teto: SAUDE, convite: false, de_casa: false, assunto: "aviso",
        modulo: None, validade_min: 1440, voltou: None,
        passos: &[Passo::no_dia(-2, 600, M, None)],
        textos: &["Olá, {nome}. Aqui é da {clinica}. {tipo}{de} é {dia}, às {hora}. Antes de vir: {preparo}"],
        tarefa: "Conferir com {paciente} o preparo de {tipo}, {dia}, às {hora}.",
    },
    Gatilho {
        id: "r_resumo", nome: "O dia de amanhã, para quem atende",
        serve: "No fim do dia, quem atende recebe como vai ser o seguinte.",
        quando: "quem atende tem agenda no dia seguinte", para_quando: "o dia começa",
        lado: Lado::Antes, teto: Sozinha, porque_teto: None, convite: false, de_casa: true, assunto: "",
        modulo: Some("recados"), validade_min: 720, voltou: None,
        passos: &[Passo::no_dia(-1, 1080, T, Some(Para::Quem))],
        textos: &[],
        tarefa: "Ver o dia de amanhã: {resumo}",
    },
    Gatilho {
        id: "r_estoque", nome: "Estoque no fim",
        serve: "O item vai acabar antes de uma entrega chegar: vira tarefa de comprar.",
        quando: "um item do estoque vai acabar antes da próxima entrega", para_quando: "alguém dá entrada no item",
        lado: Lado::Depois, teto: Sozinha, porque_teto: None, convite: false, de_casa: true, assunto: "",
        modulo: Some("estoque"), validade_min: 2880, voltou: None,
        passos: &[Passo::no_dia(0, 540, T, Some(Para::Gerencia))],
        textos: &[],
        tarefa: "Pedir {item}: restam {saldo}, e uma entrega leva {entrega}.",
    },
];

pub fn acha(id: &str) -> Option<&'static Gatilho> {
    GATILHOS.iter().find(|g| g.id == id)
}

impl Gatilho {
    pub fn quando(&self, v: &Voz) -> String {
        self.quando.replace("{um}", v.um).replace("{ato}", v.ato)
    }

    /// O texto com que o passo `i` sai quando ninguém escreveu outro.
    pub fn texto(&self, p: &Passo, i: usize) -> &'static str {
        match p.fazer {
            Fazer::Tarefa => self.tarefa,
            Fazer::Mensagem => self.textos.get(i).or(self.textos.last()).copied().unwrap_or(self.tarefa),
        }
    }

    pub fn frase(&self, v: &Voz, passos: &[Passo], nivel: Nivel, de_quem: Option<&str>) -> String {
        let mut f = format!("Quando {}", self.quando(v));
        if let Some(q) = de_quem {
            f += &format!(", com {q}");
        }
        for (i, p) in passos.iter().enumerate() {
            f += if i == 0 { ", " } else { "; se nada mudar, " };
            f += &format!("{} {}", p.faz(v), p.quando());
        }
        f += match (nivel, self.de_casa) {
            (Nivel::Mostra, _) => ". Só mostra o que faria.",
            (Nivel::Prepara, false) => ". Deixa pronta e espera o sim.",
            _ => ". Faz sozinha.",
        };
        f
    }

    /// Confere o caminho inteiro e o devolve na ordem do tempo.
    pub fn confere(&self, mut passos: Vec<Passo>, nivel: Nivel) -> Resposta<Vec<Passo>> {
        let nao = |t: &str| Err(Erro::invalido("passo_nao_serve", t.to_owned()));
        if passos.is_empty() || passos.len() > PASSOS {
            return nao("Use de um a cinco passos.");
        }
        if nivel > self.teto {
            return Err(Erro::conflito(
                "precisa_do_sim",
                self.porque_teto.unwrap_or("Esta rotina espera sempre alguém dizer sim."),
            ));
        }
        for p in &mut passos {
            match (p.min, p.dias, p.hora) {
                (Some(m), None, None) if (5..=43_200).contains(&m.abs()) => {}
                (None, Some(d), Some(h)) if (-60..=60).contains(&d) && (0..1440).contains(&h) => {}
                (None, Some(_), Some(_)) | (Some(_), None, None) => {
                    return nao("Use de 5 minutos a 60 dias.");
                }
                _ => return nao("Diga o dia e a hora, ou quanto tempo antes ou depois."),
            }
            let antes = p.min.is_some_and(|m| m < 0) || p.dias.is_some_and(|d| d < 0);
            let cabe = match self.lado {
                Lado::Antes => antes || p.dias == Some(0),
                Lado::Depois => !antes,
                Lado::Logo => p.min.is_some_and(|m| m > 0),
                Lado::Dois => true,
            };
            if !cabe {
                return nao(match self.lado {
                    Lado::Antes => "Este passo precisa ser antes do horário.",
                    Lado::Logo => "Diga quantos minutos ou horas depois de o horário abrir.",
                    _ => "Este passo precisa ser depois do que aconteceu.",
                });
            }
            if p.fazer == Fazer::Mensagem {
                if self.de_casa {
                    return nao("Esta rotina fala só com a equipe: escolha tarefa.");
                }
                p.para = None;
            } else {
                p.para = Some(p.para.unwrap_or(Para::Recepcao));
            }
            if let Some(t) = p.texto.take().filter(|t| !t.trim().is_empty()) {
                let t = exige_texto(t, 2, 600, "Texto")?;
                if let Some(x) = lacuna_errada(&t) {
                    return Err(Erro::invalido("lacuna", format!("Não conheço {{{x}}}. Use as da lista.")));
                }
                p.texto = Some(t);
            }
        }
        passos.sort_by_key(Passo::ordem);
        if passos.windows(2).any(|p| p[0].ordem() == p[1].ordem()) {
            return nao("Dois passos caíram na mesma hora. Separe um do outro.");
        }
        Ok(passos)
    }
}

/// Dá número a quem ainda não tem, sem nunca repetir um que já foi usado.
pub fn numera(passos: &mut [Passo], maior_usado: i16) {
    let mut proximo = passos.iter().filter_map(|p| p.n).fold(maior_usado, i16::max) + 1;
    let mut vistos = vec![];
    for p in passos {
        let n = p.n.filter(|n| (0..=999).contains(n) && !vistos.contains(n)).unwrap_or_else(|| {
            proximo += 1;
            proximo - 1
        });
        vistos.push(n);
        p.n = Some(n);
    }
}

/// As que o texto pode levar. O resto é erro de digitação, e sairia com as chaves para a pessoa.
pub const LACUNAS: &[(&str, &str)] = &[
    ("nome", "o primeiro nome de quem recebe"),
    ("paciente", "de quem se fala"),
    ("ato", "consulta ou sessão"),
    ("quem", "quem atende"),
    ("dia", "amanhã, ou o dia escrito"),
    ("hora", "a hora marcada"),
    ("data", "o dia do vencimento"),
    ("tipo", "o tipo de atendimento"),
    ("preparo", "o preparo do tipo"),
    ("clinica", "o nome da clínica"),
];
/// Só dos textos da casa.
const DA_CASA: &[&str] = &["de", "para", "animal", "resumo", "item", "saldo", "entrega"];

fn lacuna_errada(t: &str) -> Option<String> {
    t.split('{').skip(1).find_map(|r| {
        let x = r.split('}').next().unwrap_or_default();
        let ha = r.contains('}') && (LACUNAS.iter().any(|(n, _)| *n == x) || DA_CASA.contains(&x));
        (!ha).then(|| x.chars().take(30).collect())
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    const GENTE: Voz = Voz { um: "paciente", dono: "paciente", ato: "consulta" };

    #[test]
    fn toda_rotina_pronta_passa_na_propria_conferencia() {
        for g in GATILHOS {
            let p = g.confere(g.passos.to_vec(), g.teto).unwrap();
            assert_eq!(p, g.passos, "{}", g.id);
            assert_eq!(g.porque_teto.is_some(), g.teto < Nivel::Sozinha, "{}", g.id);
            let f = g.frase(&GENTE, &p, g.teto, None);
            assert!(f.ends_with('.') && !f.contains(['{', '\u{2014}', '_']) && !f.contains("  "), "{f}");
            for (i, x) in p.iter().enumerate() {
                assert_eq!(lacuna_errada(g.texto(x, i)), None, "{}", g.id);
                assert!(!g.texto(x, i).contains(['\u{2014}', '!']), "{}", g.id);
            }
        }
    }

    #[test]
    fn dinheiro_e_saude_nunca_vao_sozinhos() {
        for id in ["r_orcamento", "r_conta", "r_preparo"] {
            let g = acha(id).unwrap();
            assert!(g.confere(g.passos.to_vec(), Nivel::Sozinha).is_err(), "{id}");
            assert!(g.confere(g.passos.to_vec(), Nivel::Prepara).is_ok(), "{id}");
        }
        assert!(GATILHOS.iter().filter(|g| g.convite).all(|g| g.assunto == "campanha"));
    }

    #[test]
    fn frase_de_gente() {
        let g = acha("r_confirma").unwrap();
        assert_eq!(
            g.frase(&GENTE, &g.passos[..2], Nivel::Prepara, Some("Dra. Marina")),
            "Quando o paciente não confirmou a consulta, com Dra. Marina, mensagem para o paciente no dia anterior, às 16h; \
             se nada mudar, mensagem para o paciente 3 horas antes. Deixa pronta e espera o sim."
        );
    }

    #[test]
    fn o_numero_do_passo_fica_com_ele() {
        let g = acha("r_confirma").unwrap();
        let mut p = g.passos.to_vec();
        numera(&mut p, -1);
        assert_eq!(p.iter().map(|p| p.n).collect::<Vec<_>>(), [Some(0), Some(1), Some(2)]);
        p.remove(1);
        p.insert(0, Passo::no_dia(-2, 600, Fazer::Mensagem, None));
        numera(&mut p, 2);
        assert_eq!(p.iter().map(|p| p.n).collect::<Vec<_>>(), [Some(3), Some(0), Some(2)]);
    }

    #[test]
    fn passo_torto_nao_entra() {
        let g = acha("r_confirma").unwrap();
        let nao = |p: Vec<Passo>| assert!(g.confere(p, Nivel::Mostra).is_err());
        nao(vec![]);
        nao(vec![Passo::em(60, Fazer::Mensagem, None)]);
        nao(vec![Passo::em(-1, Fazer::Mensagem, None)]);
        nao(vec![Passo::no_dia(-1, 1500, Fazer::Mensagem, None)]);
        nao(vec![Passo::em(-60, Fazer::Mensagem, None), Passo::em(-60, Fazer::Mensagem, None)]);
        let mut p = Passo::em(-60, Fazer::Mensagem, None);
        p.texto = Some("Oi, {nomee}".into());
        nao(vec![p.clone()]);
        p.texto = Some("Oi, {nome}, venha às {hora}".into());
        assert!(g.confere(vec![p], Nivel::Mostra).is_ok());
    }
}
