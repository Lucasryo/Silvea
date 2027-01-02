//! O que o texto da consulta diz de remédio e ainda não tem resposta. Recebe o texto e o que há nas receitas dele, e não
//! confia na tela: corta de novo (`corta.rs`), faz a conta palavra por palavra (`sobrou`) e devolve o que falta. Com alguma
//! coisa faltando, nem a receita se assina nem a consulta se encerra.

use std::{collections::HashSet, sync::LazyLock};

use crate::{
    avisos::{COMUNS, Item, leva_de},
    catalogo::Catalogo,
    corta::{Cortado, Corte, Lista, Lugar, Nomes, Palavra, Porque, corta, de_outro, listas, palavras, um},
    marcas, papel, relido,
};

/* ---------- os nomes ---------- */
/// A lista que desce para a tela.
struct DaTela {
    um: HashSet<&'static str>,
    dois: HashSet<String>,
    nunca_so: HashSet<&'static str>,
}
fn junta(mut v: Vec<&str>) -> String {
    v.sort_unstable();
    v.join("+")
}
static DA_TELA: LazyLock<DaTela> = LazyLock::new(|| {
    let ts = include_str!("../../../../web/src/receita/nomes.ts");
    let da = |n: &str| {
        let depois = ts.split_once(&format!("export const {n} = '")).map_or("", |x| x.1);
        depois.split('\'').next().unwrap_or("").split(',').filter(|x| !x.is_empty())
    };
    DaTela {
        um: da("UM").collect(),
        dois: da("DOIS").map(|d| junta(d.split('+').collect())).collect(),
        nunca_so: da("NUNCA_SO").collect(),
    }
});
impl Nomes for DaTela {
    fn tem(&self, nome: &str) -> bool {
        self.um.contains(nome)
    }
    fn junto(&self, nomes: &[String]) -> bool {
        self.dois.contains(&junta(nomes.iter().map(String::as_str).collect()))
    }
    fn nunca_so(&self, nome: &str) -> bool {
        self.nunca_so.contains(nome)
    }
}
/// A da tela, as marcas do registro e, quando se tem, o catálogo da clínica.
struct Todos<'a>(Option<&'a Catalogo>);
impl Nomes for Todos<'_> {
    fn tem(&self, nome: &str) -> bool {
        DA_TELA.tem(nome)
            || (nome.len() > 4
                && !listas().nao_nome.tem(nome)
                && !COMUNS.contains(&nome)
                && !relido::QUIETAS.contains(&nome)
                && (marcas::registrado(nome) || self.0.is_some_and(|c| c.e_substancia(nome))))
    }
    fn junto(&self, nomes: &[String]) -> bool {
        DA_TELA.junto(nomes)
    }
    fn nunca_so(&self, nome: &str) -> bool {
        DA_TELA.nunca_so(nome)
    }
}

