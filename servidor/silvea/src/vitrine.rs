//! O que o painel manda, escrito na página do site antes de ela sair: planos, preços, frases e a comparação. Quem visita vê
//! o valor de agora sem esperar script, e a busca também.
//!
//! O desenho de cada pedaço vem de `web/ferramentas/site-planos.mjs`, que o build deixa em `moldes.json`. As contas daqui são
//! as mesmas de lá, e `web/src/vitrine/planos-prova.json` cobra que os dois escrevam igual, letra por letra.

use std::collections::{HashMap, HashSet};

use plataforma::{Dados, DoSite, PlanoNoSite as Plano};
use serde::Deserialize;
use serde_json::Value;

/// Uma linha da comparação: o que é e o módulo, quando há.
type Linha = (String, Option<String>);

#[derive(Debug, Deserialize)]
struct Destaques {
    base: Vec<(String, Vec<String>)>,
    mais: Vec<(String, Vec<String>)>,
    cabem: usize,
}

/// `web/ferramentas/site-planos.mjs`, `MOLDES`.
#[derive(Debug, Deserialize)]
pub struct Moldes {
    destaques: Destaques,
    pub compara: Vec<(String, Vec<Linha>)>,
    areas: Vec<(String, String)>,
    fechada: String,
    so_uma: String,
    vende_todas: String,
    vende: String,
    cartao: String,
    assinar: String,
    pedir: String,
    assinar_o: String,
    pedir_o: String,
    item: String,
    sem_preco: String,
    preco: String,
    era: String,
    partir: String,
    partir_fim: String,
    tabela: String,
    coluna: String,
    grupo: String,
    linha: String,
    tem: String,
    nao: String,
    celula: String,
    pix: String,
    dono: String,
    quem_somos: String,
    email: String,
}

/// O nome do pedaço e o que entra no lugar dele. O que falta aqui fica com o texto de reserva da página.
pub type Pedacos = HashMap<&'static str, String>;

const PESSOAS: &str = "#pessoas";

/// O pedaço que diz se a venda aceita cada profissão.
const FECHA: [(&str, &str); 10] = [
    ("fecha-medica", "medica"),
    ("fecha-odonto", "odonto"),
    ("fecha-nutricao", "nutricao"),
    ("fecha-veterinaria", "veterinaria"),
    ("fecha-psicologia", "psicologia"),
    ("fecha-fisioterapia", "fisioterapia"),
    ("fecha-fono", "fono"),
    ("fecha-terapia-ocupacional", "terapia_ocupacional"),
    ("fecha-estetica", "estetica"),
    ("fecha-podologia", "podologia"),
];

/// Texto de fora nunca vira marcação.
pub fn texto(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Dentro de um `<script>`, com as aspas.
fn cita(t: &str) -> String {
    Value::from(t).to_string().replace('<', "\\u003c")
}

/// O mesmo, sem as aspas: a página já as tem.
pub fn entre_aspas(t: &str) -> String {
    let c = cita(t);
    c.strip_prefix('"').and_then(|c| c.strip_suffix('"')).unwrap_or_default().to_owned()
}

/// Troca cada `%nome%` de uma vez só: um valor com `%` dentro não é lido de novo.
fn enche(molde: &str, v: &[(&str, &str)]) -> String {
    let mut fica = String::with_capacity(molde.len() * 2);
    let mut resto = molde;
    while let Some((antes, depois)) = resto.split_once('%') {
        fica.push_str(antes);
        let achou = depois
            .split_once('%')
            .and_then(|(k, fim)| v.iter().find(|(nome, _)| *nome == k).map(|(_, valor)| (*valor, fim)));
        if let Some((valor, fim)) = achou {
            fica.push_str(valor);
            resto = fim;
        } else {
            fica.push('%');
            resto = depois;
        }
    }
    fica.push_str(resto);
    fica
}

/// `19900` vira `R$ 199`, e `15920` vira `R$ 159,20`.
fn reais(c: i64) -> String {
    let inteiro = (c / 100).to_string();
    let mut com_ponto = String::new();
    for (i, d) in inteiro.chars().enumerate() {
        if i > 0 && (inteiro.len() - i).is_multiple_of(3) {
            com_ponto.push('.');
        }
        com_ponto.push(d);
    }
    if c % 100 == 0 { format!("R$\u{a0}{com_ponto}") } else { format!("R$\u{a0}{com_ponto},{:02}", c % 100) }
}

fn lista(l: &[String]) -> String {
    match l {
        [] => String::new(),
        [um] => um.clone(),
        [antes @ .., fim] => format!("{} e {fim}", antes.join(", ")),
    }
}

fn tamanho(ate: Option<i32>) -> String {
    match ate {
        None => "Pessoas sem limite".into(),
        Some(1) => "1 pessoa com acesso".into(),
        Some(n) => format!("Até {n} pessoas com acesso"),
    }
}

/// O que se diz de um plano que nasceu sem frase no painel.
fn para_quem(ate: Option<i32>) -> &'static str {
    match ate {
        Some(1) => "Para quem atende sozinho.",
        None => "Para a casa que não quer contar acesso.",
        Some(_) => "Para a equipe que divide a mesma agenda.",
    }
}

