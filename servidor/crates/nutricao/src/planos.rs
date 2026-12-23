//! O plano alimentar. Rascunho faz a conta com os alimentos de agora; quando passa a valer, leva os alimentos
//! junto e nunca mais muda.

use std::collections::{BTreeMap, BTreeSet};

use assinatura::dados;
use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos, novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::{
    alimentos::peso,
    avisos::{Aviso, avisos},
    compras::{DA_SEMANA, compras},
    despensa::{Alimento, Despensa, Medida},
    nutrientes::{Nutriente, Soma, Valores, arredonda},
    receitas::quantidade,
    recordatorios,
    tipos::{Dia, Hora, hoje, talvez, texto, veio},
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Troca {
    pub alimento_id: Uuid,
    #[serde(default)]
    pub nome: String,
    pub gramas: f64,
    pub medida: Option<String>,
    pub quantidade: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    #[serde(default = "novo_id")]
    pub id: Uuid,
    pub alimento_id: Uuid,
    #[serde(default)]
    pub nome: String,
    pub gramas: f64,
    pub medida: Option<String>,
    pub quantidade: Option<f64>,
    #[serde(default)]
    pub trocas: Vec<Troca>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Refeicao {
    #[serde(default = "novo_id")]
    pub id: Uuid,
    pub nome: String,
    /// `07:30`.
    pub hora: Option<String>,
    #[serde(default)]
    pub itens: Vec<Item>,
    pub nota: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub kcal: Option<f64>,
    pub proteina: Option<f64>,
    pub carbo: Option<f64>,
    pub gordura: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Assina {
    pub nome: String,
    pub conselho: Option<String>,
}

#[derive(sqlx::FromRow)]
pub struct Linha {
    pub id: Uuid,
    pub paciente_id: Option<Uuid>,
    pub nome: String,
    pub situacao: String,
    pub meta: Option<Jsonb<Meta>>,
    pub refeicoes: Jsonb<Vec<Refeicao>>,
    pub orientacoes: String,
    pub de: Option<Dia>,
    pub ate: Option<Dia>,
    alimentos: Option<Jsonb<Despensa>>,
    pub profissional_id: Option<Uuid>,
    por: Option<String>,
    valendo_em: Option<Hora>,
    encerrado_em: Option<Hora>,
    pub versao: i32,
    alergias: Vec<String>,
}

#[derive(Serialize)]
pub struct Somas {
    total: Valores,
    refeicoes: BTreeMap<Uuid, Valores>,
    sem_dado: BTreeSet<Nutriente>,
}

#[derive(Serialize)]
pub struct Plano {
    id: Uuid,
    paciente_id: Option<Uuid>,
    nome: String,
    situacao: String,
    meta: Option<Meta>,
    refeicoes: Vec<Refeicao>,
    orientacoes: String,
    de: Option<Dia>,
    ate: Option<Dia>,
    somas: Somas,
    /// Os que o plano cita, uma vez cada um: a tela soma linha a linha enquanto a pessoa muda.
    alimentos: Vec<Alimento>,
    avisos: Vec<Aviso>,
    por: Option<String>,
    valendo_em: Option<Hora>,
    encerrado_em: Option<Hora>,
    versao: i32,
}

/// Todo alimento citado, na comida e nas trocas.
pub fn citados(l: &[Refeicao]) -> BTreeSet<Uuid> {
    l.iter()
        .flat_map(|r| &r.itens)
        .flat_map(|i| std::iter::once(i.alimento_id).chain(i.trocas.iter().map(|t| t.alimento_id)))
        .collect()
}

/// A soma do dia e a de cada refeição. Troca não soma: é no lugar, não a mais.
pub fn somas(l: &[Refeicao], d: &Despensa) -> Somas {
    let mut total = Soma::default();
    let mut refeicoes = BTreeMap::new();
    for r in l {
        let mut s = Soma::default();
        for i in &r.itens {
            if let Some(a) = d.0.get(&i.alimento_id) {
                let falta = a.falta();
                s.junta(&a.por_100g, &falta, i.gramas);
                total.junta(&a.por_100g, &falta, i.gramas);
            }
        }
        refeicoes.insert(r.id, s.valores.na_tela());
    }
    Somas { total: total.valores.na_tela(), refeicoes, sem_dado: total.sem_dado }
}

pub fn caloria(l: &[Refeicao], d: &Despensa) -> Option<i32> {
    #[allow(clippy::cast_possible_truncation, reason = "a soma do dia tem teto na entrada")]
    somas(l, d).total.de(Nutriente::Kcal).map(|k| k as i32)
}

impl Linha {
    /// O que vale leva os próprios alimentos; o rascunho usa os de agora.
    ///
    /// # Errors
    /// Quando o banco não responde.
    pub async fn despensa(&self, tx: &mut Tx) -> Resposta<Despensa> {
        match &self.alimentos {
            Some(a) => Ok(a.0.clone()),
            None => Despensa::busca(tx, &citados(&self.refeicoes)).await,
        }
    }

    fn pronto(self, d: &Despensa) -> Plano {
        let mut refeicoes = self.refeicoes.0;
        nomeia(&mut refeicoes, d);
        Plano {
            somas: somas(&refeicoes, d),
            alimentos: citados(&refeicoes)
                .iter()
                .filter_map(|i| d.0.get(i))
                .cloned()
                .map(Alimento::na_tela)
                .collect(),
            avisos: avisos(&refeicoes, d, &self.alergias),
            id: self.id,
            paciente_id: self.paciente_id,
            nome: self.nome,
            // O modelo não tem dono nem validade: para a tela, a situação dele é ser modelo.
            situacao: if self.paciente_id.is_none() { "modelo".into() } else { self.situacao },
            meta: self.meta.map(|m| m.0),
            refeicoes,
            orientacoes: self.orientacoes,
            de: self.de,
            ate: self.ate,
            por: self.por,
            valendo_em: self.valendo_em,
            encerrado_em: self.encerrado_em,
            versao: self.versao,
        }
    }
}

/// O nome é sempre o do alimento, nunca o que a tela mandou.
pub fn nomeia(l: &mut [Refeicao], d: &Despensa) {
    for i in l.iter_mut().flat_map(|r| &mut r.itens) {
        if let Some(a) = d.0.get(&i.alimento_id) {
            i.nome.clone_from(&a.nome);
        }
        for t in &mut i.trocas {
            if let Some(a) = d.0.get(&t.alimento_id) {
                t.nome.clone_from(&a.nome);
            }
        }
    }
}

/// Quem responde pelo plano: quem o pôs para valer ou, no rascunho, quem começou.
macro_rules! por {
    () => {
        "coalesce((select f.nome from profissionais f where f.clinica_id = p.clinica_id and f.id = p.profissional_id), \
             (select u.nome from usuarios u where u.clinica_id = p.clinica_id and u.id = p.criado_por))"
    };
}

/// O plano e as alergias da ficha. Sendo de um paciente, anota quem leu, no mesmo comando.
///
/// # Errors
/// `NaoEncontrado` quando não é desta clínica.
pub async fn busca(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Linha> {
    acha(tx, s, id, true).await
}

/// Sem anotar, só para quem vai gravar em seguida: a primeira linha do histórico é a que dá nome à mudança, e a
/// leitura entra depois dela.
pub async fn acha(tx: &mut Tx, s: &Sessao, id: Uuid, anota: bool) -> Resposta<Linha> {
    sqlx::query_as(concat!(
        "select p.id, p.paciente_id, p.nome, p.situacao, p.meta, p.refeicoes, p.orientacoes, p.de, p.ate, p.alimentos, \
             p.profissional_id, p.valendo_em, p.encerrado_em, p.versao, ",
        por!(),
        " as por, array(select a.substancia from alergias a where a.clinica_id = p.clinica_id and a.paciente_id = p.paciente_id \
              and a.retirada_em is null order by a.id) as alergias, \
             case when $4 and p.paciente_id is not null then anota_leitura($3, p.paciente_id) end as leu \
         from planos_alimentares p where p.clinica_id = $1 and p.id = $2"
    ))
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .bind(anota)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

async fn mostra(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Json<Plano>> {
    let l = busca(tx, s, id).await?;
    let d = l.despensa(tx).await?;
    Ok(Json(l.pronto(&d)))
}

pub async fn entra(app: &App, s: &Sessao, p: Permissao) -> Resposta<Tx> {
    s.exige(p)?;
    app.exige_modulo(s, "nutricao").await?;
    app.tx(s).await
}

pub async fn ve(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Plano>> {
    let mut tx = entra(&app, &s, Permissao::VerProntuario).await?;
    let p = mostra(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(p)
}

#[derive(Serialize, sqlx::FromRow)]
struct Curto {
    id: Uuid,
    nome: String,
    situacao: String,
    de: Option<Dia>,
    ate: Option<Dia>,
    kcal: Option<i32>,
    por: Option<String>,
    versao: i32,
}

macro_rules! curtos {
    ($resto:literal) => {
        concat!(
            "select p.id, p.nome, case when p.modelo then 'modelo' else p.situacao end as situacao, p.de, p.ate, p.kcal, p.versao, ",
            por!(),
            " as por from planos_alimentares p where p.clinica_id = $1 ",
            $resto
        )
    };
}

/// O que vale primeiro, depois o mais novo.
pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, Permissao::VerProntuario).await?;
    sqlx::query("select anota_leitura($3, p.id) from pacientes p where p.clinica_id = $1 and p.id = $2")
        .bind(s.clinica.id)
        .bind(id)
        .bind(s.usuario)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let l: Vec<Curto> = sqlx::query_as(curtos!(
        "and p.paciente_id = $2 order by p.situacao = 'valendo' desc, p.id desc limit 50"
    ))
    .bind(s.clinica.id)
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l })))
}

#[derive(Serialize, sqlx::FromRow)]
struct EmUso {
    id: Uuid,
    nome: String,
    situacao: String,
    ate: Option<Dia>,
    /// O rascunho não tem data de começo: a tela diz de quando ele é.
    criado_em: Hora,
    paciente: Jsonb<Value>,
    por: Option<String>,
}

/// Os planos com que a clínica está trabalhando: rascunho parado primeiro, depois o que vence antes. Só o nome do
/// plano e de quem é: o que a pessoa come aparece ao abrir, e aí fica anotado.
pub async fn em_uso(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, Permissao::VerProntuario).await?;
    let l: Vec<EmUso> = sqlx::query_as(concat!(
        "select p.id, p.nome, p.situacao, p.ate, p.criado_em, jsonb_build_object('id', q.id, 'nome', coalesce(q.nome_social, q.nome)) as paciente, ",
        por!(),
        " as por from planos_alimentares p join pacientes q on q.clinica_id = p.clinica_id and q.id = p.paciente_id \
         where p.clinica_id = $1 and p.situacao in ('rascunho', 'valendo') \
         order by p.situacao = 'rascunho' desc, p.ate nulls last, p.id desc limit 100"
    ))
    .bind(s.clinica.id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l })))
}

