//! Põe a assinatura dentro do PDF sem mexer no que já estava lá: tudo entra depois do fim do arquivo original
//! (atualização incremental). Só lê PDF que a crate `papel` fez, e recusa qualquer outro.

use std::{collections::BTreeMap, fmt::Write as _, ops::Range};

use sha2::{Digest, Sha256};
use time::OffsetDateTime;

use crate::cms::{self, Carimbo};

pub struct Pedido<'a> {
    /// Chave privada em PKCS#8. Vazia quando quem assina está longe: aí só [`prepara`] serve.
    pub chave: &'a [u8],
    /// Do titular até a raiz.
    pub cadeia: &'a [Vec<u8>],
    pub titular: &'a str,
    pub em: OffsetDateTime,
    /// OID e valor que o validador do ITI procura no documento de saúde. Ver [`crate::saude`].
    pub marcas: &'a [(String, String)],
    pub carimbo: Option<&'a dyn Carimbo>,
}

fn acha(onde: &[u8], o_que: &[u8]) -> Option<usize> {
    onde.windows(o_que.len()).position(|j| j == o_que)
}

fn acha_do_fim(onde: &[u8], o_que: &[u8]) -> Option<usize> {
    onde.windows(o_que.len()).rposition(|j| j == o_que)
}

fn numero(t: &[u8]) -> Option<usize> {
    let t = t.trim_ascii_start();
    let fim = t.iter().position(|b| !b.is_ascii_digit()).unwrap_or(t.len());
    std::str::from_utf8(t.get(..fim)?).ok()?.parse().ok()
}

/// O número que vem depois de uma chave do dicionário, como em `/Root 83 0 R`.
fn depois_de(dicionario: &[u8], chave: &[u8]) -> Option<usize> {
    numero(dicionario.get(acha(dicionario, chave)? + chave.len()..)?)
}

struct Lido<'a> {
    pdf: &'a [u8],
    trailer: &'a [u8],
    tabela: usize,
}

impl<'a> Lido<'a> {
    fn novo(pdf: &'a [u8]) -> Option<Self> {
        let tabela = numero(pdf.get(acha_do_fim(pdf, b"startxref")? + 9..)?)?;
        let t = pdf.get(tabela..)?;
        if !t.starts_with(b"xref\n0 ") {
            return None;
        }
        let comeco = acha_do_fim(t, b"trailer")? + 7;
        Some(Self { pdf, trailer: t.get(comeco..acha_do_fim(t, b"startxref")?)?, tabela })
    }

    /// Só o miolo do dicionário do objeto, sem `<<` e `>>`.
    fn dicionario(&self, n: usize) -> Option<&'a [u8]> {
        // Linhas da tabela têm 20 bytes, depois de "xref\n0 N\n".
        let t = self.pdf.get(self.tabela + 5..)?;
        let linhas = t.get(t.iter().position(|b| *b == b'\n')? + 1..)?;
        let onde = numero(linhas.get(n * 20..n * 20 + 10)?)?;
        let o = self.pdf.get(onde..)?;
        let comeco = format!("{n} 0 obj");
        if !o.starts_with(comeco.as_bytes()) {
            return None;
        }
        let o = o.get(..acha(o, b"endobj")?)?.trim_ascii();
        o.get(comeco.len()..)?.trim_ascii().strip_prefix(b"<<")?.strip_suffix(b">>")
    }
}

/// Texto do PDF em UTF-16, escrito em hexadecimal: nome com acento passa por qualquer leitor.
fn texto(t: &str) -> String {
    let mut s = String::from("<FEFF");
    for u in t.encode_utf16() {
        let _ = write!(s, "{u:04X}");
    }
    s.push('>');
    s
}

