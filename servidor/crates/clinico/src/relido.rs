//! A evolução, lida de novo antes de encerrar e de assinar a receita dela. A tela já lê com uma lista curta; aqui estão
//! as marcas todas. Duas coisas podem ter ficado para trás: o remédio que o texto manda usar e não está em receita
//! nenhuma, e a alergia que o texto conta e a ficha não tem. A primeira só pergunta. A segunda segura a assinatura.
//! Nada daqui diz dose nem conduta. As listas de palavras pedem leitura de profissional.

use std::fmt::Write as _;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, areas,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::{
    avisos::{
        Alergia, Item, Uso, alergias_de, com_maiuscula, correndo, leva_de, mesma_alergia, nao_e_remedio,
        so_familia, usos_de,
    },
    catalogo::{self, Catalogo},
    dentro::{
        Pedaco, Sei, de, de_comida, e_dele, liga, manda_tomar, nome_em, parece_nome, pedacos, quase_nome,
        solto, tem_peso, tem_vez,
    },
    escrita::{self, Achada},
    estranha::estranha,
    jeito, leitura, marcas,
    texto::{aceita, palavras},
};

/// Remédio que o texto manda usar e que ficou sem receita.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Citado {
    pub nome: String,
    /// O pedaço do texto em que ele está.
    pub trecho: String,
}

/// Remédio que o texto manda usar e que não saiu em receita porque a pessoa tem alergia a ele. A Silvea propõe a linha;
/// quem escreve no prontuário é a pessoa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Trocado {
    pub nome: String,
    pub trecho: String,
    /// A linha que a pessoa aceita com um toque.
    pub linha: String,
}

/// Alergia que o texto conta e a ficha não tem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dita {
    pub nome: String,
    /// A frase inteira, sem acento nem ponto: a resposta "não é dela" vale enquanto a frase for esta.
    pub frase: String,
    /// A frase como a pessoa escreveu, cortada quando é longa.
    pub trecho: String,
}

/// Palavra de todo dia, ou nome de gente, que o registro também tem como marca. Aqui fica quieta.
#[rustfmt::skip]
pub(crate) const QUIETAS: &[&str] = &[
    "acaros", "adrenalina", "agatha", "aires", "alanina", "alcachofra", "aliviador", "altiva", "aluminio", "amato", "amonia",
    "amonio", "apice", "apraz", "artico", "associacoes", "astro", "bario", "benzol", "brisa", "caminho", "canfora",
    "caramelo", "celebra", "clorofila", "cobalto", "codex", "cogit", "colina", "complemento", "compress", "coques", "cromo",
    "depura", "dupla", "egide", "elixir", "enxofre", "essencia", "etanol", "eucalipto", "exubera", "fenol", "ferrara",
    "fluir", "fortificante", "glicerina", "glicose", "grana", "hipoderme", "impere", "infer", "ingrid", "instaura", "kelly",
    "laila", "leila", "levedura", "limiar", "lotar", "manganes", "mantus", "matiz", "maysa", "melhoral", "mentol", "minima",
    "multicor", "nesta", "nicotina", "nitrogenio", "nuance", "parcel", "pepsina", "perola", "prumo", "queratina", "refresh",
    "regressa", "reverso", "revia", "sacarina", "sanador", "selene", "sulfato", "suprema", "talco", "taurina", "telma",
    "tibial", "tirador", "tregua", "vaselina", "versa", "volver", "yasmin",
];
/// O corpo também tem: sozinho, é exame.
#[rustfmt::skip]
const DO_CORPO: &[&str] = &[
    "testosterona", "progesterona", "estradiol", "cortisol", "insulina", "ferritina", "tiroxina", "prolactina", "aldosterona",
    "dopamina", "serotonina", "melatonina", "albumina", "creatina", "litio", "digoxina",
];

/// Nome que se fala curto e que o registro só traz comprido ("Addera D3"), e produto de farmácia que não é registrado como
/// medicamento: lubrificante, pomada, curativo. Só diz que é nome de produto. Pede leitura de profissional.
#[rustfmt::skip]
const SO_NA_FALA: &[&str] = &[
    "addera", "anusol", "atroveran", "benoflex", "benzac", "calminex", "caltrate", "cicaplast", "combiron", "dalacin", "dersani",
    "epocler", "eparema", "hipoglos", "noripurum", "enterogermina", "floratil", "fluimucil", "gaviscon", "humulin", "hyabak", "imodium", "lacrigel",
    "lacrilube", "legifol", "maresis", "merthiolate", "miracalcio", "minancora", "mylanta", "nausilon", "novolin", "oscal",
    "pedialyte", "polvidine", "proctyl", "proctosan", "puran", "questran", "rinosoro", "salonpas", "salsep", "spiriva", "sundown",
    "tamarine", "tandrex", "vitergan", "xigduo",
];

/// O nome que começa em `n`, com o que só se fala.
fn nome(t: &Texto, n: usize, c: &Catalogo) -> Option<(usize, Sei)> {
    // "Óleo mineral" e "vitamina D" são nome; óleo e vitamina, sozinhos, são comida.
    let inteiro = || {
        let dois = de_comida(t.w(n)) && t.p.get(n + 1).is_some_and(|x| !x.corta);
        (dois && marcas::registrado(&format!("{} {}", t.w(n), t.w(n + 1)))).then_some((2, Sei::Sim))
    };
    inteiro()
        .or_else(|| nome_em(&t.p, n, c))
        .or_else(|| SO_NA_FALA.contains(&t.w(n)).then_some((1, Sei::Sim)))
        .filter(|_| !QUIETAS.contains(&t.w(n)))
}

/// O que a frase vem dizendo quando chega ao nome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fala {
    /// Nada: o nome está solto.
    Solta,
    /// "Inicio", "passo", "oriento".
    Manda,
    /// "Em uso de", "já tomou", "mantenho", "conversamos sobre".
    Relata,
    /// "Não usar", "suspendo", "nega", "evitar".
    Nega,
    /// "Solicito", "trouxe exames".
    Exame,
}

/// Doença que se escreve no começo da linha, com o remédio de uso ao lado.
#[rustfmt::skip]
const CRONICO: &[&str] = &[
    "has", "dm", "dlp", "dislipidemia", "hipertensao", "diabetes", "hipotireoidismo", "asma", "dpoc", "fa", "ic", "icc", "drc", "depressao",
    "epilepsia", "osteoporose",
];
/// Quem decide agora, na primeira pessoa ou no nome da decisão. Vale até depois de um relato.
#[rustfmt::skip]
const DECIDE: &[&str] = &[
    "prescrevo", "prescrevi", "prescrito", "prescrita", "prescrevemos", "receito", "receitei", "receitar", "renovo", "renovar",
    "renovei", "inicio", "iniciar", "iniciei", "iniciamos", "introduzo", "introduzir", "passo", "passar", "passei", "acrescento",
    "acrescentar", "associo", "associar", "associei", "adiciono", "adicionar", "faco", "oriento", "orientei", "indico", "indiquei",
    "recomendo", "sugiro", "conduta", "comecar", "comeco", "comecamos", "coloco", "deixo", "trato", "tratar", "opto", "optamos",
    "prescricao", "aplico", "reposicao", "libero", "aumento", "inicia", "curativo",
];
/// Ordem que só vale se nada antes dela, no mesmo pedaço, nega ou conta: "não usar", "pergunta se pode tomar".
#[rustfmt::skip]
const MANDA: &[&str] = &[
    "usar", "use", "tomar", "tome", "aplicar", "aplique", "pingar", "pingue", "fazer", "orientar", "orientado", "orientada", "indicado",
    "indicada", "passe", "prescrever", "tentar", "testar",
];
#[rustfmt::skip]
const CONTA: &[&str] = &[
    "usa", "usava", "usou", "usando", "usado", "usada", "uso", "toma", "tomava", "tomou", "tomando", "tomado", "vinha", "ja",
    "recebeu", "tentou", "fez", "tarv", "polifarmacia", "medicacao", "medicacoes", "medicamento", "medicamentos", "remedios", "muc",
    "segue", "seguir", "continua", "continuar", "mantem", "melhorou", "melhora", "piora", "piorou", "apesar", "devido", "interacao",
    "risco", "riscos", "efeito", "efeitos", "opcoes", "quer", "deseja", "pergunta", "perguntou", "sensivel", "resistente",
    "sensibilidade", "vacina", "vacinas", "vacinacao", "familiar", "familia", "trouxe", "trazia", "desde", "prefere", "anterior",
    "previo", "previa", "passado", "reforco", "esqueceu", "duvida", "duvidas", "indicou", "receitou", "prescreveu", "passou", "mostrou",
    "atualmente", "acompanhamento", "lista", "infiltracao",
];
const CONTA_COMECA: &[&str] = &[
    "mantenh",
    "mantid",
    "manter",
    "medicad",
    "automedic",
    "convers",
    "discut",
    "desmam",
    "historic",
    "antecedent",
];
pub(crate) const NEGA: &[&str] =
    &["nao", "nunca", "nem", "sem", "nega", "negou", "negam", "jamais", "parou", "parar", "proibido"];
