//! O que cada linha é, por regras, com o porquê à vista. Quem o banco escreveu vira um grupo; do grupo sai a
//! categoria. A certeza diz quem decide: com 2 a linha já se explica, com 1 a tela pergunta, com 0 ninguém sabe ainda.
//! O que a pessoa disse vale mais do que qualquer regra daqui.

use std::collections::{BTreeMap, HashMap, HashSet};

use time::{Date, Duration};
use uuid::Uuid;

use crate::{dinheiro::soma_meses, leitor::minusculo};

/// Gente que mandou dinheiro e não está no cadastro. É uma pergunta só, para todas.
pub const GENTE: &str = "+*";
pub const ENTRE_CONTAS: &str = "transferencia";
pub const CARTAO: &str = "cartao";

pub const SEI: i16 = 2;
pub const PALPITE: i16 = 1;
pub const DISSE: i16 = 3;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Mov {
    pub id: Uuid,
    pub conta_id: Uuid,
    pub dia: crate::tipos::Dia,
    pub valor: i64,
    pub texto: String,
    pub grupo: String,
    pub quem: String,
    pub forma: String,
    pub categoria: Option<String>,
    pub certeza: i16,
    pub porque: Option<String>,
    pub par_id: Option<Uuid>,
    pub lancamento_id: Option<Uuid>,
    pub fechado: bool,
}

/// O que a clínica já sabe.
#[derive(Default)]
pub struct Sabe {
    pub aprendidos: HashMap<String, String>,
    pub pacientes: Gente,
    pub equipe: Gente,
    pub convenios: Vec<String>,
    /// O nome da própria clínica, em palavras: dinheiro dela para ela só mudou de conta.
    pub clinica: Vec<String>,
    /// Contas que são fatura de cartão.
    pub faturas: HashSet<Uuid>,
}

/// Nomes achados pelo primeiro nome, para não comparar todos com todos.
#[derive(Default)]
pub struct Gente(HashMap<String, Vec<(Vec<String>, String)>>);

impl Gente {
    pub fn nova(nomes: impl IntoIterator<Item = String>) -> Self {
        let mut m: HashMap<_, Vec<_>> = HashMap::new();
        for nome in nomes {
            let v: Vec<String> =
                minusculo(&nome).split(' ').filter(|p| p.len() > 2).map(str::to_owned).collect();
            if v.len() > 1 {
                m.entry(v[0].clone()).or_default().push((v[1..].to_vec(), nome));
            }
        }
        Self(m)
    }
    /// O primeiro nome e mais um, inteiros, no texto do banco.
    fn acha(&self, palavras: &[&str]) -> Option<&str> {
        palavras.iter().enumerate().find_map(|(i, p)| {
            let depois = &palavras[i + 1..];
            self.0
                .get(*p)?
                .iter()
                .find(|(v, _)| v.iter().any(|x| depois.contains(&x.as_str())))
                .map(|(_, n)| n.as_str())
        })
    }
}

/// Como o dinheiro veio, pelo que o banco escreve. Só palavra comum: nome de empresa a pessoa ensina uma vez.
pub fn forma(baixo: &str) -> &'static str {
    let tem = |v: &[&str]| v.iter().any(|p| baixo.contains(p));
    if tem(&["pix"]) {
        "pix"
    } else if tem(&["cart", "maquin", "vendas"]) && tem(&["debito", "deb "]) {
        "debito"
    } else if tem(&["cartao", "cartoes", "maquin", "recebive", "antecipa"]) {
        "credito"
    } else if tem(&["boleto", "cobranca", "titulo"]) {
        "boleto"
    } else if tem(&["dinheiro", "especie", "saque", "caixa eletronico"]) {
        "dinheiro"
    } else {
        "transferencia"
    }
}