pub async fn modelos(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let l: Vec<Curto> = sqlx::query_as(curtos!("and p.modelo order by p.nome, p.id limit 200"))
        .bind(s.clinica.id)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l })))
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    nome: String,
    a_partir_de: Option<Uuid>,
    /// O que a pessoa contou que comeu vira o começo do plano.
    a_partir_de_recordatorio: Option<Uuid>,
}

/// O que um plano leva do outro: a comida e o texto. Data, validade e assinatura são de cada um.
struct Base {
    paciente_id: Option<Uuid>,
    nome: String,
    meta: Option<Jsonb<Meta>>,
    refeicoes: Vec<Refeicao>,
    orientacoes: String,
}

async fn nasce(tx: &mut Tx, s: &Sessao, id: Uuid, b: Base, acao: &'static str) -> Resposta<()> {
    let d = Despensa::busca(tx, &citados(&b.refeicoes)).await?;
    let novo = sqlx::query(
        "insert into planos_alimentares (clinica_id, id, paciente_id, modelo, nome, meta, refeicoes, orientacoes, kcal, criado_por) \
         values ($1, $2, $3, $3 is null, $4, $5, $6, $7, $8, $9) on conflict do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(b.paciente_id)
    .bind(b.nome)
    .bind(b.meta)
    .bind(Jsonb(&b.refeicoes))
    .bind(b.orientacoes)
    .bind(caloria(&b.refeicoes, &d))
    .bind(s.usuario)
    .execute(&mut **tx)
    .await
    .map_err(traduz)?
    .rows_affected()
        == 1;
    if novo {
        auditoria::registra(tx, s, acao, "plano_alimentar", Some(id), None).await?;
    }
    Ok(())
}

pub fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some(r) if r.ends_with("_fkey") => Erro::NaoEncontrado,
        Some("ja_vale") => ja_vale(),
        _ => e,
    }
}
fn ja_vale() -> Erro {
    Erro::conflito("ja_vale", "Este plano já valeu e não muda. Copie, mude a cópia e ponha para valer.")
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Plano>)> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let nome = texto(&e.nome, "o nome do plano", 2, 120)?;
    let id = e.id.unwrap_or_else(novo_id);
    let mut base =
        Base { paciente_id: Some(paciente), nome, meta: None, refeicoes: vec![], orientacoes: String::new() };
    if e.a_partir_de.is_some() && e.a_partir_de_recordatorio.is_some() {
        return Err(Erro::invalido("uma_base", "Comece de um plano ou de um recordatório, não dos dois."));
    }
    if let Some(de) = e.a_partir_de_recordatorio {
        base.refeicoes = recordatorios::comida(&mut tx, &s, de, paciente).await?;
    }
    if let Some(de) = e.a_partir_de {
        let o = acha(&mut tx, &s, de, false).await?;
        // O plano de outra pessoa não se copia por aqui: vira modelo antes, e perde o nome dela.
        if o.paciente_id.is_some_and(|p| p != paciente) {
            return Err(Erro::NaoEncontrado);
        }
        base = Base { meta: o.meta, refeicoes: o.refeicoes.0, orientacoes: o.orientacoes, ..base };
    }
    nasce(&mut tx, &s, id, base, "criou_plano_alimentar").await?;
    let p = mostra(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, p))
}

