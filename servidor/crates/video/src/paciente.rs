//! O lado do paciente. Quem confere o link e a pessoa é a porta dos documentos, no programa; aqui chega só o horário
//! que o link abriu.

use axum::response::Response;
use nucleo::{App, Erro, Resposta, auditoria::registra_de, banco::Tx, clinica::Clinica, modulos, novo_id};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

pub use crate::espera::Manda as Recados;
use crate::{
    MODULO,
    equipe::ultimo,
    espera::{self, Falante, Ouve, exige_dentro, le_passe, novo_passe},
    rele,
    sala::{self, Horario, Lado, Sala},
    termo::hexa,
};

/// Um celular com o link certo, já conferido.
pub struct Visita<'a> {
    pub clinica: &'a Clinica,
    pub compromisso: Uuid,
    pub link: &'a [u8; 32],
}

async fn ligado(app: &App, c: &Clinica) -> Resposta<bool> {
    let a = app.ajustes(c.id).await?;
    Ok(modulos::acha(MODULO).is_some_and(|m| modulos::funciona(&a, m)))
}

/// Sem o módulo, ou num horário que não é por vídeo, a tela do paciente continua a de sempre.
async fn vale(app: &App, c: &Clinica, h: &Horario) -> Resposta<bool> {
    Ok(h.por_video && h.cabe() && ligado(app, c).await?)
}

