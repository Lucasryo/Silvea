//! Ler e escrever ASN.1, só o que a assinatura e o `.pfx` pedem. A leitura aceita o jeito frouxo (BER, com tamanho
//! aberto e texto em pedaços) que alguns emissores usam no `.pfx`. A escrita é sempre estrita.

/// Um pedaço lido: a etiqueta e o miolo, sem as marcas de fim.
#[derive(Clone, Copy, Debug)]
pub struct No<'a> {
    pub etiqueta: u8,
    pub miolo: &'a [u8],
    /// Do começo ao fim, como veio.
    pub inteiro: &'a [u8],
}

const FUNDO: u8 = 24;

/// Lê um nó e devolve o que sobrou depois dele.
pub fn le(dados: &[u8]) -> Option<(No<'_>, &[u8])> {
    le_ate(dados, FUNDO)
}

fn le_ate(dados: &[u8], fundo: u8) -> Option<(No<'_>, &[u8])> {
    let fundo = fundo.checked_sub(1)?;
    let etiqueta = *dados.first()?;
    // Etiqueta de mais de um byte não aparece em nada que lemos.
    if etiqueta & 0x1f == 0x1f {
        return None;
    }
    let l = *dados.get(1)?;
    let resto = dados.get(2..)?;
    if l == 0x80 {
        if etiqueta & 0x20 == 0 {
            return None;
        }
        let mut r = resto;
        while !r.starts_with(&[0, 0]) {
            r = le_ate(r, fundo)?.1;
        }
        let tamanho = resto.len() - r.len();
        let depois = r.get(2..)?;
        let inteiro = dados.get(..dados.len() - depois.len())?;
        return Some((No { etiqueta, miolo: resto.get(..tamanho)?, inteiro }, depois));
    }
    let (tamanho, corpo) = if l < 0x80 {
        (usize::from(l), resto)
    } else {
        let n = usize::from(l & 0x7f);
        if n > 4 {
            return None;
        }
        let t = resto.get(..n)?.iter().fold(0usize, |t, b| t << 8 | usize::from(*b));
        (t, resto.get(n..)?)
    };
    let miolo = corpo.get(..tamanho)?;
    let depois = corpo.get(tamanho..)?;
    Some((No { etiqueta, miolo, inteiro: dados.get(..dados.len() - depois.len())? }, depois))
}

impl<'a> No<'a> {
    pub fn filhos(self) -> Option<Vec<No<'a>>> {
        let mut sai = vec![];
        let mut r = self.miolo;
        while !r.is_empty() {
            let (n, depois) = le(r)?;
            sai.push(n);
            r = depois;
        }
        Some(sai)
    }

    pub fn sequencia(self) -> Option<Vec<No<'a>>> {
        if self.etiqueta == SEQUENCIA { self.filhos() } else { None }
    }

    /// O que está dentro de um texto de bytes, inteiro ou em pedaços.
    pub fn bytes(self) -> Option<Vec<u8>> {
        if self.etiqueta & 0x20 == 0 {
            return Some(self.miolo.to_vec());
        }
        let mut sai = vec![];
        for f in self.filhos()? {
            sai.extend(f.bytes()?);
        }
        Some(sai)
    }

    pub fn inteiro_pequeno(self) -> Option<u32> {
        let m = self.miolo;
        if self.etiqueta != INTEIRO || m.is_empty() || m.len() > 5 || m[0] & 0x80 != 0 {
            return None;
        }
        u32::try_from(m.iter().fold(0u64, |t, b| t << 8 | u64::from(*b))).ok()
    }

    pub fn oid(self) -> Option<String> {
        let (primeiro, resto) = self.miolo.split_first()?;
        if self.etiqueta != OID {
            return None;
        }
        let mut v = vec![u64::from((*primeiro / 40).min(2)), 0];
        v[1] = u64::from(*primeiro) - v[0] * 40;
        let mut n = 0u64;
        // 2.16.76 cabe no primeiro byte: `0x60` é 2.16.
        for b in resto {
            n = n.checked_mul(128)? | u64::from(b & 0x7f);
            if b & 0x80 == 0 {
                v.push(n);
                n = 0;
            }
        }
        Some(v.iter().map(u64::to_string).collect::<Vec<_>>().join("."))
    }
}

