//! Abre a planilha que a pessoa mandou e devolve só texto, linha a linha. Serve a quem importa cadastro e a quem lê
//! o extrato da conta. Tudo aqui desconfia do arquivo: tamanho
//! aberto, quantidade de linhas, de colunas e de letras têm teto, e nada do que está escrito nele é executado.

use std::fmt::Write as _;
use std::{
    borrow::Cow,
    cell::Cell,
    io::{BufRead, BufReader, Cursor, Read, Seek, SeekFrom},
    rc::Rc,
};

use nucleo::{Erro, Resposta};
use quick_xml::{
    XmlVersion,
    events::{BytesRef, BytesStart, Event},
    reader::Reader,
};
use zip::ZipArchive;

/// Bytes de uma linha: treze textos dos maiores que cabem numa célula.
pub const LINHA_MAX: usize = 4 << 20;
/// Até onde se lê. O que passa disso não é cadastro, é arquivo feito para derrubar.
#[derive(Clone, Copy)]
pub struct Limites {
    pub linhas: usize,
    pub colunas: usize,
    /// Letras de uma célula.
    pub celula: usize,
    /// Bytes de uma linha inteira. Ela é montada de uma vez, e é o que mais gasta memória de tudo que se lê aos poucos.
    linha: usize,
    /// Bytes abertos de cada peça da planilha. Um arquivo de 10 MB feito de zeros se abre em 10 GB: aqui ele para.
    aberto: u64,
    textos: u64,
    /// Bytes de tudo que a planilha vira depois de montada, somando os textos e as células de todas as linhas. A célula
    /// aponta para o texto pelo número, e um texto só apontado um milhão de vezes cabe em 80 KB de arquivo.
    montado: u64,
    /// O corte fica escrito no fim da célula: texto de saúde não perde o resto calado.
    avisa_corte: bool,
}
pub const SOLTA: Limites = Limites {
    linhas: 20_000,
    colunas: 60,
    celula: 300_000,
    linha: LINHA_MAX,
    aberto: 120 << 20,
    textos: 40 << 20,
    montado: 64 << 20,
    avisa_corte: true,
};
/// A mudança traz o prontuário inteiro: mais linhas, e texto comprido.
pub const MUDANCA: Limites = Limites {
    linhas: 500_000,
    colunas: 250,
    celula: 300_000,
    linha: LINHA_MAX,
    aberto: 1 << 30,
    textos: 200 << 20,
    montado: 2 << 30,
    avisa_corte: true,
};
#[cfg(test)]
const LINHAS_MAX: usize = SOLTA.linhas;
const PECAS_MAX: usize = 2000;

#[cfg(test)]
pub type Tabela = Vec<Vec<String>>;
/// Cada linha com o número que ela tem no Excel: é por ele que a pessoa acha o erro.
pub type Numerada = Vec<(i32, Vec<String>)>;

fn abas_demais() -> Erro {
    Erro::invalido(
        "planilha_grande",
        "Esta planilha tem abas demais para ler de uma vez. Divida em mais de um arquivo e mande um de cada vez.",
    )
}
fn estragado() -> Erro {
    Erro::invalido("planilha_estragada", "Não consegui abrir este arquivo. Salve de novo em XLSX ou CSV.")
}
fn grande() -> Erro {
    Erro::invalido("planilha_grande", "A planilha passa de 20 mil linhas ou 60 colunas. Divida em partes.")
}

/// Uma linha só com texto demais.
#[must_use]
pub fn linha_grande() -> Erro {
    Erro::invalido("linha_grande", "Uma linha só passa de 4 MB de texto. Divida esse texto e envie de novo.")
}

/// Textos um atrás do outro numa peça só. Guardado solto, cada um custa dezenas de bytes além das letras: quatro milhões
/// de células curtas não cabem na memória.
#[derive(Default)]
pub struct Juntos {
    texto: String,
    fins: Vec<u32>,
}
/// Daqui para cima a peça pede de uma vez o lugar todo que pode usar. Crescer dobrando copiaria tudo, com as duas na
/// memória; lugar pedido e não usado não gasta.
const PEDE_TUDO: usize = 4 << 20;
impl Juntos {
    /// `teto` é até onde a peça inteira pode crescer.
    pub fn poe(&mut self, t: &str, teto: usize) {
        if self.texto.capacity() < self.texto.len() + t.len() && self.texto.len() + t.len() > PEDE_TUDO {
            self.texto.reserve_exact(teto.max(self.texto.len() + t.len()) - self.texto.len());
        }
        self.texto.push_str(t);
        self.fins.push(u32::try_from(self.texto.len()).unwrap_or(u32::MAX));
    }
    #[must_use]
    pub fn get(&self, i: usize) -> Option<&str> {
        let fim = *self.fins.get(i)? as usize;
        let comeco = i.checked_sub(1).map_or(0, |i| self.fins[i] as usize);
        self.texto.get(comeco..fim)
    }
    #[must_use]
    pub const fn len(&self) -> usize {
        self.fins.len()
    }
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.fins.is_empty()
    }
    #[must_use]
    pub const fn letras(&self) -> usize {
        self.texto.len()
    }
    /// Volta a ter só os `n` primeiros.
    pub fn volta(&mut self, n: usize) {
        self.fins.truncate(n);
        self.texto.truncate(self.fins.last().map_or(0, |f| *f as usize));
    }
}

/// A lista de tudo que há no pacote vai inteira para a memória, antes de dar para contar. Sessenta mil arquivos com nome
/// comprido cabem aqui.
const INDICE_MAX: u64 = 16 << 20;
/// Conta o que se lê enquanto o índice do pacote se abre.
pub struct Contido<R> {
    de: R,
    resta: Rc<Cell<u64>>,
}
impl<R: Read> Read for Contido<R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.de.read(b)?;
        self.resta.set(self.resta.get().checked_sub(n as u64).ok_or(std::io::ErrorKind::FileTooLarge)?);
        Ok(n)
    }
}
impl<R: Seek> Seek for Contido<R> {
    fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> {
        self.de.seek(p)
    }
}
/// Abre o pacote sem confiar em quantas peças ele diz que tem. `None` quando não é pacote, está quebrado ou tem peças demais.
pub fn pacote<R: Read + Seek>(de: R) -> Option<ZipArchive<Contido<R>>> {
    let resta = Rc::new(Cell::new(INDICE_MAX));
    let z = ZipArchive::new(Contido { de, resta: resta.clone() }).ok()?;
    resta.set(u64::MAX);
    Some(z)
}

/// A célula guardada custa mais do que as letras dela: o endereço, o tamanho e a folga da memória.
const CELULA_CUSTA: u64 = 32;

