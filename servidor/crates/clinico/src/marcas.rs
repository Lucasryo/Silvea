//! O que cada marca leva e em que folha cada substância sai. As tabelas estão em `banco/catalogo`, com a origem em
//! `MARCAS-ORIGEM.md`, e vêm compiladas: são iguais para todas as clínicas e não têm dado de ninguém.
//! Pede leitura de profissional de saúde antes de valer para paciente de verdade.

use std::{collections::HashMap, sync::LazyLock};

use crate::{
    avisos::{ABREVIADOS, APELIDOS, COMUNS, FAMILIAS},
    catalogo::{Catalogo, Folha},
    texto::palavras,
};

/// Em que folha sai, e o que mais a farmácia pede.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Regra {
    pub folha: Folha,
    /// Lista da Portaria 344. Vazia também no controlado que o adendo manda em receita, e não em talonário.
    pub lista: Option<&'static str>,
    /// GLP-1: fica na farmácia sem ser antibiótico nem controlado.
    pub retida: bool,
}

impl Regra {
    /// Fica retida na farmácia, por um motivo ou por outro.
    #[must_use]
    pub fn cuidadosa(self) -> bool {
        self.retida || self.folha != Folha::Simples
    }
    fn de(tipo: &str, lista: &'static str) -> Self {
        Self {
            folha: match tipo {
                "controlado" => Folha::Controlado,
                "antibiotico" => Folha::Antibiotico,
                _ => Folha::Simples,
            },
            lista: Some(lista).filter(|l| !l.is_empty() && *l != "adendo"),
            retida: tipo == "retida",
        }
    }
    /// A mais cuidadosa das duas. Entre listas, a que pede talonário.
    fn com(self, o: Self) -> Self {
        let pede = |r: Self| r.lista.is_some_and(|l| !matches!(l, "C1" | "C5"));
        let folha = self.folha.max(o.folha);
        let lista = if pede(o) && !pede(self) { o.lista } else { self.lista.or(o.lista) };
        Self { folha, lista, retida: self.retida || o.retida }
    }
}

#[derive(Debug)]
pub struct Marca {
    /// A que manda na folha vem na frente.
    pub leva: Vec<&'static str>,
    pub regra: Regra,
}

static MARCAS: LazyLock<HashMap<&'static str, Marca>> = LazyLock::new(|| {
    include_str!("../../../../banco/catalogo/marcas.tsv")
        .lines()
        .filter_map(|l| {
            let mut c = l.split('\t');
            let (nome, leva) = (c.next()?, c.next()?.split('|').collect());
            Some((nome, Marca { leva, regra: Regra::de(c.next()?, c.next()?) }))
        })
        .collect()
});
static SUBSTANCIAS: LazyLock<HashMap<&'static str, Regra>> = LazyLock::new(|| {
    include_str!("../../../../banco/catalogo/substancias.tsv")
        .lines()
        .filter_map(|l| {
            let mut c = l.split('\t');
            Some((c.next()?, Regra::de(c.next()?, c.next()?)))
        })
        .chain(SEM_O_SAL.iter().map(|n| (*n, Regra::default())))
        .collect()
});

/// Marca que também é palavra de todo dia: só vale no começo do nome.
#[rustfmt::skip]
const DE_TODO_DIA: &[&str] = &[
    "adapta", "alpes", "amora", "andes", "aria", "arpejo", "assert", "atesto", "aura", "balance", "celebra", "concerta",
    "constante", "dominus", "ferro", "focus", "frontal", "gaudy", "grece", "halo", "label", "level", "limiar", "lumbra", "neural",
    "opera", "plenty", "pondera", "praiva", "prompt", "regressa", "rosa", "serenata", "sonata", "spark", "stabil", "tempora",
    "turno", "visual", "vivencia",
];
/// Nome do dia a dia que o registro só traz por extenso ("bissulfato de clopidogrel"), dentro de uma mistura, ou que é
/// suplemento. Todos de receita simples: nenhum está nas listas da Portaria 344 nem na de antimicrobianos.
#[rustfmt::skip]
const SEM_O_SAL: &[&str] = &[
    "clobetasona", "clopidogrel", "dabigatrana", "flumetasona", "fluocortolona", "hidroxiprogesterona", "insulina", "isossorbida",
    "loteprednol", "melatonina", "neostigmina", "pentamidina", "pizotifeno", "pralidoxima", "rimegepanto", "sacubitril",
    "sunitinibe", "trametinibe",
];
/// Receita que a farmácia de manipulação faz: o nome não diz tudo o que vai dentro.
pub const MANIPULADA: &[&str] = &["formula", "manipulado", "manipulada", "manipular", "magistral", "qsp"];
/// Não está no registro de medicamento, e ninguém precisa de dúvida para saber que é receita simples.
const SIMPLES: &[&str] = &["vitamina", "soro", "protetor", "hidratante", "suplemento", "probiotico"];

