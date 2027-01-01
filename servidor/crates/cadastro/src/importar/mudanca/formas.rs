//! O que não é planilha vira planilha: JSON, XML, contatos (VCF), calendário (ICS) e a tabela em HTML que muito sistema
//! antigo salva com nome de Excel. Daqui para a frente tudo é linha e coluna, e uma regra só serve para todos.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    fmt,
};

use ::planilha::{Juntos, LINHA_MAX, MUDANCA, Pedaco, Raso, atributo, corta, linha_grande, percorre, raso};
use nucleo::{Erro, Resposta};
use serde::{
    Deserializer,
    de::{IgnoredAny, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Value, value::RawValue};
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
/// As listas já montadas e o arquivo que está sendo lido, juntos.
const JUNTO_MAX: usize = 160 << 20;
/// Campos de um registro ou de uma folha de rosto. Há exportação que guarda cada paciente num campo com o código dele.
const CAMPOS_MAX: usize = 300_000;
/// Letras no nome de uma coluna.
const NOME_MAX: usize = 200;
const FONES_MAX: usize = 20;
/// Compromissos de um calendário que foram mudados sozinhos, e datas tiradas de um só.
const MUDADOS_MAX: usize = 200_000;
const TIRADOS_MAX: usize = 5000;
/// Linha de contato ou de calendário. O que passa disto é foto escrita em letras, que não entra.
const DOBRA_MAX: usize = 2 << 20;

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
    celulas: Juntos,
    /// Em que célula cada linha começa.
    linhas: Vec<u32>,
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

fn encolhe(k: &str) -> String {
    k.chars().take(NOME_MAX).collect()
}

impl Monte {
    fn poe(&mut self, pares: &[Par], g: &mut Gasto) -> Resposta<()> {
        let mut l = vec![""; self.colunas.len()];
        for (k, v) in pares {
            let i = *self.onde.entry(encolhe(k)).or_insert_with_key(|k| {
                self.colunas.push(k.clone());
                self.colunas.len() - 1
            });
            if l.len() <= i {
                l.resize(i + 1, "");
            }
            l[i] = v;
        }
        let letras: usize = l.iter().map(|v| v.len()).sum();
        g.letras += letras;
        g.celulas += l.len() + 1;
        if self.colunas.len() > COLUNAS_MAX {
            return Err(torto("há colunas demais"));
        }
        if letras > LINHA_MAX {
            return Err(linha_grande());
        }
        if g.celulas > CELULAS_MAX || g.letras > LETRAS_MAX {
            return Err(cresce_demais());
        }
        self.linhas.push(u32::try_from(self.celulas.len()).unwrap_or(u32::MAX));
        for v in l {
            self.celulas.poe(v, LETRAS_MAX);
        }
        Ok(())
    }

    fn volta(&mut self, linhas: usize, colunas: usize) {
        if let Some(c) = self.linhas.get(linhas) {
            self.celulas.volta(*c as usize);
        }
        self.linhas.truncate(linhas);
        self.colunas.truncate(colunas);
        self.onde.retain(|_, i| *i < colunas);
    }

    /// As linhas, uma por vez: juntas elas ocupariam várias vezes o que ocupam aqui.
    pub fn linhas(&self) -> impl Iterator<Item = Vec<String>> + '_ {
        (0..self.linhas.len()).map(|i| {
            let fim = self.linhas.get(i + 1).map_or(self.celulas.len(), |f| *f as usize);
            (self.linhas[i] as usize..fim).filter_map(|c| self.celulas.get(c)).map(str::to_owned).collect()
        })
    }
}

