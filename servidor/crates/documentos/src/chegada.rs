//! "Já cheguei", do celular do paciente. Faz o mesmo que o toque da recepção, e só no dia.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Resposta,
    areas::{self, AreaDaSaude},
    banco::Tx,
    clinica::Clinica,
    erro::Corpo,
    modulos, novo_id,
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{
    links::Assunto,
    paciente::{Conteudo, apelido},
    porta::{Aberto, Batida},
    presenca::{NAO_VEM, OUTRO_DIA},
};

#[derive(sqlx::FromRow)]
pub struct Vez {
    apelido: String,
    situacao: String,
    motivo: Option<String>,
    inicio: OffsetDateTime,
    chegou_em: Option<OffsetDateTime>,
    atraso_min: Option<i16>,
    profissional: String,
    tipo: String,
    /// O tempo guardado para ela, que pode não ser o de sempre desse tipo.
    duracao_min: i32,
    /// O que fazer antes de vir. Depois que chegou, não serve mais.
    preparo: Option<String>,
    e_hoje: bool,
    agora: OffsetDateTime,
    /// Quando a pessoa que está em atendimento deve sair.
    livre_em: Option<OffsetDateTime>,
    /// Quem chegou antes para o mesmo profissional, e quanto tempo está marcado para eles juntos.
    na_frente: i64,
    minutos_na_frente: i64,
    /// O que ainda vem antes dele no dia, de quem chegou e de quem está para chegar.
    minutos_antes: i64,
    /// A recepção ou quem atende chamou, e para qual sala.
    chamado_em: Option<OffsetDateTime>,
    chamado_para: Option<String>,
    /// A clínica e quem atende, para a tela falar como a área fala.
    casa_areas: Vec<String>,
    jeito: String,
    area_dita: Option<String>,
    conselho: Option<String>,
    por_video: bool,
    /// Como se chama quem responde pelo animal. A saudação é com ele.
    tutor: Option<String>,
}

/// Quando deve ser chamado: ninguém entra antes da própria hora, nem antes de quem está na frente.
fn previsao(v: &Vez) -> OffsetDateTime {
    let livre = v.livre_em.map_or(v.agora, |q| q.max(v.agora));
    (livre + Duration::minutes(v.minutos_na_frente)).max(v.inicio)
}

/// Quanto a agenda corre atrasada para quem ainda não saiu de casa. Só diz quando há alguém em atendimento, porque
/// aí a conta é de verdade, e só para quem é das próximas horas.
fn atraso_da_casa(v: &Vez) -> Option<i64> {
    let perto = v.inicio - v.agora <= Duration::hours(3) && v.inicio > v.agora;
    let livre = v.livre_em.filter(|_| v.e_hoje && perto)?.max(v.agora);
    let sobra = (livre + Duration::minutes(v.minutos_antes) - v.inicio).whole_minutes();
    (sobra >= 10).then_some(sobra / 5 * 5)
}

impl Vez {
    /// A área de quem vai atender.
    pub fn area(&self) -> &'static AreaDaSaude {
        areas::da_pessoa(self.area_dita.as_deref(), self.conselho.as_deref(), &self.casa_areas)
    }

    /// Nada sobre os outros além de quantos são.
    pub fn json(&self) -> Value {
        let hora = |q: OffsetDateTime| q.format(&Rfc3339).ok();
        let espera = self.situacao == "chegou";
        json!({
            "situacao": self.situacao,
            "inicio": hora(self.inicio),
            // Foi ela quem desmarcou, e o horário ainda não passou: dá para voltar atrás.
            "pode_voltar": self.situacao == "cancelado" && self.inicio > self.agora
                && matches!(self.motivo.as_deref(), Some(NAO_VEM | OUTRO_DIA)),
            "quer_outro": self.motivo.as_deref() == Some(OUTRO_DIA),
            "profissional": self.profissional,
            "tipo": self.tipo,
            "duracao_min": self.duracao_min,
            "preparo": self.preparo.as_deref().filter(|_| matches!(self.situacao.as_str(), "marcado" | "confirmado")),
            "chegou_em": self.chegou_em.and_then(hora),
            "casa_atrasada_min": matches!(self.situacao.as_str(), "marcado" | "confirmado").then(|| atraso_da_casa(self)).flatten(),
            "atraso_min": self.atraso_min,
            "posicao": espera.then_some(self.na_frente + 1),
            "previsao": espera.then(|| hora(previsao(self))),
            "area": self.area().id,
            "jeito": self.jeito,
            "por_video": self.por_video,
            "tutor": self.tutor,
            "chamado": self.chamado_em.and_then(hora).map(|q| json!({ "quando": q, "sala": self.chamado_para })),
        })
    }
}