#[rustfmt::skip]
const NEGA_COMECA: &[&str] = &[
    "suspen", "interromp", "cancel", "retir", "substitu", "troc", "contraindic", "evit", "recus", "alergi", "hipersens", "intoler",
    "anafila", "reacao", "reacoes",
];
#[rustfmt::skip]
const EXAME: &[&str] = &[
    "solicito", "solicitar", "solicitado", "solicitados", "solicitada", "peco", "pedir", "pedido", "dosar", "dosagem", "exame",
    "exames", "resultado", "resultados", "nivel", "niveis", "laboratorio", "laboratoriais", "urocultura", "cultura", "antibiograma",
];
/// Depois do nome: o remédio já era dela, ou deixou de ser.
#[rustfmt::skip]
const DEPOIS: &[&str] = &[
    "desde", "usado", "usada", "emprestado", "emprestada", "suspenso", "suspensa", "suspensos", "suspensas", "mantido", "mantida", "mantidos", "mantidas", "reiniciado", "reiniciada",
    "tolerado", "tolerada", "toma", "tomou", "tomava", "trouxe", "serico", "serica", "basal", "ng", "pg", "dl", "sem", "nao", "usou", "usava", "recente", "anterior",
];

pub(crate) fn comeca(w: &str, l: &[&str]) -> bool {
    l.iter().any(|i| w.starts_with(i))
}

pub(crate) fn numero(w: &str) -> bool {
    w.starts_with(|c: char| c.is_ascii_digit())
}

/// O texto em pedaços, com o que há entre eles.
const MAIOR_FRASE: usize = 200;
pub(crate) struct Texto<'a> {
    t: &'a str,
    pub(crate) p: Vec<Pedaco>,
}

impl<'a> Texto<'a> {
    pub(crate) fn novo(t: &'a str) -> Self {
        let mut p = pedacos(t);
        // Aqui a pergunta e a exclamação também acabam a frase.
        for n in 1..p.len() {
            // "Alergia a remédio? sim: dipirona": a resposta é da pergunta.
            let responde =
                matches!(p[n].limpo.as_str(), "sim" | "s" | "nao" | "n" | "nega" | "qual" | "quais");
            let fim = t[p[n - 1].fim..p[n].ini].contains(['?', '!']) && !responde;
            p[n].frase |= fim;
            p[n].corta |= fim;
        }
        // Texto sem ponto nenhum: ninguém diz uma coisa só em tantas palavras.
        let mut desde = 0;
        for (n, x) in p.iter_mut().enumerate() {
            if x.frase || n - desde >= MAIOR_FRASE {
                (x.frase, x.corta, desde) = (true, true, n);
            }
        }
        Self { t, p }
    }
    pub(crate) fn w(&self, n: usize) -> &str {
        self.p.get(n).map_or("", |p| &p.limpo)
    }
    /// O que está escrito antes do pedaço `n`, desde o anterior.
    fn antes(&self, n: usize) -> &'a str {
        let ini = n.checked_sub(1).map_or(0, |k| self.p[k].fim);
        let fim = self.p.get(n).map_or(self.t.len(), |p| p.ini);
        &self.t[ini..fim]
    }
    /// "#HAS - losartana 50": a linha de problema diz o que a pessoa já toma.
    fn problema(&self, n: usize) -> bool {
        self.antes(n).contains('#')
            || (self.p[n].frase
                && CRONICO.contains(&self.w(n))
                && self.t[self.p[n].fim..]
                    .trim_start_matches(char::is_numeric)
                    .trim_start()
                    .starts_with(['-', ':']))
    }
    fn comeco(&self, n: usize) -> usize {
        (0..=n).rev().find(|k| self.p[*k].frase).unwrap_or(0)
    }
    fn fim(&self, n: usize) -> usize {
        (n + 1..self.p.len()).find(|k| self.p[*k].frase).unwrap_or(self.p.len())
    }
    fn pergunta(&self, n: usize) -> bool {
        self.antes(self.fim(n)).contains('?')
    }
    /// A linha acaba em dois-pontos: o que ela diz vale para o que vem embaixo.
    fn cabeca(&self, n: usize) -> bool {
        n > 0
            && self.antes(n).split('\n').next().is_some_and(|l| l.trim_end().ends_with(':'))
            && self.antes(n).contains('\n')
    }
    fn escrito(&self, ini: usize, fim: usize) -> String {
        self.t[self.p[ini].ini..self.p[fim - 1].fim].to_owned()
    }
    fn frase(&self, n: usize) -> String {
        self.p[self.comeco(n)..self.fim(n)].iter().map(|p| p.limpo.as_str()).collect::<Vec<_>>().join(" ")
    }
    /// A frase em que `n` está, com as letras dela. Longa, só as palavras em volta.
    fn dita(&self, n: usize) -> String {
        let (a, b) = (self.comeco(n), self.fim(n));
        if b - a <= 24 {
            return self.escrito(a, b);
        }
        let (i, f) = (n.saturating_sub(12).max(a), (n + 12).min(b));
        format!(
            "{}{}{}",
            if i > a { "... " } else { "" },
            self.escrito(i, f),
            if f < b { " ..." } else { "" }
        )
    }
    /// A frase inteira quando é curta. Senão, do nome até a próxima vírgula.
    fn trecho(&self, ini: usize, fim: usize) -> String {
        let (a, b) = (self.comeco(ini), self.fim(ini));
        let inteira = self.escrito(a, b);
        if inteira.chars().count() <= 70 {
            return inteira;
        }
        let pedaco = (fim..b).find(|k| self.p[*k].corta).unwrap_or(b);
        self.escrito(ini, pedaco.min(fim + 6))
    }
}

/// O que o pedaço `n` muda no que a frase vem dizendo.
fn muda(t: &Texto, n: usize, ini: usize, agora: Fala) -> Fala {
    let w = t.w(n);
    let perto = |l: &[&str]| (n.saturating_sub(3).max(ini)..n).any(|k| l.contains(&t.w(k)));
    let negado =
        (n.saturating_sub(2).max(ini)..n).any(|k| NEGA.contains(&t.w(k)) || t.w(k).starts_with("evit"));
    // "Trocar omeprazol por pantoprazol": o segundo é o que fica.
    // "P:" e "CD:" abrem a conduta.
    if matches!(w, "p" | "cd" | "cda") && t.antes(n + 1).contains(':') {
        return Fala::Manda;
    }
    if matches!(w, "por" | "pelo" | "pela")
        && agora == Fala::Nega
        && (n.saturating_sub(6).max(ini)..n)
            .any(|k| comeca(t.w(k), &["troc", "substitu"]) && !t.w(k).ends_with("ou"))
    {
        return Fala::Manda;
    }
    if w == "uso" {
        let via =
            ["oral", "interno", "externo", "topico", "ocular", "nasal", "inalatorio"].contains(&t.w(n + 1));
        return match agora {
            _ if via => Fala::Manda,
            Fala::Manda | Fala::Nega if perto(&["fazer", "nega", "nao", "sem"]) => agora,
            _ => Fala::Relata,
        };
    }
    // "Desde o início do enalapril": é quando, e não decisão.
    if DECIDE.contains(&w) && !negado && !perto(&["desde", "apos", "ha", "ao", "antes"]) {
        return Fala::Manda;
    }
    if MANDA.contains(&w) && matches!(agora, Fala::Solta | Fala::Exame | Fala::Manda) {
        return Fala::Manda;
    }
    if NEGA.contains(&w) || comeca(w, NEGA_COMECA) {
        return Fala::Nega;
    }
    if CONTA.contains(&w) || comeca(w, CONTA_COMECA) || (w == "tratamento" && n > ini && t.w(n - 1) == "em") {
        return Fala::Relata;
    }
    if EXAME.contains(&w) {
        return Fala::Exame;
    }
    // "O remédio do pai, donepezila". Já decidido, "oriento a mãe a dar" continua decisão.
    if agora == Fala::Solta && PARENTE.contains(&w) { Fala::Relata } else { agora }
}

/// Depois do nome, na mesma frase, está dito que ele já era dela, que foi suspenso ou que é resultado?
fn ja_era(t: &Texto, fim: usize) -> bool {
    let acaba = t.fim(fim - 1);
    // "Se não parar de vomitar" é em que caso, e não recusa.
    let caso = matches!(t.w(fim), "se" | "so" | "quando");
    let logo = (fim..acaba).take(6).take_while(|k| !t.p[*k].corta).any(|k| {
        DEPOIS.contains(&t.w(k))
            || (t.w(k) == "ha" && (numero(t.w(k + 1)) || t.w(k + 1).len() > 2))
            || t.w(k) == "ja"
    });
    let adiante = (fim..acaba).any(|k| {
        let w = t.w(k);
        comeca(w, &["suspensa", "suspenso", "mantid", "administrad", "iniciad", "conduzid", "receitad"])
            || (w == "em" && t.w(k + 1) == "uso" && k + 2 <= acaba && t.w(k + 2) != "de")
    });
    (logo && !caso) || adiante
}