/// O que já foi montado, somado enquanto se lê: quem passa do teto para na hora, antes de a linha ir para a memória.
struct Montado {
    resta: u64,
    lim: Limites,
    /// Texto comprido que veio de novo para a lista, apontado pelo número: quase não ocupa o arquivo, e ocupa o banco.
    repetido: u64,
}
/// Nome, cidade e situação se repetem à vontade. Daqui para cima é evolução, e a mesma não aparece mil vezes.
const COMPRIDO: usize = 4096;
const REPETIDO_MAX: u64 = 64 << 20;
impl Montado {
    const fn novo(lim: Limites) -> Self {
        Self { resta: lim.montado, lim, repetido: 0 }
    }
    fn soma(&mut self, letras: usize, celulas: usize) -> Resposta<()> {
        let peso = letras as u64 + celulas as u64 * CELULA_CUSTA;
        self.resta = self.resta.checked_sub(peso).ok_or_else(|| self.lim.pesada())?;
        Ok(())
    }
    fn aponta(&mut self, t: &str, guardados: usize) -> Resposta<()> {
        if t.len() > COMPRIDO {
            self.repetido += t.len() as u64;
            if self.repetido > guardados as u64 + REPETIDO_MAX {
                return Err(Erro::invalido(
                    "planilha_grande",
                    "Esta planilha repete o mesmo texto comprido vezes demais. Tire as repetições e envie de novo.",
                ));
            }
        }
        Ok(())
    }
    fn linha(&mut self, l: &[String]) -> Resposta<()> {
        self.soma(l.iter().map(String::len).sum(), l.len())
    }
}

impl Limites {
    fn pesada(self) -> Erro {
        let mb = self.montado >> 20;
        Erro::invalido(
            "planilha_grande",
            format!(
                "Esta planilha passa de {mb} MB depois de aberta. Tire as colunas que não precisa ou divida em partes."
            ),
        )
    }
    fn grande(self) -> Erro {
        if self.linhas == SOLTA.linhas {
            return grande();
        }
        Erro::invalido(
            "planilha_grande",
            "Esta lista passa de 500 mil linhas ou 250 colunas. Divida em partes.",
        )
    }
}

/// Pelo começo do arquivo, nunca pelo nome.
///
/// # Errors
/// `planilha_estragada`, `planilha_grande` ou `planilha_vazia`.
pub fn le(bytes: &[u8]) -> Resposta<Numerada> {
    let mut t: Numerada = vec![];
    if bytes.starts_with(b"PK\x03\x04") {
        let mut z = pacote(Cursor::new(bytes)).ok_or_else(estragado)?;
        do_xlsx(&mut z, SOLTA, true, &mut |p| {
            if let Peca::Linha(n, l) = p {
                t.push((n, l));
            }
            Ok(())
        })?;
    } else if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        return Err(Erro::invalido("planilha_antiga", "Este é o Excel antigo. Salve como XLSX ou CSV."));
    } else if e_pagina(bytes) {
        return Err(Erro::invalido(
            "planilha_antiga",
            "Este arquivo é uma página com nome de Excel. Abra no Excel e salve como XLSX.",
        ));
    } else if bytes.starts_with(b"%PDF")
        || !bytes.starts_with(&[0xFF, 0xFE])
            && !bytes.starts_with(&[0xFE, 0xFF])
            && bytes.iter().take(4096).any(|b| *b == 0)
    {
        return Err(estragado());
    } else {
        do_csv(bytes, SOLTA, &mut |n, l| {
            t.push((n, l));
            Ok(())
        })?;
    }
    cheia(t)
}

/// Sistema antigo salva uma página da internet e chama de `.xls`.
fn e_pagina(b: &[u8]) -> bool {
    let t = texto(&b[..b.len().min(512)]).trim_start_matches('\u{feff}').trim_start().to_lowercase();
    ["<html", "<table", "<!doctype", "<?xml", "<meta", "<style"].iter().any(|x| t.starts_with(x))
}

/// Uma folha da planilha. A escondida vem só com o nome, e a que passa do limite diz por quê.
pub struct Aba {
    pub nome: String,
    pub escondida: bool,
    pub linhas: Resposta<Numerada>,
}

/// Todas as folhas, na ordem. Arquivo de texto é uma folha só, sem nome.
///
/// # Errors
/// As mesmas de `le`, quando nenhuma folha serve.
pub fn abas(bytes: &[u8]) -> Resposta<Vec<Aba>> {
    if !bytes.starts_with(b"PK\x03\x04") {
        return Ok(vec![Aba { nome: String::new(), escondida: false, linhas: Ok(le(bytes)?) }]);
    }
    let mut z = pacote(Cursor::new(bytes)).ok_or_else(estragado)?;
    let Livro { folhas, de_1904 } = livro(&mut z)?;
    let formatos = le_formatos(&mut z)?;
    let mut montado = Montado::novo(SOLTA);
    let textos = le_textos(&mut z, SOLTA, &mut montado)?;
    let mut sai = vec![];
    for f in folhas.into_iter().filter(|f| f.caminho.is_empty() || f.caminho.contains("worksheets/")) {
        let mut t: Numerada = vec![];
        let linhas = if f.escondida {
            Ok(vec![])
        } else {
            folha(&mut z, &f.caminho, (&formatos, &textos, de_1904), &mut montado, &mut |p| {
                if let Peca::Linha(n, l) = p {
                    t.push((n, l));
                }
                Ok(())
            })
            .and_then(|()| cheia(t))
        };
        sai.push(Aba { nome: f.nome, escondida: f.escondida, linhas });
    }
    if !sai.iter().any(|a| !a.escondida && a.linhas.is_ok()) {
        return Err(sai.into_iter().find_map(|a| a.linhas.err()).unwrap_or_else(vazia));
    }
    Ok(sai)
}

fn vazia() -> Erro {
    Erro::invalido("planilha_vazia", "Esta planilha não tem nenhuma linha preenchida.")
}

/// Linha toda vazia não conta, nem coluna vazia no fim.
fn cheia(mut t: Numerada) -> Resposta<Numerada> {
    t.retain(|l| l.1.iter().any(|c| !c.is_empty()));
    let largura = t.iter().filter_map(|l| l.1.iter().rposition(|c| !c.is_empty())).max().map_or(0, |n| n + 1);
    for (_, l) in &mut t {
        l.resize(largura, String::new());
    }
    if t.is_empty() { Err(vazia()) } else { Ok(t) }
}

/// UTF-8 quando é UTF-8 de verdade. Senão, o que o Excel brasileiro salva: Windows-1252.
#[must_use]
pub fn texto(bytes: &[u8]) -> String {
    let b = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    std::str::from_utf8(b).map_or_else(|_| do_windows(b), str::to_owned)
}

/// O mesmo que `texto`, sem uma segunda cópia na memória quando o arquivo já é UTF-8.
#[must_use]
pub fn texto_de(mut bytes: Vec<u8>) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        bytes.drain(..3);
    }
    String::from_utf8(bytes).unwrap_or_else(|e| do_windows(e.as_bytes()))
}

fn do_windows(b: &[u8]) -> String {
    // Entre 0x80 e 0x9F o Windows põe aspas, traço e euro onde o Latin-1 não tem nada.
    const MEIO: [char; 32] = [
        '€', ' ', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', ' ', 'Ž', ' ', ' ', '‘', '’', '“',
        '”', '•', '–', '\u{2014}', '˜', '™', 'š', '›', 'œ', ' ', 'ž', 'Ÿ',
    ];
    let letra = |b: &u8| if (0x80..0xA0).contains(b) { MEIO[usize::from(b - 0x80)] } else { char::from(*b) };
    // O tamanho certo antes: crescer no meio do caminho poria duas cópias na memória.
    let mut t = String::with_capacity(b.iter().map(|b| letra(b).len_utf8()).sum());
    t.extend(b.iter().map(letra));
    t
}