fn hexa(b: &[u8]) -> String {
    b.iter().fold(String::with_capacity(b.len() * 2), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

fn data(d: OffsetDateTime) -> String {
    let (h, m, _) = d.offset().as_hms();
    let sinal = if h < 0 || m < 0 { '-' } else { '+' };
    format!(
        "(D:{}{:02}{:02}{:02}{:02}{:02}{sinal}{:02}'{:02}')",
        d.year(),
        d.month() as u8,
        d.day(),
        d.hour(),
        d.minute(),
        d.second(),
        h.unsigned_abs(),
        m.unsigned_abs()
    )
}

const FAIXA: &str = "/ByteRange[0 0000000000 0000000000 0000000000]";

/// O papel com o lugar da assinatura feito, esperando por ela.
pub struct Aberto<'a> {
    sai: Vec<u8>,
    /// Onde fica o `<` da assinatura, e quantos bytes cabem nela.
    abre: usize,
    espaco: usize,
    cms: cms::Aberta<'a>,
    cadeia: &'a [Vec<u8>],
}

/// Com a chave na mão, de uma vez só.
///
/// # Errors
/// PDF que não é da crate `papel`, chave que não assina ou carimbo que não veio. O texto é para o registro.
pub fn assina(pdf: &[u8], p: &Pedido<'_>) -> Result<Vec<u8>, String> {
    let a = prepara(pdf, p)?;
    let assinatura = cms::com_a_chave(p.chave, a.cms.dados())?;
    a.fecha(&assinatura, p.carimbo)
}

/// Faz o lugar e diz o que se assina. A chave do pedido não entra aqui.
///
/// # Errors
/// PDF que não é da crate `papel`.
pub fn prepara<'a>(pdf: &[u8], p: &Pedido<'a>) -> Result<Aberto<'a>, String> {
    let nao_e_nosso = || "pdf: formato inesperado".to_owned();
    let l = Lido::novo(pdf).ok_or_else(nao_e_nosso)?;
    let proximo = depois_de(l.trailer, b"/Size").ok_or_else(nao_e_nosso)?;
    let raiz = depois_de(l.trailer, b"/Root").ok_or_else(nao_e_nosso)?;
    let info = depois_de(l.trailer, b"/Info").ok_or_else(nao_e_nosso)?;
    let catalogo = l.dicionario(raiz).ok_or_else(nao_e_nosso)?;
    let paginas =
        l.dicionario(depois_de(catalogo, b"/Pages").ok_or_else(nao_e_nosso)?).ok_or_else(nao_e_nosso)?;
    let primeira = depois_de(paginas, b"/Kids[").ok_or_else(nao_e_nosso)?;
    let pagina = l.dicionario(primeira).ok_or_else(nao_e_nosso)?;
    let sobre = l.dicionario(info).ok_or_else(nao_e_nosso)?;
    if acha(catalogo, b"/AcroForm").is_some() || acha(pagina, b"/Annots").is_some() {
        return Err(nao_e_nosso());
    }
    let (campo, dela) = (proximo, proximo + 1);

    let mut sai = Vec::with_capacity(pdf.len() + 64 * 1024);
    sai.extend_from_slice(pdf);
    if !pdf.ends_with(b"\n") {
        sai.push(b'\n');
    }
    let mut onde: BTreeMap<usize, usize> = BTreeMap::new();
    let mut poe = |sai: &mut Vec<u8>, n: usize, partes: &[&[u8]]| {
        onde.insert(n, sai.len());
        sai.extend_from_slice(format!("{n} 0 obj\n<<").as_bytes());
        for parte in partes {
            sai.extend_from_slice(parte);
        }
        sai.extend_from_slice(b">>\nendobj\n");
    };
    poe(&mut sai, raiz, &[catalogo, format!("/AcroForm<</Fields[{campo} 0 R]/SigFlags 3>>").as_bytes()]);
    let ordem: &[u8] = if acha(pagina, b"/Tabs").is_some() { b"" } else { b"/Tabs/S" };
    poe(&mut sai, primeira, &[pagina, ordem, format!("/Annots[{campo} 0 R]").as_bytes()]);

    // Onde o ITI manda procurar os OIDs a página dele não diz. No dicionário Info é onde a Lacuna e a BRy põem, e os
    // documentos delas passam no validador (LacunaSoftware/PkiSuiteSamples, receita_simples_rest.py).
    let mut marcas = String::new();
    for (oid, valor) in p.marcas {
        if !oid.bytes().all(|b| b.is_ascii_digit() || b == b'.')
            || !valor.bytes().all(|b| b.is_ascii_alphanumeric())
        {
            return Err("marca de saúde fora do formato".into());
        }
        let _ = write!(marcas, "/{oid}({valor})");
    }
    poe(&mut sai, info, &[sobre, marcas.as_bytes()]);

    // Campo sem tamanho: quem lê o papel vê o quadro desenhado no corpo, e o leitor de PDF mostra a assinatura no
    // painel dele.
    let descricao = texto(&format!("Assinatura digital de {}", p.titular));
    poe(
        &mut sai,
        campo,
        &[format!(
            "/Type/Annot/Subtype/Widget/FT/Sig/T(Assinatura1)/TU{descricao}/F 132/Rect[0 0 0 0]/P {primeira} 0 R/V {dela} 0 R"
        )
        .as_bytes()],
    );

    let espaco = cms::tamanho(p.cadeia, p.carimbo.is_some());
    let inicio = sai.len();
    poe(
        &mut sai,
        dela,
        &[
            format!("/Type/Sig/Filter/Adobe.PPKLite/SubFilter/ETSI.CAdES.detached{FAIXA}/Contents<").as_bytes(),
            &vec![b'0'; espaco * 2],
            // P 2: depois de assinado, só dá para preencher campo e assinar de novo. Sem `/Perms`, como o guia do ITI.
            format!(
                ">/M{}/Name{}/Reference[<</Type/SigRef/TransformMethod/DocMDP/TransformParams<</Type/TransformParams/P 2/V/1.2>>>>]",
                data(p.em),
                texto(p.titular)
            )
            .as_bytes(),
        ],
    );

    let tabela = sai.len();
    sai.extend_from_slice(b"xref\n");
    for (n, o) in &onde {
        sai.extend_from_slice(format!("{n} 1\n{o:010} 00000 n \n").as_bytes());
    }
    // O primeiro identificador é do documento e fica; o segundo é desta versão.
    let id = acha(l.trailer, b"/ID[").ok_or_else(nao_e_nosso)? + 4;
    let id = primeiro_texto(l.trailer.get(id..).unwrap_or_default()).ok_or_else(nao_e_nosso)?;
    let versao = hexa(&Sha256::digest(&sai)[..16]);
    sai.extend_from_slice(
        format!("trailer\n<</Size {}/Root {raiz} 0 R/Info {info} 0 R/Prev {}/ID[", dela + 1, l.tabela)
            .as_bytes(),
    );
    sai.extend_from_slice(id);
    sai.extend_from_slice(format!("<{versao}>]>>\nstartxref\n{tabela}\n%%EOF\n").as_bytes());

    // Agora que todo mundo tem lugar, escreve o que está coberto: tudo menos o `<...>` da própria assinatura.
    let abre =
        inicio + acha(sai.get(inicio..).unwrap_or_default(), b"/Contents<").ok_or_else(nao_e_nosso)? + 9;
    let fecha = abre + espaco * 2 + 2;
    let faixa = format!("/ByteRange[0 {abre:010} {fecha:010} {:010}]", sai.len() - fecha);
    let lugar =
        inicio + acha(sai.get(inicio..).unwrap_or_default(), FAIXA.as_bytes()).ok_or_else(nao_e_nosso)?;
    troca(&mut sai, lugar..lugar + FAIXA.len(), faixa.as_bytes()).ok_or_else(nao_e_nosso)?;

    let cms = cms::prepara(&resumo(&sai, abre, fecha), p.cadeia, p.carimbo.is_some())?;
    Ok(Aberto { sai, abre, espaco, cms, cadeia: p.cadeia })
}