/// Quanto, de quanto em quanto tempo, que hora ou em que caso: quem escreve assim manda usar.
pub(crate) fn com_ordem(t: &Texto, fim: usize) -> bool {
    let p = &t.p[fim..t.fim(fim - 1)];
    let quando = ["noite", "manha", "tarde", "deitar", "dormir", "jejum"];
    let p = if tem_peso(p) { &p[2..] } else { p };
    // "Na ferida 3 vezes ao dia": o lugar vem antes do quanto.
    let lugar = p.first().is_some_and(|x| matches!(x.limpo.as_str(), "na" | "no" | "nas" | "nos"));
    let p = match p.iter().take(4).position(|x| numero(&x.limpo)) {
        Some(k) if lugar && !p[..=k].iter().any(|x| x.corta) => &p[k..],
        _ => p,
    };
    let w = |k: usize| p.get(k).map_or("", |x| x.limpo.as_str());
    tem_vez(p)
        || matches!(w(0), "sn" | "du" | "diario" | "diaria" | "semanal" | "mensal")
        || (matches!(w(0), "por" | "ao" | "a" | "em") && matches!(w(1), "dia" | "cada" | "camada" | "dose"))
        || (w(0) == "por"
            && p.iter().take(4).any(|x| matches!(x.limpo.as_str(), "dias" | "semanas" | "meses")))
        || (w(0) == "dose" && w(1) == "unica")
        || (w(0) == "so" && w(1) == "se")
        || (matches!(w(0), "antes" | "depois") && de(w(1)))
        // "1 h antes da viagem", "fina camada", "para todos".
        || (numero(w(0)) && matches!(w(1), "h" | "hora" | "horas" | "min") && matches!(w(2), "antes" | "depois"))
        || (w(0) == "fina" && w(1) == "camada")
        || (w(0) == "para" && matches!(w(1), "todos" | "toda" | "os" | "casa"))
        || (w(0) == "se" && !p[0].corta)
        || w(0) == "quando"
        || (matches!(w(0), "a" | "de" | "pela" | "ao" | "em" | "antes" | "depois")
            && (1..3).any(|k| quando.contains(&w(k))))
}

/// A frase é só nome e tamanho: "Dipirona 1 g, lacrifilm."
fn so_nomes(t: &Texto, n: usize, c: &Catalogo) -> bool {
    let (mut k, fim) = (t.comeco(n), t.fim(n));
    while k < fim {
        k += match nome(t, k, c) {
            Some((q, _)) => q,
            None if numero(t.w(k)) || liga(t.w(k)) || matches!(t.w(k), "mg" | "g" | "mcg" | "ui") => 1,
            None => return false,
        };
    }
    true
}

/// Tudo o que o texto manda usar, na ordem, sem olhar o que já tem receita.
fn manda_usar(t: &Texto, c: &Catalogo) -> Vec<(usize, usize)> {
    let mut achados = vec![];
    let (mut fala, mut cabeca, mut desde, mut ini) = (Fala::Solta, Fala::Solta, 0, 0);
    let mut n = 0;
    while n < t.p.len() {
        if t.p[n].frase {
            if t.cabeca(n) {
                cabeca = fala;
            } else if t.antes(n).matches('\n').count() > 1 {
                cabeca = Fala::Solta;
            }
            (fala, ini, desde) = (if t.problema(n) { Fala::Relata } else { cabeca }, n, n);
        }
        let Some(k) = nome(t, n, c).map(|(k, _)| k).or_else(|| quase_nome(&t.p, n).then_some(1)) else {
            let nova = muda(t, n, ini, fala);
            if nova != fala {
                (fala, desde) = (nova, n);
            }
            n += 1;
            continue;
        };
        let (de_ca, fim) = (n, n + k);
        n = fim;
        let depois = &t.p[fim..t.fim(de_ca)];
        let ordem = com_ordem(t, fim);
        // "Não melhorou, dipirona se dor": a vírgula e a ordem encerram o que se negava.
        let outra = (desde + 1..=de_ca).any(|x| t.p[x].corta);
        let vale = match fala {
            // "Aplicar o que trouxe de casa": já é dela.
            Fala::Manda => {
                !(t.w(fim) == "que" && matches!(t.w(fim + 1), "trouxe" | "ja" | "usa" | "toma" | "tem"))
            }
            // A força escrita já diz que é remédio de tomar, com ou sem verbo.
            Fala::Solta => {
                (ordem || tem_peso(depois) || solto(depois) || so_nomes(t, de_ca, c)) && !ja_era(t, fim)
            }
            Fala::Nega => outra && ordem && !ja_era(t, fim),
            Fala::Exame => ordem || manda_tomar(depois),
            Fala::Relata => false,
        };
        let do_corpo =
            DO_CORPO.contains(&t.w(de_ca)) && k == 1 && !ordem && !(fala == Fala::Manda && tem_peso(depois));
        // "Alendronato de sódio 70 mg": o sal é do nome de antes.
        let do_sal = de_ca > 1 && t.w(de_ca - 1) == "de" && nome(t, de_ca - 2, c).is_some();
        let comida = k == 1 && de_comida(t.w(de_ca)) && (do_sal || !(tem_peso(depois) && ordem));
        // Resultado de exame: "creatinina 0,9 mg/dL", "18 ng".
        let medida = ["ng", "pg", "dl", "u", "meq", "mmol"];
        let resultado = depois.iter().take(4).any(|x| medida.contains(&x.limpo.as_str()))
            || (de_comida(t.w(de_ca))
                && depois.first().is_some_and(|x| numero(&x.limpo))
                && !tem_peso(depois)
                && !ordem);
        if vale && !do_corpo && !comida && !resultado && !t.pergunta(de_ca) {
            achados.push((de_ca, fim));
        }
    }
    achados
}

/// Os remédios que o texto manda usar e que não estão em `tem`.
fn citados(t: &Texto, tem: &[&Item], c: &Catalogo) -> Vec<Citado> {
    let l = manda_usar(t, c);
    if l.is_empty() {
        return vec![];
    }
    let mut dela: std::collections::BTreeSet<String> = tem.iter().flat_map(|i| leva_de(i, c)).collect();
    l.into_iter()
        .filter_map(|(ini, fim)| {
            let nome = t.escrito(ini, fim);
            let leva = leva_de(&Item { nome: nome.clone(), ..Item::default() }, c);
            if e_dele(&leva, &dela) {
                return None;
            }
            dela.extend(leva);
            Some(Citado { nome: com_maiuscula(&nome), trecho: t.trecho(ini, fim) })
        })
        .collect()
}

/* ---------- a alergia escrita ---------- */

/// Depois de "alergia a", o que não é nome de coisa nenhuma.
#[rustfmt::skip]
const SEM_NOME: &[&str] = &[
    "confirmar", "esclarecer", "investigar", "nega", "negou", "negativa", "negativo", "nao", "nenhum", "nenhuma", "sem", "nada",
    "medicamento", "medicamentos", "medicamentosa", "medicacao", "medicacoes", "remedio", "remedios", "alimento", "alimentos",
    "alimentar", "alimentares", "desconhece", "desconhecida", "desconhecidas", "conhecida", "conhecidas", "ausente", "ausentes",
    "ninguem", "sim", "nkda", "nka", "ver", "vide", "conforme", "qualquer", "algum", "alguma", "algo", "outro", "outra", "outros", "outras", "isso", "ela", "ele", "respiratoria",
];
/// Onde o nome acaba: o que vem depois conta a história.
#[rustfmt::skip]
const ACABA: &[&str] = &[
    "desde", "quando", "com", "na", "no", "nas", "nos", "em", "que", "ja", "nao", "por", "pela", "pelo", "grave", "leve", "severa",
    "moderada", "importante", "conhecida", "confirmada", "refere", "relata", "hoje", "segundo", "conforme", "usa", "toma", "teve",
    "para", "se", "ha", "aos",
];
#[rustfmt::skip]
pub(crate) const PARENTE: &[&str] = &[
    "mae", "pai", "pais", "irmao", "irma", "irmaos", "irmas", "avo", "avos", "filho", "filha", "filhos", "tio", "tia", "primo", "prima",
    "marido", "esposa", "esposo", "familia", "familiar", "familiares", "parente", "parentes",
];

/// "Alergia grave a", "alergia conhecida a": a palavra do meio não muda o que se diz.
const DO_MEIO: &[&str] = &[
    "grave",
    "leve",
    "seria",
    "importante",
    "conhecida",
    "conhecidas",
    "confirmada",
    "documentada",
    "previa",
    "medicamentosa",
    "antiga",
];
/// "Rinite alérgica": o nome é da doença.
pub(crate) const DOENCA: &[&str] = &[
    "rinite",
    "conjuntivite",
    "dermatite",
    "asma",
    "tosse",
    "bronquite",
    "sinusite",
    "rinossinusite",
    "urticaria",
];

/// "Sinais de alergia", "se alergia": ainda não aconteceu.
pub(crate) fn hipotese(t: &Texto, n: usize) -> bool {
    (n.saturating_sub(3).max(t.comeco(n))..n).any(|k| {
        // "Ficou se coçando": este "se" não é condição.
        let dela = t.w(k) == "se" && k > 0 && comeca(t.w(k - 1), &["fic", "est", "nao"]);
        matches!(t.w(k), "sinais" | "sinal" | "risco" | "teste" | "se" | "caso" | "houver") && !dela
    })
}
/// Está no ar e na casa: não muda receita nenhuma, e não segura assinatura.
#[rustfmt::skip]
const AMBIENTE: &[&str] = &[
    "poeira", "poeiras", "acaro", "acaros", "mofo", "polen", "pelo", "pelos", "gato", "gatos", "cachorro", "niquel", "perfume",
];