/// O separador que mais aparece fora de aspas nas primeiras linhas, e do mesmo jeito em mais delas. A primeira pode ser
/// só o título, então ela não manda sozinha.
fn separador(t: &str) -> char {
    let amostra: String = t.chars().take(20_000).collect();
    let conta = |sep: char| {
        let (mut dentro, mut n, mut linhas) = (false, 0usize, vec![]);
        for c in amostra.chars() {
            match c {
                '"' => dentro = !dentro,
                '\n' if !dentro => {
                    linhas.push(n);
                    n = 0;
                }
                c if c == sep && !dentro => n += 1,
                _ => {}
            }
        }
        linhas.push(n);
        linhas.truncate(40);
        linhas
            .iter()
            .filter(|l| **l > 0)
            .fold((0, 0), |melhor, l| melhor.max((linhas.iter().filter(|x| *x == l).count(), *l)))
    };
    [';', ',', '\t', '|'].into_iter().max_by_key(|s| (conta(*s), *s == ';')).unwrap_or(';')
}

fn poe(linha: &mut Vec<String>, celula: &str, lim: Limites) -> Resposta<()> {
    let limpa = celula.trim();
    if linha.len() >= lim.colunas {
        // Vírgula sobrando no fim da linha é comum: só reclama se houver algo escrito.
        return if limpa.is_empty() { Ok(()) } else { Err(lim.grande()) };
    }
    linha.push(corta(limpa, lim));
    Ok(())
}

/// Uma célula no tamanho que cabe, sem as letras que não se veem. O corte fica escrito no fim dela.
#[must_use]
pub fn corta(t: &str, lim: Limites) -> String {
    let mut letras = t.chars().filter(|c| !c.is_control() || *c == '\n');
    let mut sai: String = letras.by_ref().take(lim.celula).collect();
    if lim.avisa_corte && letras.next().is_some() {
        let quantas =
            if lim.celula < 10_000 { lim.celula.to_string() } else { format!("{} mil", lim.celula / 1000) };
        let _ = write!(sai, "\n[Texto cortado aqui: passava de {quantas} letras.]");
    }
    sai
}

/// CSV de qualquer tamanho, lido aos poucos. Cada célula é decodificada sozinha: arquivo que mistura duas codificações,
/// comum em sistema antigo, ainda sai legível.
///
/// # Errors
/// `planilha_grande` ou `planilha_estragada`.
pub fn do_csv(
    mut r: impl Read,
    lim: Limites,
    f: &mut dyn FnMut(i32, Vec<String>) -> Resposta<()>,
) -> Resposta<()> {
    let quebrou = |_| estragado();
    let mut comeco = vec![];
    r.by_ref().take(64 << 10).read_to_end(&mut comeco).map_err(quebrou)?;
    // O "texto Unicode" do Excel. É raro e pequeno: vira UTF-8 de uma vez.
    if let Some(menor) = match comeco.get(..2) {
        Some([0xFF, 0xFE]) => Some(true),
        Some([0xFE, 0xFF]) => Some(false),
        _ => None,
    } {
        r.take(lim.aberto / 8).read_to_end(&mut comeco).map_err(quebrou)?;
        let pares = comeco[2..]
            .chunks_exact(2)
            .map(|p| if menor { u16::from_le_bytes([p[0], p[1]]) } else { u16::from_be_bytes([p[0], p[1]]) });
        let t: String = char::decode_utf16(pares).map(|c| c.unwrap_or(' ')).collect();
        return do_csv(t.as_bytes(), lim, f);
    }
    if comeco.starts_with(&[0xEF, 0xBB, 0xBF]) {
        comeco.drain(..3);
    }
    // `sep=;` na primeira linha é um recado do Excel para ele mesmo.
    let mut n = 0;
    let sep = if comeco.starts_with(b"sep=") {
        let s = comeco.get(4).copied().unwrap_or(b';');
        let fim = comeco.iter().position(|b| *b == b'\n').map_or(comeco.len(), |i| i + 1);
        comeco.drain(..fim);
        n = 1;
        s
    } else {
        separador(&texto(&comeco)) as u8
    };
    let mut r = BufReader::with_capacity(256 << 10, Cursor::new(comeco).chain(r));
    let (mut linha, mut celula, mut linhas) = (vec![], Vec::<u8>::new(), 0usize);
    let mut montado = Montado::novo(lim);
    // `talvez`: dentro das aspas veio outra. Se a próxima também for, é uma aspa de verdade; senão, fechou.
    let (mut dentro, mut talvez, mut abriu, mut na_linha) = (false, false, 0, 0);
    let teto = lim.celula * 4 + 8;
    let vazia = |c: &[u8]| c.iter().all(u8::is_ascii_whitespace);
    loop {
        let bloco = std::io::BufRead::fill_buf(&mut r).map_err(quebrou)?;
        if bloco.is_empty() {
            break;
        }
        for &c in bloco {
            if talvez {
                talvez = false;
                if c == b'"' {
                    celula.push(b'"');
                    continue;
                }
                dentro = false;
            }
            match c {
                b'"' if dentro => talvez = true,
                // Aspa só abre no começo da célula. No meio, é letra: `Rua 7 "B"`.
                b'"' if celula.len() < 64 && vazia(&celula) => {
                    celula.clear();
                    dentro = true;
                    abriu = n + 1;
                }
                c if c == sep && !dentro => {
                    na_linha += celula.len();
                    if na_linha > lim.linha {
                        return Err(linha_grande());
                    }
                    poe(&mut linha, &texto(&celula), lim)?;
                    celula.clear();
                }
                b'\r' if !dentro => {}
                b'\n' if !dentro => {
                    poe(&mut linha, &texto(&celula), lim)?;
                    celula.clear();
                    n += 1;
                    linhas += 1;
                    na_linha = 0;
                    // Uma a mais por causa do cabeçalho.
                    if linhas > lim.linhas + 1 {
                        return Err(lim.grande());
                    }
                    montado.linha(&linha)?;
                    f(n, std::mem::take(&mut linha))?;
                }
                c if celula.len() < teto => celula.push(c),
                _ => {}
            }
        }
        let k = bloco.len();
        std::io::BufRead::consume(&mut r, k);
    }
    if dentro && !talvez && lim.avisa_corte {
        // Seguir daqui engoliria calado tudo que vem depois da aspa.
        let m =
            format!("Na linha {abriu} uma aspa abre e não fecha, e o resto do arquivo ficou dentro dela.");
        return Err(Erro::invalido("aspa_aberta", m));
    }
    if !celula.is_empty() || !linha.is_empty() {
        poe(&mut linha, &texto(&celula), lim)?;
        if linhas > lim.linhas {
            return Err(lim.grande());
        }
        montado.linha(&linha)?;
        f(n + 1, linha)?;
    }
    Ok(())
}

