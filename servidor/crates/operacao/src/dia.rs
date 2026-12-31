//! Os compromissos de hoje, como o painel e o teste de regra precisam deles.

use nucleo::{Resposta, banco::Tx};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{frases::Caso, tipos::Hora};

/// Tantos minutos depois do fim, a consulta não atrasou: ficou aberta.
const ESQUECIDO: i32 = 120;

#[derive(Debug, Clone, FromRow)]
pub struct DoDia {
    pub id: Uuid,
    pub paciente_id: Uuid,
    pub paciente: String,
    pub particular: bool,
    pub profissional_id: Uuid,
    pub profissional: String,
    pub sala: Option<String>,
    pub inicio: Hora,
    pub fim: Hora,
    pub situacao: String,
    pub encaixe: bool,
    pub chegou_em: Option<Hora>,
    pub comecou_em: Option<Hora>,
}

fn minutos(de: Hora, ate: Hora) -> i32 {
    i32::try_from((ate.0 - de.0).whole_minutes()).unwrap_or(i32::MAX)
}

impl DoDia {
    pub fn primeiro(&self) -> &str {
        self.paciente.split_whitespace().next().unwrap_or(&self.paciente)
    }

    pub fn caso(&self) -> Caso {
        Caso { profissional: Some(self.profissional_id), encaixe: self.encaixe, particular: self.particular }
    }

    /// Quanto o caso mede para o gatilho, se ele se aplica: minutos até a consulta, de espera ou de atraso.
    pub fn mede(&self, quando: &str, agora: Hora) -> Option<i32> {
        match (quando, self.situacao.as_str()) {
            ("conf", "marcado") if self.inicio > agora => Some(minutos(agora, self.inicio)),
            ("espera", "chegou") => self.chegou_em.map(|c| minutos(c, agora).max(0)),
            ("passa", "atendimento") => Some(minutos(self.fim, agora).max(0)),
            _ => None,
        }
    }

    pub fn ha(&self, agora: Hora) -> Option<i32> {
        self.comecou_em.or(self.chegou_em).map(|h| minutos(h, agora).max(0))
    }

    /// Começou, já devia ter acabado há duas horas e ninguém encerrou. Isso não é atraso: ficou aberto.
    pub fn esquecido(&self, agora: Hora) -> bool {
        self.mede("passa", agora).is_some_and(|n| n >= ESQUECIDO)
            && self.ha(agora).is_some_and(|n| n >= self.dura() + ESQUECIDO)
    }

    pub fn dura(&self) -> i32 {
        minutos(self.inicio, self.fim)
    }

    pub fn atrasado(&self, agora: Hora) -> Option<i32> {
        matches!(self.situacao.as_str(), "marcado" | "confirmado").then(|| minutos(self.inicio, agora).max(0))
    }
}

/// O dia inteiro da clínica, sem os cancelados. `so_de` limita a um profissional.
pub async fn le(tx: &mut Tx, fuso: &str, so_de: Option<Uuid>) -> Resposta<Vec<DoDia>> {
    Ok(sqlx::query_as(
        "select c.id, c.paciente_id, coalesce(p.nome_social, p.nome) as paciente, (c.particular or p.convenio is null and c.convenio_id is null) as particular, \
                c.profissional_id, f.curto as profissional, s.nome as sala, c.inicio, c.fim, c.situacao, c.encaixe, \
                c.chegou_em, c.comecou_em \
         from (select * from compromissos \
               where inicio >= date_trunc('day', now() at time zone $1) at time zone $1 \
                 and inicio < (date_trunc('day', now() at time zone $1) + interval '1 day') at time zone $1 \
                 and situacao <> 'cancelado') c \
         join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
         join profissionais f on f.clinica_id = c.clinica_id and f.id = c.profissional_id \
         left join salas s on s.clinica_id = c.clinica_id and s.id = c.sala_id \
         where ($2::uuid is null or c.profissional_id = $2) order by c.inicio, c.id limit 1000",
    )
    .bind(fuso)
    .bind(so_de)
    .fetch_all(&mut **tx)
    .await?)
}