/// Quem escreve no painel esquece o ponto, e as duas frases do cartão virariam uma.
fn ponto(t: &str) -> String {
    if t.ends_with(['.', '!', '?', ':', '…']) { t.to_owned() } else { format!("{t}.") }
}

fn tem(p: &Plano, m: Option<&str>) -> bool {
    m.is_none_or(|m| !p.fora.iter().any(|f| f == m))
}

/// O cupom que o site anuncia: o da faixa, e na falta dela o da janela.
struct Cupom<'a> {
    meses: Option<i64>,
    precos: &'a Value,
}

fn cupom_de(oferta: &Value) -> Option<Cupom<'_>> {
    let c = ["faixa", "entrada"].iter().map(|l| &oferta[l]["cupom"]).find(|c| c.is_object())?;
    Some(Cupom { meses: c["meses"].as_i64(), precos: &c["precos"] })
}

/// Quanto sai hoje e, com desconto, quanto era.
fn quanto(p: &Plano, cupom: Option<&Cupom<'_>>) -> Option<(i64, Option<i64>)> {
    if p.preco <= 0 {
        return None;
    }
    let com = cupom.and_then(|c| c.precos[&p.id].as_i64()).filter(|com| *com < p.preco);
    Some(com.map_or((p.preco, None), |com| (com, Some(p.preco))))
}

fn depois(meses: Option<i64>, cheio: i64) -> String {
    match meses {
        None | Some(0) => String::new(),
        Some(1) => format!("no primeiro mês, depois {}", reais(cheio)),
        Some(n) => format!("por {n} meses, depois {}", reais(cheio)),
    }
}

fn maiuscula(t: &str) -> String {
    let mut l = t.chars();
    l.next().map_or_else(String::new, |c| c.to_uppercase().chain(l).collect())
}

/// Em que planos um recurso está, na ordem do site.
enum Onde {
    Todos,
    /// Neste e em todos os que vêm depois.
    Desde(String),
    /// `no plano Clínica` ou `nos planos Clínica e Rede`.
    Nestes(String),
}

fn onde(planos: &[Plano], m: &str) -> Option<Onde> {
    let com: Vec<bool> = planos.iter().map(|p| tem(p, Some(m))).collect();
    let nomes: Vec<String> =
        planos.iter().zip(&com).filter(|(_, c)| **c).map(|(p, _)| p.nome.clone()).collect();
    let primeiro = com.iter().position(|c| *c)?;
    Some(if nomes.len() == planos.len() {
        Onde::Todos
    } else if nomes.len() > 1 && com[primeiro..].iter().all(|c| *c) {
        Onde::Desde(planos[primeiro].nome.clone())
    } else if nomes.len() > 1 {
        Onde::Nestes(format!("nos planos {}", lista(&nomes)))
    } else {
        Onde::Nestes(format!("no plano {}", lista(&nomes)))
    })
}

/// Onde está um recurso, no meio de uma frase.
fn vem(planos: &[Plano], m: &str) -> String {
    match onde(planos, m) {
        None => "em plano combinado à parte".to_owned(),
        Some(Onde::Todos) => "em qualquer plano".to_owned(),
        Some(Onde::Desde(p)) => format!("a partir do plano {p}"),
        Some(Onde::Nestes(l)) => l,
    }
}

