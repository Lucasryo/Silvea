//! "Já cheguei", do celular do paciente. Faz o mesmo que o toque da recepção, e só no dia.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Resposta, banco::Tx, clinica::Clinica, novo_id};
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{
    links::Assunto,
    paciente::{Conteudo, apelido},
    porta::{Aberto, Batida, fechado},
};

#[derive(sqlx::FromRow)]
struct Vez {
    apelido: String,
    situacao: String,
    inicio: OffsetDateTime,
    chegou_em: Option<OffsetDateTime>,
    profissional: String,
    e_hoje: bool,
    agora: OffsetDateTime,
    /// Quando a pessoa que está em atendimento deve sair.
    livre_em: Option<OffsetDateTime>,
    /// Quem chegou antes para o mesmo profissional, e quanto tempo está marcado para eles juntos.
    na_frente: i64,
    minutos_na_frente: i64,
    /// A recepção ou quem atende chamou, e para qual sala.
    chamado_em: Option<OffsetDateTime>,
    chamado_para: Option<String>,
}

/// Quando deve ser chamado: ninguém entra antes da própria hora, nem antes de quem está na frente.
fn previsao(v: &Vez) -> OffsetDateTime {
    let livre = v.livre_em.map_or(v.agora, |q| q.max(v.agora));
    (livre + Duration::minutes(v.minutos_na_frente)).max(v.inicio)
}

impl Vez {
    /// Nada sobre os outros além de quantos são.
    fn json(&self) -> Value {
        let hora = |q: OffsetDateTime| q.format(&Rfc3339).ok();
        let espera = self.situacao == "chegou";
        json!({
            "situacao": self.situacao,
            "inicio": hora(self.inicio),
            "profissional": self.profissional,
            "chegou_em": self.chegou_em.and_then(hora),
            "posicao": espera.then_some(self.na_frente + 1),
            "previsao": espera.then(|| hora(previsao(self))),
            "chamado": self.chamado_em.and_then(hora).map(|q| json!({ "quando": q, "sala": self.chamado_para })),
        })
    }
}

/// O horário e a fila, vistos de um compromisso. `c` pode ser a tabela ou o que acabou de mudar.
macro_rules! vez {
    ($origem:literal) => {
        concat!(
            "select ",
            apelido!(),
            " as apelido, c.situacao, c.inicio, c.chegou_em, now() as agora, \
                 (select f.nome from profissionais f where f.id = c.profissional_id) as profissional, \
                 now() >= date_trunc('day', c.inicio at time zone $2) at time zone $2 as e_hoje, \
                 q.livre_em, q.na_frente, q.minutos_na_frente, h.quando as chamado_em, h.sala as chamado_para \
             from ",
            $origem,
            " c join pacientes p on p.id = c.paciente_id cross join lateral ( \
                 select max(k.comecou_em + (k.fim - k.inicio)) filter (where k.situacao = 'atendimento') as livre_em, \
                     count(*) filter (where k.situacao = 'chegou') as na_frente, \
                     coalesce(sum(extract(epoch from k.fim - k.inicio) / 60) filter (where k.situacao = 'chegou'), 0)::bigint \
                         as minutos_na_frente \
                 from compromissos k where k.profissional_id = c.profissional_id and k.id <> c.id \
                     and k.inicio >= date_trunc('day', c.inicio at time zone $2) at time zone $2 \
                     and k.inicio < (date_trunc('day', c.inicio at time zone $2) + interval '1 day') at time zone $2 \
                     and (k.situacao = 'atendimento' \
                         or (k.situacao = 'chegou' and (k.chegou_em, k.id) < (c.chegou_em, c.id)))) q \
             left join lateral (select x.quando, s.nome as sala from chamadas x left join salas s on s.id = x.sala_id \
                 where x.compromisso_id = c.id and x.tirada_em is null and x.quando >= c.chegou_em \
                 order by x.quando desc limit 1) h on true "
        )
    };
}

