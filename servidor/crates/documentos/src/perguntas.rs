//! O que cada profissão pergunta antes de a pessoa chegar. Médica e odontologia seguem só com as perguntas de sempre.
//! Nenhuma daqui é obrigatória, nenhuma é triagem de risco, e a Silvea não conclui nada do que lê.

use std::collections::BTreeMap;

use nucleo::{Erro, Resposta, areas::AreaDaSaude};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{de_que_area::ato, texto::aceita};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Tipo {
    Escolha,
    Texto,
    Numero,
    SimNao,
    Escala,
}

#[derive(Debug, Clone, Copy, Serialize)]
struct Opcao {
    id: &'static str,
    texto: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Pergunta {
    id: &'static str,
    texto: &'static str,
    tipo: Tipo,
    /// Já diz o motivo da visita: a tela não pergunta de novo.
    principal: bool,
    #[serde(skip_serializing_if = "<[Opcao]>::is_empty")]
    opcoes: &'static [Opcao],
    /// Número e escala: o menor e o maior que cabem.
    #[serde(skip_serializing_if = "Option::is_none")]
    de: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ate: Option<f64>,
    /// Uma e várias: "1 copo", "2 copos".
    #[serde(skip_serializing_if = "Option::is_none")]
    unidade_um: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unidade: Option<&'static str>,
}

const fn nova(id: &'static str, tipo: Tipo, texto: &'static str) -> Pergunta {
    Pergunta {
        id,
        texto,
        tipo,
        principal: false,
        opcoes: &[],
        de: None,
        ate: None,
        unidade_um: None,
        unidade: None,
    }
}
const fn texto(id: &'static str, t: &'static str) -> Pergunta {
    nova(id, Tipo::Texto, t)
}
const fn escolha(id: &'static str, t: &'static str, opcoes: &'static [Opcao]) -> Pergunta {
    Pergunta { opcoes, ..nova(id, Tipo::Escolha, t) }
}
const fn numero(
    id: &'static str,
    t: &'static str,
    (um, uns): (&'static str, &'static str),
    de: f64,
    ate: f64,
) -> Pergunta {
    Pergunta {
        de: Some(de),
        ate: Some(ate),
        unidade_um: Some(um),
        unidade: Some(uns),
        ..nova(id, Tipo::Numero, t)
    }
}
const fn escala(id: &'static str, t: &'static str) -> Pergunta {
    Pergunta { de: Some(0.0), ate: Some(10.0), ..nova(id, Tipo::Escala, t) }
}
const fn o(id: &'static str, texto: &'static str) -> Opcao {
    Opcao { id, texto }
}
impl Pergunta {
    const fn principal(self) -> Self {
        Self { principal: true, ..self }
    }
}

const DESDE: &[Opcao] = &[
    o("hoje", "Começou hoje"),
    o("dias", "Há alguns dias"),
    o("semanas", "Há algumas semanas"),
    o("meses", "Há alguns meses"),
    o("mais", "Há mais de um ano"),
];
const QUANTO: &[Opcao] = &[
    o("normal", "Como sempre"),
    o("menos", "Menos que o normal"),
    o("nada", "Quase nada ou nada"),
    o("mais", "Mais que o normal"),
    o("nao_sei", "Não reparei"),
];
const GESTACAO: &[Opcao] = &[
    o("nao", "Não"),
    o("gestante", "Estou grávida"),
    o("pode_ser", "Pode ser que eu esteja"),
    o("amamentando", "Estou amamentando"),
];

#[rustfmt::skip]
const NUTRICAO: &[Pergunta] = &[
    escolha("objetivo", "O que você quer com o acompanhamento?", &[
        o("emagrecer", "Emagrecer"), o("massa", "Ganhar massa"), o("comer_melhor", "Comer melhor"),
        o("doenca", "Cuidar de uma doença"), o("esporte", "Render mais no esporte"),
        o("gestacao", "Gestação ou amamentação"), o("outro", "Outro objetivo"),
    ]).principal(),
    texto("refeicoes", "Como é a sua comida num dia comum? Conte as refeições e os horários."),
    escolha("intestino", "Como funciona o seu intestino?", &[
        o("todo_dia", "Todo dia"), o("dia_sim_dia_nao", "Dia sim, dia não"), o("menos", "Menos que isso"),
        o("solto", "Costuma ser solto"), o("varia", "Varia muito"),
    ]),
    numero("agua", "Quantos copos de água você bebe por dia?", ("copo", "copos"), 0.0, 40.0),
    numero("sono", "Quantas horas você dorme por noite?", ("hora", "horas"), 0.0, 24.0),
    texto("treino", "Você treina? Conte o quê, quantas vezes e em que horário."),
    texto("restricao", "Tem alguma restrição, intolerância ou dieta que siga?"),
    texto("nao_come", "O que você não come de jeito nenhum?"),
];

#[rustfmt::skip]
const VETERINARIA: &[Pergunta] = &[
    texto("notou", "O que você notou de diferente?").principal(),
    escolha("desde", "Desde quando?", DESDE),
    escolha("come", "Como está comendo?", QUANTO),
    escolha("bebe", "Como está bebendo água?", QUANTO),
    escolha("fezes", "Como estão as fezes?", &[
        o("normais", "Normais"), o("moles", "Moles"), o("diarreia", "Diarreia"), o("sangue", "Com sangue"),
        o("nao_fez", "Não está fazendo"), o("nao_sei", "Não reparei"),
    ]),
    escolha("vomito", "Vomitou?", &[
        o("nao", "Não"), o("uma", "Uma vez"), o("varias", "Várias vezes"), o("nao_sei", "Não reparei"),
    ]),
    escolha("onde_vive", "Onde vive?", &[
        o("dentro", "Dentro de casa"), o("fora", "Fora de casa"), o("os_dois", "Dentro e fora"),
    ]),
    texto("outros_animais", "Tem outros animais em casa? Quais?"),
    numero("peso", "Quanto pesa, se você souber?", ("kg", "kg"), 0.01, 1500.0),
];

#[rustfmt::skip]
const PSICOLOGIA: &[Pergunta] = &[
    texto("trouxe", "O que trouxe você até aqui? Escreva só o que quiser contar agora.").principal(),
    nova("ja_fez", Tipo::SimNao, "Já fez terapia antes?"),
    texto("mora_com", "Com quem você mora?"),
    texto("emergencia", "Quem podemos chamar numa emergência? Nome, telefone e o que é seu."),
];

const FISIOTERAPIA: &[Pergunta] = &[
    texto("onde", "Onde dói ou incomoda?").principal(),
    escolha("desde", "Desde quando?", DESDE),
    escala("dor", "Quanto dói hoje, de 0 a 10?"),
    texto("nao_consegue", "O que você não consegue fazer, ou faz com dificuldade?"),
];

const FONO: &[Pergunta] = &[
    texto("onde", "Onde está a dificuldade: falar, ouvir, engolir, ler, a voz?").principal(),
    escolha("desde", "Desde quando?", DESDE),
    texto("nao_consegue", "O que a pessoa não consegue fazer por causa disso?"),
];

const TERAPIA_OCUPACIONAL: &[Pergunta] = &[
    texto("onde", "Em que parte do dia está a dificuldade?").principal(),
    escolha("desde", "Desde quando?", DESDE),
    texto("nao_consegue", "O que a pessoa não consegue fazer, ou só faz com ajuda?"),
];

const ESTETICA: &[Pergunta] = &[
    texto("incomoda", "O que incomoda você, e onde?").principal(),
    texto("ja_fez", "Que procedimentos estéticos já fez, e quando?"),
    escolha("gestacao", "Está grávida ou amamentando?", GESTACAO),
    texto("medicamentos", "Usa ácido na pele, isotretinoína, anticoagulante ou outro remédio?"),
];

#[rustfmt::skip]
const PODOLOGIA: &[Pergunta] = &[
    escolha("diabetes", "Você tem diabetes?", &[o("nao", "Não"), o("sim", "Sim"), o("nao_sei", "Não sei")]),
    escolha("sensibilidade", "Como você sente os pés?", &[
        o("bem", "Sinto bem"), o("formiga", "Formigam ou ficam dormentes"), o("pouco", "Quase não sinto"),
    ]),
    escolha("calcado", "Que calçado você mais usa?", &[
        o("tenis", "Tênis"), o("social", "Sapato social"), o("salto", "Salto"),
        o("aberto", "Chinelo ou sandália"), o("bota", "Bota de trabalho"), o("outro", "Outro"),
    ]),
];

#[must_use]
pub fn da_area(id: &str) -> &'static [Pergunta] {
    match id {
        "nutricao" => NUTRICAO,
        "veterinaria" => VETERINARIA,
        "psicologia" => PSICOLOGIA,
        "fisioterapia" => FISIOTERAPIA,
        "fono" => FONO,
        "terapia_ocupacional" => TERAPIA_OCUPACIONAL,
        "estetica" => ESTETICA,
        "podologia" => PODOLOGIA,
        _ => &[],
    }
}

