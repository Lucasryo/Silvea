//! O caixa dia a dia até onde se vê. Só conta, sem banco e sem relógio: o que já está combinado, o que volta todo mês,
//! o que costuma acontecer, e o primeiro dia em que falta.

use std::collections::HashMap;

use serde::Serialize;
use time::{Date, Duration};
use uuid::Uuid;

use crate::{
    dinheiro::{reparte, soma_meses},
    tipos::Dia,
};

/// De hoje até noventa dias depois, contando hoje.
pub const DIAS: usize = 91;
/// O costume olha doze semanas, e com menos de quatro não diz nada.
const SEMANAS: i64 = 12;
const POUCAS: i64 = 4;
/// Um mês de semanas inteiras: convênio, repasse e parcela caem uma vez por mês, e a semana sozinha contaria duas vezes.
pub const BLOCO: usize = 28;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fonte {
    /// Está no caixa, com data.
    Caixa,
    /// A pessoa disse que se repete, e o vencimento ainda não nasceu.
    Repete,
    /// Sai todo mês, e ninguém confirmou que se repete.
    Costuma,
    /// O relatório da maquininha disse o dia.
    Maquininha,
}

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    /// Só quem está no caixa e é um só.
    pub id: Option<Uuid>,
    pub versao: Option<i32>,
    /// Quando deve acontecer.
    pub dia: Dia,
    /// O vencimento, quando ele não é o dia esperado.
    pub era: Option<Dia>,
    /// Positivo entra, negativo sai.
    pub valor: i64,
    pub nome: String,
    pub categoria: String,
    pub fonte: Fonte,
    pub porque: Option<String>,
    /// Conta que volta todo mês: não gasta o lugar do que varia.
    #[serde(skip)]
    pub mensal: bool,
}

/// A posição de um dia na conta. O que passou conta hoje; o que passa do fim não conta.
pub fn casa(dia: Date, hoje: Date) -> Option<usize> {
    usize::try_from((dia - hoje).whole_days().max(0)).ok().filter(|n| *n < DIAS)
}

/// Os dias em que uma conta mensal vence, de `desde` até `ate`.
pub fn vencimentos(dia: u8, desde: Date, ate: Date) -> Vec<Date> {
    let mut v = vec![];
    let mut mes = desde.replace_day(1).unwrap_or(desde);
    while mes <= ate {
        let d = mes.replace_day(dia.clamp(1, mes.month().length(mes.year()))).unwrap_or(mes);
        if d >= desde && d <= ate {
            v.push(d);
        }
        mes = soma_meses(mes, 1);
    }
    v
}

/// A conta que o extrato vê todo mês já está no caixa com outro nome? Mesma época e quase o mesmo valor bastam: contar
/// o aluguel duas vezes é pior do que deixar de contar uma conta parecida.
pub fn ja_esta(itens: &[Item], valor: i64, dia: Date) -> Option<usize> {
    itens.iter().position(|i| {
        i.fonte == Fonte::Caixa
            && i.valor < 0
            && (i.era.unwrap_or(i.dia).0 - dia).whole_days().abs() <= 10
            && (i.valor.abs() - valor.abs()).abs() * 5 <= valor.abs()
    })
}

/// O que costuma acontecer num dia qualquer, pela média do mesmo dia da semana.
pub struct Costume {
    semana: [i64; 7],
}

/// Um movimento que já aconteceu: o dia, o valor sem sinal e de quem é.
pub type Passado<'a> = (Date, i64, &'a str);

impl Costume {
    /// Quantas semanas inteiras há para olhar, se bastam.
    pub fn semanas(desde: Date, fim: Date) -> Option<i64> {
        let n = ((fim - desde).whole_days() / 7).min(SEMANAS);
        (n >= POUCAS).then_some(n)
    }

    /// `fim` é o primeiro dia que ainda não se conhece inteiro.
    pub fn novo(passado: &[Passado], semanas: i64, fim: Date) -> Self {
        let de = fim - Duration::days(semanas * 7);
        let v: Vec<&Passado> = passado.iter().filter(|p| p.0 >= de && p.0 < fim).collect();
        let total: i64 = v.iter().map(|p| p.1).sum();
        let mut vezes: HashMap<&str, usize> = HashMap::new();
        for p in &v {
            *vezes.entry(p.2).or_default() += 1;
        }
        let mut semana = [0; 7];
        for (dia, valor, quem) in v {
            // Uma compra grande, uma vez só, não é costume.
            if vezes[quem] == 1 && valor * 10 > total {
                continue;
            }
            semana[usize::from(dia.weekday().number_days_from_sunday())] += valor;
        }
        Self { semana: semana.map(|v| v / semanas) }
    }

