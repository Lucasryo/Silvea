//! A agenda para outros programas: ler, achar vaga, marcar, confirmar e desmarcar. O choque quem barra é o banco.

use axum::http::StatusCode;
use nucleo::{Erro, Resposta, banco::Tx, novo_id};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    Livre, Ped, Procura, anota_leitura, desde,
    pacientes::{self, Quem},
    pagina, periodo,
};
use crate::comum::{Hora, exige};

const PAGINA: usize = 100;
/// Bastam para duas semanas cheias de um profissional.
const LIVRES: usize = 300;

#[derive(FromRow)]
struct Horario {
    id: Uuid,
    inicio: Option<Hora>,
    fim: Option<Hora>,
    situacao: Option<String>,
    profissional_id: Option<Uuid>,
    tipo_id: Option<Uuid>,
    paciente_id: Option<Uuid>,
    paciente: Option<String>,
    telefone: Option<String>,
    versao: Option<i32>,
}
impl Horario {
    /// Observação, motivo e atraso ficam de fora: costumam dizer por que a pessoa vem.
    fn json(&self) -> Value {
        let (Some(paciente), Some(inicio)) = (self.paciente_id, self.inicio) else {
            return json!({ "id": self.id, "tirado": true });
        };
        let mut quem = json!({ "id": paciente });
        if self.paciente.is_some() {
            quem["nome"] = json!(self.paciente);
            quem["telefone"] = json!(self.telefone);
        }
        json!({ "id": self.id, "comeca_em": inicio, "termina_em": self.fim, "situacao": self.situacao,
            "profissional_id": self.profissional_id, "tipo_id": self.tipo_id, "paciente": quem, "versao": self.versao })
    }
}

/// `$2` diz se a chave também lê pacientes.
macro_rules! horario {
    ($de:literal) => {
        concat!(
            "select i.id, c.inicio, c.fim, c.situacao, c.profissional_id, c.tipo_id, c.paciente_id, \
                    case when $2 then coalesce(p.nome_social, p.nome) end as paciente, case when $2 then p.telefone end as telefone, c.versao \
             from ",
            $de,
            " left join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id "
        )
    };
}

async fn um(p: &Ped, tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    let le = p.chave.pode("pacientes.ler");
    let h: Horario = sqlx::query_as(horario!("(select $1::uuid as id) i join compromissos c on c.id = i.id"))
        .bind(id)
        .bind(le)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    if let Some(quem) = h.paciente_id.filter(|_| le) {
        anota_leitura(p, tx, &[quem]).await?;
    }
    Ok(h.json())
}

#[derive(Deserialize)]
struct Busca {
    profissional_id: Option<Uuid>,
    mudou_desde: Option<Hora>,
    cursor: Option<Uuid>,
}

pub async fn lista(p: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    let b: Busca = Ped::le(&p.busca)?;
    let le = p.chave.pode("pacientes.ler");
    let l: Vec<Horario> = if let Some(h) = b.mudou_desde {
        if p.busca.contains_key("de") || p.busca.contains_key("ate") {
            return Err(Erro::invalido(
                "periodo_e_mudou",
                "Mande de e ate, ou mudou_desde. Os dois juntos não.",
            ));
        }
        sqlx::query_as(concat!(
            "with i as (select distinct l.chave::uuid as id from passo_linhas l \
                        where l.passo_id >= $1 and l.tabela = 'compromissos' and ($3::uuid is null or l.chave::uuid > $3)) ",
            horario!("i left join compromissos c on c.id = i.id"),
            "where $4::uuid is null or c.profissional_id = $4 or c.id is null order by i.id limit 101"
        ))
        .bind(desde(h)?)
        .bind(le)
        .bind(b.cursor)
        .bind(b.profissional_id)
        .fetch_all(&mut **tx)
        .await?
    } else {
        let (de, ate) = periodo(&p.busca)?;
        sqlx::query_as(concat!(
            horario!("compromissos c cross join lateral (select c.id) i"),
            "where c.inicio >= greatest($1::date::timestamp at time zone $6, coalesce((select x.inicio from compromissos x where x.id = $3), '-infinity')) \
               and c.inicio < ($5::date + 1)::timestamp at time zone $6 \
               and ($3::uuid is null or (c.inicio, c.id) > (select x.inicio, x.id from compromissos x where x.id = $3)) \
               and ($4::uuid is null or c.profissional_id = $4) order by c.inicio, c.id limit 101"
        ))
        .bind(de)
        .bind(le)
        .bind(b.cursor)
        .bind(b.profissional_id)
        .bind(ate)
        .bind(&p.clinica.fuso)
        .fetch_all(&mut **tx)
        .await?
    };
    if le {
        let mut quem: Vec<Uuid> = l.iter().take(PAGINA).filter_map(|h| h.paciente_id).collect();
        quem.sort_unstable();
        quem.dedup();
        anota_leitura(p, tx, &quem).await?;
    }
    Ok((StatusCode::OK, pagina(l.iter().map(Horario::json).collect(), PAGINA)))
}

#[derive(Deserialize)]
struct Livres {
    tipo_id: Uuid,
    profissional_id: Option<Uuid>,
}

pub async fn livres(p: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    let b: Livres = Ped::le(&p.busca)?;
    let (de, ate) = periodo(&p.busca)?;
    let q = Procura {
        tipo_id: b.tipo_id,
        profissional_id: b.profissional_id,
        de,
        dias: i32::try_from((ate - de).whole_days()).unwrap_or(0) + 1,
        maximo: LIVRES,
    };
    let itens: Vec<Value> = (p.vagas)(tx, &p.clinica.fuso, q)
        .await?
        .iter()
        .map(|v| json!({ "profissional_id": v.profissional_id, "comeca_em": Hora(v.inicio), "termina_em": Hora(v.fim) }))
        .collect();
    Ok((StatusCode::OK, json!({ "itens": itens, "cursor": null })))
}