/// Palavra que o banco põe em volta e não diz de quem é.
const EM_VOLTA: &[&str] = &[
    "pix",
    "ted",
    "doc",
    "tef",
    "tev",
    "transf",
    "transferencia",
    "transfer",
    "recebido",
    "recebida",
    "recebimento",
    "receb",
    "rec",
    "enviado",
    "enviada",
    "envio",
    "env",
    "emitido",
    "emitida",
    "pagamento",
    "pagto",
    "pgto",
    "pag",
    "pago",
    "boleto",
    "cobranca",
    "titulo",
    "credito",
    "cred",
    "debito",
    "deb",
    "automatico",
    "aut",
    "autom",
    "qr",
    "code",
    "qrcode",
    "chave",
    "por",
    "de",
    "da",
    "do",
    "das",
    "dos",
    "para",
    "p",
    "em",
    "no",
    "na",
    "e",
    "a",
    "o",
    "ltda",
    "me",
    "sa",
    "s.a",
    "s.a.",
    "eireli",
    "epp",
    "mei",
    "favorecido",
    "favorec",
    "remetente",
    "rem",
    "des",
    "destino",
    "origem",
    "outra",
    "titularidade",
    "ref",
    "mes",
    "dia",
    "parcela",
    "parc",
    "conta",
    "corrente",
    "ag",
    "agencia",
    "cc",
    "compra",
    "elet",
    "eletronico",
    "online",
    "internet",
    "mobile",
    "instantaneo",
    "efetuado",
    "efetuada",
    "realizado",
    "realizada",
    "via",
    "app",
    "mensal",
    "banco",
];

/// Quem está do outro lado: a chave que junta as linhas iguais e o nome para mostrar.
pub fn quem(texto: &str, valor: i64) -> (String, String) {
    let sinal = if valor > 0 { '+' } else { '-' };
    let tokens: Vec<(String, &str)> = texto
        .split(|c: char| c.is_whitespace() || "/:_*|,()-".contains(c))
        .filter(|p| !p.is_empty())
        .map(|p| (minusculo(p).trim_matches('.').to_owned(), p))
        .collect();
    // Número, data e pedaço de código não dizem quem é.
    let nome = |p: &str| p.chars().count() > 1 && !p.chars().any(|c| c.is_ascii_digit());
    let limpos: Vec<&(String, &str)> = tokens.iter().filter(|(b, _)| nome(b)).collect();
    let bons: Vec<_> = limpos.iter().filter(|(b, _)| !EM_VOLTA.contains(&b.as_str())).copied().collect();
    let fica = if bons.is_empty() { limpos } else { bons };
    let chave = fica.iter().take(3).map(|t| t.0.as_str()).collect::<Vec<_>>().join(" ");
    if chave.is_empty() {
        let como = forma(&minusculo(texto));
        return (format!("{sinal}{como}"), "Sem descrição".into());
    }
    let mostra = fica.iter().take(5).map(|t| bonito(t.1)).collect::<Vec<_>>().join(" ");
    (corta(&format!("{sinal}{chave}"), 80), corta(&mostra, 80))
}

fn corta(t: &str, n: usize) -> String {
    t.chars().take(n).collect::<String>().trim_end().to_owned()
}

/// O banco grita. Aqui a palavra volta ao tamanho dela.
fn bonito(p: &str) -> String {
    let b = p.to_lowercase();
    let mut c = b.chars();
    match c.next() {
        Some(l) if b.chars().count() > 2 => l.to_uppercase().chain(c).collect(),
        _ => p.to_uppercase(),
    }
}

