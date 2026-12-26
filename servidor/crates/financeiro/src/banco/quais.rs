//! Os bancos que a gerência escolhe numa lista. Quase todo banco fala o padrão do Banco Central, e aí muda só o endereço.
//! Quem tem API própria ganha um tradutor, e o resto da Silvea não nota a diferença. O endereço só vem
//! pronto quando foi conferido na documentação do banco: nos outros, a gerência cola o que recebeu dele.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fala {
    /// A API Pix do Banco Central.
    Padrao,
    MercadoPago,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Qual {
    pub id: &'static str,
    pub nome: &'static str,
    #[serde(skip)]
    pub fala: Fala,
    /// Onde é, no ar e na homologação. Vazio, a gerência cola.
    #[serde(skip)]
    pub endereco: [&'static str; 2],
    #[serde(skip)]
    pub entrada: [&'static str; 2],
    /// O endereço já se sabe: a tela não pergunta.
    pub pronto: bool,
    /// Pede certificado sempre.
    pub certificado: bool,
    /// O pedido de entrada vai em JSON, sem dizer a permissão: ela é escolhida no site do banco.
    #[serde(skip)]
    pub entra_em_json: bool,
    /// Conta também o Pix que veio direto pela chave.
    pub lista: bool,
    /// Tem como provar sem dinheiro, na máquina de quem desenvolve.
    pub ensaia: bool,
}

pub const OUTRO: &str = "outro";

/// Segue o padrão do Banco Central, e o endereço é o que o gerente da conta mandar.
const fn pelo_gerente(id: &'static str, nome: &'static str) -> Qual {
    Qual {
        id,
        nome,
        fala: Fala::Padrao,
        endereco: ["", ""],
        entrada: ["", ""],
        pronto: false,
        certificado: false,
        entra_em_json: false,
        lista: true,
        ensaia: false,
    }
}

pub const BANCOS: &[Qual] = &[
    Qual {
        id: "mercado_pago",
        nome: "Mercado Pago",
        fala: Fala::MercadoPago,
        endereco: ["https://api.mercadopago.com", "https://api.mercadopago.com"],
        entrada: ["", ""],
        pronto: true,
        certificado: false,
        entra_em_json: false,
        lista: false,
        ensaia: true,
    },
    Qual {
        id: "efi",
        nome: "Efí",
        fala: Fala::Padrao,
        endereco: ["https://pix.api.efipay.com.br/v2", "https://pix-h.api.efipay.com.br/v2"],
        entrada: ["https://pix.api.efipay.com.br/oauth/token", "https://pix-h.api.efipay.com.br/oauth/token"],
        pronto: true,
        certificado: true,
        entra_em_json: true,
        lista: true,
        ensaia: true,
    },
    pelo_gerente("sicredi", "Sicredi"),
    pelo_gerente("bradesco", "Bradesco"),
    pelo_gerente("santander", "Santander"),
    pelo_gerente("inter", "Inter"),
    pelo_gerente("btg", "BTG Pactual"),
    pelo_gerente(OUTRO, "Outro banco"),
];

/// Ligação de antes da lista não diz qual é: é pelo padrão, com o endereço que a gerência colou.
pub fn acha(id: &str) -> Option<&'static Qual> {
    let id = if id.is_empty() { OUTRO } else { id };
    BANCOS.iter().find(|b| b.id == id)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_que_ja_vem_pronto_tem_endereco_e_ensaio_separado() {
        for b in BANCOS {
            assert_eq!(b.pronto, b.endereco[0].starts_with("https://"), "{}", b.id);
            assert_eq!(b.pronto && b.fala == Fala::Padrao, b.entrada[0].starts_with("https://"), "{}", b.id);
            assert_eq!(b.ensaia, !b.endereco[1].is_empty(), "{}", b.id);
        }
        assert!(acha("").is_some_and(|b| b.id == OUTRO) && acha("nenhum").is_none());
    }
}