async fn busca(tx: &mut Tx, clinica: &Clinica, l: &Aberto) -> Resposta<Option<Vez>> {
    Ok(sqlx::query_as::<_, Vez>(concat!(
        vez!("compromissos"),
        "where c.id = $1 and c.situacao in ('marcado', 'confirmado', 'chegou', 'atendimento', 'finalizado')"
    ))
    .bind(l.assunto_id)
    .bind(&clinica.fuso)
    .fetch_optional(&mut **tx)
    .await?)
}

pub async fn para_o_paciente(tx: &mut Tx, clinica: &Clinica, l: &Aberto) -> Resposta<Conteudo> {
    Ok(busca(tx, clinica, l).await?.map(|v| (v.apelido.clone(), v.json())))
}

/// Serve com o link de chegada e com o da pré-consulta, que termina em "já cheguei".
pub async fn chega(State(app): State<App>, b: Batida) -> Resposta<Json<Value>> {
    let (mut tx, l) = b.para_mudar(&app, &[Assunto::Chegada, Assunto::Preconsulta]).await?;
    let mudou = sqlx::query_as::<_, Vez>(concat!(
        "with m as ( \
             update compromissos set situacao = 'chegou', chegou_em = now(), versao = versao + 1, \
                 senha = case when senha is null and exists (select from modulos_clinica where modulo = 'painel_chamada' \
                              and estado <> 'desligado') then proxima_senha(clinica_id, (now() at time zone $2)::date) else senha end \
             where id = $1 and situacao in ('marcado', 'confirmado') \
                 and now() >= date_trunc('day', inicio at time zone $2) at time zone $2 returning *), \
         hist as ( \
             insert into auditoria (clinica_id, id, acao, alvo, alvo_id, detalhe) \
             select $3, $4, 'chegou', 'compromisso', m.id, '{\"por\": \"celular\"}'::jsonb \
             from m), \
         aviso as materialized (select avisa('compromisso', m.id, m.versao) as v from m) ",
        vez!("m"),
        "cross join aviso where aviso.v is not null"
    ))
    .bind(l.assunto_id)
    .bind(&b.clinica.fuso)
    .bind(b.clinica.id)
    .bind(novo_id())
    .fetch_optional(&mut *tx)
    .await?;
    let v = match mudou {
        Some(v) => v,
        None => busca(&mut tx, &b.clinica, &l).await?.ok_or_else(fechado)?,
    };
    // Já tinha chegado, por aqui ou pela recepção: devolve a mesma fila.
    if matches!(v.situacao.as_str(), "marcado" | "confirmado") {
        return Err(if v.e_hoje {
            Erro::VersaoAntiga
        } else {
            Erro::conflito("ainda_nao", "Avise a chegada no dia da consulta.")
        });
    }
    tx.commit().await?;
    Ok(Json(v.json()))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn vez(livre: Option<i64>, minutos: i64) -> Vez {
        let agora = OffsetDateTime::UNIX_EPOCH;
        Vez {
            apelido: "Nair".into(),
            situacao: "chegou".into(),
            inicio: agora + Duration::minutes(10),
            chegou_em: Some(agora),
            profissional: String::new(),
            e_hoje: true,
            agora,
            livre_em: livre.map(|m| agora + Duration::minutes(m)),
            na_frente: 0,
            minutos_na_frente: minutos,
            chamado_em: None,
            chamado_para: None,
        }
    }

    #[test]
    fn ninguem_e_chamado_antes_da_hora_nem_da_fila() {
        let em = |v: Vez| (previsao(&v) - v.agora).whole_minutes();
        assert_eq!(em(vez(None, 0)), 10, "sala livre, mas a hora dele é daqui a 10");
        assert_eq!(em(vez(Some(25), 0)), 25, "espera quem está dentro");
        assert_eq!(em(vez(Some(5), 30)), 35, "e quem chegou antes");
        assert_eq!(em(vez(Some(-40), 0)), 10, "atendimento que passou da hora não joga para o passado");
        assert_eq!(em(vez(Some(-40), 20)), 20);
    }
}
