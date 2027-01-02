//! O que o prontuário mostra na ficha do paciente: linha do tempo e alergias.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, areas, auditoria,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{OffsetDateTime, macros::datetime, serde::rfc3339};
use uuid::Uuid;

use crate::{
    atendimentos::id_repetido,
    avisos::{contadas_de, marca_desconhecidas, perguntou_de},
    catalogo, leitura,
    passado::Passado,
    texto::{aceita, aceita_opcional, primeira_linha},
};

const PAGINA: usize = 30;

#[derive(Deserialize)]
pub struct Pagina {
    pub cursor: Option<String>,
    /// Só o que foi marcado como escrito no prontuário errado. Sem isto, ele não aparece.
    #[serde(default)]
    pub enganos: bool,
}

/// Cursor: microssegundos e id do último que apareceu. Sem ele, começa do mais novo.
pub fn le_cursor(c: Option<&str>) -> Resposta<(OffsetDateTime, Uuid)> {
    let Some(c) = c.filter(|c| !c.is_empty()) else {
        return Ok((datetime!(9999-12-31 0:00 UTC), Uuid::max()));
    };
    c.split_once('_')
        .and_then(|(q, id)| {
            let q = OffsetDateTime::from_unix_timestamp_nanos(q.parse::<i64>().ok()? as i128 * 1000).ok()?;
            Some((q, id.parse().ok()?))
        })
        .ok_or_else(|| Erro::invalido("pedido_invalido", "O endereço veio incompleto."))
}

pub fn cursor(quando: OffsetDateTime, id: Uuid) -> String {
    format!("{}_{}", quando.unix_timestamp_nanos() / 1000, id.simple())
}

#[derive(sqlx::FromRow)]
struct LinhaTempo {
    tipo: Option<String>,
    id: Option<Uuid>,
    quando: Option<OffsetDateTime>,
    profissional: Option<String>,
    comeco: Option<String>,
    situacao: Option<String>,
    /// O que veio de outro sistema: quem escreveu lá, a data com as letras de lá e o título.
    autor: Option<String>,
    escrito: Option<String>,
    titulo: Option<String>,
}

#[derive(Serialize)]
struct Ponto {
    tipo: String,
    id: Uuid,
    #[serde(with = "rfc3339")]
    quando: OffsetDateTime,
    profissional: String,
    resumo: String,
    situacao: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    escrito: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    titulo: Option<String>,
}

