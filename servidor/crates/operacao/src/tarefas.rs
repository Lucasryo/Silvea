//! Tarefas da equipe. Cada pessoa vê as suas, as do seu cargo e as que pediu. Quem cuida da equipe vê todas.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Cargo, Erro, Permissao, Resposta, Sessao,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    recados::entra,
    tipos::{Citado, Hora, Lista, Mudanca, Pessoa, exige_texto, registra, traduz},
};

const PAGINA: usize = 50;
/// Mais do que isto aberto para uma pessoa já é outro problema.
const ABERTAS: usize = 200;

#[derive(FromRow)]
struct Linha {
    id: Uuid,
    texto: String,
    de: Uuid,
    de_nome: String,
    para: Option<Uuid>,
    para_nome: Option<String>,
    para_cargo: Option<Cargo>,
    paciente_id: Option<Uuid>,
    paciente_nome: Option<String>,
    recado_id: Option<Uuid>,
    prazo: Option<Hora>,
    feita_em: Option<Hora>,
    feita_por: Option<String>,
    criada_em: Hora,
    versao: i32,
}

#[derive(Serialize)]
pub struct Tarefa {
    id: Uuid,
    texto: String,
    de: Pessoa,
    para: Option<Pessoa>,
    para_cargo: Option<Cargo>,
    /// É desta pessoa ou do cargo dela.
    minha: bool,
    paciente: Option<Citado>,
    recado_id: Option<Uuid>,
    prazo: Option<Hora>,
    feita_em: Option<Hora>,
    feita_por: Option<String>,
    criada_em: Hora,
    versao: i32,
}

impl Linha {
    fn para(self, s: &Sessao) -> Tarefa {
        Tarefa {
            minha: self.para == Some(s.usuario) || self.para_cargo == Some(s.cargo),
            de: Pessoa { id: self.de, nome: self.de_nome },
            para: self.para.zip(self.para_nome).map(|(id, nome)| Pessoa { id, nome }),
            paciente: Citado::para(s, self.paciente_id, self.paciente_nome),
            id: self.id,
            texto: self.texto,
            para_cargo: self.para_cargo,
            recado_id: self.recado_id,
            prazo: self.prazo,
            feita_em: self.feita_em,
            feita_por: self.feita_por,
            criada_em: self.criada_em,
            versao: self.versao,
        }
    }
}

/// `$1` é a pessoa, `$2` o cargo e `$3` diz se vê todas.
macro_rules! tarefa {
    ($filtro:literal, $ordem:literal) => {
        concat!(
            "select t.id, t.texto, t.de, d.nome as de_nome, t.para, p.nome as para_nome, t.para_cargo, \
                    t.paciente_id, coalesce(c.nome_social, c.nome) as paciente_nome, t.recado_id, t.prazo, \
                    t.feita_em, f.nome as feita_por, t.criada_em, t.versao \
             from (select * from tarefas where ($3 or para = $1 or para_cargo = $2 or de = $1) and ",
            $filtro,
            " order by ",
            $ordem,
            " limit $5) t join usuarios d on d.clinica_id = t.clinica_id and d.id = t.de \
             left join usuarios p on p.clinica_id = t.clinica_id and p.id = t.para \
             left join usuarios f on f.clinica_id = t.clinica_id and f.id = t.feita_por \
             left join pacientes c on c.clinica_id = t.clinica_id and c.id = t.paciente_id order by ",
            $ordem
        )
    };
}

fn ve_todas(s: &Sessao) -> bool {
    s.permissoes.tem(Permissao::GerenciarEquipe)
}

