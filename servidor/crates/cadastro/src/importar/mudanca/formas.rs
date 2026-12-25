//! O que não é planilha vira planilha: JSON, XML, contatos (VCF), calendário (ICS) e a tabela em HTML que muito sistema
//! antigo salva com nome de Excel. Daqui para a frente tudo é linha e coluna, e uma regra só serve para todos.

use std::collections::{HashMap, HashSet};

use ::planilha::{Pedaco, atributo, percorre};
use nucleo::{Erro, Resposta};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor},
};
use serde_json::{Map, Value, value::RawValue};
use time::{Date, Duration, Month, PrimitiveDateTime, Weekday, macros::format_description};

use super::super::entende::limpo;

/// Lista dentro de lista dentro de lista. Mais fundo que isto não é cadastro.
const FUNDO: usize = 12;
/// Vezes que um compromisso repetido se abre: semanal por catorze anos.
const REPETE_MAX: usize = 750;

/// Uma folha não passa disto, como na planilha. Um registro com mil campos alargaria a linha de todos os outros.
const COLUNAS_MAX: usize = 500;
const LISTAS_MAX: usize = 300;
/// Tudo isto fica na memória até o fim do arquivo, e a máquina tem 4 GB para dois servidores e o banco: um calendário de
/// 60 bytes por compromisso se abre em 750 linhas cada.
const CELULAS_MAX: usize = 4_000_000;
const LETRAS_MAX: usize = 128 << 20;
const FONES_MAX: usize = 20;

fn cresce_demais() -> Erro {
    Erro::invalido("arquivo_grande", "O arquivo cresce demais quando se abre. Divida em partes.")
}

/// Cada campo do arquivo ocupa muito mais na memória do que no papel.
///
/// # Errors
/// `arquivo_grande` quando há campos demais para abrir de uma vez.
pub fn cabe(t: &str) -> Resposta<()> {
    // No XML, a etiqueta que fecha não é outro campo, e o atributo é.
    let n = if t.trim_start_matches('\u{feff}').trim_start().starts_with('<') {
        t.as_bytes().windows(2).filter(|b| b[0] == b'=' || b[0] == b'<' && b[1] != b'/').count()
    } else {
        t.bytes().filter(|b| matches!(b, b',' | b'{' | b'[')).count()
    };
    if n > CELULAS_MAX { Err(cresce_demais()) } else { Ok(()) }
}

pub fn torto(o_que: &str) -> Erro {
    Erro::invalido("arquivo_torto", format!("Não consegui ler este arquivo: {o_que}."))
}

/// Uma lista achada dentro do arquivo. As colunas podem crescer: um paciente tem um campo que o anterior não tinha.
#[derive(Default)]
pub struct Monte {
    pub nome: String,
    pub colunas: Vec<String>,
    onde: HashMap<String, usize>,
    pub linhas: Vec<Vec<String>>,
}

#[derive(Default)]
pub struct Montes(pub Vec<Monte>, Gasto);

/// O que as listas já ocupam, somadas.
#[derive(Default)]
struct Gasto {
    celulas: usize,
    letras: usize,
}

type Par = (String, String);

impl Monte {
    fn poe(&mut self, pares: Vec<Par>, g: &mut Gasto) -> Resposta<()> {
        let mut l = vec![String::new(); self.colunas.len()];
        g.letras += pares.iter().map(|p| p.1.len()).sum::<usize>();
        for (k, v) in pares {
            let i = *self.onde.entry(k.clone()).or_insert_with(|| {
                self.colunas.push(k);
                self.colunas.len() - 1
            });
            if l.len() <= i {
                l.resize(i + 1, String::new());
            }
            l[i] = v;
        }
        g.celulas += l.len() + 1;
        if self.colunas.len() > COLUNAS_MAX {
            return Err(torto("há colunas demais"));
        }
        if g.celulas > CELULAS_MAX || g.letras > LETRAS_MAX {
            return Err(cresce_demais());
        }
        self.linhas.push(l);
        Ok(())
    }
}

impl Montes {
    fn poe(&mut self, nome: &str, pares: Vec<Par>) -> Resposta<()> {
        let i = self.0.iter().position(|m| m.nome == nome).unwrap_or(self.0.len());
        if i == LISTAS_MAX {
            return Err(torto("há listas demais"));
        }
        if i == self.0.len() {
            self.0.push(Monte { nome: nome.to_owned(), ..Monte::default() });
        }
        self.0[i].poe(pares, &mut self.1)
    }

    /// Outra lista com o mesmo nome continua a de antes.
    ///
    /// # Errors
    /// `arquivo_grande` quando as duas juntas não cabem.
    pub fn soma(&mut self, m: Monte) -> Resposta<()> {
        self.tudo_ou_nada(|t| {
            m.linhas.into_iter().try_for_each(|l| t.poe(&m.nome, m.colunas.iter().cloned().zip(l).collect()))
        })
    }

    /// # Errors
    /// `arquivo_torto` quando a lista passa do tamanho ou do fundo.
    pub fn abre(&mut self, v: &Value, nome: &str) -> Resposta<()> {
        self.tudo_ou_nada(|m| m.anda(v, nome, &[], 0))
    }

    /// O mesmo que abrir o JSON inteiro, com um registro por vez na memória: 60 MB de fichas viravam 600.
    ///
    /// # Errors
    /// `arquivo_torto` quando não é JSON de verdade ou a lista passa do tamanho ou do fundo.
    pub fn abre_json(&mut self, t: &str, nome: &str) -> Resposta<()> {
        self.tudo_ou_nada(|m| m.desembrulha(t, nome, 0))
    }

    /// O arquivo que para no meio não deixa linha nem coluna para trás: ele é recusado, e os outros do pacote seguem.
    fn tudo_ou_nada(&mut self, faz: impl FnOnce(&mut Self) -> Resposta<()>) -> Resposta<()> {
        let antes: Vec<(usize, usize)> = self.0.iter().map(|m| (m.linhas.len(), m.colunas.len())).collect();
        let gasto = (self.1.celulas, self.1.letras);
        let r = faz(self);
        if r.is_err() {
            self.0.truncate(antes.len());
            for (m, (linhas, colunas)) in self.0.iter_mut().zip(antes) {
                m.linhas.truncate(linhas);
                m.colunas.truncate(colunas);
                m.onde.retain(|_, i| *i < colunas);
            }
            (self.1.celulas, self.1.letras) = gasto;
        }
        r
    }

