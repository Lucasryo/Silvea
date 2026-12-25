//! O que a sala sabe e quando ela abre.

use nucleo::{Erro, Resposta, areas, banco::Tx, clinica::Clinica, modulos::DE_VIDEO};
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::termo::{self, Termo, hexa};

/// Quanto antes do horário a sala abre, e até quando depois do fim ainda se entra.
const ANTES: Duration = Duration::minutes(30);
const DEPOIS: Duration = Duration::hours(2);
/// Sem dar sinal por este tempo, o outro lado saiu ou caiu. Cada espera dura 15 segundos.
const SUMIU: Duration = Duration::seconds(40);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lado {
    Paciente,
    Equipe,
}
impl Lado {
    pub fn nome(self) -> &'static str {
        match self {
            Self::Paciente => "paciente",
            Self::Equipe => "equipe",
        }
    }
}

/// O horário e quem atende nele.
#[derive(sqlx::FromRow)]
pub struct Horario {
    pub paciente_id: Uuid,
    pub situacao: String,
    pub inicio: OffsetDateTime,
    pub fim: OffsetDateTime,
    pub por_video: bool,
    pub agora: OffsetDateTime,
    profissional: String,
    /// Como sai no papel: "CRM 123456 SP".
    conselho: Option<String>,
    sigla: Option<String>,
    area_dita: Option<String>,
    casa_areas: Vec<String>,
    /// Já houve atendimento presencial, encerrado, desta pessoa aqui.
    pub ja_veio: bool,
}

pub async fn horario(tx: &mut Tx, compromisso: Uuid) -> Resposta<Option<Horario>> {
    Ok(sqlx::query_as(
        "select c.paciente_id, c.situacao, c.inicio, c.fim, coalesce(c.por_video, y.por_video) as por_video, now() as agora, \
             f.nome as profissional, f.conselho, coalesce(j.conselho, f.conselho) as sigla, f.area as area_dita, \
             coalesce((select z.areas from clinica_areas z), '{}') as casa_areas, \
             exists (select from atendimentos a where a.paciente_id = c.paciente_id and a.situacao = 'encerrado' \
                 and a.enganado_em is null and not exists (select from videos v where v.atendimento_id = a.id \
                     and v.comecou_em is not null)) as ja_veio \
         from compromissos c join tipos_atendimento y on y.id = c.tipo_id join profissionais f on f.id = c.profissional_id \
         left join profissionais_ficha j on j.profissional_id = f.id where c.id = $1",
    )
    .bind(compromisso)
    .fetch_optional(&mut **tx)
    .await?)
}

#[derive(PartialEq, Eq, Debug)]
pub enum Janela {
    Cedo(OffsetDateTime),
    Aberta,
    Passou,
    /// O horário saiu da agenda, ou já terminou.
    Fechada,
}
impl Janela {
    fn nome(&self) -> &'static str {
        match self {
            Self::Cedo(_) => "cedo",
            Self::Aberta => "aberta",
            Self::Passou => "passou",
            Self::Fechada => "fechada",
        }
    }
    pub fn exige(&self) -> Resposta<()> {
        Err(match self {
            Self::Aberta => return Ok(()),
            Self::Cedo(_) => Erro::conflito("ainda_nao", "O vídeo abre 30 minutos antes do horário."),
            Self::Passou => {
                Erro::conflito("passou", "Este horário já passou. Marque outro para falar por vídeo.")
            }
            Self::Fechada => Erro::conflito("encerrado", "Este horário já terminou. O vídeo não abre mais."),
        })
    }
}

impl Horario {
    pub fn area(&self) -> &'static str {
        areas::da_pessoa(self.area_dita.as_deref(), self.sigla.as_deref(), &self.casa_areas).id
    }
    /// A clínica pode ter duas profissões, e só uma atender por vídeo.
    pub fn cabe(&self) -> bool {
        DE_VIDEO.contains(&self.area())
    }
    pub fn falta_presencial(&self) -> bool {
        termo::pede_presencial(self.area()) && !self.ja_veio
    }
    pub fn janela(&self) -> Janela {
        janela(&self.situacao, self.inicio, self.fim, self.agora)
    }
    pub fn termo(&self, c: &Clinica) -> Termo {
        termo::do_atendimento(&termo::Quem {
            clinica: &c.nome,
            area: self.area(),
            nome: &self.profissional,
            conselho: self.conselho.as_deref().filter(|c| !c.trim().is_empty()),
        })
    }
    /// O que os dois lados podem saber do horário.
    pub fn json(&self) -> Value {
        let j = self.janela();
        json!({
            "janela": j.nome(),
            "abre_em": if let Janela::Cedo(q) = j { hora(Some(q)) } else { None },
            "profissional": self.profissional,
            "conselho": self.conselho,
            "area": self.area(),
            "ato": termo::ato(self.area()),
        })
    }
}

