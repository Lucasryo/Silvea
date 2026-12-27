//! Onde a agenda vaza: dia da semana por hora, quanto do tempo aberto ficou vazio, virou falta, foi desmarcado em
//! cima da hora ou começou atrasado. Só o que já aconteceu. Em reais, só para quem vê dinheiro.

use std::collections::HashMap;

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, erro::Busca, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::Duration;
use uuid::Uuid;

use crate::tipos::Dia;

const DIA: usize = 1440;
/// Menos que isto é o vaivém normal de uma sala.
const ATRASO_MIN: i32 = 10;

#[derive(Deserialize)]
pub struct Periodo {
    de: Dia,
    ate: Dia,
    profissional_id: Option<Uuid>,
}

#[derive(FromRow)]
struct Aberto {
    profissional_id: Uuid,
    dia: Dia,
    de_min: i32,
    ate_min: i32,
}

#[derive(FromRow)]
struct Marcado {
    profissional_id: Uuid,
    dia: Dia,
    de_min: i32,
    ate_min: i32,
    /// `veio`, `faltou` ou `desmarcou`.
    como: String,
    atraso: Option<i32>,
    preco: Option<i64>,
}

/// O que se guarda de cada pessoa em cada dia.
type PorDia<T> = HashMap<(Uuid, Dia), T>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Minuto {
    Fora,
    Vazio,
    Desmarcou,
    Falta,
    Usado,
}

#[derive(Default, Clone, Copy, Serialize)]
struct Conta {
    aberto_min: i64,
    usado_min: i64,
    vazio_min: i64,
    falta_min: i64,
    desmarcou_min: i64,
    faltas: i64,
    desmarcados: i64,
    vieram: i64,
    atrasados: i64,
    atraso_min: i64,
}

#[derive(Default, Clone, Copy)]
struct Dinheiro {
    falta: i64,
    desmarcou: i64,
}

fn faixa(de: i32, ate: i32) -> std::ops::Range<usize> {
    let p = |m: i32| usize::try_from(m.clamp(0, 1440)).unwrap_or(0);
    p(de)..p(ate).max(p(de))
}

/// Pinta os minutos de um dia de uma pessoa. O tempo que alguém usou vale mais que a falta e que o vazio: quem
/// preencheu o lugar de outro tapou o buraco.
fn pinta(abertos: &[(i32, i32)], fechados: &[(i32, i32)], marcados: &[(i32, i32, Minuto)]) -> Vec<Minuto> {
    let mut v = vec![Minuto::Fora; DIA];
    for (de, ate) in abertos {
        v[faixa(*de, *ate)].fill(Minuto::Vazio);
    }
    for (de, ate) in fechados {
        v[faixa(*de, *ate)].fill(Minuto::Fora);
    }
    for quer in [Minuto::Desmarcou, Minuto::Falta, Minuto::Usado] {
        for (de, ate, _) in marcados.iter().filter(|m| m.2 == quer) {
            for m in &mut v[faixa(*de, *ate)] {
                // Atendimento fora do expediente conta como tempo usado, mas não abre a agenda.
                if *m != Minuto::Fora {
                    *m = quer;
                }
            }
        }
    }
    v
}