/// As frases que falam dos planos, sem marca nenhuma.
fn frases(planos: &[Plano]) -> Pedacos {
    let quantos = match planos.len() {
        1 => "Um plano só",
        2 => "Dois planos",
        3 => "Três planos",
        4 => "Quatro planos",
        _ => "Os planos",
    };
    let em_todos = planos.iter().all(|p| tem(p, Some("assistente")));
    let junta = |faz: fn(usize, &Plano) -> String| {
        lista(&planos.iter().enumerate().map(|(i, p)| faz(i, p)).collect::<Vec<_>>())
    };
    let falta = match (planos.len() > 1, planos.iter().any(|p| p.pessoa.is_some())) {
        (true, true) => "muda de plano ou põe pessoas a mais",
        (true, false) => "muda de plano",
        (false, true) => "põe pessoas a mais",
        (false, false) => "fala com a gente",
    };
    // Um plano sem limite é o maior de todos.
    let maior = planos.iter().map(|p| p.ate).collect::<Option<Vec<_>>>().and_then(|l| l.into_iter().max());
    let fala = "com o banco ligado, a conta fecha quando o Pix cai.";
    HashMap::from([
        (
            "planos-titulo",
            format!(
                "{quantos}. {}",
                match (em_todos, planos.len() > 1) {
                    (true, true) => "O Assistente vem em todos.",
                    (true, false) => "O Assistente vem junto.",
                    (false, true) => "Escolha o do tamanho da casa.",
                    (false, false) => "Sem fidelidade.",
                }
            ),
        ),
        (
            "planos-resumo",
            junta(|i, p| match p.ate {
                None => format!("{} sem limite de pessoas", p.nome),
                Some(n) if i > 0 => format!("{} até {n}", p.nome),
                Some(1) => format!("{} para 1 pessoa", p.nome),
                Some(n) => format!("{} até {n} pessoas", p.nome),
            }),
        ),
        (
            "planos-cabem",
            junta(|i, p| {
                let n = match p.ate {
                    None => "não tem limite de pessoas".to_owned(),
                    Some(1) => "é para 1 pessoa".to_owned(),
                    Some(n) if i > 0 => format!("vai até {n}"),
                    Some(n) => format!("vai até {n} pessoas"),
                };
                format!("{} {} {n}", if i > 0 { "o" } else { "O plano" }, p.nome)
            }),
        ),
        (
            "planos-linha",
            planos
                .iter()
                .map(|p| {
                    let preco =
                        if p.preco > 0 { format!(", {} por mês", reais(p.preco)) } else { String::new() };
                    format!("{}, {}{preco}", p.nome, tamanho(p.ate).to_lowercase())
                })
                .collect::<Vec<_>>()
                .join("; "),
        ),
        ("falta-lugar", falta.to_owned()),
        (
            "mais-gente",
            maior.map_or_else(
                || "Equipe grande? Fale com a gente".to_owned(),
                |n| format!("Mais de {n} {}? Fale com a gente", if n == 1 { "pessoa" } else { "pessoas" }),
            ),
        ),
        (
            "pix-onde",
            match onde(planos, "pix_automatico") {
                None => String::new(),
                Some(Onde::Todos) => maiuscula(fala),
                Some(Onde::Desde(p)) => format!("Do plano {p} para cima, {fala}"),
                Some(Onde::Nestes(l)) => format!("{}, {fala}", maiuscula(&l)),
            },
        ),
        ("leva-repasses", vem(planos, "repasses")),
        ("leva-campanhas", vem(planos, "campanhas")),
        ("leva-contador", vem(planos, "pasta_contador")),
    ])
}

impl Moldes {
    /// Tudo o que o site mostra no plano de antes também está neste?
    fn leva(&self, p: &Plano, antes: &Plano) -> bool {
        let linhas = self.compara.iter().flat_map(|(_, l)| l).filter_map(|(_, m)| m.as_deref());
        linhas.filter(|m| *m != PESSOAS).all(|m| tem(p, Some(m)) || !tem(antes, Some(m)))
    }

    fn mais(&self, p: &Plano, antes: Option<&Plano>) -> Vec<String> {
        let d = &self.destaques;
        let mut usados: HashSet<&str> = HashSet::new();
        let base: &[(String, Vec<String>)] = if antes.is_some() { &[] } else { &d.base };
        let mut l: Vec<String> = vec![];
        for (nome, ms) in base.iter().chain(&d.mais) {
            let entra = ms.iter().all(|m| {
                tem(p, Some(m)) && !usados.contains(m.as_str()) && antes.is_none_or(|a| !tem(a, Some(m)))
            });
            if entra {
                usados.extend(ms.iter().map(String::as_str));
                l.push(nome.clone());
            }
        }
        if l.len() > d.cabem {
            let sobra = l.len() - d.cabem + 1;
            l.truncate(d.cabem - 1);
            l.push(format!("E mais {sobra}, na comparação"));
        }
        l
    }

