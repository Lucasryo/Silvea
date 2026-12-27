//! Prescrição de cuidado: o que a psicologia assina. Prática, exercício, orientação e encaminhamento, nunca remédio. A Lei
//! 4.119/1962, artigo 13, dá à psicologia métodos e técnicas psicológicas; a Resolução CFP 6/2019 não cita medicamento em
//! documento nenhum. Mora na mesma tabela da receita, com o mesmo PIN, o mesmo papel e o mesmo cancelamento.

use nucleo::{Erro, Resposta};
use papel::ItemReceita;

use crate::{
    avisos::{Item, de_marca},
    catalogo::Catalogo,
    papel::frase,
    texto::palavras,
};

/// Medida e forma de remédio. Uma delas ao lado de um número, em algarismo ou por extenso, já é dose.
#[rustfmt::skip]
const DE_DOSE: &[&str] = &[
    "mg", "mcg", "ml", "ui", "mgs", "miligrama", "miligramas", "micrograma", "microgramas", "mililitro", "mililitros",
    "comprimido", "comprimidos", "comp", "cp", "cps", "capsula", "capsulas", "dragea", "drageas",
    "gota", "gotas", "ampola", "ampolas", "injecao", "injecoes",
];
#[rustfmt::skip]
const NUMEROS: &[&str] = &[
    "meio", "meia", "um", "uma", "dois", "duas", "tres", "quatro", "cinco", "seis", "sete", "oito", "nove", "dez", "doze",
    "quinze", "vinte", "vinte e cinco", "trinta", "quarenta", "cinquenta", "sessenta", "setenta", "oitenta", "cem",
    "cento", "cento e cinquenta", "duzentos", "duzentas", "trezentos", "quatrocentos", "quinhentos", "mil",
];
/// "Imagine uma gota de água" e "veja a foto de uma injeção" são exercício: com um só, estas não dizem dose.
const UMA_SO: &[&str] = &["gota", "ampola", "injecao"];
/// Um copo se mede em ml sem ser remédio.
const DE_BEBER: &[&str] = &["agua", "cha", "suco", "leite"];

/// Verbo de quem manda tomar. Citar o remédio que a pessoa já usa, numa orientação, pode; mandar tomar, não.
#[rustfmt::skip]
const DE_TOMAR: &[&str] = &[
    "tomar", "tome", "toma", "tomando", "usar", "use", "iniciar", "inicie", "comecar", "comece", "continuar", "continue",
    "manter", "mantenha", "aumentar", "aumente", "diminuir", "diminua", "reduzir", "reduza", "suspender", "suspenda",
    "parar", "pare", "trocar", "troque", "ingerir", "ingira", "aplicar", "aplique",
];

/// Quem escreve isto fala do remédio com alguém ou anota sobre ele: citar não é receitar.
#[rustfmt::skip]
const FALA_DELE: &[&str] = &[
    "psiquiatra", "psiquiatria", "medico", "medica", "neurologista", "encaminhamento", "encaminho", "encaminhar",
    "conversar", "converse", "falar", "fale", "perguntar", "pergunte", "contar", "conte", "avisar", "avise", "levar",
    "leve", "lista", "anotar", "anote", "registrar", "registre", "receitou", "receitado", "receitada",
];

/// Nome curto, marca e fitoterápico que o catálogo guarda de outro jeito ("carbonato de lítio") ou não tem.
#[rustfmt::skip]
const TAMBEM: &[&str] = &[
    "litio", "passiflora", "valeriana", "canabidiol", "cbd", "kava", "hiperico",
    // Atenção, ansiedade e sono.
    "ritalina", "venvanse", "strattera", "atentah", "stavigile", "rivotril", "lexotan", "valium", "olcadil", "lorax",
    "ativan", "apraz", "altrox", "tranquinal", "ansitec", "buspar", "stilnox", "patz", "lioram", "zolfest", "imovane",
    "prysma", "lunesta", "rohypnol", "dalmadorm", "dormonid", "sonebon", "noctal",
    // Humor.
    "zoloft", "assert", "tolrest", "prozac", "daforin", "verotina", "fluxene", "lexapro", "reconter", "espran", "exodus",
    "cipramil", "procimax", "aropax", "paxil", "luvox", "efexor", "venlift", "venlaxin", "pristiq", "cymbalta", "velija",
    "wellbutrin", "zyban", "donaren", "remeron", "valdoxan", "brintellix", "tofranil", "anafranil", "pamelor",
    "tryptanol", "amytril", "carbolitium",
    // Pensamento e crise.
    "seroquel", "zyprexa", "risperdal", "invega", "abilify", "aristab", "geodon", "latuda", "leponex", "haldol",
    "melleril", "neozine", "amplictil", "neuleptil", "equilid", "dogmatil", "socian", "akineton", "fenergan",
    "depakote", "depakene", "tegretol", "trileptal", "lamictal", "lamitor", "topamax", "gardenal", "hidantal",
    "neurontin", "lyrica",
    // Calmante de balcão e emagrecedor.
    "pasalix", "seakalm", "maracugina", "calman", "sintocalmy", "remotiv", "passiflorine",
    "ozempic", "wegovy", "mounjaro", "saxenda", "victoza", "xenical",
];

