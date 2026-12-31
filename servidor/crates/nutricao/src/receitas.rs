//! Receita de cozinha: da clínica, sem paciente. Entra no plano como um alimento, e a conta sai dos ingredientes.

use std::collections::BTreeSet;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::{
    alimentos::{da_busca, peso},
    despensa::{Alimento, Despensa, Ingrediente, conta},
    nutrientes::{Nutriente, Valores},
    tipos::{talvez, texto},
};

const PAGINA: usize = 30;
const GRUPO: &str = "Receitas da clínica";

#[derive(sqlx::FromRow)]
struct Linha {
    id: Uuid,
    nome: String,
    grupo: String,
    porcoes: f64,
    gramas: Option<f64>,
    ingredientes: Jsonb<Vec<Ingrediente>>,
    preparo: String,
    minutos: Option<i16>,
    alergenos: Vec<String>,
    versao: i32,
}

#[derive(Serialize, Deserialize)]
pub struct Rende {
    porcoes: f64,
    /// Peso pronto. Sem ele a porção é a conta do que entrou.
    gramas: Option<f64>,
}

#[derive(Serialize)]
pub struct Receita {
    id: Uuid,
    nome: String,
    grupo: String,
    rende: Rende,
    porcao_g: f64,
    ingredientes: Vec<Ingrediente>,
    /// Os dos ingredientes, para a tela somar enquanto a pessoa muda. Só na folha: na lista pesaria à toa.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    alimentos: Vec<Alimento>,
    preparo: String,
    minutos: Option<i16>,
    alergenos: Vec<String>,
    por_porcao: Valores,
    sem_dado: BTreeSet<Nutriente>,
    versao: i32,
}

impl Linha {
    fn pronta(self, d: &Despensa) -> Receita {
        let c = conta(&self.ingredientes, d, self.porcoes, self.gramas);
        Receita {
            porcao_g: c.porcao,
            por_porcao: c.por_porcao,
            sem_dado: c.sem_dado,
            ingredientes: self
                .ingredientes
                .0
                .into_iter()
                .map(|i| Ingrediente {
                    nome: d.0.get(&i.alimento_id).map_or(i.nome, |a| a.nome.clone()),
                    ..i
                })
                .collect(),
            alimentos: vec![],
            id: self.id,
            nome: self.nome,
            grupo: self.grupo,
            rende: Rende { porcoes: self.porcoes, gramas: self.gramas },
            preparo: self.preparo,
            minutos: self.minutos,
            alergenos: self.alergenos,
            versao: self.versao,
        }
    }
}

fn ids(l: &[Linha]) -> BTreeSet<Uuid> {
    l.iter().flat_map(|l| l.ingredientes.iter().map(|i| i.alimento_id)).collect()
}

macro_rules! receita {
    ($resto:literal) => {
        concat!(
            "select r.id, r.nome, r.grupo, r.porcoes::float8 as porcoes, r.gramas::float8 as gramas, r.ingredientes, r.preparo, \
                 r.minutos, r.alergenos, r.versao from receitas_de_cozinha r where r.clinica_id = $1 and r.ativo ",
            $resto
        )
    };
}

async fn le(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Receita> {
    let l: Linha = sqlx::query_as(receita!("and r.id = $2"))
        .bind(s.clinica.id)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let citados = ids(std::slice::from_ref(&l));
    let mut d = Despensa::busca(tx, &citados).await?;
    let r = l.pronta(&d);
    Ok(Receita { alimentos: citados.into_iter().filter_map(|i| d.tira(i)).collect(), ..r })
}

#[derive(Deserialize)]
pub struct Procura {
    #[serde(default)]
    busca: String,
    cursor: Option<Uuid>,
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Procura>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, "nutricao").await?;
    let mut tx = app.tx(&s).await?;
    let mut l: Vec<Linha> = sqlx::query_as(receita!(
        "and ($2::text[] = '{}' or r.id in ( \
             select p.alimento_id from unnest($2::text[]) with ordinality w(c, n) join despensa_palavras p \
                 on p.clinica_id = $1 and p.palavra >= w.c and p.palavra < w.c || chr(1114111) \
             group by 1 having count(distinct w.n) = cardinality($2::text[]))) \
         and ($3::uuid is null or (sem_acento(r.nome) collate \"C\", r.id) > ( \
             select sem_acento(x.nome) collate \"C\", x.id from receitas_de_cozinha x where x.clinica_id = $1 and x.id = $3)) \
         order by sem_acento(r.nome) collate \"C\", r.id limit 31"
    ))
    .bind(s.clinica.id)
    .bind(da_busca(&q.busca))
    .bind(q.cursor)
    .fetch_all(&mut *tx)
    .await?;
    let tem_mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let d = Despensa::busca(&mut tx, &ids(&l)).await?;
    tx.commit().await?;
    let cursor = l.last().map(|l| l.id).filter(|_| tem_mais);
    let itens: Vec<Receita> = l.into_iter().map(|l| l.pronta(&d)).collect();
    Ok(Json(json!({ "itens": itens, "cursor": cursor })))
}

pub async fn ve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Receita>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, "nutricao").await?;
    let mut tx = app.tx(&s).await?;
    let r = le(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(r))
}

#[derive(Deserialize)]
pub struct Entrada {
    id: Option<Uuid>,
    versao: Option<i32>,
    nome: String,
    grupo: Option<String>,
    rende: Rende,
    ingredientes: Vec<Ingrediente>,
    preparo: Option<String>,
    minutos: Option<i16>,
    #[serde(default)]
    alergenos: Vec<String>,
}

/// O que a pessoa escreveu, já conferido.
struct Limpa {
    nome: String,
    grupo: String,
    ingredientes: Vec<Ingrediente>,
    preparo: String,
    alergenos: Vec<String>,
}

