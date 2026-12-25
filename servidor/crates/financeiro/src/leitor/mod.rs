//! Lê o arquivo que a clínica baixa do próprio banco: o extrato em OFX, dos antigos e dos novos, em CSV ou em planilha,
//! e o relatório da maquininha. Não importa de quem é: o formato se descobre pelo conteúdo, nunca pelo nome do
//! arquivo, e nada aqui sabe o nome de nenhuma instituição.

mod ofx;
mod tabela;
mod valor;

use nucleo::{Erro, Resposta};
use time::Date;

/// Linhas de um arquivo. Um ano de clínica grande cabe com folga.
const LINHAS_MAX: usize = 20_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lida {
    pub dia: Date,
    /// Positivo entrou, negativo saiu.
    pub valor: i64,
    pub texto: String,
}

/// O extrato de uma conta. Um arquivo OFX pode trazer mais de uma.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DaConta {
    /// Os últimos números da conta, quando o arquivo diz. O número inteiro não sai daqui.
    pub fim: Option<String>,
    pub cartao: bool,
    /// O período que o arquivo diz cobrir. Sem isso, vale o primeiro e o último dia que tem linha.
    pub de: Option<Date>,
    pub ate: Option<Date>,
    pub saldo: Option<(i64, Date)>,
    pub linhas: Vec<Lida>,
    /// Linhas que não são dinheiro andando (saldo do dia) ou que não deu para ler.
    pub puladas: usize,
}

/// Uma venda no relatório da maquininha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Venda {
    pub vendida_em: Date,
    pub recebe_em: Option<Date>,
    pub bruto: i64,
    pub taxa: i64,
    pub forma: &'static str,
    pub parcela: i16,
    pub parcelas: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arquivo {
    Extrato(Vec<DaConta>),
    Vendas(Vec<Venda>),
}

fn nao_li(diz: &'static str) -> Erro {
    Erro::invalido("arquivo_nao_lido", diz)
}

/// `hoje` dá o ano da data que vem sem ele, e separa o que ainda vai acontecer.
///
/// # Errors
/// Com a frase que diz o que fazer no lugar.
pub fn le(bytes: &[u8], hoje: Date) -> Resposta<Arquivo> {
    if bytes.starts_with(b"%PDF") {
        return Err(nao_li(
            "Este é o extrato em PDF. No site do banco, baixe o mesmo extrato em OFX ou em CSV.",
        ));
    }
    let comeco: String = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).to_ascii_uppercase();
    let lido = if comeco.contains("OFXHEADER") || comeco.contains("<OFX>") {
        Arquivo::Extrato(ofx::le(&planilha::texto(bytes)))
    } else {
        let t = planilha::le(bytes).map_err(|e| match e {
            Erro::Invalido { codigo: "planilha_vazia", .. } => nao_li("Este arquivo está vazio."),
            Erro::Invalido { codigo: "planilha_antiga", .. } => nao_li(
                "Esta planilha é do formato antigo. Salve como XLSX ou CSV, ou baixe o extrato em OFX.",
            ),
            Erro::Invalido { codigo: "planilha_grande", .. } => {
                nao_li("Este arquivo é grande demais. Baixe o extrato em partes, de três em três meses.")
            }
            _ => nao_li("Não consegui abrir este arquivo. Baixe o extrato em OFX ou em CSV."),
        })?;
        let linhas: Vec<Vec<String>> = t.into_iter().map(|l| l.1).collect();
        tabela::le(&linhas, hoje)?
    };
    match lido {
        Arquivo::Extrato(contas) => {
            let contas: Vec<DaConta> = contas.into_iter().filter_map(|c| arruma(c, hoje)).collect();
            if contas.is_empty() {
                return Err(nao_li(
                    "Abri o arquivo, mas não achei nenhuma linha de dinheiro. Confira o período e baixe de novo.",
                ));
            }
            if contas.iter().map(|c| c.linhas.len()).sum::<usize>() > LINHAS_MAX {
                return Err(nao_li("São linhas demais num arquivo só. Baixe o extrato em partes."));
            }
            Ok(Arquivo::Extrato(contas))
        }
        Arquivo::Vendas(v) if v.is_empty() => {
            Err(nao_li("Abri o relatório, mas não achei nenhuma venda aprovada nele."))
        }
        v => Ok(v),
    }
}