/// O que mostrar antes de entrar: quando abre, o termo, e se já há alguém esperando.
pub async fn situacao(app: &App, mut tx: Tx, v: &Visita<'_>) -> Resposta<Value> {
    let h = sala::horario(&mut tx, v.compromisso).await?.ok_or(Erro::NaoEncontrado)?;
    let salas = sala::todas(&mut tx, v.compromisso).await?;
    tx.commit().await?;
    let ultima = salas.last();
    // Quem atende pode abrir a sala num horário que não estava marcado como vídeo.
    let aberta = ultima.is_some_and(|x| x.encerrado_em.is_none());
    if !(vale(app, v.clinica, &h).await? || (aberta && h.cabe() && ligado(app, v.clinica).await?)) {
        return Ok(json!({ "ligado": false }));
    }
    let mut j = h.json();
    j["ligado"] = json!(true);
    j["termo"] = h.termo(v.clinica).na_tela();
    j["sala"] = json!(ultima.map(Sala::json));
    j["rele"] = json!(app.config.rele.is_some());
    Ok(j)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entrada {
    /// O resumo do termo que apareceu na tela: se o texto mudou no meio, a pessoa lê de novo.
    termo: String,
    aceito: bool,
    lugar: String,
}

pub async fn entra(app: &App, mut tx: Tx, v: &Visita<'_>, e: Entrada) -> Resposta<Value> {
    let lugar = e.lugar.replace('\0', "").split_whitespace().collect::<Vec<_>>().join(" ");
    if !(2..=120).contains(&lugar.chars().count()) {
        return Err(Erro::invalido("falta_lugar", "Diga a cidade e o bairro em que você está agora."));
    }
    if !e.aceito {
        return Err(Erro::invalido("falta_aceite", "Para entrar no vídeo, é preciso ler e aceitar."));
    }
    // A mesma fila de quem atende: os dois entrando juntos caem na mesma sala.
    sqlx::query("select 1 from compromissos where id = $1 for no key update")
        .bind(v.compromisso)
        .execute(&mut *tx)
        .await?;
    let h = sala::horario(&mut tx, v.compromisso).await?.ok_or(Erro::NaoEncontrado)?;
    let antes = sala::todas(&mut tx, v.compromisso).await?;
    let aberta = antes.iter().find(|x| x.encerrado_em.is_none());
    if !(vale(app, v.clinica, &h).await? || (aberta.is_some() && h.cabe() && ligado(app, v.clinica).await?)) {
        return Err(Erro::ModuloDesligado);
    }
    h.janela().exige()?;
    if !matches!(h.situacao.as_str(), "chegou" | "atendimento") {
        return Err(Erro::conflito("chegue_antes", "Avise que você está aqui antes de entrar no vídeo."));
    }
    // Encerrada, só quem atende abre de novo.
    if aberta.is_none() && !antes.is_empty() {
        return Err(espera::encerrado());
    }
    let termo = h.termo(v.clinica);
    let resumo = termo.resumo();
    let passe = novo_passe()?;
    let id = aberta.map_or_else(novo_id, |x| x.id);
    let aceitou_agora = aberta.is_none_or(|x| x.aceito_em.is_none());
    if aceitou_agora && hexa(&resumo) != e.termo {
        return Err(Erro::conflito(
            "termo_mudou",
            "O texto mudou enquanto você lia. Leia de novo antes de entrar.",
        ));
    }
    let s: Sala = sqlx::query_as(concat!(
        "insert into videos as v (clinica_id, id, compromisso_id, paciente_id, termo, termo_hash, aceito_em, link_hash, lugar, \
             passe_paciente, visto_paciente) \
         values ($1, $2, $3, $4, $5, $6, now(), $7, $8, $9, now()) \
         on conflict (clinica_id, id) do update set passe_paciente = excluded.passe_paciente, visto_paciente = now(), \
             termo = coalesce(v.termo, excluded.termo), termo_hash = coalesce(v.termo_hash, excluded.termo_hash), \
             aceito_em = coalesce(v.aceito_em, excluded.aceito_em), link_hash = coalesce(v.link_hash, excluded.link_hash), \
             lugar = coalesce(v.lugar, excluded.lugar), versao = v.versao + 1 returning ",
        sala::sala!()
    ))
    .bind(v.clinica.id)
    .bind(id)
    .bind(v.compromisso)
    .bind(h.paciente_id)
    .bind(termo.texto())
    .bind(resumo.as_slice())
    .bind(v.link.as_slice())
    .bind(&lugar)
    .bind(passe.resumo.as_slice())
    .fetch_one(&mut *tx)
    .await?;
    if aceitou_agora {
        let d = Some(json!({ "sala": id, "termo": hexa(&resumo) }));
        registra_de(&mut tx, v.clinica.id, None, "aceitou_video", "compromisso", Some(v.compromisso), d)
            .await?;
    }
    let depois = ultimo(&mut tx, id).await?;
    tx.commit().await?;
    Ok(
        json!({ "sala": s.json(), "passe": passe.claro, "depois": depois, "caminhos": rele::caminhos(app, id)? }),
    )
}

/// A sala aberta deste link. O paciente nunca diz o número dela: só há uma.
async fn falante(tx: &mut Tx, v: &Visita<'_>, passe: &str) -> Resposta<Falante> {
    let sala: Option<Uuid> =
        sqlx::query_scalar("select id from videos where compromisso_id = $1 and encerrado_em is null")
            .bind(v.compromisso)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(Falante {
        clinica: v.clinica.id,
        sala: sala.ok_or_else(espera::encerrado)?,
        lado: Lado::Paciente,
        passe: le_passe(passe)?,
    })
}

pub async fn manda(app: &App, mut tx: Tx, v: &Visita<'_>, r: Recados) -> Resposta<()> {
    let f = falante(&mut tx, v, &r.passe).await?;
    tx.commit().await?;
    espera::manda(app, &f, r.sinais).await
}

pub async fn ouve(app: App, mut tx: Tx, v: &Visita<'_>, o: Ouve) -> Resposta<Response> {
    let f = falante(&mut tx, v, &o.passe).await?;
    tx.commit().await?;
    espera::ouve(app, f, o).await
}

/// "Pode guardar esta foto": o sim é a uma foto, com o número dela, e nunca a todas.
pub async fn autoriza_foto(mut tx: Tx, v: &Visita<'_>, passe: &str, foto: Uuid) -> Resposta<Value> {
    let f = falante(&mut tx, v, passe).await?;
    let s = exige_dentro(&mut tx, &f).await?;
    if s.comecou_em.is_none() {
        return Err(Erro::conflito("nao_comecou", "A conversa ainda não começou."));
    }
    if s.fotos.as_array().is_some_and(|l| l.len() >= 20) {
        return Err(Erro::conflito("fotos_demais", "Já são 20 fotos nesta conversa."));
    }
    let s: Sala = sqlx::query_as(concat!(
        "update videos set fotos = case when fotos @> jsonb_build_array(jsonb_build_object('id', $2::text)) then fotos \
             else fotos || jsonb_build_array(jsonb_build_object('id', $2::text, 'em', now())) end, versao = versao + 1 \
         where id = $1 returning ",
        sala::sala!()
    ))
    .bind(f.sala)
    .bind(foto)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(s.json())
}

/// Fechou a tela ou quis parar. A sala continua para ele voltar, e quem atende fica sabendo na hora.
pub async fn sai(mut tx: Tx, v: &Visita<'_>, passe: &str) -> Resposta<()> {
    let f = falante(&mut tx, v, passe).await?;
    exige_dentro(&mut tx, &f).await?;
    sqlx::query("update videos set visto_paciente = null, versao = versao + 1 where id = $1")
        .bind(f.sala)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
