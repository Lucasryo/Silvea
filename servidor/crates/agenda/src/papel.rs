//! O que a recepção imprime: comprovante de agendamento, agenda do dia e da semana, e a ficha para anotar à mão. Nada
//! disto fica guardado: sai como está agora, e se imprime de novo.

use assinatura::{Casa, dados, papeis};
use axum::{extract::State, response::Response};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use papel::{
    AgendaDe, AgendaDia, AgendaSemana, Comprovante, DiaDaSemana, FichaAtendimento, Formato, Marcado, Peca,
};
use serde::Deserialize;
use sqlx::FromRow;
use time::{Date, Time};
use uuid::Uuid;

use crate::tipos::Dia;

/// Buraco menor que isto não é horário livre, é respiro.
const LIVRE: i32 = 15;
const MEDIDAS: [&str; 6] = ["Pressão", "Batimentos", "Saturação", "Temperatura", "Peso", "Altura"];

#[derive(Deserialize)]
pub struct Jeito {
    /// `bobina` é a impressora térmica de 80 mm. Sem isto, meia folha.
    formato: Option<String>,
}

/// `GET /agenda/compromissos/{id}/comprovante?formato=bobina`
pub async fn comprovante(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(j): Busca<Jeito>,
) -> Resposta<Response> {
    s.exige(Permissao::VerAgenda)?;
    #[derive(FromRow)]
    struct Linha {
        paciente: String,
        dia: Date,
        hora: Time,
        atendimento: String,
        preparo: Option<String>,
        profissional: String,
        sala: Option<String>,
        situacao: String,
    }
    let mut tx = app.tx(&s).await?;
    let l: Linha = sqlx::query_as(
        "select coalesce(nullif(trim(p.nome_social), ''), p.nome) as paciente, (c.inicio at time zone $2)::date as dia, \
             (c.inicio at time zone $2)::time as hora, t.nome as atendimento, t.preparo, d.nome as profissional, \
             l.nome as sala, c.situacao \
         from compromissos c join pacientes p on p.id = c.paciente_id join tipos_atendimento t on t.id = c.tipo_id \
           join profissionais d on d.id = c.profissional_id left join salas l on l.id = c.sala_id where c.id = $1",
    )
    .bind(id)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let mut casa = Casa::busca(&mut tx, &app, &s).await?;
    tx.commit().await?;
    if matches!(&*l.situacao, "cancelado" | "faltou") {
        return Err(Erro::conflito("nao_vale", "Este horário não está mais marcado."));
    }
    let preparo = l.preparo.unwrap_or_default();
    let fone = casa.timbre.telefone.as_ref().map(|t| format!(": {t}")).unwrap_or_default();
    let peca = Peca::Comprovante(Comprovante {
        paciente: l.paciente,
        dia: l.dia,
        hora: l.hora,
        atendimento: l.atendimento,
        profissional: l.profissional,
        local: l.sala,
        preparo: preparo
            .lines()
            .map(|p| p.trim().trim_start_matches(['-', '*']).trim().to_owned())
            .filter(|p| !p.is_empty())
            .collect(),
        recado: Some(format!("Precisa remarcar? Avise até a véspera{fone}.")),
    });
    let formato = if j.formato.as_deref() == Some("bobina") { Formato::Bobina } else { Formato::A5 };
    casa.formato = formato;
    Ok(papeis::resposta(casa.imprime(peca).await?, "comprovante"))
}

#[derive(FromRow)]
struct De {
    id: Uuid,
    nome: String,
    sala: Option<String>,
    /// Dia da semana, começo e fim, em minutos, um depois do outro.
    expediente: Vec<i32>,
}

#[derive(FromRow)]
struct Linha {
    dia: Date,
    /// Vazio no bloqueio da clínica toda e no feriado.
    profissional_id: Option<Uuid>,
    /// `gente`, `bloqueio` ou `feriado`.
    o_que: String,
    de_min: i32,
    ate_min: i32,
    nome: String,
    detalhe: Option<String>,
    tipo: Option<String>,
    situacao: Option<String>,
}