pub async fn linha(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(p): Busca<Pagina>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    let (quando, ultimo) = le_cursor(p.cursor.as_deref())?;
    let leitura = leitura::comeca(&s, id).await;
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    // Cada lado traz só uma página pelo índice; a soma corta de novo. Paciente sem nada vem com uma linha vazia.
    let linhas = sqlx::query_as::<_, LinhaTempo>(
        "select l.tipo, l.id, l.quando, f.nome as profissional, l.comeco, l.situacao, l.autor, l.escrito, l.titulo, \
             case when $5 then anota_leitura($6, p.id) end as anotou \
         from pacientes p left join lateral ( \
             (select 'atendimento' as tipo, a.id, a.comecou_em as quando, a.profissional_id, \
                  left(a.texto, 600) as comeco, a.situacao, null::text as autor, null::text as escrito, null::text as titulo \
              from atendimentos a where a.paciente_id = $1 and (a.comecou_em, a.id) < ($2, $3) \
                  and (a.enganado_em is not null) = $7 and (a.profissional_id = any($8)) is not true \
              order by a.comecou_em desc, a.id desc limit $4) \
             union all \
             (select case when r.cuidado then 'prescricao' else 'receita' end, r.id, r.criada_em, r.profissional_id, \
                  (select string_agg(i ->> 'nome', ', ') from jsonb_array_elements(r.itens) i), r.situacao, null, null, null \
              from receitas r where r.paciente_id = $1 and (r.criada_em, r.id) < ($2, $3) and not $7 \
                  and (r.profissional_id = any($8)) is not true \
              order by r.criada_em desc, r.id desc limit $4) \
             union all \
             (select 'trazido', t.id, t.quando, null, left(t.texto, 600), t.tipo, t.autor, t.quando_texto, t.titulo \
              from trazidos t where t.paciente_id = $1 and (t.quando, t.id) < ($2, $3) and not $7 and t.tipo <> 'cadastro' \
              order by t.quando desc, t.id desc limit $4) \
             order by quando desc, id desc limit $4) l on true \
         left join profissionais f on f.id = l.profissional_id \
         where p.id = $1 order by l.quando desc, l.id desc",
    )
    .bind(id)
    .bind(quando)
    .bind(ultimo)
    .bind(i64::try_from(PAGINA + 1).unwrap_or(31))
    .bind(leitura.nova)
    .bind(s.usuario)
    .bind(p.enganos)
    .bind(outra.profissionais)
    .fetch_all(&mut *tx)
    .await?;
    if linhas.is_empty() {
        return Err(Erro::NaoEncontrado);
    }
    leitura.fecha(tx).await?;
    let mut itens: Vec<Ponto> = linhas
        .into_iter()
        .filter_map(|l| {
            Some(Ponto {
                tipo: l.tipo?,
                id: l.id?,
                quando: l.quando?,
                profissional: l.profissional.or(l.autor).unwrap_or_default(),
                resumo: primeira_linha(&l.comeco.unwrap_or_default()),
                situacao: l.situacao.unwrap_or_default(),
                escrito: l.escrito,
                titulo: l.titulo,
            })
        })
        .collect();
    let tem_mais = itens.len() > PAGINA;
    itens.truncate(PAGINA);
    let cursor = itens.last().filter(|_| tem_mais).map(|u| cursor(u.quando, u.id));
    Ok(Json(json!({ "itens": itens, "cursor": cursor })))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Alergia {
    id: Uuid,
    substancia: String,
    reacao: Option<String>,
    gravidade: String,
    #[serde(with = "rfc3339")]
    registrada_em: OffsetDateTime,
}

#[derive(Deserialize)]
pub struct NaConsulta {
    /// A consulta aberta na tela: o texto dela se lê em `/atendimentos/{id}/relido`, e não conta aqui.
    consulta: Option<Uuid>,
}

pub async fn alergias(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<NaConsulta>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    let catalogo = catalogo::do_banco(&app, &s).await?;
    let leitura = leitura::comeca(&s, id).await;
    let mut tx = app.tx(&s).await?;
    let (mut itens, perguntada, contadas, _): (Value, Option<Value>, Value, Option<i32>) =
        sqlx::query_as(concat!(
            "select (select coalesce(jsonb_agg(jsonb_build_object('id', l.id, 'substancia', l.substancia, \
                 'reacao', l.reacao, 'gravidade', l.gravidade, 'registrada_em', l.registrada_em, \
                 'trazida', l.trazida_de is not null, 'conferida', l.conferida_em is not null) \
                 order by l.registrada_em), '[]') \
             from alergias l where l.paciente_id = p.id and l.retirada_em is null), ",
            perguntou_de!(),
            ", ",
            contadas_de!("p.id"),
            ", case when $2 then anota_leitura($3, p.id) end from pacientes p where p.id = $1",
        ))
        .bind(id)
        .bind(leitura.nova)
        .bind(s.usuario)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let p = Passado::le(&mut tx, &s, &catalogo, id, q.consulta, &outra).await?;
    leitura.fecha(tx).await?;
    marca_desconhecidas(&mut itens, &catalogo);
    Ok(Json(json!({ "itens": itens, "perguntada": perguntada, "contadas": contadas, "escritas": p.escritas,
        "negada_no_texto": p.nega })))
}

#[derive(Deserialize)]
pub struct NovaAlergia {
    id: Option<Uuid>,
    substancia: String,
    reacao: Option<String>,
    gravidade: Option<String>,
}

pub async fn registra_alergia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<NovaAlergia>,
) -> Resposta<(StatusCode, Json<Alergia>)> {
    s.exige_cuidado()?;
    let substancia = aceita(e.substancia, 120)?.trim().to_owned();
    if substancia.chars().count() < 2 {
        return Err(Erro::invalido("pedido_invalido", "Diga a que o paciente é alérgico."));
    }
    let reacao = aceita_opcional(e.reacao, 300)?;
    let gravidade = e.gravidade.unwrap_or_else(|| "desconhecida".into());
    if !["leve", "moderada", "grave", "desconhecida"].contains(&gravidade.as_str()) {
        return Err(Erro::invalido("pedido_invalido", "Escolha a gravidade."));
    }
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    // Conflito só pela chave é o mesmo pedido de novo. A mesma substância já ativa cai no índice `alergia_ativa`.
    let nova = sqlx::query_as::<_, Alergia>(
        "with nova as ( \
             insert into alergias (clinica_id, id, paciente_id, substancia, reacao, gravidade, registrada_por) \
             select $1, $2, p.id, $4, $5, $6, $7 from pacientes p where p.id = $3 \
             on conflict (clinica_id, id) do nothing returning *), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
             select $1, $8, $7, 'registrou_alergia', 'paciente', $3, jsonb_build_object('alergia', nova.id) from nova) \
         select id, substancia, reacao, gravidade, registrada_em from nova \
         union all select id, substancia, reacao, gravidade, registrada_em from alergias where id = $2 and paciente_id = $3",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(&substancia)
    .bind(reacao)
    .bind(gravidade)
    .bind(s.usuario)
    .bind(novo_id())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| {
        let e = Erro::from(e);
        if e.regra() == Some("alergia_ativa") {
            Erro::conflito("alergia_repetida", "Esta alergia já está registrada.")
        } else {
            e
        }
    })?;
    let Some(a) = nova else { return Err(existe_paciente(&mut tx, paciente).await?) };
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(a)))
}

