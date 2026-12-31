//! A conta das rotinas, sem banco e sem relógio próprio: recebe os casos, os passos e os freios, e diz o que sai, quando
//! e o que fica. A prova no passado e o relógio de verdade usam a mesma conta. É por isso que a prova vale.

use std::collections::{HashMap, HashSet};

use serde_json::Value;
use sqlx::FromRow;
use time::{Date, Duration, OffsetDateTime, Time, UtcOffset};
use uuid::Uuid;

use super::gatilhos::{Fazer, Gatilho, Passo};

/// Um caso: a consulta de alguém, um orçamento, um item que acaba.
#[derive(Debug, Clone, FromRow)]
pub struct Alvo {
    pub chave: String,
    /// A consulta, o orçamento, a conta ou o item.
    pub sobre: Uuid,
    pub paciente_id: Option<Uuid>,
    /// De quem se fala, por inteiro.
    pub nome: Option<String>,
    /// Quem recebe: o paciente ou o tutor.
    pub recebe: Option<String>,
    /// O fim do telefone. Dois animais do mesmo tutor são a mesma pessoa lendo.
    pub quem: Option<String>,
    pub aceita: Option<bool>,
    pub profissional: Option<String>,
    /// A pessoa que entra no sistema por quem atende.
    pub usuario_id: Option<Uuid>,
    pub ancora: OffsetDateTime,
    /// Desde quando o caso existe: ninguém é lembrado da consulta antes de marcar.
    pub nasceu: OffsetDateTime,
    pub parou_em: Option<OffsetDateTime>,
    pub parou_por: Option<String>,
    pub prazo: OffsetDateTime,
    /// Na fila da vaga, cada pessoa tem o seu passo.
    pub so_passo: Option<i16>,
    /// Como terminou, quando já terminou: `faltou`, por exemplo.
    pub fim: Option<String>,
    pub campos: Value,
    /// O minuto do dia em que a pessoa costuma responder. Só com o módulo `hora_do_lembrete`.
    #[sqlx(skip)]
    pub hora_boa: Option<i16>,
    /// Quando alguém da equipe já pediu o mesmo sim, por fora da rotina.
    #[sqlx(skip)]
    pub pediram: Vec<OffsetDateTime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Freios {
    /// Minutos do dia em que dá para mandar mensagem.
    pub de: i16,
    pub ate: i16,
    /// Mensagens por pessoa em sete dias, somando tudo.
    pub semana: usize,
    /// Mensagens das rotinas por dia, na clínica inteira.
    pub dia: usize,
}

impl Freios {
    /// Para a prova dizer o que teria sido exagero.
    pub const fn solto(self) -> Self {
        Self { semana: usize::MAX, dia: usize::MAX, ..self }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Que {
    Vai,
    /// Um freio não deixou, e não adianta tentar depois.
    Segura(String),
    /// O teto do dia: espera o dia virar.
    Espera,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evento {
    pub alvo: usize,
    pub passo: usize,
    pub quando: OffsetDateTime,
    pub que: Que,
}

/// O que já foi mandado, para a conta da semana e do dia.
#[derive(Debug, Default, Clone)]
pub struct Antes {
    /// Por fim de telefone, a hora de cada mensagem.
    pub por_pessoa: HashMap<String, Vec<OffsetDateTime>>,
    pub por_dia: HashMap<Date, usize>,
}

pub struct Plano {
    pub eventos: Vec<Evento>,
    /// Casos que acabaram sozinhos antes de algum passo: a pessoa confirmou, remarcou, pagou.
    pub pararam: usize,
}

const SEMANA: Duration = Duration::days(7);

fn meia_noite(dia: Date, off: UtcOffset) -> OffsetDateTime {
    dia.with_time(Time::MIDNIGHT).assume_offset(off)
}

/// A hora do passo, já dentro do horário de mandar quando é mensagem.
pub fn hora_do(p: &Passo, a: &Alvo, f: &Freios, off: UtcOffset) -> OffsetDateTime {
    let ancora = a.ancora.to_offset(off);
    let no_dia = |hora: i16| {
        meia_noite(ancora.date(), off)
            + Duration::days(p.dias.unwrap_or(0).into())
            + Duration::minutes(hora.into())
    };
    let t = p.min.map_or_else(|| no_dia(p.hora.unwrap_or(0)), |m| ancora + Duration::minutes(m.into()));
    if p.fazer == Fazer::Tarefa {
        return t;
    }
    // A hora de cada um muda a hora, nunca o dia, e só se ainda der tempo.
    if let (None, Some(h)) = (p.min, a.hora_boa) {
        let boa = no_dia(h.clamp(f.de, f.ate - 30));
        if boa < a.prazo {
            return boa;
        }
    }
    let (dia, min) = (meia_noite(t.date(), off), i16::from(t.hour()) * 60 + i16::from(t.minute()));
    if min < f.de {
        dia + Duration::minutes(f.de.into())
    } else if min >= f.ate {
        dia + Duration::days(1) + Duration::minutes(f.de.into())
    } else {
        t
    }
}

/// O trecho que a conta olha. No passado, cada passo sai na sua hora. No relógio, o que está devendo sai agora.
#[derive(Debug, Clone, Copy)]
pub struct Trecho {
    pub de: OffsetDateTime,
    pub ate: OffsetDateTime,
    pub off: UtcOffset,
    pub sai_agora: bool,
}

/// Uma rotina, com o que ela precisa para a conta.
#[derive(Clone, Copy)]
pub struct Rotina<'a> {
    pub g: &'a Gatilho,
    pub passos: &'a [Passo],
}

/// Tudo o que a rotina faria no trecho, em ordem de hora. `ja` são os passos que já aconteceram.
pub fn planeja(
    r: Rotina<'_>,
    alvos: &[Alvo],
    f: &Freios,
    t: Trecho,
    antes: &Antes,
    ja: &HashSet<(String, i16)>,
) -> Plano {
    let mut p = na_hora(r, alvos, f, t, ja);
    freia(r, alvos, f, t.off, antes, &mut p.eventos);
    p
}

/// O que está na hora, antes de olhar o que cada pessoa já recebeu. Quem chama passa o resultado por `freia`.
pub fn na_hora(r: Rotina<'_>, alvos: &[Alvo], f: &Freios, t: Trecho, ja: &HashSet<(String, i16)>) -> Plano {
    let Trecho { ate, off, .. } = t;
    let passos = r.passos;
    let (mut eventos, mut pararam) = (vec![], 0);
    for (i, a) in alvos.iter().enumerate() {
        for (n, p) in passos.iter().enumerate() {
            let n16 = i16::try_from(n).unwrap_or(i16::MAX);
            if a.so_passo.is_some_and(|s| s != n16) {
                continue;
            }
            let quando = hora_do(p, a, f, off);
            // O servidor ficou fora do ar e a consulta já passou: o que estava devendo não vai mais.
            if t.sai_agora && a.prazo <= ate {
                break;
            }
            if a.parou_em.is_some_and(|t| t <= quando) {
                // Só conta quem chegou a ter um passo pela frente.
                pararam +=
                    usize::from(quando >= a.nasceu && quando < a.prazo && quando >= t.de && quando <= ate);
                break;
            }
            if quando < a.nasceu
                || quando >= a.prazo
                || quando > ate
                || quando < t.de
                || p.n.is_some_and(|n| ja.contains(&(a.chave.clone(), n)))
            {
                continue;
            }
            // A recepção já pediu este sim hoje: a pessoa não ouve a mesma pergunta duas vezes no dia. A tarefa continua.
            let sai = if t.sai_agora { ate } else { quando };
            let dia = |q: OffsetDateTime| q.to_offset(off).date();
            if p.fazer == Fazer::Mensagem
                && a.pediram.iter().any(|q| *q <= sai && (dia(*q) == dia(quando) || dia(*q) == dia(sai)))
            {
                continue;
            }
            eventos.push(Evento { alvo: i, passo: n, quando, que: Que::Vai });
        }
    }
    eventos.sort_by_key(|e| (e.quando, e.alvo, e.passo));
    if t.sai_agora {
        // A mensagem que ficou devendo de noite espera a manhã. A tarefa da equipe não faz barulho.
        let agora = ate.to_offset(off);
        let min = i16::from(agora.hour()) * 60 + i16::from(agora.minute());
        let pode = (f.de..f.ate).contains(&min);
        eventos.retain(|e| pode || passos[e.passo].fazer == Fazer::Tarefa);
        eventos.iter_mut().for_each(|e| e.quando = ate);
        // Depois de uma pausa, dois passos do mesmo caso ficam devendo juntos. A pessoa recebe só o mais novo.
        let mut ja_tem = HashSet::new();
        for e in eventos.iter_mut().rev().filter(|e| passos[e.passo].fazer == Fazer::Mensagem) {
            if !ja_tem.insert(e.alvo) {
                e.que = Que::Segura("Já estava na hora da mensagem seguinte.".into());
            }
        }
    }
    Plano { eventos, pararam }
}

/// Só a mensagem que vai passa pela conta da semana e do dia: sem nenhuma, `antes` não muda nada.
pub fn conta_antes(passos: &[Passo], eventos: &[Evento]) -> bool {
    eventos.iter().any(|e| e.que == Que::Vai && passos[e.passo].fazer == Fazer::Mensagem)
}

pub fn freia(
    Rotina { g, passos }: Rotina<'_>,
    alvos: &[Alvo],
    f: &Freios,
    off: UtcOffset,
    antes: &Antes,
    eventos: &mut [Evento],
) {
    let (mut pessoa, mut dias) = (antes.por_pessoa.clone(), antes.por_dia.clone());
    for e in eventos {
        if passos[e.passo].fazer == Fazer::Tarefa || e.que != Que::Vai {
            continue;
        }
        let a = &alvos[e.alvo];
        let Some(quem) = &a.quem else {
            e.que = Que::Segura("Não há telefone na ficha.".into());
            continue;
        };
        if a.aceita == Some(false) {
            e.que = Que::Segura("Pediu para não receber mensagens.".into());
            continue;
        }
        if g.convite && a.aceita != Some(true) {
            e.que = Que::Segura("Não deu permissão para novidades.".into());
            continue;
        }
        let dela = pessoa.entry(quem.clone()).or_default();
        let na_semana = dela.iter().filter(|t| **t <= e.quando && e.quando - **t < SEMANA).count();
        if na_semana >= f.semana {
            let s = if na_semana == 1 { "mensagem" } else { "mensagens" };
            e.que = Que::Segura(format!("Já tinha recebido {na_semana} {s} em sete dias."));
            continue;
        }
        let no_dia = dias.entry(e.quando.to_offset(off).date()).or_default();
        if *no_dia >= f.dia {
            e.que = Que::Espera;
            continue;
        }
        *no_dia += 1;
        dela.push(e.quando);
    }
}

/// Alguém que receberia mais do que o freio deixa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exagero {
    pub quem: String,
    /// Quantas em quantos dias corridos, no pior trecho.
    pub seriam: usize,
    pub em_dias: i64,
    /// Quantas o freio deixa passar naquele mesmo trecho.
    pub recebe: usize,
    pub horas: Vec<OffsetDateTime>,
}

/// O pior trecho de sete dias de cada pessoa, sem freio e com ele. Do pior para o melhor.
pub fn exageros(
    solto: &HashMap<String, Vec<OffsetDateTime>>,
    com_freio: &HashMap<String, Vec<OffsetDateTime>>,
    off: UtcOffset,
    semana: usize,
) -> Vec<Exagero> {
    let mut l: Vec<Exagero> = solto
        .iter()
        .filter_map(|(quem, t)| {
            let mut t = t.clone();
            t.sort_unstable();
            let (mut ini, mut melhor) = (0, (0, 0));
            for fim in 0..t.len() {
                while t[fim] - t[ini] >= SEMANA {
                    ini += 1;
                }
                if fim + 1 - ini > melhor.1 - melhor.0 {
                    melhor = (ini, fim + 1);
                }
            }
            let horas = t[melhor.0..melhor.1].to_vec();
            let (de, ate) = (*horas.first()?, *horas.last()?);
            (horas.len() > semana).then(|| Exagero {
                quem: quem.clone(),
                seriam: horas.len(),
                em_dias: (ate.to_offset(off).date() - de.to_offset(off).date()).whole_days() + 1,
                recebe: com_freio
                    .get(quem)
                    .map_or(0, |c| c.iter().filter(|x| (de..=ate).contains(*x)).count()),
                horas,
            })
        })
        .collect();
    l.sort_by(|a, b| (b.seriam, a.em_dias, &a.quem).cmp(&(a.seriam, b.em_dias, &b.quem)));
    l
}

/// Quantas num dia já não é o normal desta rotina. Até doze ninguém estranha: clínica pequena também tem dia cheio.
pub fn limite_do_normal(media: f64, pico: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (media * 3.0).max(pico * 1.5).ceil().clamp(0.0, 100_000.0) as usize;
    n.max(12)
}

#[cfg(test)]
mod testes {
    use serde_json::json;
    use time::macros::{datetime, offset};