impl Aberto<'_> {
    /// O único pedaço que pode sair daqui: o SHA-256 do que se assina.
    #[must_use]
    pub fn resumo(&self) -> [u8; 32] {
        self.cms.resumo()
    }

    /// Põe a assinatura no lugar e confere antes de entregar.
    ///
    /// # Errors
    /// Assinatura que não é deste papel ou deste certificado.
    pub fn fecha(self, assinatura: &[u8], carimbo: Option<&dyn Carimbo>) -> Result<Vec<u8>, String> {
        let Self { mut sai, abre, espaco, cms, cadeia } = self;
        let cms = cms.fecha(assinatura, carimbo)?;
        if cms.len() > espaco {
            return Err("assinatura maior que o espaço".into());
        }
        troca(&mut sai, abre + 1..abre + 1 + cms.len() * 2, hexa(&cms).as_bytes())
            .ok_or("pdf: formato inesperado")?;

        // Papel com assinatura quebrada é pior que papel sem: confere antes de entregar.
        let folha = confere(&sai).ok_or("a assinatura feita não se confirma")?;
        if Some(&folha) == cadeia.first() { Ok(sai) } else { Err("assinou com outro certificado".into()) }
    }
}

fn troca(onde: &mut [u8], faixa: Range<usize>, por: &[u8]) -> Option<()> {
    let l = onde.get_mut(faixa).filter(|l| l.len() == por.len())?;
    l.copy_from_slice(por);
    Some(())
}

/// O texto entre parênteses ou sinais no começo, como está escrito, com as fugas.
fn primeiro_texto(t: &[u8]) -> Option<&[u8]> {
    if t.first()? == &b'<' {
        return t.get(..=t.iter().position(|b| *b == b'>')?);
    }
    let (mut fundo, mut i) = (0usize, 0usize);
    loop {
        match *t.get(i)? {
            b'\\' => i += 1,
            b'(' => fundo += 1,
            b')' => {
                fundo = fundo.checked_sub(1)?;
                if fundo == 0 {
                    return t.get(..=i);
                }
            }
            _ => {}
        }
        i += 1;
    }
}

fn resumo(pdf: &[u8], abre: usize, fecha: usize) -> [u8; 32] {
    Sha256::new()
        .chain_update(pdf.get(..abre).unwrap_or_default())
        .chain_update(pdf.get(fecha..).unwrap_or_default())
        .finalize()
        .into()
}

/// Confere a última assinatura de um papel daqui: cobre o arquivo todo e a conta fecha. Devolve o certificado de
/// quem assinou. Não confere a cadeia nem se o certificado foi cancelado.
#[must_use]
pub fn confere(pdf: &[u8]) -> Option<Vec<u8>> {
    let r = acha_do_fim(pdf, b"/ByteRange[")? + 11;
    let faixa = pdf.get(r..r + pdf.get(r..)?.iter().position(|b| *b == b']')?)?;
    let n: Vec<usize> = faixa.split(|b| *b == b' ').filter_map(numero).collect();
    let [0, abre, fecha, resto] = n[..] else { return None };
    if fecha.checked_add(resto)? != pdf.len() || abre >= fecha {
        return None;
    }
    let dentro = pdf.get(abre..fecha)?.strip_prefix(b"<")?.strip_suffix(b">")?;
    let mut cms = Vec::with_capacity(dentro.len() / 2);
    for par in dentro.chunks_exact(2) {
        cms.push(u8::from_str_radix(std::str::from_utf8(par).ok()?, 16).ok()?);
    }
    cms::confere(&cms, &resumo(pdf, abre, fecha))
}