/// Na psicologia, ninguém pergunta sobre risco pelo celular: a tela mostra a quem ligar, sempre, a quem quer que seja.
#[must_use]
pub fn apoio(a: &AreaDaSaude) -> Value {
    if a.id != "psicologia" {
        return Value::Null;
    }
    json!({
        "texto": format!("Se você precisa conversar agora, ou se há perigo, não espere a {}.", ato(a)),
        "telefones": [
            { "nome": "CVV", "numero": "188", "texto": "Conversa de graça e em sigilo, a qualquer hora." },
            { "nome": "SAMU", "numero": "192", "texto": "Emergência, a qualquer hora." },
        ],
    })
}

/// O que veio da tela, sem o vazio e sem pergunta que não é desta área: quem atende pode ter mudado no meio.
///
/// # Errors
/// `resposta_invalida`, com a pergunta.
pub fn confere(perguntas: &[Pergunta], dadas: &BTreeMap<String, Value>) -> Resposta<BTreeMap<String, Value>> {
    let mut sai = BTreeMap::new();
    for p in perguntas {
        let Some(v) = dadas.get(p.id).filter(|v| !v.is_null()) else { continue };
        let ruim = || Erro::invalido("resposta_invalida", format!("Confira a resposta de \"{}\"", p.texto));
        let v = match p.tipo {
            Tipo::Texto => {
                let t = aceita(v.as_str().ok_or_else(ruim)?, 2000)?;
                if t.is_empty() {
                    continue;
                }
                t.into()
            }
            _ => {
                escreve(p, v).ok_or_else(ruim)?;
                v.clone()
            }
        };
        sai.insert(p.id.to_owned(), v);
    }
    Ok(sai)
}

