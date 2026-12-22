//! Chance de o orçamento fechar. É conta por regra, com cada sinal escrito na tela. Não é promessa nem estudo:
//! serve para a recepção escolher por quem começar.

use serde::Serialize;
use time::Date;

/// O que se sabe de um orçamento enviado e ainda sem resposta final.
#[derive(Debug, Clone, Default)]
pub struct Sinais {
    pub visto_vezes: i32,
    /// Dias desde o envio.
    pub dias: i64,
    /// Dias que faltam para o contato combinado. Negativo é atraso.
    pub falta: Option<i64>,
    /// A última resposta anotada e quantas vezes a pessoa não atendeu.
    pub ultima: Option<String>,
    pub sem_resposta: i64,
    pub ja_recusou: bool,
    pub ja_atendido: bool,
    /// Próximo horário marcado: quantos dias faltam, o dia e a hora.
    pub vem: Option<(i64, Date, String)>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Motivo {
    /// `+` ajuda, `-` atrapalha.
    pub sinal: char,
    pub texto: String,
}

/// De 5 a 95: nada é certo antes da resposta. Começa em 50 e cada sinal soma ou tira.
pub fn chance(s: &Sinais) -> (i32, Vec<Motivo>) {
    let mut n = 50;
    let mut motivos = Vec::new();
    let mut pesa = |pontos: i32, texto: String| {
        n += pontos;
        motivos.push(Motivo { sinal: if pontos > 0 { '+' } else { '-' }, texto });
    };
    match s.visto_vezes {
        ..=0 if s.dias >= 2 => pesa(-15, "Ainda não abriu a mensagem".into()),
        ..=0 => {}
        1 => pesa(5, "Abriu a mensagem".into()),
        v => pesa(15, format!("Abriu {v} vezes")),
    }
    match &s.vem {
        Some((0, _, hora)) => pesa(15, format!("Vem hoje às {hora}")),
        Some((d, dia, _)) if *d <= 7 => {
            pesa(10, format!("Vem em {:02}/{:02}", dia.day(), u8::from(dia.month())));
        }
        _ => {}
    }
    if s.ja_atendido {
        pesa(5, "Já é paciente da clínica".into());
    }
    match s.falta {
        Some(f) if f < 0 => pesa(-10, "Passou do dia de chamar".into()),
        Some(_) if s.ultima.as_deref() == Some("pensando") => pesa(10, "Marcou o dia da resposta".into()),
        _ => {}
    }
    match s.sem_resposta {
        ..=0 => {}
        1 => pesa(-5, "Não atendeu uma vez".into()),
        v => pesa(-15, format!("Não atendeu {v} vezes")),
    }
    if s.dias > 15 {
        pesa(-15, format!("Enviado há {} dias", s.dias));
    }
    if s.ja_recusou {
        pesa(-20, "Já disse não uma vez".into());
    }
    (n.clamp(5, 95), motivos)
}

#[cfg(test)]
mod testes {
    use time::macros::date;

    use super::*;

    #[test]
    fn quem_abriu_e_vem_hoje_passa_na_frente() {
        let bruno = Sinais {
            visto_vezes: 3,
            dias: 7,
            falta: Some(0),
            vem: Some((0, date!(2026 - 12 - 21), "11:00".into())),
            ..Sinais::default()
        };
        let (n, m) = chance(&bruno);
        assert_eq!(n, 80);
        assert_eq!(m[1], Motivo { sinal: '+', texto: "Vem hoje às 11:00".into() });
        let otavio = Sinais { dias: 10, falta: Some(-3), ja_atendido: true, ..Sinais::default() };
        let (n, m) = chance(&otavio);
        assert_eq!((n, m.iter().map(|m| m.sinal).collect::<String>()), (30, "-+-".into()));
    }

    #[test]
    fn todo_ponto_tem_motivo_e_nada_e_certo() {
        assert_eq!(chance(&Sinais::default()), (50, vec![]));
        let ruim =
            Sinais { dias: 40, falta: Some(-9), sem_resposta: 3, ja_recusou: true, ..Sinais::default() };
        assert_eq!((chance(&ruim).0, chance(&ruim).1.len()), (5, 5));
        let bom = Sinais {
            visto_vezes: 9,
            falta: Some(2),
            ultima: Some("pensando".into()),
            ja_atendido: true,
            vem: Some((3, date!(2026 - 12 - 24), "08:00".into())),
            ..Sinais::default()
        };
        assert_eq!(chance(&bom).0, 90);
    }
}
