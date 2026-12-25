//! Conta de dinheiro. Tudo é inteiro em centavos, e porcentagem em centésimos: 4000 é 40%.
//! Nenhum valor passa por ponto flutuante.

use sha2::{Digest, Sha256};
use time::{Date, Month};
use uuid::Uuid;

/// R$ 100 milhões. Acima disto é erro de digitação, e abaixo nenhuma conta daqui passa do que cabe em `i64`.
pub const TETO: i64 = 10_000_000_000;
/// 100% em centésimos.
pub const CEM: i64 = 10_000;

/// Parte de um valor que não é negativo. Meio centavo sobe, como na conta feita à mão.
pub fn porcento(valor: i64, centesimos: i64) -> i64 {
    (valor * centesimos + CEM / 2) / CEM
}

/// Divide em parcelas que somam sempre o total. O centavo que sobra vai para as primeiras.
pub fn divide(total: i64, parcelas: i16) -> Vec<i64> {
    let n = i64::from(parcelas.max(1));
    let (cada, sobra) = (total / n, total % n);
    (0..n).map(|i| cada + i64::from(i < sobra)).collect()
}

/// Reparte a taxa de um pagamento pelas linhas de produção ligadas a ele, na proporção do valor.
/// `ja` é quanto do pagamento já tem dono, e a taxa que essas linhas levaram. Quando as linhas cobrem o
/// pagamento inteiro, as partes somam a taxa inteira. Cada linha é (valor, desconto): a parte dela nunca passa
/// do que sobra depois do desconto.
pub fn reparte_taxa(taxa: i64, pagamento: i64, ja: (i64, i64), linhas: &[(i64, i64)]) -> Vec<i64> {
    let (mut coberto, mut usada) = ja;
    linhas
        .iter()
        .map(|&(valor, desconto)| {
            coberto += valor;
            let resta = (taxa - usada).max(0);
            let parte = if coberto >= pagamento {
                resta
            } else {
                // Dois valores de até 1e10 juntos passam do que cabe em i64.
                let (t, v, p) = (i128::from(taxa), i128::from(valor), i128::from(pagamento.max(1)));
                i64::try_from((t * v + p / 2) / p).unwrap_or(resta).min(resta)
            };
            let parte = parte.min(valor - desconto).max(0);
            usada += parte;
            parte
        })
        .collect()
}

/// Reparte `quanto` pelas linhas na proporção de cada uma dentro de `total`. As partes somam certo: a conta anda
/// pelo acumulado, então nenhum centavo some nem aparece.
pub fn reparte(quanto: i64, total: i64, linhas: &[i64]) -> Vec<i64> {
    let ate = |soma: i128| i64::try_from(i128::from(quanto) * soma / i128::from(total.max(1))).unwrap_or(0);
    let mut soma = 0_i128;
    linhas
        .iter()
        .map(|&v| {
            let antes = ate(soma);
            soma += i128::from(v);
            ate(soma) - antes
        })
        .collect()
}

/// O desconto passa do que a pessoa pode dar sozinha? Compara sem dividir, para não perder centavo.
pub fn desconto_pede_aprovacao(total: i64, desconto: i64, livre: i64) -> bool {
    desconto * CEM > total * livre
}

/// O mesmo dia, `n` meses depois. Dia 31 vira o último dia de um mês mais curto.
pub fn soma_meses(d: Date, n: i32) -> Date {
    let meses = d.year() * 12 + i32::from(u8::from(d.month())) - 1 + n;
    let ano = meses.div_euclid(12);
    let mes = u8::try_from(meses.rem_euclid(12) + 1).ok().and_then(|m| Month::try_from(m).ok());
    mes.and_then(|m| Date::from_calendar_date(ano, m, d.day().min(m.length(ano))).ok()).unwrap_or(d)
}