#[derive(Default, Deserialize)]
pub struct Copia {
    id: Option<Uuid>,
    nome: Option<String>,
}

pub async fn copia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Copia>,
) -> Resposta<(StatusCode, Json<Plano>)> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let o = acha(&mut tx, &s, id, false).await?;
    if o.paciente_id.is_none() {
        return Err(Erro::conflito("e_modelo", "Para usar um modelo, comece um plano na ficha do paciente."));
    }
    let novo = e.id.unwrap_or_else(novo_id);
    let nome = talvez(e.nome.as_deref(), "o nome do plano", 120)?.unwrap_or(o.nome);
    let base = Base {
        paciente_id: o.paciente_id,
        nome,
        meta: o.meta,
        refeicoes: o.refeicoes.0,
        orientacoes: o.orientacoes,
    };
    nasce(&mut tx, &s, novo, base, "copiou_plano_alimentar").await?;
    let p = mostra(&mut tx, &s, novo).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, p))
}

/// Troca o nome do paciente por uma lacuna. O primeiro nome sozinho também conta: é como se escreve no plano.
fn sem_nome(t: &str, nomes: &[String]) -> String {
    let mut sai = t.to_owned();
    for n in nomes {
        let mut novo = String::with_capacity(sai.len());
        let mut resto = sai.as_str();
        while let Some(i) = resto.find(n.as_str()) {
            let (antes, depois) = (&resto[..i], &resto[i + n.len()..]);
            // "Ana" dentro de "Banana" não é a pessoa.
            let inteiro = !novo.chars().chain(antes.chars()).next_back().is_some_and(char::is_alphanumeric)
                && !depois.chars().next().is_some_and(char::is_alphanumeric);
            novo.push_str(antes);
            novo.push_str(if inteiro { "___" } else { n });
            resto = depois;
        }
        novo.push_str(resto);
        sai = novo;
    }
    sai
}