    fn preco(&self, p: &Plano, cupom: Option<&Cupom<'_>>) -> String {
        let Some((hoje, cheio)) = quanto(p, cupom) else { return self.sem_preco.clone() };
        let conta = cheio.map(|c| depois(cupom.and_then(|c| c.meses), c)).filter(|t| !t.is_empty());
        let mut quando = conta.unwrap_or_else(|| "Sem fidelidade".into());
        if let Some(v) = p.pessoa {
            quando = format!("{quando}. Cada pessoa a mais, {}.", reais(v));
        }
        let era = cheio.map(|c| enche(&self.era, &[("cheio", &reais(c))])).unwrap_or_default();
        enche(&self.preco, &[("era", &era), ("hoje", &reais(hoje)), ("quando", &texto(&quando))])
    }

    fn cartao(
        &self,
        p: &Plano,
        vizinho: Option<&Plano>,
        cupom: Option<&Cupom<'_>>,
        h: &str,
        aberta: bool,
    ) -> String {
        let antes = vizinho.filter(|a| self.leva(p, a));
        let mais = self.mais(p, antes);
        let abre = match antes {
            None => "Já vem com".to_owned(),
            Some(a) if mais.is_empty() => format!("Tudo do plano {}, para mais gente", a.nome),
            Some(a) => format!("Tudo do plano {}, e", a.nome),
        };
        let para = ponto(p.para.as_deref().unwrap_or_else(|| para_quem(p.ate)));
        let diz = p.resolve.as_deref().map_or_else(|| para.clone(), |r| format!("{para} {}", ponto(r)));
        let botao = if aberta { &self.assinar_o } else { &self.pedir_o };
        let itens: String = mais.iter().map(|x| enche(&self.item, &[("x", &texto(x))])).collect();
        enche(
            &self.cartao,
            &[
                ("h", h),
                ("id", &texto(&p.id)),
                ("nome", &texto(&p.nome)),
                ("botao", &enche(botao, &[("nome", &texto(&p.nome))])),
                ("classe", if p.destaque { " class=\"meio\"" } else { "" }),
                ("tamanho", &tamanho(p.ate)),
                ("texto", &texto(&diz)),
                ("preco", &self.preco(p, cupom)),
                ("antes", &texto(&abre)),
                ("mais", &itens),
            ],
        )
    }

    fn cartoes(&self, planos: &[Plano], cupom: Option<&Cupom<'_>>, h: &str, aberta: bool) -> String {
        let vizinho = |i: usize| i.checked_sub(1).map(|i| &planos[i]);
        planos.iter().enumerate().map(|(i, p)| self.cartao(p, vizinho(i), cupom, h, aberta)).collect()
    }

    fn celula(&self, p: &Plano, m: Option<&str>) -> String {
        if m != Some(PESSOAS) {
            return if tem(p, m) { self.tem.clone() } else { self.nao.clone() };
        }
        let cabe = match p.ate {
            None => "Sem limite".into(),
            Some(1) => "1".into(),
            Some(n) => format!("Até {n}"),
        };
        enche(&self.celula, &[("x", &cabe)])
    }

    fn comparacao(&self, planos: &[Plano]) -> String {
        let colunas = (planos.len() + 1).to_string();
        let mut grupos = vec![];
        for (nome, linhas) in &self.compara {
            // Recurso que não está em plano nenhum não se anuncia.
            let vivas: String = linhas
                .iter()
                .map(|(n, m)| (n, m.as_deref()))
                .filter(|(_, m)| *m == Some(PESSOAS) || planos.iter().any(|p| tem(p, *m)))
                .map(|(n, m)| {
                    let celulas: String = planos.iter().map(|p| self.celula(p, m)).collect();
                    enche(&self.linha, &[("nome", &texto(n)), ("celulas", &celulas)])
                })
                .collect();
            if !vivas.is_empty() {
                grupos.push(enche(
                    &self.grupo,
                    &[("colunas", &colunas), ("nome", &texto(nome)), ("linhas", &vivas)],
                ));
            }
        }
        let cabeca: String = planos.iter().map(|p| enche(&self.coluna, &[("x", &texto(&p.nome))])).collect();
        enche(&self.tabela, &[("planos", &cabeca), ("grupos", &grupos.join("\n"))])
    }