/// O horário e a fila, vistos de um compromisso. `c` pode ser a tabela ou o que acabou de mudar.
/// O `offset 0` fecha a conta do dia antes de procurar na agenda. Sem ele, cada consulta de celular lê a agenda inteira
/// da clínica: é a regra 10 do banco em `docs/OTIMIZACAO.md`.
macro_rules! vez {
    ($origem:literal) => {
        concat!(
            "select ",
            apelido!(),
            " as apelido, c.situacao, c.motivo, c.inicio, c.chegou_em, c.atraso_min, now() as agora, \
                 (select f.nome from profissionais f where f.id = c.profissional_id) as profissional, \
                 y.nome as tipo, (extract(epoch from c.fim - c.inicio) / 60)::int as duracao_min, nullif(btrim(y.preparo), '') as preparo, \
                 now() >= dia.de as e_hoje, \
                 q.livre_em, q.na_frente, q.minutos_na_frente, q.minutos_antes, h.quando as chamado_em, h.sala as chamado_para, \
                 coalesce(z.areas, '{}') as casa_areas, coalesce(z.jeito, 'equipe') as jeito, o.area as area_dita, o.conselho, \
                 coalesce(c.por_video, y.por_video) as por_video, (select split_part(t.nome, ' ', 1) from animais n join tutores t on t.id = n.tutor_id \
                     where n.paciente_id = p.id) as tutor \
             from ",
            $origem,
            " c join pacientes p on p.id = c.paciente_id join tipos_atendimento y on y.id = c.tipo_id \
             left join clinica_areas z on z.clinica_id = c.clinica_id \
             left join lateral (select i.area, coalesce(j.conselho, i.conselho) as conselho from profissionais i \
                 left join profissionais_ficha j on j.clinica_id = i.clinica_id and j.profissional_id = i.id \
                 where i.id = c.profissional_id) o on true \
             cross join lateral (select date_trunc('day', c.inicio at time zone $2) at time zone $2 as de, \
                 (date_trunc('day', c.inicio at time zone $2) + interval '1 day') at time zone $2 as ate offset 0) dia \
             cross join lateral ( \
                 select max(k.comecou_em + (k.fim - k.inicio)) filter (where k.situacao = 'atendimento') as livre_em, \
                     count(*) filter (where k.situacao = 'chegou' and (k.chegou_em, k.id) < (c.chegou_em, c.id)) as na_frente, \
                     coalesce(sum(extract(epoch from k.fim - k.inicio) / 60) filter (where k.situacao = 'chegou' \
                         and (k.chegou_em, k.id) < (c.chegou_em, c.id)), 0)::bigint \
                         as minutos_na_frente, \
                     coalesce(sum(extract(epoch from k.fim - k.inicio) / 60) filter (where k.inicio < c.inicio \
                         and (k.situacao = 'chegou' or k.situacao in ('marcado', 'confirmado') and k.inicio > now())), 0)::bigint \
                         as minutos_antes \
                 from compromissos k where k.profissional_id = c.profissional_id and k.id <> c.id \
                     and k.inicio >= dia.de and k.inicio < dia.ate \
                     and k.situacao in ('atendimento', 'chegou', 'marcado', 'confirmado')) q \
             left join lateral (select x.quando, s.nome as sala from chamadas x left join salas s on s.id = x.sala_id \
                 where x.compromisso_id = c.id and x.tirada_em is null and x.quando >= c.chegou_em \
                 order by x.quando desc limit 1) h on true "
        )
    };
}

pub async fn busca(tx: &mut Tx, clinica: &Clinica, l: &Aberto) -> Resposta<Option<Vez>> {
    Ok(sqlx::query_as::<_, Vez>(concat!(
        vez!("compromissos"),
        "where c.id = $1 and c.situacao in ('marcado', 'confirmado', 'chegou', 'atendimento', 'finalizado', 'cancelado')"
    ))
    .bind(l.assunto_id)
    .bind(&clinica.fuso)
    .fetch_optional(&mut **tx)
    .await?)
}