/// Tira o que não é dinheiro andando e o que ainda não aconteceu, e fecha o período.
fn arruma(mut c: DaConta, hoje: Date) -> Option<DaConta> {
    let antes = c.linhas.len();
    c.linhas.retain(|l| l.valor != 0 && l.dia <= hoje && l.dia.year() >= 2000 && !e_saldo(&l.texto));
    c.puladas += antes - c.linhas.len();
    for l in &mut c.linhas {
        l.texto = limpa(&l.texto);
    }
    let (de, ate) = (c.linhas.iter().map(|l| l.dia).min()?, c.linhas.iter().map(|l| l.dia).max()?);
    // Há arquivo que diz cobrir o mês inteiro no dia 5: o que vem depois de hoje não foi coberto.
    c.de = Some(c.de.filter(|d| *d <= de && d.year() >= 2000).unwrap_or(de));
    c.ate = Some(c.ate.filter(|d| *d >= ate).unwrap_or(ate).min(hoje));
    c.saldo = c.saldo.map(|(v, d)| (v, d.min(hoje)));
    Some(c)
}

fn e_saldo(t: &str) -> bool {
    let t = minusculo(t);
    let t = t.trim_start();
    t.starts_with("saldo") || t.starts_with("s a l d o") || t.starts_with("sdo ")
}

/// Sem acento e em minúscula, com um espaço só. É com isto que se compara.
pub fn minusculo(t: &str) -> String {
    crate::pix::simples(&t.replace(['/', ':', '_', '*', '|', ',', '(', ')'], " "), 400).to_lowercase()
}