/// Palavra de forma, de medida ou curta demais para ser nome.
fn pula(p: &str) -> bool {
    p.len() < 3 || p.starts_with(|c: char| c.is_ascii_digit()) || COMUNS.contains(&p)
}

/// O começo do nome, com e sem o que se pula: "sulfato ferroso" é nome, "comprimido de Torsilax" começa no Torsilax.
fn comecos(p: &[String]) -> impl Iterator<Item = &[String]> {
    let n = p.iter().take_while(|w| pula(w)).count();
    [p, &p[n..]].into_iter().take(if n == 0 { 1 } else { 2 })
}

/// A marca que abre o nome. A de mais palavras ganha: "Buscopan Composto" não é "Buscopan".
pub fn na_frente(p: &[String]) -> Option<(&'static str, &'static Marca)> {
    comecos(p).find_map(|p| {
        (1..=p.len().min(4))
            .rev()
            .find_map(|n| MARCAS.get_key_value(p[..n].join(" ").as_str()).map(|(nome, m)| (*nome, m)))
    })
}

/// O começo de uma marca só, para quem ainda está digitando.
pub fn comeca_com(texto: &str) -> Option<(&'static str, &'static Marca)> {
    if texto.len() < 4 {
        return None;
    }
    MARCAS
        .iter()
        .filter(|(n, _)| n.starts_with(texto))
        .map(|(n, m)| (*n, m))
        .min_by_key(|(n, _)| (n.len(), *n))
}

/// Substâncias da tabela citadas em qualquer lugar, e as marcas que pedem cuidado também fora do começo.
fn citadas(p: &[String]) -> impl Iterator<Item = Regra> + '_ {
    let janelas = (1..=3).flat_map(|n| p.windows(n)).map(|j| j.join(" "));
    janelas.filter_map(|j| {
        let marca = || {
            MARCAS
                .get(j.as_str())
                .filter(|m| j.len() > 4 && m.regra.cuidadosa() && !DE_TODO_DIA.contains(&j.as_str()))
                .map(|m| m.regra)
        };
        SUBSTANCIAS.get(j.as_str()).copied().or_else(marca)
    })
}

/// O que se sabe de um nome escrito à mão.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sabe {
    /// O nome é de um remédio que se conhece. Falso não é simples: é não saber.
    pub conhecido: bool,
    pub regra: Regra,
}

#[must_use]
pub fn sabe(nome: &str, c: &Catalogo) -> Sabe {
    let p = palavras(nome);
    let do_catalogo = |r: &crate::catalogo::Remedio| Regra {
        folha: r.tipo,
        lista: r.lista.as_deref().and_then(|l| LISTAS.iter().find(|x| **x == l).copied()),
        retida: false,
    };
    let marca = na_frente(&p).map(|(_, m)| m.regra);
    // "Amoxi" é antibiótico como a amoxicilina: a abreviação leva à substância, e ela diz a folha.
    let apelidadas = ABREVIADOS
        .iter()
        .filter(|(a, _)| p.iter().any(|w| w == a))
        .flat_map(|(_, leva)| leva.iter().map(|s| regra_de(s)));
    let regra = c
        .citados(&p)
        .map(do_catalogo)
        .chain(citadas(&p))
        .chain(marca)
        .chain(apelidadas)
        .fold(Regra::default(), Regra::com);
    let substancia = |p: &[String]| {
        (1..=p.len().min(3)).any(|n| {
            let j = p[..n].join(" ");
            c.e_substancia(&j) || SUBSTANCIAS.contains_key(j.as_str())
        })
    };
    let da_rua = |p: &[String]| {
        crate::avisos::da_marca(p).is_some()
            || p.first().is_some_and(|w| ABREVIADOS.iter().any(|(a, _)| a == w))
            || p.first().is_some_and(|w| SIMPLES.contains(&w.as_str()))
    };
    let manipulada = p.iter().any(|w| MANIPULADA.contains(&w.as_str()));
    let conhecido = (regra.cuidadosa()
        || (!manipulada && (marca.is_some() || comecos(&p).any(|p| substancia(p) || da_rua(p)))))
        // O primeiro nome conhecido não responde pelo segundo: "Dipirona 500 mg + clonazepan 2 mg".
        && crate::dentro::estranho_no_nome(nome, c).is_none();
    Sabe { conhecido, regra }
}
const LISTAS: [&str; 9] = ["A1", "A2", "A3", "B1", "B2", "C1", "C2", "C3", "C5"];

