//! Abre o que a clínica soltou e vai entregando listas, linhas e arquivos. Nada é escrito em disco, então caminho que
//! foge da pasta não tem para onde fugir; mesmo assim ele não entra. Tudo tem teto: o que sai da compressão, quantas
//! peças, quantas listas.

use std::io::{Cursor, ErrorKind, Read, Seek, SeekFrom};

use ::planilha::{
    LINHA_MAX, MUDANCA, Peca, Teto, do_csv, do_xlsx, linha_grande, pacote as indice, texto, texto_de,
};
use nucleo::{Erro, Resposta};
use time::Date;
use zip::ZipArchive;

use super::{
    super::entende::limpo,
    formas::{Montes, cabe, do_excel_xml, do_html, do_ics, do_vcf, torto},
    pedacos::PEDACO,
};

/// Peças dentro de um pacote.
const PECAS_MAX: usize = 60_000;
/// O que um pacote inteiro pode virar depois de aberto.
const ABERTO_MAX: u64 = 6 << 30;
/// JSON, XML, contato e calendário são lidos inteiros.
const INTEIRO_MAX: u64 = 64 << 20;
/// Planilha dentro do pacote que se abre ali mesmo, na memória. A maior vai para a fila, como um pacote de dentro.
const PLANILHA_MAX: u64 = 16 << 20;
pub const MIDIA_MAX: u64 = 15 << 20;
const LINHAS_JUNTAS: usize = 500;
const LETRAS_JUNTAS: usize = 2 << 20;
/// O que uma célula ocupa além das letras.
pub const CELULA_CUSTA: usize = 48;
/// O que uma linha ocupa na memória, com as células vazias.
pub fn peso(l: &[String]) -> usize {
    l.iter().map(|c| c.len() + CELULA_CUSTA).sum()
}

/// O que vai saindo do arquivo, na ordem.
pub enum Chega {
    /// Começou uma lista: o arquivo e a aba.
    Lista(String, String),
    Linhas(Vec<(i32, Vec<String>)>),
    /// Foto ou PDF: o caminho, o tamanho e o lugar dele no pacote. `-1` é o próprio arquivo.
    Midia(String, u64, i32),
    /// Um pacote dentro do pacote: vai para a fila, em pedaços.
    Pacote(String, u64),
    Pedaco(Vec<u8>),
    Recusado(String, String),
}

pub type Envia<'a> = &'a mut dyn FnMut(Chega) -> Resposta<()>;

pub struct Ambiente {
    pub fuso: i64,
    pub hoje: Date,
    /// Já é um pacote que estava dentro de outro.
    pub dentro: bool,
}

fn extensao(caminho: &str) -> String {
    let n = caminho.rsplit('/').next().unwrap_or(caminho);
    n.rsplit_once('.').map_or(String::new(), |x| x.1.to_lowercase())
}
pub fn e_midia(caminho: &str) -> bool {
    matches!(extensao(caminho).as_str(), "pdf" | "jpg" | "jpeg" | "png" | "webp" | "jfif")
}
/// Arquivo que o computador põe por conta própria e ninguém quer ver.
fn e_lixo(caminho: &str) -> bool {
    let n = caminho.rsplit('/').next().unwrap_or(caminho).to_lowercase();
    caminho.starts_with("__MACOSX/")
        || n.starts_with("._")
        || matches!(n.as_str(), ".ds_store" | "thumbs.db" | "desktop.ini" | "")
}

fn recado(e: Erro) -> Resposta<String> {
    match e {
        Erro::Invalido { mensagem, .. } => Ok(mensagem),
        // Banco fora do ar não é culpa do arquivo: tenta de novo depois.
        e => Err(e),
    }
}