/* ---------- a conta ---------- */
/// Todos os lugares do texto em que o pedaço está escrito, sem ligar para espaço e quebra de linha.
fn onde(t: &[Palavra], trecho: &str) -> Vec<(usize, usize)> {
    let v = palavras(trecho);
    if v.is_empty() {
        return vec![];
    }
    let igual = |(_, j): &(usize, &[Palavra])| j.iter().zip(&v).all(|(a, b)| a.t == b.t);
    t.windows(v.len()).enumerate().filter(igual).map(|(i, _)| (i, i + v.len())).collect()
}
/// O que vai ao papel, com o pedaço do texto de onde veio.
pub struct NoPapel<'a> {
    pub nome: &'a str,
    pub como: &'a str,
    pub trecho: &'a str,
}
/// Toda palavra e todo número de um trecho que fala de tomar remédio está no papel, numa pergunta ou numa classe que a
/// pessoa vê (`vistos`). Devolve o que não está. A tela faz a mesma conta em `web/src/receita/cobre.ts`.
pub fn sobrou(texto: &str, itens: &[NoPapel], vistos: &[&str]) -> Vec<Lugar> {
    let l = listas();
    let algum = |w: &str, v: &[&Lista]| v.iter().any(|x| x.tem(w));
    let liga =
        |w: &str| algum(w, &[&l.cola, &l.liga, &l.manda, &l.troca, &l.por, &l.usa, &l.corrige, &l.liga_dose]);
    let alheio = |w: &str| {
        algum(
            w,
            &[&l.sinais, &l.queixas, &l.outro, &l.cuidado, &l.exame, &l.parente, &l.cronico, &l.em_exame],
        )
    };
    let t = palavras(texto);
    let mut visto: Vec<bool> = t.iter().map(|x| x.rot).collect();
    let mut perto = vec![false; t.len()];
    for (a, b) in vistos.iter().flat_map(|s| onde(&t, s)) {
        visto[a..b].fill(true);
    }
    for x in itens {
        let papel: HashSet<String> =
            palavras(&format!("{} {}", x.nome, x.como)).into_iter().map(|w| w.t).collect();
        for (a, b) in onde(&t, x.trecho) {
            perto[a..b].fill(true);
            for i in a..b {
                visto[i] = visto[i] || papel.contains(&t[i].t) || (!t[i].num && liga(&t[i].t));
            }
        }
    }
    let (mut r, mut i) = (vec![], 0);
    while i < t.len() {
        if visto[i] {
            i += 1;
            continue;
        }
        let mut e = i;
        while e + 1 < t.len()
            && !visto[e + 1]
            && !t[e + 1].fr
            && !t[e + 1].s.contains([',', ';'])
            && perto[e + 1] == perto[i]
        {
            e += 1;
        }
        let v = &t[i..=e];
        let num = v.iter().any(|x| x.num);
        let tem = |q: &dyn Fn(&str) -> bool| v.iter().any(|x| q(&x.t));
        // Dentro do pedaço de um remédio, tudo conta. Fora dele, só o que diz quanto e quando se toma.
        let conta = if perto[i] {
            num || v.iter().any(|x| !liga(&x.t) && x.t.chars().count() > 2)
        } else {
            let massa = v.windows(2).any(|p| p[0].num && um(&p[1].t, "mg|mcg|ui"));
            num && tem(&|w| algum(w, &[&l.doses, &l.massas]))
                && (tem(&|w| algum(w, &[&l.prazos, &l.momentos, &l.vias])) || massa)
                && !tem(&alheio)
        };
        if conta {
            r.push(Lugar { de: v[0].de, ate: v[v.len() - 1].ate });
        }
        i = e + 1;
    }
    // A frase inteira colada ao remédio, sem palavra de outro assunto, também espera um lugar.
    for i in 1..t.len() {
        if !t[i].fr || t[i].bl || visto[i] || !perto[i - 1] || perto[i] {
            continue;
        }
        let e = (i + 1..t.len()).find(|k| t[*k].fr).unwrap_or(t.len());
        let (v, de, ate) = (&t[i..e], t[i].de, t[e - 1].ate);
        if visto[i..e].iter().all(|x| !x)
            && !de_outro(v)
            && v.iter().any(|x| x.t.chars().count() > 3 && !x.num && !liga(&x.t))
            && !r.iter().any(|x: &Lugar| x.de < ate && x.ate > de)
        {
            r.push(Lugar { de, ate });
        }
    }
    r
}