/// A alergia que começa em `n` é de outra pessoa, ou ainda se investiga? "Mãe refere alergia" é de quem está na consulta.
pub(crate) fn nao_e_dela(t: &Texto, n: usize) -> bool {
    let ini = t.comeco(n);
    let corte = (ini..=n).rev().find(|k| t.p[*k].corta || matches!(t.w(*k), "mas" | "porem")).unwrap_or(ini);
    let antes: Vec<&str> = (corte..n).map(|k| t.w(k)).collect();
    if antes.iter().any(|w| {
        NEGA.contains(w) || comeca(w, &["desconhec", "investig", "pesquis", "descart"]) || *w == "teste"
    }) {
        return true;
    }
    // "Alergia na família: dipirona".
    if matches!(t.w(n + 1), "na" | "da" | "do" | "no" | "de") && PARENTE.contains(&t.w(n + 2)) {
        return true;
    }
    // "Filha alérgica", numa consulta de criança, pode ser quem está ali: pergunta.
    let fala = ["refere", "relata", "informa", "diz", "conta", "contou", "traz", "trouxe", "lembra", "acha"];
    antes
        .iter()
        .rposition(|w| PARENTE.contains(w) && !w.starts_with("filh"))
        .is_some_and(|k| antes.len() - k <= 4 && !antes[k..].iter().any(|w| fala.contains(w)))
}

/// Depois do nome, a própria frase desfaz: "alergia a penicilina: nega", "alergia a dipirona na família".
pub(crate) fn desfaz(t: &Texto, fim: usize) -> bool {
    let acaba = t.fim(fim - 1);
    let w = t.w(fim);
    // "Dipirona jamais", "penicilina nem pensar": é do remédio que se fala.
    let dele = w == "jamais" || (w == "nem" && t.w(fim + 1) == "pensar");
    if fim < acaba && !dele && (NEGA.contains(&w) || comeca(w, &["descart", "negativ", "ausent", "afastad"]))
    {
        return true;
    }
    (fim..acaba).any(|k| t.antes(k).contains(':') && NEGA.contains(&t.w(k)))
        || (fim..acaba)
            .take(3)
            .any(|k| PARENTE.contains(&t.w(k)) && matches!(t.w(k - 1), "na" | "da" | "do" | "no"))
        || (fim..acaba).any(|k| t.antes(k).contains('?') && NEGA.contains(&t.w(k)))
        // "Achava que era alérgico a dipirona, mas tomou e não teve nada".
        || ((t.comeco(fim - 1)..fim).any(|k| comeca(t.w(k), &["achav", "pensav", "acreditav"]))
            && (fim..acaba).any(|k| NEGA.contains(&t.w(k)) && comeca(t.w(k + 1), &["teve", "deu", "senti", "acontec"])))
}

/// As alergias que o texto diz que a pessoa tem.
fn alergias(t: &Texto, c: &Catalogo) -> Vec<Dita> {
    let sabe = |n: usize| {
        nome(t, n, c).map(|(k, _)| k).or_else(|| {
            // "Contraste iodado", "picada de inseto": a coisa inteira.
            let coisa = |w: &str| !SEM_NOME.contains(&w) && nao_e_remedio(w);
            let segue = |k: usize| k < t.fim(n) && !t.p[k].corta && coisa(t.w(k));
            let mut quantos = usize::from(coisa(t.w(n)));
            while (1..4).contains(&quantos) {
                quantos += match n + quantos {
                    k if segue(k) => 1,
                    k if de(t.w(k)) && segue(k + 1) => 2,
                    _ => break,
                };
            }
            (quantos > 0)
                .then_some(quantos)
                .or_else(|| (so_familia(singular(t.w(n))) || nome_de_grupo(t, n)).then_some(1))
        })
    };
    let mut v: Vec<Dita> = vec![];
    let mut n = 0;
    while n < t.p.len() {
        let w = t.w(n);
        let choque = w.starts_with("anafila");
        let gatilho = choque
            || comeca(w, &["alergi", "hipersens"])
            || w.starts_with("reacao")
            || w.starts_with("reacoes");
        if !gatilho || nao_e_dela(t, n) || hipotese(t, n) {
            n += 1;
            continue;
        }
        let onde = n;
        let mut k = n + 1;
        let solto = |k: usize| k < t.p.len() && !t.p[k].frase && !t.p[k].corta;
        if solto(k)
            && ((w.starts_with("reac") && t.w(k).starts_with("alergi"))
                || (DO_MEIO.contains(&t.w(k)) && t.w(k + 1) == "a"))
        {
            k += 1;
        }
        let dois = |k: usize| k < t.p.len() && t.antes(k).contains(':');
        // "Alergias:" sozinho na linha: a lista está embaixo.
        let embaixo = dois(k) && t.antes(k).contains('\n');
        // "Alérgico dipirona", de quem escreve com pressa.
        let direto = w.starts_with("alergi")
            && solto(k)
            && !DOENCA.contains(&t.w(onde.saturating_sub(1)))
            && nome(t, k, c).is_some();
        let liga_nome =
            direto || (solto(k) && matches!(t.w(k), "a" | "ao" | "aos" | "as" | "com" | "por")) || dois(k);
        n += 1;
        if !liga_nome {
            continue;
        }
        let primeiro = k;
        while k < t.p.len()
            && (de(t.w(k)) || matches!(t.w(k), "ao" | "aos" | "com" | "por"))
            && (k == primeiro || solto(k) || dois(k))
        {
            k += 1;
        }
        if k >= t.p.len()
            || (t.p[k].frase && !dois(k))
            || SEM_NOME.contains(&t.w(k))
            || t.w(k).len() < 3
            || numero(t.w(k))
        {
            continue;
        }
        // "Reação a picada" e "rinite alérgica com piora" não são alergia a nada: aí só vale nome de remédio.
        let fraco = choque
            || (w.starts_with("reac") && !t.w(onde + 1).starts_with("alergi"))
            || (onde + 1..k).any(|x| matches!(t.w(x), "com" | "por"));
        let quantos = match if fraco { nome(t, k, c).map(|(q, _)| q) } else { sabe(k) } {
            Some(q) => q,
            // Fora das listas, só quem disse "alergia a": o nome é uma palavra, ou duas.
            None if fraco => continue,
            None => {
                1 + usize::from(
                    solto(k + 1) && t.w(k + 1).len() > 3 && !ACABA.contains(&t.w(k + 1)) && !liga(t.w(k + 1)),
                )
            }
        };
        let mut lista = vec![(k, k + quantos)];
        // "Penicilina, dipirona e látex": os outros, só quando são nome conhecido.
        let mut fim = k + quantos;
        while fim < t.p.len() {
            let mut q = fim;
            while liga(t.w(q)) || (q > fim && (de(t.w(q)) || t.w(q) == "ao")) {
                q += 1;
            }
            let passa = q < t.p.len()
                && (q > fim || t.p[q].corta)
                && (!t.p[q].frase || (embaixo && t.antes(q).matches('\n').count() == 1));
            let Some(m) = passa.then(|| sabe(q)).flatten() else { break };
            lista.push((q, q + m));
            fim = q + m;
        }
        if !desfaz(t, fim) {
            for (a, b) in lista.into_iter().filter(|(a, _)| !AMBIENTE.contains(&t.w(*a))) {
                v.push(Dita { nome: com_maiuscula(&t.escrito(a, b)), frase: t.frase(a), trecho: t.dita(a) });
            }
        }
        n = fim;
    }
    v
}

fn singular(w: &str) -> &str {
    if w.len() > 4 { w.strip_suffix('s').unwrap_or(w) } else { w }
}

/// "Aines", "anti-inflamatório": o grupo escrito em mais de um pedaço, ou abreviado.
fn nome_de_grupo(t: &Texto, n: usize) -> bool {
    crate::avisos::e_familia(t.w(n)) || (t.w(n) == "anti" && t.w(n + 1).starts_with("inflamator"))
}

/* ---------- a reação contada ---------- */