/// Junta as linhas antes de mandar, para não atravessar a fila uma por vez.
struct Fila<'a, 'b> {
    envia: &'a mut Envia<'b>,
    linhas: Vec<(i32, Vec<String>)>,
    letras: usize,
}
impl<'a, 'b> Fila<'a, 'b> {
    fn nova(envia: &'a mut Envia<'b>) -> Self {
        Self { envia, linhas: vec![], letras: 0 }
    }
    fn poe(&mut self, n: i32, l: Vec<String>) -> Resposta<()> {
        if l.iter().map(String::len).sum::<usize>() > LINHA_MAX {
            return Err(linha_grande());
        }
        self.letras += peso(&l);
        self.linhas.push((n, l));
        if self.linhas.len() >= LINHAS_JUNTAS || self.letras >= LETRAS_JUNTAS { self.solta() } else { Ok(()) }
    }
    fn solta(&mut self) -> Resposta<()> {
        self.letras = 0;
        if self.linhas.is_empty() {
            Ok(())
        } else {
            (self.envia)(Chega::Linhas(std::mem::take(&mut self.linhas)))
        }
    }
}

/// Um arquivo solto, do jeito que chegou.
///
/// # Errors
/// Só quando o banco falha. Arquivo que não abre é dito em `Chega::Recusado`, e os outros seguem.
pub fn abre<R: Read + Seek>(
    mut r: R,
    caminho: &str,
    tamanho: u64,
    a: &Ambiente,
    mut envia: Envia<'_>,
) -> Resposta<()> {
    if let Some(p) = sem_jeito(caminho) {
        return envia(Chega::Recusado(caminho.to_owned(), p.into()));
    }
    let mut comeco = [0u8; 8];
    let n = le_ate(&mut r, &mut comeco)?;
    r.seek(SeekFrom::Start(0)).map_err(|e| Erro::Interno(e.to_string()))?;
    let feito = if comeco[..n].starts_with(b"PK\x03\x04") {
        pacote(r, caminho, a, &mut envia)
    } else if e_midia(caminho) {
        midia(caminho, tamanho, -1, &mut envia)
    } else {
        let mut m = Montes::default();
        do_texto(r, caminho, a, &mut m, &mut envia).and_then(|()| despeja(m, caminho, &mut envia))
    };
    match feito {
        Ok(()) => Ok(()),
        Err(e) => {
            let porque = recado(e)?;
            envia(Chega::Recusado(caminho.to_owned(), porque))
        }
    }
}

fn le_ate(r: &mut impl Read, b: &mut [u8]) -> Resposta<usize> {
    let mut n = 0;
    while n < b.len() {
        match r.read(&mut b[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => return Err(torto("ele chegou pela metade")),
        }
    }
    Ok(n)
}

/// O que não adianta tentar ler, com o que fazer no lugar. A frase certa vale mais do que uma lista de letras soltas.
fn sem_jeito(nome: &str) -> Option<&'static str> {
    Some(match extensao(nome).as_str() {
        "doc" | "docx" | "odt" | "rtf" | "pages" | "ppt" | "pptx" => {
            "É um documento de texto. Salve em PDF para ele entrar na ficha."
        }
        "mdb" | "accdb" | "fdb" | "gdb" | "bak" | "dmp" | "dump" | "sql" | "sqlite" | "db" | "dbf" => {
            "É a cópia do banco do sistema antigo, que só ele abre. Peça a exportação em planilha."
        }
        "mp4" | "mov" | "avi" | "mp3" | "wav" | "m4a" | "ogg" | "dcm" => {
            "Vídeo, áudio e imagem de aparelho ainda não entram na mudança."
        }
        "rar" | "7z" | "gz" | "tar" => {
            "Abra este pacote no computador e envie os arquivos de dentro, ou junte num ZIP."
        }
        "exe" | "dll" | "msi" | "lnk" => "É um programa, não um dado da clínica.",
        _ => return None,
    })
}

fn midia(caminho: &str, tamanho: u64, i: i32, envia: &mut Envia<'_>) -> Resposta<()> {
    if tamanho > MIDIA_MAX {
        return envia(Chega::Recusado(
            caminho.to_owned(),
            "O arquivo passa de 15 MB. Diminua e envie pela ficha.".into(),
        ));
    }
    if tamanho == 0 {
        return envia(Chega::Recusado(caminho.to_owned(), "O arquivo está vazio.".into()));
    }
    envia(Chega::Midia(caminho.to_owned(), tamanho, i))
}

