//! `/passos`: a história, a prévia e o sim.

use std::sync::Arc;

use axum::{Extension, Json, Router, extract::State, routing::get};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    Motor, Peso,
    plano::{self, Filtro, Previa},
};
use crate::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    erro::{Busca, Caminho, Corpo},
    eventos::Evento,
    sessao::Quem,
};

pub fn rotas(motor: Arc<Motor>) -> Router<App> {
    Router::new()
        .route("/passos", get(lista))
        .route("/passos/{id}/desfazer", get(previa_da_volta).post(desfaz))
        .route("/passos/{id}/refazer", get(previa_da_ida).post(refaz))
        .layer(Extension(motor))
}

#[derive(Deserialize)]
struct Procura {
    alvo_id: Option<Uuid>,
    compromisso_id: Option<Uuid>,
    paciente_id: Option<Uuid>,
    #[serde(default)]
    meus: bool,
    #[serde(default)]
    todos: bool,
    cursor: Option<Uuid>,
}

async fn lista(
    State(app): State<App>,
    Extension(motor): Extension<Arc<Motor>>,
    Quem(s): Quem,
    Busca(q): Busca<Procura>,
) -> Resposta<Json<Value>> {
    let f = match (q.compromisso_id.or(q.alvo_id).or(q.paciente_id), q.meus) {
        (Some(x), _) => Filtro::Sobre(x),
        (None, true) => Filtro::De(s.usuario),
        _ if q.todos => {
            s.exige(Permissao::DesfazerDosOutros)?;
            Filtro::Todos(s.clinica.id)
        }
        _ => return Err(Erro::invalido("pedido_invalido", "Diga de que horário, paciente ou lançamento.")),
    };
    if q.paciente_id.is_some() {
        s.exige(Permissao::VerFichaPaciente)?;
    }
    let mut tx = app.tx(&s).await?;
    let (itens, cursor) = plano::lista(&mut tx, &s, &motor, &f, q.cursor).await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens, "cursor": cursor })))
}

async fn ve(
    app: &App,
    s: &Sessao,
    motor: &Arc<Motor>,
    id: Uuid,
    refaz: bool,
    em: Option<Value>,
) -> Resposta<Previa> {
    let mut tx = app.tx(s).await?;
    let p = plano::previa(&mut tx, s, motor, id, refaz, em).await;
    // O banco desfez de mentira: devolve tudo como estava.
    tx.rollback().await?;
    p
}

async fn previa_da_volta(
    State(app): State<App>,
    Extension(motor): Extension<Arc<Motor>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    Ok(Json(json!(ve(&app, &s, &motor, id, false, None).await?)))
}

async fn previa_da_ida(
    State(app): State<App>,
    Extension(motor): Extension<Arc<Motor>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    Ok(Json(json!(ve(&app, &s, &motor, id, true, None).await?)))
}

#[derive(Deserialize)]
struct Sim {
    /// A `versao` da prévia que a pessoa leu.
    versao: String,
    /// Os opcionais que ela marcou.
    #[serde(default)]
    junto: Vec<Uuid>,
    motivo: Option<String>,
    pin: Option<String>,
    /// Uma das `opcoes` de `no_lugar`, quando o lugar de antes está ocupado.
    em: Option<Value>,
}

async fn desfaz(
    State(app): State<App>,
    Extension(motor): Extension<Arc<Motor>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Sim>,
) -> Resposta<Json<Value>> {
    vale(&app, &s, &motor, id, false, c).await
}

async fn refaz(
    State(app): State<App>,
    Extension(motor): Extension<Arc<Motor>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Sim>,
) -> Resposta<Json<Value>> {
    vale(&app, &s, &motor, id, true, c).await
}

/// O mesmo sim, duas vezes: devolve o que o primeiro fez.
async fn repetido(
    app: &App,
    s: &Sessao,
    id: Uuid,
    versao: &str,
    refaz: bool,
) -> Resposta<Option<Json<Value>>> {
    let mut tx = app.tx(s).await?;
    let feito: Option<Uuid> = sqlx::query_scalar(
        "select id from passos where previa = $2 and usuario_id = $3 and id > $1 \
           and case when $4 then refaz else desfaz end = $1 order by id desc limit 1",
    )
    .bind(id)
    .bind(versao)
    .bind(s.usuario)
    .bind(refaz)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(feito.map(|f| Json(json!({ "passo": f, "volta": [], "repetido": true }))))
}

async fn velha(app: &App, s: &Sessao, motor: &Arc<Motor>, id: Uuid, refaz: bool, em: Option<Value>) -> Erro {
    match ve(app, s, motor, id, refaz, em).await {
        Ok(p) => Erro::PreviaVelha(Box::new(json!(p))),
        Err(e) => e,
    }
}

/// O lugar novo vem da tela. Data que não é data é pedido errado, não defeito nosso.
fn lugar_torto(e: Erro, em: &Option<Value>) -> Erro {
    match &e {
        Erro::Banco(sqlx::Error::Database(d))
            if em.is_some() && d.code().is_some_and(|c| c.starts_with("22")) =>
        {
            Erro::invalido("pedido_invalido", "Escolha um dos horários da lista.")
        }
        _ => e,
    }
}