/// Um valor do arquivo ainda por abrir: quem lê só abre um nível por vez, e nunca um registro inteiro com tudo que há
/// dentro. Um paciente sozinho pode trazer milhões de itens.
#[derive(Clone)]
enum Valor<'a> {
    Json(&'a str),
    /// Um elemento, da etiqueta que abre à que fecha.
    Xml(&'a str),
    /// O arquivo XML inteiro.
    Raiz(&'a str),
    /// Elementos com o mesmo nome dentro do mesmo pai: onde cada um está.
    Varios(Option<String>, &'a str, Vec<(u32, u32)>),
    Solto(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Cara {
    Lista,
    Objeto,
    Escrito,
    Nada,
}

type Campos<'a> = Vec<(Cow<'a, str>, Valor<'a>)>;

impl<'a> Valor<'a> {
    fn cara(&self) -> Resposta<Cara> {
        Ok(match self {
            Self::Json(t) => match t.as_bytes().first() {
                Some(b'[') => Cara::Lista,
                Some(b'{') => Cara::Objeto,
                Some(b'n') | None => Cara::Nada,
                _ => Cara::Escrito,
            },
            Self::Xml(t) => {
                let mut cara = Cara::Escrito;
                raso(t, false, |r| {
                    if !matches!(r, Raso::Texto(_)) {
                        cara = Cara::Objeto;
                    }
                    Ok(cara == Cara::Escrito)
                })?;
                cara
            }
            Self::Raiz(_) => Cara::Objeto,
            Self::Varios(..) => Cara::Lista,
            Self::Solto(_) => Cara::Escrito,
        })
    }

    /// O que está escrito, quando não é lista nem registro.
    fn escrito(&self) -> Resposta<Option<String>> {
        if self.cara()? != Cara::Escrito {
            return Ok(None);
        }
        let t = match self {
            Self::Json(t) => match serde_json::from_str(t).map_err(|_| quebrado())? {
                Value::String(t) => t,
                Value::Number(n) => n.to_string().replace('.', ","),
                Value::Bool(b) => if b { "sim" } else { "não" }.to_owned(),
                _ => return Ok(None),
            },
            Self::Xml(t) => {
                let mut s = String::new();
                raso(t, false, |r| {
                    if let Raso::Texto(t) = r {
                        s.push_str(&t);
                    }
                    Ok(true)
                })?;
                s
            }
            Self::Solto(t) => t.clone(),
            _ => return Ok(None),
        };
        Ok(Some(corta(t.trim(), MUDANCA)))
    }

    /// Cada item da lista.
    fn cada(&self, mut f: impl FnMut(Self) -> Resposta<()>) -> Resposta<()> {
        match self {
            Self::Json(t) => {
                let mut parou = None;
                let r = serde_json::Deserializer::from_str(t)
                    .deserialize_seq(Itens(|i| f(Self::Json(i)).map_err(|e| parou = Some(e)).is_ok()));
                match parou {
                    Some(e) => Err(e),
                    None => r.map_err(|_| quebrado()),
                }
            }
            Self::Varios(solto, pai, onde) => {
                if let Some(t) = solto {
                    f(Self::Solto(t.clone()))?;
                }
                onde.iter()
                    .filter_map(|(de, ate)| pai.get(*de as usize..*ate as usize))
                    .try_for_each(|t| f(Self::Xml(t)))
            }
            _ => Ok(()),
        }
    }

    /// Os campos do registro, na ordem do arquivo.
    fn campos(&self) -> Resposta<Campos<'a>> {
        match *self {
            Self::Json(t) => {
                let l =
                    serde_json::Deserializer::from_str(t).deserialize_map(Pares).map_err(|_| quebrado())?;
                l.ok_or_else(cresce_demais)
            }
            Self::Xml(t) => campos_do_xml(t, false),
            Self::Raiz(t) => campos_do_xml(t, true),
            _ => Ok(vec![]),
        }
    }
}

/// Atributo e elemento viram campo, elemento repetido vira lista.
fn campos_do_xml(t: &str, solto: bool) -> Resposta<Campos<'_>> {
    let mut l: Campos<'_> = vec![];
    let mut onde: HashMap<String, usize> = HashMap::new();
    let mut texto = String::new();
    let lugar = |x: &str| {
        let de = x.as_ptr() as usize - t.as_ptr() as usize;
        u32::try_from(de).ok().zip(u32::try_from(de + x.len()).ok()).ok_or_else(cresce_demais)
    };
    raso(t, solto, |r| {
        let (k, v) = match r {
            Raso::Texto(x) => {
                texto.push_str(&x);
                return Ok(true);
            }
            Raso::Atributo(k, v) => (k, Valor::Solto(v)),
            Raso::Filho(k, x) => (k.into_owned(), Valor::Xml(x)),
        };
        if let Some(i) = onde.get(&k) {
            let Valor::Xml(novo) = v else { return Ok(true) };
            let novo = lugar(novo)?;
            match &mut l[*i].1 {
                Valor::Varios(_, _, v) => v.push(novo),
                outro => {
                    let v = match outro {
                        Valor::Xml(x) => Valor::Varios(None, t, vec![lugar(x)?, novo]),
                        Valor::Solto(x) => Valor::Varios(Some(std::mem::take(x)), t, vec![novo]),
                        _ => return Ok(true),
                    };
                    *outro = v;
                }
            }
            return Ok(true);
        }
        if l.len() == CAMPOS_MAX {
            return Err(cresce_demais());
        }
        onde.insert(k.clone(), l.len());
        l.push((Cow::Owned(k), v));
        Ok(true)
    })?;
    let texto = texto.trim();
    if !texto.is_empty() && !solto {
        let v = Valor::Solto(texto.to_owned());
        match onde.get("valor") {
            Some(i) => l[*i].1 = v,
            None => l.push((Cow::Borrowed("valor"), v)),
        }
    }
    Ok(l)
}

impl Montes {
    fn poe(&mut self, nome: &str, pares: &[Par]) -> Resposta<()> {
        let nome = encolhe(nome);
        let i = self.0.iter().position(|m| m.nome == nome).unwrap_or(self.0.len());
        if i == LISTAS_MAX {
            return Err(torto("há listas demais"));
        }
        if i == self.0.len() {
            self.0.push(Monte { nome, ..Monte::default() });
        }
        self.0[i].poe(pares, &mut self.1)
    }

    /// Antes de montar mais um arquivo: ele fica na memória enquanto as listas crescem.
    ///
    /// # Errors
    /// `arquivo_grande` quando os dois juntos não cabem.
    pub fn cabe_mais(&self, letras: usize) -> Resposta<()> {
        if self.1.letras + letras > JUNTO_MAX { Err(cresce_demais()) } else { Ok(()) }
    }

    /// Um registro por vez, e de cada um só o nível que se está lendo.
    ///
    /// # Errors
    /// `arquivo_torto` quando não é JSON de verdade ou a lista passa do tamanho ou do fundo; `arquivo_grande` quando não cabe.
    pub fn abre_json(&mut self, t: &str, nome: &str) -> Resposta<()> {
        // Confere o arquivo todo antes, sem guardar nada: o que vem depois confia nele.
        serde_json::from_str::<IgnoredAny>(t).map_err(|_| quebrado())?;
        self.tudo_ou_nada(|m| m.anda(&Valor::Json(t.trim()), nome, &[], 0))
    }

    /// XML no mesmo desenho do JSON.
    ///
    /// # Errors
    /// `planilha_estragada` quando não é XML de verdade, tem entidade inventada ou é fundo demais.
    pub fn abre_xml(&mut self, t: &str, nome: &str) -> Resposta<()> {
        confere_xml(t)?;
        self.tudo_ou_nada(|m| m.anda(&Valor::Raiz(t), nome, &[], 0))
    }

    /// O arquivo que para no meio não deixa linha nem coluna para trás: ele é recusado, e os outros do pacote seguem.
    fn tudo_ou_nada(&mut self, faz: impl FnOnce(&mut Self) -> Resposta<()>) -> Resposta<()> {
        let antes: Vec<(usize, usize)> = self.0.iter().map(|m| (m.linhas.len(), m.colunas.len())).collect();
        let gasto = (self.1.celulas, self.1.letras);
        let r = faz(self);
        if r.is_err() {
            self.0.truncate(antes.len());
            for (m, (linhas, colunas)) in self.0.iter_mut().zip(antes) {
                m.volta(linhas, colunas);
            }
            (self.1.celulas, self.1.letras) = gasto;
        }
        r
    }

    fn anda(&mut self, v: &Valor<'_>, nome: &str, herda: &[Par], fundo: usize) -> Resposta<()> {
        if fundo > FUNDO {
            return Err(torto("há listas dentro de listas demais"));
        }
        match v.cara()? {
            Cara::Lista => v.cada(|i| match i.cara()? {
                Cara::Lista | Cara::Objeto => self.anda(&i, nome, herda, fundo + 1),
                // `"alergias": ["penicilina"]`: a coluna leva o nome da lista.
                _ => {
                    let Some(t) = i.escrito()? else { return Ok(()) };
                    let mut p = herda.to_vec();
                    p.push((nome.to_owned(), t));
                    self.poe(nome, &p)
                }
            }),
            Cara::Objeto => self.registro(&v.campos()?, nome, herda, fundo),
            _ => Ok(()),
        }
    }

    fn registro(&mut self, o: &Campos<'_>, nome: &str, herda: &[Par], fundo: usize) -> Resposta<()> {
        let caras = o.iter().map(|(_, v)| v.cara()).collect::<Resposta<Vec<_>>>()?;
        let tem_listas = caras.iter().any(|c| matches!(c, Cara::Lista | Cara::Objeto));
        let gente = e_gente(o, nome);
        let so_embrulho = !caras.contains(&Cara::Escrito);
        // `{"versao": 2, "pacientes": [...]}` ou `<pacientes><paciente>`: a folha de rosto não é registro de ninguém.
        if so_embrulho || (fundo == 0 && tem_listas && !gente) {
            return o.iter().try_for_each(|(k, v)| self.anda(v, k, herda, fundo + 1));
        }
        let (mut pares, mut filhos) = (herda.to_vec(), Campos::new());
        let mut letras = 0;
        let mut poe = |pares: &mut Vec<Par>, k: String, t: String| {
            letras += t.len();
            poe_par(pares, k, t);
            if pares.len() > COLUNAS_MAX {
                Err(torto("há colunas demais"))
            } else if letras > LINHA_MAX {
                Err(linha_grande())
            } else {
                Ok(())
            }
        };
        for ((k, v), cara) in o.iter().zip(&caras) {
            match cara {
                Cara::Escrito => {
                    if let Some(t) = v.escrito()? {
                        poe(&mut pares, encolhe(k), t)?;
                    }
                }
                Cara::Objeto => {
                    let d = v.campos()?;
                    let caras = d.iter().map(|(_, v)| v.cara()).collect::<Resposta<Vec<_>>>()?;
                    if !caras.contains(&Cara::Escrito) {
                        filhos.push((k.clone(), v.clone()));
                        continue;
                    }
                    let pessoa = matches!(limpo(k).as_str(), "paciente" | "cliente" | "patient");
                    for ((sub, x), cara) in d.into_iter().zip(caras) {
                        if cara == Cara::Nada {
                            continue;
                        }
                        let Some(t) = x.escrito()? else {
                            filhos.push((sub, x));
                            continue;
                        };
                        let c = match (pessoa, limpo(&sub).as_str()) {
                            (true, "id" | "codigo" | "prontuario") => "Código do paciente".into(),
                            (_, "nome" | "name" | "descricao" | "valor" | "text") => encolhe(k),
                            _ => encolhe(&format!("{} {}", encolhe(k), encolhe(&sub))),
                        };
                        poe(&mut pares, c, t)?;
                    }
                }
                Cara::Lista => filhos.push((k.clone(), v.clone())),
                Cara::Nada => {}
            }
        }
        let mut herda = herda.to_vec();
        let acha = |nomes: &[&str]| {
            o.iter().find(|(k, _)| nomes.contains(&limpo(k).as_str())).map_or(Ok(None), |(_, v)| v.escrito())
        };
        if gente {
            herda.clear();
            for (c, nomes) in [
                ("Código do paciente", &["id", "codigo", "pac id", "prontuario", "id paciente"][..]),
                ("Paciente", &["nome", "nome completo", "name", "paciente"]),
                ("CPF do paciente", &["cpf"]),
            ] {
                herda.extend(acha(nomes)?.map(|v| (c.to_owned(), v)));
            }
        } else {
            // O filho sem data nem autor é da mesma hora e da mesma mão que o pai.
            for (c, nomes) in
                [("Data", &["data", "date", "data hora"][..]), ("Profissional", &["profissional", "medico"])]
            {
                if !herda.iter().any(|h| h.0 == c) {
                    herda.extend(acha(nomes)?.map(|v| (c.to_owned(), v)));
                }
            }
        }
        let dono = if gente && fundo == 0 { "pacientes" } else { nome };
        self.poe(dono, &pares)?;
        // Os filhos podem ser muitos: o pai já entrou, e sai da memória antes deles.
        drop(pares);
        filhos.iter().try_for_each(|(k, v)| self.anda(v, k, &herda, fundo + 1))
    }
}

fn quebrado() -> Erro {
    torto("o JSON está quebrado")
}

/// Passa pelos itens de uma lista sem guardar nenhum. A função devolve `false` para parar.
struct Itens<F>(F);
impl<'de, F: FnMut(&'de str) -> bool> Visitor<'de> for Itens<F> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("uma lista")
    }
    fn visit_seq<A: SeqAccess<'de>>(mut self, mut l: A) -> Result<(), A::Error> {
        while let Some(i) = l.next_element::<&RawValue>()? {
            if !(self.0)(i.get()) {
                return Err(serde::de::Error::custom("parou"));
            }
        }
        Ok(())
    }
}