/// Tudo de uma vez, com teto no que sai da compressão.
fn inteiro(r: impl Read, teto: u64) -> Resposta<Vec<u8>> {
    /// Daqui para cima pede de uma vez o lugar todo: crescer dobrando poria duas cópias na memória.
    const PEDE_TUDO: u64 = 4 << 20;
    let mut b = vec![];
    let mut r = Teto { de: r, resta: teto };
    let lido = (&mut r).take(PEDE_TUDO).read_to_end(&mut b).and_then(|n| {
        if n as u64 == PEDE_TUDO {
            b.reserve_exact(usize::try_from(teto.saturating_sub(PEDE_TUDO)).unwrap_or(0) + 64);
        }
        r.read_to_end(&mut b)
    });
    lido.map_err(|e| {
        if e.kind() == ErrorKind::FileTooLarge {
            Erro::invalido(
                "arquivo_grande",
                format!("Passa de {} MB depois de aberto. Divida em partes.", teto >> 20),
            )
        } else {
            torto("ele está quebrado")
        }
    })?;
    Ok(b)
}

fn pacote<R: Read + Seek>(r: R, caminho: &str, a: &Ambiente, envia: &mut Envia<'_>) -> Resposta<()> {
    let mut z =
        indice(r).ok_or_else(|| torto("o pacote está quebrado ou pela metade, ou tem arquivos demais"))?;
    if z.index_for_name("xl/workbook.xml").is_some() || z.index_for_name("xl/worksheets/sheet1.xml").is_some()
    {
        return planilha(&mut z, caminho, envia);
    }
    if z.index_for_name("[Content_Types].xml").is_some() {
        return envia(Chega::Recusado(
            caminho.to_owned(),
            "É um documento do Word ou parecido. Salve em PDF para ele entrar na ficha.".into(),
        ));
    }
    if z.len() > PECAS_MAX {
        return Err(Erro::invalido("pacote_grande", "O pacote tem arquivos demais. Divida em partes."));
    }
    let mut resta = ABERTO_MAX;
    // Um arquivo por paciente, todos do mesmo jeito, viram uma lista só.
    let mut montes = Montes::default();
    for i in 0..z.len() {
        let peca = match z.by_index(i) {
            Ok(p) => p,
            Err(zip::result::ZipError::UnsupportedArchive(m)) if m.contains("assword") => {
                return Err(Erro::invalido(
                    "pacote_com_senha",
                    "Este pacote tem senha. Abra no computador e envie os arquivos de dentro.",
                ));
            }
            Err(_) => {
                envia(Chega::Recusado(
                    format!("{caminho}, peça {}", i + 1),
                    "Está quebrada dentro do pacote.".into(),
                ))?;
                continue;
            }
        };
        let nome: String = peca
            .name()
            .unwrap_or_default()
            .replace('\\', "/")
            .chars()
            .filter(|c| !c.is_control())
            .take(400)
            .collect();
        if peca.is_dir() || peca.is_symlink() || e_lixo(&nome) {
            continue;
        }
        if peca.enclosed_name().is_none() {
            envia(Chega::Recusado(nome, "O nome deste arquivo aponta para fora do pacote.".into()))?;
            continue;
        }
        let tamanho = peca.size();
        let mut peca = Teto { de: peca, resta };
        let feito = if let Some(p) = sem_jeito(&nome) {
            envia(Chega::Recusado(nome.clone(), p.into()))
        } else if e_midia(&nome) {
            midia(&nome, tamanho, i32::try_from(i).unwrap_or(-1), envia)
        } else {
            peca_de_texto(&mut peca, &nome, tamanho, a, &mut montes, envia)
        };
        resta = peca.resta.min(resta);
        if resta == 0 {
            return Err(Erro::invalido(
                "pacote_grande",
                "O pacote cresce demais quando se abre. Ele não entrou.",
            ));
        }
        if let Err(e) = feito {
            let porque = recado(e)?;
            envia(Chega::Recusado(nome, porque))?;
        }
    }
    despeja(montes, caminho, envia)
}