    /// Quanto o costume soma num bloco de semanas inteiras.
    pub fn bloco(&self, dias: usize) -> i64 {
        self.semana.iter().sum::<i64>() * i64::try_from(dias / 7).unwrap_or(0)
    }

    /// O que falta para cada bloco de dias chegar ao costume. O que já está combinado e o que costuma acontecer falam do
    /// mesmo dinheiro: vale o maior, nunca a soma. Hoje fica de fora, porque já começou.
    pub fn completa(&self, hoje: Date, combinado: &[i64], bloco: usize) -> Vec<i64> {
        let mut r = vec![0; combinado.len()];
        let mut i = 1;
        while i < combinado.len() {
            let ate = (i + bloco).min(combinado.len());
            let dias: Vec<i64> = (i..ate)
                .map(|n| {
                    let d = hoje + Duration::days(i64::try_from(n).unwrap_or(0));
                    self.semana[usize::from(d.weekday().number_days_from_sunday())]
                })
                .collect();
            let espera: i64 = dias.iter().sum();
            let falta = (espera - combinado[i..ate].iter().sum::<i64>()).max(0);
            for (n, v) in reparte(falta, espera, &dias).into_iter().enumerate() {
                r[i + n] = v;
            }
            i = ate;
        }
        r
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Falta {
    /// O primeiro dia que termina no vermelho.
    pub dia: Dia,
    /// Como ele termina.
    pub fica: i64,
    /// O pior dia antes de voltar a sobrar.
    pub fundo_em: Dia,
    pub fundo: i64,
    /// Quando volta a sobrar, se volta.
    pub volta: Option<Dia>,
}

/// `anda` é quanto o caixa muda em cada dia, a partir de hoje.
pub fn falta(saldo: i64, anda: &[i64], hoje: Date) -> Option<Falta> {
    let mut fica = saldo;
    let mut r: Option<Falta> = None;
    for (n, v) in anda.iter().enumerate() {
        fica += v;
        let dia = Dia(hoje + Duration::days(i64::try_from(n).unwrap_or(0)));
        match (&mut r, fica < 0) {
            (None, true) => r = Some(Falta { dia, fica, fundo_em: dia, fundo: fica, volta: None }),
            (Some(f), true) if fica < f.fundo => (f.fundo_em, f.fundo) = (dia, fica),
            (Some(f), false) => {
                f.volta = Some(dia);
                break;
            }
            _ => {}
        }
    }
    r
}

/// Quanto um convênio costuma passar do vencimento. Com menos de três pagamentos, não se diz nada, e adiantado não conta.
pub fn demora(mut dias: Vec<i64>) -> Option<i64> {
    if dias.len() < 3 {
        return None;
    }
    dias.sort_unstable();
    Some(dias[dias.len() / 2]).filter(|d| *d > 0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;

    const HOJE: Date = date!(2026 - 12 - 21);

    fn item(dia: Date, valor: i64) -> Item {
        Item {
            id: None,
            versao: None,
            dia: Dia(dia),
            era: None,
            valor,
            nome: "Conta".into(),
            categoria: "outros".into(),
            fonte: Fonte::Caixa,
            porque: None,
            mensal: false,
        }
    }

    #[test]
    fn o_primeiro_dia_em_que_falta_e_quando_volta() {
        let f = falta(1000, &[0, -500, -600, -50, 100, 400, -9000], HOJE).unwrap();
        assert_eq!((f.dia, f.fica), (Dia(date!(2026 - 12 - 23)), -100));
        assert_eq!((f.fundo_em, f.fundo), (Dia(date!(2026 - 12 - 24)), -150));
        assert_eq!(f.volta, Some(Dia(date!(2026 - 12 - 26))), "a segunda falta é outra conversa");
        assert_eq!(falta(1000, &[0, -1000, 0], HOJE), None, "zerar não é faltar");
        assert_eq!(falta(-1, &[0], HOJE).unwrap().dia, Dia(HOJE));
        assert_eq!(falta(0, &[-1, 0], HOJE).unwrap().volta, None);
    }

    #[test]
    fn conta_mensal_cai_no_dia_que_o_mes_tem() {
        assert_eq!(
            vencimentos(31, date!(2027 - 01 - 31), date!(2027 - 03 - 21)),
            [date!(2027 - 01 - 31), date!(2027 - 02 - 28)]
        );
        assert_eq!(
            vencimentos(5, HOJE, date!(2027 - 02 - 05)),
            [date!(2027 - 01 - 05), date!(2027 - 02 - 05)]
        );
        assert_eq!(vencimentos(5, HOJE, HOJE), [] as [Date; 0]);
    }

    #[test]
    fn a_mesma_conta_com_dois_nomes_conta_uma_vez() {
        let v = [item(date!(2027 - 01 - 08), -450_000), item(date!(2027 - 01 - 08), 90_000)];
        assert_eq!(ja_esta(&v, 450_000, date!(2027 - 01 - 05)), Some(0));
        assert_eq!(ja_esta(&v, 400_000, date!(2027 - 01 - 05)), Some(0), "o valor pode ter mudado um pouco");
        assert_eq!(ja_esta(&v, 300_000, date!(2027 - 01 - 05)), None);
        assert_eq!(ja_esta(&v, 450_000, date!(2027 - 02 - 05)), None, "a do outro mês é outra");
        assert_eq!(ja_esta(&v, 90_000, date!(2027 - 01 - 08)), None, "entrada não paga conta");
    }

    #[test]
    fn costume_e_combinado_nao_somam() {
        // Quatro semanas com 700 toda segunda, e uma compra grande que não se repete.
        let mut v: Vec<Passado> = (1..=4).map(|n| (HOJE - Duration::days(n * 7), 700, "a")).collect();
        v.push((date!(2026 - 12 - 16), 90_000, "obra"));
        let n = Costume::semanas(date!(2026 - 11 - 20), HOJE).unwrap();
        assert_eq!(n, 4);
        let c = Costume::novo(&v, n, HOJE);
        let mut combinado = vec![0; 15];
        assert_eq!(c.completa(HOJE, &combinado, 7).iter().sum::<i64>(), 1400, "duas segundas");
        assert_eq!(c.bloco(28), 2800);
        combinado[3] = 200;
        let r = c.completa(HOJE, &combinado, 7);
        assert_eq!((r[7], r[14]), (500, 700), "o que já está combinado desconta da mesma semana");
        combinado[3] = 5000;
        assert_eq!(c.completa(HOJE, &combinado, 7)[7], 0);
        assert_eq!(c.completa(HOJE, &combinado, 28).iter().sum::<i64>(), 0, "no mês inteiro também");
        assert_eq!(r[0], 0, "hoje já começou");
        assert_eq!(Costume::semanas(date!(2026 - 11 - 30), HOJE), None);
    }

    #[test]
    fn nenhum_centavo_some_no_costume() {
        let v: Vec<Passado> = (1..=28).map(|n| (HOJE - Duration::days(n), 1000 + n * 7, "a")).collect();
        let c = Costume::novo(&v, 4, HOJE);
        let semana: i64 = c.semana.iter().sum();
        let r = c.completa(HOJE, &[0; 8], 7);
        assert_eq!(r.iter().sum::<i64>(), semana);
        let mut com = [0; 8];
        com[2] = 1234;
        assert_eq!(c.completa(HOJE, &com, 7).iter().sum::<i64>(), semana - 1234);
    }

    #[test]
    fn demora_do_convenio_e_a_do_meio() {
        assert_eq!(demora(vec![40, 3, 12]), Some(12));
        assert_eq!(demora(vec![-5, -1, 0]), None);
        assert_eq!(demora(vec![9, 9]), None);
    }

    #[test]
    fn o_que_venceu_conta_hoje_e_o_que_passa_do_fim_nao_conta() {
        assert_eq!(casa(date!(2026 - 12 - 1), HOJE), Some(0));
        assert_eq!(casa(HOJE + Duration::days(90), HOJE), Some(90));
        assert_eq!(casa(HOJE + Duration::days(91), HOJE), None);
    }
}
