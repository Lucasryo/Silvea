//! Os dados da Silvea que o site mostra: quem responde por ela, o contato e o número de conversar. Só o dono muda, e o que
//! está vazio não aparece em lugar nenhum.

use axum::{Json, extract::State};
use nucleo::{Erro, Resposta, banco::Tx, erro::Corpo, registros::cnpj_certo};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;

use crate::{
    Casa,
    clinicas::{historia, medido, parece_email},
    quem::{Manda, Quem},
};

/// O que o site lê.
#[derive(Debug, Clone, Default, PartialEq, Eq, FromRow, Serialize, Deserialize)]
pub struct Dados {
    pub razao_social: Option<String>,
    /// Com ponto, barra e traço.
    pub cnpj: Option<String>,
    pub endereco: Option<String>,
    pub email: Option<String>,
    pub encarregado: Option<String>,
    /// Só números, com o 55. Sem ele, vale o número que já está na página.
    pub whatsapp: Option<String>,
}

#[derive(FromRow, Serialize)]
struct Linha {
    #[sqlx(flatten)]
    #[serde(flatten)]
    dados: Dados,
    versao: i32,
}

const LE: &str =
    "select razao_social, cnpj, endereco, email, encarregado, whatsapp, versao from silvea_dados";

pub async fn le(tx: &mut Tx) -> Resposta<Dados> {
    Ok(sqlx::query_as(LE).fetch_one(&mut **tx).await?)
}

/// `GET /plataforma/dados`
pub async fn mostra(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let l: Linha = sqlx::query_as(LE).fetch_one(&casa.banco).await?;
    Ok(Json(json!(l)))
}

fn escrito(t: Option<&String>) -> Option<&str> {
    t.map(|t| t.trim()).filter(|t| !t.is_empty())
}

/// `12.345.678/0001-95`, do jeito que a pessoa escrever.
fn cnpj(t: &str) -> Resposta<String> {
    let c: String = t.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase();
    if !cnpj_certo(&c) {
        return Err(Erro::invalido("cnpj_invalido", "Este CNPJ não confere. Olhe os números de novo."));
    }
    Ok(format!("{}.{}.{}/{}-{}", &c[..2], &c[2..5], &c[5..8], &c[8..12], &c[12..]))
}

/// Com DDD, com ou sem o 55 na frente.
fn whatsapp(t: &str) -> Resposta<String> {
    let n: String = t.chars().filter(char::is_ascii_digit).collect();
    let n = if matches!(n.len(), 10 | 11) { format!("55{n}") } else { n };
    let certo = matches!(n.len(), 12 | 13) && n.starts_with("55") && !n[2..].starts_with('0');
    if !certo || (n.len() == 13 && &n[4..5] != "9") {
        return Err(Erro::invalido("telefone_invalido", "Escreva o número com DDD, como (11) 98765-4321."));
    }
    Ok(n)
}

fn confere(d: &Dados) -> Resposta<Dados> {
    let texto = |t: &Option<String>, de: usize, ate: usize, campo: &'static str| {
        escrito(t.as_ref()).map(|t| medido(t, de, ate, campo)).transpose()
    };
    let email = texto(&d.email, 6, 160, "E-mail")?.map(|e| e.to_lowercase());
    if email.as_deref().is_some_and(|e| !parece_email(e)) {
        return Err(Erro::invalido("email_invalido", "Este e-mail não parece certo."));
    }
    Ok(Dados {
        razao_social: texto(&d.razao_social, 3, 160, "Razão social")?,
        cnpj: escrito(d.cnpj.as_ref()).map(cnpj).transpose()?,
        endereco: texto(&d.endereco, 8, 240, "Endereço")?,
        email,
        encarregado: texto(&d.encarregado, 3, 160, "Encarregado")?,
        whatsapp: escrito(d.whatsapp.as_ref()).map(whatsapp).transpose()?,
    })
}

#[derive(Deserialize)]
pub struct Muda {
    versao: i32,
    #[serde(flatten)]
    dados: Dados,
}

/// `PUT /plataforma/dados`. O que não veio, ou veio em branco, sai do site.
pub async fn muda(State(casa): State<Casa>, Manda(q): Manda, Corpo(m): Corpo<Muda>) -> Resposta<Json<Value>> {
    let d = confere(&m.dados)?;
    let mut tx = casa.tx().await?;
    let antes = le(&mut tx).await?;
    let l: Linha = sqlx::query_as(
        "update silvea_dados set razao_social = $2, cnpj = $3, endereco = $4, email = $5, encarregado = $6, whatsapp = $7, versao = versao + 1 \
         where versao = $1 returning razao_social, cnpj, endereco, email, encarregado, whatsapp, versao",
    )
    .bind(m.versao)
    .bind(&d.razao_social)
    .bind(&d.cnpj)
    .bind(&d.endereco)
    .bind(&d.email)
    .bind(&d.encarregado)
    .bind(&d.whatsapp)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    let (de, para) = (json!(antes), json!(d));
    let quais: Vec<&String> = de
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, v)| para[k.as_str()] != **v)
        .map(|(k, _)| k)
        .collect();
    if !quais.is_empty() {
        historia(&mut tx, &q, "mudou_dados", None, json!({ "quais": quais, "de": de, "para": para })).await?;
    }
    tx.commit().await?;
    Ok(Json(json!(l)))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn aceita_do_jeito_que_a_pessoa_escreve() {
        assert_eq!(cnpj(" 11222333000181 ").unwrap(), "11.222.333/0001-81");
        assert_eq!(cnpj("11.222.333/0001-81").unwrap(), "11.222.333/0001-81");
        assert!(cnpj("11.222.333/0001-82").is_err());
        for certo in ["(11) 98765-4321", "11987654321", "+55 11 98765-4321"] {
            assert_eq!(whatsapp(certo).unwrap(), "5511987654321");
        }
        assert_eq!(whatsapp("11 3333-4444").unwrap(), "551133334444");
        for errado in ["98765-4321", "011 98765-4321", "11 58765-4321", "1", "não tenho"] {
            assert!(whatsapp(errado).is_err(), "{errado}");
        }
    }
}