async fn busca(
    tx: &mut Tx,
    s: &Sessao,
    de: Date,
    ate: Date,
    quem: Option<Uuid>,
) -> Resposta<(Vec<De>, Vec<Linha>)> {
    let pessoas: Vec<De> = sqlx::query_as(
        "select d.id, d.nome, l.nome as sala, array(select x from expedientes e, \
             unnest(array[e.dia::int, e.de_min::int, e.ate_min::int]) with ordinality u(x, o) \
             where e.profissional_id = d.id order by e.dia, e.de_min, e.id, o) as expediente \
         from profissionais d left join salas l on l.id = d.sala_id \
         where case when $1::uuid is null then d.ativo or exists (select 1 from compromissos c where c.profissional_id = d.id \
                 and c.situacao <> 'cancelado' and c.inicio >= ($2::date::timestamp at time zone $4) \
                 and c.inicio < (($3::date + 1)::timestamp at time zone $4)) else d.id = $1 end \
         order by d.ordem, d.id",
    )
    .bind(quem)
    .bind(de)
    .bind(ate)
    .bind(&s.clinica.fuso)
    .fetch_all(&mut **tx)
    .await?;
    // Telefone só para quem pode abrir a ficha.
    let linhas: Vec<Linha> = sqlx::query_as(
        "with g as (select (c.inicio at time zone $4)::date as dia, c.*, (c.inicio at time zone $4)::time as h \
                    from compromissos c where c.situacao <> 'cancelado' and c.inicio >= ($2::date::timestamp at time zone $4) \
                      and c.inicio < (($3::date + 1)::timestamp at time zone $4) and ($1::uuid is null or c.profissional_id = $1)), \
           m as (select g.dia, g.profissional_id, 'gente' as o_que, (extract(epoch from g.h) / 60)::int as de_min, \
                   (extract(epoch from g.fim - g.inicio) / 60)::int as dura, \
                   coalesce(nullif(trim(p.nome_social), ''), p.nome) as nome, \
                   nullif(concat_ws(', ', case when p.nascimento is not null then \
                       date_part('year', age(g.dia, p.nascimento))::int || ' anos' end, \
                     case when $5 then p.telefone end), '') as detalhe, t.nome as tipo, g.situacao \
                 from g join pacientes p on p.id = g.paciente_id join tipos_atendimento t on t.id = g.tipo_id), \
           dias as (select d::date as dia from generate_series($2::date::timestamp, $3::date::timestamp, interval '1 day') d) \
         select dia, profissional_id, o_que, de_min, least(de_min + dura, 1440) as ate_min, nome, detalhe, tipo, situacao from m \
         union all \
         select d.dia, d2.id, 'bloqueio', \
             greatest(0, (extract(epoch from (b.inicio at time zone $4) - d.dia::timestamp) / 60)::int), \
             least(1440, (extract(epoch from (b.fim at time zone $4) - d.dia::timestamp) / 60)::int), \
             'Bloqueado', b.motivo, null, null \
         from dias d join bloqueios b on b.inicio < ((d.dia + 1)::timestamp at time zone $4) \
             and b.fim > (d.dia::timestamp at time zone $4) \
           left join profissionais d2 on (d2.id = b.profissional_id or b.profissional_id is null and d2.sala_id = b.sala_id) \
         where (b.profissional_id is null and b.sala_id is null or d2.id is not null) \
           and ($1::uuid is null or d2.id is null or d2.id = $1) \
         union all \
         select f.dia, null, 'feriado', 0, 0, f.nome, null, null, null from feriados f where f.dia between $2 and $3 \
         order by 1, 4, 5",
    )
    .bind(quem)
    .bind(de)
    .bind(ate)
    .bind(&s.clinica.fuso)
    .bind(s.permissoes.tem(Permissao::VerFichaPaciente))
    .fetch_all(&mut **tx)
    .await?;
    Ok((pessoas, linhas))
}

fn hora(min: i32) -> Time {
    let m = u16::try_from(min.clamp(0, 1439)).unwrap_or(0);
    // Meia-noite do fim do dia sai como 23:59: no papel, 00:00 parece o começo.
    Time::from_hms(u8::try_from(m / 60).unwrap_or(0), u8::try_from(m % 60).unwrap_or(0), 0)
        .unwrap_or(Time::MIDNIGHT)
}

fn situacao(s: &str) -> &'static str {
    match s {
        "confirmado" => "Confirmado",
        "chegou" => "Chegou",
        "atendimento" => "Em consulta",
        "finalizado" => "Atendimento feito",
        "faltou" => "Faltou",
        _ => "A confirmar",
    }
}

fn vazio(de: i32, ate: i32, nome: &str, detalhe: Option<String>) -> Marcado {
    Marcado {
        hora: hora(de),
        fim: Some(hora(ate)),
        nome: nome.into(),
        detalhe,
        tipo: None,
        situacao: None,
        apagado: true,
    }
}

