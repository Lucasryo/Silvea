//! O que uma regra pode dizer: quando, o que fazer e a exceção, em listas fechadas. A frase em português sai
//! daqui, e só daqui. Nada disto roda texto escrito por alguém.

use serde::Serialize;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Faixa {
    pub inicial: i32,
    pub passo: i32,
    pub min: i32,
    pub max: i32,
    pub nome: &'static str,
}

/// Como o caso é comparado com o limite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Conta {
    /// Falta até o limite.
    Ate,
    Passou,
    Chegou,
    /// Sim ou não, sem limite.
    Sim,
}

pub struct Quando {
    pub id: &'static str,
    pub area: &'static str,
    pub faixa: Option<Faixa>,
    /// O sistema já cumpre sozinho, no painel do dia. As outras ficam escritas, esperando a tela que as cumpre.
    pub cumpre: bool,
    conta: Conta,
    frase: fn(i32) -> String,
}

const fn faixa(inicial: i32, passo: i32, min: i32, max: i32, nome: &'static str) -> Option<Faixa> {
    Some(Faixa { inicial, passo, min, max, nome })
}

fn tempo(n: i32) -> String {
    let (h, m) = (n / 60, n % 60);
    let horas = format!("{h} {}", if h == 1 { "hora" } else { "horas" });
    match (h, m) {
        (0, m) => format!("{m} minutos"),
        (_, 0) => horas,
        (_, m) => format!("{horas} e {m} minutos"),
    }
}
fn relogio(n: i32) -> String {
    format!("{:02}:{:02}", n / 60, n % 60)
}

#[rustfmt::skip]
pub const QUANDO: &[Quando] = &[
    Quando { id: "conf", area: "agenda", faixa: faixa(60, 30, 30, 1440, "Quanto tempo antes"), cumpre: true, conta: Conta::Ate,
        frase: |n| format!("o paciente não confirma até {} antes", tempo(n)) },
    Quando { id: "cart", area: "agenda", faixa: None, cumpre: false, conta: Conta::Sim,
        frase: |_| "a carteirinha do convênio está vencida".into() },
    Quando { id: "falta", area: "agenda", faixa: faixa(2, 1, 2, 6, "Quantas faltas seguidas"), cumpre: false, conta: Conta::Chegou,
        frase: |n| format!("o paciente falta {n} vezes seguidas") },
    Quando { id: "fecha", area: "agenda", faixa: None, cumpre: false, conta: Conta::Sim,
        frase: |_| "o atendimento terminaria depois do fechamento".into() },
    Quando { id: "espera", area: "atend", faixa: faixa(20, 5, 5, 90, "Espera máxima"), cumpre: true, conta: Conta::Passou,
        frase: |n| format!("o paciente espera mais de {n} minutos") },
    Quando { id: "passa", area: "atend", faixa: faixa(15, 5, 5, 60, "Quanto pode passar"), cumpre: true, conta: Conta::Chegou,
        frase: |n| format!("a consulta passa {n} minutos do horário") },
    Quando { id: "semass", area: "receita", faixa: faixa(60, 15, 15, 480, "Tempo sem assinar"), cumpre: true, conta: Conta::Passou,
        frase: |n| format!("a receita fica sem assinar por mais de {}", tempo(n)) },
    Quando { id: "desc", area: "fin", faixa: faixa(10, 5, 5, 50, "Desconto livre até"), cumpre: false, conta: Conta::Passou,
        frase: |n| format!("o desconto passa de {n}%") },
    Quando { id: "parc", area: "fin", faixa: None, cumpre: false, conta: Conta::Sim,
        frase: |_| "o paciente tem parcela em atraso".into() },
    Quando { id: "noite", area: "com", faixa: faixa(1080, 30, 960, 1320, "Último horário"), cumpre: false, conta: Conta::Passou,
        frase: |n| format!("a mensagem sairia depois das {}", relogio(n)) },
    Quando { id: "sresp", area: "com", faixa: faixa(24, 6, 6, 72, "Tempo de espera"), cumpre: false, conta: Conta::Chegou,
        frase: |n| format!("o paciente não responde em {n} horas") },
    Quando { id: "alheio", area: "acesso", faixa: None, cumpre: false, conta: Conta::Sim,
        frase: |_| "alguém abre o prontuário de quem não atende".into() },
    Quando { id: "parado", area: "acesso", faixa: faixa(10, 5, 5, 60, "Tempo parado"), cumpre: false, conta: Conta::Chegou,
        frase: |n| format!("o computador fica {n} minutos parado") },
];

