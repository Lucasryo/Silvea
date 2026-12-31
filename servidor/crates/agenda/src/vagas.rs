//! Horários livres. O banco traduz o expediente para instantes no fuso da clínica, porque é ele quem conhece
//! as regras de horário de verão. Daqui para a frente é conta de intervalos, pura e testada.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, banco::Tx, erro::Busca, sessao::Quem};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::{
    compromissos::confere_duracao,
    tipos::{Dia, Hora, Lista},
};

const MAXIMO: usize = 60;
/// Vaga começa em minuto redondo, contado da abertura: depois de um encaixe que acabou às 10:14 vem 10:15.
const GRADE: Duration = Duration::minutes(5);

/// Um turno de um profissional num dia, já em instantes.
#[derive(Debug, Clone)]
pub struct Turno {
    profissional_id: Uuid,
    sala_id: Option<Uuid>,
    duracao_min: i32,
    de: OffsetDateTime,
    ate: OffsetDateTime,
    /// A hora exata que alguém pediu neste dia. Sem ela, as vagas seguem uma atrás da outra.
    quer: Option<OffsetDateTime>,
}

/// Compromisso ou bloqueio. Sem pessoa e sem sala, fecha a clínica.
#[derive(Debug, Clone)]
pub struct Ocupado {
    profissional_id: Option<Uuid>,
    sala_id: Option<Uuid>,
    inicio: OffsetDateTime,
    fim: OffsetDateTime,
}