/// Pedaços de palavra que resolvem sozinhos. Cada um vale do começo de uma palavra.
const SAIU: &[(&str, &[&str])] = &[
    (
        ENTRE_CONTAS,
        &[
            "aplicacao",
            "aplic ",
            "poupanca",
            "investimento",
            "mesma titularidade",
            "entre contas",
            "conta propria",
            "resgate",
        ],
    ),
    (
        "retiradas",
        &["pro labore", "prolabore", "distribuicao de lucro", "distribuicao lucro", "retirada socio"],
    ),
    (
        "equipe",
        &[
            "folha",
            "salario",
            "adiantamento sal",
            "ferias",
            "decimo terceiro",
            "vale transporte",
            "vale refeicao",
            "vale alimentacao",
            "rescisao",
        ],
    ),
    (
        "impostos",
        &[
            "darf",
            "das simples",
            "simples nacional",
            "gps",
            "inss",
            "fgts",
            "issqn",
            "imposto",
            "tributo",
            "prefeitura",
            "receita federal",
            "sefaz",
            "irrf",
            "irpj",
            "csll",
            "pis ",
            "cofins",
            "iptu",
            "arrecadacao",
        ],
    ),
    ("aluguel", &["aluguel", "alugueis", "locacao", "imobiliaria", "condominio"]),
    (
        "contas_da_casa",
        &[
            "energia",
            "eletric",
            "luz ",
            "agua",
            "saneamento",
            "esgoto",
            "internet fibra",
            "banda larga",
            "telecom",
            "telefon",
            "fibra",
            "gas ",
        ],
    ),
    ("emprestimos", &["emprestimo", "financiamento", "consorcio", "capital de giro"]),
    (
        "tarifas",
        &[
            "tarifa",
            "tar ",
            "cesta",
            "pacote serv",
            "manutencao conta",
            "anuidade",
            "iof",
            "juros",
            "encargo",
        ],
    ),
    ("fatura", &["fatura", "pagamento cartao", "pagto cartao", "pgto cartao"]),
    (
        "material",
        &[
            "odonto",
            "dental",
            "hospitalar",
            "cirurgic",
            "farmac",
            "drogar",
            "medicament",
            "material",
            "suprimento",
            "papelaria",
            "laborator",
        ],
    ),
    ("sistemas", &["software", "sistema", "assinatura", "licenca", "hospedagem"]),
    ("marketing", &["marketing", "anuncio", "publicidade", "grafica", "trafego pago"]),
    (
        "servicos",
        &["contab", "contador", "advoc", "limpeza", "manutencao", "seguranca", "seguro", "seguradora"],
    ),
];
const ENTROU: &[(&str, &[&str])] = &[
    (ENTRE_CONTAS, &["resgate", "poupanca", "mesma titularidade", "entre contas", "conta propria"]),
    ("rendimentos", &["rendimento", "rend pago", "remuneracao"]),
    ("devolucoes", &["estorno", "devolucao", "reembolso"]),
    (CARTAO, &["cartao", "cartoes", "maquin", "recebive", "antecipa", "vendas credito", "vendas debito"]),
    ("convenios", &["convenio", "operadora", "plano de saude"]),
];

/// O pedaço, como começo de palavra, no texto já em minúscula.
fn comeca(baixo: &str, pedaco: &str) -> bool {
    let com = format!(" {baixo} ");
    com.contains(&format!(" {pedaco}"))
}

fn pela_palavra(baixo: &str, entrou: bool) -> Option<(&'static str, &'static str)> {
    let lista = if entrou { ENTROU } else { SAIU };
    lista.iter().find_map(|(c, v)| v.iter().find(|p| comeca(baixo, p)).map(|p| (*c, p.trim())))
}

fn diz(m: &mut Mov, categoria: &str, certeza: i16, porque: &str) {
    m.categoria = Some(categoria.to_owned());
    m.certeza = certeza;
    m.porque = Some(corta(porque, 200));
}

/// Explica o que está aberto e a pessoa ainda não disse. Olha todas as linhas juntas, porque o que se repete só se vê
/// de longe.
pub fn entende(movs: &mut [Mov], sabe: &Sabe, hoje: Date) {
    let livre = |m: &Mov| !m.fechado && m.certeza < DISSE;
    for m in movs.iter_mut().filter(|m| livre(m)) {
        (m.categoria, m.certeza, m.porque, m.par_id) = (None, 0, None, None);
    }
    entre_contas(movs, sabe);
    let repetem: HashMap<String, Repete> =
        repetidas(movs, hoje).into_iter().map(|r| (r.grupo.clone(), r)).collect();
    let maior = repetem
        .values()
        .filter(|r| r.igual && r.dia <= 15 && pela_palavra(&minusculo(&r.nome), false).is_none())
        .max_by_key(|r| r.valor)
        .map(|r| r.grupo.clone());
    for m in movs.iter_mut().filter(|m| livre(m) && m.certeza == 0) {
        let entrou = m.valor > 0;
        let baixo = minusculo(&m.texto);
        let palavras: Vec<&str> = baixo.split([' ', '.', '-']).filter(|p| !p.is_empty()).collect();
        if let Some(c) = sabe.aprendidos.get(&m.grupo) {
            let porque = format!("Você já disse o que é {}", m.quem);
            diz(m, &c.clone(), SEI, &porque);
        } else if sabe.clinica.len() > 1 && sabe.clinica.iter().all(|p| palavras.contains(&p.as_str())) {
            diz(m, ENTRE_CONTAS, SEI, "O nome da própria clínica está dos dois lados");
        } else if entrou
            && sabe.faturas.contains(&m.conta_id)
            && pela_palavra(&baixo, true).is_none_or(|p| p.0 == CARTAO)
        {
            diz(m, ENTRE_CONTAS, SEI, "É o pagamento da fatura deste cartão");
        } else if let Some((c, p)) = pela_palavra(&baixo, entrou) {
            // Os gastos do cartão já chegam um a um pela fatura: contar o pagamento dela seria contar duas vezes.
            let (c, certeza) =
                if c == "fatura" && !sabe.faturas.is_empty() { (ENTRE_CONTAS, PALPITE) } else { (c, SEI) };
            diz(m, c, certeza, &format!("O banco escreveu \"{p}\""));
        } else if entrou {
            do_que_entrou(m, sabe, &baixo, &palavras);
        } else if let Some(nome) = sabe.equipe.acha(&palavras) {
            let porque = format!("{nome} é da equipe");
            diz(m, "equipe", SEI, &porque);
        } else if let Some(r) = repetem.get(&m.grupo) {
            let quando = format!("todo dia {}", r.dia);
            if r.igual && maior.as_ref() == Some(&m.grupo) {
                diz(m, "aluguel", PALPITE, &format!("Mesmo valor {quando}"));
            } else if r.igual && r.valor <= 150_000 {
                diz(m, "sistemas", PALPITE, &format!("Mesmo valor {quando}"));
            } else if r.igual {
                diz(m, "equipe", PALPITE, &format!("Mesmo valor {quando}"));
            } else {
                diz(m, "servicos", PALPITE, &format!("Sai {quando}, com valor parecido"));
            }
        }
    }
}