/// Id da parcela `n` de um lançamento ou orçamento. Sai sempre igual, então o mesmo pedido mandado de novo
/// cai nas mesmas linhas em vez de criar outras.
pub fn id_da_parcela(origem: Uuid, n: usize) -> Uuid {
    let mut h = Sha256::new();
    h.update(origem.as_bytes());
    h.update(n.to_be_bytes());
    let r: [u8; 32] = h.finalize().into();
    let mut b = [0; 16];
    b.copy_from_slice(&r[..16]);
    uuid::Builder::from_custom_bytes(b).into_uuid()
}

/// `R$ 1.234,50`, e `R$ 1.234` quando não há centavos.
pub fn reais(centavos: i64) -> String {
    let (inteiro, resto) = (centavos.unsigned_abs() / 100, centavos.unsigned_abs() % 100);
    let numero = inteiro.to_string();
    let mut com_ponto = String::with_capacity(numero.len() + 8);
    for (i, c) in numero.chars().enumerate() {
        if i > 0 && (numero.len() - i).is_multiple_of(3) {
            com_ponto.push('.');
        }
        com_ponto.push(c);
    }
    let sinal = if centavos < 0 { "-" } else { "" };
    if resto == 0 { format!("{sinal}R$ {com_ponto}") } else { format!("{sinal}R$ {com_ponto},{resto:02}") }
}

/// `40%`, `37,5%`.
pub fn por_extenso(centesimos: i64) -> String {
    let (inteiro, resto) = (centesimos / 100, centesimos % 100);
    match (resto, resto % 10) {
        (0, _) => format!("{inteiro}%"),
        (r, 0) => format!("{inteiro},{}%", r / 10),
        (r, _) => format!("{inteiro},{r:02}%"),
    }
}

#[cfg(test)]
mod testes {
    use time::macros::date;

    use super::*;

    #[test]
    fn parcelas_somam_sempre_o_total() {
        assert_eq!(divide(10_000, 3), [3334, 3333, 3333]);
        assert_eq!(divide(120_000, 1), [120_000]);
        for total in [1, 2, 23, 24, 99, 100, 101, 71_000, 99_999, 1_234_567, TETO] {
            for n in 1..=24 {
                let p = divide(total, n);
                assert_eq!((p.len(), p.iter().sum::<i64>()), (usize::try_from(n).unwrap(), total));
                assert!(
                    p[0] - p[p.len() - 1] <= 1,
                    "{total} em {n}: ninguém paga mais que um centavo a mais"
                );
            }
        }
    }

    #[test]
    fn meio_centavo_sobe() {
        assert_eq!(porcento(16_000, 4000), 6400);
        assert_eq!(porcento(38_800, 5000), 19_400);
        assert_eq!(
            [porcento(1, 5000), porcento(1, 4999), porcento(3, 5000), porcento(33, 3333)],
            [1, 0, 2, 11]
        );
        assert_eq!((porcento(TETO, CEM), porcento(TETO, 0)), (TETO, 0));
    }

    #[test]
    fn taxa_repartida_soma_a_taxa() {
        assert_eq!(reparte_taxa(1200, 40_000, (0, 0), &[(40_000, 0)]), [1200]);
        assert_eq!(reparte_taxa(100, 30_000, (0, 0), &[(10_000, 0); 3]), [33, 33, 34]);
        for taxa in [0, 1, 7, 999, 1000] {
            for linhas in
                [vec![(100, 0), (900, 0)], vec![(333, 0), (333, 0), (334, 0)], vec![(1, 0), (999, 0)]]
            {
                let p = reparte_taxa(taxa, 1000, (0, 0), &linhas);
                assert_eq!(p.iter().sum::<i64>(), taxa, "{taxa} em {linhas:?}");
            }
        }
        // Linhas que não cobrem o pagamento levam só a parte delas, e quem chega depois completa.
        assert_eq!(reparte_taxa(1000, 100_000, (0, 0), &[(40_000, 0)]), [400]);
        assert_eq!(reparte_taxa(1000, 100_000, (40_000, 400), &[(60_000, 0)]), [600]);
        // O desconto de material vem antes: a taxa nunca deixa a linha negativa.
        assert_eq!(reparte_taxa(500, 1000, (0, 0), &[(1000, 800)]), [200]);
        assert_eq!(reparte_taxa(TETO, TETO, (0, 0), &[(TETO / 2, 0), (TETO / 2, 0)]), [TETO / 2; 2]);
    }