/// Quem diz assim já diz que não pode. O nome perto segura, sem precisar de mais nada.
fn e_alergia(t: &Texto, n: usize) -> Option<usize> {
    let w = t.w(n);
    if comeca(w, &["alergist", "alergolog"]) {
        return None;
    }
    if comeca(
        w,
        &[
            "alergi",
            "hipersens",
            "anafila",
            "farmacoderm",
            "stevens",
            "glote",
            "angioedema",
            "intolera",
            "proib",
        ],
    ) || matches!(w, "ram" | "dress")
    {
        return Some(n + 1);
    }
    // "Tem alergia? dipirona."
    if n > 0
        && t.p[n].frase
        && t.antes(n).contains('?')
        && t.fim(n) - n <= 4
        && (t.comeco(n - 1)..n).any(|k| t.w(k).starts_with("alergi"))
    {
        return Some(n);
    }
    // "Não tem a dipirona, mas tem a ibuprofeno".
    if w == "mas" && t.w(n + 1) == "tem" && matches!(t.w(n + 2), "a" | "ao" | "as" | "aos") {
        return Some(n + 2);
    }
    // "Alergia: (x) sim. Qual: dipirona".
    if matches!(w, "qual" | "quais") && t.antes(n + 1).contains(':') {
        let antes = t.comeco(n).saturating_sub(1);
        return (t.comeco(antes)..=n).any(|k| t.w(k).starts_with("alergi")).then_some(n + 1);
    }
    // "O corpo não aceita AAS", "nunca mais pode tomar novalgina".
    if matches!(w, "corpo" | "organismo") && t.w(n + 1) == "nao" && comeca(t.w(n + 2), &["aceita", "tolera"])
    {
        return Some(n + 3);
    }
    if w == "nunca" && t.w(n + 1) == "mais" && comeca(t.w(n + 2), &["pode", "tom", "us"]) {
        return Some(n + 3 + usize::from(comeca(t.w(n + 3), &["tom", "us"])));
    }
    (w == "nao" && comeca(t.w(n + 1), &["tolera", "pode"]))
        .then(|| {
            let usar = t.w(n + 1).starts_with("pode")
                && comeca(t.w(n + 2), &["tomar", "usar", "receber", "fazer", "ingerir", "nem"]);
            n + 2 + usize::from(usar) + usize::from(t.w(n + 2) == "nem")
        })
        .filter(|f| t.w(n + 1).starts_with("tolera") || *f > n + 2 || t.w(n + 2) == "com")
}
/// O que também se sente por outro motivo: só segura ligado ao nome. Pede leitura de profissional.
fn e_sintoma(t: &Texto, n: usize) -> Option<usize> {
    let (w, x, y) = (t.w(n), t.w(n + 1), t.w(n + 2));
    #[rustfmt::skip]
    let um = comeca(w, &[
        "reacao", "reacoes", "rash", "urticari", "empol", "inch", "vermelh", "broncoesp", "coceira", "cocando", "cocou", "prurido",
        "bolinh", "brotoej", "calomb", "caroco", "pipoc", "empipoc", "grosseir", "vergao", "vergoes", "pintad", "deform", "descasc",
        "desmai", "exantem", "eritem", "pereba",
    ]) || matches!(w, "placas" | "placa" | "manchas" | "mancha" | "problema" | "problemas" | "coca" | "treco" | "apagou")
        || (w == "choque" && !comeca(x, &["septic", "eletric", "termic", "cardiog", "hipovol"]))
        || (matches!(w, "roxa" | "roxo") && n > 0 && t.w(n - 1).starts_with("fic"))
        || (matches!(w, "reagiu" | "reage" | "reagia") && x != "bem");
    let dois = (comeca(w, &["passou", "passa", "passo", "passei", "sentiu"]) && x == "mal")
        || (matches!(w, "garganta" | "glote") && x.starts_with("fech"))
        || (w == "quase" && (comeca(x, &["morr", "perd"]) || matches!(x, "foi" | "fui")))
        || (w == "edema" && comeca(x, &["labi", "palpebr", "fac", "glot", "periorb", "rost"]))
        || (matches!(w, "lesao" | "lesoes") && x.starts_with("cutane"))
        || (matches!(w, "faz" | "fez" | "fazia" | "fazem") && x == "mal")
        || (w == "troco" && x == "ruim")
        || (w == "sem" && x == "ar")
        || (w == "nem" && x == "pensar");
    let tres = (w == "falta" && x == "de" && y == "ar")
        || (comeca(w, &["passou", "passa", "sentiu"])
            && matches!(x, "muito" | "bem" | "super")
            && y == "mal")
        || (w.starts_with("fech") && x == "a" && matches!(y, "garganta" | "glote"))
        || (w == "lingua" && (x.starts_with("gross") || y.starts_with("gross")))
        || (w == "parar" && x == "no" && y == "hospital")
        || (w == "nao" && x.starts_with("consegu") && y == "respirar")
        || (w.starts_with("atac") && matches!(x, "a" | "minha") && matches!(y, "asma" | "bronquite"));
    let quatro = w == "nao" && x == "se" && matches!(y, "da" | "deu" | "dava") && t.w(n + 3) == "bem";
    let k = [quatro, tres, dois, um].iter().position(|x| *x)?;
    Some(n + 4 - k)
}
/// O que se sentiu já diz que foi o remédio: "dipirona faz mal", "penicilina nem pensar".
fn culpa(t: &Texto, n: usize) -> bool {
    matches!(t.w(n), "faz" | "fez" | "fazia" | "fazem" | "nem" | "quase")
        || comeca(t.w(n), &["atac", "fech"])
        || (t.w(n) == "nao" && t.w(n + 1) == "se")
}
/// Também acontece por doença ou por falta do remédio: só perto dele.
fn de_longe(t: &Texto, n: usize) -> bool {
    matches!(t.w(n), "parar" | "quase" | "apagou" | "choque") || t.w(n).starts_with("desmai")
}
/// Entre o que se sentiu e o nome: o remédio tratou, ou está sendo receitado, e não causou.
const TRATOU: &[&str] = &[
    "melhor",
    "alivi",
    "trat",
    "control",
    "cede",
    "cedeu",
    "resolv",
    "prescr",
    "receit",
    "inici",
    "associ",
    "libero",
    "oriento",
    "mantenh",
    "mantem",
    "manter",
    "segue",
    "suger",
    "sugiro",
    "indic",
    "passar",
    "alternativ",
];
const USA: &[&str] = &["usa", "uso", "usando", "toma", "tomando", "faz", "usar", "tomar", "tolera", "pode"];
/// O que tira um nome do "nega alergias".
const MENOS: &[&str] = &["exceto", "menos", "salvo", "fora", "excecao", "alem", "ser"];

/// A reação que o nome em `i..f` já causou, contada na frase `a..b`. O contrário da leitura de cima: aqui o nome perto de
/// palavra de alergia segura, e quieto só fica o que casa com a negação, com a família, com a doença ou com o tratamento.
fn causou(t: &Texto, (a, b): (usize, usize), (i, f): (usize, usize)) -> bool {
    let nao = |k: usize| (k.saturating_sub(2).max(a)..k).any(|x| NEGA.contains(&t.w(x)));
    let corta = |de: usize, ate: usize| (de..ate).any(|k| t.p[k].corta);
    let tem = |de: usize, ate: usize, l: &[&str]| (de..ate).any(|k| l.contains(&t.w(k)));
    let tratou = |de: usize, ate: usize| {
        let usa = corta(de, ate.min(b - 1) + 1);
        (de..ate).any(|k| (comeca(t.w(k), TRATOU) || (usa && USA.contains(&t.w(k)))) && !nao(k))
    };
    let depois = &t.p[f..b];
    let receitado = com_ordem(t, f) || tem_peso(depois);
    let mut g = a;
    while g < b {
        let (forte, fim) = match (e_alergia(t, g), e_sintoma(t, g)) {
            (Some(x), _) => (true, x),
            (_, Some(x)) => (false, x),
            _ => {
                g += 1;
                continue;
            }
        };
        let este = g;
        g = fim.max(este + 1);
        let corte =
            (a..=este).rev().find(|k| t.p[*k].corta || matches!(t.w(*k), "mas" | "porem")).unwrap_or(a);
        // "Sem dipirona por alergia": a negação é do remédio.
        let negou = (corte..este).any(|k| NEGA.contains(&t.w(k)) && !(k < i && i < este))
            || (fim < b && !(fim..i.max(fim)).is_empty() && NEGA.contains(&t.w(fim)))
            || (fim < b
                && matches!(
                    t.w(fim),
                    "nenhuma" | "nenhum" | "ausente" | "ausentes" | "negativo" | "negativa"
                ));
        if negou {
            // "Nega alergias, só à dipirona".
            let so = tem(fim.min(i), i, &["so", "apenas", "somente"]);
            if i >= fim && !tratou(fim, i) && (so || tem(fim, i, MENOS)) {
                return true;
            }
            continue;
        }
        // Da família, hipótese, ou o motivo de receitar.
        let motivo = (este.saturating_sub(3).max(a)..este).any(|k| matches!(t.w(k), "para" | "contra"));
        if motivo
            || hipotese(t, este)
            || (nao_e_dela(t, este) && !(a..este).any(|k| NEGA.contains(&t.w(k))))
            || desfaz(t, f)
        {
            continue;
        }
        let doenca = forte
            && este > a
            && (DOENCA.contains(&t.w(este - 1)) || matches!(t.w(este - 1), "crise" | "quadro"));
        if i >= fim {
            let perto = !corta(fim, i + 1);
            let liga_causa =
                tem(fim, i, &["com", "apos", "depois", "quando", "por", "ao", "a", "pelo", "pela"])
                    || (tem(fim, i, &["uso"]) && comeca(t.w(este), &["exantem", "eritem", "rash", "empol"]));
            let direto =
                i > fim && perto && tem(fim, fim + 1, &["a", "ao", "aos", "as", "por", "apos", "com"]);
            if tratou(fim, i) || (receitado && !direto) || (doenca && !(direto && t.w(fim) != "com")) {
                continue;
            }
            // Perna inchada é outra coisa: é efeito conhecido, e não alergia.
            let perna = (fim..i)
                .any(|k| comeca(t.w(k), &["perna", "tornoz", "membro"]) || matches!(t.w(k), "pe" | "pes"));
            let longe = if de_longe(t, este) { 4 } else { 7 };
            if forte || (liga_causa && i - fim <= longe && !perna) {
                return true;
            }
        } else if f <= este {
            let deu = tem(f, este, &["por", "devido", "pela", "porque", "pq"])
                || (f..este).any(|k| {
                    comeca(
                        t.w(k),
                        &[
                            "da", "deu", "dava", "dao", "caus", "provoc", "fez", "faz", "fic", "teve",
                            "desencad", "gera",
                        ],
                    )
                })
                || t.w(este).ends_with("ou")
                || culpa(t, este)
                || (i > a && matches!(t.w(i - 1), "com" | "tomou" | "usou"))
                || (i > a + 1 && t.w(i - 2) == "quando");
            // "Pediu dipirona, mas é alérgica à nimesulida": a alergia já tem o nome dela.
            let de_outro = matches!(t.w(fim), "a" | "ao" | "aos" | "as");
            if doenca || de_outro || tratou(f, este) || (receitado && !forte) {
                continue;
            }
            if forte || (deu && este - f <= 8) {
                return true;
            }
        }
    }
    false
}