fn peca_de_texto(
    peca: &mut Teto<impl Read>,
    nome: &str,
    tamanho: u64,
    a: &Ambiente,
    m: &mut Montes,
    envia: &mut Envia<'_>,
) -> Resposta<()> {
    let mut comeco = [0u8; 4];
    let n = le_ate(peca, &mut comeco)?;
    let mut tudo = Cursor::new(comeco[..n].to_vec()).chain(peca);
    if !comeco.starts_with(b"PK\x03\x04") {
        return do_texto(tudo, nome, a, m, envia);
    }
    let e_planilha = matches!(extensao(nome).as_str(), "xlsx" | "xlsm" | "docx" | "pptx" | "odt" | "ods");
    if e_planilha && tamanho <= PLANILHA_MAX {
        let b = inteiro(tudo, PLANILHA_MAX)?;
        let mut z = indice(Cursor::new(b)).ok_or_else(|| torto("a planilha está quebrada"))?;
        if z.index_for_name("xl/workbook.xml").is_none()
            && z.index_for_name("xl/worksheets/sheet1.xml").is_none()
        {
            return Err(torto("não é planilha. Salve em XLSX, CSV ou PDF"));
        }
        return planilha(&mut z, nome, envia);
    }
    if a.dentro && !e_planilha {
        return Err(torto("é um pacote dentro de outro, dentro de outro. Envie este separado"));
    }
    envia(Chega::Pacote(nome.to_owned(), tamanho.max(1)))?;
    loop {
        let mut b = vec![0; PEDACO];
        let n = le_ate(&mut tudo, &mut b)?;
        if n == 0 {
            return Ok(());
        }
        b.truncate(n);
        envia(Chega::Pedaco(b))?;
    }
}

fn planilha<R: Read + Seek>(z: &mut ZipArchive<R>, caminho: &str, envia: &mut Envia<'_>) -> Resposta<()> {
    let mut f = Fila::nova(envia);
    do_xlsx(z, MUDANCA, false, &mut |p| match p {
        Peca::Folha(nome) => {
            f.solta()?;
            (f.envia)(Chega::Lista(caminho.to_owned(), nome))
        }
        Peca::Linha(n, l) => f.poe(n, l),
    })?;
    f.solta()
}

