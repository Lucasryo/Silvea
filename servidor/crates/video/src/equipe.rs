//! O lado de quem atende. O vídeo é parte do atendimento aberto: abre dentro dele, e encerrar um não encerra o outro.

use axum::{Json, extract::State, http::StatusCode, response::Response};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, areas, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    MODULO, espera,
    espera::{Falante, Manda, Ouve, exige_dentro, le_passe, novo_passe},
    rele,
    sala::{self, Lado, Sala},
};

/// Os horários por vídeo de hoje, com quem já está esperando na sala. Diz só o horário: o nome a agenda já tem.
pub async fn do_dia(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerAgenda)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('compromisso_id', c.id, 'aceitou', v.aceito_em is not null, 'comecou', v.comecou_em is not null, \
             'na_sala', coalesce(v.encerrado_em is null and v.visto_paciente > now() - interval '40 seconds', false), \
             'acabou', v.encerrado_em is not null) \
         from compromissos c join tipos_atendimento t on t.id = c.tipo_id \
         left join lateral (select x.* from videos x where x.compromisso_id = c.id order by x.criado_em desc, x.id desc limit 1) v on true \
         where c.inicio >= date_trunc('day', now() at time zone $1) at time zone $1 \
             and c.inicio < (date_trunc('day', now() at time zone $1) + interval '1 day') at time zone $1 \
             and c.situacao not in ('cancelado', 'faltou') and (coalesce(c.por_video, t.por_video) or v.id is not null) \
         order by c.inicio, c.id limit 500",
    )
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

#[derive(sqlx::FromRow)]
struct Aberto {
    paciente_id: Uuid,
    profissional_id: Uuid,
    compromisso_id: Option<Uuid>,
    situacao: String,
    telefone: Option<String>,
    tutor: Option<String>,
}

