//! A agenda e o comprovante em PDF. A folha fica no balcão, à vista de quem passa: leva nome, hora e telefone, e
//! nunca dado de saúde. A nota do horário só sai quando quem imprime pede.

use std::collections::HashMap;

use assinatura::{Casa, dados, papeis};
use axum::{extract::State, response::Response};
use nucleo::{
    App, Erro, Permissao, Resposta, auditoria,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use papel::{
    AgendaDe, AgendaDia, AgendaSemana, Assinatura, Atestado, Comprovante, DiaDaSemana, Formato, Marcado,
    Peca, Profissional, SemanaDe, TipoAtestado, idade,
};
use serde::Deserialize;
use serde_json::json;
use sqlx::FromRow;
use time::{Date, Duration, OffsetDateTime, Time, UtcOffset};
use uuid::Uuid;

use crate::{situacao::Situacao, tipos::Dia};

/// Buraco menor que isto não cabe ninguém, e só encheria a folha.
const CABE: Duration = Duration::minutes(15);

#[derive(Deserialize)]
pub struct Pedido {
    de: Dia,
    dias: Option<i64>,
    profissional_id: Option<Uuid>,
    #[serde(default)]
    notas: bool,
}

#[derive(FromRow)]
struct Medico {
    id: Uuid,
    nome: String,
    sala_id: Option<Uuid>,
    sala: Option<String>,
}

#[derive(Clone, FromRow)]
struct Horario {
    profissional_id: Uuid,
    inicio: OffsetDateTime,
    fim: OffsetDateTime,
    paciente: String,
    telefone: Option<String>,
    nascimento: Option<Date>,
    tipo: String,
    /// Só quando não é a de sempre.
    sala: Option<String>,
    situacao: Situacao,
    encaixe: bool,
    nota: Option<String>,
}

#[derive(Clone, FromRow)]
struct Bloqueio {
    profissional_id: Option<Uuid>,
    sala_id: Option<Uuid>,
    inicio: OffsetDateTime,
    fim: OffsetDateTime,
    motivo: String,
}

impl Bloqueio {
    fn toca(&self, m: &Medico) -> bool {
        match (self.profissional_id, self.sala_id) {
            (None, None) => true,
            (Some(p), _) => p == m.id,
            (None, s) => s == m.sala_id,
        }
    }
}

#[derive(FromRow)]
struct Turno {
    profissional_id: Uuid,
    dia: Date,
    de: OffsetDateTime,
    ate: OffsetDateTime,
}

/// Tudo do período, já na hora da clínica.
struct Livro {
    medicos: Vec<Medico>,
    horarios: Vec<Horario>,
    bloqueios: Vec<Bloqueio>,
    turnos: Vec<Turno>,
    feriados: HashMap<Date, String>,
    agora: OffsetDateTime,
    /// Telefone e idade são da ficha: sem ela, só o nome.
    ve_ficha: bool,
}

fn situacao(s: Situacao) -> &'static str {
    match s {
        Situacao::Marcado => "A confirmar",
        Situacao::Confirmado => "Confirmou",
        Situacao::Chegou => "Chegou",
        Situacao::Atendimento => "Em atendimento",
        Situacao::Finalizado => "Finalizado",
        Situacao::Faltou => "Faltou",
        Situacao::Cancelado => "Cancelado",
    }
}

fn sem_gente(hora: OffsetDateTime, fim: OffsetDateTime, nome: &str, detalhe: Option<String>) -> Marcado {
    Marcado {
        hora: hora.time(),
        fim: Some(fim.time()),
        nome: nome.into(),
        detalhe,
        tipo: None,
        situacao: None,
        nota: None,
        apagado: true,
    }
}

/// O que sobra do turno sem ninguém. `ocupados` em ordem de início.
fn buracos(
    de: OffsetDateTime,
    ate: OffsetDateTime,
    ocupados: &[(OffsetDateTime, OffsetDateTime)],
) -> Vec<(OffsetDateTime, OffsetDateTime)> {
    let (mut livres, mut desde) = (vec![], de);
    for &(inicio, fim) in ocupados {
        if inicio.min(ate) - desde >= CABE {
            livres.push((desde, inicio.min(ate)));
        }
        desde = desde.max(fim);
    }
    if ate - desde >= CABE {
        livres.push((desde, ate));
    }
    livres
}