pub async fn para_o_paciente(tx: &mut Tx, app: &App, clinica: &Clinica, l: &Aberto) -> Resposta<Conteudo> {
    let Some(v) = busca(tx, clinica, l).await? else { return Ok(None) };
    let mut j = v.json();
    j["a_pagar"] = a_pagar(tx, app, clinica, &v, l).await?;
    Ok(Some((v.apelido, j)))
}

/// Pagar a própria consulta pelo link: a clínica liga, e só vale no horário que está de pé.
async fn paga_sozinho(app: &App, clinica: &Clinica, v: &Vez) -> Resposta<bool> {
    let ajustes = app.ajustes(clinica.id).await?;
    Ok(v.situacao != "cancelado"
        && modulos::acha("pix_consulta").is_some_and(|m| modulos::funciona(&ajustes, m)))
}

/// A conta da visita, ou nulo.
pub async fn a_pagar(tx: &mut Tx, app: &App, clinica: &Clinica, v: &Vez, l: &Aberto) -> Resposta<Value> {
    if !paga_sozinho(app, clinica, v).await? {
        return Ok(Value::Null);
    }
    Ok(financeiro::pix_da_visita(tx, &clinica.fuso, l.assunto_id).await?.unwrap_or(Value::Null))
}

/// `POST /p/pagar`: a pessoa quer pagar agora, e a cobrança desta visita nasce com o Pix pronto. O preço é o da
/// clínica. Quem confirma que o dinheiro entrou é a equipe, ou o extrato.
pub async fn paga(State(app): State<App>, b: Batida) -> Resposta<Json<Value>> {
    let (mut tx, l) = b.para_mudar(&app, &[Assunto::Chegada, Assunto::Preconsulta]).await?;
    let v = busca(&mut tx, &b.clinica, &l).await?.ok_or_else(|| l.fechado())?;
    if !paga_sozinho(&app, &b.clinica, &v).await? {
        return Err(Erro::ModuloDesligado);
    }
    let criou = sqlx::query_scalar("select criado_por from links where token_hash = $1")
        .bind(b.link_resumo().as_slice())
        .fetch_one(&mut *tx)
        .await?;
    let mut v =
        financeiro::paga_a_visita(&mut tx, b.clinica.id, &b.clinica.fuso, l.assunto_id, criou).await?;
    tx.commit().await?;
    financeiro::completa_o_pix(&app, b.clinica.id, &mut v).await?;
    Ok(Json(v))
}