    /// Desce pelas listas e folhas de rosto sem abrir o que há dentro. Do primeiro registro para baixo, é com `anda`.
    fn desembrulha(&mut self, t: &str, nome: &str, fundo: usize) -> Resposta<()> {
        if fundo > FUNDO {
            return Err(torto("há listas dentro de listas demais"));
        }
        if t.starts_with('[') {
            let l: Vec<&RawValue> = le_json(t)?;
            for i in l {
                self.anda(&Value::Array(vec![le_json(i.get())?]), nome, &[], fundo)?;
            }
            return Ok(());
        }
        if t.starts_with('{') {
            let Campos(o) = le_json(t)?;
            let com = |c: &[char]| o.iter().any(|(_, v)| v.get().starts_with(c));
            let so_embrulho = o.iter().all(|(_, v)| v.get().starts_with(['[', '{', 'n']));
            // Só interessa o nome dos campos: abrir o valor aqui seria guardar tudo de novo.
            let gente = || e_gente(&o.iter().map(|(k, _)| (k.clone(), Value::Null)).collect(), nome);
            if so_embrulho || (fundo == 0 && com(&['[', '{']) && !gente()) {
                return o.iter().try_for_each(|(k, v)| self.desembrulha(v.get(), k, fundo + 1));
            }
        }
        self.anda(&le_json(t)?, nome, &[], fundo)
    }

    fn anda(&mut self, v: &Value, nome: &str, herda: &[Par], fundo: usize) -> Resposta<()> {
        if fundo > FUNDO {
            return Err(torto("há listas dentro de listas demais"));
        }
        match v {
            Value::Array(l) => {
                for i in l {
                    match i {
                        Value::Array(_) | Value::Object(_) => self.anda(i, nome, herda, fundo + 1)?,
                        // `"alergias": ["penicilina"]`: a coluna leva o nome da lista.
                        i => {
                            if let Some(t) = escrito(i) {
                                let mut p = herda.to_vec();
                                p.push((nome.to_owned(), t));
                                self.poe(nome, p)?;
                            }
                        }
                    }
                }
                Ok(())
            }
            Value::Object(o) => self.registro(o, nome, herda, fundo),
            _ => Ok(()),
        }
    }

    fn registro(&mut self, o: &Map<String, Value>, nome: &str, herda: &[Par], fundo: usize) -> Resposta<()> {
        let tem_listas = o.values().any(|v| v.is_array() || v.is_object());
        let gente = e_gente(o, nome);
        let so_embrulho = !o.values().any(|v| escrito(v).is_some());
        // `{"versao": 2, "pacientes": [...]}` ou `<pacientes><paciente>`: a folha de rosto não é registro de ninguém.
        if so_embrulho || (fundo == 0 && tem_listas && !gente) {
            for (k, v) in o {
                self.anda(v, k, herda, fundo + 1)?;
            }
            return Ok(());
        }
        let (mut pares, mut filhos) = (herda.to_vec(), vec![]);
        for (k, v) in o {
            if pares.len() > COLUNAS_MAX {
                return Err(torto("há colunas demais"));
            }
            if let Some(t) = escrito(v) {
                poe_par(&mut pares, k.clone(), t);
            } else if let Value::Object(d) = v {
                let chave = limpo(k);
                let pessoa = matches!(chave.as_str(), "paciente" | "cliente" | "patient");
                if d.values().all(|x| escrito(x).is_none()) {
                    filhos.push((k, v));
                    continue;
                }
                for (sub, x) in d {
                    if pares.len() > COLUNAS_MAX {
                        return Err(torto("há colunas demais"));
                    }
                    let Some(t) = escrito(x) else {
                        if !x.is_null() {
                            filhos.push((sub, x));
                        }
                        continue;
                    };
                    let c = match (pessoa, limpo(sub).as_str()) {
                        (true, "id" | "codigo" | "prontuario") => "Código do paciente".into(),
                        (_, "nome" | "name" | "descricao" | "valor" | "text") => k.clone(),
                        _ => format!("{k} {sub}"),
                    };
                    poe_par(&mut pares, c, t);
                }
            } else if v.is_array() {
                filhos.push((k, v));
            }
        }
        let mut herda = herda.to_vec();
        let acha = |nomes: &[&str]| {
            o.iter().find(|(k, _)| nomes.contains(&limpo(k).as_str())).and_then(|(_, v)| escrito(v))
        };
        if gente {
            herda.clear();
            for (c, nomes) in [
                ("Código do paciente", &["id", "codigo", "pac id", "prontuario", "id paciente"][..]),
                ("Paciente", &["nome", "nome completo", "name", "paciente"]),
                ("CPF do paciente", &["cpf"]),
            ] {
                herda.extend(acha(nomes).map(|v| (c.to_owned(), v)));
            }
        } else {
            // O filho sem data nem autor é da mesma hora e da mesma mão que o pai.
            for (c, nomes) in
                [("Data", &["data", "date", "data hora"][..]), ("Profissional", &["profissional", "medico"])]
            {
                if !herda.iter().any(|h| h.0 == c) {
                    herda.extend(acha(nomes).map(|v| (c.to_owned(), v)));
                }
            }
        }
        let dono = if gente && fundo == 0 { "pacientes" } else { nome };
        self.poe(dono, pares)?;
        for (k, v) in filhos {
            self.anda(v, k, &herda, fundo + 1)?;
        }
        Ok(())
    }
}

fn le_json<'a, T: Deserialize<'a>>(t: &'a str) -> Resposta<T> {
    serde_json::from_str(t).map_err(|_| torto("o JSON está quebrado"))
}

/// Os campos de um objeto na ordem do arquivo, cada valor ainda por abrir.
struct Campos<'a>(Vec<(String, &'a RawValue)>);

impl<'de> Deserialize<'de> for Campos<'de> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Campos<'de>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("um objeto")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
                let mut l = vec![];
                while let Some(c) = m.next_entry()? {
                    l.push(c);
                }
                Ok(Campos(l))
            }
        }
        d.deserialize_map(V)
    }
}

/// O próprio campo manda no que veio herdado do pai.
fn poe_par(p: &mut Vec<Par>, k: String, v: String) {
    let igual = limpo(&k);
    match p.iter_mut().find(|x| limpo(&x.0) == igual) {
        Some(x) => x.1 = v,
        None => p.push((k, v)),
    }
}

fn e_gente(o: &Map<String, Value>, nome: &str) -> bool {
    let tem = |n: &[&str]| o.keys().any(|k| n.contains(&limpo(k).as_str()));
    let nome = limpo(nome);
    tem(&["nome", "nome completo", "name"])
        && (nome.starts_with("paciente")
            || nome.starts_with("cliente")
            || tem(&["cpf", "nascimento", "data nascimento", "data de nascimento", "birthdate"]))
}

fn escrito(v: &Value) -> Option<String> {
    match v {
        Value::String(t) => Some(t.trim().to_owned()),
        Value::Number(n) => Some(n.to_string().replace('.', ",")),
        Value::Bool(b) => Some(if *b { "sim" } else { "não" }.into()),
        _ => None,
    }
}