pub async fn mapa(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Periodo>) -> Resposta<Json<Value>> {
    if s.exige(Permissao::VerIndicadores).is_err() {
        s.exige(Permissao::EditarAgenda)?;
    }
    if q.ate.0 < q.de.0 || (q.ate.0 - q.de.0) > Duration::days(92) {
        return Err(Erro::invalido("periodo_longo", "Escolha até três meses."));
    }
    let dinheiro = s.exige(Permissao::VerFinanceiro).is_ok();
    let mut tx = app.tx(&s).await?;
    // Hoje ainda não acabou: entra só o que já passou por inteiro.
    let abertos: Vec<Aberto> = sqlx::query_as(
        "select e.profissional_id, d.d::date as dia, e.de_min::int as de_min, e.ate_min::int as ate_min \
         from generate_series($1::date, least($2::date, (now() at time zone $3)::date - 1), interval '1 day') d(d) \
         join expedientes e on e.dia = extract(dow from d.d)::int \
         join profissionais p on p.clinica_id = e.clinica_id and p.id = e.profissional_id and p.ativo \
         where ($4::uuid is null or e.profissional_id = $4) \
           and not exists (select 1 from feriados f where f.dia = d.d::date) limit 50000",
    )
    .bind(q.de)
    .bind(q.ate)
    .bind(&s.clinica.fuso)
    .bind(q.profissional_id)
    .fetch_all(&mut *tx)
    .await?;
    let fechados: Vec<Aberto> = sqlx::query_as(
        "select p.id as profissional_id, d.d::date as dia, \
                greatest(0, extract(epoch from (b.inicio at time zone $3) - d.d::timestamp) / 60)::int as de_min, \
                least(1440, extract(epoch from (b.fim at time zone $3) - d.d::timestamp) / 60)::int as ate_min \
         from bloqueios b join profissionais p on p.clinica_id = b.clinica_id and p.ativo \
              and (b.profissional_id = p.id or (b.profissional_id is null and (b.sala_id is null or b.sala_id = p.sala_id))) \
         cross join lateral generate_series((b.inicio at time zone $3)::date, (b.fim at time zone $3)::date, interval '1 day') d(d) \
         where b.fim > $1::date::timestamp at time zone $3 and b.inicio < ($2::date + 1)::timestamp at time zone $3 \
           and ($4::uuid is null or p.id = $4) limit 50000",
    )
    .bind(q.de)
    .bind(q.ate)
    .bind(&s.clinica.fuso)
    .bind(q.profissional_id)
    .fetch_all(&mut *tx)
    .await?;
    let marcados: Vec<Marcado> = sqlx::query_as(
        "select c.profissional_id, (c.inicio at time zone $3)::date as dia, \
                extract(epoch from (c.inicio at time zone $3)::time)::int / 60 as de_min, \
                extract(epoch from (c.inicio at time zone $3)::time)::int / 60 + (extract(epoch from c.fim - c.inicio) / 60)::int as ate_min, \
                case c.situacao when 'faltou' then 'faltou' when 'cancelado' then 'desmarcou' else 'veio' end as como, \
                case when c.comecou_em is not null and c.situacao in ('atendimento','finalizado') \
                     then (extract(epoch from c.comecou_em - greatest(c.inicio, coalesce(c.chegou_em, c.inicio))) / 60)::int end as atraso, \
                case when $5 then coalesce(pt.preco, t.preco) end as preco \
         from compromissos c join tipos_atendimento t on t.clinica_id = c.clinica_id and t.id = c.tipo_id \
         left join profissional_tipos pt on pt.clinica_id = c.clinica_id and pt.profissional_id = c.profissional_id and pt.tipo_id = c.tipo_id \
         where c.inicio >= $1::date::timestamp at time zone $3 \
           and c.inicio < least($2::date + 1, (now() at time zone $3)::date)::timestamp at time zone $3 \
           and ($4::uuid is null or c.profissional_id = $4) \
           and (c.situacao <> 'cancelado' or not c.pelo_atendimento and c.cancelado_em > c.inicio - interval '1 day') limit 50000",
    )
    .bind(q.de)
    .bind(q.ate)
    .bind(&s.clinica.fuso)
    .bind(q.profissional_id)
    .bind(dinheiro)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut dias: PorDia<[Vec<(i32, i32)>; 2]> = HashMap::new();
    for a in abertos {
        dias.entry((a.profissional_id, a.dia)).or_default()[0].push((a.de_min, a.ate_min));
    }
    for f in fechados {
        // Fechar um dia em que a pessoa nem atende não muda nada.
        if let Some(d) = dias.get_mut(&(f.profissional_id, f.dia)) {
            d[1].push((f.de_min, f.ate_min));
        }
    }
    let mut por_dia: PorDia<Vec<(i32, i32, Minuto)>> = HashMap::new();
    let mut contas = vec![[(Conta::default(), Dinheiro::default()); 24]; 7];
    let (mut entrou, mut usado) = (0_i64, 0_i64);
    for m in &marcados {
        let minuto = match m.como.as_str() {
            "faltou" => Minuto::Falta,
            "desmarcou" => Minuto::Desmarcou,
            _ => Minuto::Usado,
        };
        por_dia.entry((m.profissional_id, m.dia)).or_default().push((m.de_min, m.ate_min, minuto));
        let hora = faixa(m.de_min, m.de_min).start / 60;
        let (c, v) = &mut contas[usize::from(m.dia.0.weekday().number_days_from_sunday())][hora.min(23)];
        let preco = m.preco.unwrap_or(0);
        match minuto {
            Minuto::Falta => {
                c.faltas += 1;
                v.falta += preco;
            }
            Minuto::Desmarcou => {
                c.desmarcados += 1;
                v.desmarcou += preco;
            }
            _ => {
                c.vieram += 1;
                entrou += preco;
                usado += i64::from(m.ate_min - m.de_min);
                if let Some(a) = m.atraso.filter(|a| *a >= ATRASO_MIN) {
                    c.atrasados += 1;
                    c.atraso_min += i64::from(a);
                }
            }
        }
    }
    for ((prof, dia), [abre, fecha]) in &dias {
        let marcados = por_dia.get(&(*prof, *dia)).map(Vec::as_slice).unwrap_or_default();
        let linha = &mut contas[usize::from(dia.0.weekday().number_days_from_sunday())];
        for (i, m) in pinta(abre, fecha, marcados).into_iter().enumerate() {
            let c = &mut linha[i / 60].0;
            match m {
                Minuto::Fora => continue,
                Minuto::Vazio => c.vazio_min += 1,
                Minuto::Desmarcou => c.desmarcou_min += 1,
                Minuto::Falta => c.falta_min += 1,
                Minuto::Usado => c.usado_min += 1,
            }
            c.aberto_min += 1;
        }
    }
    // O vazio vale o que a hora atendida rendeu no mesmo período, por minuto.
    let por_hora = (dinheiro && usado > 0).then(|| entrou * 60 / usado).filter(|v| *v > 0);
    let celulas: Vec<Value> = contas
        .iter()
        .enumerate()
        .flat_map(|(d, l)| l.iter().enumerate().map(move |(h, x)| (d, h, x)))
        .filter(|(.., (c, _))| c.aberto_min > 0 || c.faltas + c.desmarcados + c.vieram > 0)
        .map(|(d, h, (c, v))| {
            let mut j = json!({ "dia": d, "hora": h, "conta": c });
            if let Some(p) = por_hora {
                j["valor"] =
                    json!({ "falta": v.falta, "desmarcou": v.desmarcou, "vazio": c.vazio_min * p / 60 });
            }
            j
        })
        .collect();
    let quantos = dias.keys().map(|(_, d)| d.0).collect::<std::collections::HashSet<_>>().len();
    Ok(Json(json!({
        "de": q.de, "ate": q.ate, "dias": quantos, "hora_vale": por_hora, "celulas": celulas,
    })))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn quantos(v: &[Minuto], quer: Minuto) -> usize {
        v.iter().filter(|m| **m == quer).count()
    }

    #[test]
    fn quem_preencheu_o_lugar_tapa_o_buraco() {
        // Das 8h às 10h, fechado das 8h às 8h30. Falta às 9h e outra pessoa entrou às 9h15.
        let v = pinta(
            &[(480, 600)],
            &[(480, 510)],
            &[(540, 570, Minuto::Falta), (555, 585, Minuto::Usado), (570, 590, Minuto::Desmarcou)],
        );
        assert_eq!(quantos(&v, Minuto::Falta), 15);
        assert_eq!(quantos(&v, Minuto::Usado), 30);
        assert_eq!(quantos(&v, Minuto::Desmarcou), 5);
        assert_eq!(quantos(&v, Minuto::Vazio), 40);
        assert_eq!(quantos(&v, Minuto::Fora), DIA - 90);
    }

    #[test]
    fn fora_do_expediente_nao_vira_agenda_aberta() {
        let v = pinta(&[(480, 540)], &[], &[(540, 600, Minuto::Usado), (0, 2000, Minuto::Falta)]);
        assert_eq!((quantos(&v, Minuto::Falta), quantos(&v, Minuto::Usado)), (60, 0));
    }
}
