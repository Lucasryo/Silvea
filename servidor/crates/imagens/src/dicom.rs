//! Leitura do DICOM enquanto o arquivo passa, sem guardá-lo na memória. É nossa, e curta, por três motivos: as
//! bibliotecas prontas leem do disco ou do arquivo inteiro; delas usaríamos trinta campos; e o arquivo vem de fora, então
//! cada tamanho escrito nele é uma mentira possível. Aqui nada é reservado por causa de um número do arquivo: só se guarda
//! o que chegou, até o teto de cada campo, e o resto é pulado sem copiar.
//!
//! Lê o DICOM com cabeçalho (Part 10), nas ordens implícita e explícita. Os pixels não são abertos: anota-se onde está
//! cada quadro, e o visor pede só o que vai mostrar.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

/// Campo maior que isto não é lido, só pulado.
const CAMPO: usize = 64 << 10;
/// A tabela de onde começa cada quadro cresce com o filme.
const TABELA: usize = 512 << 10;
const FUNDO: usize = 12;
const CAMPOS: u32 = 300_000;
const PARTES: usize = 100_000;
pub const QUADROS: usize = 20_000;

/// O arquivo não serve. O texto vai para quem instalou o aparelho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ruim(pub &'static str);
const TORTO: Ruim = Ruim("O arquivo DICOM está quebrado por dentro.");
const CORTADO: Ruim = Ruim("O arquivo DICOM veio pela metade.");

const SEM_FIM: u32 = u32::MAX;
const PIXELS: u32 = 0x7FE0_0010;
const PDF: u32 = 0x0042_0011;
const REGIOES: u32 = 0x0018_6011;
const DE_TODOS: u32 = 0x5200_9229;
const MEDIDA_DO_PIXEL: u32 = 0x0028_9110;
const PALETAS: [u32; 3] = [0x0028_1201, 0x0028_1202, 0x0028_1203];

/// O que se guarda da raiz. Fora daqui, passa direto.
const RAIZ: &[u32] = &[
    0x0002_0010,
    0x0008_0005,
    0x0008_0016,
    0x0008_0018,
    0x0008_0020,
    0x0008_0021,
    0x0008_0022,
    0x0008_0023,
    0x0008_0030,
    0x0008_0031,
    0x0008_0032,
    0x0008_0033,
    0x0008_0050,
    0x0008_0060,
    0x0008_0070,
    0x0008_0201,
    0x0008_1030,
    0x0008_103E,
    0x0008_1090,
    0x0008_2144,
    0x0010_0010,
    0x0010_0020,
    0x0010_0030,
    0x0010_0040,
    0x0018_0040,
    0x0018_1063,
    0x0018_1065,
    0x0018_1114,
    0x0018_1164,
    0x0020_000D,
    0x0020_000E,
    0x0020_0011,
    0x0020_0013,
    0x0020_0060,
    0x0028_0002,
    0x0028_0004,
    0x0028_0006,
    0x0028_0008,
    0x0028_0010,
    0x0028_0011,
    0x0028_0030,
    0x0028_0034,
    0x0028_0100,
    0x0028_0101,
    0x0028_0102,
    0x0028_0103,
    0x0028_1050,
    0x0028_1051,
    0x0028_1052,
    0x0028_1053,
    0x0028_1101,
    0x0028_1102,
    0x0028_1103,
    0x0042_0012,
    0x2050_0020,
];

type Campos = BTreeMap<u32, Vec<u8>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Que {
    Outra,
    Regioes,
    Regiao,
    DeTodos,
    MedidaDoPixel,
}
struct Nivel {
    que: Que,
    item: bool,
    fim: Option<u64>,
    implicito: bool,
}

#[derive(PartialEq, Eq)]
enum Estado {
    Comeco,
    Campos,
    Partes,
    Fim,
}

pub struct Leitor {
    estado: Estado,
    buf: Vec<u8>,
    p: usize,
    /// Onde `buf` começa no arquivo.
    base: u64,
    pula: u64,
    implicito: bool,
    no_grupo_2: bool,
    niveis: Vec<Nivel>,
    lidos: u32,
    raiz: Campos,
    regioes: Vec<Campos>,
    pixels: Option<(u64, u64)>,
    pdf: Option<(u64, u64)>,
    paletas: [Option<(u64, u64)>; 3],
    tabela: Vec<u32>,
    partes: Vec<(u64, u32)>,
    /// Os pedaços de agora são da miniatura que alguns aparelhos põem dentro: passam sem ficar.
    da_miniatura: bool,
    amostra: Option<Amostra>,
}