#[derive(Deserialize)]
pub struct Filtro {
    #[serde(default)]
    feitas: bool,
    cursor: Option<Uuid>,
    /// Só as desta pessoa, para a ficha dela.
    paciente_id: Option<Uuid>,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Lista<Tarefa>>> {
    entra(&app, &s).await?;
    if f.paciente_id.is_some() {
        s.exige(Permissao::VerFichaPaciente)?;
    }
    let limite = if f.feitas { PAGINA } else { ABERTAS };
    let mut tx = app.tx(&s).await?;
    let q = if f.feitas {
        sqlx::query_as(tarefa!(
            "feita_em is not null and ($4::uuid is null or \
               (feita_em, id) < (select feita_em, id from tarefas where id = $4)) \
             and ($6::uuid is null or paciente_id = $6)",
            "feita_em desc, id desc"
        ))
    } else {
        sqlx::query_as(tarefa!(
            "feita_em is null and $4::uuid is null and ($6::uuid is null or paciente_id = $6)",
            "prazo nulls last, id"
        ))
    };
    let l: Vec<Linha> = q
        .bind(s.usuario)
        .bind(s.cargo.nome())
        .bind(ve_todas(&s))
        .bind(f.cursor)
        .bind(limite as i64 + 1)
        .bind(f.paciente_id)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    let mut l = Lista::corta(l.into_iter().map(|l| l.para(&s)).collect(), limite, |t: &Tarefa| t.id);
    if !f.feitas {
        l.cursor = None;
    }
    Ok(Json(l))
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    texto: String,
    /// Sem pessoa e sem cargo, é para quem está criando.
    para: Option<Uuid>,
    para_cargo: Option<Cargo>,
    paciente_id: Option<Uuid>,
    recado_id: Option<Uuid>,
    prazo: Option<Hora>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Tarefa>)> {
    entra(&app, &s).await?;
    if n.paciente_id.is_some() {
        s.exige(Permissao::VerFichaPaciente)?;
    }
    if n.para.is_some() && n.para_cargo.is_some() {
        return Err(Erro::invalido("para_quem", "Escolha uma pessoa ou um cargo."));
    }
    let texto = exige_texto(n.texto, 2, 500, "Tarefa")?;
    let para = n.para.or_else(|| n.para_cargo.is_none().then_some(s.usuario));
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    sqlx::query(
        "with t as (insert into tarefas (clinica_id, id, texto, de, para, para_cargo, paciente_id, recado_id, prazo) \
                    select $1, $2, $3, $4, $5, $6, $7, $8, $9 \
                    where ($5::uuid is null or exists (select 1 from usuarios where id = $5 and ativo)) \
                      and ($8::uuid is null or exists (select 1 from recados r join canal_pessoas x \
                             on x.canal_id = r.canal_id where r.id = $8 and x.usuario_id = $4)) \
                    on conflict (clinica_id, id) do nothing returning id), \
              h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    select $1, id_em_ordem(), $4, 'criou', 'tarefa', id, \
                           jsonb_build_object('para', $5::uuid, 'cargo', $6::text) from t) \
         select avisa('tarefa', id, 1) from t",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&texto)
    .bind(s.usuario)
    .bind(para)
    .bind(n.para_cargo.map(Cargo::nome))
    .bind(n.paciente_id)
    .bind(n.recado_id)
    .bind(n.prazo)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    let t = uma(&mut tx, &s, id).await?.filter(|t| t.de.id == s.usuario).ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(t)))
}

async fn uma(tx: &mut nucleo::banco::Tx, s: &Sessao, id: Uuid) -> Resposta<Option<Tarefa>> {
    let l: Option<Linha> = sqlx::query_as(tarefa!("id = $4", "id"))
        .bind(s.usuario)
        .bind(s.cargo.nome())
        .bind(ve_todas(s))
        .bind(id)
        .bind(1_i64)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(l.map(|l| l.para(s)))
}

#[derive(Deserialize)]
pub struct Fazer {
    versao: i32,
    /// `false` desfaz.
    feita: Option<bool>,
}

pub async fn feita(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Fazer>,
) -> Resposta<Json<Tarefa>> {
    entra(&app, &s).await?;
    let feita = c.feita.unwrap_or(true);
    let mut tx = app.tx(&s).await?;
    let mut t = uma(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    if t.versao != c.versao {
        return Err(Erro::VersaoAntiga);
    }
    if t.feita_em.is_some() == feita {
        return Ok(Json(t));
    }
    let feita_em: Option<Hora> = sqlx::query_scalar(
        "with t as (update tarefas set feita_em = case when $3 then now() end, \
                      feita_por = case when $3 then $4 end, versao = versao + 1 \
                    where id = $1 and versao = $2 returning feita_em) \
         select feita_em from t",
    )
    .bind(id)
    .bind(c.versao)
    .bind(feita)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    let m = Mudanca {
        acao: if feita { "fez" } else { "reabriu" },
        alvo: "tarefa",
        id,
        versao: c.versao + 1,
        detalhe: json!({}),
        avisa: Some(("tarefa", id)),
    };
    registra(&mut tx, &s, m).await?;
    tx.commit().await?;
    t.versao += 1;
    t.feita_em = feita_em;
    t.feita_por = feita.then(|| s.nome.clone());
    Ok(Json(t))
}