/// Uma regra trava e a outra deixa: juntas, se contradizem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Lado {
    Trava,
    Deixa,
}

#[derive(Serialize)]
pub struct Acao {
    pub id: &'static str,
    pub texto: &'static str,
    /// O que teria acontecido, para o teste.
    pub fez: &'static str,
    pub lado: Option<Lado>,
    pub areas: &'static [&'static str],
}

const fn acao(
    id: &'static str,
    texto: &'static str,
    fez: &'static str,
    lado: Option<Lado>,
    areas: &'static [&'static str],
) -> Acao {
    Acao { id, texto, fez, lado, areas }
}

use Lado::{Deixa, Trava};

#[rustfmt::skip]
pub const ACOES: &[Acao] = &[
    acao("ligar", "avisar a recepção para ligar", "A recepção recebe o aviso para ligar.", None, &["agenda", "com", "atend"]),
    acao("quem", "avisar quem atende", "Quem atende recebe o aviso.", None, &["agenda", "atend", "receita"]),
    acao("naomarca", "não deixar marcar", "O horário não é marcado.", Some(Trava), &["agenda", "fin"]),
    acao("deixa", "avisar e deixar marcar", "A recepção é avisada e marca.", Some(Deixa), &["agenda", "fin"]),
    acao("lembra", "lembrar quem escreveu", "Quem escreveu recebe o lembrete.", None, &["receita"]),
    acao("ger", "pedir aprovação da gerência", "O pedido vai para a gerência.", None, &["fin", "agenda", "acesso"]),
    acao("motivo", "pedir o motivo por escrito", "A tela pede o motivo antes de seguir.", None, &["acesso", "fin", "receita", "agenda", "atend"]),
    acao("manha", "esperar a manhã seguinte", "A mensagem sai na manhã seguinte.", Some(Trava), &["com"]),
    acao("ja", "enviar assim mesmo", "A mensagem segue para a recepção enviar.", Some(Deixa), &["com"]),
    acao("pin", "pedir o PIN de novo", "A tela pede o PIN.", None, &["acesso"]),
    acao("barra", "não deixar abrir", "O prontuário não abre.", Some(Trava), &["acesso"]),
    acao("anota", "deixar abrir e registrar", "O prontuário abre, e fica registrado.", Some(Deixa), &["acesso"]),
];

#[derive(Serialize)]
pub struct Exceto {
    pub id: &'static str,
    pub texto: &'static str,
    pub sim: &'static str,
    pub areas: &'static [&'static str],
}

const fn exceto(
    id: &'static str,
    texto: &'static str,
    sim: &'static str,
    areas: &'static [&'static str],
) -> Exceto {
    Exceto { id, texto, sim, areas }
}

#[rustfmt::skip]
pub const EXCETO: &[Exceto] = &[
    exceto("encaixe", "for encaixe", "É encaixe.", &["agenda", "atend"]),
    exceto("partic", "o atendimento for particular", "É particular.", &["agenda", "fin"]),
    exceto("avisado", "quem atende já tiver respondido", "Quem atende já respondeu.", &["atend", "receita"]),
    exceto("cedo", "o horário for amanhã antes das 09:00", "O horário é amanhã cedo.", &["com"]),
    exceto("just", "houver justificativa escrita", "Há justificativa escrita.", &["receita", "fin", "acesso"]),
    exceto("gerok", "a gerência já tiver autorizado", "A gerência já autorizou.", &["agenda", "fin", "com", "acesso"]),
    exceto("direcao", "a pessoa for da direção", "A pessoa é da direção.", &["fin", "acesso", "agenda"]),
];

#[derive(Serialize)]
pub struct Fixa {
    pub id: &'static str,
    pub frase: &'static str,
    pub porque: &'static str,
    pub fixa: bool,
    /// Protege o uso deste módulo. Sem ele, a clínica não tem o que proteger, e a frase não aparece.
    #[serde(skip)]
    pub modulo: Option<&'static str>,
}