/// O dia de uma pessoa: gente, bloqueio e, dentro do expediente, o que sobra livre.
fn do_dia(p: &De, dia: Date, linhas: &[Linha]) -> Vec<Marcado> {
    let daqui: Vec<&Linha> = linhas
        .iter()
        .filter(|l| l.dia == dia && l.o_que != "feriado" && l.profissional_id.is_none_or(|x| x == p.id))
        .collect();
    let mut v: Vec<(i32, Marcado)> = daqui
        .iter()
        .map(|l| {
            let m = if l.o_que == "gente" {
                Marcado {
                    hora: hora(l.de_min),
                    fim: Some(hora(l.ate_min)),
                    nome: l.nome.clone(),
                    detalhe: l.detalhe.clone(),
                    tipo: l.tipo.clone(),
                    situacao: l.situacao.as_deref().map(|s| situacao(s).to_owned()),
                    apagado: l.situacao.as_deref() == Some("faltou"),
                }
            } else {
                vazio(l.de_min, l.ate_min, &l.nome, l.detalhe.clone())
            };
            (l.de_min, m)
        })
        .collect();
    let feriado = linhas.iter().any(|l| l.dia == dia && l.o_que == "feriado");
    let semana = i32::from(dia.weekday().number_days_from_sunday());
    for e in p.expediente.chunks_exact(3).filter(|e| e[0] == semana && !feriado) {
        let mut de = e[1];
        // As linhas já vêm em ordem. Quem faltou deixou o horário, mas a hora passou: não conta como livre.
        for l in daqui.iter().filter(|l| l.ate_min > e[1] && l.de_min < e[2]) {
            if l.de_min - de >= LIVRE {
                v.push((de, vazio(de, l.de_min, "Horário livre", None)));
            }
            de = de.max(l.ate_min);
        }
        if e[2] - de >= LIVRE {
            v.push((de, vazio(de, e[2], "Horário livre", None)));
        }
    }
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

#[derive(Deserialize)]
pub struct DoDia {
    dia: Option<Dia>,
    /// Sem isto, uma folha para cada pessoa que atende.
    profissional_id: Option<Uuid>,
}

fn confere(d: Date) -> Resposta<Date> {
    if (2000..2200).contains(&d.year()) {
        Ok(d)
    } else {
        Err(Erro::invalido("dia_invalido", "Confira o dia."))
    }
}

/// `GET /agenda/imprimir/dia?dia&profissional_id`
pub async fn dia(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<DoDia>) -> Resposta<Response> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?;
    let dia = confere(q.dia.map_or(casa.hoje(), |d| d.0))?;
    let (pessoas, linhas) = busca(&mut tx, &s, dia, dia, q.profissional_id).await?;
    tx.commit().await?;
    if q.profissional_id.is_some() && pessoas.is_empty() {
        return Err(Erro::NaoEncontrado);
    }
    let mut agendas: Vec<AgendaDe> = pessoas
        .into_iter()
        .map(|p| AgendaDe { marcados: do_dia(&p, dia, &linhas), profissional: p.nome, sala: p.sala })
        .collect();
    // Na folha de todos, quem não atende no dia não gasta papel.
    if q.profissional_id.is_none() && agendas.iter().any(|a| !a.marcados.is_empty()) {
        agendas.retain(|a| !a.marcados.is_empty());
    }
    if agendas.is_empty() {
        return Err(Erro::conflito("nada_marcado", "Ninguém atende neste dia."));
    }
    let pdf = casa.imprime(Peca::AgendaDia(AgendaDia { dia, agendas })).await?;
    Ok(papeis::resposta(pdf, &format!("agenda-{dia}")))
}

#[derive(Deserialize)]
pub struct DaSemana {
    /// Qualquer dia da semana. Sem isto, esta semana.
    dia: Option<Dia>,
    profissional_id: Uuid,
}

/// `GET /agenda/imprimir/semana?profissional_id&dia`: de segunda a sábado, e domingo quando tem alguém.
pub async fn semana(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<DaSemana>) -> Resposta<Response> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let mut casa = Casa::busca(&mut tx, &app, &s).await?;
    let dia = confere(q.dia.map_or(casa.hoje(), |d| d.0))?;
    let segunda = dia - time::Duration::days(dia.weekday().number_days_from_monday().into());
    let fim = segunda + time::Duration::days(6);
    let (pessoas, linhas) = busca(&mut tx, &s, segunda, fim, Some(q.profissional_id)).await?;
    tx.commit().await?;
    let p = pessoas.into_iter().next().ok_or(Erro::NaoEncontrado)?;
    let dias = (0..7)
        .map(|n| segunda + time::Duration::days(n))
        .map(|d| DiaDaSemana {
            dia: d,
            recado: linhas.iter().find(|l| l.dia == d && l.o_que == "feriado").map(|l| l.nome.clone()),
            marcados: do_dia(&p, d, &linhas),
        })
        .filter(|d| d.dia != fim || !d.marcados.is_empty())
        .collect();
    let peca = Peca::AgendaSemana(AgendaSemana { profissional: p.nome, dias });
    casa.formato = Formato::A4Deitado;
    Ok(papeis::resposta(casa.imprime(peca).await?, &format!("semana-{segunda}")))
}