/// Também são palavra comum ou coisa do corpo ("o abraço solta ocitocina", "apoio frontal"): só dizem remédio sozinhas, no
/// começo do que se escreveu ou logo depois do verbo.
#[rustfmt::skip]
const DUVIDA: &[&str] = &[
    "frontal", "concerta", "pondera", "serenata", "dual", "melatonina", "nicotina", "ocitocina", "insulina", "testosterona",
    "progesterona", "estradiol", "estrogenio", "potassio", "zinco", "ureia", "biotina", "celebra", "convenia",
];
/// Destas, as que começam frase de verdade: "Celebra uma conquista por dia".
const VERBO_COMUM: &[&str] = &["celebra", "convenia", "pondera", "serenata", "dual"];

/// O que se escreveu receita um remédio?
fn e_remedio(i: &Item, c: &Catalogo) -> bool {
    let (nome, como) = (palavras(&i.nome), palavras(&i.instrucao));
    let esta_em = |l: &[&str], x: &String| l.contains(&x.as_str());
    let conhecido =
        |x: &String| !esta_em(DUVIDA, x) && (c.e_substancia(x) || de_marca(x) || esta_em(TAMBEM, x));
    let certo = |p: &[String]| {
        p.iter().any(conhecido) || (2..=3).flat_map(|n| p.windows(n)).any(|j| c.e_substancia(&j.join(" ")))
    };
    let duvida = |p: &[String]| {
        p.iter().enumerate().any(|(n, x)| {
            esta_em(DUVIDA, x)
                && (p.len() == 1
                    || (n == 0 && !esta_em(VERBO_COMUM, x))
                    || p[n.saturating_sub(2)..n].iter().any(|v| esta_em(&DE_TOMAR[..8], v)))
        })
    };
    let dose = |p: &[String]| {
        p.iter().enumerate().any(|(n, x)| {
            let bebe = || p[n..].iter().skip(1).take(2).any(|y| esta_em(DE_BEBER, y));
            // "50mg" chega como uma palavra só.
            let resto = x.trim_start_matches(|c: char| c.is_ascii_digit());
            if resto.len() < x.len() && DE_DOSE[..5].contains(&resto) {
                return !(resto == "ml" && bebe());
            }
            let Some(antes) = n.checked_sub(1).map(|a| &p[a]).filter(|_| esta_em(DE_DOSE, x)) else {
                return false;
            };
            let um = matches!(antes.as_str(), "um" | "uma");
            let numero = antes.starts_with(|c: char| c.is_ascii_digit()) || esta_em(NUMEROS, antes);
            numero && !(um && esta_em(UMA_SO, x)) && !(x == "ml" && bebe())
        })
    };
    // "Não pare", "antes de parar" e "que já toma" não mandam nada.
    let manda = |p: &[String]| {
        p.iter().enumerate().any(|(n, x)| {
            let antes = |k: usize| n.checked_sub(k).map_or("", |a| p[a].as_str());
            esta_em(DE_TOMAR, x)
                && !matches!(antes(1), "nao" | "que" | "ja" | "sem")
                && !(antes(1) == "de" && antes(2) == "antes")
        })
    };
    // "Conversar com o psiquiatra sobre a sertralina" é orientação. "Sertralina" sozinha é receita, e no meio de um texto que
    // não fala com ninguém sobre ela também. Curto, começando pelo remédio ou mandando tomar é receita sempre.
    let fala = nome.iter().chain(&como).any(|x| esta_em(FALA_DELE, x));
    let receita = |p: &[String]| {
        duvida(p)
            || (certo(p)
                && (!fala
                    || p.len() <= 4 && !p.iter().any(|x| esta_em(FALA_DELE, x))
                    || certo(&p[..p.len().min(3)])
                    || manda(p)))
    };
    i.medicamento_id.is_some() || receita(&nome) || receita(&como) || dose(&nome) || dose(&como)
}