/// Marca que também é palavra de todo dia.
#[must_use]
pub fn de_todo_dia(nome: &str) -> bool {
    DE_TODO_DIA.contains(&nome)
}

/// Troca, falta, sobra e duas letras invertidas contam um cada. Para na que passar de `ate`.
pub fn distancia(a: &[u8], b: &[u8], ate: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > ate {
        return None;
    }
    let mut antes2: Vec<usize> = vec![];
    let mut antes: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut linha = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let troca = antes[j - 1] + usize::from(a[i - 1] != b[j - 1]);
            linha[j] = troca.min(antes[j] + 1).min(linha[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                linha[j] = linha[j].min(antes2[j - 2] + 1);
            }
        }
        if linha.iter().all(|d| *d > ate) {
            return None;
        }
        antes2 = std::mem::replace(&mut antes, linha);
    }
    antes.last().copied().filter(|d| *d <= ate)
}

/// Os nomes de uma palavra só com que um erro de escrita se compara: as famílias da alergia, os apelidos, e o que pede
/// cuidado na farmácia. Nome simples fica fora: errar entre dois simples não muda a folha, e a lista toda acharia parente
/// em qualquer palavra.
static VOCABULARIO: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let familias = FAMILIAS.iter().flat_map(|f| f.nomes.iter().chain(f.membros)).copied();
    let apelidos = APELIDOS.iter().flat_map(|(a, leva)| std::iter::once(a).chain(leva.iter())).copied();
    let marcas = MARCAS.iter().filter(|(_, m)| m.regra.cuidadosa()).map(|(n, _)| *n);
    let substancias = SUBSTANCIAS.iter().filter(|(_, r)| r.cuidadosa()).map(|(n, _)| *n);
    let mut v: Vec<_> = familias
        .chain(apelidos)
        .chain(marcas)
        .chain(substancias)
        .filter(|n| n.len() > 5 && n.bytes().all(|c| c.is_ascii_lowercase()) && !DE_TODO_DIA.contains(n))
        .collect();
    v.sort_unstable();
    v.dedup();
    v
});

/// Palavra de todo dia a uma letra de um nome de remédio. Não é erro de escrita de ninguém.
#[rustfmt::skip]
const PALAVRA: &[&str] = &[
    "adaptar", "alivia", "alivio", "andador", "atenta", "atento", "aumenta", "avental", "buscar", "carona", "confira", "convenio",
    "cristalina", "depressa", "depressao", "desenho", "dormir", "enteral", "fibras", "flutua", "harmonia", "limpar", "mantida",
    "mantidas", "maxima", "melhora", "melhorar", "melhoras", "melissa", "motiva", "neutro", "panico", "pararam", "parkinson",
    "periodontal", "pratico", "progressao", "progresso", "proteina", "recolher", "regressao", "rotina", "separa", "social", "toques",
    "toxina", "ultima",
];

/// Os mais próximos de uma palavra que ninguém conhece, com todos os que empataram: uma letra de diferença, ou duas em nome
/// de oito letras ou mais que comece e acabe igual.
#[must_use]
pub fn parece(palavra: &str) -> Option<Vec<&'static str>> {
    let conhecida = SUBSTANCIAS.contains_key(palavra) || MARCAS.contains_key(palavra);
    if palavra.len() < 6 || pula(palavra) || conhecida || PALAVRA.contains(&palavra) {
        return None;
    }
    let ate = if palavra.len() < 8 { 1 } else { 2 };
    let mut menor = ate + 1;
    let mut nomes = vec![];
    for n in VOCABULARIO.iter() {
        let (a, b) = (n.as_bytes(), palavra.as_bytes());
        let ate = if a[..4] == b[..4] && a[a.len() - 2..] == b[b.len() - 2..] { ate } else { 1 };
        let Some(d) = distancia(palavra.as_bytes(), n.as_bytes(), ate.min(menor)) else { continue };
        if d < menor {
            (menor, nomes) = (d, vec![]);
        }
        nomes.push(*n);
    }
    (!nomes.is_empty()).then_some(nomes)
}

