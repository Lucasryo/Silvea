//! O remédio que ficou no jeito de tomar de outro. Ali ele não passa pela conferência de alergia, de tipo nem de folha, e
//! sai no papel do mesmo jeito. Quando a frase manda tomar, a receita não se assina. Quando só cita, pode ser cuidado ou
//! pode ser remédio: quem diz é a pessoa, e fica guardado que ela disse.

use std::{cell::LazyCell, collections::BTreeSet};

use crate::{
    avisos::{APELIDOS, Aviso, COMUNS, FAMILIAS, Item, Tipo, com_maiuscula, leva_de, olhada, so_familia},
    catalogo::Catalogo,
    marcas,
    texto::{limpa, palavras},
};

/// Uma palavra ou um número, e onde está no texto.
struct Pedaco {
    limpo: String,
    ini: usize,
    fim: usize,
    /// Há vírgula, barra, sinal de mais ou parêntese antes dele: começa outra coisa.
    corta: bool,
    /// Há ponto, ponto e vírgula ou linha nova antes dele: começa outra frase.
    frase: bool,
}

fn pedacos(t: &str) -> Vec<Pedaco> {
    let mut v: Vec<Pedaco> = vec![];
    let (mut corta, mut frase, mut anterior) = (true, true, ' ');
    let mut letras = t.char_indices().peekable();
    while let Some((n, c)) = letras.next() {
        let fim = n + c.len_utf8();
        // "1.000" e "12,5" são um número só.
        let no_numero = matches!(c, '.' | ',')
            && anterior.is_ascii_digit()
            && letras.peek().is_some_and(|(_, d)| d.is_ascii_digit());
        // O acento pode vir solto, depois da letra dele.
        let solto = ('\u{300}'..='\u{36f}').contains(&c);
        if c.is_alphanumeric() || no_numero || solto {
            let segue = v.last().is_some_and(|p| {
                let numero = p.limpo.starts_with(|c: char| c.is_ascii_digit());
                p.fim == n && (numero == c.is_ascii_digit() || no_numero || solto)
            });
            match v.last_mut().filter(|_| segue) {
                Some(p) => p.fim = fim,
                None => {
                    v.push(Pedaco { limpo: String::new(), ini: n, fim, corta, frase });
                    (corta, frase) = (false, false);
                }
            }
            if let Some(p) = v.last_mut() {
                p.limpo.push_str(&limpa(&t[n..fim]));
            }
        } else {
            frase |= matches!(c, '.' | ';' | '\n');
            corta |= frase || matches!(c, ',' | ':' | '+' | '(' | ')' | '/');
        }
        anterior = c;
    }
    v
}