    use super::*;
    use crate::rotinas::gatilhos::{acha, numera};

    const F: Freios = Freios { de: 480, ate: 1080, semana: 3, dia: 60 };
    const OFF: UtcOffset = offset!(-3);

    fn alvo(n: u32, quem: &str, ancora: OffsetDateTime) -> Alvo {
        Alvo {
            chave: format!("caso-{n}"),
            sobre: Uuid::nil(),
            paciente_id: None,
            nome: Some("Nair Coelho".into()),
            recebe: Some("Nair".into()),
            quem: Some(quem.into()),
            aceita: None,
            profissional: None,
            usuario_id: None,
            ancora,
            nasceu: ancora - Duration::days(20),
            parou_em: None,
            parou_por: None,
            prazo: ancora,
            so_passo: None,
            fim: None,
            campos: json!({}),
            hora_boa: None,
            pediram: vec![],
        }
    }

    fn plano(alvos: &[Alvo], f: &Freios) -> Plano {
        de(acha("r_confirma").unwrap(), alvos, f, &HashSet::new())
    }

    fn de(g: &Gatilho, alvos: &[Alvo], f: &Freios, ja: &HashSet<(String, i16)>) -> Plano {
        let mut passos = g.passos.to_vec();
        numera(&mut passos, -1);
        let t = Trecho {
            de: datetime!(2026-01-01 0:00 -3),
            ate: datetime!(2027-01-01 0:00 -3),
            off: OFF,
            sai_agora: false,
        };
        planeja(Rotina { g, passos: &passos }, alvos, f, t, &Antes::default(), ja)
    }