/// Os campos de um objeto na ordem do arquivo, cada valor ainda por abrir. `None` quando há campos demais.
struct Pares;
impl<'de> Visitor<'de> for Pares {
    type Value = Option<Campos<'de>>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("um objeto")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
        let mut l = vec![];
        while let Some((k, v)) = m.next_entry::<String, &RawValue>()? {
            if l.len() == CAMPOS_MAX {
                while m.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                return Ok(None);
            }
            let k = if k.len() > NOME_MAX { encolhe(&k) } else { k };
            l.push((Cow::Owned(k), Valor::Json(v.get())));
        }
        Ok(Some(l))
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

fn e_gente(o: &Campos<'_>, nome: &str) -> bool {
    let tem = |n: &[&str]| o.iter().any(|(k, _)| n.contains(&limpo(k).as_str()));
    let nome = limpo(nome);
    tem(&["nome", "nome completo", "name"])
        && (nome.starts_with("paciente")
            || nome.starts_with("cliente")
            || tem(&["cpf", "nascimento", "data nascimento", "data de nascimento", "birthdate"]))
}

/// Lê o XML inteiro sem guardar nada: diz se fecha, se não é fundo demais e se não traz entidade inventada.
fn confere_xml(t: &str) -> Resposta<()> {
    let (mut fundo, mut algum) = (0, false);
    percorre(t.as_bytes(), true, |p| {
        match p {
            Pedaco::Abre(_) if fundo == FUNDO * 2 => {
                return Err(torto("há elementos dentro de elementos demais"));
            }
            Pedaco::Abre(_) => (fundo, algum) = (fundo + 1, true),
            Pedaco::Fecha(_) if fundo == 0 => return Err(torto("o XML não fecha")),
            Pedaco::Fecha(_) => fundo -= 1,
            Pedaco::Texto(_) => {}
        }
        Ok(true)
    })?;
    if fundo == 0 && algum { Ok(()) } else { Err(torto("o XML está pela metade")) }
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
    let igual = |i: usize, m: &str| {
        t.as_bytes().get(i..i + m.len()).is_some_and(|x| x.eq_ignore_ascii_case(m.as_bytes()))
    };
    t.match_indices('<').map(|x| x.0).find(|i| marcas.iter().any(|m| igual(*i, m)))
}

/// A tabela em HTML com nome de `.xls`.
///
/// # Errors
/// O que `f` devolver.
pub fn do_html(t: &str, f: &mut dyn FnMut(i32, Vec<String>) -> Resposta<()>) -> Resposta<()> {
    let (mut n, mut onde) = (0, primeira(t, &["<tr"]));
    while let Some(comeco) = onde {
        let proxima = primeira(&t[comeco + 3..], &["<tr"]).map(|j| comeco + 3 + j);
        let fim = proxima.unwrap_or(t.len());
        let (mut linha, mut p, mut letras) = (vec![], comeco, 0);
        while let Some(c) = primeira(&t[p..fim], &["<td", "<th"]) {
            let abre = p + c;
            let Some(dentro) = t[abre..fim].find('>').map(|j| abre + j + 1) else { break };
            let fecha =
                primeira(&t[dentro..fim], &["</td", "</th", "<td", "<th"]).map_or(fim, |j| dentro + j);
            if linha.len() < COLUNAS_MAX {
                let v = corta(sem_html(&t[dentro..fecha]).replace('\n', " ").trim(), MUDANCA);
                letras += v.len();
                if letras > LINHA_MAX {
                    return Err(linha_grande());
                }
                linha.push(v);
            }
            p = fecha.max(dentro);
        }
        n += 1;
        if !linha.is_empty() {
            f(n, linha)?;
        }
        onde = proxima;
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

/// Linha comprida quebrada com um espaço na frente volta a ser uma só. Vale para contato e calendário. No formato antigo
/// de contato a linha dobra com `=` no fim, e a de foto só acaba com ele.
fn desdobra(t: &str, com_igual: bool) -> impl Iterator<Item = Cow<'_, str>> {
    let mut l = t.lines().peekable();
    std::iter::from_fn(move || {
        let mut x = Cow::Borrowed(l.next()?);
        loop {
            let igual = com_igual && x.ends_with('=') && x.contains("QUOTED-PRINTABLE");
            let Some(mais) = l.next_if(|p| igual || p.starts_with([' ', '\t'])) else { return Some(x) };
            if igual {
                x.to_mut().pop();
            }
            if x.len() < DOBRA_MAX {
                x.to_mut().push_str(if igual { mais } else { &mais[1..] });
            }
        }
    })
}

/// `TEL;TYPE=CELL:+55 11...` em nome, parâmetros e valor.
fn propriedade(l: &str) -> Option<(String, String, String)> {
    let mut aspas = false;
    let i = l.char_indices().find(|(_, c)| {
        aspas ^= *c == '"';
        *c == ':' && !aspas
    })?;
    let (nome, valor) = (&l[..i.0], &l[i.0 + 1..]);
    if l.len() > DOBRA_MAX {
        return None;
    }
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
pub fn do_vcf(t: &str, m: &mut Montes) -> Resposta<()> {
    m.tudo_ou_nada(|m| contatos(t, m))
}

fn contatos(t: &str, m: &mut Montes) -> Resposta<()> {
    let mut p: Vec<Par> = vec![];
    for l in desdobra(t, true) {
        let Some((n, par, v)) = propriedade(&l) else { continue };
        let v = if par.contains("QUOTED-PRINTABLE") { sem_qp(&v) } else { v };
        let v = solta(&v);
        match n.as_str() {
            "BEGIN" => p = vec![],
            "END" if !p.is_empty() => m.poe("contatos", &std::mem::take(&mut p))?,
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
    Ok(())
}

/// `19800201` ou `1980-02-01T00:00:00Z`.
fn dia_junto(v: &str) -> Option<String> {
    let d: String = v.chars().take(10).filter(char::is_ascii_digit).collect();
    (d.len() == 8).then(|| format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..]))
}

#[derive(Default)]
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
/// `fuso` são os minutos de diferença de hoje. Calendário sem nome dentro fica com `arquivo`, que costuma ser o da agenda.
///
/// # Errors
/// `arquivo_grande` quando os compromissos repetidos não cabem na memória.
pub fn do_ics(t: &str, fuso: i64, hoje: Date, arquivo: &str, m: &mut Montes) -> Resposta<()> {
    // O nome do calendário e o que foi mudado sozinho podem vir depois do compromisso: uma volta só para achar os dois.
    let (mut dono, mut mudados) = (String::new(), HashSet::new());
    eventos(t, fuso, &mut |n| dono = n, &mut |e| {
        if let Some(q) = e.no_lugar {
            mudados.insert((e.uid, q));
        }
        if mudados.len() > MUDADOS_MAX { Err(cresce_demais()) } else { Ok(()) }
    })?;
    if dono.is_empty() {
        arquivo.clone_into(&mut dono);
    }
    m.tudo_ou_nada(|m| eventos(t, fuso, &mut |_| {}, &mut |e| marca(&e, hoje, &dono, &mudados, m)))
}

fn eventos(
    t: &str,
    fuso: i64,
    nome: &mut dyn FnMut(String),
    f: &mut dyn FnMut(Evento) -> Resposta<()>,
) -> Resposta<()> {
    let (mut e, mut dentro) = (Evento::default(), 0);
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
    let curta = |v: &str| corta(&solta(v), MUDANCA);
    for l in desdobra(t, false) {
        let Some((n, par, v)) = propriedade(&l) else { continue };
        match (n.as_str(), dentro) {
            ("BEGIN", 0) if v == "VEVENT" => (e, dentro) = (Evento::default(), 1),
            // Alarme dentro do compromisso tem descrição e duração próprias, que não são dele.
            ("BEGIN", d) if d > 0 => dentro += 1,
            ("END", 1) => {
                f(std::mem::take(&mut e))?;
                dentro = 0;
            }
            ("END", d) if d > 1 => dentro -= 1,
            ("X-WR-CALNAME", _) => nome(encolhe(&solta(&v))),
            ("DTSTART", 1) => {
                if let Some((q, todo)) = hora(&par, &v) {
                    (e.comeco, e.o_dia_todo) = (Some(q), todo);
                }
            }
            ("DTEND", 1) => e.fim = hora(&par, &v).map(|x| x.0),
            ("DURATION", 1) => e.dura = duracao(&v),
            ("SUMMARY", 1) => e.titulo = curta(&v),
            ("DESCRIPTION", 1) => e.nota = sem_html(&curta(&v)),
            ("LOCATION", 1) => e.onde = curta(&v),
            ("STATUS", 1) => e.situacao = v,
            ("UID", 1) => e.uid = encolhe(&v),
            ("RRULE", 1) => e.regra = v,
            ("EXDATE", 1) => {
                let cabem = TIRADOS_MAX.saturating_sub(e.tirados.len());
                e.tirados.extend(v.split(',').take(cabem).filter_map(|x| hora(&par, x)).map(|x| x.0));
            }
            ("RECURRENCE-ID", 1) => e.no_lugar = hora(&par, &v).map(|x| x.0),
            // Só interessa quando é um convidado só.
            ("ATTENDEE", 1) if e.convidado.len() < 2 => {
                e.convidado.push(encolhe(&v.to_lowercase().replace("mailto:", "")));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Cada dia em que o compromisso acontece vira uma linha.
fn marca(
    e: &Evento,
    hoje: Date,
    dono: &str,
    mudados: &HashSet<(String, PrimitiveDateTime)>,
    m: &mut Montes,
) -> Resposta<()> {
    let Some(comeco) = e.comeco else { return Ok(()) };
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
        let hora = if e.o_dia_todo { String::new() } else { format!("{:02}:{:02}", q.hour(), q.minute()) };
        let v = [
            q.date().to_string(),
            hora,
            minutos.filter(|_| !e.o_dia_todo).map(|m| m.to_string()).unwrap_or_default(),
            quem.clone(),
            fone.clone(),
            e.convidado.first().filter(|_| e.convidado.len() == 1).cloned().unwrap_or_default(),
            dono.to_owned(),
            tipo.clone(),
            situacao.into(),
            e.nota.clone(),
            e.onde.clone(),
        ];
        let pares: Vec<Par> = COLUNAS_ICS.iter().map(|c| (*c).to_owned()).zip(v).collect();
        m.poe("agenda", &pares)?;
    }
    Ok(())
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
                .take(64)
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
        m.abre_json(&v.to_string(), nome).unwrap();
        m
    }
    fn do_xml(t: &str) -> Resposta<Montes> {
        let mut m = Montes::default();
        m.abre_xml(t, "arquivo").map(|()| m)
    }
    fn linhas(m: &Monte) -> Vec<Vec<String>> {
        m.linhas().collect()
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
        assert_eq!(linhas(p), [["529.982.247-25", "Santos", "das Flores", "42", "Ana Souza"]]);
        let a = monte(&m, "alergias");
        assert_eq!(a.colunas, ["Código do paciente", "Paciente", "CPF do paciente", "alergias"]);
        assert_eq!(linhas(a)[0][3], "Dipirona");
        let t = monte(&m, "atendimentos");
        assert_eq!(linhas(t)[0][3..], ["2020-01-02", "Dr. Rui", "Tosse"]);
        // O filho sem data herda a do pai.
        let x = monte(&m, "medidas");
        assert!(linhas(x)[0].contains(&"2020-01-02".to_owned()) && linhas(x)[0].contains(&"70,5".to_owned()));
        // Fundo demais não derruba.
        let mut fundo = json!([1]);
        for _ in 0..40 {
            fundo = json!([fundo]);
        }
        assert!(Montes::default().abre_json(&fundo.to_string(), "x").is_err());
    }

    /// A lista que sai do arquivo, seja qual for o embrulho em volta dela.
    #[test]
    fn json_em_todo_embrulho() {
        for (t, sai) in [
            (
                r#"[{"cpf":"1","nome":"Ana","alergias":["Dipirona"]}, {"cpf":"2","nome":"Bia"}, 7, "solto", null, [1]]"#,
                "arquivo:cpf|nome|arquivo/1|Ana/2|Bia/||7/||solto/||1 alergias:Paciente|CPF do paciente|alergias/Ana|1|Dipirona",
            ),
            (
                r#"{"pacientes":[{"id":1,"nome":"Ana","visitas":[{"data":"2020-01-02","texto":"Tosse"}]}],"versao":2}"#,
                "pacientes:id|nome/1|Ana visitas:Código do paciente|Paciente|data|texto/1|Ana|2020-01-02|Tosse",
            ),
            (r#"{"dados":{"pacientes":[{"id":1,"nome":"Ana"}]}, "nada": null}"#, "pacientes:id|nome/1|Ana"),
            (
                r#"{"alergias":["Dipirona"],"cpf":"1","nome":"Ana"}"#,
                "pacientes:cpf|nome/1|Ana alergias:Paciente|CPF do paciente|alergias/Ana|1|Dipirona",
            ),
            (r#"{"a":1,"b":"dois"}"#, "arquivo:a|b/1|dois"),
            (r#"{"id":1,"listas":{"a":[1,2],"b":{"c":3.50}}}"#, "a:a/1/2 b:c/3,5"),
            (
                r#"{"dados":{"clinica":"X","pacientes":[{"id":1,"nome":"Ana"}]}}"#,
                "dados:clinica/X pacientes:id|nome/1|Ana",
            ),
            ("[]", ""),
            ("{}", ""),
            ("3", ""),
        ] {
            let mut m = Montes::default();
            m.abre_json(t, "arquivo").unwrap();
            let v: Vec<String> =
                m.0.iter()
                    .map(|x| {
                        let l: String = x.linhas().map(|l| format!("/{}", l.join("|"))).collect();
                        format!("{}:{}{l}", x.nome, x.colunas.join("|"))
                    })
                    .collect();
            assert_eq!(v.join(" "), sai, "{t}");
        }
        for ruim in ["", "[1", "{\"a\":}", "[1] 2", "[{\"a\":1,}]"] {
            assert!(Montes::default().abre_json(ruim, "x").is_err(), "{ruim}");
        }
    }

    /// Uma pessoa com dois milhões de itens ocupa o mesmo que dois milhões de pessoas: um item por vez.
    #[test]
    fn um_registro_enorme_nao_se_abre_inteiro() {
        let itens = r#"{"a":1},"#.repeat(2_000_000);
        let t = format!(r#"[{{"id":1,"nome":"Ana","evolucoes":[{itens}{{"a":1}}]}}]"#);
        let mut m = Montes::default();
        assert!(m.abre_json(&t, "x").is_err() && m.0.is_empty());
        let x = format!("<r><p><id>1</id><nome>Ana</nome>{}</p></r>", "<e><a>1</a></e>".repeat(2_100_000));
        assert!(m.abre_xml(&x, "x").is_err() && m.0.is_empty());
        // Texto que não cabe numa linha, e nome de coluna que não acaba.
        let longo = format!(r#"[{{{}"b":1}}]"#, format!(r#""c%":"{}","#, "x".repeat(299_999)).repeat(20));
        let longo =
            longo.split('%').enumerate().map(|(i, p)| if i == 0 { p.to_owned() } else { format!("{i}{p}") });
        assert!(matches!(
            m.abre_json(&longo.collect::<String>(), "x"),
            Err(Erro::Invalido { codigo: "linha_grande", .. })
        ));
        m.abre_json(&format!(r#"[{{"{}":"{}"}}]"#, "k".repeat(1 << 20), "x".repeat(400_000)), "x").unwrap();
        assert_eq!(m.0[0].colunas[0].len(), NOME_MAX);
        assert!(linhas(&m.0[0])[0][0].ends_with("passava de 300 mil letras.]"));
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
        let m = do_xml(x).unwrap();
        assert_eq!(linhas(monte(&m, "paciente")), [["7", "João & Cia"]]);
        let e = monte(&m, "evolucao");
        assert_eq!(e.colunas, ["Código do paciente", "Paciente", "data", "valor"]);
        assert_eq!(linhas(e)[1], ["7", "João & Cia", "03/02/2020", "Alta"]);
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
        let mut m = Montes::default();
        do_vcf(
            "BEGIN:VCARD\r\nVERSION:2.1\r\nN;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:Souza;Jo=C3=A3o;;;\r\nTEL;CELL:+55 11 90000-0000\r\nTEL;HOME:1133334444\r\nBDAY:19800201\r\nEND:VCARD\r\nBEGIN:VCARD\r\nFN:Bia Lima\r\nitem1.EMAIL:bia@x.exemplo\r\nNOTE:prefere\r\n  manhã\r\nEND:VCARD\r\n",
            &mut m,
        ).unwrap();
        let (m, l) = (&m.0[0], linhas(&m.0[0]));
        assert_eq!(m.colunas, ["Nome", "Telefone", "Telefone 2", "Nascimento", "E-mail", "Observação"]);
        assert_eq!(l[0], ["João Souza", "+55 11 90000-0000", "1133334444", "1980-02-01"]);
        assert_eq!((l[1][0].as_str(), l[1][5].as_str()), ("Bia Lima", "prefere manhã"));
    }

    #[test]
    fn calendario_com_repeticao() {
        let i = "BEGIN:VCALENDAR\nX-WR-CALNAME:Dra. Marina\nBEGIN:VEVENT\nUID:1\nDTSTART;TZID=America/Sao_Paulo:20261221T103000\nDTEND;TZID=America/Sao_Paulo:20261221T110000\nRRULE:FREQ=WEEKLY;COUNT=4;BYDAY=MO,WE\nEXDATE;TZID=America/Sao_Paulo:20261223T103000\nSUMMARY:Ana Souza - Retorno\nDESCRIPTION:Tel (11) 90000-0000\nBEGIN:VALARM\nDESCRIPTION:aviso\nEND:VALARM\nEND:VEVENT\nBEGIN:VEVENT\nUID:1\nRECURRENCE-ID;TZID=America/Sao_Paulo:20261228T103000\nDTSTART;TZID=America/Sao_Paulo:20261229T140000\nDURATION:PT45M\nSUMMARY:Ana Souza\nEND:VEVENT\nBEGIN:VEVENT\nUID:2\nDTSTART:20261222T130000Z\nDTEND:20261222T133000Z\nSUMMARY:Consulta Bia Lima\nSTATUS:CANCELLED\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20261225\nSUMMARY:Natal\nEND:VEVENT\nEND:VCALENDAR";
        let mut m = Montes::default();
        do_ics(i, -180, date!(2026 - 12 - 21), "arquivo", &mut m).unwrap();
        let l = linhas(&m.0[0]);
        let v: Vec<String> =
            l.iter().map(|l| format!("{} {} {} {} {}", l[0], l[1], l[2], l[3], l[7])).collect();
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
            (l[0][4].as_str(), l[0][6].as_str(), l[3][8].as_str()),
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