/// O texto que fica guardado: sem CPF, sem CNPJ e sem número de documento, que não ajudam ninguém a reconhecer a linha.
/// O código da cobrança, que tem letra no meio, fica.
fn limpa(t: &str) -> String {
    let junto = t
        .split_whitespace()
        .filter(|p| {
            let numeros = p.chars().filter(char::is_ascii_digit).count();
            let letras = p.chars().any(char::is_alphabetic);
            letras || (numeros < 8 && !p.contains('*'))
        })
        .collect::<Vec<_>>()
        .join(" ");
    junto
        .trim_matches(|c: char| "-;,|/ ".contains(c))
        .chars()
        .take(200)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// Os seis últimos números da conta. Menos de três não identifica nada.
fn fim_da_conta(t: &str) -> Option<String> {
    let n: String = t.chars().filter(char::is_ascii_digit).collect();
    let n = n.trim_start_matches('0');
    (n.len() >= 3).then(|| n[n.len().saturating_sub(6)..].to_owned())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;

    const HOJE: Date = date!(2026 - 12 - 21);

    fn amostra(nome: &str) -> Vec<u8> {
        std::fs::read(format!("{}/tests/amostras/{nome}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }
    fn contas(b: &[u8]) -> Vec<DaConta> {
        match le(b, HOJE).unwrap() {
            Arquivo::Extrato(c) => c,
            Arquivo::Vendas(_) => panic!("era extrato"),
        }
    }
    fn vendas(b: &[u8]) -> Vec<Venda> {
        match le(b, HOJE).unwrap() {
            Arquivo::Vendas(v) => v,
            Arquivo::Extrato(_) => panic!("era relatório"),
        }
    }
    fn resumo(c: &DaConta) -> Vec<(u8, i64, &str)> {
        c.linhas.iter().map(|l| (l.dia.day(), l.valor, l.texto.as_str())).collect()
    }

    #[test]
    fn arquivo_so_de_menor_acaba_logo() {
        let agora = std::time::Instant::now();
        assert!(ofx::le(&format!("<OFX>{}", "<".repeat(3 << 20))).is_empty());
        assert!(agora.elapsed().as_secs() < 10, "{:?}", agora.elapsed());
    }

    #[test]
    fn ofx_antigo_em_windows_1252() {
        let c = contas(&amostra("banco-a-antigo.ofx"));
        assert_eq!(c.len(), 1);
        assert_eq!(
            resumo(&c[0]),
            [
                (5, -450_000, "PAGTO BOLETO IMOBILIÁRIA JARDIM"),
                (7, 40_000, "PIX RECEBIDO NAIR COELHO"),
                (7, 40_000, "PIX RECEBIDO NAIR COELHO"),
                (9, -125_050, "TARIFA PACOTE <SERVIÇOS> & AVISOS"),
            ]
        );
        assert_eq!((c[0].fim.as_deref(), c[0].cartao), (Some("12345"), false));
        assert_eq!((c[0].de, c[0].ate), (Some(date!(2026 - 12 - 01)), Some(date!(2026 - 12 - 15))));
        assert_eq!(c[0].saldo, Some((1_834_517, date!(2026 - 12 - 15))));
        assert_eq!(c[0].puladas, 1, "o saldo do dia não é dinheiro andando");
    }

    #[test]
    fn ofx_novo_com_conta_e_cartao_no_mesmo_arquivo() {
        let c = contas(&amostra("banco-b-novo.ofx"));
        assert_eq!(c.len(), 2);
        assert_eq!(
            resumo(&c[0]),
            [(1, 32_000, "PIX RECEBIDO Júlia Ramos"), (3, -89_990, "Pagamento de fatura do cartão")]
        );
        assert_eq!((c[1].cartao, c[1].fim.as_deref()), (true, Some("4321")));
        assert_eq!(
            resumo(&c[1]),
            [(20, -21_990, "SISTEMA DE AGENDA ASSINATURA"), (28, 89_990, "PAGAMENTO RECEBIDO")]
        );
        assert_eq!(c[1].saldo, Some((-21_990, date!(2026 - 12 - 01))));
    }

    #[test]
    fn ofx_que_nao_poe_sinal_no_que_saiu() {
        let c = contas(&amostra("banco-c-sem-sinal.ofx"));
        assert_eq!(resumo(&c[0]), [(2, 15_000, "DEPOSITO"), (3, -8_000, "PAPELARIA CENTRAL")]);
    }

    #[test]
    fn csv_com_titulo_em_cima_e_saldo_no_meio() {
        let c = contas(&amostra("banco-d-saldo.csv"));
        assert_eq!(
            resumo(&c[0]),
            [
                (1, 25_000, "PIX RECEBIDO MARIA DAS DORES LIMA"),
                (2, -31_245, "CONTA DE ENERGIA REF 11/2026"),
                (3, -4_990, "TARIFA MENSAL"),
            ]
        );
        assert_eq!(c[0].fim.as_deref(), Some("987654"));
        assert_eq!(c[0].saldo, Some((988_765, date!(2026 - 12 - 03))));
        assert_eq!((c[0].de, c[0].ate), (Some(date!(2026 - 12 - 01)), Some(date!(2026 - 12 - 05))));
    }

    #[test]
    fn csv_com_credito_e_debito_em_colunas_do_mais_novo_para_o_mais_velho() {
        let c = contas(&amostra("banco-e-colunas.csv"));
        assert_eq!(
            resumo(&c[0]),
            [
                (10, -150_000, "TRANSF PARA CONTA PROPRIA"),
                (4, 98_000, "CREDITO VENDAS CARTAO"),
                (2, -7_500, "MATERIAL")
            ]
        );
        assert_eq!(c[0].saldo, Some((1_240_500, date!(2026 - 12 - 10))), "vale o do dia mais novo");
    }

    #[test]
    fn csv_com_o_sinal_em_coluna_separada() {
        let c = contas(&amostra("banco-f-sinal.csv"));
        assert_eq!(resumo(&c[0]), [(1, -120_000, "ALUGUEL"), (2, 45_000, "PIX TERESA NUNES")]);
    }

    #[test]
    fn csv_com_virgula_ponto_e_data_ao_contrario() {
        let c = contas(&amostra("banco-g-virgulas.csv"));
        assert_eq!(
            resumo(&c[0]),
            [
                (3, 123_456, "Transferência recebida - Ana, Bia e Cia"),
                (4, -2_050, "Compra no débito Padaria")
            ]
        );
    }

    #[test]
    fn relatorio_da_maquininha() {
        let v = vendas(&amostra("maquininha-a.csv"));
        assert_eq!(v.len(), 4, "a cancelada fica de fora");
        assert_eq!(
            v[0],
            Venda {
                vendida_em: date!(2026 - 12 - 01),
                recebe_em: Some(date!(2026 - 12 - 31)),
                bruto: 40_000,
                taxa: 1_396,
                forma: "credito",
                parcela: 1,
                parcelas: 1
            }
        );
        assert_eq!((v[1].forma, v[1].taxa, v[1].recebe_em), ("debito", 298, Some(date!(2026 - 12 - 02))));
        assert_eq!((v[2].parcela, v[2].parcelas, v[2].bruto), (1, 3, 30_000));
        assert_eq!((v[3].parcela, v[3].parcelas), (2, 3));
        let v = vendas(&amostra("maquininha-b.csv"));
        assert_eq!(
            (v[0].bruto, v[0].taxa, v[0].parcelas, v[0].forma),
            (90_000, 4_050, 6, "credito"),
            "taxa só em %"
        );
        assert_eq!((v[1].bruto, v[1].taxa, v[1].forma), (10_000, 99, "pix"));
    }

    #[test]
    fn arquivo_que_nao_serve_diz_o_que_fazer() {
        let diz = |b: &[u8]| match le(b, HOJE) {
            Err(Erro::Invalido { codigo, mensagem, .. }) => (codigo, mensagem),
            r => panic!("{r:?}"),
        };
        assert!(diz(b"%PDF-1.7").1.contains("OFX"));
        assert!(diz(b"nome;telefone\nAna;11 90000-0000\n").1.contains("data"));
        assert!(diz(b"").1.contains("vazio"));
        assert!(diz(b"OFXHEADER:100\n<OFX></OFX>").1.contains("nenhuma linha"));
        assert_eq!(diz(b"PK\x03\x04nada").0, "arquivo_nao_lido");
    }

    #[test]
    fn arquivo_torto_nao_derruba() {
        for nome in ["banco-a-antigo.ofx", "banco-b-novo.ofx", "banco-d-saldo.csv", "maquininha-a.csv"] {
            let bom = amostra(nome);
            for i in 0..bom.len() {
                let mut ruim = bom.clone();
                ruim[i] ^= 0x15;
                let _ = le(&ruim, HOJE);
                if i % 7 == 0 {
                    let _ = le(&bom[..i], HOJE);
                }
            }
        }
    }

    #[test]
    fn cpf_e_documento_nao_ficam_no_texto() {
        assert_eq!(limpa("PIX RECEBIDO 123.456.789-09 ANA 000012345678"), "PIX RECEBIDO ANA");
        assert_eq!(limpa("PIX ***.456.789-** ANA LIMA"), "PIX ANA LIMA");
        assert_eq!(
            limpa("PIX 2F7K9QWERTYUIOPASDFGH1234"),
            "PIX 2F7K9QWERTYUIOPASDFGH1234",
            "é o código da cobrança"
        );
        assert_eq!(limpa("PARCELA 3/10 LOJA 45"), "PARCELA 3/10 LOJA 45");
    }
}
