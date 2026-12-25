//! Monta DICOM de mentira, campo a campo, para os testes. Nada aqui veio de aparelho nem de pessoa.
#![allow(dead_code)]

pub const CRU: &str = "1.2.840.10008.1.2.1";
pub const IMPLICITO: &str = "1.2.840.10008.1.2";
pub const JPEG: &str = "1.2.840.10008.1.2.4.50";
pub const RLE: &str = "1.2.840.10008.1.2.5";

pub fn par(mut v: Vec<u8>, com: u8) -> Vec<u8> {
    if v.len() % 2 == 1 {
        v.push(com);
    }
    v
}

pub struct Feito {
    pub implicito: bool,
    pub b: Vec<u8>,
}

impl Feito {
    pub fn novo(sintaxe: &str) -> Self {
        let mut f = Self { implicito: false, b: vec![0; 128] };
        f.b.extend_from_slice(b"DICM");
        f.txt(0x0002_0010, b"UI", sintaxe);
        f.implicito = sintaxe == IMPLICITO;
        f
    }
    pub fn tag(&mut self, t: u32) {
        self.b.extend_from_slice(&((t >> 16) as u16).to_le_bytes());
        self.b.extend_from_slice(&(t as u16).to_le_bytes());
    }
    pub fn cabeca(&mut self, t: u32, vr: &[u8; 2], n: u32) {
        self.tag(t);
        if self.implicito {
            self.b.extend_from_slice(&n.to_le_bytes());
            return;
        }
        self.b.extend_from_slice(vr);
        if matches!(vr, b"OB" | b"OW" | b"SQ" | b"UN" | b"UT") {
            self.b.extend_from_slice(&[0, 0]);
            self.b.extend_from_slice(&n.to_le_bytes());
        } else {
            self.b.extend_from_slice(&(n as u16).to_le_bytes());
        }
    }
    pub fn cru(&mut self, t: u32, vr: &[u8; 2], v: &[u8]) {
        let v = par(v.to_vec(), 0);
        self.cabeca(t, vr, v.len() as u32);
        self.b.extend_from_slice(&v);
    }
    pub fn txt(&mut self, t: u32, vr: &[u8; 2], v: &str) {
        let v = par(v.as_bytes().to_vec(), if vr == b"UI" { 0 } else { b' ' });
        self.cabeca(t, vr, v.len() as u32);
        self.b.extend_from_slice(&v);
    }
    pub fn us(&mut self, t: u32, v: u16) {
        self.cru(t, b"US", &v.to_le_bytes());
    }
    /// Item ou fim, sempre sem VR.
    pub fn marca(&mut self, t: u32, n: u32) {
        self.tag(t);
        self.b.extend_from_slice(&n.to_le_bytes());
    }
    pub fn partes(&mut self, tabela: &[u32], partes: &[&[u8]]) {
        self.cabeca(0x7FE0_0010, b"OB", u32::MAX);
        self.marca(0xFFFE_E000, tabela.len() as u32 * 4);
        for t in tabela {
            self.b.extend_from_slice(&t.to_le_bytes());
        }
        for p in partes {
            let p = par(p.to_vec(), 0);
            self.marca(0xFFFE_E000, p.len() as u32);
            self.b.extend_from_slice(&p);
        }
        self.marca(0xFFFE_E0DD, 0);
    }
}

/// Quem e o quê, no ultrassom de mentira.
#[derive(Clone)]
pub struct Exame<'a> {
    pub nome: &'a str,
    pub codigo: &'a str,
    pub nascimento: &'a str,
    pub acesso: &'a str,
    pub estudo: &'a str,
    pub instancia: &'a str,
    pub dia: &'a str,
    pub quadros: u16,
}
impl Default for Exame<'_> {
    fn default() -> Self {
        Self {
            nome: "COELHO^NAIR",
            codigo: "",
            nascimento: "19680312",
            acesso: "",
            estudo: "2.25.1001",
            instancia: "2.25.2001",
            dia: "20261221",
            quadros: 1,
        }
    }
}

/// Um ultrassom cru, de 8 bits, com a região calibrada em centímetros.
pub fn ultrassom(e: &Exame, sintaxe: &str) -> Vec<u8> {
    let mut f = Feito::novo(sintaxe);
    f.txt(0x0008_0005, b"CS", "ISO_IR 192");
    f.txt(0x0008_0018, b"UI", e.instancia);
    f.txt(0x0008_0020, b"DA", e.dia);
    f.txt(0x0008_0030, b"TM", "101500");
    f.txt(0x0008_0050, b"SH", e.acesso);
    f.txt(0x0008_0060, b"CS", "US");
    f.txt(0x0008_1030, b"LO", "Abdome total");
    f.txt(0x0010_0010, b"PN", e.nome);
    f.txt(0x0010_0020, b"LO", e.codigo);
    f.txt(0x0010_0030, b"DA", e.nascimento);
    f.txt(0x0010_0040, b"CS", "F");
    f.txt(0x0018_1063, b"DS", "40");
    // Uma sequência com fim dito e outra sem, para as duas contas.
    f.cabeca(0x0018_6011, b"SQ", u32::MAX);
    f.marca(0xFFFE_E000, u32::MAX);
    f.us(0x0018_6012, 1);
    for (t, v) in [(0x0018_6018, 0u32), (0x0018_601A, 0), (0x0018_601C, 63), (0x0018_601E, 47)] {
        f.cru(t, b"UL", &v.to_le_bytes());
    }
    f.us(0x0018_6024, 3);
    f.us(0x0018_6026, 3);
    f.cru(0x0018_602C, b"FD", &0.05f64.to_le_bytes());
    f.cru(0x0018_602E, b"FD", &0.05f64.to_le_bytes());
    f.marca(0xFFFE_E00D, 0);
    f.marca(0xFFFE_E0DD, 0);
    f.txt(0x0020_000D, b"UI", e.estudo);
    f.txt(0x0020_000E, b"UI", &format!("{}.1", e.estudo));
    f.txt(0x0020_0013, b"IS", "1");
    f.us(0x0028_0002, 1);
    f.txt(0x0028_0004, b"CS", "MONOCHROME2");
    f.txt(0x0028_0008, b"IS", &e.quadros.to_string());
    f.us(0x0028_0010, 48);
    f.us(0x0028_0011, 64);
    f.us(0x0028_0100, 8);
    f.us(0x0028_0101, 8);
    f.us(0x0028_0102, 7);
    f.us(0x0028_0103, 0);
    let n = 48 * 64 * usize::from(e.quadros);
    f.cru(0x7FE0_0010, b"OW", &(0..n).map(|i| (i % 251) as u8).collect::<Vec<_>>());
    f.b
}