    fn partir(&self, planos: &[Plano], cupom: Option<&Cupom<'_>>) -> Option<String> {
        let (hoje, cheio) = planos.iter().filter_map(|p| quanto(p, cupom)).min_by_key(|q| q.0)?;
        let fim = cheio.map(|c| depois(cupom.and_then(|c| c.meses), c)).unwrap_or_default();
        let fim = if fim.is_empty() { fim } else { enche(&self.partir_fim, &[("x", &texto(&fim))]) };
        Some(enche(&self.partir, &[("hoje", &reais(hoje)), ("fim", &fim)]))
    }

    /// Quem responde pela Silvea, com o que já se sabe. O que falta não vira linha.
    fn empresa(&self, d: &Dados, v: &mut Pedacos) {
        let cnpj = d.cnpj.as_ref().map(|c| format!("CNPJ {c}"));
        let quem: Vec<&str> =
            [&d.razao_social, &cnpj, &d.endereco].into_iter().filter_map(|x| x.as_deref()).collect();
        let quem = texto(&quem.join(", "));
        let rodape = d.razao_social.is_some() || d.cnpj.is_some();
        v.insert("dono", if rodape { enche(&self.dono, &[("x", &quem)]) } else { String::new() });
        let linhas: Vec<String> = [
            Some(quem).filter(|q| !q.is_empty()).map(|q| format!("Quem responde pela Silvea: {q}.")),
            d.encarregado.as_ref().map(|e| format!("Encarregado pelos dados pessoais: {}.", texto(e))),
            d.email.as_ref().map(|e| enche(&self.email, &[("x", &texto(e))])),
        ]
        .into_iter()
        .flatten()
        .collect();
        let somos = if linhas.is_empty() {
            String::new()
        } else {
            enche(&self.quem_somos, &[("x", &linhas.join("<br />"))])
        };
        v.insert("quem-somos", somos);
        let busca = [
            ("legalName", &d.razao_social),
            ("taxID", &d.cnpj),
            ("address", &d.endereco),
            ("email", &d.email),
        ];
        v.insert(
            "empresa",
            busca.iter().filter_map(|(k, x)| x.as_ref().map(|x| format!("\"{k}\":{},", cita(x)))).collect(),
        );
        // Sem número no painel, fica o que já está na página.
        if let Some(n) = &d.whatsapp {
            v.insert("whatsapp", n.clone());
        }
    }

    /// Todos os pedaços da página, com o que o painel diz agora.
    /// Que profissões o site vende. A que não se assina troca o botão pelo de avisar.
    fn da_venda(&self, oferta: &Value, v: &mut Pedacos) {
        let Some(areas) = oferta["areas"].as_array() else { return };
        let vende = |id: &str| areas.iter().any(|a| a == id);
        for (nome, id) in FECHA {
            v.insert(nome, if vende(id) { String::new() } else { self.fechada.clone() });
        }
        let uma = if let [a] = areas.as_slice() { a.as_str() } else { None };
        v.insert("so-uma", uma.map(|a| enche(&self.so_uma, &[("x", &texto(a))])).unwrap_or_default());
        let nomes: Vec<String> =
            self.areas.iter().filter(|(id, _)| vende(id)).map(|(_, n)| n.clone()).collect();
        let diz = if nomes.len() == self.areas.len() {
            self.vende_todas.clone()
        } else {
            enche(&self.vende, &[("x", &lista(&nomes))])
        };
        v.insert("vende", diz);
    }