/// Recusa o que receita remédio, com o número do item. Vale ao guardar e de novo ao assinar.
///
/// # Errors
/// `remedio_na_prescricao`.
pub fn sem_remedio(itens: &[Item], catalogo: &Catalogo) -> Resposta<()> {
    match itens.iter().position(|i| e_remedio(i, catalogo)) {
        None => Ok(()),
        Some(n) => Err(Erro::invalido(
            "remedio_na_prescricao",
            format!(
                "Item {}: psicólogo não prescreve remédio. Se for o caso, encaminhe ao psiquiatra.",
                n + 1
            ),
        )),
    }
}

/// Confere as faixas e tira tudo o que é de remédio.
///
/// # Errors
/// `remedio_na_prescricao`, ou `item_invalido` com o número do item, sem repetir o que foi escrito.
pub fn arruma(itens: &mut [Item], catalogo: &Catalogo) -> Resposta<()> {
    let recusa = |n: usize, oque: &str| {
        Err(Erro::invalido("item_invalido", format!("Item {}: confira {oque}.", n + 1)))
    };
    if itens.len() > 30 {
        return Err(Erro::invalido("item_invalido", "A prescrição tem no máximo 30 itens."));
    }
    sem_remedio(itens, catalogo)?;
    for (n, i) in itens.iter_mut().enumerate() {
        *i = Item {
            nome: i.nome.trim().to_owned(),
            instrucao: i.instrucao.trim().to_owned(),
            vezes: i.vezes,
            se_precisar: i.se_precisar,
            dias: i.dias,
            continuo: i.continuo,
            ..Item::default()
        };
        if i.nome.contains('\0') || !(2..=160).contains(&i.nome.chars().count()) {
            return recusa(n, "o nome");
        }
        if i.instrucao.contains('\0') || i.instrucao.chars().count() > 1500 {
            return recusa(n, "como fazer, que passou de 1.500 letras");
        }
        if i.vezes.is_some_and(|v| !(1..=24).contains(&v)) {
            return recusa(n, "quantas vezes por dia");
        }
        if i.dias.is_some_and(|d| !(1..=365).contains(&d)) || (i.dias.is_some() && i.continuo) {
            return recusa(n, "até quando");
        }
    }
    Ok(())
}

/// Diz como fazer. Quando e até quando ajudam, mas um encaminhamento não tem nenhum dos dois.
#[must_use]
pub fn completo(i: &Item) -> bool {
    !i.instrucao.is_empty()
}

fn quando(i: &Item) -> Option<String> {
    let mut t = vec![];
    match i.vezes {
        Some(1) => t.push("uma vez por dia".to_owned()),
        Some(v) => t.push(format!("{v} vezes por dia")),
        None => {}
    }
    if i.se_precisar {
        t.push("quando precisar".into());
    }
    if let Some(d) = i.dias {
        t.push(format!("por {d} {}", if d == 1 { "dia" } else { "dias" }));
    } else if i.continuo {
        t.push("até conversarmos de novo".into());
    }
    (!t.is_empty()).then(|| frase(&t.join(", ")))
}