    #[test]
    fn os_passos_caem_na_hora_da_clinica() {
        // Consulta às 10:00: véspera às 16h, 3 horas antes seria 07:00 e espera as 08:00, tarefa às 08:30.
        let p = plano(&[alvo(1, "a", datetime!(2026-12-21 13:00 UTC))], &F);
        let h: Vec<_> = p.eventos.iter().map(|e| e.quando).collect();
        assert_eq!(
            h,
            [datetime!(2026-12-20 16:00 -3), datetime!(2026-12-21 8:00 -3), datetime!(2026-12-21 8:30 -3)]
        );
    }

    #[test]
    fn para_quando_a_pessoa_confirma_ou_marcou_em_cima() {
        let mut a = alvo(1, "a", datetime!(2026-12-21 14:00 -3));
        a.parou_em = Some(datetime!(2026-12-20 17:00 -3));
        let p = plano(std::slice::from_ref(&a), &F);
        assert_eq!((p.eventos.len(), p.pararam), (1, 1), "a de véspera saiu, as outras não");
        a.parou_em = None;
        a.nasceu = datetime!(2026-12-20 18:00 -3);
        assert_eq!(plano(&[a], &F).eventos.len(), 2, "marcou depois das 16h da véspera");
    }

    #[test]
    fn a_hora_de_cada_um_muda_a_hora_e_nunca_o_dia() {
        let mut a = alvo(1, "a", datetime!(2026-12-21 14:00 -3));
        let sai = |a: &Alvo| plano(std::slice::from_ref(a), &F).eventos[0].quando;
        for (boa, sai_em) in [
            (Some(565), datetime!(2026-12-20 9:25 -3)),
            (Some(1300), datetime!(2026-12-20 17:30 -3)),
            (None, datetime!(2026-12-20 16:00 -3)),
        ] {
            a.hora_boa = boa;
            assert_eq!(sai(&a), sai_em);
        }
        // No mesmo dia da consulta, a hora boa seria tarde: vale a que a clínica escreveu.
        a.hora_boa = Some(1000);
        assert_eq!(
            hora_do(&Passo::no_dia(0, 540, Fazer::Mensagem, None), &a, &F, OFF),
            datetime!(2026-12-21 9:00 -3)
        );
    }