/* ---------- o que falta ---------- */
/// Um pedaço do texto que espera a pessoa.
#[derive(Debug)]
pub struct Falta {
    pub porque: Porque,
    pub trecho: String,
    pub itens: Vec<Corte>,
}
/// O pedaço sem pontuação nem espaço a mais: é a frase que a resposta vale.
pub fn chave(trecho: &str) -> String {
    relido::resumo_da(&palavras(trecho).into_iter().map(|w| w.t).collect::<Vec<_>>().join(" "))
}
/// O texto de uma consulta, cortado uma vez para todas as perguntas.
pub struct Texto {
    t: Vec<Palavra>,
    pub c: Cortado,
    /// O que nem o corte nem as perguntas dele explicam.
    sobra: Vec<Falta>,
    lugar: Vec<Lugar>,
}
const fn dentro(a: Lugar, b: Lugar) -> bool {
    a.de >= b.de && a.ate <= b.ate
}
impl Texto {
    fn com(texto: &str, n: &dyn Nomes) -> Self {
        let c = corta(texto, n);
        let itens: Vec<NoPapel> =
            c.itens.iter().map(|i| NoPapel { nome: &i.nome, como: &i.como, trecho: &i.trecho }).collect();
        let vistos: Vec<&str> =
            c.fora.iter().map(|f| &*f.trecho).chain(c.perguntas.iter().map(|p| &*p.trecho)).collect();
        let lugar = sobrou(texto, &itens, &vistos);
        let sobra = |l: &Lugar| Falta {
            porque: Porque::NaoSei,
            trecho: texto[l.de..l.ate].to_owned(),
            itens: vec![],
        };
        Self { t: palavras(texto), sobra: lugar.iter().map(sobra).collect(), lugar, c }
    }
    pub fn novo(texto: &str, catalogo: Option<&Catalogo>) -> Self {
        Self::com(texto, &Todos(catalogo))
    }
    /// Onde o pedaço está escrito hoje, com a mesma pontuação por dentro.
    fn lugares(&self, trecho: &str) -> Vec<Lugar> {
        let v = palavras(trecho);
        let liso = |s: &str| s.replace('\n', "");
        onde(&self.t, trecho)
            .into_iter()
            .filter(|(a, b)| self.t[*a..*b].iter().zip(&v).skip(1).all(|(x, y)| liso(&x.s) == liso(&y.s)))
            .map(|(a, b)| Lugar { de: self.t[a].de, ate: self.t[b - 1].ate })
            .collect()
    }
    /// O pedaço está no texto, começa e acaba num corte, e nada se escreveu depois que seja do mesmo remédio.
    pub fn preso(&self, trecho: &str) -> bool {
        let corte = |x: usize| self.c.cortes.binary_search(&x).is_ok();
        self.lugares(trecho).into_iter().any(|l| corte(l.de) && corte(l.ate) && !self.cresceu(l))
    }
    /// O remédio que está em `trecho` ganhou mais texto para a frente.
    pub fn mais_que(&self, trecho: &str) -> bool {
        let l = self.lugares(trecho);
        !l.is_empty() && l.into_iter().all(|l| self.cresceu(l))
    }
    fn cresceu(&self, l: Lugar) -> bool {
        let passa = |x: &Corte| {
            x.ini >= l.de && x.fim <= l.ate && self.t.iter().any(|w| w.de >= l.ate && w.ate <= x.ate)
        };
        self.c.itens.iter().any(passa)
    }
    /// O que o texto diz e as receitas dele (`itens`) não, menos o que a pessoa já respondeu.
    pub fn faltam(&self, itens: &[Item], respondidos: &HashSet<String>, c: &Catalogo) -> Vec<Falta> {
        let todos = || self.c.itens.iter().chain(self.c.perguntas.iter().flat_map(|p| &p.itens));
        let receita: Vec<(&Item, Vec<Lugar>)> = itens.iter().map(|i| (i, self.lugares(&i.trecho))).collect();
        let nome = |x: &Corte| Lugar { de: x.ini, ate: x.fim };
        // O pedaço de um remédio só é dele mesmo com outro nome: "Novalgina" virou "Dipirona 500 mg" no catálogo.
        let so_ele = |l: Lugar| {
            todos().filter(|x| dentro(nome(x), l)).map(|x| x.ini).collect::<HashSet<_>>().len() == 1
        };
        let tem = |x: &Corte| {
            receita.iter().any(|(i, v)| {
                let aqui = |l: &Lugar| dentro(nome(x), *l) && (so_ele(*l) || mesmo(&i.nome, &x.nome, c));
                v.iter().any(aqui) || (v.is_empty() && mesmo(&i.nome, &x.nome, c))
            })
        };
        let a_mao = |x: &Corte| receita.iter().any(|(i, v)| v.is_empty() && mesmo(&i.nome, &x.nome, c));
        // A palavra que o corte não soube pôr só tem resposta quando o papel a diz, ou quando o item nasceu dela.
        let coberto = |l: Lugar, trecho: &str| {
            receita.iter().filter(|(_, v)| v.iter().any(|p| dentro(l, *p))).any(|(i, v)| {
                let papel: HashSet<String> = palavras(&format!("{} {}", i.nome, papel::frase_de(i)))
                    .into_iter()
                    .map(|w| w.t)
                    .collect();
                v.iter().any(|p| dentro(*p, l)) || palavras(trecho).iter().all(|w| papel.contains(&w.t))
            })
        };
        let livre = |trecho: &str| !respondidos.contains(&chave(trecho));
        let mut r: Vec<(usize, Falta)> = vec![];
        for q in &self.c.perguntas {
            let veio = match q.porque {
                Porque::NaoSei => !q.itens.is_empty() && q.itens.iter().all(tem),
                Porque::Ou | Porque::Corrige => q.itens.iter().any(a_mao),
                Porque::Todos | Porque::DeQuem => q.itens.iter().all(a_mao),
            };
            let l = Lugar { de: q.de, ate: q.ate };
            // O papel que ainda leva o "digo" não escolheu nada.
            let escolheu = |i: &Item| q.porque != Porque::Corrige || !corrigido(&papel::frase_de(i));
            let posto = receita.iter().any(|(i, v)| v.iter().any(|p| dentro(l, *p)) && escolheu(i));
            if !veio && !posto && livre(&q.trecho) {
                r.push((q.de, Falta { porque: q.porque, trecho: q.trecho.clone(), itens: q.itens.clone() }));
            }
        }
        for x in &self.c.itens {
            let perguntado = self.c.perguntas.iter().any(|q| x.ini >= q.de && x.fim <= q.ate);
            if !perguntado && !tem(x) && livre(&x.trecho) {
                let f = Falta { porque: Porque::NaoSei, trecho: x.trecho.clone(), itens: vec![x.clone()] };
                r.push((x.de, f));
            }
        }
        for (l, f) in self.lugar.iter().zip(&self.sobra) {
            if !coberto(*l, &f.trecho) && livre(&f.trecho) {
                r.push((l.de, Falta { porque: f.porque, trecho: f.trecho.clone(), itens: vec![] }));
            }
        }
        r.sort_by_key(|x| x.0);
        r.into_iter().map(|x| x.1).collect()
    }
    /// Os pedaços que já têm resposta guardada.
    pub fn respondidos(&self, guardados: &HashSet<String>) -> Vec<&str> {
        let perguntas = self.c.perguntas.iter().map(|p| &*p.trecho);
        let todos = perguntas
            .chain(self.c.itens.iter().map(|i| &*i.trecho))
            .chain(self.sobra.iter().map(|f| &*f.trecho));
        todos.filter(|t| guardados.contains(&chave(t))).collect()
    }
    /// O pedaço ainda está escrito, com qualquer pontuação.
    pub fn tem(&self, trecho: &str) -> bool {
        !onde(&self.t, trecho).is_empty()
    }
}
fn corrigido(frase: &str) -> bool {
    let (v, l) = (palavras(frase), listas());
    v.iter().any(|w| l.corrige.tem(&w.t))
        || v.windows(2).any(|p| l.corrige_dois.tem(&format!("{} {}", p[0].t, p[1].t)))
}
/// O mesmo remédio, escrito de outro jeito. Amoxicilina e amoxicilina com clavulanato são dois.
fn mesmo(a: &str, b: &str, c: &Catalogo) -> bool {
    let (p, q) = (palavras(a), palavras(b));
    let mistura = |p: &[Palavra], n: &str| {
        n.contains('+') || p.iter().skip(1).any(|w| w.t == "com" || w.t.starts_with("clav"))
    };
    if mistura(&p, a) != mistura(&q, b) {
        return false;
    }
    let nome = |w: &Palavra| {
        !w.num && w.t.len() > 2 && !COMUNS.contains(&w.t.as_str()) && !listas().massas.tem(&w.t)
    };
    let leva = |n: &str| leva_de(&Item { nome: n.into(), ..Item::default() }, c);
    p.iter().filter(|w| nome(w)).any(|w| q.iter().any(|o| o.t == w.t)) || !leva(a).is_disjoint(&leva(b))
}
/// O papel diz outra coisa que o pedaço do texto de onde o item veio, em qualquer palavra que não seja só de ligação.
pub fn difere(i: &Item) -> bool {
    if i.trecho.is_empty() {
        return false;
    }
    let (frase, l) = (papel::frase_de(i), listas());
    let do_texto: HashSet<String> = palavras(&i.trecho).into_iter().map(|w| w.t).collect();
    let a_mais = palavras(&format!("{} {frase}", i.nome))
        .iter()
        .any(|w| !do_texto.contains(&w.t) && (w.num || !(l.cola.tem(&w.t) || l.liga.tem(&w.t))));
    a_mais
        || !sobrou(&i.trecho, &[NoPapel { nome: &i.nome, como: &frase, trecho: &i.trecho }], &[]).is_empty()
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::avisos::testes::de_verdade;
    use serde::Deserialize;

    #[derive(Debug, PartialEq, Deserialize)]
    struct Exemplo {
        t: String,
        itens: Vec<(String, String)>,
        fora: Vec<(String, String)>,
        perguntas: Vec<(String, String)>,
        sobrou: Vec<String>,
    }

    #[test]
    fn a_tela_e_o_servidor_cortam_igual() {
        // `COBRE_EXEMPLOS` aponta outro arquivo igual, feito pela tela com quantos textos se quiser.
        let maior = std::env::var("COBRE_EXEMPLOS").ok().and_then(|p| std::fs::read_to_string(p).ok());
        let junto = include_str!("../../../../web/src/receita/cobre.exemplos.json");
        let certos: Vec<Exemplo> = serde_json::from_str(maior.as_deref().unwrap_or(junto)).unwrap();
        let mut erros = vec![];
        for x in &certos {
            let c = corta(&x.t, &*DA_TELA);
            let itens: Vec<NoPapel> =
                c.itens.iter().map(|i| NoPapel { nome: &i.nome, como: &i.como, trecho: &i.trecho }).collect();
            let vistos: Vec<&str> =
                c.fora.iter().map(|f| &*f.trecho).chain(c.perguntas.iter().map(|p| &*p.trecho)).collect();
            let sobra = sobrou(&x.t, &itens, &vistos);
            let meu = Exemplo {
                t: x.t.clone(),
                itens: c.itens.iter().map(|i| (i.nome.clone(), i.como.clone())).collect(),
                fora: c.fora.iter().map(|f| (f.classe.nome().into(), f.trecho.clone())).collect(),
                perguntas: c.perguntas.iter().map(|p| (p.porque.nome().into(), p.trecho.clone())).collect(),
                sobrou: sobra
                    .iter()
                    .map(|l| x.t[l.de..l.ate].split_whitespace().collect::<Vec<_>>().join(" "))
                    .collect(),
            };
            if meu != *x {
                erros.push((meu, x));
            }
        }
        assert!(erros.is_empty(), "{} de {}: {:#?}", erros.len(), certos.len(), &erros[..erros.len().min(8)]);
    }

    /* ---------- textos por sorteio, com a resposta certa de cada pedaço ---------- */
    struct Sorte(u32);
    impl Sorte {
        fn x(&mut self) -> f64 {
            self.0 = self.0.wrapping_add(0x6d2b_79f5);
            let mut x = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
            x = x.wrapping_add((x ^ (x >> 7)).wrapping_mul(61 | x)) ^ x;
            f64::from(x ^ (x >> 14)) / 4_294_967_296.0
        }
        fn p(&mut self, x: f64) -> bool {
            self.x() < x
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
        fn ate(&mut self, n: usize) -> usize {
            (self.x() * n as f64) as usize
        }
        fn um<'a>(&mut self, v: &'a str) -> &'a str {
            let n = self.ate(v.split('|').count());
            v.split('|').nth(n).unwrap()
        }
    }
    const SABIDOS: &str = "amoxicilina|dipirona|losartana|omeprazol|sertralina|metformina|prednisona|loratadina|ibuprofeno|azitromicina|enalapril|clonazepam|furosemida|cefalexina|naproxeno|paracetamol|atenolol|fluoxetina|ciprofloxacino|sinvastatina|captopril|anlodipino|alopurinol|pantoprazol|rivaroxabana";
    const INVENTADOS: &str =
        "Zarbinol|Trevoxan|Melcorate|Quintarex|Dolvicam|Nefrolat|Cardizepo|Brontivel|Ostelium";
    const TAMANHO: &str =
        "10 mg|25mg|50 mg|75 mg|100 mg|500 mg|850mg|1 g|40 mg|0,5 mg|12,5 mg|cinquenta miligramas";
    const DOSE: &str = "1 comprimido|1 cp|2 comprimidos|meio comprimido|1 cápsula|um comprimido";
    const VEZES: &str = "de 8/8h|12/12h|de 6 em 6 horas|1x ao dia|2x/dia|à noite|pela manhã|a cada 12 horas|ao deitar|em jejum|1-0-1";
    const PRAZO: &str = "por 7 dias|10 dias|por 3 meses|por duas semanas||";
    const RABO: &str = ". Início amanhã|. De estômago vazio|. Guardar na geladeira|. Suspender se FC menor que 50|; se glicemia < 100, não aplicar|. Não tomar com álcool|; máximo 4 por dia|, após as refeições|; depois 1 comprimido por dia por 30 dias|. Repetir em 15 dias se precisar| com bastante água|. Tomar longe do leite|. Em seguida, 2 cp por dia por 4 dias| se dor| em caso de dor";
    const FORA: &str = "Em uso de|Já toma|Usa|Mantenho|Suspendo|Parou|Não tolerou|Já usou|Tomou|Mãe usa|Alérgica a|Alergia a";
    const CONVERSA: &str = "Dor lombar há 3 dias|PA 140x90|Febre 38,5|Peso 70 kg|Glicemia 110|Retorno em 30 dias|Solicito hemograma|Atestado de 2 dias|Oriento repouso|HD: amigdalite|Nega alergia a medicamentos";
    const CORRIGE: &str = ", digo, 21 dias|. Errata: 21 dias|, aliás, 21 dias|, ou melhor, 21 dias";

    /// O texto, o nome e o jeito de cada remédio que é para tomar, os nomes que não são, e se há o que perguntar.
    type Montado = (String, Vec<(String, String)>, Vec<String>, bool);
    fn monta(semente: u32) -> Montado {
        let mut r = Sorte(semente);
        let mut livres: Vec<&str> = SABIDOS.split('|').collect();
        if r.p(0.3) {
            livres.extend(INVENTADOS.split('|'));
        }
        let (mut t, mut itens, mut fora, mut duvida) = (String::new(), vec![], vec![], false);
        let mut partes: Vec<String> = vec![];
        for _ in 0..r.ate(4) {
            if r.p(0.5) {
                partes.push(r.um(CONVERSA).into());
            } else {
                let n = livres.remove(r.ate(livres.len()));
                let tam = if r.p(0.5) { format!(" {}", r.um(TAMANHO)) } else { String::new() };
                partes.push(format!("{} {n}{tam}", r.um(FORA)));
                fora.push(n.to_lowercase());
            }
        }
        let onde = r.ate(partes.len() + 1);
        let cabeca = r.um("Prescrevo|Receito|Inicio|CD:|Rx:|P:");
        let lista = cabeca.ends_with(':');
        let mut corpo = cabeca.to_owned();
        for k in 0..=r.ate(4) {
            let n = livres.remove(r.ate(livres.len()));
            let nome = format!("{n} {}", r.um(TAMANHO));
            let mut como = format!("{} {} {}", r.um(DOSE), r.um(VEZES), r.um(PRAZO)).trim_end().to_owned();
            let mut antes = String::new();
            let liga = match (k, lista) {
                (0, _) => " ",
                (_, true) => r.um("\n|\n- |; |. |, |\n* "),
                _ => r.um(", | e |. |; | mais |, e "),
            };
            if r.p(0.12) {
                antes = format!("{}, ", r.um("se dor|se febre|caso tenha dor"));
                duvida |= k > 0 && matches!(liga, ", " | " mais ");
            }
            if r.p(0.3) {
                como += r.um(RABO);
            }
            corpo += &format!("{liga}{antes}{nome} {como}");
            if r.p(0.04) {
                corpo += r.um(CORRIGE);
                duvida = true;
            }
            itens.push((nome, format!("{antes}{como}")));
        }
        partes.insert(onde, corpo);
        for x in partes {
            if !t.is_empty() {
                t += r.um(". |.\n|\n|\n\n");
            }
            t += &x;
        }
        if r.p(0.1) {
            t = t.replace(", ", " , ");
        }
        if r.p(0.05) {
            t = t.to_uppercase();
        }
        (t, itens, fora, duvida)
    }
    fn so(t: &str) -> Vec<String> {
        palavras(t).into_iter().map(|w| w.t).collect()
    }
    fn da_tela(x: &Corte) -> Item {
        Item {
            nome: x.nome.clone(),
            instrucao: x.como.clone(),
            jeito: Some(crate::avisos::Jeito::Texto),
            trecho: x.trecho.clone(),
            ..Item::default()
        }
    }

    /// Não depende de coleção de frases: cada texto é sorteado, e sabe-se o que é de cada remédio.
    #[test]
    fn nada_do_sorteio_some_nem_se_assina_sem_resposta() {
        let mil = std::env::var("SORTEIOS").ok().and_then(|n| n.parse().ok()).unwrap_or(4_000);
        let c = de_verdade();
        let (mut erros, mut comuns, mut perguntou, nada) = (vec![], 0, 0, HashSet::new());
        for k in 0..mil {
            let (t, certos, fora, duvida) = monta(k);
            let x = Texto::com(&t, &*DA_TELA);
            let mut erra = |m: String| erros.push(format!("{k}: {m}\n{t:?}"));
            // O que está numa pergunta só vira item depois da resposta. O "digo" que fosse direto ao papel segura igual.
            let livre = |i: &&Corte| {
                !x.c.perguntas.iter().any(|q| i.ini >= q.de && i.fim <= q.ate && q.porque != Porque::Corrige)
            };
            let prontos: Vec<&Corte> = x.c.itens.iter().filter(livre).collect();
            let pergunta: Vec<String> = x
                .faltam(&prontos.iter().map(|i| da_tela(i)).collect::<Vec<_>>(), &nada, &c)
                .iter()
                .flat_map(|f| so(&f.trecho))
                .collect();
            let visto: Vec<String> = x.c.fora.iter().flat_map(|f| so(&f.trecho)).collect();
            for (nome, como) in &certos {
                let n = so(nome)[0].clone();
                if pergunta.contains(&n) {
                    continue;
                }
                let Some(i) = x.c.itens.iter().find(|i| so(&i.nome).contains(&n)) else {
                    erra(format!("sumiu {nome}"));
                    continue;
                };
                let (papel, certo) = (so(&format!("{} {}", i.nome, i.como)), so(&format!("{nome} {como}")));
                let conta = |v: &[String], w: &String| v.iter().filter(|y| *y == w).count();
                if certo.iter().any(|w| conta(&papel, w) < conta(&certo, w))
                    || papel.iter().any(|w| !certo.contains(w))
                {
                    erra(format!("{nome} saiu {:?}", i.como));
                }
            }
            for f in &fora {
                if x.c.itens.iter().any(|i| so(&i.nome).contains(f)) {
                    erra(format!("entrou {f}"));
                } else if !visto.contains(f) && !pergunta.contains(f) {
                    erra(format!("calou {f}"));
                }
            }
            if !duvida {
                comuns += 1;
                perguntou += i32::from(!pergunta.is_empty());
            }
            // Uma receita a que falta um remédio do texto não se assina, seja qual for.
            for sem in 0..prontos.len() {
                let resto: Vec<Item> =
                    prontos.iter().enumerate().filter(|(n, _)| *n != sem).map(|(_, i)| da_tela(i)).collect();
                let n = so(&prontos[sem].nome)[0].clone();
                if !x.faltam(&resto, &nada, &c).iter().any(|f| so(&f.trecho).contains(&n)) {
                    erra(format!("assinava sem {n}"));
                }
            }
        }
        assert!(erros.is_empty(), "{} de {mil}\n{}", erros.len(), erros[..erros.len().min(12)].join("\n"));
        assert!(perguntou * 10 < comuns, "perguntou {perguntou} de {comuns}");
        eprintln!("{mil} textos; perguntou {perguntou} de {comuns}");
    }

    #[test]
    fn a_resposta_vale_para_o_pedaco_e_o_item_para_o_remedio_dele() {
        let c = de_verdade();
        let nada = HashSet::new();
        let falta = |t: &str, i: &[Item], r: &HashSet<String>| {
            Texto::novo(t, Some(&c)).faltam(i, r, &c).into_iter().map(|f| f.trecho).collect::<Vec<_>>()
        };
        let i =
            |nome: &str, trecho: &str| Item { nome: nome.into(), trecho: trecho.into(), ..Item::default() };
        let t = "Dor. Prescrevo novalgina 1 g de 6/6h se dor e loratadina 10 mg à noite.";
        assert_eq!(falta(t, &[], &nada).len(), 2);
        let um = &Texto::novo(t, Some(&c)).c.itens[0].trecho.clone();
        // No catálogo o nome é outro, e o pedaço continua sendo dele.
        assert_eq!(falta(t, &[i("Dipirona 1 g", um)], &nada), ["e loratadina 10 mg à noite"]);
        assert_eq!(falta(t, &[i("Dipirona 1 g", ""), i("Loratadina 10 mg", "")], &nada), [""; 0]);
        let nao = HashSet::from([chave("loratadina 10 mg  à noite"), chave(" e loratadina 10 mg à noite")]);
        assert_eq!(falta(t, &[i("Dipirona 1 g", um)], &nao), [""; 0]);
        // Mudou a frase, a resposta não vale mais.
        assert_eq!(falta(&t.replace("à noite", "cedo"), &[i("Dipirona 1 g", um)], &nao).len(), 1);
        // Amoxicilina na receita não é a amoxicilina com clavulanato do texto.
        let t = "Receito amoxicilina com clavulanato 875 mg de 12/12h por 7 dias";
        assert_eq!(falta(t, &[i("Amoxicilina 500 mg", "")], &nada).len(), 1);
        // O que está em uso, suspenso ou é de outra pessoa não segura nada.
        assert_eq!(falta("Em uso de losartana 50 mg. Suspendo atenolol. Mãe usa AAS.", &[], &nada), [""; 0]);
    }

    #[test]
    fn a_janela_do_pin_mostra_o_que_mudou_entre_o_texto_e_o_papel() {
        let i = |como: &str| Item {
            nome: "Atenolol 50 mg".into(),
            instrucao: como.into(),
            jeito: Some(crate::avisos::Jeito::Texto),
            trecho: "Prescrevo atenolol 50 mg, 1 cp cedo. Suspender se FC menor que 50".into(),
            ..Item::default()
        };
        assert!(!difere(&i("1 cp cedo. Suspender se FC menor que 50")));
        assert!(difere(&i("1 cp cedo")));
        assert!(difere(&i("2 cp cedo. Suspender se FC menor que 50")));
    }
}