/// Tudo que não é pacote nem foto. O começo do arquivo diz o que ele é; o nome, só quando não há outro jeito.
fn do_texto(
    mut r: impl Read,
    caminho: &str,
    a: &Ambiente,
    m: &mut Montes,
    envia: &mut Envia<'_>,
) -> Resposta<()> {
    let mut comeco = vec![0; 4096];
    let n = le_ate(&mut r, &mut comeco)?;
    comeco.truncate(n);
    let e_utf16 = matches!(comeco.get(..2), Some([0xFF, 0xFE] | [0xFE, 0xFF]));
    if comeco.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        return Err(Erro::invalido(
            "planilha_antiga",
            "Este é o Excel antigo. Abra e salve como XLSX ou CSV.",
        ));
    }
    if comeco.contains(&0) && !e_utf16
        || comeco.starts_with(b"%PDF")
        || comeco.starts_with(b"Rar!")
        || comeco.starts_with(b"7z")
    {
        return Err(Erro::invalido(
            "nao_entra",
            "Este tipo de arquivo não entra. Entram planilha, CSV, XML, JSON, contatos, calendário, PDF e foto.",
        ));
    }
    if n == 0 {
        return Err(torto("ele está vazio"));
    }
    let amostra = texto(&comeco);
    let amostra = amostra.trim_start_matches('\u{feff}').trim_start();
    let menor = amostra.to_ascii_lowercase();
    let tudo = Cursor::new(comeco.clone()).chain(r);
    // Um por paciente: `evolucoes_42.json` e `evolucoes_43.json` são a mesma lista.
    let stem = limpo(caminho.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map_or(caminho, |x| x.0));
    let stem =
        stem.split(' ').filter(|p| !p.bytes().any(|b| b.is_ascii_digit())).collect::<Vec<_>>().join(" ");
    let stem = if stem.is_empty() { "registros" } else { &stem };
    if menor.starts_with(['{', '[']) && matches!(extensao(caminho).as_str(), "json" | "txt" | "") {
        let t = texto_de(inteiro(tudo, INTEIRO_MAX)?);
        cabe(&t)?;
        m.cabe_mais(t.len())?;
        return m.abre_json(t.trim_start_matches('\u{feff}').trim(), stem);
    }
    if menor.starts_with("begin:vcard") {
        let t = texto_de(inteiro(tudo, INTEIRO_MAX)?);
        m.cabe_mais(t.len())?;
        return do_vcf(&t, m);
    }
    // Dois arquivos de contatos ou de calendário são uma lista só: as colunas são as mesmas.
    if menor.starts_with("begin:vcalendar") {
        let t = texto_de(inteiro(tudo, INTEIRO_MAX)?);
        m.cabe_mais(t.len())?;
        return do_ics(&t, a.fuso, a.hoje, stem, m);
    }
    if menor.starts_with('<') {
        let t = texto_de(inteiro(tudo, INTEIRO_MAX)?);
        let mut f = Fila::nova(envia);
        if menor.contains("urn:schemas-microsoft-com:office:spreadsheet") {
            let mut folha = None;
            do_excel_xml(&t, &mut |nome, n, l| {
                if folha.as_ref() != Some(&nome) {
                    f.solta()?;
                    (f.envia)(Chega::Lista(caminho.to_owned(), nome.clone().unwrap_or_default()))?;
                    folha = Some(nome);
                }
                f.poe(n, l)
            })?;
            return f.solta();
        }
        if menor.contains("<html") || menor.contains("<table") || menor.starts_with("<!doctype html") {
            (f.envia)(Chega::Lista(caminho.to_owned(), String::new()))?;
            do_html(&t, &mut |n, l| f.poe(n, l))?;
            return f.solta();
        }
        cabe(&t)?;
        m.cabe_mais(t.len())?;
        return m.abre_xml(&t, stem);
    }
    envia(Chega::Lista(caminho.to_owned(), String::new()))?;
    let mut f = Fila::nova(envia);
    do_csv(tudo, MUDANCA, &mut |n, l| f.poe(n, l))?;
    f.solta()
}