#[derive(Deserialize)]
struct Marca {
    paciente: Quem,
    tipo_id: Uuid,
    profissional_id: Uuid,
    comeca_em: Hora,
}

fn ocupado() -> Erro {
    Erro::conflito(
        "horario_ocupado",
        "Este horário não está mais livre. Peça os horários de novo e escolha outro.",
    )
}

/// Dois pedidos para a mesma vaga chegam juntos: a conta de vagas deixa os dois passarem, e o banco só aceita um.
fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some("sem_choque_profissional" | "sem_choque_sala" | "sem_choque_equipamento" | "bloqueado") => {
            ocupado()
        }
        _ => e,
    }
}

pub async fn marca(p: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    let m: Marca = Ped::le(&p.corpo)?;
    let (dia, abre): (time::Date, Option<bool>) = sqlx::query_as(
        "select ($1 at time zone $2)::date, (select t.online and t.ativo from tipos_atendimento t where t.id = $3)",
    )
    .bind(m.comeca_em)
    .bind(&p.clinica.fuso)
    .bind(m.tipo_id)
    .fetch_one(&mut **tx)
    .await?;
    if abre.is_none() {
        return Err(Erro::NaoEncontrado);
    }
    if abre == Some(false) {
        return Err(Erro::conflito("tipo_fechado", "A clínica não abriu este tipo para marcar por fora."));
    }
    let q = Procura {
        tipo_id: m.tipo_id,
        profissional_id: Some(m.profissional_id),
        de: dia,
        dias: 1,
        maximo: 288,
    };
    let v: Livre = (p.vagas)(tx, &p.clinica.fuso, q)
        .await?
        .into_iter()
        .find(|v| v.inicio == m.comeca_em.0)
        .ok_or_else(ocupado)?;
    let id = novo_id();
    // Antes de tudo o que muda: é esta linha que dá nome ao passo, e desfazer o horário leva junto a ficha criada com ele.
    anota(p, tx, "marcou_pela_ligacao", id, json!({})).await?;
    let paciente = pacientes::acha_ou_cria(p, tx, m.paciente).await?;
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, situacao, criado_por) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, 'marcado', $9)",
    )
    .bind(p.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(v.profissional_id)
    .bind(v.sala_id)
    .bind(m.tipo_id)
    .bind(Hora(v.inicio))
    .bind(Hora(v.fim))
    .bind(p.chave.criada_por)
    .execute(&mut **tx)
    .await
    .map_err(traduz)?;
    avisa(tx, id, 1).await?;
    Ok((StatusCode::CREATED, um(p, tx, id).await?))
}

/// O histórico diz qual chave foi. O motivo não vai: o banco já o guarda no horário.
async fn anota(p: &Ped, tx: &mut Tx, acao: &'static str, id: Uuid, mut detalhe: Value) -> Resposta<()> {
    detalhe["chave"] = p.chave.quem();
    nucleo::auditoria::registra_de(tx, p.clinica.id, None, acao, "compromisso", Some(id), Some(detalhe)).await
}

async fn avisa(tx: &mut Tx, id: Uuid, versao: i32) -> Resposta<()> {
    sqlx::query("select avisa('compromisso', $1, $2)").bind(id).bind(versao).execute(&mut **tx).await?;
    Ok(())
}

pub async fn confirma(p: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    muda(p, tx, "confirmou_pela_ligacao", "confirmado", None).await
}

pub async fn desmarca(p: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    let m = exige(p.corpo.get("motivo").and_then(Value::as_str).unwrap_or_default(), 3, 200, "Motivo")?;
    muda(p, tx, "cancelou_pela_ligacao", "cancelado", Some(m)).await
}

async fn muda(
    p: &Ped,
    tx: &mut Tx,
    acao: &'static str,
    para: &str,
    motivo: Option<String>,
) -> Resposta<(StatusCode, Value)> {
    let id = p.id()?;
    // Sem travar a linha: a agenda trava a clínica primeiro, e a ordem trocada pararia as duas. O `update` confere.
    let (de, inicio): (String, OffsetDateTime) =
        sqlx::query_as("select situacao, inicio from compromissos where id = $1")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    if de != para {
        if inicio <= OffsetDateTime::now_utc() {
            return Err(Erro::conflito("ja_passou", "Este horário já começou. Quem muda agora é a clínica."));
        }
        if !(de == "marcado" || (de == "confirmado" && para == "cancelado")) {
            return Err(Erro::conflito(
                "situacao",
                "Este horário já mudou na clínica. Leia de novo antes de mudar.",
            ));
        }
        anota(p, tx, acao, id, json!({ "de": de, "para": para })).await?;
        let versao: Option<i32> = sqlx::query_scalar(
            "update compromissos set situacao = $2, motivo = $3, motivo_id = null, versao = versao + 1 \
             where id = $1 and situacao = $4 and inicio > now() returning versao",
        )
        .bind(id)
        .bind(para)
        .bind(motivo)
        .bind(&de)
        .fetch_optional(&mut **tx)
        .await
        .map_err(traduz)?;
        avisa(tx, id, versao.ok_or(Erro::VersaoAntiga)?).await?;
    }
    Ok((StatusCode::OK, um(p, tx, id).await?))
}