pub async fn vira_modelo(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Copia>,
) -> Resposta<(StatusCode, Json<Plano>)> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let mut o = acha(&mut tx, &s, id, false).await?;
    let nomes: Vec<String> = sqlx::query_scalar(
        "select n from pacientes p, unnest(array[p.nome, p.nome_social, split_part(p.nome, ' ', 1), split_part(p.nome_social, ' ', 1)]) n \
         where p.clinica_id = $1 and p.id = $2 and length(n) > 1 group by n order by length(n) desc",
    )
    .bind(s.clinica.id)
    .bind(o.paciente_id)
    .fetch_all(&mut *tx)
    .await?;
    for r in &mut o.refeicoes.0 {
        r.nome = sem_nome(&r.nome, &nomes);
        r.nota = r.nota.take().map(|n| sem_nome(&n, &nomes));
    }
    let nome = talvez(e.nome.as_deref(), "o nome do modelo", 120)?.unwrap_or(o.nome);
    let base = Base {
        paciente_id: None,
        nome: sem_nome(&nome, &nomes),
        meta: o.meta,
        refeicoes: o.refeicoes.0,
        orientacoes: sem_nome(&o.orientacoes, &nomes),
    };
    let novo = e.id.unwrap_or_else(novo_id);
    nasce(&mut tx, &s, novo, base, "guardou_modelo_alimentar").await?;
    // O plano de onde o modelo saiu também foi lido.
    busca(&mut tx, &s, id).await?;
    let p = mostra(&mut tx, &s, novo).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, p))
}

#[derive(Deserialize)]
pub struct Rascunho {
    versao: i32,
    nome: String,
    #[serde(default)]
    meta: Option<Meta>,
    refeicoes: Vec<Refeicao>,
    orientacoes: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    de: Option<Option<Dia>>,
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    ate: Option<Option<Dia>>,
}