/// A resposta em palavras. Nada quando o valor não é desta pergunta.
fn escreve(p: &Pergunta, v: &Value) -> Option<String> {
    match p.tipo {
        Tipo::Texto => v.as_str().map(ToOwned::to_owned),
        Tipo::SimNao => v.as_bool().map(|b| if b { "Sim" } else { "Não" }.to_owned()),
        Tipo::Escolha => {
            let id = v.as_str()?;
            p.opcoes.iter().find(|o| o.id == id).map(|o| o.texto.to_owned())
        }
        Tipo::Numero | Tipo::Escala => {
            let n = v.as_f64()?;
            let cabe = p.de.is_none_or(|d| n >= d) && p.ate.is_none_or(|a| n <= a);
            let inteiro = p.tipo == Tipo::Numero || n.fract() == 0.0;
            let numero = n.to_string().replace('.', ",");
            let unidade = if n > 0.0 && n < 2.0 { p.unidade_um } else { p.unidade };
            (cabe && inteiro).then(|| match unidade {
                Some(u) => format!("{numero} {u}"),
                None => format!("{numero} de 10"),
            })
        }
    }
}

/// Para guardar e ler no atendimento: a pergunta como a pessoa leu, e a resposta em palavras.
#[must_use]
pub fn por_escrito(perguntas: &[Pergunta], dadas: &BTreeMap<String, Value>) -> Value {
    perguntas
        .iter()
        .filter_map(|p| {
            let v = dadas.get(p.id)?;
            Some(json!({ "id": p.id, "pergunta": p.texto, "resposta": escreve(p, v)?, "valor": v }))
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use std::collections::BTreeSet;

    use nucleo::areas::{AREAS, acha};

    use super::*;

    fn dadas(v: Value) -> BTreeMap<String, Value> {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn cada_area_pergunta_o_seu_e_a_medica_nada_a_mais() {
        for a in AREAS {
            let l = da_area(a.id);
            assert_eq!(l.is_empty(), matches!(a.id, "medica" | "odonto"), "{}", a.id);
            let ids: BTreeSet<_> = l.iter().map(|p| p.id).collect();
            assert_eq!(ids.len(), l.len(), "{}: id repetido", a.id);
            for p in l {
                assert_eq!(p.tipo == Tipo::Escolha, !p.opcoes.is_empty(), "{}", p.id);
                assert!(!p.texto.contains(['\u{2014}', '\u{2013}']), "{}", p.id);
            }
            assert!(l.iter().filter(|p| p.principal).count() <= 1, "{}", a.id);
        }
    }

    #[test]
    fn psicologia_mostra_a_quem_ligar_e_nao_pergunta_de_risco() {
        let a = apoio(acha("psicologia").unwrap());
        assert_eq!(a["texto"], "Se você precisa conversar agora, ou se há perigo, não espere a sessão.");
        assert_eq!(
            (&a["telefones"][0]["numero"], &a["telefones"][1]["numero"]),
            (&json!("188"), &json!("192"))
        );
        assert!(AREAS.iter().filter(|x| x.id != "psicologia").all(|x| apoio(x).is_null()));
        for p in PSICOLOGIA {
            let t = p.texto.to_lowercase();
            assert!(["morr", "suic", "machuc", "risco"].iter().all(|x| !t.contains(x)), "{t}");
        }
    }

    #[test]
    fn guarda_a_resposta_com_as_palavras_da_pergunta() {
        let p = da_area("veterinaria");
        let r = confere(
            p,
            &dadas(json!({ "notou": "  Manca da pata  ", "come": "menos", "peso": 5.2, "bebe": null,
            "outros_animais": " ", "objetivo": "emagrecer" })),
        )
        .unwrap();
        assert_eq!(r.len(), 3, "{r:?}");
        let l = por_escrito(p, &r);
        assert_eq!(l[0]["resposta"], "Manca da pata");
        assert_eq!(
            (&l[1]["pergunta"], &l[1]["resposta"]),
            (&json!("Como está comendo?"), &json!("Menos que o normal"))
        );
        assert_eq!(l[2]["resposta"], "5,2 kg");
    }

    #[test]
    fn um_copo_e_dois_copos() {
        let p = da_area("nutricao");
        for (agua, sono, certo) in [(1.0, 1.5, ["1 copo", "1,5 hora"]), (8.0, 2.0, ["8 copos", "2 horas"])] {
            let l = por_escrito(p, &dadas(json!({ "agua": agua, "sono": sono })));
            assert_eq!([&l[0]["resposta"], &l[1]["resposta"]], certo);
        }
    }

    #[test]
    fn valor_de_outro_tipo_nao_entra() {
        for (area, v) in [
            ("veterinaria", json!({ "come": "caviar" })),
            ("veterinaria", json!({ "peso": 0 })),
            ("veterinaria", json!({ "peso": "5" })),
            ("psicologia", json!({ "ja_fez": "sim" })),
            ("fisioterapia", json!({ "dor": 11 })),
            ("fisioterapia", json!({ "dor": 3.5 })),
            ("fisioterapia", json!({ "onde": 3 })),
        ] {
            let e = confere(da_area(area), &dadas(v.clone())).unwrap_err().to_string();
            assert!(e.contains("resposta_invalida"), "{v}: {e}");
        }
        let r = confere(da_area("fisioterapia"), &dadas(json!({ "dor": 0 }))).unwrap();
        assert_eq!(por_escrito(da_area("fisioterapia"), &r)[0]["resposta"], "0 de 10");
    }
}
