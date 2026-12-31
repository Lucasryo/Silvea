//! A vaga que não se perde. Ela nasce no banco, quando alguém sai de um horário dos próximos dias, e fica à vista de
//! toda a equipe até ser preenchida, fechada ou passar. Se tem gente no lugar, quem diz é a própria agenda.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::{
    confirmacoes::{aceita_mensagem, nao_quer},
    tipos::{Hora, Mudanca, registra_e_avisa, texto, traduz},
};

#[derive(Serialize, FromRow)]
pub struct Aberta {
    id: Uuid,
    profissional_id: Uuid,
    sala_id: Option<Uuid>,
    inicio: Hora,
    fim: Hora,
    /// De quem era: `{compromisso_id, paciente_id, nome, tipo_id, desmarcou}`.
    de: Jsonb<Value>,
    /// Quem está cuidando dela: `{id, nome}`.
    dono: Option<Jsonb<Value>>,
    situacao: String,
    criada_em: Hora,
    versao: i32,
    /// Quem já foi chamado nesta rodada, na ordem.
    chamados: Jsonb<Value>,
}

macro_rules! vaga {
    ($($onde:expr),*) => {
        concat!(
            "select v.id, v.profissional_id, v.sala_id, v.inicio, v.fim, v.situacao, v.criada_em, v.versao, \
               jsonb_build_object('compromisso_id', c.id, 'paciente_id', c.paciente_id, 'nome', coalesce(p.nome_social, p.nome), \
                                  'tipo_id', c.tipo_id, 'desmarcou', c.situacao = 'cancelado') as de, \
               case when v.dono is not null then jsonb_build_object('id', v.dono, 'nome', (select u.nome from usuarios u where u.id = v.dono)) end as dono, \
               coalesce((select jsonb_agg(jsonb_build_object('id', h.id, 'paciente', jsonb_build_object('id', h.paciente_id, 'nome', coalesce(q.nome_social, q.nome)), \
                          'espera_id', h.espera_id, 'por', h.por, 'quem', (select u.nome from usuarios u where u.id = h.usuario_id), \
                          'chamado_em', h.chamado_em, 'responder_ate', h.responder_ate, 'resposta', h.resposta, 'versao', h.versao) order by h.chamado_em) \
                         from vaga_chamados h join pacientes q on q.clinica_id = h.clinica_id and q.id = h.paciente_id \
                         where h.clinica_id = v.clinica_id and h.vaga_id = v.id and h.chamado_em >= v.criada_em), '[]') as chamados \
             from vagas_abertas v join compromissos c on c.clinica_id = v.clinica_id and c.id = v.compromisso_id \
             join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id where ",
            $($onde),*
        )
    };
}

