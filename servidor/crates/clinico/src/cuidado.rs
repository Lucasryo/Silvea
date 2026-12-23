//! Prescrição de cuidado: o que a psicologia assina. Prática, exercício, orientação e encaminhamento, nunca remédio. A Lei
//! 4.119/1962, artigo 13, dá à psicologia métodos e técnicas psicológicas; a Resolução CFP 6/2019 não cita medicamento em
//! documento nenhum. Mora na mesma tabela da receita, com o mesmo PIN, o mesmo papel e o mesmo cancelamento.

use std::collections::BTreeSet;

use nucleo::{Erro, Resposta};
use papel::ItemReceita;

use crate::{
    avisos::{Item, de_marca},
    catalogo::Catalogo,
    papel::frase,
    texto::palavras,
};

/// Medida e forma de remédio. Uma delas ao lado de um número já é dose.
const DE_DOSE: &[&str] = &[
    "mg",
    "mcg",
    "ml",
    "ui",
    "comprimido",
    "comprimidos",
    "capsula",
    "capsulas",
    "gota",
    "gotas",
    "ampola",
    "ampolas",
    "injecao",
];
/// Verbo de quem manda tomar. Citar o remédio que a pessoa já usa, numa orientação, pode; mandar tomar, não.
const DE_TOMAR: &[&str] = &[
    "tomar",
    "tome",
    "toma",
    "usar",
    "use",
    "iniciar",
    "inicie",
    "aumentar",
    "aumente",
    "diminuir",
    "diminua",
    "reduzir",
    "reduza",
    "suspender",
    "suspenda",
    "parar",
    "pare",
    "trocar",
    "troque",
];

/// Nome curto, marca e fitoterápico que o catálogo guarda de outro jeito ("carbonato de lítio") ou não tem.
const TAMBEM: &[&str] = &[
    "litio",
    "melatonina",
    "passiflora",
    "valeriana",
    "canabidiol",
    "cbd",
    "ritalina",
    "venvanse",
    "concerta",
    "rivotril",
    "lexotan",
    "valium",
    "zoloft",
    "prozac",
    "lexapro",
    "stilnox",
    "seroquel",
    "zyprexa",
    "risperdal",
    "haldol",
    "depakote",
    "depakene",
    "wellbutrin",
    "efexor",
    "pristiq",
    "cymbalta",
    "donaren",
    "remeron",
    "carbolitium",
    "olcadil",
    "tegretol",
    "lamictal",
];

/// O que se escreveu receita um remédio?
fn e_remedio(i: &Item, c: &Catalogo) -> bool {
    let (nome, como) = (palavras(&i.nome), palavras(&i.instrucao));
    let cita = |p: &[String]| {
        c.citados(p).next().is_some() || p.iter().any(|x| de_marca(x) || TAMBEM.contains(&x.as_str()))
    };
    let dose = |p: &[String]| {
        p.windows(2).any(|d| d[0].starts_with(|c: char| c.is_ascii_digit()) && DE_DOSE.contains(&d[1].as_str()))
            // "50mg" chega como uma palavra só.
            || p.iter().any(|x| {
                let resto = x.trim_start_matches(|c: char| c.is_ascii_digit());
                resto.len() < x.len() && DE_DOSE[..4].contains(&resto)
            })
    };
    let manda: BTreeSet<_> = DE_TOMAR.iter().copied().collect();
    let tomar = |p: &[String]| p.iter().any(|x| manda.contains(x.as_str()));
    // "Conversar com o psiquiatra sobre a sertralina" é orientação. "Sertralina" sozinha é receita.
    // Curto, começando pelo remédio ou mandando tomar: nos três casos é receita.
    let receita = |p: &[String]| cita(p) && (p.len() <= 4 || cita(&p[..3]) || tomar(p));
    i.medicamento_id.is_some() || receita(&nome) || receita(&como) || dose(&nome) || dose(&como)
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
    for (n, i) in itens.iter_mut().enumerate() {
        if e_remedio(i, catalogo) {
            return Err(Erro::invalido(
                "remedio_na_prescricao",
                format!(
                    "Item {}: psicólogo não prescreve remédio. Se for o caso, encaminhe ao psiquiatra.",
                    n + 1
                ),
            ));
        }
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
        ] {
            assert!(arruma(&mut [i(nome, como)], &c).is_ok(), "{nome}: {como}");
        }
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
