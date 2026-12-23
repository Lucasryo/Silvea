use std::collections::BTreeSet;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, auditoria,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    despensa::{Alimento, Despensa, Medida},
    nutrientes::Valores,
    tipos::{palavras, texto},
};

const PAGINA: usize = 30;
pub const NOSSO_GRUPO: &str = "Da clínica";

#[derive(Deserialize)]
pub struct Procura {
    #[serde(default)]
    busca: String,
    grupo: Option<String>,
    cursor: Option<Uuid>,
}

/// As palavras de uma busca. Mais do que isto ninguém digita procurando comida.
pub fn da_busca(t: &str) -> Vec<String> {
    let mut l = palavras(t);
    l.truncate(6);
    // "pão pão" acha o mesmo que "pão", e a conta do banco é por palavra diferente.
    let mut vistas = BTreeSet::new();
    l.retain(|p| vistas.insert(p.clone()));
    l
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Procura>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, "nutricao").await?;
    let achar = da_busca(&q.busca);
    let grupo = q.grupo.filter(|g| !g.trim().is_empty());
    let mut tx = app.tx(&s).await?;
    // Sem dizer nada: o que esta clínica mais usa.
    let mut ids: Vec<Uuid> = if achar.is_empty() && grupo.is_none() {
        sqlx::query_scalar(
            "select alimento_id from alimento_usos where clinica_id = $1 order by vezes desc, alimento_id limit 30",
        )
        .bind(s.clinica.id)
        .fetch_all(&mut *tx)
        .await?
    } else {
        sqlx::query_scalar("select id from acha_alimentos($1, $2, $3, 31) order by ordem")
            .bind(&achar)
            .bind(&grupo)
            .bind(q.cursor)
            .fetch_all(&mut *tx)
            .await?
    };
    let tem_mais = ids.len() > PAGINA;
    ids.truncate(PAGINA);
    let mut d = Despensa::busca(&mut tx, &ids.iter().copied().collect()).await?;
    let grupos: Option<Vec<String>> = if q.cursor.is_none() {
        let g = sqlx::query_scalar(
            "select grupo from (select grupo from alimentos union select grupo from alimentos_da_clinica where clinica_id = $1 and ativo \
             union select grupo from receitas_de_cozinha where clinica_id = $1 and ativo) g order by sem_acento(grupo)",
        )
        .bind(s.clinica.id)
        .fetch_all(&mut *tx)
        .await?;
        Some(g)
    } else {
        None
    };
    tx.commit().await?;
    let cursor = ids.last().copied().filter(|_| tem_mais);
    let itens: Vec<Alimento> =
        ids.into_iter().filter_map(|i| d.tira(i)).filter(|a| !a.fora_da_busca).collect();
    let mut v = json!({ "itens": itens, "cursor": cursor });
    if let Some(g) = grupos {
        v["grupos"] = json!(g);
    }
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    nome: String,
    grupo: Option<String>,
    por_100g: Valores,
    #[serde(default)]
    medidas: Vec<Medida>,
}

fn confere(v: &Valores) -> Resposta<()> {
    if v.0.is_empty() {
        return Err(Erro::invalido(
            "sem_nutriente",
            "Escreva pelo menos um número do rótulo. O que não souber, deixe em branco.",
        ));
    }
    for (n, x) in &v.0 {
        if !x.is_finite() || *x < 0.0 || *x > n.teto() {
            return Err(Erro::invalido(
                "fora_da_faixa",
                "Confira os números: eles são por 100 g, e um deles não cabe em 100 g.",
            ));
        }
    }
    Ok(())
}

fn das_medidas(l: Vec<Medida>) -> Resposta<Vec<Medida>> {
    if l.len() > 12 {
        return Err(Erro::invalido("medidas_demais", "Guarde até 12 medidas."));
    }
    l.into_iter()
        .map(|m| {
            peso(m.gramas)?;
            Ok(Medida { nome: texto(&m.nome, "a medida", 1, 40)?, gramas: m.gramas })
        })
        .collect()
}