/// As reações contadas com outras palavras, que a leitura de "alergia a" não pegou.
fn reacoes(t: &Texto, c: &Catalogo) -> Vec<Dita> {
    let mut v = vec![];
    // A mesma palavra volta muitas vezes, e procurar parente dela custa.
    let mut vistas: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    let mut a = 0;
    while a < t.p.len() {
        let b = t.fim(a);
        let conhecida = (a..b).any(|n| e_alergia(t, n).or_else(|| e_sintoma(t, n)).is_some());
        {
            let mut i = a;
            while i < b {
                let k = nome(t, i, c).map(|(k, _)| k).or_else(|| {
                    (so_familia(singular(t.w(i)))
                        || nome_de_grupo(t, i)
                        || (conhecida
                            && *vistas.entry(t.w(i).to_owned()).or_insert_with_key(|w| parece_nome(w))))
                    .then_some(1)
                });
                let Some(k) = k.filter(|_| !(de_comida(t.w(i)) || DO_CORPO.contains(&t.w(i)))) else {
                    i += 1;
                    continue;
                };
                let f = (i + k + usize::from(t.w(i) == "anti")).min(b);
                // Perto é até quarenta palavras: frase sem ponto nenhum não junta o começo com o fim.
                let perto = (a.max(i.saturating_sub(40)), b.min(f + 40));
                if (conhecida && causou(t, perto, (i, f))) || estranha(t, perto, (i, f)) {
                    v.push(Dita {
                        nome: com_maiuscula(&t.escrito(i, f)),
                        frase: t.frase(a),
                        trecho: t.dita(i),
                    });
                }
                i = f;
            }
        }
        a = b;
    }
    v
}

/* ---------- o que ficou para trás ---------- */

/// A resposta "não é dela", com o resumo da frase que a pessoa leu.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DeOutro {
    pub substancia: String,
    pub frase: String,
}

/// O que a releitura precisa saber além do texto.
pub struct Sabido<'a> {
    /// Os itens das receitas desta consulta, menos as canceladas.
    pub receitas: &'a [Item],
    pub usos: &'a [Uso],
    pub alergias: &'a [Alergia],
    pub de_outro: &'a [DeOutro],
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Relido {
    pub citados: Vec<Citado>,
    /// Os que ficaram sem receita porque a pessoa tem alergia a eles: aqui não se pergunta, se propõe a linha.
    pub trocados: Vec<Trocado>,
    pub alergias: Vec<Achada>,
    /// As que alguém já disse que não são desta pessoa, com as frases ainda iguais: nenhuma tela pergunta de novo.
    pub respondidas: Vec<String>,
}

/// Tudo o que o texto conta de alergia desta pessoa, com "alergia a" ou com outras palavras. Aceita repetir o nome em
/// frases diferentes: cada frase é uma prova.
pub(crate) fn ditas(t: &Texto, c: &Catalogo) -> Vec<Dita> {
    let mut ditas = alergias(t, c);
    let limpo = |d: &Dita| palavras(&d.nome).join(" ");
    let mut por_frase: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
    for d in &ditas {
        por_frase.entry(d.frase.clone()).or_default().push(limpo(d));
    }
    for m in reacoes(t, c) {
        let (n, ja) = (limpo(&m), por_frase.entry(m.frase.clone()).or_default());
        if !ja.iter().any(|d| d.contains(&n)) {
            ja.push(n);
            ditas.push(m);
        }
    }
    ditas
}

/// "Nega alergias", "alergias: nenhuma", "NKDA": o texto diz que não há nenhuma. "Nega alergia a dipirona" fala só dela.
pub(crate) fn nega_todas(t: &Texto) -> bool {
    (0..t.p.len()).any(|n| {
        let w = t.w(n);
        if matches!(w, "nkda" | "nka") {
            return true;
        }
        if !comeca(w, &["alergi"]) {
            return false;
        }
        let segue = n + 1 < t.p.len() && !t.p[n + 1].frase;
        let de_uma = segue && !t.p[n + 1].corta && matches!(t.w(n + 1), "a" | "ao" | "aos" | "as");
        let ini = (t.comeco(n)..=n).rev().find(|k| t.p[*k].corta).unwrap_or(n).max(n.saturating_sub(5));
        let antes = || (ini..n).any(|k| NEGA.contains(&t.w(k)));
        let parente = (ini..n).any(|k| PARENTE.contains(&t.w(k)));
        let fim = (n + 1..t.fim(n)).take(3).any(|k| {
            matches!(t.w(k), "nega" | "nao" | "nenhuma" | "nenhum" | "nada")
                || comeca(t.w(k), &["negativ", "ausent", "desconhec"])
        });
        !de_uma && !parente && (antes() || (fim && !(n + 1..t.fim(n)).any(|k| MENOS.contains(&t.w(k)))))
    })
}

#[must_use]
pub fn rele(texto: &str, s: &Sabido, c: &Catalogo) -> Relido {
    let t = Texto::novo(texto);
    let correm = correndo(s.usos);
    let tem: Vec<&Item> = s.receitas.iter().chain(correm.iter().map(|(i, _)| *i)).collect();
    let igual = |a: &str, b: &str| palavras(a) == palavras(b);
    let mut faltam: Vec<Achada> = vec![];
    for d in escrita::le(texto, false, c).achadas {
        let registrada = s.alergias.iter().any(|a| !a.informada && mesma_alergia(&d.nome, &a.substancia, c));
        let outro = s.de_outro.iter().any(|o| igual(&o.substancia, &d.nome) && o.frase == d.frase);
        if !registrada && !outro && !faltam.iter().any(|x| igual(&x.nome, &d.nome)) {
            faltam.push(d);
        }
    }
    let respondida = |q: &str| {
        let ditas: Vec<&str> =
            s.de_outro.iter().filter(|o| o.substancia == q).map(|o| o.frase.as_str()).collect();
        let frases = frases_de(&t, q);
        !frases.is_empty() && frases.iter().all(|f| ditas.contains(&resumo_da(f).as_str()))
    };
    let mut respondidas: Vec<String> = s.de_outro.iter().map(|o| o.substancia.clone()).collect();
    respondidas.sort_unstable();
    respondidas.dedup();
    respondidas.retain(|q| respondida(q));
    // O remédio escrito que não saiu por causa da alergia não vira pergunta: vira a linha que conta a troca.
    let tem_alergia = |nome: &str| {
        let na_ficha = s.alergias.iter().any(|a| mesma_alergia(nome, &a.substancia, c));
        na_ficha || faltam.iter().any(|d| mesma_alergia(nome, &d.nome, c))
    };
    let (trocados, citados): (Vec<Citado>, Vec<Citado>) =
        citados(&t, &tem, c).into_iter().partition(|x| tem_alergia(&x.nome));
    let trocados = trocados
        .into_iter()
        .map(|x| Trocado {
            linha: format!("{} não foi prescrito por causa da alergia.", x.nome),
            nome: x.nome,
            trecho: x.trecho,
        })
        .collect();
    Relido { citados, trocados, alergias: faltam, respondidas }
}