impl Entrada {
    fn confere(&self) -> Resposta<Limpa> {
        if !(self.rende.porcoes.is_finite() && self.rende.porcoes >= 0.1 && self.rende.porcoes <= 1000.0) {
            return Err(Erro::invalido("porcoes_invalidas", "Diga quantas porções a receita rende."));
        }
        if let Some(g) = self.rende.gramas {
            peso(g)?;
        }
        if self.minutos.is_some_and(|m| !(1..=2880).contains(&m)) {
            return Err(Erro::invalido("minutos_invalidos", "Confira o tempo de preparo, em minutos."));
        }
        if self.ingredientes.is_empty() || self.ingredientes.len() > 60 {
            return Err(Erro::invalido("sem_ingrediente", "Ponha de 1 a 60 ingredientes."));
        }
        let ingredientes = self
            .ingredientes
            .iter()
            .map(|i| {
                peso(i.gramas)?;
                Ok(Ingrediente {
                    medida: talvez(i.medida.as_deref(), "a medida", 40)?,
                    quantidade: quantidade(i.quantidade)?,
                    ..i.clone()
                })
            })
            .collect::<Resposta<Vec<_>>>()?;
        if self.alergenos.len() > 20 {
            return Err(Erro::invalido("alergenos_demais", "Marque até 20 alérgenos."));
        }
        let mut alergenos = Vec::new();
        for a in &self.alergenos {
            if let Some(a) = talvez(Some(a), "o alérgeno", 60)?
                && !alergenos.contains(&a)
            {
                alergenos.push(a);
            }
        }
        Ok(Limpa {
            nome: texto(&self.nome, "o nome", 2, 120)?,
            grupo: talvez(self.grupo.as_deref(), "o grupo", 60)?.unwrap_or_else(|| GRUPO.into()),
            ingredientes,
            preparo: texto(self.preparo.as_deref().unwrap_or_default(), "o preparo", 0, 8000)?,
            alergenos,
        })
    }
}

/// # Errors
/// `quantidade_invalida` quando não é uma quantidade de comida.
pub fn quantidade(q: Option<f64>) -> Resposta<Option<f64>> {
    match q {
        Some(q) if !(q.is_finite() && q > 0.0 && q <= 1000.0) => {
            Err(Erro::invalido("quantidade_invalida", "Confira a quantidade: ela é maior que zero."))
        }
        q => Ok(q),
    }
}

/// Escreve o nome de cada ingrediente como está agora. Receita dentro de receita não entra.
async fn nomeia(tx: &mut Tx, l: &mut [Ingrediente]) -> Resposta<()> {
    let d = Despensa::busca(tx, &l.iter().map(|i| i.alimento_id).collect()).await?;
    for i in l {
        let a = d.acha(i.alimento_id)?;
        if a.receita.is_some() {
            return Err(Erro::invalido(
                "receita_na_receita",
                "Uma receita não entra em outra. Ponha os ingredientes dela.",
            ));
        }
        i.nome.clone_from(&a.nome);
    }
    Ok(())
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Entrada>,
) -> Resposta<(StatusCode, Json<Receita>)> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, "nutricao").await?;
    let mut l = e.confere()?;
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    nomeia(&mut tx, &mut l.ingredientes).await?;
    let novo = sqlx::query(
        "insert into receitas_de_cozinha (clinica_id, id, nome, grupo, porcoes, gramas, ingredientes, preparo, minutos, alergenos, criado_por) \
         values ($1, $2, $3, $4, $5::float8::numeric, $6::float8::numeric, $7, $8, $9, $10, $11) on conflict do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(l.nome)
    .bind(l.grupo)
    .bind(e.rende.porcoes)
    .bind(e.rende.gramas)
    .bind(Jsonb(l.ingredientes))
    .bind(l.preparo)
    .bind(e.minutos)
    .bind(l.alergenos)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if novo {
        auditoria::registra(&mut tx, &s, "criou_receita_de_cozinha", "receita_de_cozinha", Some(id), None)
            .await?;
    }
    let r = le(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(r)))
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Entrada>,
) -> Resposta<Json<Receita>> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, "nutricao").await?;
    let mut l = e.confere()?;
    let mut tx = app.tx(&s).await?;
    nomeia(&mut tx, &mut l.ingredientes).await?;
    let mudou = sqlx::query(
        "update receitas_de_cozinha set nome = $4, grupo = $5, porcoes = $6::float8::numeric, gramas = $7::float8::numeric, \
             ingredientes = $8, preparo = $9, minutos = $10, alergenos = $11, versao = versao + 1 \
         where clinica_id = $1 and id = $2 and versao = $3 and ativo",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(e.versao)
    .bind(l.nome)
    .bind(l.grupo)
    .bind(e.rende.porcoes)
    .bind(e.rende.gramas)
    .bind(Jsonb(l.ingredientes))
    .bind(l.preparo)
    .bind(e.minutos)
    .bind(l.alergenos)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let r = le(&mut tx, &s, id).await?;
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    auditoria::registra(&mut tx, &s, "mudou_receita_de_cozinha", "receita_de_cozinha", Some(id), None)
        .await?;
    tx.commit().await?;
    Ok(Json(r))
}

pub async fn tira(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<StatusCode> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, "nutricao").await?;
    let mut tx = app.tx(&s).await?;
    let saiu = sqlx::query(
        "update receitas_de_cozinha set ativo = false, versao = versao + 1 where clinica_id = $1 and id = $2 and ativo",
    )
    .bind(s.clinica.id)
    .bind(id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if saiu == 0 {
        return Err(Erro::NaoEncontrado);
    }
    auditoria::registra(&mut tx, &s, "tirou_receita_de_cozinha", "receita_de_cozinha", Some(id), None)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