/// As que protegem o paciente. Moram no código de quem as cumpre e não desligam.
#[rustfmt::skip]
pub const FIXAS: &[Fixa] = &[
    Fixa { id: "alergia", fixa: true, modulo: Some("alergia_interacao"),
        frase: "Quando a receita tem item a que o paciente é alérgico, travar a assinatura, exceto se houver justificativa escrita.",
        porque: "Ela impede que a pessoa receba de novo algo que já fez mal." },
    Fixa { id: "duas_pessoas", fixa: true, modulo: Some("infusao"),
        frase: "Quando quem prescreveu tenta checar a própria infusão, não deixar.",
        porque: "Dois pares de olhos acham o erro que um só não vê." },
    Fixa { id: "leitura", fixa: true, modulo: None,
        frase: "Quando alguém abre um prontuário, registrar quem abriu e a que horas.",
        porque: "O paciente tem direito de saber quem leu o que é dele." },
    Fixa { id: "assinado", fixa: true, modulo: None,
        frase: "Quando alguém corrige um registro já assinado, guardar o texto anterior e o motivo.",
        porque: "Quem cuidar depois precisa saber o que estava escrito antes, e por que mudou." },
];

pub fn quando(id: &str) -> Option<&'static Quando> {
    QUANDO.iter().find(|x| x.id == id)
}
pub fn acao_de(id: &str) -> Option<&'static Acao> {
    ACOES.iter().find(|x| x.id == id)
}
pub fn exceto_de(id: &str) -> Option<&'static Exceto> {
    EXCETO.iter().find(|x| x.id == id)
}

impl Quando {
    /// A frase com o limite que a regra começa usando.
    pub fn exemplo(&self) -> String {
        (self.frase)(self.faixa.map_or(0, |f| f.inicial))
    }

