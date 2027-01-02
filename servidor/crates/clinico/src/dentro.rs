//! O remédio que ficou no jeito de tomar de outro. Ali ele não passa pela conferência de alergia, de tipo nem de folha, e
//! sai no papel do mesmo jeito. Quando a frase manda tomar, a receita não se assina. Quando só cita, pode ser cuidado ou
//! pode ser remédio: quem diz é a pessoa, e fica guardado que ela disse.

use std::{cell::LazyCell, collections::BTreeSet, sync::LazyLock};

use crate::{
    avisos::{
        ABREVIADOS, APELIDOS, Aviso, COMUNS, FAMILIAS, Item, Tipo, com_maiuscula, leva_de, olhada, so_familia,
    },
    catalogo::Catalogo,
    marcas,
    texto::{limpa, palavras},
};

/// Uma palavra ou um número, e onde está no texto.
pub struct Pedaco {
    pub limpo: String,
    pub ini: usize,
    pub fim: usize,
    /// Há vírgula, barra, sinal de mais ou parêntese antes dele: começa outra coisa.
    pub corta: bool,
    /// Há ponto, ponto e vírgula ou linha nova antes dele: começa outra frase.
    pub frase: bool,
}

pub fn pedacos(t: &str) -> Vec<Pedaco> {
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
    "quarta", "quartas", "quinta", "quintas", "regular", "repouso", "rotina", "sabado", "sabados", "sabonete", "segunda",
    "segundas", "segura", "sexta", "sextas", "terca", "tercas", "domingo", "domingos", "shampoo", "sono", "talco", "tosse", "total", "unico",
    "unidade", "vida", "xampu",
];
/// O que segue o remédio e diz quanto.
#[rustfmt::skip]
pub const DOSE: &[&str] = &[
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
pub enum Sei {
    /// Está no catálogo, nas listas da norma ou nos apelidos.
    Sim,
    /// Está só no registro de marcas, ou é também comida.
    Talvez,
}

/// Os pedaços com um espaço onde a pessoa pôs um: "Puran T4" são três, e o nome é "puran t4".
fn junto(p: &[Pedaco]) -> String {
    let mut s = String::new();
    for (n, x) in p.iter().enumerate() {
        if n > 0 && p[n - 1].fim != x.ini {
            s.push(' ');
        }
        s.push_str(&x.limpo);
    }
    s
}

/// O nome que começa em `n`: quantos pedaços ele tem e quanto se sabe dele. O mais comprido ganha.
pub fn nome_em(p: &[Pedaco], n: usize, c: &Catalogo) -> Option<(usize, Sei)> {
    let inteiro = |k: usize| p.get(n..n + k).filter(|v| v[1..].iter().all(|x| !x.corta));
    (1..=4).rev().find_map(|k| {
        let v = inteiro(k)?;
        let nome = junto(v);
        // No plural também: "os corticoides" não é nome, "aspirinas" é.
        let um = if k == 1 && nome.len() > 5 { nome.strip_suffix('s').unwrap_or(&nome) } else { &nome };
        if nome.len() < 3 || nome.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        if de_comida(&v[0].limpo) {
            return (k == 1).then_some((k, Sei::Talvez));
        }
        let da_lista = |n: &str| {
            APELIDOS.iter().chain(ABREVIADOS).any(|(a, _)| *a == n)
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

/// A palavra parece um remédio escrito errado, e logo depois vem quanto ou de quanto em quanto tempo?
pub fn quase_nome(p: &[Pedaco], n: usize) -> bool {
    let (w, depois) = (p[n].limpo.as_str(), &p[n + 1..]);
    (tem_peso(depois) || solto(depois) || manda_tomar(depois)) && parece_nome(w)
}
pub fn parece_nome(w: &str) -> bool {
    w.len() >= 6 && !comum(w) && marcas::parece(w).is_some()
}

/// O nome que começa em `n`, também o escrito errado. Erro de escrita só se procura onde cabe um remédio: antes de quanto
/// tomar, ou ligado ao que veio antes. Em qualquer palavra da frase, ele acharia parente em tudo.
fn nome_ou_erro(p: &[Pedaco], n: usize, c: &Catalogo) -> Option<(usize, Sei)> {
    nome_em(p, n, c).or_else(|| {
        let w = p[n].limpo.as_str();
        if w.len() < 6 || comum(w) {
            return None;
        }
        let depois = &p[n + 1..];
        let quanto = tem_peso(depois) || solto(depois) || manda_tomar(depois);
        if !quanto && lugar(p, n, false).0 != Lugar::Ligado {
            return None;
        }
        marcas::parece(w).map(|_| (1, if quanto { Sei::Sim } else { Sei::Talvez }))
    })
}

/// Palavra que nunca é remédio, mesmo sendo nome no registro ou parecendo um.
fn comum(w: &str) -> bool {
    [NAO_E_NOME, DOSE, DO_JEITO, DO_NOME, QUANTOS, COMUNS].iter().any(|l| l.contains(&w))
        || marcas::de_todo_dia(w)
        || de_comida(w)
        || so_familia(w)
}

/// Depois do nome vem quanto ou de quanto em quanto tempo: é para tomar.
pub fn manda_tomar(p: &[Pedaco]) -> bool {
    let n = p.iter().take_while(|x| !x.corta && DO_NOME.contains(&x.limpo.as_str())).count();
    let p = &p[n + usize::from(solto(&p[n..]))..];
    let p = &p[usize::from(p.first().is_some_and(|x| !x.corta && x.limpo == "de"))..];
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
        let Some((k, sei)) = nome_ou_erro(&p, n, c) else {
            // Nome que ninguém conhece, com o tamanho ou o ritmo ao lado: "e fulanol 30 mg à noite".
            if desconhecido(&p, n) && !do_mesmo_nome(&p[n].limpo, deste.iter().chain(outros).copied()) {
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

pub fn de_comida(nome: &str) -> bool {
    COMIDA.contains(&nome) || nome.strip_suffix('s').is_some_and(|n| COMIDA.contains(&n))
}

/// O nome é do próprio remédio? "Insulina" é de muitas: a regular não é a glargina.
pub fn e_dele(leva: &BTreeSet<String>, dele: &BTreeSet<String>) -> bool {
    let mut comuns = leva.intersection(dele).peekable();
    comuns.peek().is_some() && (leva.is_subset(dele) || comuns.any(|w| w != "insulina"))
}

/// "500" sem a unidade, logo depois do nome: "amoxi 500 de 8/8h". Com outra palavra de medida, o número é dela.
pub fn solto(p: &[Pedaco]) -> bool {
    #[rustfmt::skip]
    const MEDE: &[&str] = &[
        "x", "vez", "vezes", "h", "hs", "min", "minutos", "dia", "dias", "hora", "horas", "semana", "semanas", "mes", "meses",
        "ano", "anos", "kg", "cm",
    ];
    let [n, resto @ ..] = p else { return false };
    let depois = resto.first().map_or("", |x| x.limpo.as_str());
    n.limpo.len() > 1
        && n.limpo.starts_with(|c: char| c.is_ascii_digit())
        && !n.corta
        && ![DOSE, TAMANHO, MEDE].iter().any(|l| l.contains(&depois))
        // Em "12/12" e "12 em 12", o número é do ritmo.
        && !(depois == "em" && resto.get(1).is_some_and(|x| x.limpo.starts_with(|c: char| c.is_ascii_digit())))
        && !(resto.first().is_some_and(|x| x.corta) && depois.starts_with(|c: char| c.is_ascii_digit()))
}

/// Depois do nome, e do tamanho, vem quanto ou de quanto em quanto tempo.
pub fn tem_vez(p: &[Pedaco]) -> bool {
    let p = match p {
        p if tem_peso(p) => &p[2..],
        p if solto(p) => &p[1..],
        p => p,
    };
    !tem_peso(p) && manda_tomar(p)
}

/// "500 mg" logo depois. Volume não conta: "água 200 ml".
pub fn tem_peso(p: &[Pedaco]) -> bool {
    p.first().is_some_and(|x| x.limpo.starts_with(|c: char| c.is_ascii_digit()))
        && p.get(1).is_some_and(|x| TAMANHO.contains(&x.limpo.as_str()) && x.limpo != "ml")
}

/// Como a pessoa escreveu, com o sal de antes e o tamanho de depois.
fn escrito(t: &str, p: &[Pedaco], n: usize, k: usize) -> String {
    let sal = n >= 2 && SAL.contains(&p[n - 2].limpo.as_str()) && !p[n].corta && !p[n - 1].corta;
    let ini = if sal { n - 2 } else { n };
    let fim = match &p[n + k..] {
        d if tem_peso(d) => n + k + 1,
        d if solto(d) => n + k,
        _ => n + k - 1,
    };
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

pub fn de(w: &str) -> bool {
    matches!(w, "de" | "do" | "da" | "dos" | "das" | "o" | "a" | "os" | "as")
}

pub fn liga(w: &str) -> bool {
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
    "nunca", "sempre", "cerca", "sopa", "sobremesa", "seringa", "colher", "copo", "medida", "glicemia", "pressao", "sabao", "agulha",
    "narina", "narinas", "olho", "olhos", "ouvido", "ouvidos", "direito", "direita", "esquerdo", "esquerda", "ambos", "ambas",
    "subcutanea", "intramuscular", "endovenosa", "intravenosa", "topica", "retal", "vaginal", "profunda", "lenta", "concentracao",
    "contem", "contendo", "equivale", "corresponde",
];
/// Verbo de quem ensina a usar, no começo da frase.
#[rustfmt::skip]
const MANDA: &[&str] = &[
    "aplique", "beba", "chupe", "coloque", "dilua", "dissolva", "engula", "espalhe", "inale", "injete", "instile", "mantenha",
    "mastigue", "misture", "nebulize", "passe", "pingue", "ponha", "repita", "aumente", "reduza", "diminua", "administre",
    "infunda", "complete",
];
/// Palavra que ninguém conhece num lugar de remédio: com o tamanho, ou ligada ao que veio antes e com o ritmo dela.
fn desconhecido(p: &[Pedaco], n: usize) -> bool {
    let w = p[n].limpo.as_str();
    if w.len() < 5
        || !w.bytes().all(|c| c.is_ascii_lowercase())
        || comum(w)
        // Verbo e modo: "aplicar 2 g", "inalando 400 mcg", "lentamente 2 vezes".
        || ["ar", "er", "ir", "ando", "endo", "indo", "mente"].iter().any(|f| w.ends_with(f))
    {
        return false;
    }
    let depois = &p[n + 1..];
    let vez = tem_vez(depois);
    // A primeira palavra da frase costuma ser o verbo: "inale 400 mcg", "pingue 2 gotas".
    if p[n].frase && (MANDA.contains(&w) || !tem_peso(depois)) {
        return false;
    }
    let (onde, contada) = lugar(p, n, vez);
    if (tem_peso(depois) && !depois[0].corta) || (solto(depois) && vez) {
        return vez || !matches!(onde, Lugar::Hora | Lugar::Proibido);
    }
    // Só com o ritmo, a palavra pode ser qualquer coisa: conta quando está ligada ao que veio antes.
    contada || (vez && !depois[0].corta && onde == Lugar::Ligado && !onde_se_passa(p, n))
}

/// "No rosto e pescoço", "nos braços, pernas e tronco": é onde se passa. "No almoço e fulanol" não é.
fn onde_se_passa(p: &[Pedaco], n: usize) -> bool {
    let ini = (0..=n).rev().find(|k| p[*k].frase).unwrap_or(0);
    (ini..n).rev().take_while(|k| !p[*k].limpo.starts_with(|c: char| c.is_ascii_digit())).any(|k| {
        matches!(p[k].limpo.as_str(), "no" | "na" | "nos" | "nas")
            && !NAO_E_NOME.contains(&p[k + 1].limpo.as_str())
    })
}

/// A palavra é do nome de um dos itens, escrita igual ou quase?
fn do_mesmo_nome<'a>(w: &str, mut itens: impl Iterator<Item = &'a Item>) -> bool {
    itens.any(|i| {
        palavras(&i.nome)
            .iter()
            .any(|n| n == w || (n.len() > 5 && marcas::distancia(n.as_bytes(), w.as_bytes(), 2).is_some()))
    })
}

/* ---------- o nome do item ---------- */

/// Dois remédios escritos no nome de um item só.
pub struct Dois {
    pub um: String,
    pub outro: String,
    /// Há vírgula, ponto e vírgula ou linha nova entre eles: são dois pedidos. Com "+" ou "com", pode ser uma fórmula.
    pub separados: bool,
}

/// O nome do item leva dois remédios que o registro não conhece juntos? Quem escreve "fórmula" já disse que é uma mistura.
#[must_use]
pub fn dois_no_nome(nome: &str, c: &Catalogo) -> Option<Dois> {
    let p = pedacos(nome);
    if p.iter().any(|x| marcas::MANIPULADA.contains(&x.limpo.as_str())) {
        return None;
    }
    let mut antes: Vec<(String, BTreeSet<String>)> = vec![];
    let mut n = 0;
    while n < p.len() {
        // Erro de escrita só no começo ou no que vem ligado: "Dipirona Medley 500 mg" é um remédio.
        let achou = if n == 0 || separa(&p, n) { nome_ou_erro(&p, n, c) } else { nome_em(&p, n, c) };
        let Some((k, _)) = achou.filter(|_| !de_comida(&p[n].limpo)) else {
            n += 1;
            continue;
        };
        let ini = n;
        n += k;
        let dito = p[ini..n].iter().map(|x| x.limpo.as_str()).collect::<Vec<_>>().join(" ");
        let leva = leva_de(&Item { nome: dito, ..Item::default() }, c);
        // "Sulfato de salbutamol": o sal é do nome que vem depois.
        if SAL.contains(&p[ini].limpo.as_str()) || antes.iter().any(|(_, a)| !a.is_disjoint(&leva)) {
            continue;
        }
        // "Sacubitril valsartana 24/26 mg": as duas forças numa barra são de um comprimido só.
        let par = p[n..].windows(2).any(|x| {
            [&x[0], &x[1]].iter().all(|x| x.limpo.starts_with(|c: char| c.is_ascii_digit()))
                && nome[x[0].fim..x[1].ini].trim() == "/"
        });
        if let Some((um, a)) = antes.first()
            && !par
            && !existe_junto(a, &leva, c)
        {
            // Onde acaba o de antes, pulando a ligação e o sal: ", cloridrato de tramadol".
            let pula = |w: &str| liga(w) || de(w) || SAL.contains(&w);
            let meio = (0..ini).rev().find(|k| !pula(&p[*k].limpo)).map_or(0, |k| k + 1);
            return Some(Dois {
                um: um.clone(),
                outro: escrito(nome, &p, ini, k),
                separados: p[meio..=ini].iter().any(|x| x.frase)
                    || (meio > 0 && nome[p[meio - 1].fim..p[ini].ini].contains(',')),
            });
        }
        antes.push((escrito(nome, &p, ini, k), leva));
    }
    None
}

/// Começa outra coisa em `n`: depois de vírgula, de "+", de "e" ou de "com".
fn separa(p: &[Pedaco], n: usize) -> bool {
    n > 0 && (p[n].corta || matches!(p[n - 1].limpo.as_str(), "e" | "com" | "mais"))
}

/// A mistura está no registro, ou é um remédio do catálogo?
fn existe_junto(a: &BTreeSet<String>, b: &BTreeSet<String>, c: &Catalogo) -> bool {
    fn nomes<'a>(l: impl Iterator<Item = &'a str>) -> BTreeSet<String> {
        l.flat_map(palavras).filter(|w| w != "acido" && !DO_NOME.contains(&w.as_str())).collect()
    }
    static JUNTOS: LazyLock<Vec<BTreeSet<String>>> =
        LazyLock::new(|| marcas::misturas().map(|l| nomes(l.iter().copied())).collect());
    let (a, b) = (nomes(a.iter().map(String::as_str)), nomes(b.iter().map(String::as_str)));
    let os_dois = |l: &BTreeSet<String>| !l.is_disjoint(&a) && !l.is_disjoint(&b);
    JUNTOS.iter().any(os_dois) || c.misturas().any(|l| os_dois(&nomes(l.iter().map(String::as_str))))
}

/// O segundo nome de um item que ninguém conhece, ou que só parece um: "Dipirona 500 mg + clonazepan 2 mg".
#[must_use]
pub fn estranho_no_nome(nome: &str, c: &Catalogo) -> Option<String> {
    let p = pedacos(nome);
    // O nome de quem descreveu a planta também vem depois do parêntese: "Silybum marianum (L.) Gaertn 90 mg".
    let separa = |n: usize| {
        separa(&p, n) && (!p[n].corta || nome[p[n - 1].fim..p[n].ini].contains(['+', ',', ';', '/', '\n']))
    };
    (1..p.len()).filter(|n| separa(*n) && nome_em(&p, *n, c).is_none()).find_map(|n| {
        let w = p[n].limpo.as_str();
        let depois = &p[n + 1..];
        let medido = w.len() > 4
            && w.bytes().all(|c| c.is_ascii_lowercase())
            && tem_peso(depois)
            && !depois[0].corta
            && !marcas::registrado(w);
        (!comum(w) && (medido || marcas::parece(w).is_some())).then(|| escrito(nome, &p, n, 1))
    })
}

/// O que impede a receita: outro remédio no jeito de tomar de um item, ou dois separados no nome dele. A frase já diz qual.
#[must_use]
pub fn na_receita(itens: &[Item], c: &Catalogo) -> Option<String> {
    let no_texto = cada(itens, c).find(|(_, a)| a.certo).map(|(n, a)| {
        format!(
            "Item {}: {} está no jeito de tomar de {}. Ponha cada remédio no item dele, ou tire do texto.",
            n + 1,
            a.nome,
            itens[n].nome
        )
    });
    no_texto.or_else(|| {
        a_mao(itens).find_map(|(n, i)| {
            let d = dois_no_nome(&i.nome, c).filter(|d| d.separados)?;
            Some(format!(
                "Item {}: há dois remédios no nome, {} e {}. Ponha cada um num item. Se é uma fórmula só, comece o nome por Fórmula.",
                n + 1,
                d.um,
                d.outro
            ))
        })
    })
}

/// A pergunta de cada remédio citado sem dizer para tomar, e a do nome que pode ser de dois.
#[must_use]
pub fn duvidas(itens: &[Item], c: &Catalogo) -> Vec<Aviso> {
    let no_texto =
        cada(itens, c).filter(|(_, a)| !a.certo).map(|(n, a)| pergunta(n, &a.nome, Some(&itens[n].nome)));
    let no_nome = a_mao(itens).filter_map(|(n, i)| {
        let d = dois_no_nome(&i.nome, c).filter(|d| !d.separados)?;
        let id = format!("dois_no_nome:{}", palavras(&i.nome).join("-"));
        let texto = format!(
            "{}: há dois remédios no nome, {} e {}. Se não é um produto só, ponha cada um num item.",
            i.nome, d.um, d.outro
        );
        Some(olhada(id, n, Tipo::Ritmo, texto, false))
    });
    sem_repetir(no_texto.chain(no_nome))
}

/// Os que a pessoa escreveu. O nome do catálogo já é o de um produto.
fn a_mao(itens: &[Item]) -> impl Iterator<Item = (usize, &Item)> {
    itens.iter().enumerate().filter(|(_, i)| i.medicamento_id.is_none())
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
            "Pingue 2 gotas em cada olho de 6 em 6 horas",
            "Inale 400 mcg de manhã e à noite",
            "Aplicar nos braços, pernas e tronco 2 vezes ao dia",
            "Lave com água e sabão, uma vez por dia",
            "Via subcutânea 40 mg 1x ao dia",
            "1 colher de sobremesa 3x/dia",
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
        assert!(na_receita(&l[..1], &c).unwrap().starts_with("Item 1: dipirona 1 g está no jeito de tomar"));
    }

    #[test]
    fn abreviado_e_mal_escrito_tambem_sao_remedio() {
        for (como, qual) in [
            ("1 comprimido de 6/6h e amoxi 500 de 8/8h", "amoxi 500"),
            ("1 comprimido de 6/6h e amoxacilina 500 mg de 8/8h", "amoxacilina 500 mg"),
            ("1 comprimido de 6/6h, clonazepan 2 mg à noite", "clonazepan 2 mg"),
            ("1 comprimido de 6/6h. Azitro 1x ao dia por 3 dias", "Azitro"),
            ("1 comprimido ao dia e omeprazol 20 em jejum", "omeprazol 20"),
        ] {
            assert_eq!(le("Dipirona", como), (vec![qual.to_owned()], vec![]), "{como}");
        }
        assert_eq!(le("Amoxicilina 500 mg", "Tomar a amoxacilina 500 mg de 8/8h"), (vec![], vec![]));
        for (como, qual) in [
            ("1 comprimido de 6/6h e fulanol de 8/8h", "fulanol"),
            ("1 comprimido de 6/6h e fulanol 20 de 8/8h", "fulanol 20"),
            ("Fulanol 30 mg à noite", "Fulanol 30 mg"),
            ("1 comprimido no almoço e fulanol de 8/8h", "fulanol"),
            ("1 comprimido ao dia e 20 gotas de fulanol", "fulanol"),
            ("1 comprimido ao dia e clonazepan", "clonazepan"),
        ] {
            assert_eq!(le("Dipirona", como), (vec![], vec![qual.to_owned()]), "{como}");
        }
    }

    #[test]
    fn dois_remedios_no_nome() {
        let c = crate::avisos::testes::de_verdade();
        let ve = |n: &str| dois_no_nome(n, &c).map(|d| (d.um, d.outro, d.separados));
        for (nome, outro, separados) in [
            ("Dipirona 500 mg, amoxacilina 500 mg", "amoxacilina 500 mg", true),
            ("Dipirona 500 mg; amoxi 500", "amoxi 500", true),
            ("Dipirona 500 mg, cloridrato de tramadol 50 mg", "cloridrato de tramadol 50 mg", true),
            ("Dipirona 500 mg\nRivotril 2 mg", "Rivotril 2 mg", true),
            ("Dipirona 500 mg + clonazepan 2 mg", "clonazepan 2 mg", false),
            ("Dipirona e amoxicilina", "amoxicilina", false),
        ] {
            let (_, o, s) = ve(nome).unwrap_or_else(|| panic!("{nome}"));
            assert_eq!((o.as_str(), s), (outro, separados), "{nome}");
        }
        for nome in [
            "Dipirona 500 mg",
            "Dipirona (Novalgina) 1 g",
            "Losartana 50 mg + hidroclorotiazida 12,5 mg",
            "Amoxicilina 875 mg, clavulanato 125 mg",
            "Dipirona, cafeína e orfenadrina",
            "Carbonato de cálcio 500 mg + vitamina D 400 UI",
            "Fórmula: dipirona 300 mg, amoxicilina 200 mg",
            "Amoxicilina 250 mg/5 ml, suspensão oral 150 ml",
            "Insulina NPH 100 UI/ml, Humulin N",
        ] {
            assert_eq!(ve(nome), None, "{nome}");
        }
        assert!(estranho_no_nome("Dipirona 500 mg + clonazepan 2 mg", &c).is_some());
        assert!(estranho_no_nome("Dipirona 500 mg + fulanol 30 mg", &c).is_some());
        assert!(estranho_no_nome("Losartana 50 mg + hidroclorotiazida 12,5 mg", &c).is_none());
    }
}