    #[test]
    fn o_que_devia_ter_ido_nao_vai_depois_da_consulta() {
        let g = acha("r_confirma").unwrap();
        let a = [alvo(1, "a", datetime!(2026-12-21 14:00 -3))];
        let vai = |ate| {
            let t = Trecho { de: ate - Duration::days(1), ate, off: OFF, sai_agora: true };
            planeja(Rotina { g, passos: g.passos }, &a, &F, t, &Antes::default(), &HashSet::new())
                .eventos
                .len()
        };
        assert_eq!(vai(datetime!(2026-12-21 13:59 -3)), 3);
        assert_eq!(vai(datetime!(2026-12-21 14:00 -3)), 0);
    }

    #[test]
    fn dois_passos_devendo_viram_uma_mensagem_so() {
        let g = acha("r_confirma").unwrap();
        let a = [alvo(1, "a", datetime!(2026-12-21 14:00 -3)), alvo(2, "b", datetime!(2026-12-21 14:00 -3))];
        let ate = datetime!(2026-12-21 12:00 -3);
        let t = Trecho { de: ate - Duration::days(1), ate, off: OFF, sai_agora: true };
        let l =
            planeja(Rotina { g, passos: g.passos }, &a, &F, t, &Antes::default(), &HashSet::new()).eventos;
        let vai = |caso, passo| l.iter().find(|e| e.alvo == caso && e.passo == passo).unwrap().que.clone();
        for caso in 0..2 {
            assert!(matches!(vai(caso, 0), Que::Segura(t) if t.contains("seguinte")));
            assert_eq!(vai(caso, 1), Que::Vai);
        }
    }