impl Ocupado {
    fn toca(&self, t: &Turno) -> bool {
        self.profissional_id == Some(t.profissional_id)
            || (self.sala_id.is_some() && self.sala_id == t.sala_id)
            || (self.profissional_id.is_none() && self.sala_id.is_none())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Vaga {
    pub profissional_id: Uuid,
    pub sala_id: Option<Uuid>,
    pub inicio: Hora,
    pub fim: Hora,
}

fn redondo(t: OffsetDateTime, abre: OffsetDateTime) -> OffsetDateTime {
    let (passou, passo) = ((t - abre).whole_seconds(), GRADE.whole_seconds());
    abre + Duration::seconds((passou + passo - 1).div_euclid(passo) * passo)
}

/// `turnos` em ordem de abertura, `ocupados` em ordem de início. Devolve as primeiras `maximo` vagas.
pub fn livres(agora: OffsetDateTime, turnos: &[Turno], ocupados: &[Ocupado], maximo: usize) -> Vec<Vaga> {
    let mut vagas: Vec<Vaga> = Vec::new();
    let mut ocupados = ocupados;
    for t in turnos {
        // Quem acabou antes deste turno não atrapalha nenhum dos próximos: dois meses cheios não se releem inteiros
        // a cada turno.
        while let Some((o, resto)) = ocupados.split_first()
            && o.fim <= t.de
        {
            ocupados = resto;
        }
        // Já há vagas que bastam, e daqui para a frente todas começam depois delas.
        if vagas.len() >= maximo && vagas.iter().all(|v| v.inicio.0 <= t.de) {
            break;
        }
        let dura = Duration::minutes(t.duracao_min.max(5).into());
        // "Às 10h": a hora cabe ou não cabe, mesmo fora do passo das vagas em fila.
        if let Some(quer) = t.quer {
            let fim = quer + dura;
            let cabe = quer >= t.de.max(agora)
                && fim <= t.ate
                && !ocupados.iter().any(|o| o.inicio < fim && o.fim > quer && o.toca(t));
            if cabe {
                vagas.push(Vaga {
                    profissional_id: t.profissional_id,
                    sala_id: t.sala_id,
                    inicio: Hora(quer),
                    fim: Hora(fim),
                });
            }
            continue;
        }
        let mut inicio = redondo(t.de.max(agora), t.de);
        let mut no_turno =
            ocupados.iter().take_while(|o| o.inicio < t.ate).filter(|o| o.fim > t.de && o.toca(t)).peekable();
        while inicio + dura <= t.ate {
            // Em ordem de início: quem já acabou não volta a atrapalhar, e o primeiro que sobra decide.
            while no_turno.next_if(|o| o.fim <= inicio).is_some() {}
            match no_turno.peek() {
                Some(o) if o.inicio < inicio + dura => inicio = redondo(o.fim, t.de),
                _ => {
                    vagas.push(Vaga {
                        profissional_id: t.profissional_id,
                        sala_id: t.sala_id,
                        inicio: Hora(inicio),
                        fim: Hora(inicio + dura),
                    });
                    inicio += dura;
                }
            }
        }
    }
    vagas.sort_by_key(|v| (v.inicio, v.profissional_id));
    vagas.dedup();
    vagas.truncate(maximo);
    vagas
}

/// O que procurar. Serve à recepção, ao link do paciente, à série e ao desfazer.
#[derive(Debug, Clone, Copy)]
pub struct Procura {
    pub profissional_id: Option<Uuid>,
    pub tipo_id: Uuid,
    pub de: Dia,
    pub dias: i32,
    /// Outra duração que não a do tipo.
    pub duracao_min: Option<i32>,
    /// Só o que o paciente pode marcar sozinho.
    pub online: bool,
    /// Só esta hora do dia, em minutos: a que alguém pediu.
    pub minuto: Option<i32>,
    /// O horário que está mudando de lugar não ocupa o próprio lugar.
    pub menos: Option<Uuid>,
    pub maximo: usize,
}

/// Um pedaço do calendário e o que se quer marcar nele.
#[derive(Debug, Clone, Copy)]
pub struct Janela {
    pub de: Dia,
    pub tipo_id: Uuid,
    pub duracao_min: Option<i32>,
}

/// Turno, com o número da janela dele, ou o que ocupa, sem número.
#[derive(FromRow)]
struct Linha {
    janela: Option<i64>,
    profissional_id: Option<Uuid>,
    sala_id: Option<Uuid>,
    de: OffsetDateTime,
    ate: OffsetDateTime,
    duracao_min: Option<i32>,
    quer: Option<OffsetDateTime>,
}

/// Expediente de cada pessoa, dentro do horário da clínica, menos o que já está ocupado ou bloqueado. Feriado
/// é um bloqueio como outro. Clínica que ainda não disse o horário dela não limita ninguém.
///
/// # Errors
/// Quando o banco não responde.
pub async fn procura(tx: &mut Tx, fuso: &str, p: Procura, agora: OffsetDateTime) -> Resposta<Vec<Vaga>> {
    let uma = Janela { de: p.de, tipo_id: p.tipo_id, duracao_min: p.duracao_min };
    Ok(procura_em(tx, fuso, p, &[uma], agora).await?.concat())
}

/// O mesmo em vários pedaços do calendário, numa ida só ao banco. O dia, o serviço e a duração são os de cada
/// janela, e o resto é o de `p`. Dia que está em duas janelas se lê uma vez.
///
/// # Errors
/// Quando o banco não responde.
pub async fn procura_em(
    tx: &mut Tx,
    fuso: &str,
    p: Procura,
    janelas: &[Janela],
    agora: OffsetDateTime,
) -> Resposta<Vec<Vec<Vaga>>> {
    if janelas.iter().any(|j| !(2000..2200).contains(&j.de.0.year())) {
        return Err(Erro::invalido("periodo_invalido", "Confira a data."));
    }
    // A conta das 12 horas é coluna de `j`: escrita no filtro, a segurança por linha não deixa usar o índice.
    let linhas: Vec<Linha> = sqlx::query_as(
        "with t as materialized ( \
            select q.janela, x.dia, d.id as profissional_id, d.sala_id, \
                coalesce(q.duracao_min, pt.duracao_min, t.duracao_min)::int as duracao_min, \
                (x.dia + make_interval(mins => greatest(e.de_min, coalesce(h.de_min, 0)))) at time zone $5 as de, \
                (x.dia + make_interval(mins => least(e.ate_min, coalesce(h.ate_min, 1440)))) at time zone $5 as ate, \
                (x.dia + make_interval(mins => $8)) at time zone $5 as quer \
            from unnest($1::date[], $3::uuid[], $6::int[]) with ordinality q(de, tipo_id, duracao_min, janela) \
            cross join lateral generate_series(q.de::timestamp, q.de::timestamp + make_interval(days => $2 - 1), '1 day') x(dia) \
            join expedientes e on e.dia = extract(dow from x.dia)::int \
            join profissionais d on d.id = e.profissional_id and d.ativo \
            join profissional_tipos pt on pt.profissional_id = d.id and pt.tipo_id = q.tipo_id \
            join tipos_atendimento t on t.id = pt.tipo_id and t.ativo and (t.online or not $7) \
            left join horarios_clinica h on h.dia = e.dia \
            where ($4::uuid is null or d.id = $4) and e.ate_min > coalesce(h.de_min, 0) \
              and e.de_min < coalesce(h.ate_min, 1440) \
              and (h.dia is not null or not exists (select 1 from horarios_clinica))), \
         j as (select min(de) as abre, min(de) - interval '12 hours' as antes, max(ate) as fecha from t group by dia) \
         select janela, profissional_id, sala_id, de, ate, duracao_min, quer from t \
         union all \
         select null, o.profissional_id, o.sala_id, o.inicio, o.fim, null, null from j cross join lateral ( \
            select c.profissional_id, c.sala_id, c.inicio, c.fim from compromissos c \
            where c.inicio > j.antes and c.inicio < j.fecha and c.fim > j.abre \
              and c.situacao not in ('cancelado','faltou') and ($9::uuid is null or c.id <> $9) \
            union all \
            select b.profissional_id, b.sala_id, b.inicio, b.fim from bloqueios b \
            where b.fim > j.abre and b.inicio < j.fecha) o \
         order by de",
    )
    .bind(janelas.iter().map(|j| j.de).collect::<Vec<_>>())
    .bind(p.dias)
    .bind(janelas.iter().map(|j| j.tipo_id).collect::<Vec<_>>())
    .bind(p.profissional_id)
    .bind(fuso)
    .bind(janelas.iter().map(|j| j.duracao_min).collect::<Vec<_>>())
    .bind(p.online)
    .bind(p.minuto)
    .bind(p.menos)
    .fetch_all(&mut **tx)
    .await?;
    let (mut turnos, mut ocupados) = (vec![vec![]; janelas.len()], vec![]);
    for l in linhas {
        let lugar = l.janela.and_then(|n| turnos.get_mut(usize::try_from(n - 1).ok()?));
        if let (Some(lugar), Some(profissional_id), Some(duracao_min)) =
            (lugar, l.profissional_id, l.duracao_min)
        {
            let (sala_id, de, ate, quer) = (l.sala_id, l.de, l.ate, l.quer);
            lugar.push(Turno { profissional_id, sala_id, duracao_min, de, ate, quer });
        } else {
            let (profissional_id, sala_id) = (l.profissional_id, l.sala_id);
            ocupados.push(Ocupado { profissional_id, sala_id, inicio: l.de, fim: l.ate });
        }
    }
    Ok(turnos.iter().map(|t| livres(agora, t, &ocupados, p.maximo)).collect())
}

#[derive(Deserialize)]
pub struct Pedido {
    profissional_id: Option<Uuid>,
    tipo_id: Uuid,
    de: Dia,
    dias: Option<i32>,
    duracao_min: Option<i32>,
    minuto: Option<i32>,
    menos: Option<Uuid>,
}

pub async fn vagas(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Pedido>,
) -> Resposta<Json<Lista<Vaga>>> {
    s.exige(Permissao::VerAgenda)?;
    let dias = q.dias.unwrap_or(7);
    if !(1..=42).contains(&dias) {
        return Err(Erro::invalido("periodo_invalido", "Procure em até 42 dias."));
    }
    confere_duracao(q.duracao_min)?;
    if q.minuto.is_some_and(|m| !(0..1440).contains(&m)) {
        return Err(Erro::invalido("periodo_invalido", "Confira a hora."));
    }
    let p = Procura {
        profissional_id: q.profissional_id,
        tipo_id: q.tipo_id,
        de: q.de,
        dias,
        duracao_min: q.duracao_min,
        online: false,
        minuto: q.minuto,
        menos: q.menos,
        maximo: MAXIMO,
    };
    let mut tx = app.tx(&s).await?;
    let itens = procura(&mut tx, &s.clinica.fuso, p, OffsetDateTime::now_utc()).await?;
    tx.commit().await?;
    Ok(Json(Lista { itens, cursor: None }))
}

#[cfg(test)]
mod testes {
    use time::macros::datetime;

    use super::*;

    const EU: Uuid = Uuid::from_u128(1);
    const SALA: Uuid = Uuid::from_u128(2);
    const ANTES: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);

    fn turno(de: OffsetDateTime, ate: OffsetDateTime, duracao_min: i32) -> Turno {
        Turno { profissional_id: EU, sala_id: Some(SALA), duracao_min, de, ate, quer: None }
    }
    fn ocupa(p: Option<Uuid>, s: Option<Uuid>, inicio: OffsetDateTime, fim: OffsetDateTime) -> Ocupado {
        Ocupado { profissional_id: p, sala_id: s, inicio, fim }
    }
    fn horas(v: &[Vaga]) -> Vec<(u8, u8)> {
        v.iter().map(|v| (v.inicio.0.hour(), v.inicio.0.minute())).collect()
    }

    #[test]
    fn pula_o_ocupado_e_recomeca_em_minuto_redondo() {
        let t = turno(datetime!(2026-12-21 08:00 -3), datetime!(2026-12-21 12:00 -3), 45);
        let o = [
            ocupa(Some(EU), None, datetime!(2026-12-21 09:45 -3), datetime!(2026-12-21 10:14 -3)),
            ocupa(
                Some(Uuid::from_u128(9)),
                None,
                datetime!(2026-12-21 08:00 -3),
                datetime!(2026-12-21 12:00 -3),
            ),
        ];
        assert_eq!(horas(&livres(ANTES, &[t], &o, 60)), [(8, 0), (8, 45), (10, 15), (11, 0)]);
    }

    /// "Marca às 10h", com as vagas em fila caindo às 9h30 e às 10h15.
    #[test]
    fn a_hora_pedida_vale_fora_da_fila() {
        let em = |quer, o: &[Ocupado]| {
            let t = turno(datetime!(2026-12-21 08:00 -3), datetime!(2026-12-21 12:00 -3), 45);
            horas(&livres(ANTES, &[Turno { quer: Some(quer), ..t }], o, 60))
        };
        let dez = datetime!(2026-12-21 10:00 -3);
        let cheio = [ocupa(Some(EU), None, datetime!(2026-12-21 10:30 -3), datetime!(2026-12-21 11:00 -3))];
        assert_eq!(em(dez, &[]), [(10, 0)]);
        assert!(em(dez, &cheio).is_empty());
        assert!(em(datetime!(2026-12-21 11:30 -3), &[]).is_empty(), "passa do fim do turno");
        assert!(em(datetime!(2026-12-21 07:30 -3), &[]).is_empty(), "antes de abrir");
    }

    #[test]
    fn sala_de_outro_e_clinica_fechada_tambem_ocupam() {
        let t = turno(datetime!(2026-12-21 08:00 -3), datetime!(2026-12-21 12:00 -3), 60);
        let o = [
            ocupa(
                Some(Uuid::from_u128(9)),
                Some(SALA),
                datetime!(2026-12-21 08:00 -3),
                datetime!(2026-12-21 09:00 -3),
            ),
            ocupa(None, None, datetime!(2026-12-21 10:00 -3), datetime!(2026-12-21 11:00 -3)),
        ];
        assert_eq!(horas(&livres(ANTES, &[t], &o, 60)), [(9, 0), (11, 0)]);
    }

    #[test]
    fn um_longo_por_cima_de_um_curto_nao_solta_vaga_no_meio() {
        let t = turno(datetime!(2026-12-21 08:00 -3), datetime!(2026-12-21 12:00 -3), 30);
        let o = [
            ocupa(Some(EU), None, datetime!(2026-12-21 08:00 -3), datetime!(2026-12-21 11:30 -3)),
            ocupa(Some(EU), None, datetime!(2026-12-21 08:30 -3), datetime!(2026-12-21 09:00 -3)),
        ];
        assert_eq!(horas(&livres(ANTES, &[t], &o, 60)), [(11, 30)]);
    }

    /// O que atravessa vários turnos continua valendo em cada um, com outro mais curto já acabado no meio.
    #[test]
    fn um_bloqueio_de_dias_vale_em_todos_os_turnos() {
        let dia = |d: i64| {
            let de = datetime!(2026-12-21 08:00 -3) + Duration::days(d);
            turno(de, de + Duration::hours(1), 60)
        };
        let o = [
            ocupa(Some(EU), None, datetime!(2026-12-21 08:00 -3), datetime!(2026-12-21 09:00 -3)),
            ocupa(None, None, datetime!(2026-12-22 00:00 -3), datetime!(2026-12-24 00:00 -3)),
            ocupa(Some(EU), None, datetime!(2026-12-22 08:00 -3), datetime!(2026-12-22 08:30 -3)),
            ocupa(Some(EU), None, datetime!(2026-12-25 08:30 -3), datetime!(2026-12-25 09:00 -3)),
        ];
        let v = livres(ANTES, &[0, 1, 2, 3, 4, 5].map(dia), &o, 60);
        assert_eq!(v.iter().map(|v| v.inicio.0.day()).collect::<Vec<_>>(), [24, 26]);
    }

    #[test]
    fn nao_oferece_o_que_ja_passou() {
        let t = turno(datetime!(2026-12-21 08:00 -3), datetime!(2026-12-21 12:00 -3), 60);
        let agora = datetime!(2026-12-21 10:21 -3);
        assert_eq!(horas(&livres(agora, &[t], &[], 60)), [(10, 25)]);
    }

    /// Nova York, 8/3/2026: às 2h o relógio pula para 3h. O turno de 0h às 6h tem 5 horas de verdade.
    /// 1/11/2026: a 1h acontece duas vezes, e são 7 horas.
    #[test]
    fn dia_que_muda_o_relogio_tem_o_tanto_de_vagas_que_cabe() {
        let curto = turno(datetime!(2026-03-08 00:00 -5), datetime!(2026-03-08 06:00 -4), 60);
        let v = livres(ANTES, &[curto], &[], 60);
        assert_eq!(v.len(), 5);
        assert!(v.windows(2).all(|p| p[0].fim == p[1].inicio));
        let longo = turno(datetime!(2026-11-01 00:00 -4), datetime!(2026-11-01 06:00 -5), 60);
        assert_eq!(livres(ANTES, &[longo], &[], 60).len(), 7);
    }

    #[test]
    fn turno_que_acaba_a_meia_noite_nao_passa_dela() {
        let t = turno(datetime!(2026-12-21 22:00 -3), datetime!(2026-12-22 00:00 -3), 50);
        let o = [ocupa(Some(EU), None, datetime!(2026-12-21 21:30 -3), datetime!(2026-12-21 22:10 -3))];
        assert_eq!(horas(&livres(ANTES, &[t], &o, 60)), [(22, 10), (23, 0)]);
    }

    #[test]
    fn para_no_maximo_e_devolve_as_primeiras() {
        let dia = |d: i64| {
            let de = datetime!(2026-12-21 08:00 -3) + Duration::days(d);
            turno(de, de + Duration::hours(4), 30)
        };
        let outra = Turno { profissional_id: Uuid::from_u128(3), ..dia(0) };
        let v = livres(ANTES, &[dia(0), outra, dia(1), dia(2)], &[], 10);
        assert_eq!(v.len(), 10);
        assert_eq!(v[9].inicio.0, datetime!(2026-12-21 10:00 -3));
    }
}