/// Nada foi gravado: ou o paciente não é daqui, ou o id já é de outro registro.
async fn existe_paciente(tx: &mut nucleo::banco::Tx, paciente: Uuid) -> Resposta<Erro> {
    let existe: bool = sqlx::query_scalar("select exists (select from pacientes where id = $1)")
        .bind(paciente)
        .fetch_one(&mut **tx)
        .await?;
    Ok(if existe { id_repetido() } else { Erro::NaoEncontrado })
}

/// "Perguntei, e não tem": fica com quem e quando. Vale até alguém registrar uma alergia.
pub async fn sem_alergia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    s.exige_cuidado()?;
    let mut tx = app.tx(&s).await?;
    let tem: bool = sqlx::query_scalar(
        "select exists (select from alergias a where a.paciente_id = p.id and a.retirada_em is null) \
         from pacientes p where p.id = $1 for update of p",
    )
    .bind(paciente)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if tem {
        return Err(Erro::conflito(
            "tem_alergia",
            "Há alergia registrada. Se foi engano, retire antes, com o motivo.",
        ));
    }
    auditoria::registra(&mut tx, &s, "perguntou_alergia", "paciente", Some(paciente), None).await?;
    sqlx::query(
        "update pacientes set alergia_perguntada_em = now(), alergia_perguntada_por = $2 where id = $1",
    )
    .bind(paciente)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Retirada {
    motivo: String,
}

pub async fn retira_alergia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((paciente, id)): Caminho<(Uuid, Uuid)>,
    Corpo(e): Corpo<Retirada>,
) -> Resposta<StatusCode> {
    s.exige_cuidado()?;
    let motivo = aceita(e.motivo, 300)?.trim().to_owned();
    if motivo.chars().count() < 3 {
        return Err(Erro::invalido("falta_motivo", "Diga por que está retirando."));
    }
    let mut tx = app.tx(&s).await?;
    // Motivo fica na alergia, não no histórico geral: pode ter dado de saúde.
    let (retirou,): (bool,) = sqlx::query_as(
        "with tira as ( \
             update alergias set retirada_em = now(), retirada_motivo = $4 \
             where id = $3 and paciente_id = $2 and retirada_em is null returning id), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
             select $1, $5, $6, 'retirou_alergia', 'paciente', $2, jsonb_build_object('alergia', tira.id) from tira) \
         select exists (select from tira) from alergias where id = $3 and paciente_id = $2",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .bind(id)
    .bind(motivo)
    .bind(novo_id())
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    if retirou {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(Erro::conflito("ja_retirada", "Esta alergia já tinha sido retirada."))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cursor_vai_e_volta_e_recusa_lixo() {
        let id = Uuid::from_u128(7);
        let (q, i) = le_cursor(Some(&format!("1797852000123456_{}", id.simple()))).unwrap();
        assert_eq!((q.unix_timestamp_nanos() / 1000, i), (1_797_852_000_123_456, id));
        assert_eq!(le_cursor(None).unwrap().1, Uuid::max());
        for c in [
            "x",
            "1_",
            "_1",
            "99999999999999999999_1",
            "9223372036854775807_00000000000000000000000000000007",
        ] {
            assert!(le_cursor(Some(c)).is_err(), "{c}");
        }
    }
}
