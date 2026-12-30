//! As contas da própria Silvea lá fora. Hoje, só o e-mail. O segredo fica no cofre: daqui sai o fim dele, para a pessoa
//! conferir qual é, e nunca ele.

use axum::{Json, extract::State};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;

use crate::{
    Casa,
    clinicas::{historia, medido, parece_email},
    quem::Manda,
};

pub const SEGREDO: &str = "provedor/email";

pub fn so_email(id: &str) -> Resposta<()> {
    if id == "email" { Ok(()) } else { Err(Erro::NaoEncontrado) }
}

async fn le(tx: &mut Tx) -> Resposta<Value> {
    let v: Option<J<Value>> = sqlx::query_scalar(
        "select jsonb_build_object('id', id, 'ligado', ligado, 'final', final, 'remetente', campos -> 'remetente', 'servidor', campos -> 'servidor', \
            'porta', campos -> 'porta', 'usuario', campos -> 'usuario', 'mudou_em', mudou_em, 'versao', versao, \
            'usado_em', usado_em, 'ultimo_erro', ultimo_erro, 'esperando', correio_esperando()) from plataforma_provedores where id = 'email'",
    )
    .fetch_optional(&mut **tx)
    .await?;
    Ok(v.map_or_else(
        || {
            json!({ "id": "email", "ligado": false, "final": null, "remetente": null, "servidor": null, "porta": null,
                "usuario": null, "mudou_em": null, "versao": 0, "usado_em": null, "ultimo_erro": null, "esperando": 0 })
        },
        |v| v.0,
    ))
}

pub async fn um(
    State(casa): State<Casa>,
    Manda(_): Manda,
    Caminho(id): Caminho<String>,
) -> Resposta<Json<Value>> {
    so_email(&id)?;
    let mut tx = casa.tx().await?;
    let v = le(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Mudar {
    /// Zero quando ainda não havia nada.
    versao: i32,
    ligado: bool,
    remetente: Option<String>,
    servidor: Option<String>,
    porta: Option<u16>,
    usuario: Option<String>,
    /// Em branco mantém o de antes.
    segredo: Option<String>,
}
pub async fn muda(
    State(casa): State<Casa>,
    Manda(q): Manda,
    Caminho(id): Caminho<String>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    so_email(&id)?;
    let mut tx = casa.tx().await?;
    let antes = le(&mut tx).await?;
    // Desligar apaga o segredo, e o resto fica para quem ligar de novo.
    let segredo = m.segredo.as_deref().map(str::trim).filter(|s| !s.is_empty() && m.ligado);
    let texto = |novo: Option<String>, campo: &str| {
        novo.map_or_else(|| antes[campo].as_str().unwrap_or("").to_owned(), |t| t.trim().to_owned())
    };
    let (remetente, servidor, usuario) =
        (texto(m.remetente, "remetente"), texto(m.servidor, "servidor"), texto(m.usuario, "usuario"));
    let porta = m.porta.map_or_else(|| antes["porta"].as_u64().unwrap_or(587), u64::from);
    if m.ligado {
        if !parece_email(&remetente) {
            return Err(Erro::invalido("email_invalido", "Escreva o e-mail de quem manda."));
        }
        let nome_de_rede = (4..=200).contains(&servidor.len())
            && servidor.contains('.')
            && servidor.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'));
        if !nome_de_rede || porta == 0 {
            return Err(Erro::invalido(
                "servidor_invalido",
                "Escreva o servidor, como smtp.exemplo.com, e a porta.",
            ));
        }
        medido(&usuario, 1, 200, "Usuário")?;
        if segredo.is_none() && antes["final"].is_null() {
            return Err(Erro::invalido("falta_segredo", "Cole a senha que o serviço de e-mail deu."));
        }
        if segredo.is_some_and(|s| !(8..=400).contains(&s.len())) {
            return Err(Erro::invalido("segredo_invalido", "Esta senha não parece a do serviço de e-mail."));
        }
    }
    let fechado = segredo.map(|s| casa.app.cofre()?.fecha(SEGREDO, s.as_bytes())).transpose()?;
    let fim: Option<String> = segredo.map(|s| {
        let c: Vec<char> = s.chars().collect();
        c[c.len().saturating_sub(4)..].iter().collect()
    });
    let campos = json!({ "remetente": remetente, "servidor": servidor, "porta": porta, "usuario": usuario });
    // A linha vazia vem antes: o banco confere a linha nova inteira mesmo quando ela só ia mudar a que existe.
    if m.versao == 0 {
        sqlx::query(
            "insert into plataforma_provedores (id, versao) values ('email', 0) on conflict do nothing",
        )
        .execute(&mut *tx)
        .await?;
    }
    let mudou = sqlx::query(
        "update plataforma_provedores set ligado = $2, campos = $3, segredo = case when $2 then coalesce($4, segredo) end, \
           final = case when $2 then coalesce($5, final) end, mudou_em = now(), versao = versao + 1 where id = 'email' and versao = $1",
    )
    .bind(m.versao)
    .bind(m.ligado)
    .bind(&campos)
    .bind(fechado)
    .bind(fim)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let d = json!({ "qual": "email", "ligado": m.ligado, "servidor": servidor, "trocou_segredo": segredo.is_some() });
    historia(&mut tx, &q, "mudou_provedor", None, d).await?;
    let v = le(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(v))
}