/// O que também é comida, tempero, soro ou exame. Sozinho não é remédio a mais; com o tamanho escrito, pergunta.
#[rustfmt::skip]
const COMIDA: &[&str] = &[
    "acucar", "agua", "alcool", "alho", "amido", "aveia", "boldo", "cafe", "cafeina", "calcio", "camomila", "canela", "cha",
    "cobre", "colageno", "creatina", "erva", "ferro", "fibra", "fluor", "fosforo", "gengibre", "glicose", "guarana", "hortela",
    "iodo", "lactose", "laranja", "leite", "limao", "magnesio", "maracuja", "mel", "melissa", "oleo", "omega", "oxigenio",
    "pimenta", "potassio", "probiotico", "proteina", "sacarose", "sal", "selenio", "sodio", "soro", "ureia", "vitamina", "zinco",
];
/// Palavra do jeito de tomar que também está no registro como nome.
#[rustfmt::skip]
const DO_JEITO: &[&str] = &[
    "associacoes", "ativa", "ativo", "aval", "banho", "base", "boca", "calma", "cansaco", "certo", "cicatrizante",
    "cloro", "complemento", "constante", "controle", "creme", "dali", "digestivo", "dor", "dores", "dormir", "dupla",
    "elixir", "febre", "final", "forma", "gargarejo", "gelatina", "gripe", "hidratante", "higiene", "inalacao",
    "intestino", "junto", "laxante", "limpeza", "livre", "massagem", "maxima", "maximo", "minima", "minimo",
    "natural", "nesta", "normal", "nova", "pastilha", "pele", "perola", "pomada", "protetor", "prumo", "refeicao",
    "regular", "repouso", "rotina", "sabonete", "segura", "shampoo", "sono", "talco", "tosse", "total", "unico",
    "unidade", "vida", "xampu",
];
/// O que segue o remédio e diz quanto.
#[rustfmt::skip]
const DOSE: &[&str] = &[
    "comprimido", "comprimidos", "cp", "cps", "cpr", "comp", "capsula", "capsulas", "caps", "gota", "gotas", "gts", "jato",
    "jatos", "ampola", "ampolas", "sache", "saches", "colher", "colheres", "adesivo", "adesivos", "puff", "puffs", "aplicacao",
    "aplicacoes", "dose", "doses", "supositorio", "supositorios", "dragea", "drageas", "frasco", "frascos",
];
const TAMANHO: &[&str] = &["mg", "mcg", "ug", "g", "ui", "meq", "ml"];
const QUANTOS: &[&str] = &["um", "uma", "dois", "duas", "tres", "meio", "meia", "½"];
/// Entre o nome e a dose: "dipirona sódica 500 mg", "salbutamol spray 2 jatos".
#[rustfmt::skip]
const DO_NOME: &[&str] = &[
    "sodica", "sodico", "potassica", "potassico", "calcica", "calcico", "magnesica", "magnesico", "monoidratada",
    "monoidratado", "triidratada", "retard", "xr", "sr", "lp", "forte", "duo", "infantil", "pediatrico", "xarope", "creme",
    "pomada", "gel", "spray", "colirio", "solucao", "suspensao", "injetavel", "sublingual", "efervescente", "nasal", "de",
];
/// Sal dito antes do nome: "cloridrato de sertralina". O nome começa nele.
#[rustfmt::skip]
const SAL: &[&str] = &[
    "cloridrato", "dicloridrato", "bromidrato", "maleato", "besilato", "succinato", "tartarato", "hemitartarato", "fosfato",
    "sulfato", "acetato", "propionato", "dipropionato", "furoato", "valerato", "nitrato", "mesilato", "fumarato", "citrato",
    "oxalato", "decanoato", "enantato",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sei {
    /// Está no catálogo, nas listas da norma ou nos apelidos.
    Sim,
    /// Está só no registro de marcas, ou é também comida.
    Talvez,
}

/// O nome que começa em `n`: quantos pedaços ele tem e quanto se sabe dele. O mais comprido ganha.
fn nome_em(p: &[Pedaco], n: usize, c: &Catalogo) -> Option<(usize, Sei)> {
    let inteiro = |k: usize| p.get(n..n + k).filter(|v| v[1..].iter().all(|x| !x.corta));
    (1..=4).rev().find_map(|k| {
        let v = inteiro(k)?;
        let nome = v.iter().map(|x| x.limpo.as_str()).collect::<Vec<_>>().join(" ");
        // No plural também: "os corticoides" não é nome, "aspirinas" é.
        let um = if k == 1 && nome.len() > 5 { nome.strip_suffix('s').unwrap_or(&nome) } else { &nome };
        if nome.len() < 3 || nome.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        if de_comida(&v[0].limpo) {
            return (k == 1).then_some((k, Sei::Talvez));
        }
        let da_lista = |n: &str| {
            APELIDOS.iter().any(|(a, _)| *a == n)
                || FAMILIAS.iter().any(|f| f.membros.contains(&n))
                || c.e_substancia(n)
        };
        let comum = |n: &str| marcas::de_todo_dia(n) || DO_JEITO.contains(&n) || COMUNS.contains(&n);
        [um, nome.as_str()].into_iter().find_map(|n| {
            if comum(n) || so_familia(n) {
                return None;
            }
            if da_lista(n) || (n.len() > 4 && marcas::registrado(n) && marcas::regra_de(n).cuidadosa()) {
                return Some((k, Sei::Sim));
            }
            (n.len() > 4 && marcas::registrado(n)).then_some((k, Sei::Talvez))
        })
    })
}

/// Depois do nome vem quanto ou de quanto em quanto tempo: é para tomar.
fn manda_tomar(p: &[Pedaco]) -> bool {
    let n = p.iter().take_while(|x| !x.corta && DO_NOME.contains(&x.limpo.as_str())).count();
    let p = &p[n..];
    let palavra = |k: usize| p.get(k).map_or("", |x| x.limpo.as_str());
    let numero = |k: usize| palavra(k).starts_with(|c: char| c.is_ascii_digit());
    let quanto = numero(0) || QUANTOS.contains(&palavra(0));
    (numero(0) && TAMANHO.contains(&palavra(1)))
        || (quanto && DOSE.contains(&palavra(1)))
        // "8/8", "de 8 em 8", "8 h / 8 h", "2x", "2 vezes".
        || (numero(0) && numero(1) && p[1].corta)
        || (numero(0) && palavra(1) == "em" && numero(2))
        || (quanto && matches!(palavra(1), "x" | "vez" | "vezes"))
}

/// O remédio achado, e o que se sabe do lugar em que ele está.
#[derive(Debug, PartialEq, Eq)]
pub struct Achado {
    /// Como está escrito, com o tamanho.
    pub nome: String,
    /// A frase manda tomar. Falso é dúvida.
    pub certo: bool,
}

/// Os outros remédios citados em `texto`, que é o jeito de tomar de `deste`. `outros` já têm item próprio.
#[must_use]
pub fn outros_em(texto: &str, deste: &[&Item], outros: &[&Item], c: &Catalogo) -> Vec<Achado> {
    let p = pedacos(texto);
    let junta = |l: &[&Item]| l.iter().flat_map(|i| leva_de(i, c)).collect::<BTreeSet<_>>();
    // Só se lê quando o texto cita algum remédio, e quase nenhum cita.
    let (dele, dos_outros) = (LazyCell::new(|| junta(deste)), LazyCell::new(|| junta(outros)));
    let mut achados: Vec<Achado> = vec![];
    // Onde acabou o nome de antes, e o lugar dele: "não usar com AAS, ibuprofeno ou diclofenaco" vale para os três.
    let mut antes: Option<(usize, Lugar)> = None;
    let mut n = 0;
    while n < p.len() {
        let Some((k, sei)) = nome_em(&p, n, c) else {
            // Nome que ninguém conhece, com o tamanho escrito e ligado ao que veio antes: "e fulanol 30 mg à noite".
            if desconhecido(&p, n) {
                achados.push(Achado { nome: escrito(texto, &p, n, 1), certo: false });
            }
            n += 1;
            continue;
        };
        let (ini, depois) = (n, &p[n + k..]);
        n += k;
        let (mut onde, contada) = lugar(&p, ini, tem_vez(depois));
        let toma = contada || manda_tomar(depois);
        let em_lista = |fim: usize| {
            ini - fim < 3
                && p[fim..ini].iter().all(|x| liga(&x.limpo) || de(&x.limpo))
                && !p[fim..=ini].iter().any(|x| x.frase)
        };
        if !toma && let Some((_, l)) = antes.filter(|(fim, _)| em_lista(*fim)) {
            onde = l;
        }
        antes = Some((n, onde));
        let nome = p[ini..n].iter().map(|x| x.limpo.as_str()).collect::<Vec<_>>().join(" ");
        let comida = de_comida(&nome);
        let leva = leva_de(&Item { nome, ..Item::default() }, c);
        if e_dele(&leva, &dele) {
            continue;
        }
        // Comida sem tamanho é comida.
        let peso = tem_peso(depois) || (comida && (1..=2).any(|s| depois.get(s..).is_some_and(tem_peso)));
        if comida && !peso {
            continue;
        }
        let ja_tem = e_dele(&leva, &dos_outros);
        let certo = match onde {
            // "1 hora antes do omeprazol 20 mg" é só o horário.
            Lugar::Hora if !toma || peso => continue,
            Lugar::Proibido if !toma => continue,
            // Já tem o item dele: é só como se toma.
            _ if ja_tem && !toma => continue,
            Lugar::Ligado => sei == Sei::Sim || toma,
            Lugar::Outro => sei == Sei::Sim && toma,
            Lugar::Hora | Lugar::Proibido | Lugar::Parado => false,
        };
        achados.push(Achado { nome: escrito(texto, &p, ini, k), certo: certo && !comida && !ja_tem });
    }
    achados
}

fn de_comida(nome: &str) -> bool {
    COMIDA.contains(&nome) || nome.strip_suffix('s').is_some_and(|n| COMIDA.contains(&n))
}

/// O nome é do próprio remédio? "Insulina" é de muitas: a regular não é a glargina.
fn e_dele(leva: &BTreeSet<String>, dele: &BTreeSet<String>) -> bool {
    let mut comuns = leva.intersection(dele).peekable();
    comuns.peek().is_some() && (leva.is_subset(dele) || comuns.any(|w| w != "insulina"))
}

/// Depois do nome, e do tamanho, vem quanto ou de quanto em quanto tempo.
fn tem_vez(p: &[Pedaco]) -> bool {
    let p = if tem_peso(p) { &p[2..] } else { p };
    !tem_peso(p) && manda_tomar(p)
}

/// "500 mg" logo depois. Volume não conta: "água 200 ml".
fn tem_peso(p: &[Pedaco]) -> bool {
    p.first().is_some_and(|x| x.limpo.starts_with(|c: char| c.is_ascii_digit()))
        && p.get(1).is_some_and(|x| TAMANHO.contains(&x.limpo.as_str()) && x.limpo != "ml")
}

/// Como a pessoa escreveu, com o sal de antes e o tamanho de depois.
fn escrito(t: &str, p: &[Pedaco], n: usize, k: usize) -> String {
    let sal = n >= 2 && SAL.contains(&p[n - 2].limpo.as_str()) && !p[n].corta && !p[n - 1].corta;
    let ini = if sal { n - 2 } else { n };
    let fim = if tem_peso(&p[n + k..]) { n + k + 1 } else { n + k - 1 };
    t[p[ini].ini..p[fim].fim].to_owned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lugar {
    /// "1 hora antes do omeprazol".
    Hora,
    /// "não usar com AAS", "sem dipirona".
    Proibido,
    /// "suspender a dipirona", "junto com a losartana", "em uso de": fala de outro remédio, que não é este.
    Parado,
    /// "e dipirona", ", paracetamol se dor", ou no começo da frase.
    Ligado,
    /// O nome solto no meio da frase.
    Outro,
}

/// Começo de quem decide sobre outro remédio: "suspender", "trocar", "mantenha".
#[rustfmt::skip]
const PARA: &[&str] = &[
    "suspen", "interromp", "cancel", "retir", "substitu", "troc", "alergi", "contraindic", "associad", "manter", "mantem",
    "mantenh", "mantend", "mantid",
];
/// A frase fala do que a pessoa já toma, ou do que deixa de tomar.
#[rustfmt::skip]
const DE_OUTRO: &[&str] = &[
    "parar", "pare", "parou", "continuar", "continue", "seguir", "segue", "lugar", "junto", "junta", "combinado", "ja", "usa",
    "usava", "toma", "tomava", "tomou",
];

fn de(w: &str) -> bool {
    matches!(w, "de" | "do" | "da" | "dos" | "das" | "o" | "a" | "os" | "as")
}

fn liga(w: &str) -> bool {
    matches!(w, "e" | "ou" | "nem")
}

/// Proíbe? "Se não melhorar" é condição, e não proibição.
fn nega(antes: Option<&str>, w: &str) -> bool {
    matches!(w, "nunca" | "nem" | "sem" | "jamais" | "proibido")
        || w.starts_with("evit")
        || (w == "nao" && !matches!(antes, Some("se" | "caso" | "enquanto" | "quando")))
}

/// O lugar do nome que começa em `n`, e se antes dele vem quanto tomar: "20 gotas de". `vez` diz que depois vem de quanto
/// em quanto tempo.
fn lugar(p: &[Pedaco], n: usize, vez: bool) -> (Lugar, bool) {
    let mut ini = (0..=n).rev().find(|k| p[*k].corta).unwrap_or(0);
    let w = |k: usize| p[k].limpo.as_str();
    // "Não tomar em jejum e usar dipirona": o que vem depois do "e usar" é outra ordem.
    if let Some(k) = (ini + 1..n).rev().find(|k| {
        matches!(w(*k), "tomar" | "tome" | "usar" | "use" | "aplicar" | "aplique")
            && matches!(w(*k - 1), "e" | "mas" | "depois" | "entao")
    }) {
        ini = k;
    }
    let mut frase: Vec<&str> = (ini..n).map(w).collect();
    // O sal é parte do nome: "e cloridrato de sertralina".
    if let [.., s, d] = frase[..]
        && SAL.contains(&s)
        && de(d)
    {
        frase.truncate(frase.len() - 2);
    }
    let mut contada = false;
    if let [.., q, d, l] = frase[..]
        && DOSE.contains(&d)
        && de(l)
        && (QUANTOS.contains(&q) || q.starts_with(|c: char| c.is_ascii_digit()))
    {
        contada = true;
        frase.truncate(frase.len() - 3);
    }
    let comeca = |l: &[&str]| frase.iter().any(|w| l.iter().any(|x| w.starts_with(x)));
    let diz = |l: &[&str]| frase.iter().any(|w| l.contains(w));
    // "Antes da dose de omeprazol", "longe do horário da levotiroxina". "Depois dipirona" é outra coisa a tomar.
    let fala = frase.iter().rev().find(|w| !de(w) && !matches!(**w, "dose" | "horario" | "uso" | "tomar"));
    let hora = ["antes", "depois", "apos", "longe", "distante", "perto", "entre"];
    if fala.is_some_and(|w| hora.contains(w))
        && frase.last().is_some_and(|w| de(w) || matches!(*w, "apos" | "tomar" | "entre"))
    {
        return (Lugar::Hora, contada);
    }
    if (0..frase.len()).any(|k| nega(k.checked_sub(1).map(|a| frase[a]), frase[k])) {
        return (Lugar::Proibido, contada);
    }
    if comeca(PARA) || diz(DE_OUTRO) || matches!(frase[..], [.., "uso", d] if de(d)) {
        return (Lugar::Parado, contada);
    }
    // A vírgula não encerra o que a frase proíbe ou suspende: "não usar com anti-inflamatório, ácido ou AAS".
    let ligado = match frase.last() {
        None => true,
        Some(w) => matches!(
            *w,
            "e" | "ou"
                | "mais"
                | "tambem"
                | "depois"
                | "associar"
                | "tomar"
                | "tome"
                | "usar"
                | "use"
                | "fazer"
        ),
    };
    if !contada && !vez && !p[ini].frase && frase.iter().all(|w| liga(w)) && negada_antes(p, ini) {
        return (Lugar::Parado, contada);
    }
    (if ligado { Lugar::Ligado } else { Lugar::Outro }, contada)
}

/// A frase que vem até `n` proíbe ou suspende alguma coisa?
fn negada_antes(p: &[Pedaco], n: usize) -> bool {
    let ini = (0..n).rev().find(|k| p[*k].frase).unwrap_or(0);
    (ini..n).any(|k| {
        let w = p[k].limpo.as_str();
        let antes = (k > ini).then(|| p[k - 1].limpo.as_str());
        nega(antes, w) || ["suspen", "interromp", "contraindic"].iter().any(|i| w.starts_with(i))
    })
}

/// Palavra que pode vir ligada e seguida de medida sem ser remédio: "e completar 40 mg", "total 30 mg".
#[rustfmt::skip]
const NAO_E_NOME: &[&str] = &[
    "ate", "apos", "antes", "depois", "aumentar", "reduzir", "diminuir", "manter", "passar", "completar", "subir", "baixar",
    "maximo", "minimo", "total", "dose", "inicial", "final", "manha", "tarde", "noite", "almoco", "jantar", "cafe", "seguida",
    "outro", "outra", "outros", "outras", "mais", "menos", "cada", "entao", "tomar", "usar", "aplicar", "diluir", "metade",
    "semana", "semanas", "dias", "meses", "horas", "sendo", "correspondente", "equivalente", "manutencao", "ataque", "reforco",
];
fn desconhecido(p: &[Pedaco], n: usize) -> bool {
    let w = p[n].limpo.as_str();
    w.len() > 4
        && w.bytes().all(|c| c.is_ascii_lowercase())
        && tem_peso(&p[n + 1..])
        && !p[n + 1].corta
        && ![NAO_E_NOME, DOSE, COMIDA, DO_JEITO, DO_NOME, QUANTOS].iter().any(|l| l.contains(&w))
        && !(w.ends_with("ar") || w.ends_with("er"))
        && lugar(p, n, tem_vez(&p[n + 1..])).0 == Lugar::Ligado
        // A primeira palavra da frase costuma ser o verbo: "aplicar 2 g", "inalar 400 mcg".
        && n > 0
}

/// O primeiro item da receita em que outro remédio é para tomar: a posição e o nome.
#[must_use]
pub fn na_receita(itens: &[Item], c: &Catalogo) -> Option<(usize, String)> {
    cada(itens, c).find(|(_, a)| a.certo).map(|(n, a)| (n, a.nome))
}

/// A pergunta de cada remédio citado sem dizer para tomar.
#[must_use]
pub fn duvidas(itens: &[Item], c: &Catalogo) -> Vec<Aviso> {
    sem_repetir(
        cada(itens, c).filter(|(_, a)| !a.certo).map(|(n, a)| pergunta(n, &a.nome, Some(&itens[n].nome))),
    )
}

fn cada<'a>(itens: &'a [Item], c: &'a Catalogo) -> impl Iterator<Item = (usize, Achado)> + 'a {
    itens.iter().enumerate().flat_map(move |(n, i)| {
        let outros: Vec<&Item> = itens.iter().enumerate().filter(|(k, _)| *k != n).map(|(_, i)| i).collect();
        outros_em(&i.instrucao, &[i], &outros, c).into_iter().map(move |a| (n, a))
    })
}

/// O mesmo remédio no texto de dois itens iguais é uma pergunta só.
pub fn sem_repetir(l: impl Iterator<Item = Aviso>) -> Vec<Aviso> {
    let mut vistos = BTreeSet::new();
    l.filter(|a| vistos.insert(a.id.clone())).collect()
}

/// `em` é o remédio do item. Sem ele, o texto é o da folha inteira.
#[must_use]
pub fn pergunta(n: usize, nome: &str, em: Option<&str>) -> Aviso {
    let chave = |t: &str| palavras(t).join("-");
    let (onde, id) = match em {
        Some(e) => (format!("no texto de {e}"), chave(e)),
        None => ("na orientação da folha".into(), "folha".into()),
    };
    let texto = format!(
        "{} está {onde}. Se é para usar, ponha num item só dele: no texto, a Silvea não confere a alergia nem a folha.",
        com_maiuscula(nome)
    );
    olhada(format!("dentro:{}:{id}", chave(nome)), n, Tipo::Ritmo, texto, em.is_none())
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Cada caso: o remédio do item, o jeito de tomar e o que se espera.
    fn le(nome: &str, como: &str) -> (Vec<String>, Vec<String>) {
        let c = crate::avisos::testes::de_verdade();
        let i = Item { nome: nome.into(), instrucao: como.into(), ..Item::default() };
        let (certos, duvidas): (Vec<_>, Vec<_>) =
            outros_em(como, &[&i], &[], &c).into_iter().partition(|a| a.certo);
        let nomes = |l: Vec<Achado>| l.into_iter().map(|a| a.nome).collect();
        (nomes(certos), nomes(duvidas))
    }

    #[test]
    fn manda_tomar_outro_remedio_nao_passa() {
        for (como, qual) in [
            ("1 comprimido de 8 em 8 horas e amoxicilina 500 mg de 12 em 12 horas", "amoxicilina 500 mg"),
            ("1 cp 8/8h + Rivotril 2 mg à noite", "Rivotril 2 mg"),
            ("1 cápsula por dia, clonazepam 2mg 1 comprimido à noite", "clonazepam 2mg"),
            ("1 comprimido ao dia ou ibuprofeno se dor", "ibuprofeno"),
            ("1 comprimido ao dia\nAmoxicilina 500 mg", "Amoxicilina 500 mg"),
            ("1 comprimido ao dia. Tomar amoxicilina de 8/8h", "amoxicilina"),
            ("1 comprimido ao dia e 20 gotas de ibuprofeno se dor", "ibuprofeno"),
            (
                "1 comprimido ao dia e cloridrato de sertralina 50 mg de manhã",
                "cloridrato de sertralina 50 mg",
            ),
            ("Se não melhorar, tomar ibuprofeno", "ibuprofeno"),
            ("Se não melhorar tomar ibuprofeno", "ibuprofeno"),
            ("Não tomar em jejum e usar ibuprofeno se dor", "ibuprofeno"),
            ("Não usar com AAS, ibuprofeno 600 mg de 8 em 8 horas", "ibuprofeno 600 mg"),
            ("1 comprimido de 8 em 8 horas amoxicilina 500 mg de 12/12h", "amoxicilina 500 mg"),
            ("uso contínuo e sertralina", "sertralina"),
            ("Evitar AAS. Ibuprofeno se dor", "Ibuprofeno"),
        ] {
            assert_eq!(le("Dipirona", como), (vec![qual.to_owned()], vec![]), "{como}");
        }
    }

    #[test]
    fn so_cita_outro_remedio_pergunta() {
        for (como, qual) in [
            ("1 comprimido ao dia. Suspender o ibuprofeno", "ibuprofeno"),
            ("1 comprimido ao dia, junto com ibuprofeno", "ibuprofeno"),
            ("Tomar junto com a losartana 50 mg", "losartana 50 mg"),
            ("Manter losartana 50 mg 1x ao dia", "losartana 50 mg"),
            ("Mantenho losartana 50 mg", "losartana 50 mg"),
            ("1 comprimido no lugar do ibuprofeno", "ibuprofeno"),
            ("1 comprimido ao dia e fulanol 30 mg à noite", "fulanol 30 mg"),
            ("1 comprimido ao dia com cálcio 500 mg", "cálcio 500 mg"),
            ("Não tomar com anti-inflamatórios, AAS", "AAS"),
            ("Não tomar com sedativos, clonazepam 2 mg", "clonazepam 2 mg"),
        ] {
            assert_eq!(le("Dipirona", como), (vec![], vec![qual.to_owned()]), "{como}");
        }
    }

    #[test]
    fn jeito_de_tomar_comum_passa_calado() {
        for como in [
            "1 comprimido com água",
            "Tomar com um copo de água 200 ml, em jejum",
            "1 comprimido ao dia. Evitar o cálcio do leite",
            "Tomar com suco de laranja para absorver o ferro",
            "Não tomar junto com antiácido",
            "Não usar com AAS, ibuprofeno ou diclofenaco",
            "Longe do leite e do omeprazol",
            "1 hora antes do omeprazol",
            "2 horas depois da levotiroxina 50 mcg",
            "Evitar álcool e AAS",
            "Sem associar com ibuprofeno",
            "1 comprimido de 6 em 6 horas se dor ou febre",
            "1 comprimido de dipirona 500 mg de 6 em 6 horas",
            "Novalgina 1 g se dor",
            "Aumentar para 1 g e manter 500 mg à noite",
            "Diluir em soro fisiológico 10 ml",
            "1/2 comprimido à noite, ao deitar, por 7 dias",
            "Aplicar fina camada na pele limpa 2 vezes ao dia",
            "Reduzir 5 mg por semana, total 30 mg",
        ] {
            assert_eq!(le("Dipirona", como), (vec![], vec![]), "{como}");
        }
    }

    #[test]
    fn insulina_de_outro_tipo_e_outro_remedio() {
        let (certos, _) = le("Insulina glargina", "Aplicar 10 UI à noite e insulina asparte 4 UI no almoço");
        assert_eq!(certos.len(), 1);
        assert_eq!(le("Insulina glargina", "Aplicar a insulina à noite"), (vec![], vec![]));
    }

    #[test]
    fn quem_ja_tem_item_so_e_citado() {
        let c = crate::avisos::testes::de_verdade();
        let i =
            |nome: &str, como: &str| Item { nome: nome.into(), instrucao: como.into(), ..Item::default() };
        let l = [i("Amoxicilina", "1 cápsula. Se doer, dipirona"), i("Dipirona", "1 comprimido se dor")];
        assert!(na_receita(&l, &c).is_none() && duvidas(&l, &c).is_empty());
        let l = [i("Amoxicilina", "1 cápsula e dipirona 1 g de 6/6h"), i("Dipirona", "1 comprimido se dor")];
        assert!(na_receita(&l, &c).is_none());
        assert_eq!(duvidas(&l, &c).len(), 1);
        assert_eq!(na_receita(&l[..1], &c), Some((0, "dipirona 1 g".into())));
    }
}