    #[test]
    fn taxa_nunca_passa_da_que_resta() {
        // Meio centavo sobe em cada linha, e a soma das linhas não pode passar da taxa.
        assert_eq!(reparte_taxa(3, 12, (0, 0), &[(2, 0); 4]), [1, 1, 1, 0]);
        assert_eq!(reparte_taxa(100, 1000, (500, 130), &[(500, 0)]), [0], "já levaram mais do que a taxa");
        assert_eq!(
            reparte_taxa(100, 1000, (0, 0), &[(1000, 1200)]),
            [0],
            "o desconto já levou a linha inteira"
        );
    }

    #[test]
    fn o_que_se_reparte_soma_certo_centavo_por_centavo() {
        assert_eq!(reparte(100, 300, &[100, 100, 100]), [33, 33, 34]);
        assert_eq!(reparte(500, 1000, &[200, 300]), [100, 150], "as linhas que faltam levam o resto depois");
        assert_eq!((reparte(5, 1, &[1]), reparte(5, 0, &[0])), (vec![5], vec![0]));
        assert_eq!(reparte(TETO, TETO, &[TETO / 2; 2]), [TETO / 2; 2]);
        for quanto in [0, 1, 7, 99, 1000] {
            for linhas in [vec![1, 999], vec![333, 333, 334], vec![250; 4], vec![0, 1000]] {
                let p = reparte(quanto, 1000, &linhas);
                assert_eq!(p.iter().sum::<i64>(), quanto, "{quanto} em {linhas:?}");
                assert!(p.iter().zip(&linhas).all(|(p, l)| (0..=*l).contains(p)), "{quanto} em {linhas:?}");
            }
        }
    }

    #[test]
    fn desconto_no_limite_passa_e_um_centavo_a_mais_nao() {
        assert!(!desconto_pede_aprovacao(120_000, 12_000, 1000));
        assert!(desconto_pede_aprovacao(120_000, 12_001, 1000));
        assert!(desconto_pede_aprovacao(100, 1, 0) && !desconto_pede_aprovacao(0, 0, 0));
    }

    #[test]
    fn vencimento_no_fim_do_mes_nao_escapa() {
        assert_eq!(soma_meses(date!(2026 - 12 - 21), 1), date!(2027 - 01 - 21));
        assert_eq!(soma_meses(date!(2027 - 01 - 31), 1), date!(2027 - 02 - 28));
        assert_eq!(soma_meses(date!(2027 - 01 - 31), 13), date!(2028 - 02 - 29));
        assert_eq!(soma_meses(date!(2027 - 01 - 31), 0), date!(2027 - 01 - 31));
        assert_eq!(soma_meses(date!(2027 - 01 - 31), 23), date!(2028 - 12 - 31));
    }

    #[test]
    fn dinheiro_por_extenso() {
        assert_eq!([reais(12_345), reais(100_000_000)], ["R$ 123,45", "R$ 1.000.000"]);
        assert_eq!(
            [reais(0), reais(5), reais(120_000), reais(123_456_789)],
            ["R$ 0", "R$ 0,05", "R$ 1.200", "R$ 1.234.567,89"]
        );
        assert_eq!(reais(-6000), "-R$ 60");
        assert_eq!(
            [por_extenso(4000), por_extenso(3750), por_extenso(333), por_extenso(5)],
            ["40%", "37,5%", "3,33%", "0,05%"]
        );
    }

    #[test]
    fn id_da_parcela_nao_muda_nem_repete() {
        let (a, b) = (Uuid::now_v7(), Uuid::now_v7());
        assert_eq!(id_da_parcela(a, 1), id_da_parcela(a, 1));
        assert!(id_da_parcela(a, 1) != id_da_parcela(a, 2) && id_da_parcela(a, 1) != id_da_parcela(b, 1));
    }
}