/// O nome é de um GLP-1, pela substância ou pela marca?
#[must_use]
pub fn retida(nome: &str) -> bool {
    let p = palavras(nome);
    citadas(&p).chain(na_frente(&p).map(|(_, m)| m.regra)).any(|r| r.retida)
}

/// A regra de um nome do vocabulário, para dizer por que ele importa.
#[must_use]
pub fn regra_de(nome: &str) -> Regra {
    SUBSTANCIAS.get(nome).copied().or_else(|| MARCAS.get(nome).map(|m| m.regra)).unwrap_or_default()
}

/// A palavra sozinha é uma substância ou uma marca registrada?
#[must_use]
pub fn registrado(nome: &str) -> bool {
    SUBSTANCIAS.contains_key(nome) || (MARCAS.contains_key(nome) && !de_todo_dia(nome))
}

/// As misturas do registro, cada uma com o que leva.
pub fn misturas() -> impl Iterator<Item = &'static [&'static str]> {
    MARCAS.values().map(|m| m.leva.as_slice()).filter(|l| l.len() > 1)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn as_tabelas_abrem_inteiras_e_sem_repetir() {
        let marcas = include_str!("../../../../banco/catalogo/marcas.tsv").lines().count();
        let substancias = include_str!("../../../../banco/catalogo/substancias.tsv").lines().count();
        assert!(marcas > 12_000 && MARCAS.len() == marcas, "{marcas}");
        assert!(substancias > 2_000 && SUBSTANCIAS.len() == substancias + SEM_O_SAL.len(), "{substancias}");
        for (n, m) in MARCAS.iter() {
            assert!(!m.leva.is_empty() && palavras(n).join(" ") == **n, "{n}");
        }
    }

    /// O nome do dia a dia, sem o sal do registro, e a abreviação de quem escreve com pressa.
    #[test]
    fn nome_sem_o_sal_e_abreviado_se_conhecem() {
        let c = crate::avisos::testes::de_verdade();
        for n in [
            "Clopidogrel 75 mg",
            "Melatonina 0,21 mg",
            "Insulina regular",
            "Dabigatrana 150 mg",
            "Sacubitril + valsartana 49/51 mg",
            "Losar 50 mg",
        ] {
            let s = sabe(n, &c);
            assert!(s.conhecido && s.regra == Regra::default(), "{n}: {s:?}");
        }
        assert_eq!(sabe("Amoxi 500 mg", &c).regra.folha, Folha::Antibiotico);
        assert_eq!(sabe("Clona 2 mg", &c).regra, regra_de("clonazepam"));
        assert!(!sabe("Dipirona 500 mg + clonazepan 2 mg", &c).conhecido);
    }

    #[test]
    fn distancia_conta_troca_falta_sobra_e_inversao() {
        let d = |a: &str, b: &str| distancia(a.as_bytes(), b.as_bytes(), 2);
        assert_eq!(d("clonazepan", "clonazepam"), Some(1));
        assert_eq!(d("rivortil", "rivotril"), Some(1));
        assert_eq!(d("dipirnoa", "dipirona"), Some(1));
        assert_eq!(d("amoxilina", "amoxicilina"), Some(2));
        assert_eq!(d("camomila", "amoxicilina"), None);
    }

    #[test]
    fn o_erro_acha_o_nome_e_a_palavra_comum_nao() {
        for (errado, certo) in [
            ("clonazepan", "clonazepam"),
            ("duraston", "durateston"),
            ("amoxilina", "amoxicilina"),
            ("voltarem", "voltaren"),
            ("penicelina", "penicilina"),
            ("dipirina", "dipirona"),
            ("ritalinna", "ritalina"),
        ] {
            assert!(parece(errado).is_some_and(|p| p.contains(&certo)), "{errado}: {:?}", parece(errado));
        }
        for p in [
            "cefaleia",
            "camomila",
            "camarao",
            "frango",
            "poeira",
            "melissa",
            "compressa",
            "hidratacao",
            "repouso",
            "fisioterapia",
        ] {
            assert_eq!(parece(p), None, "{p}");
        }
    }
}