impl Livro {
    fn na_folha(&self, h: &Horario) -> Marcado {
        let anos = |n: Date| match idade(n, self.agora.date()) {
            1 => "1 ano".to_owned(),
            n => format!("{n} anos"),
        };
        let detalhe: Vec<String> = [
            h.nascimento.filter(|_| self.ve_ficha).map(anos),
            h.telefone.clone().filter(|_| self.ve_ficha),
            h.sala.clone(),
            h.encaixe.then(|| "encaixe".to_owned()),
        ]
        .into_iter()
        .flatten()
        .collect();
        Marcado {
            hora: h.inicio.time(),
            fim: Some(h.fim.time()),
            nome: h.paciente.clone(),
            detalhe: Some(detalhe.join(", ")).filter(|d| !d.is_empty()),
            tipo: Some(h.tipo.clone()),
            situacao: Some(situacao(h.situacao).into()),
            nota: h.nota.clone(),
            apagado: false,
        }
    }

    /// O dia de uma pessoa: o recado de cima e a lista. `livres` põe também os buracos.
    fn dia(&self, m: &Medico, dia: Date, livres: bool) -> (Option<String>, Vec<Marcado>) {
        let fuso = self.agora.offset();
        let (abre, fecha) =
            (dia.midnight().assume_offset(fuso), (dia + Duration::DAY).midnight().assume_offset(fuso));
        let turnos: Vec<&Turno> =
            self.turnos.iter().filter(|t| t.profissional_id == m.id && t.dia == dia).collect();
        let mut recado = self.feriados.get(&dia).map(|n| format!("Feriado: {n}"));
        let (mut lista, mut ocupados) = (vec![], vec![]);
        for b in self.bloqueios.iter().filter(|b| b.toca(m) && b.inicio < fecha && b.fim > abre) {
            ocupados.push((b.inicio, b.fim));
            let inteiro = if turnos.is_empty() {
                b.inicio <= abre && b.fim >= fecha
            } else {
                turnos.iter().all(|t| b.inicio <= t.de && b.fim >= t.ate)
            };
            if inteiro {
                recado.get_or_insert_with(|| format!("Bloqueado: {}", b.motivo));
            } else {
                // Bloqueio que atravessa a meia-noite aparece até onde vai este dia.
                let fim = b.fim.min(fecha - Duration::MINUTE);
                lista.push((
                    b.inicio.max(abre),
                    sem_gente(b.inicio.max(abre), fim, "Bloqueado", Some(b.motivo.clone())),
                ));
            }
        }
        for h in self.horarios.iter().filter(|h| h.profissional_id == m.id && h.inicio.date() == dia) {
            if h.situacao != Situacao::Faltou {
                ocupados.push((h.inicio, h.fim));
            }
            lista.push((h.inicio, self.na_folha(h)));
        }
        if livres && recado.is_none() {
            ocupados.sort_unstable();
            for t in turnos {
                // Horário que já passou não está livre para ninguém.
                let de = if dia == self.agora.date() { t.de.max(em_quinze(self.agora)) } else { t.de };
                for (de, ate) in buracos(de, t.ate, &ocupados) {
                    lista.push((de, sem_gente(de, ate, "Horário livre", None)));
                }
            }
        }
        lista.sort_by_key(|l| l.0);
        (recado, lista.into_iter().map(|l| l.1).collect())
    }

    fn trabalha(&self, m: &Medico, dia: Date) -> bool {
        self.turnos.iter().any(|t| t.profissional_id == m.id && t.dia == dia)
    }
}

/// O próximo quarto de hora: ninguém marca para 10:07.
fn em_quinze(t: OffsetDateTime) -> OffsetDateTime {
    let sobra = i64::from(t.minute() % 15) * 60 + i64::from(t.second());
    let t = t - Duration::nanoseconds(i64::from(t.nanosecond()));
    if sobra == 0 { t } else { t + Duration::seconds(15 * 60 - sobra) }
}