    #[test]
    fn noite_e_silencio() {
        // Consulta às 21:30: três horas antes é 18:30, e o horário fecha às 18h. Já não dá tempo.
        let p = plano(&[alvo(1, "a", datetime!(2026-12-21 21:30 -3))], &F);
        assert_eq!(p.eventos.len(), 2, "a segunda mensagem cairia no dia seguinte, depois da consulta");
        assert!(p.eventos.iter().all(|e| e.quando < datetime!(2026-12-21 21:30 -3)));
    }

    #[test]
    fn a_semana_soma_a_pessoa_e_nao_a_ficha() {
        let l: Vec<Alvo> = (0..4)
            .map(|n| alvo(n, "tutor", datetime!(2026-12-21 14:00 -3) + Duration::days(n.into())))
            .collect();
        let p = plano(&l, &F);
        let foi = p.eventos.iter().filter(|e| e.que == Que::Vai && e.passo < 2).count();
        assert_eq!(foi, 3, "oito mensagens em quatro fichas do mesmo telefone");
        assert!(p.eventos.iter().any(|e| matches!(&e.que, Que::Segura(t) if t.contains("sete dias"))));
        assert_eq!(p.eventos.iter().filter(|e| e.passo == 2).count(), 4, "tarefa da equipe não é freada");

        let conta = |p: &Plano| {
            let mut m: HashMap<String, Vec<OffsetDateTime>> = HashMap::new();
            for e in p.eventos.iter().filter(|e| e.que == Que::Vai && e.passo < 2) {
                m.entry("tutor".into()).or_default().push(e.quando);
            }
            m
        };
        let x = exageros(&conta(&plano(&l, &F.solto())), &conta(&p), OFF, 3);
        assert_eq!((x[0].seriam, x[0].em_dias, x[0].recebe), (8, 5, 3));
    }

