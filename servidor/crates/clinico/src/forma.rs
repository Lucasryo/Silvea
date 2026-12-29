//! Por onde o remédio foi feito para entrar, lido do nome e da unidade. Serve à folha de infusão: xarope não vai na
//! veia. O que não dá para saber fica sem forma, e aí ninguém avisa nada.
//!
//! Quais combinações pedem aviso precisa da conferência de um profissional antes de valer para paciente de verdade.

use crate::texto::palavras;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forma {
    Injetavel,
    Boca,
    /// Pele, olho, ouvido, nariz, pulmão, vagina ou reto.
    Local,
}

const INJETAVEL: &[&str] = &["injetavel", "injetaveis", "ampola", "ampolas"];
/// Vem antes das de boca: "comprimido vaginal" e "gotas para o ouvido" não se tomam.
#[rustfmt::skip]
const LOCAL: &[&str] = &[
    "creme", "pomada", "locao", "xampu", "adesivo", "colirio", "olhos", "ouvido", "nasal", "inalar", "inalacao",
    "nebulizacao", "vaginal", "ovulo", "ovulos", "supositorio", "supositorios", "retal",
];
#[rustfmt::skip]
const BOCA: &[&str] = &[
    "xarope", "comprimido", "comprimidos", "capsula", "capsulas", "dragea", "drageas", "gotas", "sache", "saches",
    "sublingual", "mastigavel", "efervescente", "oral",
];

/// `unidade` só do que está no catálogo. A de um nome escrito à mão é palpite da tela, e não diz a forma.
pub fn forma(nome: &str, unidade: Option<&str>) -> Option<Forma> {
    let p = palavras(nome);
    let diz = |l: &[&str]| p.iter().any(|x| l.contains(&x.as_str()));
    if diz(INJETAVEL) {
        return Some(Forma::Injetavel);
    }
    if diz(LOCAL) {
        return Some(Forma::Local);
    }
    if diz(BOCA) {
        return Some(Forma::Boca);
    }
    match unidade? {
        "ampola" => Some(Forma::Injetavel),
        "aplicação" | "adesivo" | "óvulo" | "supositório" | "jato" => Some(Forma::Local),
        "comprimido" | "cápsula" | "sachê" | "ml" | "gota" => Some(Forma::Boca),
        _ => None,
    }
}

#[cfg(test)]
mod testes {
    use super::{Forma::*, *};

    #[test]
    fn a_forma_sai_do_nome_e_no_catalogo_tambem_da_unidade() {
        for (nome, unidade, e) in [
            ("Dexametasona 0,1 mg/ml, xarope", Some("ml"), Some(Boca)),
            ("Dexametasona 4 mg", Some("comprimido"), Some(Boca)),
            ("Dexametasona 1 mg/g, creme", Some("aplicação"), Some(Local)),
            ("Dexametasona 1 mg/ml, colírio", Some("gota"), Some(Local)),
            ("Dipirona 500 mg/ml, injetável", Some("ampola"), Some(Injetavel)),
            ("Dipirona 50 mg/ml, solução", Some("ml"), Some(Boca)),
            ("Minoxidil 50 mg/ml, solução para a pele", Some("aplicação"), Some(Local)),
            ("Isoconazol 600 mg, vaginal", Some("comprimido"), Some(Local)),
            ("Formoterol 12 mcg, para inalar", Some("cápsula"), Some(Local)),
            ("Insulina humana 100 UI/ml, injetável", Some("unidade"), Some(Injetavel)),
            // Escrito à mão: só o que a palavra diz sem dúvida.
            ("Dipirona gotas", None, Some(Boca)),
            ("Omeprazol frasco-ampola 40 mg", None, Some(Injetavel)),
            ("Solução de Ringer", None, None),
            ("Complexo B", None, None),
        ] {
            assert_eq!(forma(nome, unidade), e, "{nome}");
        }
    }

    /// O catálogo de verdade inteiro: nome novo que ninguém sabe classificar aparece aqui.
    #[test]
    fn todo_remedio_do_catalogo_tem_forma() {
        for l in include_str!("../../../../banco/catalogo/medicamentos.tsv").lines() {
            let mut c = l.split('\t');
            let (nome, unidade) = (c.next().unwrap(), c.next().unwrap());
            let f = forma(nome, Some(unidade));
            assert!(f.is_some(), "{nome}, {unidade}");
            assert_eq!(f == Some(Injetavel), nome.ends_with(", injetável"), "{nome}");
        }
    }
}
