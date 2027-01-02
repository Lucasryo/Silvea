//! A credencial da Silvea em cada prestador de certificado em nuvem. Sem ela, o prestador não aparece em clínica nenhuma.
//! O segredo fica no cofre: daqui sai o fim dele, para a pessoa conferir qual é.

use std::collections::HashMap;

use axum::{Json, extract::State, http::HeaderMap};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    limites::la_fora,
};
use prestadores::{Campos, Ligado, PRESTADORES, Prestador, acha, assunto, linha, padrao::volta_em};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;

use crate::{Casa, clinicas::historia, quem::Manda};

async fn le(casa: &Casa, tx: &mut Tx, h: &HeaderMap) -> Resposta<Value> {
    let l: Vec<(String, J<Value>)> = sqlx::query_as(
        "select id, jsonb_build_object('ligado', ligado, 'final', final, 'cliente', campos ->> 'cliente', 'endereco', campos ->> 'endereco', \
            'mudou_em', mudou_em, 'versao', versao, 'usado_em', usado_em, 'ultimo_erro', ultimo_erro) \
         from plataforma_provedores where id like 'nuvem-%'",
    )
    .fetch_all(&mut **tx)
    .await?;
    let mut l: HashMap<String, Value> = l.into_iter().map(|(id, J(v))| (id, v)).collect();
    let itens = PRESTADORES.iter().map(|p| {
        let mut v = l.remove(&linha(p.id)).unwrap_or_else(|| {
            json!({ "ligado": false, "final": null, "cliente": null, "endereco": null, "mudou_em": null, "versao": 0,
                "usado_em": null, "ultimo_erro": null })
        });
        for (campo, valor) in [
            ("id", json!(p.id)),
            ("nome", json!(p.nome)),
            ("empresa", json!(p.empresa)),
            ("pede", json!(p.pede)),
            ("endereco_pronto", json!(p.endereco)),
            ("endereco_de_ensaio", json!(p.ensaio)),
        ] {
            v[campo] = valor;
        }
        v
    });
    Ok(json!({ "itens": itens.collect::<Vec<_>>(), "volta_em": volta_em(&casa.app, h) }))
}

/// `GET /plataforma/provedores/nuvem`.
pub async fn ve(State(casa): State<Casa>, Manda(_): Manda, h: HeaderMap) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let v = le(&casa, &mut tx, &h).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Mudar {
    /// Zero quando ainda não havia nada.
    versao: i32,
    ligado: bool,
    cliente: Option<String>,
    /// Em branco mantém o de antes.
    segredo: Option<String>,
    /// Em branco, vale o da lista.
    endereco: Option<String>,
}

fn um(id: &str) -> Resposta<&'static Prestador> {
    acha(id).ok_or(Erro::NaoEncontrado)
}

fn limpo(t: Option<&String>) -> Option<&str> {
    t.map(|t| t.trim()).filter(|t| !t.is_empty())
}