    #[test]
    fn sem_telefone_sem_permissao_e_teto() {
        let quando = datetime!(2026-12-21 14:00 -3);
        let mut sem = alvo(1, "a", quando);
        sem.quem = None;
        let mut nao = alvo(2, "b", quando);
        nao.aceita = Some(false);
        let p = plano(&[sem, nao], &F);
        assert!(p.eventos.iter().filter(|e| e.passo < 2).all(|e| matches!(e.que, Que::Segura(_))));

        let l: Vec<Alvo> = (0..5).map(|n| alvo(n, &n.to_string(), quando)).collect();
        let p = plano(&l, &Freios { dia: 2, ..F });
        assert_eq!(
            p.eventos.iter().filter(|e| e.que == Que::Espera).count(),
            6,
            "duas por dia, em dois dias"
        );

        let g = acha("r_aniversario").unwrap();
        let mut a = alvo(1, "a", datetime!(2026-12-21 0:00 -3));
        a.prazo = datetime!(2026-12-22 0:00 -3);
        for (aceita, vai) in [(None, false), (Some(false), false), (Some(true), true)] {
            a.aceita = aceita;
            let p = de(g, std::slice::from_ref(&a), &F, &HashSet::new());
            assert_eq!(p.eventos[0].que == Que::Vai, vai, "{aceita:?}");
        }
    }

    #[test]
    fn o_que_ja_foi_nao_vai_de_novo() {
        let g = acha("r_confirma").unwrap();
        let a = [alvo(1, "a", datetime!(2026-12-21 14:00 -3))];
        let ja = HashSet::from([("caso-1".to_owned(), 0_i16)]);
        let p = de(g, &a, &F, &ja);
        assert_eq!(p.eventos.iter().map(|e| e.passo).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn de_noite_a_mensagem_espera_e_a_tarefa_nao() {
        let g = acha("r_confirma").unwrap();
        let a = [alvo(1, "a", datetime!(2026-12-21 23:50 -3))];
        let p = |ate| {
            let t = Trecho { de: datetime!(2026-12-20 0:00 -3), ate, off: OFF, sai_agora: true };
            planeja(Rotina { g, passos: g.passos }, &a, &F, t, &Antes::default(), &HashSet::new()).eventos
        };
        let noite = p(datetime!(2026-12-21 22:30 -3));
        assert_eq!(noite.iter().map(|e| e.passo).collect::<Vec<_>>(), [2]);
        assert_eq!(noite[0].quando, datetime!(2026-12-21 22:30 -3));
        assert_eq!(p(datetime!(2026-12-21 9:00 -3)).len(), 1, "a da véspera ainda vale de manhã");
    }

    #[test]
    fn fora_do_normal() {
        assert_eq!(limite_do_normal(12.0, 20.0), 36);
        assert!(300 > limite_do_normal(12.0, 20.0));
        assert_eq!(limite_do_normal(0.0, 0.0), 12, "clínica pequena");
        assert_eq!(limite_do_normal(2.0, 40.0), 60, "já teve dia assim");
    }
}