pub const INTEIRO: u8 = 0x02;
pub const BYTES: u8 = 0x04;
pub const OID: u8 = 0x06;
pub const SEQUENCIA: u8 = 0x30;
pub const CONJUNTO: u8 = 0x31;

/// Escreve um nó com as partes dentro.
pub fn no(etiqueta: u8, partes: &[&[u8]]) -> Vec<u8> {
    let tamanho: usize = partes.iter().map(|p| p.len()).sum();
    let mut sai = Vec::with_capacity(tamanho + 6);
    sai.push(etiqueta);
    if tamanho < 0x80 {
        sai.push(tamanho.to_le_bytes()[0]);
    } else {
        let b = (tamanho as u64).to_be_bytes();
        let zeros = b.iter().take_while(|b| **b == 0).count();
        sai.push(0x80 | (8 - zeros).to_le_bytes()[0]);
        sai.extend(b.iter().skip(zeros));
    }
    for p in partes {
        sai.extend_from_slice(p);
    }
    sai
}

pub fn sequencia(partes: &[&[u8]]) -> Vec<u8> {
    no(SEQUENCIA, partes)
}

/// Conjunto com os itens na ordem que o DER manda.
pub fn conjunto(mut itens: Vec<Vec<u8>>) -> Vec<u8> {
    itens.sort_unstable();
    no(CONJUNTO, &itens.iter().map(Vec::as_slice).collect::<Vec<_>>())
}

pub fn oid(texto: &str) -> Vec<u8> {
    let mut n = texto.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    let mut sai = vec![];
    let (a, b) = (n.next().unwrap_or(0), n.next().unwrap_or(0));
    for v in std::iter::once(a * 40 + b).chain(n) {
        let mut g = vec![(v & 0x7f).to_le_bytes()[0]];
        let mut v = v >> 7;
        while v > 0 {
            g.push((v & 0x7f).to_le_bytes()[0] | 0x80);
            v >>= 7;
        }
        sai.extend(g.iter().rev());
    }
    no(OID, &[&sai])
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn oid_vai_e_volta() {
        for t in ["2.16.76.1.7.1.11.1.3", "1.2.840.113549.1.7.2", "2.5.29.17"] {
            let d = oid(t);
            assert_eq!(le(&d).unwrap().0.oid().unwrap(), t);
        }
        assert_eq!(oid("1.2.840.113549.1.7.1"), b"\x06\x09\x2a\x86\x48\x86\xf7\x0d\x01\x07\x01");
    }

    #[test]
    fn le_tamanho_aberto_e_texto_em_pedacos() {
        let d = b"\x30\x80\x24\x80\x04\x02ab\x04\x01c\x00\x00\x02\x01\x05\x00\x00resto";
        let (n, resto) = le(d).unwrap();
        assert_eq!(resto, b"resto");
        let f = n.sequencia().unwrap();
        assert_eq!(f[0].bytes().unwrap(), b"abc");
        assert_eq!(f[1].inteiro_pequeno(), Some(5));
    }

    #[test]
    fn lixo_nao_derruba() {
        assert!(le(b"").is_none());
        assert!(le(b"\x30\x84\xff\xff\xff\xff").is_none());
        assert!(le(b"\x30\x80\x30\x80").is_none());
        // Mil caixas uma dentro da outra.
        assert!(le(&b"\x30\x80".repeat(1000)).is_none());
        for n in 0..=255u8 {
            let _ = le(&[n, 0x82, 0, 1, n]);
        }
    }
}