/// O que a planilha vai entregando: o nome da folha que começa e as linhas dela.
pub enum Peca {
    Folha(String),
    Linha(i32, Vec<String>),
}

/// Uma peça de dentro, com teto. O teto conta o que sai da compressão, e não o que o arquivo diz que tem.
fn abre<'a, R: Read + Seek>(
    z: &'a mut ZipArchive<R>,
    nome: &str,
    teto: u64,
) -> Resposta<Option<impl BufRead + 'a>> {
    let peca = match z.by_name(nome) {
        Ok(p) => p,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(_) => return Err(estragado()),
    };
    Ok(Some(BufReader::with_capacity(64 << 10, Teto { de: peca, resta: teto })))
}

/// Um pedaço só, de texto ou de marcação, também tem teto: ele vai inteiro para a memória antes de alguém poder olhar.
const GOLE_MAX: usize = 16 << 20;
struct Goles<'a, R> {
    de: R,
    gole: &'a Cell<usize>,
}
impl<R: Read> Read for Goles<'_, R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        self.de.read(b)
    }
}
impl<R: BufRead> BufRead for Goles<'_, R> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        if self.gole.get() > GOLE_MAX {
            return Err(std::io::ErrorKind::FileTooLarge.into());
        }
        self.de.fill_buf()
    }
    fn consume(&mut self, n: usize) {
        self.gole.set(self.gole.get() + n);
        self.de.consume(n);
    }
}

pub struct Teto<R> {
    pub de: R,
    pub resta: u64,
}
impl<R: Read> Read for Teto<R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.de.read(b)?;
        self.resta = self.resta.checked_sub(n as u64).ok_or(std::io::ErrorKind::FileTooLarge)?;
        Ok(n)
    }
}

