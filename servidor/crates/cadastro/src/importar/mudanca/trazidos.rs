//! O que veio do sistema antigo, dentro da ficha. Ninguém corrige: só se marca que alguém conferiu.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Busca, Caminho, Corpo},
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use super::super::aberto::{Assunto, Volta, tem_a_forma};
use crate::comum::{Hora, Mudanca, registra};

const PAGINA: i64 = 30;

#[derive(Deserialize)]
pub struct Filtro {
    tipo: Option<String>,
    cursor: Option<Uuid>,
}
#[derive(sqlx::FromRow)]
struct Trazido {
    id: Uuid,
    tipo: String,
    quando: OffsetDateTime,
    quando_texto: Option<String>,
    autor: Option<String>,
    titulo: Option<String>,
    texto: String,
    fonte: String,
    conferido_em: Option<OffsetDateTime>,
    conferido_por: Option<String>,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFichaPaciente)?;
    let ve = s.permissoes.tem(Permissao::VerProntuario);
    let mut tx = app.tx(&s).await?;
    // Abrir o que veio de fora também é ler o prontuário, e fica no histórico.
    sqlx::query("select case when $2 then anota_leitura($3, id) end from pacientes where id = $1")
        .bind(id)
        .bind(ve)
        .bind(s.usuario)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let mut l: Vec<Trazido> = sqlx::query_as(
        "select t.id, t.tipo, t.quando, t.quando_texto, t.autor, t.titulo, t.texto, t.fonte, t.conferido_em, u.nome as conferido_por \
         from trazidos t left join usuarios u on u.clinica_id = t.clinica_id and u.id = t.conferido_por \
         where t.paciente_id = $1 and ($2 or t.tipo = 'cadastro') and ($3::text is null or t.tipo = $3) \
           and ($4::uuid is null or (t.quando, t.id) < (select x.quando, x.id from trazidos x where x.id = $4)) \
         order by t.quando desc, t.id desc limit $5",
    )
    .bind(id)
    .bind(ve)
    .bind(f.tipo)
    .bind(f.cursor)
    .bind(PAGINA + 1)
    .fetch_all(&mut *tx)
    .await?;
    let codigos: Vec<(String, String)> = sqlx::query_as(
        "select fonte, codigo from paciente_codigos where paciente_id = $1 order by fonte, codigo limit 20",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    // O código liga os arquivos, e por isso entra como veio. Quem não abre prontuário só lê o que tem jeito de código.
    let codigos: Vec<_> =
        codigos.into_iter().filter(|c| ve || tem_a_forma(Assunto::Codigo, &c.1, &Volta::default())).collect();
    let mais = l.len() as i64 > PAGINA;
    l.truncate(PAGINA as usize);
    let cursor = l.last().filter(|_| mais).map(|l| l.id);
    let itens: Vec<Value> = l.into_iter().map(|t| t.json()).collect();
    Ok(Json(
        json!({ "itens": itens, "cursor": cursor, "codigos": codigos.iter().map(|c| json!({ "fonte": c.0, "codigo": c.1 })).collect::<Vec<_>>() }),
    ))
}

pub async fn um(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFichaPaciente)?;
    let mut tx = app.tx(&s).await?;
    let t: Trazido = sqlx::query_as(
        "select t.id, t.tipo, t.quando, t.quando_texto, t.autor, t.titulo, t.texto, t.fonte, t.conferido_em, u.nome as conferido_por \
         from trazidos t left join usuarios u on u.clinica_id = t.clinica_id and u.id = t.conferido_por where t.id = $1 and ($2 or t.tipo = 'cadastro')",
    )
    .bind(id)
    .bind(s.permissoes.tem(Permissao::VerProntuario))
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if t.tipo != "cadastro" {
        sqlx::query("select anota_leitura($2, paciente_id) from trazidos where id = $1")
            .bind(id)
            .bind(s.usuario)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Json(t.json()))
}

impl Trazido {
    fn json(self) -> Value {
        json!({ "id": self.id, "tipo": self.tipo, "quando": Hora(self.quando), "quando_texto": self.quando_texto, "autor": self.autor, "titulo": self.titulo,
            "texto": self.texto, "fonte": self.fonte, "conferido_em": self.conferido_em.map(Hora), "conferido_por": self.conferido_por })
    }
}

#[derive(Deserialize)]
pub struct Conferir {
    conferido: bool,
}

pub async fn confere(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Conferir>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    let mut tx = app.tx(&s).await?;
    let paciente: Uuid = sqlx::query_scalar(
        "update trazidos set conferido_em = case when $2 then now() end, conferido_por = case when $2 then $3::uuid end where id = $1 returning paciente_id",
    )
    .bind(id)
    .bind(c.conferido)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let m = Mudanca {
        acao: if c.conferido { "conferiu_trazido" } else { "desmarcou_trazido" },
        alvo: "paciente",
        id: paciente,
        detalhe: json!({ "registro": id }),
        avisa: Some(("paciente", 0)),
    };
    registra(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(Json(json!({ "conferido": c.conferido })))
}

pub async fn confere_alergia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Conferir>,
) -> Resposta<Json<Value>> {
    s.exige_cuidado()?;
    let mut tx = app.tx(&s).await?;
    let paciente: Uuid = sqlx::query_scalar(
        "update alergias set conferida_em = case when $2 then now() end, conferida_por = case when $2 then $3::uuid end \
         where id = $1 and trazida_de is not null and retirada_em is null returning paciente_id",
    )
    .bind(id)
    .bind(c.conferido)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let m = Mudanca {
        acao: if c.conferido { "conferiu_trazido" } else { "desmarcou_trazido" },
        alvo: "paciente",
        id: paciente,
        detalhe: json!({ "alergia": id }),
        avisa: Some(("paciente", 0)),
    };
    registra(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(Json(json!({ "conferido": c.conferido })))
}