/// XML no mesmo desenho do JSON: atributo e elemento viram campo, elemento repetido vira lista.
///
/// # Errors
/// `planilha_estragada` quando não é XML de verdade, tem entidade inventada ou é fundo demais.
pub fn do_xml(t: &str) -> Resposta<Value> {
    // Cada nível: nome, campos e o texto solto.
    let mut pilha: Vec<(String, Map<String, Value>, String)> =
        vec![(String::new(), Map::new(), String::new())];
    percorre(t.as_bytes(), true, |p| {
        match p {
            Pedaco::Abre(t) => {
                if pilha.len() > FUNDO * 2 {
                    return Err(torto("há elementos dentro de elementos demais"));
                }
                let mut campos = Map::new();
                for a in t.attributes().with_checks(false).flatten().take(100) {
                    let k = a.key.local_name().as_ref().to_owned();
                    if let Some(v) = atributo(t, &k).filter(|_| !k.starts_with("xmlns")) {
                        campos.insert(k, Value::String(v));
                    }
                }
                pilha.push((t.local_name().as_ref().to_owned(), campos, String::new()));
            }
            Pedaco::Texto(t) => {
                if let Some(u) = pilha.last_mut() {
                    u.2.push_str(t);
                }
            }
            Pedaco::Fecha(_) => {
                let Some((nome, mut campos, texto)) = pilha.pop() else {
                    return Err(torto("o XML não fecha"));
                };
                let texto = texto.trim();
                let v = if campos.is_empty() {
                    Value::String(texto.to_owned())
                } else {
                    if !texto.is_empty() {
                        campos.insert("valor".into(), Value::String(texto.to_owned()));
                    }
                    Value::Object(campos)
                };
                let Some(pai) = pilha.last_mut() else { return Err(torto("o XML não fecha")) };
                match pai.1.get_mut(&nome) {
                    None => {
                        pai.1.insert(nome, v);
                    }
                    Some(Value::Array(l)) => l.push(v),
                    Some(outro) => *outro = Value::Array(vec![outro.take(), v]),
                }
            }
        }
        Ok(true)
    })?;
    match pilha.pop() {
        Some((_, raiz, _)) if pilha.is_empty() && !raiz.is_empty() => Ok(Value::Object(raiz)),
        _ => Err(torto("o XML está pela metade")),
    }
}

/// O Excel de 2003 em XML, que ainda sai de muito sistema: linhas e células com nome próprio.
///
/// # Errors
/// `planilha_estragada`.
pub fn do_excel_xml(
    t: &str,
    f: &mut dyn FnMut(Option<String>, i32, Vec<String>) -> Resposta<()>,
) -> Resposta<()> {
    let (mut folha, mut linha, mut celula, mut lendo, mut n) =
        (None, Vec::<String>::new(), String::new(), false, 0);
    percorre(t.as_bytes(), true, |p| {
        match p {
            Pedaco::Abre(t) => match t.local_name().as_ref() {
                "Worksheet" => (folha, n) = (atributo(t, "Name"), 0),
                "Row" => {
                    n = atributo(t, "Index").and_then(|i| i.parse().ok()).unwrap_or(n + 1);
                    linha.clear();
                }
                "Cell" => {
                    let i: usize = atributo(t, "Index").and_then(|i| i.parse().ok()).unwrap_or(0);
                    if i > linha.len() + 1 && i <= 250 {
                        linha.resize(i - 1, String::new());
                    }
                    celula.clear();
                }
                "Data" => lendo = true,
                _ => {}
            },
            Pedaco::Texto(t) if lendo => celula.push_str(t),
            Pedaco::Texto(_) => {}
            Pedaco::Fecha("Data") => lendo = false,
            Pedaco::Fecha("Cell") => {
                // Data vem como 1980-02-01T00:00:00.000.
                let v = celula.trim();
                let v = v.strip_suffix("T00:00:00.000").unwrap_or(v).to_owned();
                if linha.len() < 250 {
                    linha.push(v);
                }
            }
            Pedaco::Fecha("Row") => f(folha.clone(), n, std::mem::take(&mut linha))?,
            Pedaco::Fecha(_) => {}
        }
        Ok(true)
    })
}

/// Onde começa a primeira destas marcas. Para na que achar: procurar cada uma até o fim do arquivo, a cada célula, levaria
/// horas numa linha de um milhão delas.
fn primeira(t: &str, marcas: &[&str]) -> Option<usize> {
    t.match_indices('<').map(|x| x.0).find(|i| marcas.iter().any(|m| t[*i..].starts_with(m)))
}

/// A tabela em HTML com nome de `.xls`.
///
/// # Errors
/// O que `f` devolver.
pub fn do_html(t: &str, f: &mut dyn FnMut(i32, Vec<String>) -> Resposta<()>) -> Resposta<()> {
    let menor = t.to_ascii_lowercase();
    let (mut n, mut onde) = (0, 0);
    while let Some(i) = menor[onde..].find("<tr") {
        let comeco = onde + i;
        let fim = menor[comeco + 3..].find("<tr").map_or(menor.len(), |j| comeco + 3 + j);
        let (mut linha, mut p) = (vec![], comeco);
        while let Some(c) = primeira(&menor[p..fim], &["<td", "<th"]) {
            let abre = p + c;
            let Some(dentro) = menor[abre..fim].find('>').map(|j| abre + j + 1) else { break };
            let fecha =
                primeira(&menor[dentro..fim], &["</td", "</th", "<td", "<th"]).map_or(fim, |j| dentro + j);
            if linha.len() < COLUNAS_MAX {
                linha.push(sem_html(&t[dentro..fecha]).replace('\n', " "));
            }
            p = fecha.max(dentro);
        }
        n += 1;
        if !linha.is_empty() {
            f(n, linha)?;
        }
        onde = fim;
    }
    Ok(())
}

const ENTIDADES: &[(&str, char)] = &[
    ("nbsp", ' '),
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("aacute", 'á'),
    ("agrave", 'à'),
    ("acirc", 'â'),
    ("atilde", 'ã'),
    ("eacute", 'é'),
    ("ecirc", 'ê'),
    ("iacute", 'í'),
    ("oacute", 'ó'),
    ("ocirc", 'ô'),
    ("otilde", 'õ'),
    ("uacute", 'ú'),
    ("uuml", 'ü'),
    ("ccedil", 'ç'),
    ("Aacute", 'Á'),
    ("Agrave", 'À'),
    ("Acirc", 'Â'),
    ("Atilde", 'Ã'),
    ("Eacute", 'É'),
    ("Ecirc", 'Ê'),
    ("Iacute", 'Í'),
    ("Oacute", 'Ó'),
    ("Ocirc", 'Ô'),
    ("Otilde", 'Õ'),
    ("Uacute", 'Ú'),
    ("Ccedil", 'Ç'),
    ("ordm", 'º'),
    ("ordf", 'ª'),
    ("deg", '°'),
    ("ndash", '–'),
    ("mdash", '\u{2014}'),
    ("bull", '•'),
    ("hellip", '…'),
    ("lsquo", '‘'),
    ("rsquo", '’'),
    ("ldquo", '“'),
    ("rdquo", '”'),
    ("euro", '€'),
    ("sup2", '²'),
    ("sup3", '³'),
    ("micro", 'µ'),
    ("plusmn", '±'),
    ("frac12", '½'),
    ("middot", '·'),
    ("times", '×'),
];