    /// Acontece com este caso? O valor vem na mesma unidade do limite.
    pub fn vale(&self, limite: i32, valor: i32) -> bool {
        match self.conta {
            Conta::Ate => valor <= limite,
            Conta::Passou => valor > limite,
            Conta::Chegou => valor >= limite,
            Conta::Sim => valor != 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regra {
    pub id: Uuid,
    pub quando: String,
    pub limite: Option<i32>,
    pub acao: String,
    pub exceto: Option<String>,
    pub profissional: Option<Uuid>,
    pub ligada: bool,
}

/// `Quando X, fazer Y, exceto se Z, para os pacientes da Dra. Marina.`
pub fn frase(r: &Regra, profissional: Option<&str>) -> String {
    let q = quando(&r.quando)
        .map(|q| (q.frase)(r.limite.or(q.faixa.map(|f| f.inicial)).unwrap_or(0)))
        .unwrap_or_default();
    let a = acao_de(&r.acao).map_or("", |a| a.texto);
    let e = r
        .exceto
        .as_deref()
        .and_then(exceto_de)
        .map_or_else(String::new, |e| format!(", exceto se {}", e.texto));
    let u = profissional.map_or_else(String::new, |p| {
        let de = if p.starts_with("Dra.") {
            "da"
        } else if p.starts_with("Dr.") {
            "do"
        } else {
            "de"
        };
        format!(", para os pacientes {de} {p}")
    });
    format!("Quando {q}, {a}{e}{u}.")
}

/// A regra que está acima desta e manda o contrário para a mesma pessoa. A de cima vence.
pub fn vencida_por(regras: &[Regra], i: usize) -> Option<Uuid> {
    let r = &regras[i];
    let lado = |r: &Regra| acao_de(&r.acao).and_then(|a| a.lado);
    let meu = lado(r).filter(|_| r.ligada)?;
    regras[..i]
        .iter()
        .find(|o| {
            o.ligada
                && o.quando == r.quando
                && lado(o).is_some_and(|l| l != meu)
                && (o.profissional.is_none() || r.profissional.is_none() || o.profissional == r.profissional)
        })
        .map(|o| o.id)
}

/// O que se sabe do caso na hora de aplicar uma regra.
#[derive(Debug, Clone, Copy, Default)]
pub struct Caso {
    pub profissional: Option<Uuid>,
    pub encaixe: bool,
    pub particular: bool,
}

impl Caso {
    pub fn escapa(&self, exceto: Option<&str>) -> bool {
        match exceto {
            Some("encaixe") => self.encaixe,
            Some("partic") => self.particular,
            _ => false,
        }
    }
}

/// O limite que vale para o caso, da primeira regra que serve. Sem nenhuma regra escrita sobre o assunto, vale o
/// limite de fábrica; com regra desligada, a clínica não quer saber.
pub fn limite(regras: &[Regra], id: &str, c: Caso) -> Option<i32> {
    let q = quando(id)?;
    let inicial = q.faixa.map_or(0, |f| f.inicial);
    if !regras.iter().any(|r| r.quando == id) {
        return Some(inicial);
    }
    regras
        .iter()
        .find(|r| {
            r.ligada
                && r.quando == id
                && (r.profissional.is_none() || r.profissional == c.profissional)
                && !c.escapa(r.exceto.as_deref())
        })
        .map(|r| r.limite.unwrap_or(inicial))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn r(quando: &str, limite: Option<i32>, acao: &str, exceto: Option<&str>) -> Regra {
        Regra {
            id: Uuid::now_v7(),
            quando: quando.into(),
            limite,
            acao: acao.into(),
            exceto: exceto.map(Into::into),
            profissional: None,
            ligada: true,
        }
    }

    #[test]
    fn frases_como_na_tela() {
        assert_eq!(
            frase(&r("conf", Some(90), "ligar", Some("encaixe")), None),
            "Quando o paciente não confirma até 1 hora e 30 minutos antes, avisar a recepção para ligar, exceto se for encaixe."
        );
        assert_eq!(
            frase(&r("espera", Some(20), "quem", None), Some("Dra. Marina")),
            "Quando o paciente espera mais de 20 minutos, avisar quem atende, para os pacientes da Dra. Marina."
        );
        assert_eq!(
            frase(&r("noite", None, "manha", Some("cedo")), None),
            "Quando a mensagem sairia depois das 18:00, esperar a manhã seguinte, exceto se o horário for amanhã antes das 09:00."
        );
    }

    #[test]
    fn toda_combinacao_da_frase_inteira() {
        for q in QUANDO {
            assert!(ACOES.iter().any(|a| a.areas.contains(&q.area)), "{} sem ação", q.id);
            for a in ACOES.iter().filter(|a| a.areas.contains(&q.area)) {
                let f = frase(&r(q.id, None, a.id, None), None);
                assert!(
                    f.ends_with('.') && !f.contains("  ") && !f.contains('—') && !f.contains(",,"),
                    "{f}"
                );
            }
            if let Some(f) = q.faixa {
                assert!(f.min <= f.inicial && f.inicial <= f.max && f.passo > 0, "{}", q.id);
            }
        }
    }

    #[test]
    fn a_de_cima_vence_quando_se_contradizem() {
        let mut l = vec![
            r("cart", None, "naomarca", Some("partic")),
            r("cart", None, "deixa", None),
            r("espera", None, "quem", None),
        ];
        assert_eq!(vencida_por(&l, 0), None);
        assert_eq!(vencida_por(&l, 1), Some(l[0].id));
        assert_eq!(vencida_por(&l, 2), None);
        l[0].profissional = Some(Uuid::nil());
        l[1].profissional = Some(Uuid::max());
        assert_eq!(vencida_por(&l, 1), None, "são pacientes diferentes");
        l[1].profissional = None;
        l[0].ligada = false;
        assert_eq!(vencida_por(&l, 1), None);
    }

    #[test]
    fn limite_segue_a_ordem_a_excecao_e_o_desligado() {
        assert_eq!(limite(&[], "espera", Caso::default()), Some(20), "sem regra, o de fábrica");
        let mut l = vec![r("espera", Some(5), "quem", Some("encaixe")), r("espera", Some(40), "quem", None)];
        assert_eq!(limite(&l, "espera", Caso::default()), Some(5));
        assert_eq!(limite(&l, "espera", Caso { encaixe: true, ..Caso::default() }), Some(40));
        l[0].ligada = false;
        l[1].ligada = false;
        assert_eq!(limite(&l, "espera", Caso::default()), None, "desligou, não avisa");
    }

    #[test]
    fn conta_no_limite() {
        let vale = |id, limite, valor| quando(id).unwrap().vale(limite, valor);
        assert!(vale("conf", 60, 60) && !vale("conf", 60, 61));
        assert!(vale("espera", 20, 21) && !vale("espera", 20, 20));
        assert!(vale("parado", 10, 10) && !vale("parado", 10, 9));
        assert!(vale("cart", 0, 1) && !vale("cart", 0, 0));
    }
}