fn hora_certa(h: &str) -> bool {
    let b = h.as_bytes();
    b.len() == 5
        && b.iter().enumerate().all(|(i, c)| if i == 2 { *c == b':' } else { c.is_ascii_digit() })
        && h[..2].parse::<u8>().is_ok_and(|h| h < 24)
        && h[3..].parse::<u8>().is_ok_and(|m| m < 60)
}

/// Confere tudo o que a pessoa escreveu e devolve limpo. Id repetido ganha um novo.
pub fn confere(l: Vec<Refeicao>) -> Resposta<Vec<Refeicao>> {
    if l.len() > 12 || l.iter().any(|r| r.itens.len() > 40 || r.itens.iter().any(|i| i.trocas.len() > 12)) {
        return Err(Erro::invalido(
            "plano_grande",
            "Cabem até 12 refeições, 40 alimentos em cada uma e 12 trocas em cada alimento.",
        ));
    }
    let mut vistos = BTreeSet::new();
    let mut unico = |id: Uuid| if vistos.insert(id) { id } else { novo_id() };
    l.into_iter()
        .map(|r| {
            let hora = r.hora.filter(|h| !h.is_empty());
            if hora.as_deref().is_some_and(|h| !h.is_ascii() || !hora_certa(h)) {
                return Err(Erro::invalido("hora_invalida", "Escreva a hora assim: 07:30."));
            }
            Ok(Refeicao {
                id: unico(r.id),
                nome: texto(&r.nome, "o nome da refeição", 1, 60)?,
                hora,
                nota: talvez(r.nota.as_deref(), "a nota da refeição", 1000)?,
                itens: r
                    .itens
                    .into_iter()
                    .map(|i| {
                        peso(i.gramas)?;
                        Ok(Item {
                            id: unico(i.id),
                            medida: talvez(i.medida.as_deref(), "a medida", 40)?,
                            quantidade: quantidade(i.quantidade)?,
                            trocas: i
                                .trocas
                                .into_iter()
                                .map(|t| {
                                    peso(t.gramas)?;
                                    Ok(Troca {
                                        medida: talvez(t.medida.as_deref(), "a medida", 40)?,
                                        quantidade: quantidade(t.quantidade)?,
                                        ..t
                                    })
                                })
                                .collect::<Resposta<_>>()?,
                            ..i
                        })
                    })
                    .collect::<Resposta<_>>()?,
            })
        })
        .collect()
}

/// O que a clínica aprende com este rascunho: que alimento entrou agora, e quanto pesa a medida que ela escreveu.
fn aprende(antes: &[Refeicao], agora: &[Refeicao], d: &Despensa) -> BTreeMap<Uuid, (i32, Vec<Medida>)> {
    let velhos = citados(antes);
    let mut sai: BTreeMap<Uuid, (i32, Vec<Medida>)> = BTreeMap::new();
    let usados = agora.iter().flat_map(|r| &r.itens).flat_map(|i| {
        std::iter::once((i.alimento_id, i.gramas, &i.medida, i.quantidade))
            .chain(i.trocas.iter().map(|t| (t.alimento_id, t.gramas, &t.medida, t.quantidade)))
    });
    for (id, gramas, medida, quantas) in usados {
        let nova = medida
            .as_ref()
            .zip(quantas)
            .filter(|(m, _)| *m != "porção")
            .map(|(m, q)| Medida { nome: m.clone(), gramas: arredonda(gramas / q, 1) });
        // O mesmo peso que já está guardado não ensina nada.
        let nova = nova
            .filter(|n| n.gramas > 0.0 && d.0.get(&id).is_some_and(|a: &Alimento| !a.medidas.contains(n)));
        if velhos.contains(&id) && nova.is_none() {
            continue;
        }
        let e = sai.entry(id).or_insert_with(|| (i32::from(!velhos.contains(&id)), vec![]));
        if let Some(n) = nova
            && !e.1.iter().any(|m| m.nome == n.nome)
        {
            e.1.push(n);
        }
    }
    sai
}