/// O texto que a pessoa lia na tela antiga: parágrafo vira linha, e o resto da marcação sai. `PA < 120` não é marcação.
pub fn sem_html(t: &str) -> String {
    if !t.contains(['<', '&']) {
        return t.to_owned();
    }
    let mut s = String::with_capacity(t.len());
    let mut r = t;
    let mut ha_fim = true;
    while let Some(i) = r.find(['<', '&']) {
        s.push_str(&r[..i]);
        r = &r[i..];
        if let Some(c) = r.strip_prefix('&') {
            let fim = c.char_indices().take(10).find(|(_, l)| *l == ';').map(|x| x.0);
            let letra = fim.and_then(|f| {
                let e = &c[..f];
                match e.strip_prefix('#') {
                    Some(n) => n
                        .strip_prefix(['x', 'X'])
                        .map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())
                        .and_then(char::from_u32),
                    None => ENTIDADES.iter().find(|x| x.0 == e).map(|x| x.1),
                }
            });
            match (letra, fim) {
                (Some(l), Some(f)) => {
                    s.push(if l == '\u{a0}' { ' ' } else { l });
                    r = &c[f + 1..];
                }
                _ => {
                    s.push('&');
                    r = c;
                }
            }
            continue;
        }
        let resto = &r[1..];
        let e_marca = resto.starts_with(|l: char| l.is_ascii_alphabetic() || l == '/' || l == '!');
        // Sem outro `>` daqui para a frente, não se procura de novo a cada `<`.
        let fim = if e_marca && ha_fim { resto.find('>') } else { None };
        ha_fim &= !e_marca || fim.is_some();
        let Some(fim) = fim else {
            s.push('<');
            r = resto;
            continue;
        };
        let nome: String = resto
            .trim_start_matches('/')
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .map(|l| l.to_ascii_lowercase())
            .collect();
        r = &resto[fim + 1..];
        match nome.as_str() {
            "br" => s.push('\n'),
            "p" | "div" | "tr" | "table" | "ul" | "ol" | "blockquote" | "h1" | "h2" | "h3" | "h4" | "h5"
            | "h6"
                if !s.ends_with('\n') =>
            {
                s.push('\n');
            }
            "li" if !resto.starts_with('/') => s.push_str("\n- "),
            "td" | "th" if resto.starts_with('/') => s.push(' '),
            // O que está dentro destes a pessoa nunca viu.
            "script" | "style" if !resto.starts_with('/') => {
                let acaba = |j: &usize| {
                    r.get(j + 2..j + 2 + nome.len()).is_some_and(|x| x.eq_ignore_ascii_case(&nome))
                };
                r = r.match_indices("</").map(|x| x.0).find(acaba).map_or("", |j| &r[j..]);
            }
            _ => {}
        }
    }
    s.push_str(r);
    aperta(&s)
}

/// No máximo uma linha em branco seguida, e nenhum espaço sobrando.
fn aperta(t: &str) -> String {
    let mut sai: Vec<&str> = vec![];
    for l in t.lines().map(str::trim) {
        if !l.is_empty() || sai.last().is_some_and(|u| !u.is_empty()) {
            sai.push(l);
        }
    }
    sai.join("\n").trim().to_owned()
}

/// Texto do Word antigo, `{\rtf1...}`, que muito sistema de mesa guarda na evolução. Fica só o que se lê.
pub fn sem_rtf(t: &str) -> String {
    let (mut s, mut fundo, mut pula) = (String::new(), 0usize, None::<usize>);
    let mut l = t.chars().peekable();
    let mut come = 0;
    while let Some(c) = l.next() {
        match c {
            '{' => fundo += 1,
            '}' => {
                if pula == Some(fundo) {
                    pula = None;
                }
                fundo = fundo.saturating_sub(1);
            }
            '\\' => match l.peek().copied() {
                Some('\'') => {
                    l.next();
                    let h: String = l.by_ref().take(2).collect();
                    if let (Ok(b), None, 0) = (u8::from_str_radix(&h, 16), pula, come) {
                        s.push_str(&::planilha::texto(&[b]));
                    }
                    come = 0;
                }
                Some(x) if x.is_ascii_alphabetic() => {
                    let mut p = String::new();
                    while let Some(x) = l.next_if(char::is_ascii_alphabetic) {
                        p.push(x);
                    }
                    let mut n = String::new();
                    while let Some(x) = l.next_if(|x| x.is_ascii_digit() || (n.is_empty() && *x == '-')) {
                        n.push(x);
                    }
                    l.next_if_eq(&' ');
                    match p.as_str() {
                        "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "header" | "footer"
                        | "generator"
                            if pula.is_none() =>
                        {
                            pula = Some(fundo);
                        }
                        "par" | "line" | "row" if pula.is_none() => s.push('\n'),
                        "tab" | "cell" if pula.is_none() => s.push(' '),
                        "u" if pula.is_none() => {
                            let n: i32 = n.parse().unwrap_or(0);
                            s.extend(
                                u32::try_from(if n < 0 { n + 65536 } else { n })
                                    .ok()
                                    .and_then(char::from_u32),
                            );
                            come = 1;
                        }
                        _ => {}
                    }
                }
                Some('*') => {
                    l.next();
                    pula = pula.or(Some(fundo));
                }
                Some(x) => {
                    l.next();
                    if pula.is_none() && "\\{}".contains(x) {
                        s.push(x);
                    } else if pula.is_none() && x == '~' {
                        s.push(' ');
                    }
                }
                None => {}
            },
            '\r' | '\n' => {}
            _ if come > 0 => come -= 1,
            c if pula.is_none() => s.push(c),
            _ => {}
        }
    }
    aperta(&s)
}

/// O texto de uma célula como a pessoa lia.
pub fn legivel(t: &str) -> String {
    if t.trim_start().starts_with("{\\rtf") { sem_rtf(t) } else { sem_html(t) }
}

/// Linha comprida quebrada com um espaço na frente volta a ser uma só. Vale para contato e calendário.
fn desdobra(t: &str) -> Vec<String> {
    let mut l: Vec<String> = vec![];
    for x in t.lines() {
        match (x.strip_prefix([' ', '\t']), l.last_mut()) {
            (Some(r), Some(u)) => u.push_str(r),
            _ => l.push(x.to_owned()),
        }
    }
    l
}

/// `TEL;TYPE=CELL:+55 11...` em nome, parâmetros e valor.
fn propriedade(l: &str) -> Option<(String, String, String)> {
    let mut aspas = false;
    let i = l.char_indices().find(|(_, c)| {
        aspas ^= *c == '"';
        *c == ':' && !aspas
    })?;
    let (nome, valor) = (&l[..i.0], &l[i.0 + 1..]);
    let (n, p) = nome.split_once(';').unwrap_or((nome, ""));
    // `item1.TEL`: o iPhone agrupa.
    let n = n.rsplit_once('.').map_or(n, |x| x.1);
    Some((n.to_ascii_uppercase(), p.to_ascii_uppercase(), valor.to_owned()))
}

fn solta(v: &str) -> String {
    v.replace("\\n", "\n")
        .replace("\\N", "\n")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
        .trim()
        .to_owned()
}

fn sem_qp(v: &str) -> String {
    let (b, mut sai, mut i) = (v.as_bytes(), vec![], 0);
    while i < b.len() {
        let letra = (b[i] == b'=')
            .then(|| v.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()))
            .flatten();
        sai.push(letra.unwrap_or(b[i]));
        i += if letra.is_some() { 3 } else { 1 };
    }
    ::planilha::texto(&sai)
}