fn do_que_entrou(m: &mut Mov, sabe: &Sabe, baixo: &str, palavras: &[&str]) {
    if let Some(c) = sabe.convenios.iter().find(|c| comeca(baixo, &format!("{} ", minusculo(c)))) {
        let porque = format!("{c} é um convênio da clínica");
        diz(m, "convenios", SEI, &porque);
    } else if let Some(nome) = sabe.pacientes.acha(palavras) {
        let porque = format!("{nome} está no cadastro");
        diz(m, "atendimentos", SEI, &porque);
    } else if ["saude", "cooperativa", "assistencia"].iter().any(|p| comeca(baixo, p)) {
        diz(m, "convenios", PALPITE, "O nome parece de convênio");
    } else if m.forma != "credito" && m.forma != "debito" {
        match sabe.aprendidos.get(GENTE) {
            Some(c) => diz(m, &c.clone(), SEI, "Você disse o que é o dinheiro de quem não está no cadastro"),
            None => diz(m, "atendimentos", PALPITE, "Veio de quem ainda não está no cadastro"),
        }
    }
}

/// O mesmo valor saiu de uma conta da clínica e entrou em outra, com até três dias no meio.
fn entre_contas(movs: &mut [Mov], sabe: &Sabe) {
    let mut entradas: HashMap<i64, Vec<usize>> = HashMap::new();
    for (i, m) in movs.iter().enumerate().filter(|(_, m)| m.valor > 0 && m.par_id.is_none()) {
        entradas.entry(m.valor).or_default().push(i);
    }
    let mut usada = HashSet::new();
    for i in 0..movs.len() {
        let s = &movs[i];
        if s.valor > 0 || s.par_id.is_some() || (s.fechado || s.certeza == DISSE) {
            continue;
        }
        let mut perto: Vec<usize> = entradas
            .get(&-s.valor)
            .into_iter()
            .flatten()
            .copied()
            .filter(|j| {
                let e = &movs[*j];
                !usada.contains(j)
                    && !e.fechado
                    && e.certeza < DISSE
                    && e.conta_id != s.conta_id
                    && (0..=3).contains(&(e.dia.0 - s.dia.0).whole_days())
                    && mesma_mao(s, e, sabe)
            })
            .collect();
        perto.sort_by_key(|j| (movs[*j].dia, movs[*j].id));
        let Some(j) = perto.first().copied() else { continue };
        usada.insert(j);
        let (saida, entrada) = (movs[i].id, movs[j].id);
        for (k, par) in [(i, entrada), (j, saida)] {
            diz(
                &mut movs[k],
                ENTRE_CONTAS,
                SEI,
                "O mesmo valor saiu de uma conta da clínica e entrou em outra",
            );
            movs[k].par_id = Some(par);
        }
    }
}