/// Livre de verdade: ninguém entrou no lugar, ninguém fechou o horário, e quem atende e a clínica estão abertos
/// nele. É a mesma conta de `GET /agenda/vagas`: a vaga que a lista mostra é a que dá para marcar.
/// O `offset 0` é a regra 10 do banco em `docs/OTIMIZACAO.md`: sem ele, cada vaga lê todo o passado da agenda.
macro_rules! ainda_livre {
    () => {
        "v.situacao = 'aberta' and v.inicio > now() \
         and not exists (select 1 from (select v.inicio - interval '12 hours' as de offset 0) d join compromissos o on o.inicio > d.de \
               where o.clinica_id = v.clinica_id and o.profissional_id = v.profissional_id \
                 and o.inicio < v.fim and o.fim > v.inicio and o.situacao not in ('cancelado','faltou')) \
         and not exists (select 1 from bloqueios b where b.clinica_id = v.clinica_id and b.inicio < v.fim and b.fim > v.inicio \
               and (b.profissional_id = v.profissional_id or b.sala_id = v.sala_id or (b.profissional_id is null and b.sala_id is null))) \
         and exists (select 1 from expedientes e left join horarios_clinica h on h.clinica_id = e.clinica_id and h.dia = e.dia \
               cross join lateral (select v.inicio at time zone $1 as i, extract(epoch from v.fim - v.inicio)::int / 60 as dura) x \
               cross join lateral (select extract(hour from x.i)::int * 60 + extract(minute from x.i)::int as m) y \
               where e.clinica_id = v.clinica_id and e.profissional_id = v.profissional_id and e.dia = extract(dow from x.i)::int \
                 and y.m >= greatest(e.de_min, coalesce(h.de_min, 0)) and y.m + x.dura <= least(e.ate_min, coalesce(h.ate_min, 1440)) \
                 and (h.dia is not null or not exists (select 1 from horarios_clinica z where z.clinica_id = v.clinica_id)))"
    };
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Aberta> = sqlx::query_as(vaga!(ainda_livre!(), " order by v.inicio, v.id limit 60"))
        .bind(&s.clinica.fuso)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

async fn uma(tx: &mut Tx, id: Uuid) -> Resposta<Aberta> {
    sqlx::query_as(vaga!("v.id = $1")).bind(id).fetch_optional(&mut **tx).await?.ok_or(Erro::NaoEncontrado)
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Faz {
    Pega,
    Solta,
    Fecha,
}

#[derive(Deserialize)]
pub struct Cuidar {
    versao: i32,
    faz: Faz,
    /// Por que fechou sem preencher.
    motivo: Option<String>,
}

pub async fn cuida(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Cuidar>,
) -> Resposta<Json<Aberta>> {
    s.exige(Permissao::EditarAgenda)?;
    let motivo = texto(c.motivo, 200, "Motivo")?;
    let (acao, dono, situacao) = match c.faz {
        Faz::Pega => ("pegou", Some(s.usuario), "aberta"),
        Faz::Solta => ("soltou", None, "aberta"),
        Faz::Fecha => ("fechou", Some(s.usuario), "fechada"),
    };
    let mut tx = app.tx(&s).await?;
    let versao: Option<i32> = sqlx::query_scalar(
        "update vagas_abertas set dono = $3, situacao = $4, motivo = $5, versao = versao + 1 \
         where id = $1 and versao = $2 and situacao = 'aberta' returning versao",
    )
    .bind(id)
    .bind(c.versao)
    .bind(dono)
    .bind(situacao)
    .bind(&motivo)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(versao) = versao else {
        let v = uma(&mut tx, id).await?;
        return Err(if v.versao == c.versao {
            Erro::conflito("passo_invalido", "Esta vaga já foi fechada.")
        } else {
            Erro::VersaoAntiga
        });
    };
    let m = Mudanca { acao, alvo: "vaga", id, versao, detalhe: json!({ "motivo": motivo }), avisa: true };
    registra_e_avisa(&mut tx, &s, m).await?;
    let v = uma(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Por {
    Mensagem,
    Ligacao,
}

#[derive(Deserialize)]
pub struct Chamar {
    id: Option<Uuid>,
    paciente_id: Uuid,
    espera_id: Option<Uuid>,
    por: Por,
    /// Quanto tempo a vaga espera por esta pessoa.
    minutos: i32,
}

pub async fn chama(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(vaga): Caminho<Uuid>,
    Corpo(c): Corpo<Chamar>,
) -> Resposta<(StatusCode, Json<Aberta>)> {
    s.exige(Permissao::EditarAgenda)?;
    if !(5..=2880).contains(&c.minutos) {
        return Err(Erro::invalido("prazo_invalido", "O prazo vai de 5 minutos a 2 dias."));
    }
    let id = c.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let antes = uma(&mut tx, vaga).await?;
    let livre: bool = sqlx::query_scalar(concat!(
        "select exists (select 1 from vagas_abertas v where v.id = $2 and ",
        ainda_livre!(),
        ")"
    ))
    .bind(&s.clinica.fuso)
    .bind(vaga)
    .fetch_one(&mut *tx)
    .await?;
    if !livre {
        return Err(Erro::conflito("vaga_preenchida", "Esta vaga já foi preenchida ou fechada."));
    }
    if c.por == Por::Mensagem && !aceita_mensagem(&mut tx, c.paciente_id).await? {
        return Err(nao_quer());
    }
    // A vaga abriu de novo e o chamado da outra rodada ficou sem resposta: é a mesma pessoa chamada outra vez.
    let de_novo = sqlx::query(
        "update vaga_chamados h set chamado_em = now(), espera_id = $4, usuario_id = $5, por = $6, versao = h.versao + 1, \
             responder_ate = least(now() + make_interval(mins => $7), v.inicio) \
         from vagas_abertas v where v.id = $1 and h.vaga_id = v.id and h.paciente_id = $2 and h.resposta is null \
           and h.chamado_em < v.criada_em and h.id <> $3",
    )
    .bind(vaga)
    .bind(c.paciente_id)
    .bind(id)
    .bind(c.espera_id)
    .bind(s.usuario)
    .bind(c.por)
    .bind(c.minutos)
    .execute(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?
    .rows_affected()
        > 0;
    let novo = sqlx::query(
        "insert into vaga_chamados (clinica_id, id, vaga_id, paciente_id, espera_id, usuario_id, por, responder_ate) \
         select $1, $2, $3, $4, $5, $6, $7, least(now() + make_interval(mins => $8), $9) where not $10 \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(vaga)
    .bind(c.paciente_id)
    .bind(c.espera_id)
    .bind(s.usuario)
    .bind(c.por)
    .bind(c.minutos)
    .bind(antes.inicio)
    .bind(de_novo)
    .execute(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    if de_novo || novo.rows_affected() > 0 {
        let detalhe = json!({ "paciente_id": c.paciente_id, "por": c.por });
        let m =
            Mudanca { acao: "chamou", alvo: "vaga", id: vaga, versao: antes.versao, detalhe, avisa: true };
        registra_e_avisa(&mut tx, &s, m).await?;
        // Quem chamou primeiro passa a cuidar dela.
        sqlx::query("update vagas_abertas set dono = $2, versao = versao + 1 where id = $1 and dono is null")
            .bind(vaga)
            .bind(s.usuario)
            .execute(&mut *tx)
            .await?;
    }
    let v = uma(&mut tx, vaga).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Clone, Copy, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Disse {
    Quer,
    Recusou,
}

#[derive(Deserialize)]
pub struct Responder {
    versao: i32,
    resposta: Disse,
}

pub async fn responde(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(r): Corpo<Responder>,
) -> Resposta<Json<Aberta>> {
    s.exige(Permissao::EditarAgenda)?;
    let mut tx = app.tx(&s).await?;
    let vaga: Option<Uuid> = sqlx::query_scalar(
        "update vaga_chamados set resposta = $3, versao = versao + 1 where id = $1 and versao = $2 returning vaga_id",
    )
    .bind(id)
    .bind(r.versao)
    .bind(r.resposta)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(vaga) = vaga else {
        let existe: bool = sqlx::query_scalar("select exists (select 1 from vaga_chamados where id = $1)")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        return Err(if existe { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    };
    let v = uma(&mut tx, vaga).await?;
    let detalhe = json!({ "chamado_id": id, "resposta": r.resposta });
    let m = Mudanca { acao: "respondeu", alvo: "vaga", id: vaga, versao: v.versao, detalhe, avisa: true };
    registra_e_avisa(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(Json(v))
}