/// A miniatura da lista: alguns pontos do primeiro quadro, colhidos enquanto ele passa.
struct Amostra {
    w: u64,
    h: u64,
    /// Onde está cada ponto no arquivo, em ordem.
    onde: Vec<u64>,
    /// Bytes de cada ponto.
    n: usize,
    valores: Vec<u8>,
}
/// O lado maior da miniatura.
const MINI: u64 = 112;

enum Passo {
    Andou,
    Falta,
}

impl Default for Leitor {
    fn default() -> Self {
        Self {
            estado: Estado::Comeco,
            buf: vec![],
            p: 0,
            base: 0,
            pula: 0,
            implicito: false,
            no_grupo_2: true,
            niveis: vec![],
            lidos: 0,
            raiz: Campos::new(),
            regioes: vec![],
            pixels: None,
            pdf: None,
            paletas: [None; 3],
            tabela: vec![],
            partes: vec![],
            da_miniatura: false,
            amostra: None,
        }
    }
}

fn u16_(b: &[u8]) -> u16 {
    b.get(..2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
}
fn u32_(b: &[u8]) -> u32 {
    b.get(..4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

impl Leitor {
    /// O pedaço seguinte do arquivo, na ordem.
    ///
    /// # Errors
    /// Quando o arquivo não é DICOM ou está quebrado.
    pub fn come(&mut self, mut novo: &[u8]) -> Result<(), Ruim> {
        if self.estado == Estado::Fim && self.pula == 0 {
            return Ok(());
        }
        if self.pula > 0 {
            let n = usize::try_from(self.pula).unwrap_or(usize::MAX).min(novo.len());
            if let Some(a) = &mut self.amostra {
                a.colhe(self.base, &novo[..n]);
            }
            self.pula -= n as u64;
            self.base += n as u64;
            novo = &novo[n..];
        }
        self.buf.extend_from_slice(novo);
        while self.pula == 0 && matches!(self.passo()?, Passo::Andou) {}
        self.buf.drain(..self.p);
        self.base += self.p as u64;
        self.p = 0;
        if self.estado == Estado::Fim {
            self.buf = vec![];
        }
        Ok(())
    }

    fn onde(&self) -> u64 {
        self.base + self.p as u64
    }
    /// Anda `n` bytes, os que chegaram e os que ainda vêm.
    fn anda(&mut self, n: u64) {
        let ha = (self.buf.len() - self.p) as u64;
        let ja = ha.min(n);
        if let Some(a) = &mut self.amostra {
            a.colhe(self.base, &self.buf);
        }
        self.p += usize::try_from(ja).unwrap_or(0);
        self.pula = n - ja;
        if self.pula > 0 {
            self.base += self.p as u64;
            self.buf.clear();
            self.p = 0;
        }
    }

    fn passo(&mut self) -> Result<Passo, Ruim> {
        match self.estado {
            Estado::Fim => Ok(Passo::Falta),
            Estado::Comeco => {
                if self.buf.len() < 132 {
                    return Ok(Passo::Falta);
                }
                if &self.buf[128..132] != b"DICM" {
                    return Err(Ruim("O arquivo diz que é DICOM, mas não tem o cabeçalho de um."));
                }
                self.p = 132;
                self.estado = Estado::Campos;
                Ok(Passo::Andou)
            }
            Estado::Partes => self.parte(),
            Estado::Campos => self.campo(),
        }
    }

    /// Um quadro apertado, ou um pedaço dele. O primeiro é a tabela de onde cada quadro começa.
    fn parte(&mut self) -> Result<Passo, Ruim> {
        let Some(c) = self.buf.get(self.p..self.p + 8) else { return Ok(Passo::Falta) };
        let (tag, n) = (u32::from(u16_(c)) << 16 | u32::from(u16_(&c[2..])), u32_(&c[4..]));
        match tag {
            0xFFFE_E0DD => {
                self.p += 8;
                self.estado = if self.da_miniatura { Estado::Campos } else { Estado::Fim };
                self.da_miniatura = false;
            }
            0xFFFE_E000 if n != SEM_FIM && self.da_miniatura => {
                self.lidos += 1;
                if self.lidos > CAMPOS {
                    return Err(TORTO);
                }
                self.p += 8;
                self.anda(n.into());
            }
            0xFFFE_E000 if n != SEM_FIM => {
                if self.pixels.is_none() {
                    let n = n as usize;
                    if n <= TABELA {
                        let Some(t) = self.buf.get(self.p + 8..self.p + 8 + n) else {
                            return Ok(Passo::Falta);
                        };
                        self.tabela = t.chunks_exact(4).map(u32_).collect();
                    }
                    self.p += 8;
                    self.anda(n as u64);
                    self.pixels = Some((self.onde() + self.pula, 0));
                    return Ok(Passo::Andou);
                }
                if self.partes.len() >= PARTES {
                    return Err(TORTO);
                }
                self.p += 8;
                self.partes.push((self.onde(), n));
                self.anda(n.into());
            }
            _ => return Err(TORTO),
        }
        Ok(Passo::Andou)
    }

    fn campo(&mut self) -> Result<Passo, Ruim> {
        let onde = self.onde();
        while let Some(f) = self.niveis.last().and_then(|n| n.fim) {
            if onde < f {
                break;
            }
            if onde > f {
                return Err(TORTO);
            }
            self.niveis.pop();
        }
        let b = &self.buf[self.p..];
        if b.len() < 8 {
            return Ok(Passo::Falta);
        }
        self.lidos += 1;
        if self.lidos > CAMPOS {
            return Err(TORTO);
        }
        let (grupo, elemento) = (u16_(b), u16_(&b[2..]));
        let tag = u32::from(grupo) << 16 | u32::from(elemento);
        if grupo == 0xFFFE {
            return self.divisa(tag, u32_(&b[4..]));
        }
        if self.no_grupo_2 && grupo != 2 {
            self.no_grupo_2 = false;
            self.implicito = match self.texto(0x0002_0010).as_str() {
                "1.2.840.10008.1.2" => true,
                "1.2.840.10008.1.2.2" | "1.2.840.10008.1.2.1.99" => {
                    return Err(Ruim("O arquivo usa uma compactação antiga que a Silvea não lê."));
                }
                _ => false,
            };
        }
        let implicito = !self.no_grupo_2 && self.niveis.last().map_or(self.implicito, |n| n.implicito);
        let (cabeca, n, sequencia, desconhecido) = if implicito {
            let n = u32_(&b[4..]);
            (
                8,
                n,
                (n == SEM_FIM && tag != PIXELS) || [REGIOES, DE_TODOS, MEDIDA_DO_PIXEL].contains(&tag),
                false,
            )
        } else {
            let vr = [b[4], b[5]];
            if !vr.iter().all(u8::is_ascii_uppercase) {
                return Err(TORTO);
            }
            if matches!(
                &vr,
                b"OB"
                    | b"OD"
                    | b"OF"
                    | b"OL"
                    | b"OV"
                    | b"OW"
                    | b"SQ"
                    | b"SV"
                    | b"UC"
                    | b"UN"
                    | b"UR"
                    | b"UT"
                    | b"UV"
            ) {
                if b.len() < 12 {
                    return Ok(Passo::Falta);
                }
                let n = u32_(&b[8..]);
                (12, n, &vr == b"SQ" || (&vr == b"UN" && n == SEM_FIM && tag != PIXELS), &vr == b"UN")
            } else {
                (8, u16_(&b[6..]).into(), false, false)
            }
        };
        if tag == PIXELS && n == SEM_FIM && !self.niveis.is_empty() {
            self.p += cabeca;
            self.da_miniatura = true;
            self.estado = Estado::Partes;
            return Ok(Passo::Andou);
        }
        if tag == PIXELS && self.niveis.is_empty() {
            self.p += cabeca;
            if n == SEM_FIM {
                self.estado = Estado::Partes;
            } else {
                self.pixels = Some((self.onde(), n.into()));
                self.amostra = self.escolhe_pontos(n.into());
                self.estado = Estado::Fim;
                self.anda(n.into());
            }
            return Ok(Passo::Andou);
        }
        if sequencia {
            let que = match (tag, self.niveis.last().map(|n| n.que)) {
                (REGIOES, None) => Que::Regioes,
                (DE_TODOS, None) => Que::DeTodos,
                (MEDIDA_DO_PIXEL, Some(Que::DeTodos)) => Que::MedidaDoPixel,
                _ => Que::Outra,
            };
            self.p += cabeca;
            if que == Que::Outra && n != SEM_FIM {
                self.anda(n.into());
                return Ok(Passo::Andou);
            }
            return self.entra(que, false, n, implicito || desconhecido);
        }
        if n == SEM_FIM {
            return Err(TORTO);
        }
        let tamanho = n as usize;
        let quero = match self.niveis.last().map(|n| n.que) {
            None => RAIZ.binary_search(&tag).is_ok(),
            // O que interessa de uma região é número. Guardar o resto deixaria um arquivo encher a memória.
            Some(Que::Regiao) => grupo == 0x0018 && n <= 16,
            Some(Que::MedidaDoPixel) => tag == 0x0028_0030,
            _ => false,
        };
        if quero && tamanho <= CAMPO {
            let Some(v) = b.get(cabeca..cabeca + tamanho) else { return Ok(Passo::Falta) };
            let v = v.to_vec();
            match self.niveis.last().map(|n| n.que) {
                Some(Que::Regiao) => {
                    if let Some(r) = self.regioes.last_mut() {
                        r.insert(tag, v);
                    }
                }
                _ => {
                    self.raiz.entry(tag).or_insert(v);
                }
            }
            self.p += cabeca + tamanho;
            return Ok(Passo::Andou);
        }
        self.p += cabeca;
        if self.niveis.is_empty() {
            let aqui = Some((self.onde(), u64::from(n)));
            if tag == PDF {
                self.pdf = aqui;
            } else if let Some(i) = PALETAS.iter().position(|t| *t == tag) {
                self.paletas[i] = aqui;
            }
        }
        self.anda(n.into());
        Ok(Passo::Andou)
    }

    fn entra(&mut self, que: Que, item: bool, n: u32, implicito: bool) -> Result<Passo, Ruim> {
        if self.niveis.len() >= FUNDO {
            return Err(TORTO);
        }
        let fim = (n != SEM_FIM).then(|| self.onde() + u64::from(n));
        // Cabe no que está em volta?
        if let (Some(f), Some(fora)) = (fim, self.niveis.iter().rev().find_map(|n| n.fim))
            && f > fora
        {
            return Err(TORTO);
        }
        self.niveis.push(Nivel { que, item, fim, implicito });
        Ok(Passo::Andou)
    }

    /// Começo e fim de item e de sequência.
    fn divisa(&mut self, tag: u32, n: u32) -> Result<Passo, Ruim> {
        let Some(n0) = self.niveis.last() else { return Err(TORTO) };
        let (que, item, implicito) = (n0.que, n0.item, n0.implicito);
        self.p += 8;
        match (tag, item) {
            (0xFFFE_E000, false) => {
                let que = if que == Que::Regioes {
                    if self.regioes.len() >= 64 {
                        return Err(TORTO);
                    }
                    self.regioes.push(Campos::new());
                    Que::Regiao
                } else {
                    que
                };
                self.entra(que, true, n, implicito)
            }
            (0xFFFE_E00D, true) | (0xFFFE_E0DD, false) => {
                self.niveis.pop();
                Ok(Passo::Andou)
            }
            _ => Err(TORTO),
        }
    }

    /// Só do que é cinza ou cor por ponto. O apertado e o de paleta, o visor mostra direto.
    fn escolhe_pontos(&self, tamanho: u64) -> Option<Amostra> {
        let (h, w) = (u64::from(self.n16(0x0028_0010)), u64::from(self.n16(0x0028_0011)));
        let (amostras, bits) = (u64::from(self.n16(0x0028_0002).max(1)), self.n16(0x0028_0100));
        let foto = self.texto(0x0028_0004);
        let cinza = foto.starts_with("MONOCHROME") && amostras == 1;
        let cor = matches!(foto.as_str(), "RGB" | "YBR_FULL") && amostras == 3 && bits == 8;
        if w == 0 || h == 0 || !(cinza || cor) || !(bits == 8 || bits == 16) {
            return None;
        }
        let bytes = u64::from(bits / 8);
        let passo = if cor && self.n16(0x0028_0006) == 0 { 3 } else { bytes };
        if w * h * amostras * bytes > tamanho {
            return None;
        }
        let maior = w.max(h).max(MINI);
        let (mw, mh) = ((w * MINI / maior).max(1), (h * MINI / maior).max(1));
        let (mw, mh) = if w.max(h) <= MINI { (w, h) } else { (mw, mh) };
        let inicio = self.onde();
        let onde = (0..mh).flat_map(|y| (0..mw).map(move |x| (y, x)));
        let onde =
            onde.map(|(y, x)| inicio + ((2 * y + 1) * h / (2 * mh) * w + (2 * x + 1) * w / (2 * mw)) * passo);
        Some(Amostra {
            w: mw,
            h: mh,
            onde: onde.collect(),
            n: usize::try_from(bytes).unwrap_or(1),
            valores: vec![],
        })
    }

    /// Oito bits, com o brilho que o aparelho pediu, ou o da própria imagem.
    fn miniatura(&self) -> Option<Value> {
        let a = self.amostra.as_ref()?;
        if a.valores.len() != a.onde.len() * a.n {
            return None;
        }
        let guardados = self.n16(0x0028_0101).clamp(1, 16);
        let sinal = self.n16(0x0028_0103) == 1;
        let v: Vec<f64> = if a.n == 1 {
            a.valores.iter().map(|v| f64::from(*v)).collect()
        } else {
            let mascara = (1u32 << guardados) - 1;
            a.valores
                .chunks_exact(2)
                .map(|c| {
                    let v = u32::from(u16_(c)) & mascara;
                    let negativo = sinal && v >> (guardados - 1) & 1 == 1;
                    f64::from(v) - if negativo { f64::from(1u32 << guardados) } else { 0.0 }
                })
                .collect()
        };
        let um = |t: u32| self.numeros(t).first().copied();
        let (vezes, mais) =
            (um(0x0028_1053).filter(|v| *v != 0.0).unwrap_or(1.0), um(0x0028_1052).unwrap_or(0.0));
        let v: Vec<f64> = v.into_iter().map(|v| v * vezes + mais).collect();
        let (de, ate) = match (um(0x0028_1050), um(0x0028_1051)) {
            (Some(c), Some(l)) if l >= 1.0 => (c - l / 2.0, c + l / 2.0),
            _ if a.n == 1 => (0.0, 255.0),
            _ => v.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v))),
        };
        let avesso = self.texto(0x0028_0004) == "MONOCHROME1" || self.texto(0x2050_0020) == "INVERSE";
        let b: Vec<u8> = v
            .iter()
            .map(|v| {
                let t = ((v - de) / (ate - de).max(1e-6)).clamp(0.0, 1.0);
                ((if avesso { 1.0 - t } else { t }) * 255.0) as u8
            })
            .collect();
        Some(json!({ "w": a.w, "h": a.h, "b": base64(&b) }))
    }

    fn cru(&self, tag: u32) -> &[u8] {
        self.raiz.get(&tag).map_or(&[], Vec::as_slice)
    }
    fn texto(&self, tag: u32) -> String {
        letras(self.cru(tag), self.cru(0x0008_0005))
    }
    fn curto(&self, tag: u32, max: usize) -> Option<String> {
        Some(self.texto(tag).chars().take(max).collect::<String>().trim().to_owned())
            .filter(|t| !t.is_empty())
    }
    fn n16(&self, tag: u32) -> u32 {
        u16_(self.cru(tag)).into()
    }
    fn numeros(&self, tag: u32) -> Vec<f64> {
        numeros(&self.texto(tag))
    }

    /// O arquivo acabou. `fuso` é o da clínica, para o aparelho que não diz o dele.
    ///
    /// # Errors
    /// Quando faltou um pedaço ou não há nada para mostrar.
    pub fn fecha(self, fuso: UtcOffset) -> Result<Lido, Ruim> {
        if self.pula > 0
            || self.estado == Estado::Comeco
            || (self.estado == Estado::Campos && !self.buf.is_empty())
        {
            return Err(CORTADO);
        }
        // Sem a marca do fim, vale se o último pedaço chegou inteiro.
        if self.estado == Estado::Partes && !self.buf.is_empty() {
            return Err(CORTADO);
        }
        let (Some(estudo), Some(serie), Some(instancia)) =
            (self.curto(0x0020_000D, 64), self.curto(0x0020_000E, 64), self.curto(0x0008_0018, 64))
        else {
            return Err(Ruim("O arquivo não diz de que exame é."));
        };
        let dados = self.dados();
        let quadros = dados["quadros"].as_i64().and_then(|q| i32::try_from(q).ok()).unwrap_or(1).max(1);
        let deslocado = self.texto(0x0008_0201);
        let fuso = le_fuso(&deslocado).unwrap_or(fuso);
        let dia_e_hora = |d: u32, h: u32| {
            let dia = le_dia(&self.texto(d))?;
            let hora = le_hora(&self.texto(h)).unwrap_or(Time::MIDNIGHT);
            Some(PrimitiveDateTime::new(dia, hora).assume_offset(fuso))
        };
        let feito_em = dia_e_hora(0x0008_0020, 0x0008_0030)
            .or_else(|| dia_e_hora(0x0008_0021, 0x0008_0031))
            .or_else(|| dia_e_hora(0x0008_0022, 0x0008_0032))
            .or_else(|| dia_e_hora(0x0008_0023, 0x0008_0033))
            .filter(|q| (1950..2200).contains(&q.year()));
        Ok(Lido {
            nome: gente(&self.texto(0x0010_0010)),
            codigo: self.curto(0x0010_0020, 64),
            nascimento: le_dia(&self.texto(0x0010_0030)),
            sexo: self.curto(0x0010_0040, 1).filter(|s| ["M", "F", "O"].contains(&s.as_str())),
            acesso: self.curto(0x0008_0050, 16),
            feito_em,
            modalidade: self.curto(0x0008_0060, 16),
            descricao: self.curto(0x0008_1030, 64),
            maquina: self.curto(0x0008_1090, 64).or_else(|| self.curto(0x0008_0070, 64)),
            serie_numero: self.texto(0x0020_0011).trim().parse().ok(),
            serie_descricao: self.curto(0x0008_103E, 64),
            numero: self.texto(0x0020_0013).trim().parse().ok(),
            estudo,
            serie,
            instancia,
            quadros,
            dados,
        })
    }

    /// O que o visor usa para desenhar.
    fn dados(&self) -> Value {
        if let Some((onde, n)) = self.pdf {
            return json!({ "pdf": [onde, n], "quadros": 1 });
        }
        let (linhas, colunas) = (self.n16(0x0028_0010), self.n16(0x0028_0011));
        let Some((onde, tamanho)) = self.pixels.filter(|_| linhas > 0 && colunas > 0) else {
            return json!({ "quadros": 1 });
        };
        let amostras = self.n16(0x0028_0002).max(1);
        let bits = self.n16(0x0028_0100).max(1);
        let foto = self.texto(0x0028_0004);
        let ditos = self.numeros(0x0028_0008).first().map_or(1, |q| q.clamp(1.0, QUADROS as f64) as usize);
        let mut d = json!({
            "linhas": linhas, "colunas": colunas, "amostras": amostras, "bits": bits,
            "guardados": self.n16(0x0028_0101).clamp(1, bits), "alto": self.n16(0x0028_0102),
            "sinal": self.n16(0x0028_0103) == 1, "foto": foto, "planar": self.n16(0x0028_0006) == 1,
            "sintaxe": self.texto(0x0002_0010),
        });
        if self.partes.is_empty() {
            // Cor pela metade ocupa dois bytes por ponto; o resto, um por amostra.
            let por_ponto =
                if foto == "YBR_FULL_422" { 2 } else { u64::from(amostras) * u64::from(bits.div_ceil(8)) };
            let um = u64::from(linhas) * u64::from(colunas) * por_ponto;
            // O filme que diz ter mil quadros e traz dez, tem dez.
            let quadros = (ditos as u64).min(tamanho / um.max(1));
            d["quadros"] = quadros.max(1).into();
            if quadros > 0 {
                d["pixels"] = json!([onde, um]);
            }
        } else {
            let partes = self.por_quadro(ditos, onde);
            d["quadros"] = partes.len().max(1).into();
            d["partes"] = json!(partes);
        }
        self.escala(&mut d);
        self.brilho(&mut d);
        if let Some(m) = self.miniatura() {
            d["mini"] = m;
        }
        d
    }

    /// Em que pedaços do arquivo está cada quadro.
    fn por_quadro(&self, quadros: usize, comeco: u64) -> Vec<Vec<(u64, u32)>> {
        if self.partes.len() == quadros || self.partes.len() > QUADROS && self.tabela.is_empty() {
            return self.partes.iter().take(QUADROS).map(|p| vec![*p]).collect();
        }
        if quadros == 1 {
            return vec![self.partes.clone()];
        }
        if self.tabela.len() >= 2 {
            let mut saiu: Vec<Vec<(u64, u32)>> = vec![vec![]; self.tabela.len().min(QUADROS)];
            let mut q = 0;
            for p in &self.partes {
                // A conta da tabela é até o começo do pedaço, que tem oito bytes antes dele.
                let aqui = p.0.saturating_sub(8).saturating_sub(comeco);
                while self.tabela.get(q + 1).is_some_and(|t| u64::from(*t) <= aqui) && q + 1 < saiu.len() {
                    q += 1;
                }
                saiu[q].push(*p);
            }
            saiu.retain(|p| !p.is_empty());
            return saiu;
        }
        self.partes.iter().take(quadros).map(|p| vec![*p]).collect()
    }

    fn escala(&self, d: &mut Value) {
        let par = |tag| match self.numeros(tag)[..] {
            [v, h, ..] if v > 0.0 && h > 0.0 && v < 1000.0 && h < 1000.0 => Some((v, h)),
            _ => None,
        };
        let regioes: Vec<Value> = self
            .regioes
            .iter()
            .filter_map(|r| {
                let i = |t: u32| r.get(&t).map(|b| u32_(b));
                let s = |t: u32| r.get(&t).map_or(0, |b| u16_(b));
                let f = |t: u32| {
                    let b: [u8; 8] = r.get(&t)?.get(..8)?.try_into().ok()?;
                    Some(f64::from_le_bytes(b).abs()).filter(|v| v.is_finite() && *v > 0.0 && *v < 1e6)
                };
                Some(json!({
                    "x0": i(0x0018_6018)?, "y0": i(0x0018_601A)?, "x1": i(0x0018_601C)?, "y1": i(0x0018_601E)?,
                    "ux": s(0x0018_6024), "uy": s(0x0018_6026), "dx": f(0x0018_602C)?, "dy": f(0x0018_602E)?,
                }))
            })
            .collect();
        if !regioes.is_empty() {
            d["regioes"] = json!(regioes);
        }
        if let Some((v, h)) = par(0x0028_0030) {
            d["espaco"] = json!([v, h]);
        } else if let Some((v, h)) = par(0x0018_1164) {
            // No raio-x, a sombra é maior que o osso. Com o aumento escrito, dá para corrigir; sem ele, a tela avisa.
            let aumento = self.numeros(0x0018_1114).first().copied().filter(|a| (1.0..5.0).contains(a));
            let a = aumento.unwrap_or(1.0);
            d["espaco"] = json!([v / a, h / a]);
            d["no_detector"] = aumento.is_none().into();
        }
        if let [v, h, ..] = numeros(&self.texto(0x0028_0034))[..]
            && v > 0.0
            && h > 0.0
            && (0.05..20.0).contains(&(v / h))
        {
            d["aspecto"] = json!([v, h]);
        }
        let lado: Vec<char> = self.texto(0x0020_0060).chars().take(1).collect();
        if let ['L' | 'R'] = lado[..] {
            d["lado"] = lado[0].to_string().into();
        }
    }

    fn brilho(&self, d: &mut Value) {
        let (c, l) = (self.numeros(0x0028_1050), self.numeros(0x0028_1051));
        let janelas: Vec<Value> =
            c.iter().zip(&l).filter(|(_, l)| **l >= 1.0).take(8).map(|(c, l)| json!([c, l])).collect();
        if !janelas.is_empty() {
            d["janelas"] = json!(janelas);
        }
        if let Some(i) = self.numeros(0x0028_1053).first().filter(|i| **i != 0.0) {
            d["vezes"] = (*i).into();
        }
        if let Some(i) = self.numeros(0x0028_1052).first() {
            d["mais"] = (*i).into();
        }
        if self.texto(0x2050_0020) == "INVERSE" {
            d["avesso"] = true.into();
        }
        let ritmo = |t: u32| self.numeros(t).first().copied().filter(|v| *v > 0.0);
        let vetor = self.numeros(0x0018_1065);
        let ms = ritmo(0x0018_1063)
            .or_else(|| {
                let v: Vec<f64> = vetor.into_iter().skip(1).filter(|v| *v > 0.0).collect();
                (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
            })
            .or_else(|| ritmo(0x0018_0040).or_else(|| ritmo(0x0008_2144)).map(|q| 1000.0 / q));
        if let Some(ms) = ms.filter(|m| (4.0..60_000.0).contains(m)) {
            d["ms"] = ms.into();
        }
        if let [Some(r), Some(g), Some(b)] = self.paletas {
            let t = self.cru(0x0028_1101);
            if t.len() >= 6 {
                d["paleta"] = json!({ "conta": u16_(t), "primeiro": u16_(&t[2..]), "bits": u16_(&t[4..]), "onde": [r, g, b] });
            }
        }
    }
}

/// O que o arquivo diz de si. Tudo aqui é palavra do aparelho: serve para achar, não para confiar.
#[derive(Debug, Clone)]
pub struct Lido {
    pub nome: Option<String>,
    pub codigo: Option<String>,
    pub nascimento: Option<Date>,
    pub sexo: Option<String>,
    pub acesso: Option<String>,
    pub feito_em: Option<OffsetDateTime>,
    pub modalidade: Option<String>,
    pub descricao: Option<String>,
    pub maquina: Option<String>,
    pub estudo: String,
    pub serie: String,
    pub serie_numero: Option<i32>,
    pub serie_descricao: Option<String>,
    pub instancia: String,
    pub numero: Option<i32>,
    pub quadros: i32,
    pub dados: Value,
}

impl Amostra {
    fn colhe(&mut self, base: u64, b: &[u8]) {
        let fim = base + b.len() as u64;
        loop {
            let ja = self.valores.len();
            let Some(o) = self.onde.get(ja / self.n).map(|o| o + (ja % self.n) as u64) else { return };
            if o < base || o >= fim {
                return;
            }
            self.valores.extend(usize::try_from(o - base).ok().and_then(|i| b.get(i)));
        }
    }
}

fn base64(b: &[u8]) -> String {
    const L: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = u32::from(c[0]) << 16
            | u32::from(*c.get(1).unwrap_or(&0)) << 8
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            s.push(if i <= c.len() { char::from(L[(n >> (18 - 6 * i) & 63) as usize]) } else { '=' });
        }
    }
    s
}