fn janela(situacao: &str, inicio: OffsetDateTime, fim: OffsetDateTime, agora: OffsetDateTime) -> Janela {
    match situacao {
        "cancelado" | "faltou" | "finalizado" => Janela::Fechada,
        _ if agora < inicio - ANTES => Janela::Cedo(inicio - ANTES),
        // Quem já está sendo atendido não é cortado no meio porque a agenda atrasou.
        s if agora > fim + DEPOIS && s != "atendimento" => Janela::Passou,
        _ if agora > fim + Duration::hours(12) => Janela::Passou,
        _ => Janela::Aberta,
    }
}

pub fn hora(q: Option<OffsetDateTime>) -> Option<String> {
    q.and_then(|q| q.format(&Rfc3339).ok())
}

#[derive(sqlx::FromRow, Clone)]
pub struct Sala {
    pub id: Uuid,
    pub aceito_em: Option<OffsetDateTime>,
    pub lugar: Option<String>,
    pub excecao: Option<String>,
    pub termo: Option<String>,
    pub termo_hash: Option<Vec<u8>>,
    pub comecou_em: Option<OffsetDateTime>,
    pub encerrado_em: Option<OffsetDateTime>,
    pub encerrado_como: Option<String>,
    visto_paciente: Option<OffsetDateTime>,
    visto_equipe: Option<OffsetDateTime>,
    pub fotos: Value,
    pub versao: i32,
    pub agora: OffsetDateTime,
}

macro_rules! sala {
    () => {
        "id, aceito_em, lugar, excecao, termo, termo_hash, comecou_em, encerrado_em, encerrado_como, \
         visto_paciente, visto_equipe, fotos, versao, now() as agora"
    };
}
pub(crate) use sala;

impl Sala {
    pub fn aqui(&self, lado: Lado) -> bool {
        let v = match lado {
            Lado::Paciente => self.visto_paciente,
            Lado::Equipe => self.visto_equipe,
        };
        self.encerrado_em.is_none() && v.is_some_and(|v| self.agora - v < SUMIU)
    }
    /// O que muda enquanto a conversa corre. Vai para os dois lados.
    pub fn json(&self) -> Value {
        json!({
            "id": self.id,
            "paciente_aqui": self.aqui(Lado::Paciente),
            "equipe_aqui": self.aqui(Lado::Equipe),
            "aceito_em": hora(self.aceito_em),
            "lugar": self.lugar,
            "comecou_em": hora(self.comecou_em),
            "encerrado_em": hora(self.encerrado_em),
            "encerrado_como": self.encerrado_como,
            "fotos": self.fotos.as_array().map_or(0, Vec::len),
            "versao": self.versao,
        })
    }
    /// Para o prontuário: com o texto que a pessoa leu e o resumo dele.
    pub fn no_prontuario(&self) -> Value {
        let mut v = self.json();
        v["termo"] = json!(self.termo);
        v["termo_resumo"] = json!(self.termo_hash.as_deref().map(hexa));
        v["excecao"] = json!(self.excecao);
        v
    }
}

/// A sala aberta deste horário, presa até o fim da transação.
pub async fn aberta(tx: &mut Tx, compromisso: Uuid) -> Resposta<Option<Sala>> {
    Ok(sqlx::query_as(concat!(
        "select ",
        sala!(),
        " from videos where compromisso_id = $1 and encerrado_em is null for update"
    ))
    .bind(compromisso)
    .fetch_optional(&mut **tx)
    .await?)
}

/// Todas, da mais antiga para a mais nova. São uma ou duas.
pub async fn todas(tx: &mut Tx, compromisso: Uuid) -> Resposta<Vec<Sala>> {
    Ok(sqlx::query_as(concat!(
        "select ",
        sala!(),
        " from videos where compromisso_id = $1 order by criado_em, id limit 20"
    ))
    .bind(compromisso)
    .fetch_all(&mut **tx)
    .await?)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_sala_abre_perto_da_hora_e_fecha_com_o_horario() {
        let i = OffsetDateTime::UNIX_EPOCH + Duration::days(10);
        let f = i + Duration::minutes(45);
        let j = |s, d| janela(s, i, f, i + d);
        assert_eq!(j("marcado", Duration::minutes(-31)), Janela::Cedo(i - ANTES));
        assert_eq!(j("confirmado", Duration::minutes(-29)), Janela::Aberta);
        assert_eq!(j("chegou", Duration::minutes(160)), Janela::Aberta);
        assert_eq!(j("chegou", Duration::minutes(170)), Janela::Passou);
        assert_eq!(j("atendimento", Duration::minutes(170)), Janela::Aberta, "ninguém é cortado no meio");
        assert_eq!(j("atendimento", Duration::hours(13)), Janela::Passou);
        for s in ["cancelado", "faltou", "finalizado"] {
            assert_eq!(j(s, Duration::ZERO), Janela::Fechada);
        }
    }
}