fn despeja(m: Montes, caminho: &str, envia: &mut Envia<'_>) -> Resposta<()> {
    for monte in m.0 {
        envia(Chega::Lista(caminho.to_owned(), monte.nome.clone()))?;
        let mut f = Fila::nova(envia);
        f.poe(0, monte.colunas.clone())?;
        for (i, l) in monte.linhas().enumerate() {
            f.poe(i32::try_from(i + 1).unwrap_or(i32::MAX), l)?;
        }
        f.solta()?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use std::io::Write as _;

    use time::macros::date;
    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::*;

    pub fn pacote(pecas: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = ZipWriter::new(Cursor::new(vec![]));
        for (nome, b) in pecas {
            z.start_file(*nome, SimpleFileOptions::default()).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap().into_inner()
    }
    fn ve(caminho: &str, b: &[u8], dentro: bool) -> Vec<String> {
        let mut s = vec![];
        let a = Ambiente { fuso: -180, hoje: date!(2026 - 12 - 21), dentro };
        abre(Cursor::new(b), caminho, b.len() as u64, &a, &mut |c| {
            s.push(match c {
                Chega::Lista(a, f) => format!("lista {a} {f}"),
                Chega::Linhas(l) => {
                    format!("linhas {}", l.iter().map(|l| l.1.join("|")).collect::<Vec<_>>().join("/"))
                }
                Chega::Midia(c, t, i) => format!("midia {c} {t} {i}"),
                Chega::Pacote(c, _) => format!("pacote {c}"),
                Chega::Pedaco(b) => format!("pedaco {}", b.len()),
                Chega::Recusado(c, p) => format!("fora {c}: {p}"),
            });
            Ok(())
        })
        .unwrap();
        s
    }

    #[test]
    fn um_pacote_com_de_tudo() {
        let dentro = pacote(&[("a.csv", b"x;y\n1;2")]);
        let p = pacote(&[
            ("Pacientes.csv", b"Nome;CPF\nAna;1"),
            ("fotos/Ana Souza/rosto.JPG", b"\xff\xd8\xff"),
            // Em ordem alfabética: sozinho, o leitor de JSON ordena os campos; com o servidor inteiro, guarda a do arquivo.
            ("fichas/42.json", br#"{"cpf":"1","id":42,"nome":"Ana"}"#),
            ("fichas/43.json", br#"{"cpf":"2","id":43,"nome":"Bia"}"#),
            ("__MACOSX/._x.csv", b"lixo"),
            ("contrato.docx", &pacote(&[("[Content_Types].xml", b"x")])),
            ("outro.zip", &dentro),
            ("virus.exe", b"MZ\0\0"),
            ("ruim.json", b"{\"a\":"),
        ]);
        let s = ve("tudo.zip", &p, false);
        assert_eq!(
            s[..3],
            ["lista Pacientes.csv ", "linhas Nome|CPF/Ana|1", "midia fotos/Ana Souza/rosto.JPG 3 1"],
            "{s:#?}"
        );
        assert!(s[3].starts_with("fora contrato.docx: É um documento de texto. Salve em PDF"), "{s:?}");
        assert_eq!(
            (s[4].as_str(), s[5].as_str()),
            ("pacote outro.zip", format!("pedaco {}", dentro.len()).as_str())
        );
        assert!(s[6].starts_with("fora virus.exe: É um programa") && s[7].contains("o JSON está quebrado"));
        assert_eq!(s[8..], ["lista tudo.zip pacientes", "linhas cpf|id|nome/1|42|Ana/2|43|Bia"]);
        // Boneca russa: a segunda camada para.
        let s = ve("b.zip", &pacote(&[("c.zip", &dentro)]), true);
        assert!(s[0].contains("Envie este separado"), "{s:?}");
    }

    #[test]
    fn pacote_feito_para_derrubar() {
        // Nome que sobe de pasta.
        let s = ve("x.zip", &pacote(&[("../../etc/passwd", b"a;b")]), false);
        assert!(s[0].contains("aponta para fora"), "{s:?}");
        // 80 MB de espaços num JSON que cabe em 80 KB.
        let mut cheio = vec![b' '; 80 << 20];
        cheio[0] = b'[';
        let s = ve("x.zip", &pacote(&[("a.json", &cheio)]), false);
        assert!(s[0].contains("Passa de 64 MB"), "{s:?}");
        // Cortado no meio e com bytes trocados: ou abre, ou diz que não deu.
        let bom = pacote(&[
            ("a.csv", b"Nome;CPF\nAna;1"),
            ("b.json", b"[{\"nome\":\"Ana\"}]"),
            ("c.pdf", b"%PDF-"),
        ]);
        for i in 0..bom.len() {
            ve("x.zip", &bom[..i], false);
            let mut ruim = bom.clone();
            ruim[i] ^= 0x55;
            ve("x.zip", &ruim, false);
        }
    }

    /// Cada um destes cabe em poucos megas e pedia dezenas de gigas, ou horas de conta.
    #[test]
    fn arquivo_pequeno_que_vira_enorme() {
        let agora = std::time::Instant::now();
        let evento = "BEGIN:VEVENT\nDTSTART:20250101T090000\nRRULE:FREQ=DAILY\nEND:VEVENT\n";
        let ics = format!("BEGIN:VCALENDAR\n{}", evento.repeat(20_000));
        assert!(ve("a.ics", ics.as_bytes(), false)[0].contains("cresce demais"));
        // Um registro largo alargava a linha de todos os outros.
        let largo: String = (0..100_000).map(|i| format!("\"c{i}\":1,")).collect();
        let json = format!("[{{{largo}\"x\":1}}{}]", ",{\"a\":1}".repeat(200_000));
        assert!(ve("a.json", json.as_bytes(), false)[0].contains("colunas demais"));
        let fundo = format!("[{{\"nome\":\"Ana\",\"mais\":{{{largo}\"x\":1}}}}]");
        assert!(ve("f.json", fundo.as_bytes(), false)[0].contains("colunas demais"));
        let vcf = format!(
            "BEGIN:VCARD\nFN:Ana\n{}END:VCARD\n{}",
            "TEL:1\n".repeat(200_000),
            "BEGIN:VCARD\nFN:Bia\nEND:VCARD\n".repeat(50_000)
        );
        assert_eq!(ve("a.vcf", vcf.as_bytes(), false)[0], "lista a.vcf contatos");
        let listas: String = (0..200_000).map(|i| format!("\"l{i}\":[1],")).collect();
        assert!(
            ve("b.json", format!("{{{listas}\"x\":[1]}}").as_bytes(), false)[0].contains("listas demais")
        );
        let muitos = format!("[{}1]", "1,".repeat(11_000_000));
        assert!(ve("c.json", muitos.as_bytes(), false)[0].contains("cresce demais"));
        for miolo in ["<td>1", "<td>a<b", "< ", "<script></script>"] {
            let html = format!("<html><table><tr><td>{}", miolo.repeat(400_000));
            assert!(ve("a.xls", html.as_bytes(), false)[0].starts_with("lista a.xls"));
        }
        assert!(agora.elapsed().as_secs() < 60, "{:?}", agora.elapsed());
    }

    #[test]
    fn arquivo_solto_diz_o_que_e() {
        assert_eq!(ve("a.txt", b"Nome\tCPF\nAna\t1", false), ["lista a.txt ", "linhas Nome|CPF/Ana|1"]);
        assert_eq!(
            ve("rel.xls", b"<html><table><tr><td>Nome</td></tr></table>", false),
            ["lista rel.xls ", "linhas Nome"]
        );
        assert!(ve("rel.xls", &[0xD0, 0xCF, 0x11, 0xE0, 0], false)[0].contains("Excel antigo"));
        assert!(
            ve("a.csv", b"Nome;Obs\nAna;\"abriu e nao fechou\nBia;x", false)
                .last()
                .unwrap()
                .contains("uma aspa abre e não fecha")
        );
        assert_eq!(ve("f.pdf", b"%PDF-1", false), ["midia f.pdf 6 -1"]);
        let mut u = vec![0xFF, 0xFE];
        u.extend("Nome;É\nAna;1".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(ve("u.csv", &u, false), ["lista u.csv ", "linhas Nome|É/Ana|1"]);
    }

    /// Um arquivo ruim no meio do pacote não deixa coluna nem linha para trás na lista que é de todos.
    #[test]
    fn um_registro_torto_nao_estraga_os_outros() {
        let largo: String = (0..600).map(|i| format!("\"c{i}\":1,")).collect();
        let torto = format!("[{{\"cpf\":\"9\",\"nome\":\"Caio\"}},{{{largo}\"x\":1}}]");
        let p = pacote(&[
            ("fichas/1.json", br#"[{"cpf":"1","nome":"Ana"}]"#),
            ("fichas/2.json", torto.as_bytes()),
            ("fichas/3.json", br#"[{"cpf":"3","nome":"Bia"}]"#),
        ]);
        let s = ve("tudo.zip", &p, false);
        assert!(s[0].contains("fichas/2.json") && s[0].contains("colunas demais"), "{s:?}");
        assert_eq!(s[1..], ["lista tudo.zip registros", "linhas cpf|nome/1|Ana/3|Bia"]);
    }
}
