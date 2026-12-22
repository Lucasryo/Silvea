//! Quando o item acaba e o que vence antes de ser usado. Conta pura: recebe os lotes e o ritmo de uso.

use serde::Serialize;
use time::{Date, Duration};
use uuid::Uuid;

use crate::tipos::Dia;

/// Sem uso conhecido, avisa do que vence dentro deste prazo.
const PERTO: i64 = 30;
/// Item novo tem pouca história: um uso no primeiro dia não pode parecer 30 por mês.
const DIAS_MINIMOS: i64 = 7;
/// Folga das contas com fração, para 10,0 não virar 9,9999.
const FOLGA: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lote {
    pub id: Uuid,
    pub vence_em: Option<Date>,
    pub saldo: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Sobra {
    pub lote_id: Uuid,
    pub quantidade: i64,
    pub vence_em: Dia,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Previsao {
    /// O que dá para usar hoje. Lote vencido não conta.
    pub saldo: i64,
    pub vencido: i64,
    pub uso_por_dia: f64,
    /// Nulo quando ninguém usou nos últimos 30 dias.
    pub falta_dias: Option<i64>,
    pub acaba_em: Option<Dia>,
    pub vence_antes: Vec<Sobra>,
    /// Acaba antes de uma entrega chegar.
    pub pedir: bool,
}

#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn inteiro(n: f64) -> i64 {
    (n + FOLGA).floor() as i64
}

/// `lotes` na ordem de vencimento, com os sem data no fim. `usado` é a soma de até 30 dias, e `dias` há quantos
/// dias o item existe, no máximo 30.
#[allow(clippy::cast_precision_loss)]
pub fn preve(hoje: Date, lotes: &[Lote], usado: i64, dias: i64, entrega: i64) -> Previsao {
    let vale = |l: &&Lote| l.vence_em.is_none_or(|v| v >= hoje);
    let saldo: i64 = lotes.iter().filter(vale).map(|l| l.saldo).sum();
    let vencido = lotes.iter().map(|l| l.saldo).sum::<i64>() - saldo;
    let uso = usado as f64 / dias.clamp(DIAS_MINIMOS, 30) as f64;
    let (mut passou, mut vence_antes) = (0.0_f64, vec![]);
    for l in lotes.iter().filter(vale) {
        let faltam = l.vence_em.map(|v| (v - hoje).whole_days());
        let usa = match faltam {
            _ if uso <= 0.0 => 0.0,
            Some(f) => ((f as f64 - passou) * uso).clamp(0.0, l.saldo as f64),
            None => l.saldo as f64,
        };
        if uso > 0.0 {
            passou += usa / uso;
        }
        let quantidade = inteiro(l.saldo as f64 - usa);
        if let Some(v) = l.vence_em
            && quantidade >= 1
            && (uso > 0.0 || faltam.is_some_and(|f| f <= PERTO))
        {
            vence_antes.push(Sobra { lote_id: l.id, quantidade, vence_em: Dia(v) });
        }
    }
    // Dez anos bastam: daí em diante a data não ajuda ninguém e a conta pode passar do calendário.
    let falta_dias = (uso > 0.0).then(|| inteiro(passou).min(3650));
    Previsao {
        saldo,
        vencido,
        uso_por_dia: (uso * 100.0).round() / 100.0,
        falta_dias,
        acaba_em: falta_dias.and_then(|d| hoje.checked_add(Duration::days(d))).map(Dia),
        vence_antes,
        pedir: saldo == 0 || falta_dias.is_some_and(|d| d < entrega),
    }
}

#[cfg(test)]
mod testes {
    use time::macros::date;

    use super::*;

    const HOJE: Date = date!(2026 - 12 - 21);

    fn lotes(l: &[(i64, Option<i64>)]) -> Vec<Lote> {
        l.iter()
            .map(|(saldo, vence)| Lote {
                id: Uuid::nil(),
                saldo: *saldo,
                vence_em: vence.map(|d| HOJE + Duration::days(d)),
            })
            .collect()
    }

    /// Os números da tela aprovada: entrega em 7 dias.
    #[test]
    fn bate_com_a_tela() {
        let p = preve(HOJE, &lotes(&[(2, Some(300))]), 15, 30, 7);
        assert_eq!((p.falta_dias, p.pedir, p.uso_por_dia), (Some(4), true, 0.5));
        assert_eq!(p.acaba_em, Some(Dia(date!(2026 - 12 - 25))));
        let p = preve(HOJE, &lotes(&[(100, Some(10)), (140, Some(500))]), 240, 30, 7);
        assert_eq!((p.falta_dias, p.pedir), (Some(27), false));
        assert_eq!(p.vence_antes.iter().map(|s| s.quantidade).collect::<Vec<_>>(), [20]);
        let p = preve(HOJE, &lotes(&[(120, Some(18)), (80, Some(420))]), 150, 30, 7);
        assert_eq!(p.vence_antes[0].quantidade, 30);
        assert_eq!(p.falta_dias, Some(34));
    }

    #[test]
    fn vencido_nao_conta_e_o_ultimo_dia_ainda_vale() {
        let p = preve(HOJE, &lotes(&[(50, Some(-1)), (10, Some(0))]), 0, 30, 7);
        assert_eq!((p.saldo, p.vencido, p.falta_dias), (10, 50, None));
        assert_eq!(p.vence_antes[0].quantidade, 10);
        assert!(!p.pedir);
        assert!(preve(HOJE, &lotes(&[(50, Some(-1))]), 0, 30, 7).pedir, "só tem vencido");
        assert!(preve(HOJE, &[], 0, 30, 7).pedir);
    }

    #[test]
    fn item_novo_nao_dispara_o_ritmo() {
        assert_eq!(preve(HOJE, &lotes(&[(70, None)]), 7, 1, 7).falta_dias, Some(70));
        assert_eq!(preve(HOJE, &lotes(&[(1_000_000, None)]), 1, 30, 7).falta_dias, Some(3650));
    }
}