/// Lista de contatos do celular, do Google ou do Outlook.
///
/// # Errors
/// `arquivo_grande` quando não cabe na memória.
pub fn do_vcf(t: &str) -> Resposta<Monte> {
    let mut g = Gasto::default();
    let mut m = Monte { nome: "contatos".into(), ..Monte::default() };
    let mut p: Vec<Par> = vec![];
    // No formato antigo a linha dobra com `=` no fim, e não com espaço.
    let t = t.replace("=\r\n", "").replace("=\n", "");
    for l in desdobra(&t) {
        let Some((n, par, v)) = propriedade(&l) else { continue };
        let v = if par.contains("QUOTED-PRINTABLE") { sem_qp(&v) } else { v };
        let v = solta(&v);
        match n.as_str() {
            "BEGIN" => p = vec![],
            "END" if !p.is_empty() => m.poe(std::mem::take(&mut p), &mut g)?,
            "FN" if !v.is_empty() => poe_par(&mut p, "Nome".into(), v),
            "N" if !p.iter().any(|x| x.0 == "Nome") => {
                let mut x = v.split(';').map(str::trim);
                let (sobre, nome) = (x.next().unwrap_or(""), x.next().unwrap_or(""));
                let v = format!("{nome} {sobre}").trim().to_owned();
                if !v.is_empty() {
                    p.push(("Nome".into(), v));
                }
            }
            "TEL" | "EMAIL" | "BDAY" | "NOTE" | "ORG" if !v.is_empty() => {
                let base = match n.as_str() {
                    "TEL" => "Telefone",
                    "EMAIL" => "E-mail",
                    "BDAY" => "Nascimento",
                    "NOTE" => "Observação",
                    _ => "Empresa",
                };
                let v = if n == "BDAY" { dia_junto(&v).unwrap_or(v) } else { v.replace("tel:", "") };
                let quantos = p.iter().filter(|x| x.0.starts_with(base)).count();
                if quantos == FONES_MAX {
                    continue;
                }
                let c = if quantos == 0 { base.to_owned() } else { format!("{base} {}", quantos + 1) };
                p.push((c, v));
            }
            "ADR" => {
                let x: Vec<&str> = v.split(';').map(str::trim).collect();
                for (i, c) in [(2, "Rua"), (3, "Cidade"), (4, "UF"), (5, "CEP")] {
                    if let Some(v) = x.get(i).filter(|v| !v.is_empty()) {
                        poe_par(&mut p, c.into(), (*v).to_owned());
                    }
                }
            }
            _ => {}
        }
    }
    Ok(m)
}

/// `19800201` ou `1980-02-01T00:00:00Z`.
fn dia_junto(v: &str) -> Option<String> {
    let d: String = v.chars().take(10).filter(char::is_ascii_digit).collect();
    (d.len() == 8).then(|| format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..]))
}

#[derive(Default, Clone)]
struct Evento {
    uid: String,
    comeco: Option<PrimitiveDateTime>,
    fim: Option<PrimitiveDateTime>,
    o_dia_todo: bool,
    dura: Option<i64>,
    titulo: String,
    nota: String,
    onde: String,
    situacao: String,
    regra: String,
    tirados: HashSet<PrimitiveDateTime>,
    /// Uma das repetições foi mudada sozinha: qual era.
    no_lugar: Option<PrimitiveDateTime>,
    convidado: Vec<String>,
}

const COLUNAS_ICS: [&str; 11] = [
    "Data",
    "Hora",
    "Duração em minutos",
    "Paciente",
    "Telefone",
    "E-mail",
    "Profissional",
    "Tipo de atendimento",
    "Situação",
    "Observação",
    "Local",
];

/// Calendário do Google, da Apple ou do Outlook. Horário com `Z` está em Greenwich e volta para o relógio da clínica;
/// `fuso` são os minutos de diferença de hoje.
///
/// # Errors
/// `arquivo_grande` quando os compromissos repetidos não cabem na memória.
pub fn do_ics(t: &str, fuso: i64, hoje: Date) -> Resposta<Monte> {
    let mut g = Gasto::default();
    let mut m = Monte { nome: "agenda".into(), ..Monte::default() };
    let (mut dono, mut e, mut dentro, mut eventos) = (String::new(), Evento::default(), 0, vec![]);
    let hora = |par: &str, v: &str| -> Option<(PrimitiveDateTime, bool)> {
        let v = v.trim();
        let d = Date::parse(v.get(..8)?, format_description!("[year][month][day]")).ok()?;
        if v.len() < 15 || par.contains("VALUE=DATE") && !par.contains("DATE-TIME") {
            return Some((d.midnight(), true));
        }
        let h = time::Time::parse(v.get(9..15)?, format_description!("[hour][minute][second]")).ok()?;
        let q = PrimitiveDateTime::new(d, h);
        Some((if v.ends_with('Z') { q.checked_add(Duration::minutes(fuso))? } else { q }, false))
    };
    for l in desdobra(t) {
        let Some((n, par, v)) = propriedade(&l) else { continue };
        match (n.as_str(), dentro) {
            ("BEGIN", 0) if v == "VEVENT" => (e, dentro) = (Evento::default(), 1),
            // Alarme dentro do compromisso tem descrição e duração próprias, que não são dele.
            ("BEGIN", d) if d > 0 => dentro += 1,
            ("END", 1) => {
                eventos.push(std::mem::take(&mut e));
                dentro = 0;
            }
            ("END", d) if d > 1 => dentro -= 1,
            ("X-WR-CALNAME", _) => dono = solta(&v),
            ("DTSTART", 1) => {
                if let Some((q, todo)) = hora(&par, &v) {
                    (e.comeco, e.o_dia_todo) = (Some(q), todo);
                }
            }
            ("DTEND", 1) => e.fim = hora(&par, &v).map(|x| x.0),
            ("DURATION", 1) => e.dura = duracao(&v),
            ("SUMMARY", 1) => e.titulo = solta(&v),
            ("DESCRIPTION", 1) => e.nota = sem_html(&solta(&v)),
            ("LOCATION", 1) => e.onde = solta(&v),
            ("STATUS", 1) => e.situacao = v,
            ("UID", 1) => e.uid = v,
            ("RRULE", 1) => e.regra = v,
            ("EXDATE", 1) => e.tirados.extend(v.split(',').filter_map(|x| hora(&par, x)).map(|x| x.0)),
            ("RECURRENCE-ID", 1) => e.no_lugar = hora(&par, &v).map(|x| x.0),
            ("ATTENDEE", 1) => e.convidado.push(v.to_lowercase().replace("mailto:", "")),
            _ => {}
        }
    }
    let mudados: HashSet<(String, PrimitiveDateTime)> =
        eventos.iter().filter_map(|e| Some((e.uid.clone(), e.no_lugar?))).collect();
    for e in eventos {
        let Some(comeco) = e.comeco else { continue };
        let minutos = e.dura.or_else(|| e.fim.map(|f| (f - comeco).whole_minutes())).filter(|m| *m > 0);
        let (quem, tipo) = do_titulo(&e.titulo);
        let fone = telefone_no_texto(&format!("{} {}", e.titulo, e.nota)).unwrap_or_default();
        let situacao = match e.situacao.trim() {
            "CANCELLED" => "Cancelado",
            "TENTATIVE" => "A confirmar",
            _ => "",
        };
        for q in repete(&e.regra, comeco, hoje) {
            let trocado = e.no_lugar.is_none() && mudados.contains(&(e.uid.clone(), q));
            if trocado || e.tirados.contains(&q) {
                continue;
            }
            let hora =
                if e.o_dia_todo { String::new() } else { format!("{:02}:{:02}", q.hour(), q.minute()) };
            let v = [
                q.date().to_string(),
                hora,
                minutos.filter(|_| !e.o_dia_todo).map(|m| m.to_string()).unwrap_or_default(),
                quem.clone(),
                fone.clone(),
                e.convidado.first().filter(|_| e.convidado.len() == 1).cloned().unwrap_or_default(),
                dono.clone(),
                tipo.clone(),
                situacao.into(),
                e.nota.clone(),
                e.onde.clone(),
            ];
            m.poe(COLUNAS_ICS.iter().map(|c| (*c).to_owned()).zip(v).collect(), &mut g)?;
        }
    }
    Ok(m)
}

