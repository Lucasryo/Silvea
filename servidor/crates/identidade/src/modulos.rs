use std::collections::BTreeSet;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Cargo, Erro, Permissao, Resposta, auditoria,
    erro::{Caminho, Corpo},
    eventos::publica,
    modulos::{self, Ajuste, Ajustes, Fora, MODULOS, Modulo, Padrao, acha, estado},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Serialize)]
struct Item<'a> {
    #[serde(flatten)]
    modulo: &'a Modulo,
    estado: &'a str,
    cargos: &'a [String],
    usuarios: &'a [Uuid],
    porcentagem: i16,
    versao: i32,
    /// Por que a clínica não alcança: `plano`, `parado` ou `ainda_nao`. Nulo quando alcança.
    fora: Option<Fora>,
}

fn item<'a>(ajustes: &'a Ajustes, m: &'a Modulo) -> Item<'a> {
    let a = ajustes.get(m.id);
    Item {
        modulo: m,
        estado: estado(ajustes, m),
        cargos: a.map_or(&[], |a| &a.cargos),
        usuarios: a.map_or(&[], |a| &a.usuarios),
        porcentagem: a.map_or(100, |a| a.porcentagem),
        versao: a.map_or(0, |a| a.versao),
        fora: a.and_then(|a| a.fora),
    }
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let a = app.ajustes(s.clinica.id).await?;
    let mut tx = app.tx_da_clinica(s.clinica.id).await?;
    let (pedidos, motivos): (Vec<String>, Json<Value>) = sqlx::query_as(
        "select coalesce((select array_agg(modulo) from recursos_pedidos where respondido_em is null), '{}'), \
           (select coalesce(jsonb_object_agg(modulo, motivo), '{}') from recursos where alcance = 'nenhuma')",
    )
    .fetch_one(&mut *tx)
    .await
    .map(|(p, m): (Vec<String>, Value)| (p, Json(m)))?;
    tx.commit().await?;
    // O que é de outra profissão nem aparece.
    let da_casa = MODULOS.iter().filter(|m| a.get(m.id).and_then(|a| a.fora) != Some(Fora::Area));
    Ok(Json(json!({
        "itens": da_casa.map(|m| item(&a, m)).collect::<Vec<_>>(), "pedidos": pedidos, "motivos": motivos.0,
    })))
}

