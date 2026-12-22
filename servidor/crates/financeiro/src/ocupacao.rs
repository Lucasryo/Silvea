//! Quanto da agenda aberta teve gente. Hora aberta é o expediente menos folga, bloqueio e feriado.
//! Tudo em minutos contados a partir de um primeiro dia, na hora da clínica.

use std::collections::HashSet;

use serde::Deserialize;
use time::Date;
use uuid::Uuid;

const DIA: i32 = 1440;

#[derive(Debug, Clone, Deserialize)]
pub struct Expediente {
    pub profissional_id: Uuid,
    /// 0 é domingo.
    pub dia: u8,
    pub de: i32,
    pub ate: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Bloqueio {
    /// Vazio fecha a clínica inteira.
    pub profissional_id: Option<Uuid>,
    pub de: i32,
    pub ate: i32,
}

/// Um trecho de dias, em posições a partir do primeiro. O fim fica de fora.
#[derive(Debug, Clone, Copy)]
pub struct Trecho {
    pub de: i32,
    pub ate: i32,
}

pub struct Grade {
    primeiro: Date,
    expedientes: Vec<Expediente>,
    bloqueios: Vec<Bloqueio>,
    feriados: HashSet<Date>,
}

impl Grade {
    pub fn nova(
        primeiro: Date,
        expedientes: Vec<Expediente>,
        mut bloqueios: Vec<Bloqueio>,
        feriados: HashSet<Date>,
    ) -> Self {
        bloqueios.sort_by_key(|b| b.de);
        Self { primeiro, expedientes, bloqueios, feriados }
    }

    /// Minutos abertos de uma pessoa em cada dia do trecho.
    fn por_dia(&self, pessoa: Uuid, t: Trecho) -> impl Iterator<Item = (i32, i32)> {
        (t.de..t.ate).filter_map(move |n| {
            let dia = self.primeiro.checked_add(time::Duration::days(n.into()))?;
            if self.feriados.contains(&dia) {
                return None;
            }
            let semana = dia.weekday().number_days_from_sunday();
            let minutos = self
                .expedientes
                .iter()
                .filter(|e| e.profissional_id == pessoa && e.dia == semana)
                .map(|e| self.livre(pessoa, n * DIA + e.de, n * DIA + e.ate))
                .sum();
            Some((n, minutos))
        })
    }

    /// O que sobra de um intervalo depois dos bloqueios. Dois bloqueios por cima um do outro contam uma vez.
    fn livre(&self, pessoa: Uuid, de: i32, ate: i32) -> i32 {
        let (mut livre, mut aqui) = (0, de);
        for b in &self.bloqueios {
            if b.profissional_id.is_some_and(|p| p != pessoa) || b.ate <= aqui || b.de >= ate {
                continue;
            }
            livre += (b.de - aqui).max(0);
            aqui = aqui.max(b.ate);
        }
        livre + (ate - aqui).max(0)
    }

    pub fn abertos(&self, pessoa: Uuid, t: Trecho) -> i64 {
        self.por_dia(pessoa, t).map(|(_, m)| i64::from(m)).sum()
    }

    /// Dias em que ao menos uma pessoa atendeu em algum horário.
    pub fn dias_abertos(&self, t: Trecho) -> i64 {
        let pessoas: HashSet<Uuid> = self.expedientes.iter().map(|e| e.profissional_id).collect();
        let dias: HashSet<i32> = pessoas
            .into_iter()
            .flat_map(|p| self.por_dia(p, t).filter(|(_, m)| *m > 0).map(|(n, _)| n))
            .collect();
        i64::try_from(dias.len()).unwrap_or(0)
    }
}

/// De 0 a 10000. Encaixe pode encher mais que a hora aberta: para no 100%.
pub fn ocupacao(abertos: i64, ocupados: i64) -> i64 {
    if abertos <= 0 { 0 } else { (ocupados * 10_000 / abertos).clamp(0, 10_000) }
}

/// Quanto mudou por dia aberto, em centésimos: 1250 é 12,5% a mais. Mês com feriado não perde na comparação.
/// Nada quando não há com o que comparar.
pub fn variacao(agora: i64, dias: i64, antes: i64, dias_antes: i64) -> Option<i64> {
    let (a, b) = (i128::from(agora) * i128::from(dias_antes), i128::from(antes) * i128::from(dias));
    if b <= 0 || dias_antes <= 0 {
        return None;
    }
    i64::try_from((a - b) * 10_000 / b).ok()
}

#[cfg(test)]
mod testes {
    use time::macros::date;

    use super::*;

    /// Segunda a sexta, das 8 às 12 e das 14 às 18, a partir de terça, 1/12/2026.
    fn grade(bloqueios: Vec<Bloqueio>, feriados: &[Date]) -> (Uuid, Grade) {
        let p = Uuid::now_v7();
        let expedientes = (1..=5)
            .flat_map(|dia| {
                [(480, 720), (840, 1080)].map(|(de, ate)| Expediente { profissional_id: p, dia, de, ate })
            })
            .collect();
        (p, Grade::nova(date!(2026 - 12 - 01), expedientes, bloqueios, feriados.iter().copied().collect()))
    }
    const SEMANA: Trecho = Trecho { de: 0, ate: 7 };

    #[test]
    fn conta_so_os_dias_de_expediente() {
        let (p, g) = grade(vec![], &[]);
        assert_eq!((g.abertos(p, SEMANA), g.dias_abertos(SEMANA)), (5 * 480, 5));
        assert_eq!(g.abertos(Uuid::now_v7(), SEMANA), 0);
        assert_eq!(g.abertos(p, Trecho { de: 4, ate: 6 }), 0, "sábado e domingo");
        let (p, g) = grade(vec![], &[date!(2026 - 12 - 02)]);
        assert_eq!((g.abertos(p, SEMANA), g.dias_abertos(SEMANA)), (4 * 480, 4));
    }

    #[test]
    fn bloqueio_tira_so_a_hora_aberta_e_uma_vez() {
        let b = |quem, de, ate| Bloqueio { profissional_id: quem, de, ate };
        let p = Uuid::now_v7();
        let expedientes = vec![Expediente { profissional_id: p, dia: 2, de: 480, ate: 720 }];
        let livre = |bs: Vec<Bloqueio>| {
            Grade::nova(date!(2026 - 12 - 01), expedientes.clone(), bs, HashSet::new()).abertos(p, SEMANA)
        };
        assert_eq!(livre(vec![b(Some(p), 540, 600)]), 180);
        assert_eq!(livre(vec![b(Some(p), 540, 600), b(None, 570, 630), b(Some(p), 545, 550)]), 150);
        assert_eq!(livre(vec![b(None, -500, 5000)]), 0, "a clínica fechou o dia todo");
        assert_eq!(livre(vec![b(Some(Uuid::now_v7()), 0, 1440)]), 240, "a folga é de outra pessoa");
        assert_eq!(livre(vec![b(Some(p), 720, 900), b(Some(p), 0, 480)]), 240, "encosta, mas não tira");
    }

    #[test]
    fn compara_por_dia_aberto() {
        // Dezembro abriu 17 dias e novembro 15: entrou o mesmo por dia.
        assert_eq!(variacao(170, 17, 150, 15), Some(0));
        assert_eq!(variacao(150, 10, 100, 10), Some(5000));
        assert_eq!(variacao(50, 10, 100, 10), Some(-5000));
        assert_eq!((variacao(50, 10, 0, 10), variacao(0, 0, 0, 0)), (None, None));
        assert_eq!((ocupacao(0, 10), ocupacao(3, 1), ocupacao(60, 90)), (0, 3333, 10_000));
    }
}
