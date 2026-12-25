//! A clínica liga a IA que quiser. Ela entra com uma chave, que diz o que alcança e em que modo: só lê, pede e espera, ou
//! faz sozinha. Contrato em `docs/API-LIGACOES.md`, parte da IA; o guia de quem liga, em `docs/INTEGRAR.md`.

pub mod entrada;
mod ferramentas;
pub mod mcp;
pub mod pedidos;
mod roteiros;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use nucleo::{
    App, Erro, Resposta, Sessao,
    erro::Corpo,
    novo_id,
    sessao::{Quem, novo_token, resume},
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    chaves::{self, ALCANCES, PREFIXO},
    comum::{self, anota, endereco, exige, ligado},
};

/// Pede o `api` ligado, e o banco de módulos já cobra isso.
pub const MODULO: &str = "ia_ligada";
/// O que cada modo é, na ordem da tela. O do meio é o de sempre.
const MODOS: &[(&str, &str, &str)] = &[
    ("le", "Só lê", "Responde perguntas. Não muda nada."),
    ("pede", "Pede e espera o sim", "O que ela quer mudar vira um pedido, e alguém da equipe aprova."),
    ("faz", "Faz sozinha", "Só o que o histórico desfaz. O resto continua virando pedido."),
];

pub async fn ligada(app: &App, clinica: Uuid) -> Resposta<bool> {
    ligado(app, clinica, MODULO).await
}
pub async fn exige_modulo(app: &App, s: &Sessao) -> Resposta<()> {
    app.exige_modulo(s, MODULO).await
}
/// Quem liga e desliga uma IA.
async fn entra(app: &App, s: &Sessao) -> Resposta<()> {
    comum::entra(app, s).await?;
    exige_modulo(app, s).await
}

/// O que a pessoa escolheu para esta IA, conferido.
struct Escolha {
    alcance: Vec<String>,
    modo: String,
    dias: i32,
}
impl Escolha {
    fn nova(mut alcance: Vec<String>, modo: &str, dias: i32) -> Resposta<Self> {
        alcance.sort_unstable();
        alcance.dedup();
        if alcance.is_empty() || !alcance.iter().all(|a| ALCANCES.iter().any(|x| x.0 == a)) {
            return Err(Erro::invalido("alcance_invalido", "Escolha o que a IA pode alcançar."));
        }
        if !MODOS.iter().any(|m| m.0 == modo) {
            return Err(Erro::invalido("modo_invalido", "Escolha como a IA age."));
        }
        // Mais curto que o das chaves de sistema: ligar de novo leva um minuto, e esquecida ligada é porta aberta.
        if !(1..=365).contains(&dias) {
            return Err(Erro::invalido("dias_invalidos", "A ligação vale de 1 dia a 1 ano."));
        }
        Ok(Self { alcance, modo: modo.to_owned(), dias })
    }
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, h: HeaderMap) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let l = chaves::de_ia(&mut tx, &s.clinica.fuso).await?;
    let renova = entrada::ainda_renova(&mut tx).await?;
    let filas: Vec<(Uuid, i64)> = sqlx::query_as(
        "select chave_id, count(*) from ligacoes_ia_pedidos where situacao = 'espera' and expira_em > now() group by chave_id",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens: Vec<Value> = l
        .into_iter()
        .map(|(id, casa, mut v)| {
            v["esperando"] = filas.iter().find(|f| f.0 == id).map_or(0, |f| f.1).into();
            v["de"] = json!(casa);
            v["entre_de_novo"] = (casa.is_some() && !renova.iter().any(|r| r.0 == id)).into();
            v
        })
        .collect();
    Ok(Json(json!({
        "endereco": format!("{}{}", endereco(&app, &h)?, mcp::CAMINHO),
        "itens": itens,
        "alcances": ALCANCES.iter().map(|(id, texto)| json!({ "id": id, "texto": texto })).collect::<Vec<_>>(),
        "modos": MODOS.iter().map(|(id, nome, texto)| json!({ "id": id, "nome": nome, "texto": texto })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nova {
    id: Option<Uuid>,
    nome: String,
    alcance: Vec<String>,
    modo: String,
    dias: i32,
    pin: String,
}

/// A chave para colar. Aparece uma vez, como as outras.
pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    entra(&app, &s).await?;
    let nome = exige(&n.nome, 2, 60, "Nome")?;
    let e = Escolha::nova(n.alcance, &n.modo, n.dias)?;
    app.exige_pin(&s, &n.pin).await?;
    let id = n.id.unwrap_or_else(novo_id);
    let chave = format!("{PREFIXO}{}", novo_token()?.0);
    let mut tx = app.tx(&s).await?;
    let pronta = chaves::Pronta {
        id,
        nome: &nome,
        resumo: &resume(&chave),
        comeco: &chave[..PREFIXO.len() + 4],
        modo: Some(&e.modo),
        cliente: None,
    };
    let nova = chaves::grava(&mut tx, &s, pronta, &e.alcance, e.dias).await?;
    if nova {
        let detalhe = json!({ "nome": nome, "alcance": e.alcance, "modo": e.modo, "dias": e.dias });
        anota(&mut tx, &s, "ligou_ia", "chave", Some(id), detalhe).await?;
    }
    let mut v = chaves::uma(&mut tx, &s.clinica.fuso, id).await?;
    tx.commit().await?;
    v["chave"] = if nova { chave.into() } else { Value::Null };
    Ok((StatusCode::CREATED, Json(v)))
}