async fn vale(
    app: &App,
    s: &Sessao,
    motor: &Arc<Motor>,
    id: Uuid,
    refaz: bool,
    c: Sim,
) -> Resposta<Json<Value>> {
    let motivo = c.motivo.map(|m| m.trim().to_owned()).filter(|m| !m.is_empty());
    if motivo.as_ref().is_some_and(|m| !(3..=300).contains(&m.chars().count())) {
        return Err(Erro::invalido("falta_motivo", "Diga o motivo, em até 300 letras."));
    }
    if c.junto.len() > 20 {
        return Err(Erro::invalido("pedido_invalido", "São coisas demais de uma vez."));
    }

    // Primeiro, só o plano: diz o que pedir. O PIN é conta pesada e nunca corre com a transação aberta.
    let mut tx = app.tx(s).await?;
    let p = plano::pensa(&mut tx, s, motor, id, refaz, c.em.clone(), false)
        .await
        .map_err(|e| lugar_torto(e, &c.em))?;
    tx.rollback().await?;
    if p.previa.versao != c.versao {
        if let Some(r) = repetido(app, s, id, &c.versao, refaz).await? {
            return Ok(r);
        }
        return Err(velha(app, s, motor, id, refaz, c.em).await);
    }
    if !p.previa.pode {
        return Err(velha(app, s, motor, id, refaz, c.em).await);
    }
    let mut peso = p.previa.peso;
    for j in &c.junto {
        // Marcar o que já iria de qualquer jeito não muda nada.
        let Some(j) = p.previa.junto.iter().find(|x| x.id == *j && x.pode) else {
            return Err(velha(app, s, motor, id, refaz, c.em).await);
        };
        peso = peso.max(j.peso);
    }
    if peso >= Peso::Motivo && motivo.is_none() {
        return Err(Erro::invalido("falta_motivo", "Diga o motivo."));
    }
    if peso == Peso::Forte {
        let pin = c.pin.ok_or_else(|| Erro::invalido("falta_pin", "Confirme com o seu PIN."))?;
        app.exige_pin(s, &pin).await?;
    }

    let mut tx = app.tx(s).await?;
    let p = plano::pensa(&mut tx, s, motor, id, refaz, c.em.clone(), true).await?;
    if p.previa.versao != c.versao || !p.previa.pode {
        tx.rollback().await?;
        if let Some(r) = repetido(app, s, id, &c.versao, refaz).await? {
            return Ok(r);
        }
        return Err(velha(app, s, motor, id, refaz, c.em).await);
    }
    let (mut vai, mut marca) = (p.obrigatorios.clone(), p.marca.clone());
    for j in p.previa.junto.iter().filter(|j| !j.obrigatorio && c.junto.contains(&j.id)) {
        vai.extend(&j.passos);
        marca.extend(&j.passos);
    }
    vai.sort_unstable();
    vai.dedup();
    let base = &p.plano.passos[0];
    let nome = json!({ "acao": if refaz { "refez" } else { "desfez" }, "alvo": base.alvo, "id": base.alvo_id,
        "desfaz": (!refaz).then_some(id), "refaz": refaz.then_some(id), "previa": c.versao, "motivo": motivo });
    // O nome vai antes do histórico, que senão daria o dele, sem dizer de qual passo este é a volta.
    let (_, este): (String, Uuid) =
        sqlx::query_as("select set_config('app.passo_nome', $1, true), current_setting('app.passo')::uuid")
            .bind(nome.to_string())
            .fetch_one(&mut *tx)
            .await?;
    let detalhe = json!({ "passo": id, "acao": base.acao, "junto": marca.len() - 1 });
    auditoria::registra_de(
        &mut tx,
        s.clinica.id,
        Some(s.usuario),
        if refaz { "refez" } else { "desfez" },
        alvo_fixo(motor, &base.alvo),
        base.alvo_id,
        Some(detalhe),
    )
    .await?;
    let r = plano::tenta(&mut tx, s, &vai, motivo.as_deref(), p.plano.em.as_ref()).await?;
    if !r.ok {
        tx.rollback().await?;
        return Err(velha(app, s, motor, id, refaz, c.em).await);
    }
    // Refazer limpa a marca dos que voltaram a valer, e quem desfez passa a estar desfeito.
    let (limpa, poe) = if refaz { (marca, p.obrigatorios) } else { (vec![], marca) };
    sqlx::query(
        "with l as (update passos set desfeito_por = null, desfeito_em = null where id = any($2)) \
         update passos set desfeito_por = $1, desfeito_em = now() where id = any($3) and id <> all($2)",
    )
    .bind(este)
    .bind(limpa)
    .bind(poe)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    // O aviso do banco chega a todos os servidores; aqui já vale para o próximo pedido desta pessoa.
    for e in &r.eventos {
        match e.tipo.as_str() {
            "sessao" => app.esquece_pessoa(s.clinica.id, e.id).await,
            "modulos" => app.esquece_modulos(s.clinica.id).await,
            "cache" => app.esquece(s.clinica.id).await,
            tipo => app.eventos.adianta(Evento {
                clinica: s.clinica.id,
                tipo: tipo.to_owned(),
                id: e.id,
                versao: e.versao,
            }),
        }
    }
    Ok(Json(json!({ "passo": este, "volta": p.previa.volta, "repetido": false })))
}

/// O histórico quer o nome fixo do alvo, e ele vem do registro das áreas.
fn alvo_fixo(motor: &Motor, alvo: &str) -> &'static str {
    motor.areas.iter().flat_map(|a| a.acoes).find(|a| a.alvo == alvo).map_or("passo", |a| a.alvo)
}