/// `PUT /plataforma/provedores/nuvem/{id}`. Desligar apaga o segredo: quem estava autorizado para de assinar na hora.
pub async fn muda(
    State(casa): State<Casa>,
    Manda(q): Manda,
    Caminho(id): Caminho<String>,
    h: HeaderMap,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    let p = um(&id)?;
    let linha = linha(p.id);
    let mut tx = casa.tx().await?;
    let antes: Option<(J<Value>, Option<String>)> =
        sqlx::query_as("select campos, final from plataforma_provedores where id = $1")
            .bind(&linha)
            .fetch_optional(&mut *tx)
            .await?;
    let (antes, tinha) = antes.map_or((Value::Null, None), |(J(c), f)| (c, f));
    let de_antes = |campo: &str| antes[campo].as_str().unwrap_or_default().to_owned();
    let campos = Campos {
        cliente: limpo(m.cliente.as_ref()).map_or_else(|| de_antes("cliente"), str::to_owned),
        endereco: limpo(m.endereco.as_ref())
            .or(p.endereco)
            .map_or_else(|| de_antes("endereco"), |e| e.trim_end_matches('/').to_owned()),
    };
    let segredo = limpo(m.segredo.as_ref()).filter(|_| m.ligado);
    if m.ligado {
        let de_credencial =
            |t: &str, de: usize| (de..=400).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_graphic());
        if !de_credencial(&campos.cliente, 3) {
            return Err(Erro::invalido("cliente_invalido", "Cole o client_id que o prestador deu."));
        }
        if segredo.is_none() && tinha.is_none() {
            return Err(Erro::invalido("falta_segredo", "Cole o client_secret que o prestador deu."));
        }
        if segredo.is_some_and(|s| !de_credencial(s, 8)) {
            return Err(Erro::invalido("segredo_invalido", "Este não parece o client_secret."));
        }
        // Trocar o endereço com o segredo antigo mandaria a senha de um lugar para outro sem ninguém a colar.
        if segredo.is_none() && campos.endereco != de_antes("endereco") {
            return Err(Erro::invalido("falta_segredo", "Mudou o endereço: cole o client_secret outra vez."));
        }
        Ligado::novo(&casa.app, p, campos.clone(), "")?;
    }
    let fechado = segredo.map(|s| casa.app.cofre()?.fecha(&assunto(p.id), s.as_bytes())).transpose()?;
    let fim = segredo.map(|s| s[s.len() - 4..].to_owned());
    // A linha vazia vem antes: o banco confere a linha nova inteira mesmo quando ela só ia mudar a que existe.
    if m.versao == 0 {
        sqlx::query("insert into plataforma_provedores (id, versao) values ($1, 0) on conflict do nothing")
            .bind(&linha)
            .execute(&mut *tx)
            .await?;
    }
    let mudou = sqlx::query(
        "update plataforma_provedores set ligado = $3, campos = $4, segredo = case when $3 then coalesce($5, segredo) end, \
           final = case when $3 then coalesce($6, final) end, ultimo_erro = null, mudou_em = now(), versao = versao + 1 \
         where id = $1 and versao = $2",
    )
    .bind(&linha)
    .bind(m.versao)
    .bind(m.ligado)
    .bind(J(&campos))
    .bind(fechado)
    .bind(fim)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let d = json!({ "qual": linha, "ligado": m.ligado, "trocou_segredo": segredo.is_some() });
    historia(&mut tx, &q, "mudou_provedor", None, d).await?;
    let v = le(&casa, &mut tx, &h).await?;
    tx.commit().await?;
    Ok(Json(v))
}

/// `POST /plataforma/provedores/nuvem/{id}/provar`: o prestador reconhece a Silvea? Não autoriza nem assina nada.
pub async fn prova(
    State(casa): State<Casa>,
    Manda(_): Manda,
    Caminho(id): Caminho<String>,
    h: HeaderMap,
) -> Resposta<Json<Value>> {
    let p = um(&id)?;
    let l: Option<(J<Campos>, Vec<u8>)> =
        sqlx::query_as("select campos, segredo from plataforma_provedores where id = $1 and ligado")
            .bind(linha(p.id))
            .fetch_optional(&casa.banco)
            .await?;
    let (J(campos), fechado) =
        l.ok_or_else(|| Erro::conflito("prestador_desligado", "Ligue o prestador antes de provar."))?;
    let claro = casa.app.cofre()?.abre(&assunto(p.id), &fechado)?;
    let segredo = std::str::from_utf8(&claro).map_err(|_| Erro::Interno("segredo do prestador".into()))?;
    let (ligado, volta) = (Ligado::novo(&casa.app, p, campos, segredo)?, volta_em(&casa.app, &h));
    let foi = la_fora(ligado.prova(&casa.app, &volta)).await;
    let erro = foi.err().map(prestadores::Tropeco::porque);
    sqlx::query("update plataforma_provedores set usado_em = now(), ultimo_erro = $2 where id = $1")
        .bind(linha(p.id))
        .bind(erro)
        .execute(&casa.banco)
        .await?;
    Ok(Json(json!({ "chegou": erro.is_none(), "erro": erro })))
}
