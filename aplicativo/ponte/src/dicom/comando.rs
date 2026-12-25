//! As mensagens de comando (grupo 0000): sempre Implicit VR Little Endian, meia dúzia de campos. Montar à mão dá menos
//! código do que explicar isso para uma biblioteca.

pub const GUARDA: u16 = 0x0001;
pub const PROCURA: u16 = 0x0020;
pub const ECO: u16 = 0x0030;
pub const CANCELA: u16 = 0x0fff;
/// Bit de resposta.
pub const RESPOSTA: u16 = 0x8000;
const SEM_DADOS: u16 = 0x0101;

pub const CERTO: u16 = 0x0000;
pub const PENDENTE: u16 = 0xff00;
/// Sem espaço no disco, ou grande demais: o aparelho guarda e pode mandar de novo.
pub const SEM_LUGAR: u16 = 0xa700;
pub const NAO_ENTENDI: u16 = 0xc000;
pub const CLASSE_FORA: u16 = 0x0122;
pub const UID_TORTO: u16 = 0x0117;
pub const NAO_FACO: u16 = 0x0211;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Comando {
    pub classe: String,
    pub qual: u16,
    pub numero: u16,
    pub respondendo: Option<u16>,
    pub tem_dados: bool,
    pub situacao: Option<u16>,
    pub instancia: String,
    /// Explicação curta, até 64 letras sem acento.
    pub comentario: String,
}

impl Comando {
    pub fn resposta(&self, situacao: u16) -> Self {
        Self {
            classe: self.classe.clone(),
            qual: self.qual | RESPOSTA,
            respondendo: Some(self.numero),
            situacao: Some(situacao),
            instancia: self.instancia.clone(),
            ..Self::default()
        }
    }

    pub fn le(mut b: &[u8]) -> Option<Self> {
        let mut c = Self { tem_dados: true, ..Self::default() };
        let mut achou = false;
        while !b.is_empty() {
            let (cabeca, resto) = b.split_at_checked(8)?;
            let grupo = u16::from_le_bytes([*cabeca.first()?, *cabeca.get(1)?]);
            let campo = u16::from_le_bytes([*cabeca.get(2)?, *cabeca.get(3)?]);
            let tam = u32::from_le_bytes(cabeca.get(4..8)?.try_into().ok()?) as usize;
            let (valor, depois) = resto.split_at_checked(tam)?;
            b = depois;
            if grupo != 0 {
                return None;
            }
            let numero = || Some(u16::from_le_bytes(valor.get(..2)?.try_into().ok()?));
            let texto = || super::formato::limpo(&String::from_utf8_lossy(valor)).trim().to_owned();
            match campo {
                0x0002 | 0x0003 if c.classe.is_empty() => c.classe = texto(),
                0x0100 => {
                    c.qual = numero()?;
                    achou = true;
                }
                0x0110 => c.numero = numero()?,
                0x0120 => c.respondendo = Some(numero()?),
                0x0800 => c.tem_dados = numero()? != SEM_DADOS,
                0x0900 => c.situacao = Some(numero()?),
                0x0902 => c.comentario = texto(),
                0x1000 | 0x1001 if c.instancia.is_empty() => c.instancia = texto(),
                _ => {}
            }
        }
        achou.then_some(c)
    }

    pub fn escreve(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(256);
        let mut poe = |campo: u16, valor: &[u8]| {
            v.extend(0u16.to_le_bytes());
            v.extend(campo.to_le_bytes());
            v.extend((valor.len() as u32).to_le_bytes());
            v.extend(valor);
        };
        let par = |t: &str, enche: u8| {
            let mut b = t.as_bytes().to_vec();
            if b.len() % 2 == 1 {
                b.push(enche);
            }
            b
        };
        if !self.classe.is_empty() {
            poe(0x0002, &par(&self.classe, 0));
        }
        poe(0x0100, &self.qual.to_le_bytes());
        match self.respondendo {
            Some(n) => poe(0x0120, &n.to_le_bytes()),
            None => poe(0x0110, &self.numero.to_le_bytes()),
        }
        if self.qual == GUARDA {
            poe(0x0700, &0u16.to_le_bytes());
        }
        poe(0x0800, &if self.tem_dados { 0x0001 } else { SEM_DADOS }.to_le_bytes());
        if let Some(s) = self.situacao {
            poe(0x0900, &s.to_le_bytes());
        }
        if !self.comentario.is_empty() {
            let curto: String = self.comentario.chars().filter(char::is_ascii).take(64).collect();
            poe(0x0902, &par(&curto, b' '));
        }
        if !self.instancia.is_empty() {
            poe(0x1000, &par(&self.instancia, 0));
        }
        let mut tudo = Vec::with_capacity(v.len() + 12);
        tudo.extend([0, 0, 0, 0, 4, 0, 0, 0]);
        tudo.extend((v.len() as u32).to_le_bytes());
        tudo.extend(v);
        tudo
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn vai_e_volta() {
        let c = Comando {
            classe: "1.2.3".into(),
            qual: GUARDA,
            numero: 7,
            tem_dados: true,
            instancia: "1.2.3.4".into(),
            ..Comando::default()
        };
        assert_eq!(Comando::le(&c.escreve()), Some(c.clone()));
        let r = c.resposta(CERTO);
        assert_eq!((r.qual, r.respondendo, r.tem_dados), (0x8001, Some(7), false));
        assert_eq!(Comando::le(&r.escreve()), Some(r));
    }

    #[test]
    fn lixo_nao_derruba() {
        assert_eq!(Comando::le(b"GET / HTTP/1.1\r\n\r\n"), None);
        assert_eq!(Comando::le(&[]), None);
        let mut c = Comando { qual: ECO, ..Comando::default() }.escreve();
        c.truncate(c.len() - 1);
        assert_eq!(Comando::le(&c), None);
    }
}