/// Texto do aparelho, no alfabeto que ele diz usar. Os brasileiros vêm em UTF-8 ou em latim-1.
fn letras(b: &[u8], alfabeto: &[u8]) -> String {
    let utf8 = alfabeto.windows(3).any(|w| w == b"192");
    let t = match std::str::from_utf8(b) {
        Ok(t) if utf8 || t.is_ascii() || alfabeto.is_empty() => t.to_owned(),
        _ if utf8 => String::from_utf8_lossy(b).into_owned(),
        _ => b.iter().map(|b| char::from(*b)).collect(),
    };
    t.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_owned()
}

/// "COELHO^NAIR^DE" vira "NAIR DE COELHO". Sem os chapéus, fica como veio.
fn gente(t: &str) -> Option<String> {
    let t = t.split('=').next().unwrap_or("");
    let p: Vec<&str> = t.split('^').map(str::trim).collect();
    let junto = match p[..] {
        [familia, nome, meio, ..] => format!("{nome} {meio} {familia}"),
        [familia, nome] => format!("{nome} {familia}"),
        _ => t.to_owned(),
    };
    let t: String = junto.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
    (!t.is_empty()).then_some(t)
}

fn numeros(t: &str) -> Vec<f64> {
    t.split('\\').map_while(|x| x.trim().parse().ok().filter(|v: &f64| v.is_finite())).collect()
}

fn le_dia(t: &str) -> Option<Date> {
    let t: String = t.chars().filter(|c| *c != '.').take(8).collect();
    if t.len() != 8 || !t.is_ascii() {
        return None;
    }
    let mes = Month::try_from(t[4..6].parse::<u8>().ok()?).ok()?;
    Date::from_calendar_date(t[..4].parse().ok()?, mes, t[6..8].parse().ok()?).ok()
}

fn le_hora(t: &str) -> Option<Time> {
    let t: String = t.chars().filter(|c| *c != ':').take(6).collect();
    let n = |a: usize| t.get(a..a + 2).and_then(|x| x.parse::<u8>().ok());
    Time::from_hms(n(0)?, n(2).unwrap_or(0), n(4).unwrap_or(0).min(59)).ok()
}

fn le_fuso(t: &str) -> Option<UtcOffset> {
    let (sinal, n) = (if t.starts_with('-') { -1 } else { 1 }, t.get(1..5)?);
    let (h, m): (i8, i8) = (n.get(..2)?.parse().ok()?, n.get(2..)?.parse().ok()?);
    UtcOffset::from_hms(sinal * h, sinal * m, 0).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) mod testes;