/// Guarda o que a clínica aprendeu com o que acabou de escrever, e devolve os alimentos já com a medida nova.
///
/// # Errors
/// Quando o banco não responde.
pub async fn ensina(
    tx: &mut Tx,
    s: &Sessao,
    antes: &[Refeicao],
    agora: &[Refeicao],
    d: Despensa,
) -> Resposta<Despensa> {
    let novos = aprende(antes, agora, &d);
    if !novos.is_empty() {
        let (ids, resto): (Vec<Uuid>, Vec<_>) = novos.into_iter().unzip();
        let (vezes, medidas): (Vec<i32>, Vec<_>) = resto.into_iter().map(|(v, m)| (v, Jsonb(m))).unzip();
        // A medida mais nova vem antes, uma por nome. Os ids vão em ordem: dois planos ao mesmo tempo não se travam.
        sqlx::query(
            "insert into alimento_usos as u (clinica_id, alimento_id, vezes, medidas) \
             select $1, * from unnest($2::uuid[], $3::int[], $4::jsonb[]) \
             on conflict (clinica_id, alimento_id) do update set vezes = u.vezes + excluded.vezes, medidas = coalesce(( \
                 select jsonb_agg(m order by o) from (select distinct on (m ->> 'nome') m, o \
                     from jsonb_array_elements(excluded.medidas || u.medidas) with ordinality j(m, o) order by m ->> 'nome', o) x where o <= 12), '[]')",
        )
        .bind(s.clinica.id)
        .bind(ids)
        .bind(vezes)
        .bind(medidas)
        .execute(&mut **tx)
        .await?;
        // A medida que ela acabou de ensinar já volta na resposta.
        return Despensa::busca(tx, &citados(agora)).await;
    }
    Ok(d)
}

pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Rascunho>,
) -> Resposta<Json<Plano>> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let nome = texto(&e.nome, "o nome do plano", 2, 120)?;
    let orientacoes = texto(e.orientacoes.as_deref().unwrap_or_default(), "as orientações", 0, 8000)?;
    let mut refeicoes = confere(e.refeicoes)?;
    if let Some(m) = e.meta
        && [m.kcal, m.proteina, m.carbo, m.gordura]
            .into_iter()
            .flatten()
            .any(|v| !(v.is_finite() && (0.0..=20_000.0).contains(&v)))
    {
        return Err(Erro::invalido("meta_invalida", "Confira os números da meta do dia."));
    }
    let antes = trava(&mut tx, &s, id).await?;
    if antes.situacao != "rascunho" {
        return Err(ja_vale());
    }
    if antes.versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    let (de, ate) = (e.de.unwrap_or(antes.de), e.ate.unwrap_or(antes.ate));
    if de.zip(ate).is_some_and(|(de, ate)| ate < de) {
        return Err(Erro::invalido(
            "datas_trocadas",
            "O último dia vem antes do primeiro. Confira as datas.",
        ));
    }
    let mut d = Despensa::busca(&mut tx, &citados(&refeicoes)).await?;
    for c in citados(&refeicoes) {
        d.acha(c)?;
    }
    nomeia(&mut refeicoes, &d);
    sqlx::query(
        "update planos_alimentares set nome = $3, meta = $4, refeicoes = $5, orientacoes = $6, de = $7, ate = $8, kcal = $9, \
             versao = versao + 1 where clinica_id = $1 and id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(nome)
    .bind(e.meta.map(Jsonb))
    .bind(Jsonb(&refeicoes))
    .bind(orientacoes)
    .bind(de)
    .bind(ate)
    .bind(caloria(&refeicoes, &d))
    .execute(&mut *tx)
    .await?;
    d = ensina(&mut tx, &s, &antes.refeicoes, &refeicoes, d).await?;
    let mut l = busca(&mut tx, &s, id).await?;
    tx.commit().await?;
    l.refeicoes = Jsonb(refeicoes);
    Ok(Json(l.pronto(&d)))
}

#[derive(sqlx::FromRow)]
struct Travada {
    paciente_id: Option<Uuid>,
    situacao: String,
    refeicoes: Jsonb<Vec<Refeicao>>,
    de: Option<Dia>,
    ate: Option<Dia>,
    versao: i32,
}