/// `PT1H30M` em minutos.
fn duracao(v: &str) -> Option<i64> {
    let (mut n, mut total) = (String::new(), 0i64);
    for c in v.trim_start_matches(['+', 'P']).chars() {
        match c {
            '0'..='9' if n.len() < 5 => n.push(c),
            'T' => {}
            'W' | 'D' | 'H' | 'M' | 'S' => {
                let k = match c {
                    'W' => 10080,
                    'D' => 1440,
                    'H' => 60,
                    'M' => 1,
                    _ => 0,
                };
                total += n.parse::<i64>().ok()? * k;
                n.clear();
            }
            _ => return None,
        }
    }
    Some(total)
}

/// Quando o compromisso repetido acontece, do primeiro até dois anos à frente.
fn repete(regra: &str, comeco: PrimitiveDateTime, hoje: Date) -> Vec<PrimitiveDateTime> {
    let campo = |n: &str| regra.split(';').find_map(|p| p.split_once('=').filter(|x| x.0 == n).map(|x| x.1));
    let Some(freq) = campo("FREQ") else { return vec![comeco] };
    let passo = campo("INTERVAL").and_then(|v| v.parse::<i64>().ok()).unwrap_or(1).clamp(1, 500);
    let vezes = campo("COUNT").and_then(|v| v.parse().ok()).unwrap_or(REPETE_MAX).min(REPETE_MAX);
    let limite = hoje.saturating_add(Duration::days(731));
    let ate = campo("UNTIL")
        .and_then(|v| Date::parse(v.get(..8)?, format_description!("[year][month][day]")).ok())
        .map_or(limite, |u| u.min(limite));
    let dias: Vec<Weekday> = campo("BYDAY")
        .map(|v| {
            v.split(',')
                .filter_map(|d| match d.trim_start_matches(|c: char| !c.is_ascii_alphabetic()) {
                    "MO" => Some(Weekday::Monday),
                    "TU" => Some(Weekday::Tuesday),
                    "WE" => Some(Weekday::Wednesday),
                    "TH" => Some(Weekday::Thursday),
                    "FR" => Some(Weekday::Friday),
                    "SA" => Some(Weekday::Saturday),
                    "SU" => Some(Weekday::Sunday),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    let (d0, h) = (comeco.date(), comeco.time());
    let mut sai = vec![];
    for i in 0..=(REPETE_MAX as i64) {
        let alvo: Vec<Date> = match freq {
            "DAILY" => d0.checked_add(Duration::days(i * passo)).into_iter().collect(),
            "WEEKLY" => {
                let base = d0.checked_add(Duration::weeks(i * passo));
                let segunda = base.and_then(|b| {
                    b.checked_sub(Duration::days(i64::from(b.weekday().number_days_from_monday())))
                });
                match segunda {
                    Some(s) if !dias.is_empty() => (0..7)
                        .filter_map(|n| s.checked_add(Duration::days(n)))
                        .filter(|d| dias.contains(&d.weekday()))
                        .collect(),
                    _ => base.into_iter().collect(),
                }
            }
            "MONTHLY" | "YEARLY" => {
                let meses =
                    i * passo * if freq == "YEARLY" { 12 } else { 1 } + i64::from(u8::from(d0.month())) - 1;
                let ano = i64::from(d0.year()) + meses.div_euclid(12);
                let mes = u8::try_from(meses.rem_euclid(12) + 1).ok().and_then(|m| Month::try_from(m).ok());
                // Mês sem dia 31 fica sem a repetição, como nos calendários.
                mes.and_then(|m| Date::from_calendar_date(i32::try_from(ano).ok()?, m, d0.day()).ok())
                    .into_iter()
                    .collect()
            }
            _ => return vec![comeco],
        };
        if d0.saturating_add(Duration::days(i * passo)) > ate
            && alvo.iter().all(|d| *d > ate)
            && !alvo.is_empty()
        {
            break;
        }
        for d in alvo.into_iter().filter(|d| *d >= d0 && *d <= ate) {
            if sai.len() >= vezes {
                return sai;
            }
            sai.push(PrimitiveDateTime::new(d, h));
        }
    }
    if sai.is_empty() { vec![comeco] } else { sai }
}

/// Palavras que abrem o título e dizem o que vai ser feito, não quem vem.
const FAZ: &[&str] = &[
    "consulta",
    "retorno",
    "avaliacao",
    "sessao",
    "primeira consulta",
    "primeira vez",
    "atendimento",
    "paciente",
    "exame",
    "procedimento",
    "limpeza",
    "manutencao",
    "terapia",
    "online",
    "teleconsulta",
    "encaixe",
    "anamnese",
    "reavaliacao",
    "vacina",
    "cirurgia",
    "psicoterapia",
    "fisioterapia",
    "pilates",
];

/// Título de calendário que não é paciente.
const NAO_E: &[&str] = &[
    "reuniao",
    "almoco",
    "aniversario",
    "feriado",
    "ferias",
    "viagem",
    "curso",
    "congresso",
    "folga",
    "bloqueio",
    "bloqueado",
    "intervalo",
    "natal",
    "carnaval",
    "pascoa",
    "ano",
    "plantao",
    "aula",
    "livre",
    "reservado",
    "pagar",
    "ligar",
    "buscar",
    "levar",
];
pub fn nao_e_gente(t: &str) -> bool {
    limpo(t).split(' ').any(|p| NAO_E.contains(&p))
}

fn cara_de_nome(t: &str) -> bool {
    let l = limpo(t);
    (2..=8).contains(&l.split(' ').count())
        && l.chars().all(|c| c.is_alphabetic() || c == ' ')
        && !FAZ.iter().any(|f| l == *f || l.starts_with(&format!("{f} ")))
}

/// `Ana Souza - Retorno`, `Consulta: Ana Souza` e `Ana Souza (11 90000-0000)` têm a pessoa e o que vai ser feito.
pub fn do_titulo(t: &str) -> (String, String) {
    let partes: Vec<String> = t
        .replace(" – ", "|")
        .replace(" - ", "|")
        .replace(['(', ')', '/', ';', ':', '\n', '[', ']', '+', ','], "|")
        .split('|')
        .map(|p| p.trim().trim_matches('-').trim().to_owned())
        .filter(|p| !p.is_empty() && !p.chars().all(|c| c.is_ascii_digit() || " .-".contains(c)))
        .collect();
    if let Some(i) = partes.iter().position(|p| cara_de_nome(p)) {
        let resto: Vec<&str> = partes.iter().enumerate().filter(|x| x.0 != i).map(|x| x.1.as_str()).collect();
        return (partes[i].clone(), resto.join(", "));
    }
    // `Consulta Ana Souza`: a palavra que abre sai, e o nome é o resto.
    for p in &partes {
        let l = limpo(p);
        for f in FAZ {
            if l.starts_with(&format!("{f} ")) {
                let palavras: Vec<&str> = p.split_whitespace().collect();
                let n = f.split(' ').count();
                let mut nome = palavras.get(n..).unwrap_or_default();
                if nome.first().is_some_and(|x| matches!(limpo(x).as_str(), "de" | "da" | "do" | "com")) {
                    nome = &nome[1..];
                }
                let nome = nome.join(" ");
                if !nome.is_empty() {
                    return (nome, palavras[..n].join(" "));
                }
            }
        }
    }
    // Uma palavra só pode ser o primeiro nome. A conferência diz se achou alguém.
    match partes.split_first() {
        Some((p, r)) if !FAZ.contains(&limpo(p).as_str()) => (p.clone(), r.join(", ")),
        _ => (String::new(), t.trim().to_owned()),
    }
}

/// O primeiro telefone com DDD escrito no meio do texto.
fn telefone_no_texto(t: &str) -> Option<String> {
    let mut atual = String::new();
    for c in t.chars().chain(['\n']) {
        if c.is_ascii_digit()
            || (!atual.is_empty() && " ()+-.".contains(c))
            || (atual.is_empty() && "(+".contains(c))
        {
            atual.push(c);
            continue;
        }
        let n = atual.chars().filter(char::is_ascii_digit).count();
        if (10..=13).contains(&n) {
            return Some(atual.trim().trim_matches(['-', '.']).to_owned());
        }
        atual.clear();
    }
    None
}

#[cfg(test)]
mod testes {
    use serde_json::json;
    use time::macros::date;

    use super::*;

    fn de(v: &Value, nome: &str) -> Montes {
        let mut m = Montes::default();
        m.abre(v, nome).unwrap();
        m
    }
    fn monte<'a>(m: &'a Montes, n: &str) -> &'a Monte {
        m.0.iter()
            .find(|x| x.nome == n)
            .unwrap_or_else(|| panic!("sem {n}: {:?}", m.0.iter().map(|x| &x.nome).collect::<Vec<_>>()))
    }

    #[test]
    fn json_de_um_paciente_por_arquivo() {
        // Em ordem alfabética, que serve às duas formas de o leitor de JSON guardar os campos.
        let v = json!({ "alergias": ["Dipirona"], "atendimentos": [ { "data": "2020-01-02", "medidas": [ { "peso": 70.5 } ],
              "profissional": { "nome": "Dr. Rui" }, "texto": "Tosse" } ],
            "cpf": "529.982.247-25", "endereco": { "cidade": "Santos", "rua": "das Flores" }, "id": 42, "nome": "Ana Souza" });
        let m = de(&v, "42");
        let p = monte(&m, "pacientes");
        assert_eq!(p.colunas, ["cpf", "endereco cidade", "endereco rua", "id", "nome"]);
        assert_eq!(p.linhas, [["529.982.247-25", "Santos", "das Flores", "42", "Ana Souza"]]);
        let a = monte(&m, "alergias");
        assert_eq!(a.colunas, ["Código do paciente", "Paciente", "CPF do paciente", "alergias"]);
        assert_eq!(a.linhas[0][3], "Dipirona");
        let t = monte(&m, "atendimentos");
        assert_eq!(t.linhas[0][3..], ["2020-01-02", "Dr. Rui", "Tosse"]);
        // O filho sem data herda a do pai.
        let x = monte(&m, "medidas");
        assert!(x.linhas[0].contains(&"2020-01-02".to_owned()) && x.linhas[0].contains(&"70,5".to_owned()));
        // Fundo demais não derruba.
        let mut fundo = json!([1]);
        for _ in 0..40 {
            fundo = json!([fundo]);
        }
        assert!(Montes::default().abre(&fundo, "x").is_err());
    }

    /// Ler um registro por vez dá a mesma lista que abrir o arquivo inteiro.
    #[test]
    fn json_aos_poucos_e_igual_ao_inteiro() {
        for t in [
            r#"[{"cpf":"1","nome":"Ana","alergias":["Dipirona"]}, {"cpf":"2","nome":"Bia"}, 7, "solto", null, [1]]"#,
            r#"{"pacientes":[{"id":1,"nome":"Ana","visitas":[{"data":"2020-01-02","texto":"Tosse"}]}],"versao":2}"#,
            r#"{"dados":{"pacientes":[{"id":1,"nome":"Ana"}]}, "nada": null}"#,
            r#"{"alergias":["Dipirona"],"cpf":"1","nome":"Ana"}"#,
            r#"{"a":1,"b":"dois"}"#,
            r#"{"id":1,"listas":{"a":[1,2],"b":{"c":3}}}"#,
            "[]",
            "{}",
            "3",
        ] {
            let mut aos_poucos = Montes::default();
            aos_poucos.abre_json(t, "arquivo").unwrap();
            let v = |m: &Montes| -> Vec<_> {
                m.0.iter().map(|x| (x.nome.clone(), x.colunas.clone(), x.linhas.clone())).collect()
            };
            assert_eq!(v(&aos_poucos), v(&de(&serde_json::from_str(t).unwrap(), "arquivo")), "{t}");
        }
        for ruim in ["", "[1", "{\"a\":}", "[1] 2", "[{\"a\":1,}]"] {
            assert!(Montes::default().abre_json(ruim, "x").is_err(), "{ruim}");
        }
    }

    #[test]
    fn conta_os_campos_antes_de_abrir() {
        let cada = CELULAS_MAX / 2 + 1;
        assert!(cabe(&format!("<a>{}</a>", "<b>1</b>".repeat(cada))).is_ok(), "fechar não é outro campo");
        assert!(cabe(&format!("<a {}/>", "b=\"\" ".repeat(cada * 2))).is_err());
        assert!(cabe(&format!("[{}1]", "1,".repeat(cada * 2))).is_err());
    }

    #[test]
    fn xml_vira_a_mesma_coisa() {
        let x = r#"<?xml version="1.0"?><backup versao="2"><pacientes><paciente id="7"><nome>Jo&#227;o &amp; Cia</nome><evolucoes><evolucao data="01/02/2020">Melhor</evolucao><evolucao data="03/02/2020">Alta</evolucao></evolucoes></paciente></pacientes></backup>"#;
        let m = de(&do_xml(x).unwrap(), "arquivo");
        assert_eq!(monte(&m, "paciente").linhas, [["7", "João & Cia"]]);
        let e = monte(&m, "evolucao");
        assert_eq!(e.colunas, ["Código do paciente", "Paciente", "data", "valor"]);
        assert_eq!(e.linhas[1], ["7", "João & Cia", "03/02/2020", "Alta"]);
        assert!(do_xml("<a><b></a>").is_err() && do_xml("<a>").is_err() && do_xml("nada").is_err());
        assert!(do_xml(r#"<!DOCTYPE a [<!ENTITY b "c">]><a>&b;</a>"#).is_err());
        assert!(do_xml(&"<a>".repeat(5000)).is_err());
        let mut l = vec![];
        do_excel_xml(r#"<Workbook><Worksheet ss:Name="Lista"><Table><Row><Cell><Data>Nome</Data></Cell><Cell ss:Index="3"><Data>1980-02-01T00:00:00.000</Data></Cell></Row></Table></Worksheet></Workbook>"#,
            &mut |f, n, c| { l.push((f, n, c)); Ok(()) }).unwrap();
        assert_eq!(l, [(Some("Lista".into()), 1, vec!["Nome".into(), String::new(), "1980-02-01".into()])]);
    }

    #[test]
    fn texto_como_a_pessoa_lia() {
        assert_eq!(
            sem_html("<p>PA 120&nbsp;x 80</p><p>Dor &lt; 3 dias<br>Sem febre</p>"),
            "PA 120 x 80\nDor < 3 dias\nSem febre"
        );
        assert_eq!(sem_html("PA < 120 e > 80 & bem"), "PA < 120 e > 80 & bem");
        assert_eq!(
            sem_html("<style>p{x}</style><ul><li>Um</li><li>Dois</li></ul>&#233; <b>negrito</b>"),
            "- Um\n- Dois\né negrito"
        );
        assert_eq!(
            legivel(
                r"{\rtf1\ansi{\fonttbl{\f0 Arial;}}\f0\fs20 Paciente est\'e1 bem.\par Retorno em 30 dias \u233?.}"
            ),
            "Paciente está bem.\nRetorno em 30 dias é."
        );
        let mut l = vec![];
        do_html(
            "<html><table><TR><th>Nome</th><th>CPF</th></tr><tr><td>Ana<br>Souza</td><td>1</td></tr></table>",
            &mut |n, c| {
                l.push((n, c));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(l[1], (2, vec!["Ana Souza".into(), "1".into()]));
    }

    #[test]
    fn contatos_do_celular() {
        let m = do_vcf(
            "BEGIN:VCARD\r\nVERSION:2.1\r\nN;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:Souza;Jo=C3=A3o;;;\r\nTEL;CELL:+55 11 90000-0000\r\nTEL;HOME:1133334444\r\nBDAY:19800201\r\nEND:VCARD\r\nBEGIN:VCARD\r\nFN:Bia Lima\r\nitem1.EMAIL:bia@x.exemplo\r\nNOTE:prefere\r\n  manhã\r\nEND:VCARD\r\n",
        ).unwrap();
        assert_eq!(m.colunas, ["Nome", "Telefone", "Telefone 2", "Nascimento", "E-mail", "Observação"]);
        assert_eq!(m.linhas[0], ["João Souza", "+55 11 90000-0000", "1133334444", "1980-02-01"]);
        assert_eq!((m.linhas[1][0].as_str(), m.linhas[1][5].as_str()), ("Bia Lima", "prefere manhã"));
    }

    #[test]
    fn calendario_com_repeticao() {
        let i = "BEGIN:VCALENDAR\nX-WR-CALNAME:Dra. Marina\nBEGIN:VEVENT\nUID:1\nDTSTART;TZID=America/Sao_Paulo:20261221T103000\nDTEND;TZID=America/Sao_Paulo:20261221T110000\nRRULE:FREQ=WEEKLY;COUNT=4;BYDAY=MO,WE\nEXDATE;TZID=America/Sao_Paulo:20261223T103000\nSUMMARY:Ana Souza - Retorno\nDESCRIPTION:Tel (11) 90000-0000\nBEGIN:VALARM\nDESCRIPTION:aviso\nEND:VALARM\nEND:VEVENT\nBEGIN:VEVENT\nUID:1\nRECURRENCE-ID;TZID=America/Sao_Paulo:20261228T103000\nDTSTART;TZID=America/Sao_Paulo:20261229T140000\nDURATION:PT45M\nSUMMARY:Ana Souza\nEND:VEVENT\nBEGIN:VEVENT\nUID:2\nDTSTART:20261222T130000Z\nDTEND:20261222T133000Z\nSUMMARY:Consulta Bia Lima\nSTATUS:CANCELLED\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20261225\nSUMMARY:Natal\nEND:VEVENT\nEND:VCALENDAR";
        let m = do_ics(i, -180, date!(2026 - 12 - 21)).unwrap();
        let v: Vec<String> =
            m.linhas.iter().map(|l| format!("{} {} {} {} {}", l[0], l[1], l[2], l[3], l[7])).collect();
        assert_eq!(
            v,
            [
                "2026-12-21 10:30 30 Ana Souza Retorno",
                "2026-12-30 10:30 30 Ana Souza Retorno",
                "2026-12-29 14:00 45 Ana Souza ",
                "2026-12-22 10:00 30 Bia Lima Consulta",
                "2026-12-25   Natal "
            ]
        );
        assert_eq!(
            (m.linhas[0][4].as_str(), m.linhas[0][6].as_str(), m.linhas[3][8].as_str()),
            ("(11) 90000-0000", "Dra. Marina", "Cancelado")
        );
        assert_eq!(repete("FREQ=MONTHLY", date!(2026 - 01 - 31).midnight(), date!(2026 - 02 - 01)).len(), 15);
        assert_eq!(
            repete("FREQ=DAILY", date!(1990 - 01 - 01).midnight(), date!(2026 - 02 - 01)).len(),
            REPETE_MAX
        );
        assert_eq!(
            repete("FREQ=WEEKLY;UNTIL=20260115", date!(2026 - 01 - 01).midnight(), date!(2026 - 02 - 01))
                .len(),
            3
        );
    }

    #[test]
    fn o_titulo_diz_quem_vem() {
        for (t, a, b) in [
            ("Ana Souza - Retorno", "Ana Souza", "Retorno"),
            ("Consulta: Ana Souza", "Ana Souza", "Consulta"),
            ("Consulta Ana Souza", "Ana Souza", "Consulta"),
            ("Ana Souza (11 90000-0000)", "Ana Souza", ""),
            ("Sessão com João da Silva", "João da Silva", "Sessão"),
            ("Marina", "Marina", ""),
            ("Retorno", "", "Retorno"),
        ] {
            assert_eq!(do_titulo(t), (a.to_owned(), b.to_owned()), "{t}");
        }
    }
}