pub async fn agenda(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Pedido>) -> Resposta<Response> {
    s.exige(Permissao::VerAgenda)?;
    let dias = q.dias.unwrap_or(1);
    if !(1..=7).contains(&dias) || !(2000..2200).contains(&q.de.0.year()) {
        return Err(Erro::invalido("periodo_invalido", "O papel leva de 1 a 7 dias."));
    }
    let ate = Dia(q.de.0 + Duration::days(dias - 1));
    let mut tx = app.tx(&s).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?;
    let fuso = casa.agora.offset();
    // Compromisso tem até 12 horas, mas a folha é de quem começa no dia.
    let horarios: Vec<Horario> = sqlx::query_as(
        "select c.profissional_id, c.inicio, c.fim, coalesce(p.nome_social, p.nome) as paciente, p.telefone, p.nascimento, \
                t.nome as tipo, case when c.sala_id is distinct from d.sala_id then l.nome end as sala, c.situacao, c.encaixe, \
                case when $5 then nullif(btrim(c.nota), '') end as nota \
         from compromissos c join pacientes p on p.id = c.paciente_id join tipos_atendimento t on t.id = c.tipo_id \
         join profissionais d on d.id = c.profissional_id left join salas l on l.id = c.sala_id \
         where c.inicio >= ($1::date::timestamp at time zone $3) and c.inicio < (($2::date + 1)::timestamp at time zone $3) \
           and c.situacao <> 'cancelado' and ($4::uuid is null or c.profissional_id = $4) order by c.inicio, c.id",
    )
    .bind(q.de)
    .bind(ate)
    .bind(&s.clinica.fuso)
    .bind(q.profissional_id)
    .bind(q.notas)
    .fetch_all(&mut *tx)
    .await?;
    let donos: Vec<Uuid> = horarios.iter().map(|h| h.profissional_id).collect();
    let medicos: Vec<Medico> = sqlx::query_as(
        "select d.id, d.nome, d.sala_id, l.nome as sala from profissionais d left join salas l on l.id = d.sala_id \
         where case when $1::uuid is null then d.ativo or d.id = any($2) else d.id = $1 end order by d.ordem, d.id",
    )
    .bind(q.profissional_id)
    .bind(donos)
    .fetch_all(&mut *tx)
    .await?;
    if medicos.is_empty() && q.profissional_id.is_some() {
        return Err(Erro::NaoEncontrado);
    }
    let bloqueios: Vec<Bloqueio> = sqlx::query_as(
        "select profissional_id, sala_id, inicio, fim, motivo from bloqueios \
         where fim > ($1::date::timestamp at time zone $3) and inicio < (($2::date + 1)::timestamp at time zone $3) \
         order by inicio, id",
    )
    .bind(q.de)
    .bind(ate)
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    // O mesmo corte de `vagas`: expediente dentro do horário da clínica, quando ela disse qual é.
    let turnos: Vec<Turno> = sqlx::query_as(
        "select e.profissional_id, x.dia::date as dia, \
                (x.dia + make_interval(mins => greatest(e.de_min, coalesce(h.de_min, 0)))) at time zone $3 as de, \
                (x.dia + make_interval(mins => least(e.ate_min, coalesce(h.ate_min, 1440)))) at time zone $3 as ate \
         from generate_series($1::date::timestamp, $2::date::timestamp, '1 day') x(dia) \
         join expedientes e on e.dia = extract(dow from x.dia)::int \
         left join horarios_clinica h on h.dia = e.dia \
         where ($4::uuid is null or e.profissional_id = $4) and e.ate_min > coalesce(h.de_min, 0) \
           and e.de_min < coalesce(h.ate_min, 1440) \
           and (h.dia is not null or not exists (select 1 from horarios_clinica)) order by de",
    )
    .bind(q.de)
    .bind(ate)
    .bind(&s.clinica.fuso)
    .bind(q.profissional_id)
    .fetch_all(&mut *tx)
    .await?;
    let feriados: Vec<(Date, String)> =
        sqlx::query_as("select dia, nome from feriados where dia between $1 and $2")
            .bind(q.de)
            .bind(ate)
            .fetch_all(&mut *tx)
            .await?;
    let d = json!({ "de": q.de, "dias": dias, "profissional_id": q.profissional_id, "notas": q.notas });
    auditoria::registra(&mut tx, &s, "imprimiu", "agenda", None, Some(d)).await?;
    tx.commit().await?;

    let aqui = |t: OffsetDateTime| t.to_offset(fuso);
    let livro = Livro {
        horarios: horarios
            .into_iter()
            .map(|h| Horario { inicio: aqui(h.inicio), fim: aqui(h.fim), ..h })
            .collect(),
        bloqueios: bloqueios
            .into_iter()
            .map(|b| Bloqueio { inicio: aqui(b.inicio), fim: aqui(b.fim), ..b })
            .collect(),
        turnos: turnos.into_iter().map(|t| Turno { de: aqui(t.de), ate: aqui(t.ate), ..t }).collect(),
        feriados: feriados.into_iter().collect(),
        medicos,
        agora: casa.agora,
        ve_ficha: s.permissoes.tem(Permissao::VerFichaPaciente),
    };
    let nome = format!("agenda-{}", q.de.0);
    let so_um = q.profissional_id.is_some();
    let (casa, peca) = if dias == 1 {
        (casa.em(Formato::A4), um_dia(&livro, q.de.0, so_um, &s.clinica.nome))
    } else {
        (casa.em(Formato::A4Deitado), semana(&livro, q.de.0, dias, so_um, &s.clinica.nome))
    };
    Ok(papeis::resposta(casa.imprime(peca).await?, &nome))
}