/// Uma consulta e um gasto podem ter o mesmo valor: só é transferência quando os dois lados não apontam para gente de
/// fora diferente.
fn mesma_mao(s: &Mov, e: &Mov, sabe: &Sabe) -> bool {
    if sabe.faturas.contains(&e.conta_id) {
        return true;
    }
    let (a, b) = (minusculo(&s.texto), minusculo(&e.texto));
    let da_clinica = |t: &str| {
        let v: Vec<&str> = t.split(' ').collect();
        !sabe.clinica.is_empty() && sabe.clinica.iter().all(|p| v.contains(&p.as_str()))
    };
    let propria = |t: &str| ["propria", "mesma titularidade", "entre contas"].iter().any(|p| t.contains(p));
    let sem_nome = |m: &Mov| {
        let g = &m.grupo[1..];
        g.is_empty() || g.split(' ').all(|p| EM_VOLTA.contains(&p)) || FORMAS_NUAS.contains(&g)
    };
    let anda = |t: &str| ["pix", "ted", "doc", "transf", "tev"].iter().any(|p| comeca(t, p));
    (da_clinica(&a) || da_clinica(&b) || propria(&a) || propria(&b))
        || (anda(&a) && anda(&b) && (s.grupo[1..] == e.grupo[1..] || sem_nome(s) && sem_nome(e)))
}
const FORMAS_NUAS: &[&str] = &["pix", "transferencia"];

/// Uma conta que volta todo mês.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repete {
    pub grupo: String,
    pub nome: String,
    pub categoria: Option<String>,
    pub dia: u8,
    pub valor: i64,
    /// O valor é sempre o mesmo.
    pub igual: bool,
    pub meses: usize,
    pub ultima: Date,
    pub proxima: Date,
}

pub fn repetidas(movs: &[Mov], hoje: Date) -> Vec<Repete> {
    let mut grupos: BTreeMap<&str, Vec<&Mov>> = BTreeMap::new();
    for m in movs.iter().filter(|m| m.valor < 0 && m.categoria.as_deref() != Some(ENTRE_CONTAS)) {
        grupos.entry(&m.grupo).or_default().push(m);
    }
    // Conta a partir do que o extrato alcança: quem trouxe só até o mês passado ainda tem as contas dele.
    let Some(alcanca) = movs.iter().map(|m| m.dia.0).max() else { return vec![] };
    let mut r: Vec<Repete> = grupos.into_iter().filter_map(|(g, v)| uma(g, v, alcanca, hoje)).collect();
    r.sort_by_key(|x| (std::cmp::Reverse(x.valor), x.grupo.clone()));
    r
}

fn uma(grupo: &str, mut v: Vec<&Mov>, alcanca: Date, hoje: Date) -> Option<Repete> {
    v.sort_by_key(|m| (m.dia, m.id));
    let meses: HashSet<_> = v.iter().map(|m| (m.dia.0.year(), m.dia.0.month())).collect();
    // Uma por mês, em três meses ou mais. Duas vezes pode ser acaso.
    if meses.len() < 3 || v.len() != meses.len() {
        return None;
    }
    let ultima = v.last()?.dia.0;
    // Parou há mais de um mês e meio: já não se repete.
    if (alcanca - ultima).whole_days() > 45 {
        return None;
    }
    let mut dias: Vec<u8> = v.iter().map(|m| m.dia.0.day()).collect();
    dias.sort_unstable();
    // Fim de semana empurra o vencimento. Mais que uma semana de diferença já é outra coisa.
    if dias[dias.len() - 1] - dias[0] > 7 {
        return None;
    }
    let dia = dias[dias.len() / 2];
    let valores: Vec<i64> = v.iter().map(|m| -m.valor).collect();
    let (menor, maior) = (valores.iter().min()?, valores.iter().max()?);
    if *maior > menor * 2 {
        return None;
    }
    let igual = menor == maior;
    let ultimos = &valores[valores.len().saturating_sub(3)..];
    let valor =
        if igual { *maior } else { ultimos.iter().sum::<i64>() / i64::try_from(ultimos.len()).ok()? };
    let depois = soma_meses(ultima.replace_day(1).ok()?, 1).max(hoje.replace_day(1).ok()?);
    let proxima = depois.replace_day(dia.min(depois.month().length(depois.year()))).ok()?;
    let da_vez = v.last()?;
    Some(Repete {
        grupo: grupo.to_owned(),
        nome: da_vez.quem.clone(),
        categoria: da_vez.categoria.clone(),
        dia,
        valor,
        igual,
        meses: meses.len(),
        ultima,
        proxima,
    })
}