async fn atendimento(tx: &mut Tx, id: Uuid) -> Resposta<Aberto> {
    sqlx::query_as(
        "select a.paciente_id, a.profissional_id, a.compromisso_id, a.situacao, p.telefone, \
                (select t.nome from animais n join tutores t on t.id = n.tutor_id where n.paciente_id = p.id) as tutor \
         from atendimentos a join pacientes p on p.id = a.paciente_id where a.id = $1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

/// O que a consulta mostra antes de abrir, e o que ficou no prontuário das conversas que já houve.
pub async fn le(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    let ligado = app.modulo_ligado(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let a = atendimento(&mut tx, id).await?;
    areas::de_outra(&mut tx, &s).await?.exige(Some(a.profissional_id))?;
    let Some(compromisso) = a.compromisso_id else {
        return Ok(Json(json!({ "cabe": false, "conversas": [] })));
    };
    let h = sala::horario(&mut tx, compromisso).await?.ok_or(Erro::NaoEncontrado)?;
    let salas = sala::todas(&mut tx, compromisso).await?;
    sqlx::query("select anota_leitura($1, $2)").bind(s.usuario).bind(a.paciente_id).execute(&mut *tx).await?;
    tx.commit().await?;
    let mut v = h.json();
    // O que já aconteceu é do prontuário, e continua legível com o módulo desligado.
    v["conversas"] = salas.iter().filter(|x| x.comecou_em.is_some()).map(Sala::no_prontuario).collect();
    v["cabe"] = json!(ligado && h.cabe());
    v["por_video"] = json!(h.por_video);
    v["sala"] = json!(salas.iter().find(|x| x.encerrado_em.is_none()).map(Sala::json));
    v["minha"] = json!(a.situacao == "aberto" && s.profissional == Some(a.profissional_id));
    v["falta_presencial"] = json!(h.falta_presencial());
    v["telefone"] = json!(a.telefone);
    v["tutor"] = json!(a.tutor);
    v["rele"] = json!(app.config.rele.is_some());
    Ok(Json(v))
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Abre {
    /// Só na veterinária: por que atender por vídeo um animal sem consulta presencial registrada aqui.
    excecao: Option<String>,
}

/// Abre a sala, ou volta para ela. Cada vez que alguém entra, o passe é outro: vale a última janela.
pub async fn abre(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Abre>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let profissional = s.exige_profissional()?;
    let mut tx = app.tx(&s).await?;
    let a = atendimento(&mut tx, id).await?;
    if a.profissional_id != profissional {
        return Err(Erro::SemAcesso);
    }
    if a.situacao != "aberto" {
        return Err(Erro::conflito("encerrado", "Este atendimento já foi encerrado. O vídeo não abre mais."));
    }
    let compromisso = a.compromisso_id.ok_or_else(|| {
        Erro::conflito(
            "sem_horario",
            "O vídeo pede um horário na agenda: é pelo link dele que a pessoa entra.",
        )
    })?;
    // A fila é o próprio horário: paciente e profissional entrando juntos não fazem duas salas.
    sqlx::query("select 1 from compromissos where id = $1 for no key update")
        .bind(compromisso)
        .execute(&mut *tx)
        .await?;
    let h = sala::horario(&mut tx, compromisso).await?.ok_or(Erro::NaoEncontrado)?;
    if !h.cabe() {
        return Err(Erro::conflito("nao_cabe", "O vídeo não faz parte do atendimento desta profissão."));
    }
    h.janela().exige()?;
    let antiga = sala::aberta(&mut tx, compromisso).await?;
    let excecao =
        e.excecao.as_deref().map(|t| t.replace('\0', "").trim().to_owned()).filter(|t| !t.is_empty());
    if excecao.as_ref().is_some_and(|t| !(10..=300).contains(&t.chars().count())) {
        return Err(Erro::invalido("excecao_invalida", "Escreva o motivo, de 10 a 300 letras."));
    }
    let tem = antiga.as_ref().is_some_and(|x| x.excecao.is_some()) || excecao.is_some();
    if h.falta_presencial() && !tem {
        return Err(Erro::conflito(
            "falta_presencial",
            "Não há consulta presencial deste animal aqui, e a regra do conselho pede uma antes do vídeo.",
        ));
    }
    let excecao = excecao.filter(|_| h.falta_presencial());
    let passe = novo_passe()?;
    let nova = antiga.is_none();
    let v: Sala = if let Some(x) = antiga {
        sqlx::query_as(concat!(
            "update videos set passe_equipe = $2, visto_equipe = now(), atendimento_id = $3, versao = versao + 1, \
                 excecao = coalesce(excecao, $4), excecao_por = case when excecao is null and $4::text is not null then $5 else excecao_por end \
             where id = $1 returning ",
            sala::sala!()
        ))
        .bind(x.id)
        .bind(passe.resumo.as_slice())
        .bind(id)
        .bind(&excecao)
        .bind(s.usuario)
        .fetch_one(&mut *tx)
        .await?
    } else {
        // Reaberta depois de encerrada por engano: o sim de há pouco continua valendo, com a hora em que foi dado.
        sqlx::query_as(concat!(
            "insert into videos (clinica_id, id, compromisso_id, paciente_id, atendimento_id, passe_equipe, visto_equipe, \
                 excecao, excecao_por, termo, termo_hash, aceito_em, link_hash, lugar) \
             select $1, $2, $3, $4, $5, $6, now(), coalesce($7, u.excecao), case when $7::text is null then u.excecao_por else $8 end, \
                 u.termo, u.termo_hash, u.aceito_em, u.link_hash, u.lugar \
             from (select 1) um left join lateral (select x.* from videos x where x.compromisso_id = $3 and x.aceito_em is not null \
                 order by x.criado_em desc, x.id desc limit 1) u on true returning ",
            sala::sala!()
        ))
        .bind(s.clinica.id)
        .bind(novo_id())
        .bind(compromisso)
        .bind(a.paciente_id)
        .bind(id)
        .bind(passe.resumo.as_slice())
        .bind(&excecao)
        .bind(s.usuario)
        .fetch_one(&mut *tx)
        .await?
    };
    if nova || excecao.is_some() {
        let d = json!({ "sala": v.id, "excecao": excecao.is_some() });
        auditoria::registra(&mut tx, &s, "abriu_video", "atendimento", Some(id), Some(d)).await?;
    }
    let depois = ultimo(&mut tx, v.id).await?;
    tx.commit().await?;
    let corpo = json!({ "sala": v.json(), "passe": passe.claro, "depois": depois, "caminhos": rele::caminhos(&app, v.id)? });
    Ok((if nova { StatusCode::CREATED } else { StatusCode::OK }, Json(corpo)))
}

/// Quem entra agora não lê os recados de antes: são de uma conexão que não existe mais.
pub async fn ultimo(tx: &mut Tx, sala: Uuid) -> Resposta<i64> {
    Ok(sqlx::query_scalar("select coalesce(max(n), 0) from video_sinais where video_id = $1")
        .bind(sala)
        .fetch_one(&mut **tx)
        .await?)
}

fn falante(s: &Sessao, sala: Uuid, passe: &str) -> Resposta<Falante> {
    s.exige(Permissao::EditarProntuario)?;
    s.exige_profissional()?;
    Ok(Falante { clinica: s.clinica.id, sala, lado: Lado::Equipe, passe: le_passe(passe)? })
}

pub async fn manda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Manda>,
) -> Resposta<StatusCode> {
    espera::manda(&app, &falante(&s, id, &m.passe)?, m.sinais).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn ouve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(o): Corpo<Ouve>,
) -> Resposta<Response> {
    let f = falante(&s, id, &o.passe)?;
    espera::ouve(app, f, o).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoPasse {
    passe: String,
}

/// A tela de quem atende viu a imagem ou ouviu o som do outro lado. Só a primeira vez conta.
pub async fn comecou(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(p): Corpo<SoPasse>,
) -> Resposta<Json<Value>> {
    let f = falante(&s, id, &p.passe)?;
    let mut tx = app.tx(&s).await?;
    let v = exige_dentro(&mut tx, &f).await?;
    if v.aceito_em.is_none() || !v.aqui(Lado::Paciente) {
        return Err(Erro::conflito("sem_paciente", "O paciente ainda não entrou."));
    }
    let v = if v.comecou_em.is_some() {
        v
    } else {
        sqlx::query_as::<_, Sala>(concat!(
            "update videos set comecou_em = now(), versao = versao + 1 where id = $1 returning ",
            sala::sala!()
        ))
        .bind(id)
        .fetch_one(&mut *tx)
        .await?
    };
    tx.commit().await?;
    Ok(Json(v.json()))
}

/// Encerrar de outra janela também vale: quem atende é dono da sala, com ou sem o passe na mão.
pub async fn encerra(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    let profissional = s.exige_profissional()?;
    let mut tx = app.tx(&s).await?;
    let (minha, vivo, atendimento): (bool, bool, Option<Uuid>) = sqlx::query_as(
        "select c.profissional_id = $2, v.encerrado_em is null, v.atendimento_id \
         from videos v join compromissos c on c.id = v.compromisso_id where v.id = $1 for update of v",
    )
    .bind(id)
    .bind(profissional)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if !minha {
        return Err(Erro::SemAcesso);
    }
    if vivo {
        sqlx::query(
            "update videos set encerrado_em = greatest(now(), comecou_em), encerrado_por = $2, encerrado_como = 'equipe', \
                 versao = versao + 1 where id = $1",
        )
        .bind(id)
        .bind(s.usuario)
        .execute(&mut *tx)
        .await?;
        let d = Some(json!({ "sala": id }));
        auditoria::registra(&mut tx, &s, "encerrou_video", "atendimento", atendimento, d).await?;
    }
    let v: Sala = sqlx::query_as(concat!("select ", sala::sala!(), " from videos where id = $1"))
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(v.json()))
}