async fn trava(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Travada> {
    sqlx::query_as(
        "select paciente_id, situacao, refeicoes, de, ate, versao from planos_alimentares where clinica_id = $1 and id = $2 for update",
    )
    .bind(s.clinica.id)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Versao {
    versao: i32,
}

/// O que vai ao celular: a comida, as trocas e as compras. Sem meta e sem caloria.
fn no_celular(l: &Linha, refeicoes: &[Refeicao], por: &Assina, de: Dia, d: &Despensa) -> Value {
    let comida = |id: Uuid, nome: &str, gramas: f64, medida: &Option<String>, quantidade: Option<f64>| json!({ "alimento_id": id, "nome": nome, "gramas": gramas, "medida": medida, "quantidade": quantidade });
    // Como se faz cada receita do plano, a da troca também.
    let receitas: Vec<Value> = citados(refeicoes)
        .iter()
        .filter_map(|i| d.0.get(i))
        .filter_map(|a| {
            let r = a.receita.as_ref()?;
            let l: Vec<_> = a.partes.iter().map(|p| &p.ingrediente).collect();
            Some(json!({
                "id": a.id, "nome": a.nome, "rende": { "porcoes": r.porcoes, "gramas": r.gramas },
                "ingredientes": l, "preparo": r.preparo, "minutos": r.minutos,
            }))
        })
        .collect();
    json!({
        "nome": l.nome,
        "por": por,
        "de": de,
        "ate": l.ate,
        "orientacoes": l.orientacoes,
        "refeicoes": refeicoes.iter().map(|r| json!({
            "id": r.id, "nome": r.nome, "hora": r.hora, "nota": r.nota,
            "itens": r.itens.iter().map(|i| {
                let mut v = comida(i.alimento_id, &i.nome, i.gramas, &i.medida, i.quantidade);
                v["id"] = json!(i.id);
                v["trocas"] = i.trocas.iter().map(|t| comida(t.alimento_id, &t.nome, t.gramas, &t.medida, t.quantidade)).collect();
                v
            }).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "compras": compras(refeicoes, d, DA_SEMANA),
        "compras_dias": DA_SEMANA,
        "receitas": receitas,
    })
}

/// Quem está na sessão, se tem registro no conselho. `faz` completa a frase de quem não tem.
///
/// # Errors
/// `sem_conselho`.
pub async fn assina(tx: &mut Tx, s: &Sessao, faz: &str) -> Resposta<(Uuid, Assina)> {
    let sem = || {
        Erro::conflito(
            "sem_conselho",
            format!(
                "Só quem tem registro no conselho {faz}. Peça a quem atende, ou preencha o registro na ficha da equipe."
            ),
        )
    };
    let profissional = s.profissional.ok_or_else(sem)?;
    let quem = dados::profissional(tx, profissional).await?;
    let conselho = quem.papel.conselho.filter(|c| !c.trim().is_empty());
    if conselho.is_none() {
        return Err(sem());
    }
    Ok((profissional, Assina { nome: quem.papel.nome, conselho }))
}

pub async fn vale(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Versao>,
) -> Resposta<Json<Plano>> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let travada = trava(&mut tx, &s, id).await?;
    let Some(paciente) = travada.paciente_id else {
        return Err(Erro::conflito("e_modelo", "Para usar um modelo, comece um plano na ficha do paciente."));
    };
    if travada.situacao != "rascunho" {
        return Err(ja_vale());
    }
    if travada.versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    let (profissional, por) = assina(&mut tx, &s, "põe um plano para valer").await?;
    // Ler aqui só confere e congela: a leitura fica no histórico depois da frase do que foi feito.
    auditoria::registra(&mut tx, &s, "valeu_plano_alimentar", "plano_alimentar", Some(id), None).await?;
    let l = busca(&mut tx, &s, id).await?;
    if l.refeicoes.iter().all(|r| r.itens.is_empty()) {
        return Err(Erro::conflito("vazio", "O plano está vazio. Ponha pelo menos um alimento."));
    }
    let hoje = hoje(&mut tx, &s).await?;
    let de = l.de.unwrap_or(hoje);
    if l.ate.is_some_and(|a| a < de.max(hoje)) {
        return Err(Erro::invalido("ja_passou", "O último dia deste plano já passou. Confira as datas."));
    }
    let d = l.despensa(&mut tx).await?;
    let mut refeicoes = l.refeicoes.0.clone();
    nomeia(&mut refeicoes, &d);
    let celular = no_celular(&l, &refeicoes, &por, de, &d);
    // O de antes sai na mesma hora: a pessoa segue um plano só.
    sqlx::query(
        "update planos_alimentares set situacao = 'encerrado', encerrado_em = now(), versao = versao + 1 \
         where clinica_id = $1 and paciente_id = $2 and situacao = 'valendo'",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "update planos_alimentares set situacao = 'valendo', valendo_em = now(), profissional_id = $3, refeicoes = $4, \
             alimentos = $5, celular = $6, de = $7, kcal = $8, versao = versao + 1 where clinica_id = $1 and id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(profissional)
    .bind(Jsonb(&refeicoes))
    .bind(Jsonb(&d))
    .bind(celular)
    .bind(de)
    .bind(caloria(&refeicoes, &d))
    .execute(&mut *tx)
    .await?;
    let p = mostra(&mut tx, &s, id).await?;
    eventos::publica(&mut tx, s.clinica.id, "plano_alimentar", id, p.versao).await?;
    tx.commit().await?;
    Ok(p)
}

pub async fn encerra(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Versao>,
) -> Resposta<Json<Plano>> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let l = trava(&mut tx, &s, id).await?;
    if l.versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    if l.situacao != "valendo" {
        return Err(Erro::conflito("nao_vale", "Este plano não está valendo. Não há o que encerrar."));
    }
    auditoria::registra(&mut tx, &s, "encerrou_plano_alimentar", "plano_alimentar", Some(id), None).await?;
    sqlx::query(
        "update planos_alimentares set situacao = 'encerrado', encerrado_em = now(), versao = versao + 1 where clinica_id = $1 and id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let p = mostra(&mut tx, &s, id).await?;
    eventos::publica(&mut tx, s.clinica.id, "plano_alimentar", id, p.versao).await?;
    tx.commit().await?;
    Ok(p)
}

/// Só rascunho e modelo. O que valeu fica no prontuário.
pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    if trava(&mut tx, &s, id).await?.situacao != "rascunho" {
        return Err(ja_vale());
    }
    auditoria::registra(&mut tx, &s, "apagou_plano_alimentar", "plano_alimentar", Some(id), None).await?;
    sqlx::query("delete from planos_alimentares where clinica_id = $1 and id = $2")
        .bind(s.clinica.id)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(traduz)?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
pub mod testes {
    use super::*;
    use crate::despensa::testes::{alimento, despensa};

    pub fn item(n: u128, gramas: f64, medida: Option<(&str, f64)>) -> Item {
        Item {
            id: novo_id(),
            alimento_id: Uuid::from_u128(n),
            nome: String::new(),
            gramas,
            medida: medida.map(|m| m.0.into()),
            quantidade: medida.map(|m| m.1),
            trocas: vec![],
        }
    }
    impl Item {
        pub fn troca(self) -> Troca {
            Troca {
                alimento_id: self.alimento_id,
                nome: self.nome,
                gramas: self.gramas,
                medida: self.medida,
                quantidade: self.quantidade,
            }
        }
    }
    pub fn refeicao(nome: &str, itens: Vec<Item>) -> Refeicao {
        Refeicao { id: novo_id(), nome: nome.into(), hora: None, itens, nota: None }
    }

    #[test]
    fn troca_nao_soma_e_a_falta_aparece() {
        use Nutriente::{Kcal, Sodio};
        let d = despensa(vec![
            alimento(1, "Arroz", "C", &[(Kcal, 128.0), (Sodio, 1.0)]),
            alimento(2, "Pão", "C", &[(Kcal, 300.0)]),
        ]);
        let mut arroz = item(1, 150.0, None);
        arroz.trocas = vec![item(2, 64.0, None).troca()];
        let r = [refeicao("Almoço", vec![arroz]), refeicao("Lanche", vec![item(2, 50.0, None)])];
        let s = somas(&r, &d);
        assert_eq!(s.total.de(Kcal), Some(342.0));
        assert_eq!(
            (s.refeicoes[&r[0].id].de(Kcal), s.refeicoes[&r[1].id].de(Kcal)),
            (Some(192.0), Some(150.0))
        );
        assert_eq!(s.total.de(Sodio), Some(2.0));
        assert!(s.sem_dado.contains(&Sodio), "o pão não diz o sódio");
    }

    #[test]
    fn o_modelo_perde_o_nome_e_nao_a_banana() {
        let n = ["Ana Lima".to_owned(), "Ana".to_owned()];
        assert_eq!(
            sem_nome("Plano da Ana Lima. Ana, coma Banana e Anis.", &n),
            "Plano da ___. ___, coma Banana e Anis."
        );
        assert_eq!(sem_nome("", &n), "");
    }

    #[test]
    fn aprende_o_peso_da_medida_uma_vez() {
        let d = despensa(vec![alimento(1, "Arroz", "C", &[]), alimento(2, "Ovo", "C", &[])]);
        let antes = [refeicao("Almoço", vec![item(2, 50.0, None)])];
        let agora = [refeicao(
            "Almoço",
            vec![
                item(1, 75.0, Some(("colher de sopa", 3.0))),
                item(1, 25.0, Some(("colher de sopa", 1.0))),
                item(2, 50.0, None),
            ],
        )];
        let a = aprende(&antes, &agora, &d);
        assert_eq!(a.len(), 1, "o ovo já estava no plano");
        assert_eq!(a[&Uuid::from_u128(1)], (1, vec![Medida { nome: "colher de sopa".into(), gramas: 25.0 }]));
    }

    #[test]
    fn hora_se_escreve_de_um_jeito_so() {
        assert!(hora_certa("07:30") && hora_certa("23:59"));
        for h in ["7:30", "24:00", "07h30", "+7:30", "07:60", ""] {
            assert!(!hora_certa(h), "{h}");
        }
    }
}