/// Pedaços de tempo que nenhum arquivo cobriu, entre o primeiro e o último dia que se tem.
pub fn faltam(mut v: Vec<(Date, Date)>) -> Vec<(Date, Date)> {
    v.sort_unstable();
    let mut r = vec![];
    let mut ate: Option<Date> = None;
    for (a, b) in v {
        if let Some(u) = ate
            && a > u + Duration::DAY
        {
            r.push((u + Duration::DAY, a - Duration::DAY));
        }
        ate = Some(ate.map_or(b, |u| u.max(b)));
    }
    r
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;
    use crate::tipos::Dia;

    const HOJE: Date = date!(2026 - 12 - 21);

    fn mov(conta: u128, dia: Date, valor: i64, texto: &str) -> Mov {
        let (grupo, quem) = quem(texto, valor);
        Mov {
            id: Uuid::now_v7(),
            conta_id: Uuid::from_u128(conta),
            dia: Dia(dia),
            valor,
            texto: texto.into(),
            grupo,
            quem,
            forma: forma(&minusculo(texto)).into(),
            categoria: None,
            certeza: 0,
            porque: None,
            par_id: None,
            lancamento_id: None,
            fechado: false,
        }
    }
    fn ve(m: &Mov) -> (&str, i16) {
        (m.categoria.as_deref().unwrap_or("?"), m.certeza)
    }

    #[test]
    fn quem_esta_do_outro_lado() {
        for (t, v, g, q) in [
            ("PIX RECEBIDO NAIR COELHO", 1, "+nair coelho", "Nair Coelho"),
            ("PAGTO BOLETO IMOBILIÁRIA JARDIM", -1, "-imobiliaria jardim", "Imobiliária Jardim"),
            ("CONTA DE ENERGIA REF 11/2026", -1, "-energia", "Energia"),
            ("TARIFA PACOTE SERVICOS 12/26", -1, "-tarifa pacote servicos", "Tarifa Pacote Servicos"),
            ("PIX ENVIADO", -1, "-pix enviado", "Pix Enviado"),
            ("123", 1, "+transferencia", "Sem descrição"),
            ("Transferência recebida - Ana, Bia e Cia", 1, "+ana bia cia", "Ana Bia Cia"),
        ] {
            assert_eq!(quem(t, v), (g.to_owned(), q.to_owned()), "{t}");
        }
    }

    #[test]
    fn cada_linha_ganha_nome_e_porque() {
        let sabe = Sabe {
            pacientes: Gente::nova(["Nair Coelho".into(), "Otávio Lemos".into()]),
            equipe: Gente::nova(["Paula Reis".into()]),
            convenios: vec!["Cedro Saúde".into()],
            aprendidos: HashMap::from([("-padaria central".into(), "outros".into())]),
            ..Sabe::default()
        };
        let d = date!(2026 - 12 - 10);
        let mut v = [
            mov(1, d, 40_000, "PIX RECEBIDO NAIR DE SOUZA COELHO"),
            mov(1, d, 40_000, "PIX RECEBIDO JOANA PRATES"),
            mov(1, d, 90_000, "TED CEDRO SAUDE SA"),
            mov(1, d, 90_000, "TED OUTRA SAUDE SA"),
            mov(1, d, 98_000, "CREDITO VENDAS CARTAO"),
            mov(1, d, -300_000, "PIX ENVIADO PAULA REIS"),
            mov(1, d, -4_500, "COMPRA PADARIA CENTRAL"),
            mov(1, d, -31_000, "DEB AUT CIA ELETRICA"),
            mov(1, d, -99_000, "PIX ENVIADO FULANO QUALQUER"),
            mov(1, d, -50_000, "APLICACAO AUTOMATICA"),
        ];
        entende(&mut v, &sabe, HOJE);
        assert_eq!(
            v.iter().map(ve).collect::<Vec<_>>(),
            [
                ("atendimentos", 2),
                ("atendimentos", 1),
                ("convenios", 2),
                ("convenios", 1),
                ("cartao", 2),
                ("equipe", 2),
                ("outros", 2),
                ("contas_da_casa", 2),
                ("?", 0),
                ("transferencia", 2),
            ]
        );
        assert_eq!(v[0].porque.as_deref(), Some("Nair Coelho está no cadastro"));
        assert_eq!(v[7].porque.as_deref(), Some("O banco escreveu \"eletric\""));
    }

    #[test]
    fn o_que_a_pessoa_disse_nao_muda() {
        let mut v = [mov(1, HOJE, -31_000, "DEB AUT CIA ELETRICA")];
        (v[0].categoria, v[0].certeza) = (Some("outros".into()), DISSE);
        entende(&mut v, &Sabe::default(), HOJE);
        assert_eq!(ve(&v[0]), ("outros", 3));
    }

    #[test]
    fn mesmo_valor_todo_dia_cinco_parece_aluguel() {
        let mut v = vec![];
        for (m, e) in
            [(date!(2026 - 10 - 05), 0), (date!(2026 - 11 - 05), 1_100), (date!(2026 - 12 - 07), 2_300)]
        {
            v.push(mov(1, m, -450_000, "PAGTO JARDIM PARTICIPACOES"));
            v.push(mov(1, m, -29_990, "DEB AUT AGENDA FACIL"));
            v.push(mov(1, m, -(48_000 + e), "PAGTO FORNECEDOR VARIA"));
        }
        // Duas vezes no mesmo mês não é conta fixa.
        v.push(mov(1, date!(2026 - 12 - 06), -50_000, "PIX ENVIADO FULANO"));
        v.push(mov(1, date!(2026 - 12 - 07), -50_000, "PIX ENVIADO FULANO"));
        entende(&mut v, &Sabe::default(), HOJE);
        assert_eq!((ve(&v[0]), v[0].porque.as_deref()), (("aluguel", 1), Some("Mesmo valor todo dia 5")));
        assert_eq!(ve(&v[1]), ("sistemas", 1));
        assert_eq!(ve(&v[2]), ("servicos", 1));
        let r = repetidas(&v, HOJE);
        assert_eq!(r.len(), 3);
        assert_eq!(
            (r[0].dia, r[0].valor, r[0].igual, r[0].proxima),
            (5, 450_000, true, date!(2027 - 01 - 05))
        );
        assert_eq!((r[1].valor, r[1].igual), (49_133, false));
        v.push(mov(1, date!(2027 - 02 - 28), 100, "PIX RECEBIDO"));
        assert!(repetidas(&v, date!(2027 - 03 - 01)).is_empty(), "parou, já não se repete");
    }

    #[test]
    fn dinheiro_entre_contas_nao_e_gasto_nem_receita() {
        let d = date!(2026 - 12 - 10);
        let sabe = Sabe { faturas: HashSet::from([Uuid::from_u128(9)]), ..Sabe::default() };
        let mut v = [
            mov(1, d, -150_000, "PIX ENVIADO"),
            mov(2, date!(2026 - 12 - 11), 150_000, "PIX RECEBIDO"),
            // Mesmo valor, gente diferente: é uma consulta e um gasto.
            mov(1, d, -40_000, "PIX ENVIADO JOAO PINTOR"),
            mov(2, d, 40_000, "PIX RECEBIDO NAIR COELHO"),
            mov(1, d, -89_990, "PAGTO FATURA"),
            mov(9, date!(2026 - 12 - 12), 89_990, "PAGAMENTO RECEBIDO"),
            // Na mesma conta não é transferência.
            mov(1, d, -7_000, "PIX ENVIADO"),
            mov(1, d, 7_000, "PIX RECEBIDO"),
        ];
        entende(&mut v, &sabe, HOJE);
        assert_eq!((ve(&v[0]), ve(&v[1])), (("transferencia", 2), ("transferencia", 2)));
        assert_eq!((v[0].par_id, v[1].par_id), (Some(v[1].id), Some(v[0].id)));
        assert_eq!((ve(&v[2]).0, ve(&v[3]).0), ("?", "atendimentos"));
        assert_eq!((ve(&v[4]).0, ve(&v[5]).0), ("transferencia", "transferencia"));
        assert!(v[6].par_id.is_none() && v[7].par_id.is_none());
    }

    #[test]
    fn o_pedaco_que_falta_aparece() {
        let d = |m, a, b| {
            (Date::from_calendar_date(2026, m, a).unwrap(), Date::from_calendar_date(2026, m, b).unwrap())
        };
        use time::Month::{November, October};
        assert_eq!(faltam(vec![d(October, 1, 31), d(November, 1, 30)]), vec![]);
        assert_eq!(
            faltam(vec![d(November, 10, 30), d(October, 1, 31), d(October, 5, 9)]),
            vec![d(November, 1, 9)]
        );
    }
}