/// Quem não atende no período não gasta folha, a não ser que a pessoa tenha pedido só essa agenda.
fn um_dia(l: &Livro, dia: Date, so_um: bool, clinica: &str) -> Peca {
    let mut agendas: Vec<AgendaDe> = l
        .medicos
        .iter()
        .filter_map(|m| {
            let (recado, marcados) = l.dia(m, dia, true);
            (so_um || l.trabalha(m, dia) || marcados.iter().any(|x| !x.apagado)).then(|| AgendaDe {
                profissional: m.nome.clone(),
                sala: m.sala.clone(),
                recado,
                marcados,
            })
        })
        .collect();
    if agendas.is_empty() {
        let recado = l.feriados.get(&dia).map(|n| format!("Feriado: {n}"));
        agendas.push(AgendaDe { profissional: clinica.into(), sala: None, recado, marcados: vec![] });
    }
    Peca::AgendaDia(AgendaDia { dia, agendas })
}

fn semana(l: &Livro, de: Date, dias: i64, so_um: bool, clinica: &str) -> Peca {
    let datas = || (0..dias).map(move |n| de + Duration::days(n));
    let mut agendas: Vec<SemanaDe> = l
        .medicos
        .iter()
        .filter_map(|m| {
            let todos: Vec<(Date, Option<String>, Vec<Marcado>)> = datas()
                .map(|d| {
                    let (recado, marcados) = l.dia(m, d, false);
                    (d, recado, marcados)
                })
                .collect();
            let gente = todos.iter().any(|d| d.2.iter().any(|x| !x.apagado));
            let trabalha = |d: &Date| l.trabalha(m, *d);
            (so_um || gente || todos.iter().any(|d| trabalha(&d.0))).then(|| SemanaDe {
                profissional: m.nome.clone(),
                sala: m.sala.clone(),
                // Dia em que a pessoa nunca atende só estreitaria os outros.
                dias: todos
                    .into_iter()
                    .filter(|d| trabalha(&d.0) || !d.2.is_empty())
                    .map(|(dia, recado, marcados)| DiaDaSemana { dia, recado, marcados })
                    .collect(),
            })
        })
        .collect();
    let vazios =
        || datas().map(|dia| DiaDaSemana { dia, recado: None, marcados: vec![] }).collect::<Vec<_>>();
    if agendas.is_empty() {
        agendas.push(SemanaDe { profissional: clinica.into(), sala: None, dias: vec![] });
    }
    for a in agendas.iter_mut().filter(|a| a.dias.is_empty()) {
        a.dias = vazios();
    }
    Peca::AgendaSemana(AgendaSemana { agendas })
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
enum Tamanho {
    #[default]
    Folha,
    Bobina,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
enum DeQue {
    #[default]
    Agendamento,
    Comparecimento,
}

#[derive(Deserialize)]
pub struct Qual {
    #[serde(default)]
    papel: Tamanho,
    #[serde(default)]
    de: DeQue,
}

#[derive(FromRow)]
struct Marcacao {
    paciente_id: Uuid,
    inicio: OffsetDateTime,
    situacao: Situacao,
    chegou_em: Option<OffsetDateTime>,
    terminou_em: Option<OffsetDateTime>,
    tipo: String,
    profissional: String,
    sala: Option<String>,
}

pub async fn comprovante(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Qual>,
) -> Resposta<Response> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let m: Marcacao = sqlx::query_as(
        "select c.paciente_id, c.inicio, c.situacao, c.chegou_em, c.terminou_em, t.nome as tipo, d.nome as profissional, \
                l.nome as sala \
         from compromissos c join tipos_atendimento t on t.id = c.tipo_id join profissionais d on d.id = c.profissional_id \
         left join salas l on l.id = c.sala_id where c.id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if m.situacao == Situacao::Cancelado {
        return Err(Erro::conflito("horario_cancelado", "Este horário foi cancelado."));
    }
    let casa = Casa::busca(&mut tx, &app, &s).await?;
    let mut paciente = dados::paciente(&mut tx, m.paciente_id, casa.hoje()).await?.papel;
    if !s.permissoes.tem(Permissao::VerFichaPaciente) {
        // Sem a ficha, o papel identifica pelo nome, e a pessoa mostra o documento a quem pedir.
        paciente = papel::Paciente { nome: paciente.nome, ..Default::default() };
    }
    let fuso = casa.agora.offset();
    let peca = match q.de {
        DeQue::Agendamento => agendamento(&m, paciente.nome, casa.timbre.telefone.as_deref(), fuso),
        DeQue::Comparecimento => comparecimento(&m, paciente, &s.nome, fuso)?,
    };
    let de_que = if q.de == DeQue::Agendamento { "agendamento" } else { "comparecimento" };
    let d = json!({ "de": de_que });
    auditoria::registra(&mut tx, &s, "imprimiu", "compromisso", Some(id), Some(d)).await?;
    tx.commit().await?;
    let casa = if q.papel == Tamanho::Bobina { casa.em(Formato::Bobina) } else { casa };
    Ok(papeis::resposta(casa.imprime(peca).await?, de_que))
}

fn agendamento(m: &Marcacao, paciente: String, telefone: Option<&str>, fuso: UtcOffset) -> Peca {
    let quando = m.inicio.to_offset(fuso);
    Peca::Comprovante(Comprovante {
        paciente,
        dia: quando.date(),
        hora: quando.time(),
        atendimento: m.tipo.clone(),
        profissional: m.profissional.clone(),
        local: m.sala.clone(),
        preparo: vec![],
        recado: Some(match telefone {
            Some(t) => format!("Precisa remarcar? Avise pelo telefone {t}."),
            None => "Precisa remarcar? Avise a clínica.".into(),
        }),
    })
}

/// Diz que a pessoa esteve aqui, e só. Quem recebe o papel não precisa saber qual foi o atendimento.
fn comparecimento(m: &Marcacao, paciente: papel::Paciente, por: &str, fuso: UtcOffset) -> Resposta<Peca> {
    let chegou = m.chegou_em.map(|c| c.to_offset(fuso)).ok_or_else(|| {
        Erro::conflito("sem_chegada", "A chegada ainda não foi marcada. Marque a chegada e tente de novo.")
    })?;
    // Quem saiu depois da meia-noite: a hora sozinha pareceria antes da chegada.
    let saiu: Option<Time> = m
        .terminou_em
        .map(|t| t.to_offset(fuso))
        .filter(|t| t.date() == chegou.date())
        .map(OffsetDateTime::time);
    Ok(Peca::Atestado(Atestado {
        atestado: TipoAtestado::Comparecimento {
            dia: chegou.date(),
            chegou: chegou.time(),
            saiu,
            para: "atendimento".into(),
        },
        paciente,
        profissional: Profissional { nome: por.into(), ..Default::default() },
        observacao: None,
        cid: None,
        assinatura: Assinatura::AMao,
    }))
}

#[cfg(test)]
mod testes {
    use time::macros::{date, datetime, time};

    use super::*;

    const EU: Uuid = Uuid::from_u128(1);
    const SALA: Uuid = Uuid::from_u128(2);
    const DIA: Date = date!(2026 - 12 - 21);

    fn livro() -> Livro {
        let h = |inicio: OffsetDateTime, minutos: i64, situacao| Horario {
            profissional_id: EU,
            inicio,
            fim: inicio + Duration::minutes(minutos),
            paciente: "Nair Coelho".into(),
            telefone: Some("(19) 95555-0101".into()),
            nascimento: Some(date!(1968 - 03 - 02)),
            tipo: "Consulta".into(),
            sala: None,
            situacao,
            encaixe: false,
            nota: None,
        };
        Livro {
            medicos: vec![Medico {
                id: EU,
                nome: "Dra. Marina Falcão".into(),
                sala_id: Some(SALA),
                sala: None,
            }],
            horarios: vec![
                h(datetime!(2026-12-21 08:30 -3), 30, Situacao::Finalizado),
                h(datetime!(2026-12-21 11:00 -3), 30, Situacao::Faltou),
            ],
            bloqueios: vec![Bloqueio {
                profissional_id: None,
                sala_id: Some(SALA),
                inicio: datetime!(2026-12-21 10:00 -3),
                fim: datetime!(2026-12-21 10:50 -3),
                motivo: "Limpeza".into(),
            }],
            turnos: vec![Turno {
                profissional_id: EU,
                dia: DIA,
                de: datetime!(2026-12-21 08:00 -3),
                ate: datetime!(2026-12-21 12:00 -3),
            }],
            feriados: HashMap::new(),
            agora: datetime!(2026-12-20 10:20 -3),
            ve_ficha: true,
        }
    }

    fn linhas(l: &Livro) -> Vec<(Time, String)> {
        l.dia(&l.medicos[0], DIA, true).1.into_iter().map(|m| (m.hora, m.nome)).collect()
    }

    #[test]
    fn o_dia_mostra_gente_bloqueio_e_o_que_sobra() {
        let mut l = livro();
        let e = |h, n: &str| (h, n.to_owned());
        assert_eq!(
            linhas(&l),
            [
                e(time!(8:00), "Horário livre"),
                e(time!(8:30), "Nair Coelho"),
                e(time!(9:00), "Horário livre"),
                e(time!(10:00), "Bloqueado"),
                // Das 10:50, porque a falta não segura o horário.
                e(time!(10:50), "Horário livre"),
                e(time!(11:00), "Nair Coelho"),
            ]
        );
        // No próprio dia, o que já passou não está livre.
        l.agora = datetime!(2026-12-21 09:07 -3);
        assert_eq!(linhas(&l)[1], e(time!(9:15), "Horário livre"));
        assert_eq!(l.na_folha(&l.horarios[0]).detalhe.as_deref(), Some("58 anos, (19) 95555-0101"));
        l.ve_ficha = false;
        assert_eq!(l.na_folha(&l.horarios[0]).detalhe, None);
    }

    #[test]
    fn dia_fechado_vira_recado_e_nao_lista() {
        let mut l = livro();
        l.horarios.clear();
        l.bloqueios = vec![Bloqueio {
            profissional_id: None,
            sala_id: None,
            inicio: datetime!(2026-12-21 00:00 -3),
            fim: datetime!(2026-12-22 00:00 -3),
            motivo: "Mudança".into(),
        }];
        let (recado, lista) = l.dia(&l.medicos[0], DIA, true);
        assert_eq!((recado.as_deref(), lista.len()), (Some("Bloqueado: Mudança"), 0));
        l.feriados.insert(DIA, "Aniversário da cidade".into());
        assert_eq!(l.dia(&l.medicos[0], DIA, true).0.as_deref(), Some("Feriado: Aniversário da cidade"));
    }
}