pub(crate) fn resumo_da(frase: &str) -> String {
    Sha256::digest(frase).iter().fold(String::with_capacity(64), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// O que o banco diz de uma evolução, para reler: o texto, os itens das receitas dela e as respostas já dadas.
#[derive(Debug, Default, Deserialize)]
pub struct Escrito {
    pub texto: String,
    pub itens: Vec<Item>,
    pub de_outro: Vec<DeOutro>,
}
/// `Escrito` do atendimento `t`. O segundo pedaço tira da conta a receita que já vem na mão.
macro_rules! escrito {
    ($fora:literal) => {
        concat!(
            "jsonb_build_object('texto', t.texto, \
                 'itens', (select coalesce(jsonb_agg(i), '[]') from receitas o, jsonb_array_elements(o.itens) i \
                     where o.atendimento_id = t.id and o.situacao <> 'cancelada' and not o.cuidado ",
            $fora,
            "), 'de_outro', (select coalesce(jsonb_agg(jsonb_build_object('substancia', d.substancia, 'frase', d.frase)), '[]') \
                     from alergias_de_outro d where d.atendimento_id = t.id and d.paciente_id = t.paciente_id))"
        )
    };
}
pub(crate) use escrito;

#[derive(sqlx::FromRow)]
struct NaTela {
    escrito: Jsonb<Escrito>,
    alergias: Option<Jsonb<Vec<Alergia>>>,
    usos: Option<Jsonb<Vec<Uso>>>,
}

/// O que ficou no texto e não foi para lugar nenhum: remédio sem receita e alergia fora da ficha.
pub async fn ve(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    let catalogo = catalogo::do_banco(&app, &s).await?;
    let leitura = leitura::comeca(&s, id).await;
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let l = sqlx::query_as::<_, NaTela>(concat!(
        "select ",
        escrito!(""),
        " as escrito, ",
        alergias_de!("t.paciente_id"),
        " as alergias, ",
        usos_de!("t.paciente_id"),
        " as usos, case when $3 then anota_leitura($4, t.paciente_id) end as anotou \
         from atendimentos t where t.id = $2 and (t.profissional_id = any($5)) is not true"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .bind(leitura.nova)
    .bind(s.usuario)
    .bind(outra.profissionais)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let receitas: Vec<(Uuid, String, Jsonb<Vec<Item>>)> = sqlx::query_as(
        "select id, situacao, itens from receitas where atendimento_id = $1 and situacao <> 'cancelada' and not cuidado \
         order by criada_em, id",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    leitura.fecha(tx).await?;
    // O item cuja frase mudou ou sumiu: a tela mostra o que a receita leva ao lado do que o texto diz agora.
    let soltos: Vec<Value> = receitas
        .iter()
        .flat_map(|(r, situacao, itens)| {
            jeito::soltos(itens, &l.escrito.texto)
                .into_iter()
                .map(move |n| json!({ "receita": r, "situacao": situacao, "item": n, "nome": itens[n].nome, "era": crate::papel::frase_de(&itens[n]) }))
        })
        .collect();
    let sabido = Sabido {
        receitas: &l.escrito.itens,
        usos: l.usos.as_ref().map_or(&[][..], |u| &u.0),
        alergias: l.alergias.as_ref().map_or(&[][..], |a| &a.0),
        de_outro: &l.escrito.de_outro,
    };
    let mut v = rele(&l.escrito.texto, &sabido, &catalogo).json();
    v["soltos"] = soltos.into();
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct NaoEDela {
    substancia: String,
}

/// "Não é da Nair": vale para as frases de agora que falam desta substância. Mudou a frase, a pergunta volta.
pub async fn nao_e_da_pessoa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<NaoEDela>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::EditarProntuario)?;
    let substancia = palavras(&aceita(e.substancia, 120)?).join(" ");
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let texto: String = sqlx::query_scalar(
        "select texto from atendimentos where id = $1 and (profissional_id = any($2)) is not true",
    )
    .bind(id)
    .bind(outra.profissionais)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    // A frase saiu do texto: não há o que guardar.
    let frases: Vec<String> = frases_com(&texto, &substancia).iter().map(|f| resumo_da(f)).collect();
    if frases.is_empty() {
        return Ok(StatusCode::NO_CONTENT);
    }
    let ids: Vec<Uuid> = frases.iter().map(|_| novo_id()).collect();
    sqlx::query(
        "with nova as ( \
             insert into alergias_de_outro (clinica_id, id, atendimento_id, paciente_id, substancia, frase, usuario_id) \
             select $1, f.id, t.id, t.paciente_id, $3, f.frase, $4 \
             from atendimentos t, unnest($5::uuid[], $6::text[]) f(id, frase) where t.id = $2 \
             on conflict do nothing returning id) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
         select $1, $7, $4, 'disse_de_outro', 'atendimento', $2 where exists (select from nova)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(substancia)
    .bind(s.usuario)
    .bind(ids)
    .bind(frases)
    .bind(novo_id())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// As frases do texto que falam desta substância, para guardar a resposta de quem leu.
#[must_use]
pub fn frases_com(texto: &str, substancia: &str) -> Vec<String> {
    frases_de(&Texto::novo(texto), substancia)
}
fn frases_de(t: &Texto, substancia: &str) -> Vec<String> {
    let s = palavras(substancia).join(" ");
    let mut v: Vec<String> = (0..t.p.len()).filter(|n| t.p[*n].frase).map(|n| t.frase(n)).collect();
    v.retain(|f| !s.is_empty() && format!(" {f} ").contains(&format!(" {s} ")));
    v.dedup();
    v
}

impl Relido {
    /// A alergia escrita segura a assinatura até ir para a ficha, ou até alguém dizer que não é desta pessoa.
    pub fn trava(&self, paciente: &str) -> Option<Erro> {
        let d = self.alergias.first()?;
        let nome = d.nome.as_str();
        Some(Erro::conflito(
            "alergia_no_texto",
            format!(
                "O texto da consulta diz alergia a {nome}, e a ficha não. Registre na ficha, ou diga na receita que não é de {paciente}."
            ),
        ))
    }
    pub fn json(&self) -> Value {
        json!({ "citados": self.citados, "trocados": self.trocados, "alergias": self.alergias.iter().map(|d| &d.nome).collect::<Vec<_>>(), "respondidas": self.respondidas })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    struct Caso {
        n: String,
        receitas: Vec<Item>,
        usos: Vec<Uso>,
        ficha: Vec<Alergia>,
        cita: Vec<String>,
        alergia: Vec<String>,
        texto: String,
    }

    fn casos(t: &str) -> Vec<Caso> {
        t.split("\n== ")
            .skip(1)
            .map(|b| {
                let (cabeca, mut corpo) = b.split_once('\n').unwrap();
                let (n, resto) = cabeca.split_once(' ').unwrap_or((cabeca, ""));
                let mut campos = vec![resto];
                if let Some((t, f)) = corpo.trim_end().rsplit_once("\nficha:") {
                    (corpo, campos) = (t, vec![resto, f]);
                }
                let ficha = campos.get(1).copied().unwrap_or("");
                let le = |q: &str| -> Vec<String> {
                    let marca = format!("{q}: ");
                    let Some((_, v)) = resto.split_once(&marca) else { return vec![] };
                    let fim = ["receita: ", "uso: ", "ficha: ", "cita: ", "alergia: "]
                        .iter()
                        .filter_map(|m| v.find(m))
                        .min();
                    v[..fim.unwrap_or(v.len())].split(',').map(|x| x.trim().to_owned()).collect()
                };
                let item = |nome: String| Item { nome, continuo: true, ..Item::default() };
                let alergia =
                    |substancia: String| Alergia { id: uuid::Uuid::nil(), substancia, informada: false };
                Caso {
                    n: n.into(),
                    receitas: le("receita").into_iter().map(item).collect(),
                    usos: vec![Uso {
                        id: uuid::Uuid::nil(),
                        de: None,
                        dia: "01/12".into(),
                        idade: 20.0,
                        itens: le("uso").into_iter().map(item).collect(),
                    }],
                    ficha: le("ficha")
                        .into_iter()
                        .chain(Some(ficha.trim().to_owned()).filter(|f| !f.is_empty()))
                        .map(alergia)
                        .collect(),
                    cita: le("cita"),
                    alergia: le("alergia"),
                    texto: corpo.into(),
                }
            })
            .collect()
    }

    /// Devolve o que sobrou e o que faltou, com o número da evolução.
    fn mede(t: &str) -> (usize, Vec<String>, Vec<String>) {
        let c = crate::avisos::testes::de_verdade();
        let (mut demais, mut faltou) = (vec![], vec![]);
        let l = casos(t);
        for x in &l {
            let r = rele(
                &x.texto,
                &Sabido { receitas: &x.receitas, usos: &x.usos, alergias: &x.ficha, de_outro: &[] },
                &c,
            );
            // Quem responde "não é dela" não ouve a mesma pergunta de novo, em nenhuma destas frases.
            let de_outro: Vec<DeOutro> = (r.alergias.iter())
                .flat_map(|d| {
                    frases_com(&x.texto, &d.nome).into_iter().map(|f| (d.nome.clone(), resumo_da(&f)))
                })
                .map(|(substancia, frase)| DeOutro { substancia, frase })
                .collect();
            let s = Sabido { receitas: &x.receitas, usos: &x.usos, alergias: &x.ficha, de_outro: &de_outro };
            assert_eq!(rele(&x.texto, &s, &c).alergias, [], "{}", x.n);
            let limpa = |v: &[String]| v.iter().map(|n| palavras(n).join(" ")).collect::<Vec<_>>();
            for (que, achou, espera) in [
                ("cita", r.citados.iter().map(|c| c.nome.clone()).collect::<Vec<_>>(), &x.cita),
                ("alergia", r.alergias.iter().map(|d| d.nome.clone()).collect(), &x.alergia),
            ] {
                let (achou, espera) = (limpa(&achou), limpa(espera));
                demais.extend(
                    achou.iter().filter(|a| !espera.contains(a)).map(|a| format!("{} {que} {a}", x.n)),
                );
                faltou.extend(
                    espera.iter().filter(|a| !achou.contains(a)).map(|a| format!("{} {que} {a}", x.n)),
                );
            }
        }
        (l.len(), demais, faltou)
    }

    /// Seis levas de evoluções, 228 ao todo, escritas antes de se medir nelas. Calar e perguntar à toa contam igual.
    #[test]
    fn a_releitura_nao_cala_nem_cansa() {
        let mut erros = vec![];
        for (qual, quantas, texto) in [
            ("primeira", 72, include_str!("../tests/evolucoes/primeira.txt")),
            ("segunda", 30, include_str!("../tests/evolucoes/segunda.txt")),
            ("terceira", 32, include_str!("../tests/evolucoes/terceira.txt")),
            ("quarta", 30, include_str!("../tests/evolucoes/quarta.txt")),
            ("quinta", 34, include_str!("../tests/evolucoes/quinta.txt")),
            ("sexta", 30, include_str!("../tests/evolucoes/sexta.txt")),
        ] {
            let (n, demais, faltou) = mede(texto);
            assert_eq!(n, quantas, "{qual}");
            erros.extend(demais.iter().map(|x| format!("{qual}, a mais: {x}")));
            erros.extend(faltou.iter().map(|x| format!("{qual}, faltou: {x}")));
        }
        assert!(erros.is_empty(), "{erros:#?}");
    }

    fn so(texto: &str) -> Relido {
        let c = crate::avisos::testes::de_verdade();
        rele(texto, &Sabido { receitas: &[], usos: &[], alergias: &[], de_outro: &[] }, &c)
    }
    fn nomes(texto: &str) -> (Vec<String>, Vec<String>) {
        let r = so(texto);
        (r.citados.into_iter().map(|x| x.nome).collect(), r.alergias.into_iter().map(|x| x.nome).collect())
    }

    /// Cada linha: se a frase conta uma alergia desta pessoa, e a frase.
    #[test]
    fn a_reacao_contada_segura_e_a_negada_nao() {
        let erros: Vec<&str> = concat!(
            include_str!("../tests/evolucoes/alergias.tsv"),
            include_str!("../tests/evolucoes/alergias_outras.tsv"),
            include_str!("../tests/evolucoes/alergias_revisao.tsv")
        )
        .lines()
        .filter(|l| {
            let mut c = l.split('\t');
            (c.next() == Some("sim")) == nomes(c.next().unwrap()).1.is_empty()
        })
        .collect();
        assert!(erros.is_empty(), "{erros:#?}");
    }

    #[test]
    fn a_marca_pouco_conhecida_em_minuscula_nao_some() {
        for (t, nome) in [
            ("vou passar lacrifilm", "Lacrifilm"),
            ("lacrilube à noite", "Lacrilube"),
            ("Oriento lacrifilm nos dois olhos", "Lacrifilm"),
            ("Não melhorou com dipirona, vou passar lacrifilm", "Lacrifilm"),
            ("Não usar AAS, paracetamol se febre", "Paracetamol"),
            ("Trocar losartana por valsartana", "Valsartana"),
            ("Dipirona.", "Dipirona"),
        ] {
            assert_eq!(nomes(t).0, [nome], "{t}");
        }
    }

    #[test]
    fn a_palavra_que_tambem_e_marca_fica_quieta() {
        for t in [
            "Oriento nesta fase pausa constante no turno da noite",
            "Oriento foco no visual e na dupla de treino",
            "Yasmin, à noite, dorme mal",
            "Café à noite atrapalha",
            "Indico água, mel e limão",
            "Dor frontal à noite",
        ] {
            assert_eq!(nomes(t).0, Vec::<String>::new(), "{t}");
        }
    }

    #[test]
    fn a_alergia_escrita_e_de_quem_esta_ali() {
        for (t, quais) in [
            ("alergia a dipirona", &["Dipirona"][..]),
            ("Alérgica à penicilina, dipirona e látex", &["Penicilina", "Dipirona", "Látex"]),
            ("ALERGIAS: SULFA", &["SULFA"]),
            ("Alergias:\npenicilina\ndipirona\n\nLosartana 50 mg", &["Penicilina", "Dipirona"]),
            ("Mãe refere alergia a amoxicilina", &["Amoxicilina"]),
            ("Reação alérgica ao Plasil", &["Plasil"]),
            ("Anafilaxia por dipirona em 2019", &["Dipirona"]),
            ("alergia a fulanol", &["Fulanol"]),
            // A pergunta sem resposta também se confere.
            ("Alergia a dipirona?", &["Dipirona"]),
            ("Nega tabagismo, alergia a dipirona", &["Dipirona"]),
            ("Traz a filha alérgica a penicilina", &["Penicilina"]),
        ] {
            assert_eq!(nomes(t).1, quais, "{t}");
        }
        for t in [
            "Nega alergia a dipirona, penicilina e látex",
            "Alergias: nega",
            "Alergia a penicilina: nega",
            "Alergia a dipirona? Não.",
            "Sem alergias",
            "Mãe alérgica a penicilina",
            "Pai com alergia a dipirona",
            "Alergia a AAS na família",
            "Rinite alérgica com piora à noite",
            "Teste de alergia a penicilina negativo",
            "Alergia a penicilina descartada pelo alergista",
        ] {
            assert_eq!(nomes(t).1, Vec::<String>::new(), "{t}");
        }
    }

    /// Mudou a frase, a resposta de antes não vale: agora ela pode estar falando de quem está ali.
    /// O remédio que o texto manda usar e que ficou fora da receita por causa da alergia não vira pergunta: vira a linha
    /// que conta a troca, para o prontuário não ficar dizendo o que não saiu.
    #[test]
    fn o_trocado_por_alergia_nao_vira_pergunta() {
        let c = crate::avisos::testes::de_verdade();
        let a = [Alergia { id: uuid::Uuid::nil(), substancia: "Amoxicilina".into(), informada: false }];
        let le = |t: &str, alergias: &[Alergia]| {
            rele(t, &Sabido { receitas: &[], usos: &[], alergias, de_outro: &[] }, &c)
        };
        let r = le("Amigdalite. Vou receitar amoxicilina 500 mg de 8/8h.", &a);
        assert_eq!(r.trocados.iter().map(|x| x.nome.as_str()).collect::<Vec<_>>(), ["Amoxicilina"], "{r:?}");
        assert_eq!(r.trocados[0].linha, "Amoxicilina não foi prescrito por causa da alergia.");
        assert!(r.citados.is_empty(), "a pergunta some: {r:?}");
        // Sem alergia nenhuma, continua sendo pergunta.
        let r = le("Amigdalite. Vou receitar amoxicilina 500 mg de 8/8h.", &[]);
        assert!(r.trocados.is_empty() && !r.citados.is_empty(), "{r:?}");
    }

    #[test]
    fn a_resposta_vale_enquanto_a_frase_e_a_mesma() {
        let c = crate::avisos::testes::de_verdade();
        let t = "Filho com alergia a penicilina. Exame normal.";
        let de_outro: Vec<DeOutro> = frases_com(t, "Penicilina")
            .into_iter()
            .map(|frase| DeOutro { substancia: "penicilina".into(), frase: resumo_da(&frase) })
            .collect();
        assert_eq!(de_outro.len(), 1);
        let faltam = |t: &str| {
            rele(t, &Sabido { receitas: &[], usos: &[], alergias: &[], de_outro: &de_outro }, &c)
                .alergias
                .len()
        };
        assert_eq!((faltam(t), faltam("Paciente com alergia a penicilina. Exame normal.")), (0, 1));
    }

    #[test]
    fn a_ficha_cobre_a_marca_e_a_familia_dela() {
        let c = crate::avisos::testes::de_verdade();
        let falta = |t: &str, ficha: &str| {
            let a = [Alergia { id: uuid::Uuid::nil(), substancia: ficha.into(), informada: false }];
            !rele(t, &Sabido { receitas: &[], usos: &[], alergias: &a, de_outro: &[] }, &c)
                .alergias
                .is_empty()
        };
        assert!(!falta("alergia a dipirona", "Novalgina") && !falta("alergia a amoxicilina", "Penicilina"));
        // A ficha sabe de um só, e o texto diz o grupo.
        assert!(falta("alergia a penicilina", "Amoxicilina"));
    }

    #[test]
    fn texto_estranho_nao_derruba() {
        for t in [
            "",
            ":",
            "alergia",
            "alergia a",
            "alergia:",
            "alergia:\n",
            "?",
            "ç̃ alergia a ç",
            "#",
            "dipirona",
            "se",
            "\n\n\n:",
            "alergia a e e e",
        ] {
            let _ = so(t);
        }
        // Cinquenta mil letras se leem num instante: a receita pede isto a cada abertura.
        let grande = "Oriento repouso, alergia a dipirona e losartana 50 mg à noite. ".repeat(800);
        let t = std::time::Instant::now();
        let _ = so(&grande);
        assert!(t.elapsed().as_secs() < 4, "{:?}", t.elapsed());
    }
}