fn medidas() -> Vec<String> {
    MEDIDAS.map(str::to_owned).to_vec()
}

/// `GET /agenda/compromissos/{id}/ficha`: a folha de quem vai atender, já com o nome. A alergia só vai para quem lê
/// prontuário, e a leitura entra no histórico. Para os outros sai a linha em branco, para perguntar.
pub async fn ficha(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Response> {
    s.exige(Permissao::VerFichaPaciente)?;
    let le = s.permissoes.tem(Permissao::VerProntuario);
    let mut tx = app.tx(&s).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?;
    let (paciente, profissional, convenio, alergias, _): (Uuid, String, Option<String>, Vec<String>, Option<i32>) =
        sqlx::query_as(
            "select p.id, d.nome, coalesce(v.nome, p.convenio), \
                 array(select a.substancia from alergias a where $2 and a.paciente_id = p.id and a.retirada_em is null \
                       order by a.registrada_em), \
                 case when $2 then anota_leitura($3, p.id) end \
             from compromissos c join pacientes p on p.id = c.paciente_id join profissionais d on d.id = c.profissional_id \
               left join convenios v on v.id = c.convenio_id where c.id = $1",
        )
        .bind(id)
        .bind(le)
        .bind(s.usuario)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let quem = dados::paciente(&mut tx, paciente, casa.hoje()).await?;
    tx.commit().await?;
    let peca = Peca::FichaAtendimento(FichaAtendimento {
        paciente: Some(quem.papel),
        profissional: Some(profissional),
        alergias,
        convenio,
        medidas: medidas(),
    });
    Ok(papeis::resposta(casa.imprime(peca).await?, "ficha-de-atendimento"))
}

/// `GET /agenda/imprimir/ficha`: em branco, para a pilha do balcão quando a internet cai.
pub async fn em_branco(State(app): State<App>, Quem(s): Quem) -> Resposta<Response> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?;
    tx.commit().await?;
    let peca = Peca::FichaAtendimento(FichaAtendimento {
        paciente: None,
        profissional: None,
        alergias: vec![],
        convenio: None,
        medidas: medidas(),
    });
    Ok(papeis::resposta(casa.imprime(peca).await?, "ficha-em-branco"))
}

#[cfg(test)]
mod testes {
    use time::macros::{date, time};

    use super::*;

    fn gente(de: i32, ate: i32) -> Linha {
        Linha {
            dia: date!(2026 - 12 - 21),
            profissional_id: Some(Uuid::nil()),
            o_que: "gente".into(),
            de_min: de,
            ate_min: ate,
            nome: "Nair Coelho".into(),
            detalhe: None,
            tipo: Some("Consulta".into()),
            situacao: Some("confirmado".into()),
        }
    }

    #[test]
    fn o_que_sobra_do_expediente_sai_livre() {
        // Segunda, das 8h às 12h.
        let p = De { id: Uuid::nil(), nome: "Dra. Marina".into(), sala: None, expediente: vec![1, 480, 720] };
        // Um encaixe em cima do outro, e um buraco de dez minutos que não conta.
        let l = [gente(500, 540), gente(510, 530), gente(550, 600)];
        let v = do_dia(&p, date!(2026 - 12 - 21), &l);
        let livres: Vec<_> = v.iter().filter(|m| m.apagado).map(|m| (m.hora, m.fim)).collect();
        assert_eq!(livres, [(time!(8:00), Some(time!(8:20))), (time!(10:00), Some(time!(12:00)))]);
        assert_eq!(v.len(), 5);
        // Terça ela não atende.
        assert!(do_dia(&p, date!(2026 - 12 - 22), &l).is_empty());
        let feriado = [Linha { o_que: "feriado".into(), profissional_id: None, ..gente(0, 0) }];
        assert!(do_dia(&p, date!(2026 - 12 - 21), &feriado).is_empty());
    }
}