/// Anda pela peça, um evento por vez. Texto e referência (`&amp;`) já chegam como texto.
pub fn percorre(
    r: impl BufRead,
    confere_fim: bool,
    mut f: impl FnMut(Pedaco<'_>) -> Resposta<bool>,
) -> Resposta<()> {
    let gole = Cell::new(0);
    let mut r = Reader::from_reader(Goles { de: r, gole: &gole });
    r.config_mut().check_end_names = confere_fim;
    let mut buf = Vec::new();
    loop {
        gole.set(0);
        let e = r.read_event_into(&mut buf).map_err(|e| match e {
            quick_xml::Error::Io(e) if e.kind() == std::io::ErrorKind::FileTooLarge => grande(),
            _ => estragado(),
        })?;
        let segue = match e {
            Event::Start(t) => f(Pedaco::Abre(&t))?,
            Event::Empty(t) => f(Pedaco::Abre(&t))? && f(Pedaco::Fecha(t.local_name().as_ref()))?,
            Event::End(t) => f(Pedaco::Fecha(t.local_name().as_ref()))?,
            Event::Text(t) => f(Pedaco::Texto(&t.xml10_content()))?,
            Event::CData(t) => f(Pedaco::Texto(&t))?,
            Event::GeneralRef(g) => f(Pedaco::Texto(letra(&g)?.encode_utf8(&mut [0; 4])))?,
            Event::DocType(_) => return Err(estragado()),
            Event::Eof => return Ok(()),
            _ => true,
        };
        if !segue {
            return Ok(());
        }
        buf.clear();
    }
}

fn letra(g: &BytesRef<'_>) -> Resposta<char> {
    match &**g {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        // Entidade que o arquivo inventou não se abre: só número de letra.
        _ => g.resolve_char_ref().map_err(|_| estragado())?,
    }
    .ok_or_else(estragado)
}

/// O que há logo dentro de um elemento, sem abrir os filhos dele.
pub enum Raso<'a> {
    Atributo(String, String),
    /// O nome do filho e o pedaço do arquivo que ele ocupa, com a própria etiqueta.
    Filho(Cow<'a, str>, &'a str),
    Texto(Cow<'a, str>),
}

/// Um elemento por vez, sem montar a árvore: `t` começa na etiqueta dele. Com `solto`, `t` é o arquivo inteiro, e os
/// filhos são os de fora. Para parar antes do fim, `f` devolve `false`. O arquivo já passou por `percorre`, que é quem
/// recusa o que está torto.
///
/// # Errors
/// `planilha_estragada`, ou o que `f` devolver.
pub fn raso<'a>(t: &'a str, solto: bool, mut f: impl FnMut(Raso<'a>) -> Resposta<bool>) -> Resposta<()> {
    let mut r = Reader::from_str(t);
    let torto = |_| estragado();
    let mut dentro = solto;
    loop {
        let antes = r.buffer_position();
        let e = r.read_event().map_err(torto)?;
        let segue = match e {
            Event::Start(ref x) | Event::Empty(ref x) if !dentro => {
                dentro = true;
                let mut segue = true;
                for a in x.attributes().with_checks(false).flatten().take(100) {
                    let k = a.key.local_name().as_ref().to_owned();
                    if let Some(v) = atributo(x, &k).filter(|_| !k.starts_with("xmlns")) {
                        segue = segue && f(Raso::Atributo(k, v))?;
                    }
                }
                segue && matches!(e, Event::Start(_))
            }
            Event::Start(x) => {
                r.read_to_end(x.name()).map_err(torto)?;
                filho(t, &x, (antes, r.buffer_position()), &mut f)?
            }
            Event::Empty(x) => filho(t, &x, (antes, r.buffer_position()), &mut f)?,
            Event::Text(x) => f(Raso::Texto(Cow::Owned(x.xml10_content().into_owned())))?,
            Event::CData(x) => f(Raso::Texto(Cow::Owned(x.to_string())))?,
            Event::GeneralRef(g) => f(Raso::Texto(Cow::Owned(letra(&g)?.to_string())))?,
            Event::End(_) | Event::Eof => false,
            _ => true,
        };
        if !segue {
            return Ok(());
        }
    }
}
fn filho<'a>(
    t: &'a str,
    x: &BytesStart<'_>,
    (de, ate): (u64, u64),
    f: &mut impl FnMut(Raso<'a>) -> Resposta<bool>,
) -> Resposta<bool> {
    let (de, ate) =
        (usize::try_from(de).map_err(|_| estragado())?, usize::try_from(ate).map_err(|_| estragado())?);
    let nome = x.local_name().as_ref().to_owned();
    f(Raso::Filho(Cow::Owned(nome), t.get(de..ate).ok_or_else(estragado)?))
}

pub enum Pedaco<'a> {
    Abre(&'a BytesStart<'a>),
    Texto(&'a str),
    Fecha(&'a str),
}

pub fn atributo(t: &BytesStart<'_>, nome: &str) -> Option<String> {
    let a = t.attributes().with_checks(false).flatten().find(|a| a.key.local_name().as_ref() == nome)?;
    a.normalized_value(XmlVersion::Implicit1_0).ok().map(|v| v.into_owned())
}

/// `B12` é a coluna 1.
fn coluna(r: &str) -> Option<usize> {
    let n = r
        .bytes()
        .take_while(u8::is_ascii_alphabetic)
        .take(4)
        .fold(0usize, |n, b| n * 26 + usize::from(b.to_ascii_uppercase() - b'A') + 1);
    n.checked_sub(1)
}

#[derive(Clone, Copy, PartialEq)]
enum Como {
    Numero,
    Dia,
    Hora,
    DiaHora,
}

/// O que o formato do Excel mostra. A data é um número comum: só o formato diz que é data.
fn formato(id: u32, texto: Option<&str>) -> Como {
    let (dia, hora) = match texto {
        Some(t) => {
            // Tira o que está entre aspas e entre colchetes: "R$" e [Red] não são data.
            let (mut limpo, mut aspas, mut colchete) = (String::new(), false, false);
            for c in t.chars() {
                match c {
                    '"' => aspas = !aspas,
                    '[' if !aspas => colchete = true,
                    ']' if !aspas => colchete = false,
                    c if !aspas && !colchete => limpo.push(c.to_ascii_lowercase()),
                    _ => {}
                }
            }
            (
                limpo.contains('d') || limpo.contains('y') || limpo.contains('a'),
                limpo.contains('h') || limpo.contains('s'),
            )
        }
        None => (
            (14..=17).contains(&id) || id == 22 || (27..=36).contains(&id) || (50..=58).contains(&id),
            (18..=22).contains(&id) || (45..=47).contains(&id),
        ),
    };
    match (dia, hora) {
        (true, true) => Como::DiaHora,
        (true, false) => Como::Dia,
        (false, true) => Como::Hora,
        _ => Como::Numero,
    }
}

/// Número da planilha em dia e hora. O Excel conta desde 1900 e acha que aquele ano foi bissexto; o Mac antigo
/// conta desde 1904.
#[must_use]
pub fn dia_do_excel(n: f64, de_1904: bool) -> Option<time::PrimitiveDateTime> {
    if !(0.0..2_958_466.0).contains(&n) {
        return None;
    }
    let minutos = (n * 1440.0).round() as i64;
    let base = if de_1904 {
        time::macros::datetime!(1904-01-01 0:00)
    } else if n < 60.0 {
        time::macros::datetime!(1899-12-31 0:00)
    } else {
        time::macros::datetime!(1899-12-30 0:00)
    };
    base.checked_add(time::Duration::minutes(minutos))
}

fn numero(v: &str, como: Como, de_1904: bool) -> String {
    let Ok(n) = v.trim().parse::<f64>() else { return v.trim().to_owned() };
    if como != Como::Numero
        && let Some(d) = dia_do_excel(n, de_1904)
    {
        let dia = d.date().to_string();
        let hora = format!("{:02}:{:02}", d.hour(), d.minute());
        return match como {
            Como::Dia => dia,
            Como::Hora => hora,
            _ if d.hour() == 0 && d.minute() == 0 => dia,
            _ => format!("{dia} {hora}"),
        };
    }
    if n.fract() == 0.0 && n.abs() < 1e15 {
        return format!("{n:.0}");
    }
    // Vírgula, como no resto do Brasil: "1.5" lido depois como dinheiro viraria 15.
    format!("{n}").replace('.', ",")
}

struct Folha {
    nome: String,
    caminho: String,
    escondida: bool,
}
struct Livro {
    folhas: Vec<Folha>,
    de_1904: bool,
}

/// Que folhas a planilha tem, e em que peça do pacote cada uma está.
fn livro<R: Read + Seek>(z: &mut ZipArchive<R>) -> Resposta<Livro> {
    if z.len() > PECAS_MAX {
        return Err(abas_demais());
    }
    let (mut ditas, mut de_1904) = (Vec::<(String, String, bool)>::new(), false);
    if let Some(r) = abre(z, "xl/workbook.xml", 4 << 20)? {
        percorre(r, false, |p| {
            if let Pedaco::Abre(t) = p {
                match t.local_name().as_ref() {
                    "workbookPr" => {
                        de_1904 = matches!(atributo(t, "date1904").as_deref(), Some("1" | "true"));
                    }
                    "sheet" if ditas.len() >= PECAS_MAX => return Err(abas_demais()),
                    "sheet" => ditas.push((
                        atributo(t, "id").unwrap_or_default(),
                        atributo(t, "name").unwrap_or_default(),
                        atributo(t, "state").is_some_and(|s| s != "visible"),
                    )),
                    _ => {}
                }
            }
            Ok(true)
        })?;
    }
    let mut caminhos = std::collections::HashMap::new();
    if !ditas.is_empty()
        && let Some(r) = abre(z, "xl/_rels/workbook.xml.rels", 4 << 20)?
    {
        percorre(r, false, |p| {
            if let Pedaco::Abre(t) = p
                && let (Some(id), Some(alvo)) = (atributo(t, "Id"), atributo(t, "Target"))
                && caminhos.len() < PECAS_MAX
            {
                let alvo = alvo.strip_prefix('/').map_or_else(|| format!("xl/{alvo}"), str::to_owned);
                caminhos.insert(id, alvo);
            }
            Ok(true)
        })?;
    }
    let mut folhas: Vec<Folha> = ditas
        .into_iter()
        // A folha dita na lista e sem peça no pacote fica, sem caminho: quem lê diz que ela não abriu.
        .map(|(id, nome, escondida)| Folha {
            nome,
            caminho: caminhos.remove(&id).unwrap_or_default(),
            escondida,
        })
        .collect();
    if !folhas.iter().any(|f| !f.escondida && !f.caminho.is_empty()) {
        folhas.push(Folha {
            nome: String::new(),
            caminho: "xl/worksheets/sheet1.xml".to_owned(),
            escondida: false,
        });
    }
    Ok(Livro { folhas, de_1904 })
}

/// As folhas que não estão escondidas, na ordem. `so_a_primeira` é a planilha solta.
///
/// # Errors
/// `planilha_estragada` ou `planilha_grande`.
pub fn do_xlsx<R: Read + Seek>(
    z: &mut ZipArchive<R>,
    lim: Limites,
    so_a_primeira: bool,
    f: &mut dyn FnMut(Peca) -> Resposta<()>,
) -> Resposta<()> {
    let Livro { mut folhas, de_1904 } = livro(z)?;
    folhas.retain(|f| !f.escondida);
    if so_a_primeira {
        folhas.truncate(1);
    }
    let formatos = le_formatos(z)?;
    let mut montado = Montado::novo(lim);
    let textos = le_textos(z, lim, &mut montado)?;
    for x in folhas {
        // Folha de gráfico não tem linhas.
        if !so_a_primeira && !x.caminho.is_empty() && !x.caminho.contains("worksheets/") {
            continue;
        }
        f(Peca::Folha(x.nome))?;
        folha(z, &x.caminho, (&formatos, &textos, de_1904), &mut montado, f)?;
    }
    Ok(())
}

fn folha<R: Read + Seek>(
    z: &mut ZipArchive<R>,
    caminho: &str,
    (formatos, textos, de_1904): (&[Como], &Juntos, bool),
    montado: &mut Montado,
    f: &mut dyn FnMut(Peca) -> Resposta<()>,
) -> Resposta<()> {
    let lim = montado.lim;
    let r = abre(z, caminho, lim.aberto)?.ok_or_else(estragado)?;
    let (mut linhas, mut numero_da_linha) = (0usize, 0i32);
    let mut linha: Vec<String> = vec![];
    // A célula de agora: coluna, tipo, formato e o texto que já chegou.
    let (mut col, mut tipo, mut como, mut valor) = (0usize, String::new(), Como::Numero, String::new());
    let (mut proxima, mut lendo, mut na_linha) = (0usize, false, 0usize);
    percorre(r, false, |p| {
        match p {
            Pedaco::Abre(t) => match t.local_name().as_ref() {
                "row" => {
                    linha.clear();
                    (proxima, na_linha) = (0, 0);
                    numero_da_linha = atributo(t, "r")
                        .and_then(|r| r.parse().ok())
                        .unwrap_or(numero_da_linha.saturating_add(1));
                }
                "c" => {
                    col = atributo(t, "r").as_deref().and_then(coluna).unwrap_or(proxima);
                    proxima = col.saturating_add(1);
                    tipo = atributo(t, "t").unwrap_or_default();
                    como = atributo(t, "s")
                        .and_then(|s| s.parse::<usize>().ok())
                        .and_then(|s| formatos.get(s).copied())
                        .unwrap_or(Como::Numero);
                    valor.clear();
                }
                // `rPh` é a leitura em japonês do texto: não faz parte dele.
                "v" | "t" => lendo = true,
                _ => {}
            },
            Pedaco::Texto(t) if lendo && valor.len() < lim.celula * 4 + 8 => valor.push_str(t),
            Pedaco::Texto(_) => {}
            Pedaco::Fecha(n) => match n {
                "v" | "t" => lendo = false,
                "c" => {
                    let v = match tipo.as_str() {
                        "s" => {
                            let t = valor.trim().parse().ok().and_then(|i| textos.get(i)).unwrap_or("");
                            montado.aponta(t, textos.letras())?;
                            Cow::Borrowed(t)
                        }
                        "str" | "inlineStr" => Cow::Borrowed(valor.as_str()),
                        "b" => Cow::Borrowed(if valor.trim() == "1" { "sim" } else { "não" }),
                        // Conta que deu errado na planilha, como #N/D: fica escrita, e quem confere vê.
                        "e" => Cow::Borrowed(valor.as_str()),
                        "d" => Cow::Owned(valor.replace('T', " ")),
                        _ => Cow::Owned(numero(&valor, como, de_1904)),
                    };
                    if !v.trim().is_empty() {
                        if col >= lim.colunas {
                            return Err(lim.grande());
                        }
                        na_linha += v.len();
                        if na_linha > lim.linha {
                            return Err(linha_grande());
                        }
                        montado.soma(v.len(), (col + 1).saturating_sub(linha.len()))?;
                        if linha.len() < col {
                            linha.resize(col, String::new());
                        }
                        linha.truncate(col);
                        poe(&mut linha, &v, lim)?;
                    }
                }
                "row" => {
                    if !linha.is_empty() {
                        linhas += 1;
                        if linhas > lim.linhas + 1 {
                            return Err(lim.grande());
                        }
                        f(Peca::Linha(numero_da_linha, std::mem::take(&mut linha)))?;
                    }
                }
                "sheetData" => return Ok(false),
                _ => {}
            },
        }
        Ok(true)
    })
}

fn le_formatos<R: Read + Seek>(z: &mut ZipArchive<R>) -> Resposta<Vec<Como>> {
    let Some(r) = abre(z, "xl/styles.xml", 8 << 20)? else { return Ok(vec![]) };
    let (mut proprios, mut sai, mut dentro) = (std::collections::HashMap::new(), vec![], false);
    percorre(r, false, |p| {
        match p {
            Pedaco::Abre(t) => {
                let numero = || atributo(t, "numFmtId").and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
                match t.local_name().as_ref() {
                    "numFmt" if proprios.len() < 5000 => {
                        proprios.insert(numero(), atributo(t, "formatCode").unwrap_or_default());
                    }
                    "cellXfs" => dentro = true,
                    "xf" if dentro && sai.len() < 100_000 => {
                        let n = numero();
                        sai.push(formato(n, proprios.get(&n).map(String::as_str)));
                    }
                    _ => {}
                }
            }
            Pedaco::Fecha("cellXfs") => dentro = false,
            _ => {}
        }
        Ok(true)
    })?;
    Ok(sai)
}

/// Os textos ficam todos numa peça só, e a folha aponta para eles pelo número.
fn le_textos<R: Read + Seek>(z: &mut ZipArchive<R>, lim: Limites, montado: &mut Montado) -> Resposta<Juntos> {
    let mut sai = Juntos::default();
    let Some(r) = abre(z, "xl/sharedStrings.xml", lim.textos)? else { return Ok(sai) };
    let (mut atual, mut lendo, mut fora) = (String::new(), false, false);
    // Estes ficam na memória até a última folha: milhões de textos vazios também pesam.
    let mut guardados = Montado { resta: lim.textos, lim, repetido: 0 };
    percorre(r, false, |p| {
        match p {
            Pedaco::Abre(t) => match t.local_name().as_ref() {
                "si" => atual.clear(),
                "t" => lendo = !fora,
                "rPh" => fora = true,
                _ => {}
            },
            Pedaco::Texto(t) if lendo && atual.len() < lim.celula * 4 + 8 => atual.push_str(t),
            Pedaco::Texto(_) => {}
            Pedaco::Fecha(n) => match n {
                "t" => lendo = false,
                "rPh" => fora = false,
                "si" => {
                    guardados.soma(atual.len(), 1)?;
                    montado.soma(atual.len(), 1)?;
                    sai.poe(&atual, usize::try_from(lim.textos).unwrap_or(0));
                    atual.clear();
                    if sai.len() > lim.linhas.min(100_000) * 60 {
                        return Err(lim.grande());
                    }
                }
                _ => {}
            },
        }
        Ok(true)
    })?;
    Ok(sai)
}

#[cfg(test)]
pub mod testes {
    use std::io::Write as _;

    use nucleo::Erro;
    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::*;

    fn le(b: &[u8]) -> Resposta<Tabela> {
        super::le(b).map(|t| t.into_iter().map(|l| l.1).collect())
    }

    pub fn pacote(pecas: &[(&str, &str)]) -> Vec<u8> {
        let mut z = ZipWriter::new(Cursor::new(vec![]));
        for (nome, texto) in pecas {
            z.start_file(*nome, SimpleFileOptions::default()).unwrap();
            z.write_all(texto.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }
    #[test]
    fn um_texto_sem_fim_nao_enche_a_memoria() {
        // Cabe em 200 KB dentro do pacote, e é um pedaço só.
        let r = Cursor::new("<t>").chain(std::io::repeat(b'a').take(200 << 20)).chain(Cursor::new("</t>"));
        let mut visto = 0;
        let fim = percorre(BufReader::new(r), true, |p| {
            if let Pedaco::Texto(t) = p {
                visto += t.len();
            }
            Ok(true)
        });
        assert_eq!((cod(fim), visto), ("planilha_grande", 0));
    }
    #[test]
    fn uma_linha_so_tem_teto_e_a_lista_repetida_tambem() {
        let larga = |n: usize| format!("a;b\n{}", format!("{};", "x".repeat(1 << 20)).repeat(n));
        let solto = Limites { celula: 2 << 20, ..SOLTA };
        let mut f = |_, _| Ok(());
        assert_eq!(cod(do_csv(Cursor::new(larga(3)), solto, &mut f)), "");
        assert_eq!(cod(do_csv(Cursor::new(larga(5)), solto, &mut f)), "linha_grande");
        // Um texto comprido guardado uma vez, e pedido pelo número em milhares de células.
        let pede = |vezes: usize| {
            let linhas = "<row><c t=\"s\"><v>0</v></c></row>".repeat(vezes);
            pacote(&[
                ("xl/workbook.xml", LIVRO),
                ("xl/_rels/workbook.xml.rels", LIGA),
                (
                    "xl/worksheets/outra.xml",
                    &format!("<worksheet><sheetData>{linhas}</sheetData></worksheet>"),
                ),
                ("xl/sharedStrings.xml", &format!("<sst><si><t>{}</t></si></sst>", "a".repeat(100_000))),
            ])
        };
        assert_eq!(cod(le(&pede(20))), "");
        assert_eq!(cod(le(&pede(2000))), "planilha_grande");
    }
    #[test]
    fn o_indice_do_pacote_tem_teto() {
        let com = |quantos: usize| {
            let mut z = ZipWriter::new(Cursor::new(vec![]));
            for i in 0..quantos {
                z.start_file(format!("{i:0>1000}"), SimpleFileOptions::default()).unwrap();
            }
            z.finish().unwrap().into_inner()
        };
        assert!(super::pacote(Cursor::new(com(1000))).is_some());
        assert!(super::pacote(Cursor::new(com(20_000))).is_none());
    }
    #[test]
    fn um_elemento_se_le_sem_abrir_os_filhos() {
        let t = r#"<p id="7">Oi &amp; tchau<a x="1"><b>2</b></a><c/></p>"#;
        let mut viu = vec![];
        raso(t, false, |r| {
            viu.push(match r {
                Raso::Atributo(k, v) => format!("@{k}={v}"),
                Raso::Filho(n, de) => format!("{n}:{de}"),
                Raso::Texto(x) => x.into_owned(),
            });
            Ok(true)
        })
        .unwrap();
        assert_eq!(viu, ["@id=7", "Oi ", "&", " tchau", "a:<a x=\"1\"><b>2</b></a>", "c:<c/>"]);
    }
    fn cod<T>(r: Resposta<T>) -> &'static str {
        match r {
            Err(Erro::Invalido { codigo, .. }) => codigo,
            Err(e) => panic!("{e}"),
            Ok(_) => "",
        }
    }
    const LIVRO: &str = r#"<workbook xmlns:r="x"><workbookPr/><sheets><sheet name="Velha" state="hidden" r:id="rId1"/><sheet name="Pacientes" r:id="rId2"/></sheets></workbook>"#;
    const LIGA: &str = r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Target="/xl/worksheets/outra.xml"/></Relationships>"#;

    #[test]
    fn csv_de_todo_jeito() {
        let t = le("Nome;CPF\r\n\"Silva; Ana \"\"Nina\"\"\";1\r\n\r\n Bia ;2;;".as_bytes()).unwrap();
        assert_eq!(t, [["Nome", "CPF"], ["Silva; Ana \"Nina\"", "1"], ["Bia", "2"]]);
        let n = super::le("a;b\n\n;\nc;d".as_bytes()).unwrap();
        assert_eq!(n.iter().map(|l| l.0).collect::<Vec<_>>(), [1, 4], "o número é o do Excel");
        assert_eq!(le("a,b\n\"1,5\",x\n".as_bytes()).unwrap(), [["a", "b"], ["1,5", "x"]]);
        assert_eq!(le("sep=,\na,b\n".as_bytes()).unwrap(), [["a", "b"]]);
        assert_eq!(le("\u{feff}a\tb\nc\td".as_bytes()).unwrap(), [["a", "b"], ["c", "d"]]);
        assert_eq!(
            le("Nome|CPF/RG\nAna, Bia|1\n".as_bytes()).unwrap(),
            [["Nome", "CPF/RG"], ["Ana, Bia", "1"]]
        );
        // O "texto Unicode" do Excel.
        let largo: Vec<u8> = "\u{feff}João\tVê\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(le(&largo).unwrap(), [["João", "Vê"]]);
        let longo = format!("a;{}\n", "x".repeat(40_000));
        assert_eq!(le(longo.as_bytes()).unwrap()[0][1].len(), 40_000, "célula comprida vem inteira");
        // Do jeito que o Excel brasileiro salva.
        assert_eq!(le(b"Jo\xe3o;Jos\xe9 \x96 filho\n").unwrap(), [["João", "José – filho"]]);
        assert_eq!(le("Rua 7 \"B\";x\n".as_bytes()).unwrap(), [["Rua 7 \"B\"", "x"]]);
        assert_eq!(cod(le(b" ; \n;")), "planilha_vazia");
        assert_eq!(cod(le(b"%PDF-1.7 ...")), "planilha_estragada");
        assert_eq!(cod(le(b"<html><table><tr><td>Nome</td></tr></table></html>")), "planilha_antiga");
        assert_eq!(cod(le(&[0xD0, 0xCF, 0x11, 0xE0, 1])), "planilha_antiga");
        let muitas = "a;b\n".repeat(LINHAS_MAX + 2);
        assert_eq!(cod(le(muitas.as_bytes())), "planilha_grande");
        assert_eq!(le("a;b\n".repeat(LINHAS_MAX + 1).as_bytes()).unwrap().len(), LINHAS_MAX + 1);
        assert_eq!(cod(le(vec!["x"; 61].join(";").as_bytes())), "planilha_grande");
    }

    #[test]
    fn xlsx_com_data_texto_e_folha_escondida() {
        let estilos = r#"<styleSheet><numFmts><numFmt numFmtId="164" formatCode="dd/mm/yyyy"/><numFmt numFmtId="165" formatCode="&quot;R$ &quot;#,##0.00"/></numFmts>
            <cellStyleXfs><xf numFmtId="14"/></cellStyleXfs><cellXfs><xf numFmtId="0"/><xf numFmtId="164"/><xf numFmtId="165"/><xf numFmtId="22"/><xf numFmtId="20"/></cellXfs></styleSheet>"#;
        let textos = r#"<sst><si><t>Nome</t></si><si><r><t>Ana </t></r><r><t>&amp; Bia</t></r><rPh><t>x</t></rPh></si></sst>"#;
        let folha = r#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1" t="inlineStr"><is><t>Nasc</t></is></c></row>
            <row r="2"><c r="A2" t="s"><v>1</v></c><c r="C2" s="1"><v>25000</v></c><c r="D2" s="2"><v>1234.5</v></c><c r="E2" s="3"><v>46377.4375</v></c>
              <c r="F2" s="4"><v>0.4375</v></c><c r="G2"><v>5.2998224725E10</v></c><c r="H2" t="b"><v>1</v></c><c r="I2" t="e"><v>#N/A</v></c></row></sheetData></worksheet>"#;
        let p = pacote(&[
            ("xl/workbook.xml", LIVRO),
            ("xl/_rels/workbook.xml.rels", LIGA),
            ("xl/styles.xml", estilos),
            ("xl/sharedStrings.xml", textos),
            ("xl/worksheets/outra.xml", folha),
        ]);
        let t = le(&p).unwrap();
        assert_eq!(t[0], ["Nome", "", "Nasc", "", "", "", "", "", ""]);
        assert_eq!(
            t[1],
            [
                "Ana & Bia",
                "",
                "1968-06-11",
                "1234,5",
                "2026-12-21 10:30",
                "10:30",
                "52998224725",
                "sim",
                "#N/A"
            ],
            "a conta que deu erro fica escrita"
        );
    }

    /// Um texto só, apontado por um milhão de células: 80 KB de arquivo que viravam mais de 1 GB.
    fn aponta(linhas: usize, colunas: usize, letras: usize) -> Vec<u8> {
        let linha = format!("<row>{}</row>", r#"<c t="s"><v>0</v></c>"#.repeat(colunas));
        pacote(&[
            ("xl/sharedStrings.xml", &format!("<sst><si><t>{}</t></si></sst>", "a".repeat(letras))),
            (
                "xl/worksheets/sheet1.xml",
                &format!("<worksheet><sheetData>{}</sheetData></worksheet>", linha.repeat(linhas)),
            ),
        ])
    }

    #[test]
    fn todas_as_abas_vem_e_a_escondida_so_com_o_nome() {
        let livro = "<workbook xmlns:r=\"r\"><sheets><sheet name=\"A a M\" r:id=\"a\"/><sheet name=\"Velha\" state=\"hidden\" r:id=\"b\"/>\
            <sheet name=\"N a Z\" r:id=\"c\"/><sheet name=\"Vazia\" r:id=\"d\"/></sheets></workbook>";
        let liga: String = ["a", "b", "c", "d"]
            .map(|x| format!("<Relationship Id=\"{x}\" Target=\"worksheets/{x}.xml\"/>"))
            .concat();
        let uma = |t: &str| {
            format!(
                "<worksheet><sheetData><row r=\"3\"><c t=\"inlineStr\"><is><t>{t}</t></is></c></row></sheetData></worksheet>"
            )
        };
        let b = pacote(&[
            ("xl/workbook.xml", livro),
            ("xl/_rels/workbook.xml.rels", &format!("<Relationships>{liga}</Relationships>")),
            ("xl/worksheets/a.xml", &uma("Ana")),
            ("xl/worksheets/b.xml", &uma("Caio")),
            ("xl/worksheets/c.xml", &uma("Nair")),
            ("xl/worksheets/d.xml", "<worksheet><sheetData/></worksheet>"),
        ]);
        let v: Vec<(String, bool, Option<Numerada>)> =
            abas(&b).unwrap_or_default().into_iter().map(|a| (a.nome, a.escondida, a.linhas.ok())).collect();
        let linha = |t: &str| Some(vec![(3, vec![t.to_owned()])]);
        assert_eq!(
            v,
            [
                ("A a M".to_owned(), false, linha("Ana")),
                ("Velha".to_owned(), true, Some(vec![])),
                ("N a Z".to_owned(), false, linha("Nair")),
                ("Vazia".to_owned(), false, None),
            ]
        );
    }

    #[test]
    fn o_total_montado_tem_teto() {
        let p = aponta(20_000, 60, 1000);
        assert!(p.len() < 200 << 10, "{}", p.len());
        let Err(Erro::Invalido { codigo, mensagem, .. }) = le(&p) else { panic!("passou") };
        assert_eq!(codigo, "planilha_grande");
        assert!(mensagem.contains("64 MB") && mensagem.contains("divida em partes"), "{mensagem}");
        // Textos vazios também pesam: ficam na memória até a última folha.
        let pouco = Limites { textos: 1 << 20, montado: 2 << 20, ..MUDANCA };
        let fim = |p: Vec<u8>, lim| {
            let mut linhas = 0;
            let mut z = ZipArchive::new(Cursor::new(p)).unwrap();
            let r = do_xlsx(&mut z, lim, false, &mut |p| {
                linhas += usize::from(matches!(p, Peca::Linha(..)));
                Ok(())
            });
            (cod(r), linhas)
        };
        let soltos = format!("<sst>{}</sst>", "<si><t/></si>".repeat(40_000));
        let p = pacote(&[("xl/sharedStrings.xml", &soltos), ("xl/worksheets/sheet1.xml", "<worksheet/>")]);
        assert_eq!(fim(p, pouco), ("planilha_grande", 0));
        // Na mudança a linha não fica na memória: o teto é o que iria para o banco, e as que couberam já saíram.
        assert_eq!(fim(aponta(100, 200, 1000), pouco), ("planilha_grande", 10));
        // CSV não repete texto, e o que cabe no arquivo cabe aqui.
        let t = format!("{}\n", ["x".repeat(900).as_str(); 60].join(";")).repeat(1500);
        assert_eq!(cod(le(t.as_bytes())), "planilha_grande");
    }

    /// A maior planilha de verdade continua entrando: 20 mil linhas, 60 colunas, tudo preenchido.
    #[test]
    fn a_planilha_cheia_de_verdade_entra() {
        let t = le(&aponta(20_000, 60, 8)).unwrap();
        assert_eq!((t.len(), t[0].len()), (20_000, 60));
    }

    #[test]
    fn arquivo_feito_para_derrubar() {
        // 200 MB de espaço cabem em 200 KB.
        let cheio = format!("<worksheet>{}</worksheet>", " ".repeat(200 << 20));
        let p = pacote(&[("xl/worksheets/sheet1.xml", &cheio)]);
        assert!(p.len() < 1 << 20);
        assert_eq!(cod(le(&p)), "planilha_grande");
        // Entidade que se multiplica.
        let e = r#"<!DOCTYPE x [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;">]><worksheet><sheetData><row><c t="str"><v>&b;</v></c></row></sheetData></worksheet>"#;
        assert_eq!(cod(le(&pacote(&[("xl/worksheets/sheet1.xml", e)]))), "planilha_estragada");
        let longe =
            r#"<worksheet><sheetData><row><c r="ZZZ1" t="str"><v>a</v></c></row></sheetData></worksheet>"#;
        assert_eq!(cod(le(&pacote(&[("xl/worksheets/sheet1.xml", longe)]))), "planilha_grande");
        assert_eq!(cod(le(b"PK\x03\x04nada")), "planilha_estragada");
        assert_eq!(cod(le(&pacote(&[("oi.txt", "oi")]))), "planilha_estragada");
        // Bytes trocados não derrubam: ou abre, ou diz que não deu.
        let bom = pacote(&[("xl/worksheets/sheet1.xml", longe)]);
        for i in 0..bom.len() {
            let mut ruim = bom.clone();
            ruim[i] ^= 0x55;
            let _ = le(&ruim);
        }
    }
}