pub fn no_papel(i: &Item) -> ItemReceita {
    ItemReceita { nome: i.nome.clone(), quantidade: None, instrucao: frase(&i.instrucao), nota: quando(i) }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::catalogo::testes::exemplo;

    fn i(nome: &str, instrucao: &str) -> Item {
        Item { nome: nome.into(), instrucao: instrucao.into(), ..Item::default() }
    }

    #[test]
    fn remedio_nao_entra_e_cuidado_entra() {
        let c = exemplo();
        for (nome, como) in [
            ("Amoxicilina", "de 8 em 8 horas"),
            ("Tylenol", "quando doer"),
            ("Para dormir", "1 comprimido antes de deitar"),
            ("Para dormir", "50mg à noite"),
            ("Rotina da noite", "tomar amoxicilina e deitar"),
            ("Amoxicilina antes de deitar toda noite", "até a próxima sessão"),
            ("Para dormir", "amoxicilina à noite"),
            ("Lítio", "à noite"),
            ("Sono", "melatonina uma hora antes de deitar"),
            ("Frontal", "à noite, por 7 dias"),
            ("Ansitec", "de manhã"),
            ("Rotina da manhã", "Depois do café, use Ozempic uma vez por semana"),
            ("Para dormir", "Um comprimido inteiro antes de deitar"),
            ("Para dormir", "meio comprimido, se precisar"),
            ("Calma", "cinquenta miligramas depois do almoço"),
            ("Calma", "Pingue duas gotas embaixo da língua"),
            ("Rotina da noite", "Banho morno, luz baixa, celular longe da cama e amoxicilina"),
            ("Rotina da noite", "Banho morno, luz baixa, celular longe da cama e Rivotril"),
            ("Encaminhamento ao psiquiatra", "Aumentar a amoxicilina até a consulta"),
            ("Encaminhamento", "Amoxicilina, conforme o médico"),
        ] {
            let e = arruma(&mut [i(nome, como)], &c).unwrap_err();
            assert!(format!("{e:?}").contains("remedio_na_prescricao"), "{nome}: {como}");
        }
        for (nome, como) in [
            ("Respiração em quatro tempos", "Puxe o ar contando 4, segure 4, solte em 6. Repita 5 vezes"),
            (
                "Encaminhamento ao psiquiatra",
                "Levar a lista do que já usa, com a amoxicilina que está terminando",
            ),
            ("Registro de pensamentos", "Anote a situação, o pensamento e o que sentiu, de 0 a 10"),
            ("Caminhada", "Trinta minutos, três vezes por semana, de preferência de manhã"),
            ("Encaminhamento", "Conversar com o psiquiatra sobre o lítio e os exames que ele pede"),
            ("Encaminhamento ao psiquiatra", "Avaliar o remédio. A pessoa já toma amoxicilina há dois meses"),
            ("Combinado", "Não pare a amoxicilina sem falar com o médico"),
            ("Celebra uma conquista por dia", "Pequena também vale"),
            ("Abraço", "Vinte segundos com alguém de quem gosta: o corpo solta ocitocina"),
            ("Higiene do sono", "Luz baixa duas horas antes: a tela atrasa a melatonina"),
            ("Água", "Beba 300 ml de água ao acordar"),
            ("Atenção plena", "Imagine uma gota de água caindo, por cinco minutos"),
            ("Exposição", "Veja a foto de uma injeção por dois minutos e anote o medo"),
            ("Postura", "Apoio frontal na parede, dez repetições"),
            ("Tomar decisões", "Liste prós e contras. Use a respiração antes de responder"),
            ("Diário do cigarro", "Anote a hora e o que sentia. A falta de nicotina passa em minutos"),
        ] {
            assert!(arruma(&mut [i(nome, como)], &c).is_ok(), "{nome}: {como}");
        }
    }

    /// Rascunho de antes da regra, ou que entrou por outro caminho, também não vira papel assinado.
    #[test]
    fn ao_assinar_confere_de_novo() {
        let c = exemplo();
        assert!(sem_remedio(&[i("Diário", "Escreva"), i("Frontal", "à noite")], &c).is_err());
        assert!(sem_remedio(&[i("Diário", "Escreva")], &c).is_ok());
    }

    #[test]
    fn o_que_e_de_remedio_sai_do_item() {
        let mut l = [Item {
            dose: Some(1.0),
            quantidade: Some(20),
            unidade: "folha".into(),
            ..i(" Diário ", "Escreva")
        }];
        arruma(&mut l, &exemplo()).unwrap();
        assert_eq!(l[0], i("Diário", "Escreva"));
    }

    #[test]
    fn no_papel_diz_como_e_ate_quando() {
        let r = no_papel(&Item { vezes: Some(2), dias: Some(7), ..i("Respiração", "conte até quatro") });
        assert_eq!(
            (r.instrucao.as_str(), r.nota.as_deref()),
            ("Conte até quatro.", Some("2 vezes por dia, por 7 dias."))
        );
        let r = no_papel(&i("Encaminhamento", "Ao psiquiatra."));
        assert_eq!((r.quantidade, r.nota), (None, None));
    }
}