    pub fn pedacos(&self, s: &DoSite) -> Pedacos {
        let mut v = Pedacos::new();
        let oferta = s.oferta.to_string().replace('<', "\\u003c");
        v.insert(
            "oferta",
            format!("<script type=\"application/json\" id=\"oferta\">{oferta}</script>\n    "),
        );
        self.empresa(&s.dados, &mut v);
        // Com a entrada por pedido, o botão não promete assinar na hora.
        let aberta = s.oferta["aberta"] != false;
        v.insert("assinar", if aberta { &self.assinar } else { &self.pedir }.clone());
        self.da_venda(&s.oferta, &mut v);
        // Sem plano nenhum no painel, não há o que contar: fica a reserva.
        if s.planos.is_empty() {
            return v;
        }
        let cupom = cupom_de(&s.oferta);
        let cupom = cupom.as_ref();
        v.extend(frases(&s.planos));
        v.insert("cartoes-h2", self.cartoes(&s.planos, cupom, "h2", aberta));
        v.insert("cartoes-h3", self.cartoes(&s.planos, cupom, "h3", aberta));
        v.insert("tabela", self.comparacao(&s.planos));
        let pix = v.get("pix-onde").filter(|t| !t.is_empty());
        let pix = pix.map(|t| enche(&self.pix, &[("x", &texto(t))])).unwrap_or_default();
        v.insert("pix", pix);
        if let Some(p) = self.partir(&s.planos, cupom) {
            v.insert("partir", p);
        }
        let ofertas: Vec<String> = s
            .planos
            .iter()
            .filter(|p| p.preco > 0)
            .map(|p| {
                let (nome, reais, centavos) = (cita(&p.nome), p.preco / 100, p.preco % 100);
                format!(
                    "{{\"@type\":\"Offer\",\"name\":{nome},\"price\":\"{reais}.{centavos:02}\",\"priceCurrency\":\"BRL\",\"category\":\"subscription\"}}"
                )
            })
            .collect();
        let ofertas =
            if ofertas.is_empty() { String::new() } else { format!("\"offers\":[{}],", ofertas.join(",")) };
        v.insert("ofertas", ofertas);
        v
    }
}

#[cfg(test)]
pub mod testes {
    #![allow(clippy::unwrap_used)]
    use serde_json::json;

    use super::*;

    pub const PROVA: &str = include_str!("../../../web/src/vitrine/planos-prova.json");

    fn um<T: serde::de::DeserializeOwned>(v: &Value) -> T {
        serde_json::from_value(v.clone()).unwrap()
    }

    fn plano(p: &Value) -> Plano {
        Plano {
            id: um(&p["id"]),
            nome: um(&p["nome"]),
            ate: um(&p["ate"]),
            preco: um(&p["preco"]),
            pessoa: um(&p["pessoa"]),
            fora: um(&p["fora"]),
            para: um(&p["para"]),
            resolve: um(&p["resolve"]),
            destaque: um(&p["destaque"]),
        }
    }

    /// O build e a prévia do painel escrevem em JavaScript, e o site no ar escreve daqui. Um teste de lá grava a prova.
    #[test]
    fn escreve_igual_ao_molde_do_site() {
        let prova: Value = serde_json::from_str(PROVA).unwrap();
        let moldes: Moldes = um(&prova["moldes"]);
        let casos = prova["casos"].as_array().unwrap();
        assert!(casos.len() > 3);
        for c in casos {
            let site = DoSite {
                dados: um(&c["empresa"]),
                planos: c["planos"].as_array().unwrap().iter().map(plano).collect(),
                oferta: json!({ "faixa": { "cupom": c["cupom"] }, "entrada": null, "aberta": c["aberta"], "areas": c["areas"] }),
            };
            let saiu = moldes.pedacos(&site);
            for (nome, diz) in c["sai"].as_object().unwrap() {
                let daqui = saiu.get(nome.as_str());
                // Sem preço nenhum, a frase de reserva fica na página.
                if nome == "partir" && daqui.is_none() {
                    assert!(site.planos.iter().all(|p| p.preco == 0));
                    continue;
                }
                assert_eq!(daqui.map(String::as_str), diz.as_str(), "{nome}, em {}", c["nome"]);
            }
        }
    }

    #[test]
    fn o_que_se_escreve_no_painel_nunca_vira_marcacao() {
        let t = "</script><b>\"%hoje%\" & \\ fim";
        assert_eq!(texto(t), "&lt;/script&gt;&lt;b&gt;&quot;%hoje%&quot; &amp; \\ fim");
        assert_eq!(entre_aspas(t), "\\u003c/script>\\u003cb>\\\"%hoje%\\\" & \\\\ fim");
        assert_eq!(enche("%a%, 10% e %b%", &[("a", "%b%"), ("b", "x")]), "%b%, 10% e x");
    }
}