/// A gerência quer um módulo que o plano não leva. Quem responde é a Silvea, no painel dela.
pub async fn pede(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<String>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::ConfigurarModulos)?;
    let m = acha(&id).ok_or(Erro::NaoEncontrado)?;
    let a = app.ajustes(s.clinica.id).await?;
    if a.get(m.id).and_then(|a| a.fora) != Some(Fora::Plano) {
        return Err(Erro::conflito("ja_alcanca", "Este recurso não precisa de pedido."));
    }
    let mut tx = app.tx(&s).await?;
    let novo = sqlx::query(
        "insert into recursos_pedidos as p (clinica_id, modulo, quem) values ($1, $2, $3) \
         on conflict (clinica_id, modulo) do update set quem = excluded.quem, em = now(), respondido_em = null \
           where p.respondido_em is not null",
    )
    .bind(s.clinica.id)
    .bind(m.id)
    .bind(&s.nome)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if novo > 0 {
        auditoria::registra(&mut tx, &s, "pediu_modulo", "modulo", None, Some(json!({ "modulo": m.id })))
            .await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Estado {
    Desligado,
    Ligado,
    Teste,
}

#[derive(Deserialize)]
pub struct Mudanca {
    estado: Estado,
    #[serde(default)]
    cargos: Vec<Cargo>,
    #[serde(default)]
    usuarios: BTreeSet<Uuid>,
    #[serde(default = "todos")]
    porcentagem: i16,
    versao: i32,
}
fn todos() -> i16 {
    100
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<String>,
    Corpo(c): Corpo<Mudanca>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let m = acha(&id).ok_or(Erro::NaoEncontrado)?;
    match m.padrao {
        Padrao::Fixo => {
            return Err(Erro::conflito("fixo", "Este recurso faz parte da base e fica sempre ligado."));
        }
        Padrao::EmBreve => return Err(Erro::conflito("em_breve", "Este recurso ainda não está pronto.")),
        _ => {}
    }
    if !(0..=100).contains(&c.porcentagem) || c.usuarios.len() > 500 {
        return Err(Erro::invalido("pedido_invalido", "Escolha de 0 a 100 por cento e até 500 pessoas."));
    }
    let nome = match c.estado {
        Estado::Desligado => "desligado",
        Estado::Ligado => "ligado",
        Estado::Teste => "teste",
    };
    let mut cargos: Vec<String> = c.cargos.iter().map(|x| x.nome().to_owned()).collect();
    cargos.sort_unstable();
    cargos.dedup();
    let usuarios: Vec<Uuid> = c.usuarios.into_iter().collect();

    let mut tx = app.tx(&s).await?;
    let mut ajustes = modulos::le(&mut tx, s.clinica.id).await?;
    match ajustes.get(m.id).and_then(|a| a.fora) {
        Some(Fora::Area) => return Err(Erro::NaoEncontrado),
        Some(Fora::Parado) => {
            return Err(Erro::conflito(
                "parado",
                "A Silvea parou este recurso por enquanto. Ele volta sozinho.",
            ));
        }
        Some(_) => {
            return Err(Erro::conflito("fora_do_plano", "Este recurso não está no contrato da clínica."));
        }
        None => {}
    }
    if c.estado != Estado::Desligado {
        let mut falta = m.depende.and_then(acha);
        while let Some(d) = falta {
            if estado(&ajustes, d) == "desligado" {
                return Err(Erro::conflito("depende", format!("Ligue {} antes.", d.nome)));
            }
            falta = d.depende.and_then(acha);
        }
    }
    if !usuarios.is_empty() {
        let n: i64 = sqlx::query_scalar("select count(*) from usuarios where id = any($1)")
            .bind(&usuarios)
            .fetch_one(&mut *tx)
            .await?;
        if n != usuarios.len() as i64 {
            return Err(Erro::invalido(
                "pessoa_desconhecida",
                "Uma das pessoas escolhidas não é da clínica.",
            ));
        }
    }
    // Versão 0 é "a clínica nunca mexeu". Se alguém mexeu agora, o `do nothing` devolve zero linhas.
    let sql = if c.versao == 0 {
        "insert into modulos_clinica (clinica_id, modulo, estado, cargos, usuarios, porcentagem) \
         values ($1, $2, $3, $4, $5, $6) on conflict do nothing returning versao"
    } else {
        "update modulos_clinica set estado = $3, cargos = $4, usuarios = $5, porcentagem = $6, versao = versao + 1 \
         where clinica_id = $1 and modulo = $2 and versao = $7 returning versao"
    };
    let mut q = sqlx::query_scalar(sql)
        .bind(s.clinica.id)
        .bind(m.id)
        .bind(nome)
        .bind(&cargos)
        .bind(&usuarios)
        .bind(c.porcentagem);
    if c.versao != 0 {
        q = q.bind(c.versao);
    }
    let versao: i32 = q.fetch_optional(&mut *tx).await?.ok_or(Erro::VersaoAntiga)?;
    let detalhe = json!({
        "modulo": m.id, "de": estado(&ajustes, m), "para": nome, "cargos": cargos,
        "pessoas": usuarios.len(), "porcentagem": c.porcentagem,
    });
    auditoria::registra(&mut tx, &s, "mudou_modulo", "modulo", None, Some(detalhe)).await?;
    publica(&mut tx, s.clinica.id, "modulos", s.clinica.id, versao).await?;
    tx.commit().await?;
    app.esquece_modulos(s.clinica.id).await;

    ajustes.insert(
        m.id.into(),
        Ajuste {
            modulo: m.id.into(),
            estado: nome.into(),
            cargos,
            usuarios,
            porcentagem: c.porcentagem,
            versao,
            fora: None,
        },
    );
    Ok(Json(json!(item(&ajustes, m))))
}