/// # Errors
/// `gramas_invalidas` quando não é um peso de comida.
pub fn peso(g: f64) -> Resposta<()> {
    if g.is_finite() && g > 0.0 && g <= 20_000.0 {
        Ok(())
    } else {
        Err(Erro::invalido("gramas_invalidas", "Escreva o peso em gramas, maior que zero."))
    }
}

fn do_grupo(g: Option<&str>, padrao: &str) -> Resposta<String> {
    match g.map(str::trim) {
        None | Some("") => Ok(padrao.into()),
        Some(g) => texto(g, "o grupo", 2, 60),
    }
}

pub(crate) async fn le(tx: &mut Tx, id: Uuid) -> Resposta<Alimento> {
    Despensa::busca(tx, &BTreeSet::from([id]))
        .await?
        .tira(id)
        .filter(|a| !a.fora_da_busca)
        .ok_or(Erro::NaoEncontrado)
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Alimento>)> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, "nutricao").await?;
    confere(&e.por_100g)?;
    let (nome, grupo) = (texto(&e.nome, "o nome", 2, 120)?, do_grupo(e.grupo.as_deref(), NOSSO_GRUPO)?);
    let medidas = das_medidas(e.medidas)?;
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let novo = sqlx::query(
        "insert into alimentos_da_clinica (clinica_id, id, nome, grupo, por_100g, medidas, criado_por) \
         values ($1, $2, $3, $4, $5, $6, $7) on conflict do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(nome)
    .bind(grupo)
    .bind(sqlx::types::Json(&e.por_100g))
    .bind(sqlx::types::Json(medidas))
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if novo {
        auditoria::registra(&mut tx, &s, "criou_alimento", "alimento", Some(id), None).await?;
    }
    let a = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(a)))
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    nome: Option<String>,
    grupo: Option<String>,
    por_100g: Option<Valores>,
    medidas: Option<Vec<Medida>>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<Alimento>> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, "nutricao").await?;
    if let Some(v) = &e.por_100g {
        confere(v)?;
    }
    let nome = e.nome.map(|n| texto(&n, "o nome", 2, 120)).transpose()?;
    let grupo = e.grupo.map(|g| do_grupo(Some(&g), NOSSO_GRUPO)).transpose()?;
    let medidas = e.medidas.map(das_medidas).transpose()?;
    let mut tx = app.tx(&s).await?;
    let mudou = sqlx::query(
        "update alimentos_da_clinica set nome = coalesce($4, nome), grupo = coalesce($5, grupo), \
             por_100g = coalesce($6, por_100g), medidas = coalesce($7, medidas), versao = versao + 1 \
         where clinica_id = $1 and id = $2 and versao = $3 and ativo",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(e.versao)
    .bind(nome)
    .bind(grupo)
    .bind(e.por_100g.map(sqlx::types::Json))
    .bind(medidas.map(sqlx::types::Json))
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let a = le(&mut tx, id).await?;
    if mudou == 0 {
        return Err(so_da_clinica(&a));
    }
    auditoria::registra(&mut tx, &s, "mudou_alimento", "alimento", Some(id), None).await?;
    tx.commit().await?;
    Ok(Json(a))
}

/// O do catálogo é de todos, e o da receita se muda na receita.
fn so_da_clinica(a: &Alimento) -> Erro {
    if a.receita.is_some() || !a.proprio {
        Erro::conflito(
            "do_catalogo",
            "Este alimento não é da clínica. Crie um seu, com os números do rótulo.",
        )
    } else {
        Erro::VersaoAntiga
    }
}

pub async fn tira(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<StatusCode> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, "nutricao").await?;
    let mut tx = app.tx(&s).await?;
    let saiu = sqlx::query(
        "update alimentos_da_clinica set ativo = false, versao = versao + 1 where clinica_id = $1 and id = $2 and ativo",
    )
    .bind(s.clinica.id)
    .bind(id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if saiu == 0 {
        return Err(so_da_clinica(&le(&mut tx, id).await?));
    }
    auditoria::registra(&mut tx, &s, "tirou_alimento", "alimento", Some(id), None).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