/// Serve com o link de chegada e com o da pré-consulta, que termina em "já cheguei".
pub async fn chega(State(app): State<App>, b: Batida) -> Resposta<Json<Value>> {
    let (mut tx, l) = b.para_mudar(&app, &[Assunto::Chegada, Assunto::Preconsulta]).await?;
    // Quem chega pelo celular não tem cargo: basta o painel funcionar na clínica.
    let ajustes = app.ajustes(b.clinica.id).await?;
    let com_senha = modulos::acha("painel_chamada").is_some_and(|m| modulos::funciona(&ajustes, m));
    let mudou = sqlx::query_as::<_, Vez>(concat!(
        "with m as ( \
             update compromissos set situacao = 'chegou', chegou_em = now(), versao = versao + 1, \
                 senha = case when senha is null and $5 then proxima_senha(clinica_id, (now() at time zone $2)::date) else senha end \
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
    .bind(com_senha)
    .fetch_optional(&mut *tx)
    .await?;
    let v = match mudou {
        Some(v) => v,
        None => busca(&mut tx, &b.clinica, &l).await?.ok_or_else(|| l.fechado())?,
    };
    if v.situacao == "cancelado" {
        return Err(desmarcado());
    }
    // Já tinha chegado, por aqui ou pela recepção: devolve a mesma fila.
    if matches!(v.situacao.as_str(), "marcado" | "confirmado") {
        return Err(if v.e_hoje {
            Erro::VersaoAntiga
        } else {
            Erro::conflito("ainda_nao", "Avise a chegada no dia marcado.")
        });
    }
    tx.commit().await?;
    Ok(Json(v.json()))
}

pub fn passou() -> Erro {
    Erro::conflito("passou", "Este horário já passou. Fale com a clínica.")
}

fn desmarcado() -> Erro {
    Erro::conflito("desmarcado", "Este horário foi desmarcado. Fale com a clínica.")
}

#[derive(Deserialize)]
pub struct Atraso {
    /// Zero desfaz o aviso: a pessoa vai chegar na hora.
    minutos: i16,
}

/// "Vou me atrasar". Só no dia, e só enquanto a clínica ainda espera por ela.
pub async fn atrasa(State(app): State<App>, b: Batida, Corpo(p): Corpo<Atraso>) -> Resposta<Json<Value>> {
    let minutos = match p.minutos {
        0 => None,
        m @ 5..=90 => Some(m),
        _ => return Err(Erro::invalido("atraso_invalido", "Escolha de 5 a 90 minutos.")),
    };
    let (mut tx, l) = b.para_mudar(&app, &[Assunto::Chegada, Assunto::Preconsulta]).await?;
    let mudou = sqlx::query_as::<_, Vez>(concat!(
        "with m as ( \
             update compromissos set atraso_min = $5, versao = versao + 1 \
             where id = $1 and situacao in ('marcado', 'confirmado') and atraso_min is distinct from $5 \
                 and now() >= date_trunc('day', inicio at time zone $2) at time zone $2 \
                 and now() < inicio + interval '90 minutes' returning *), \
         hist as ( \
             insert into auditoria (clinica_id, id, acao, alvo, alvo_id, detalhe) \
             select $3, $4, 'avisou_atraso', 'compromisso', m.id, jsonb_build_object('por', 'celular', 'minutos', $5) \
             from m), \
         aviso as materialized (select avisa('compromisso', m.id, m.versao) as v from m) ",
        vez!("m"),
        "cross join aviso where aviso.v is not null"
    ))
    .bind(l.assunto_id)
    .bind(&b.clinica.fuso)
    .bind(b.clinica.id)
    .bind(novo_id())
    .bind(minutos)
    .fetch_optional(&mut *tx)
    .await?;
    let v = match mudou {
        Some(v) => v,
        None => busca(&mut tx, &b.clinica, &l).await?.ok_or_else(|| l.fechado())?,
    };
    if v.situacao == "cancelado" {
        return Err(desmarcado());
    }
    if v.atraso_min != minutos {
        return Err(if v.e_hoje {
            passou()
        } else {
            Erro::conflito("ainda_nao", "Avise o atraso no dia marcado.")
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
            motivo: None,
            inicio: agora + Duration::minutes(10),
            chegou_em: Some(agora),
            atraso_min: None,
            profissional: String::new(),
            tipo: String::new(),
            duracao_min: 30,
            preparo: None,
            e_hoje: true,
            agora,
            livre_em: livre.map(|m| agora + Duration::minutes(m)),
            na_frente: 0,
            minutos_na_frente: minutos,
            minutos_antes: minutos,
            chamado_em: None,
            chamado_para: None,
            casa_areas: vec![],
            jeito: "equipe".into(),
            area_dita: None,
            conselho: None,
            por_video: false,
            tutor: None,
        }
    }

    /// O dia tem de entrar na busca do índice. Se virar filtro, a clínica inteira é lida a cada volta do celular.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn a_fila_procura_pelo_dia(dono: sqlx::PgPool) {
        let mut tx = dono.begin().await.unwrap();
        sqlx::raw_sql(
            "set local role silvea_app; set local enable_seqscan = off; set local enable_bitmapscan = off",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        let plano: Vec<String> =
            sqlx::query_scalar(concat!("explain (costs off) ", vez!("compromissos"), "where c.id = $1"))
                .bind(novo_id())
                .bind("America/Sao_Paulo")
                .fetch_all(&mut *tx)
                .await
                .unwrap();
        let busca =
            |l: &String| l.contains("Index Cond") && l.contains("inicio >= ") && l.contains("inicio < ");
        assert!(plano.iter().any(busca), "{}", plano.join("\n"));
    }

    #[test]
    fn so_diz_que_a_casa_atrasou_quando_sabe() {
        assert_eq!(atraso_da_casa(&vez(None, 60)), None, "ninguém em atendimento: não dá para saber");
        assert_eq!(atraso_da_casa(&vez(Some(15), 0)), None, "cinco minutos não é atraso");
        assert_eq!(atraso_da_casa(&vez(Some(20), 18)), Some(25), "arredonda para baixo, de cinco em cinco");
        let longe = Vez { inicio: OffsetDateTime::UNIX_EPOCH + Duration::hours(4), ..vez(Some(400), 0) };
        assert_eq!(atraso_da_casa(&longe), None, "até lá muda tudo");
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
