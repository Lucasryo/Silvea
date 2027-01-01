//! Fechar o mês do caixa: os números que o contador levou não mudam mais. Cancelamento, devolução e Pix que chegam depois
//! caem no mês aberto. Quem recusa o resto é o banco, e reabrir pede PIN e motivo.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Busca, Corpo},
    eventos, novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::{
    contador::{self, Falta, Resumo},
    forma::{Dia, Hora},
};

#[derive(Serialize, FromRow)]
pub struct Fechado {
    pub id: Uuid,
    em: Hora,
    por: Option<String>,
    /// "02/01/2027 às 09:30", na hora da clínica.
    #[serde(skip)]
    quando: String,
}

impl Fechado {
    pub fn escrito(&self) -> String {
        let por = self.por.as_deref().map(|p| format!(" por {p}")).unwrap_or_default();
        format!("Mês fechado em {}{por}: o que mudou depois não está aqui", self.quando)
    }
}

#[derive(Serialize, FromRow)]
struct Reaberto {
    fechado_em: Hora,
    em: Hora,
    por: Option<String>,
    motivo: String,
}

/// Uma parte da pasta, como estava na hora de fechar.
#[derive(FromRow)]
pub struct Guardada {
    pub parte: String,
    pub linhas: Jsonb<Vec<Vec<Value>>>,
}

/// O fechamento que vale neste mês.
pub async fn fechado(tx: &mut Tx, mes: Dia) -> Resposta<Option<Fechado>> {
    Ok(sqlx::query_as(
        "select f.id, f.fechado_em as em, u.nome as por, \
            to_char(f.fechado_em at time zone c.fuso, 'DD/MM/YYYY \"às\" HH24:MI') as quando \
         from caixa_fechamentos f join clinicas c on c.id = f.clinica_id left join usuarios u on u.id = f.fechado_por \
         where f.mes = $1 and f.reaberto_em is null",
    )
    .bind(mes)
    .fetch_optional(&mut **tx)
    .await?)
}

pub async fn pasta(tx: &mut Tx, id: Uuid) -> Resposta<Vec<Guardada>> {
    Ok(sqlx::query_as("select parte, linhas from caixa_pastas where fechamento_id = $1")
        .bind(id)
        .fetch_all(&mut **tx)
        .await?)
}

#[derive(Serialize)]
pub struct Mes {
    mes: String,
    /// O mês ainda não acabou: não se fecha.
    corre: bool,
    fechado: Option<Fechado>,
    reabertos: Vec<Reaberto>,
    entrou: i64,
    saiu: i64,
    taxas: i64,
    sobra: i64,
    /// O que ainda dá para acertar antes de fechar.
    falta: Vec<Falta>,
}

async fn monta(tx: &mut Tx, mes: String, r: Resumo) -> Resposta<Mes> {
    let (de, _) = contador::limites(&mes)?;
    let reabertos = sqlx::query_as(
        "select f.fechado_em, f.reaberto_em as em, u.nome as por, f.reaberto_motivo as motivo from caixa_fechamentos f \
         left join usuarios u on u.id = f.reaberto_por where f.mes = $1 and f.reaberto_em is not null order by f.reaberto_em desc limit 20",
    )
    .bind(de)
    .fetch_all(&mut **tx)
    .await?;
    let Resumo { corre, fechado, entrou, saiu, taxas, sobra, falta, .. } = r;
    Ok(Mes { mes, corre, fechado, reabertos, entrou, saiu, taxas, sobra, falta })
}

#[derive(Deserialize)]
pub struct Quando {
    mes: String,
}

/// `GET /caixa/mes`: se o mês está fechado, e com que números. Aberto, os de agora e o que falta acertar.
pub async fn ve(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Quando>) -> Resposta<Json<Mes>> {
    s.exige(Permissao::VerFinanceiro)?;
    let com_repasse = app.modulo_ligado(&s, "repasses").await?;
    let mut tx = app.tx(&s).await?;
    let r = contador::soma(&mut tx, &s, &q.mes, com_repasse).await?;
    let m = monta(&mut tx, q.mes, r).await?;
    tx.commit().await?;
    Ok(Json(m))
}

/// Daqui até o fim, ninguém confirma, cancela nem muda dinheiro confirmado nesta clínica.
async fn fila(tx: &mut Tx, s: &Sessao) -> Resposta<()> {
    sqlx::query("select fila_do_caixa($1)").bind(s.clinica.id).execute(&mut **tx).await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Fechar {
    mes: String,
    /// A sobra que a tela mostrou.
    conferido: i64,
    pin: String,
}

pub async fn fecha(State(app): State<App>, Quem(s): Quem, Corpo(f): Corpo<Fechar>) -> Resposta<Json<Mes>> {
    s.exige(Permissao::EditarFinanceiro)?;
    let (de, _) = contador::limites(&f.mes)?;
    let com_repasse = app.modulo_ligado(&s, "repasses").await?;
    app.exige_pin(&s, &f.pin).await?;
    let mut tx = app.tx(&s).await?;
    fila(&mut tx, &s).await?;
    if fechado(&mut tx, de).await?.is_some() {
        // Dois cliques: o segundo recebe o mês que o primeiro fechou.
        let r = contador::soma(&mut tx, &s, &f.mes, com_repasse).await?;
        if r.sobra != f.conferido {
            return Err(Erro::conflito("caixa_fechado", "Este mês já foi fechado com outro total."));
        }
        let m = monta(&mut tx, f.mes, r).await?;
        tx.commit().await?;
        return Ok(Json(m));
    }
    let (r, guarda) = contador::guarda(&mut tx, &s, &f.mes, com_repasse).await?;
    if r.corre {
        return Err(Erro::invalido(
            "mes_invalido",
            "Este mês ainda não acabou. Ele fecha a partir do dia 1º.",
        ));
    }
    if r.sobra != f.conferido {
        return Err(Erro::conflito(
            "total_mudou",
            "O total mudou desde que a tela abriu. Confira os números e feche de novo.",
        ));
    }
    let id = novo_id();
    sqlx::query(
        "insert into caixa_fechamentos (clinica_id, id, mes, entrou, saiu, taxas, fechado_por) values ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(de)
    .bind(r.entrou)
    .bind(r.saiu)
    .bind(r.taxas)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    for g in guarda {
        sqlx::query(
            "insert into caixa_pastas (clinica_id, fechamento_id, parte, linhas) values ($1, $2, $3, $4)",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(g.parte)
        .bind(g.linhas)
        .execute(&mut *tx)
        .await?;
    }
    let d = json!({ "mes": de, "entrou": r.entrou, "saiu": r.saiu, "sobra": r.sobra });
    auditoria::registra(&mut tx, &s, "fechou_mes", "caixa", Some(id), Some(d)).await?;
    eventos::publica(&mut tx, s.clinica.id, "caixa", id, 1).await?;
    let r = contador::soma(&mut tx, &s, &f.mes, com_repasse).await?;
    let m = monta(&mut tx, f.mes, r).await?;
    tx.commit().await?;
    Ok(Json(m))
}

#[derive(Deserialize)]
pub struct Reabrir {
    mes: String,
    pin: String,
    motivo: Option<String>,
}

pub async fn reabre(State(app): State<App>, Quem(s): Quem, Corpo(a): Corpo<Reabrir>) -> Resposta<Json<Mes>> {
    s.exige(Permissao::EditarFinanceiro)?;
    let (de, _) = contador::limites(&a.mes)?;
    let porque = a.motivo.map(|m| m.trim().to_owned()).filter(|m| (3..=300).contains(&m.chars().count()));
    let porque = porque.ok_or_else(|| Erro::invalido("falta_motivo", "Diga por que o mês volta a abrir."))?;
    let com_repasse = app.modulo_ligado(&s, "repasses").await?;
    app.exige_pin(&s, &a.pin).await?;
    let mut tx = app.tx(&s).await?;
    fila(&mut tx, &s).await?;
    let id: Option<Uuid> = sqlx::query_scalar(
        "update caixa_fechamentos set reaberto_em = now(), reaberto_por = $2, reaberto_motivo = $3 \
         where mes = $1 and reaberto_em is null returning id",
    )
    .bind(de)
    .bind(s.usuario)
    .bind(&porque)
    .fetch_optional(&mut *tx)
    .await?;
    let id = id.ok_or_else(|| Erro::conflito("mes_aberto", "O caixa deste mês já está aberto."))?;
    let d = json!({ "mes": de, "motivo": porque });
    auditoria::registra(&mut tx, &s, "reabriu_mes", "caixa", Some(id), Some(d)).await?;
    eventos::publica(&mut tx, s.clinica.id, "caixa", id, 2).await?;
    let r = contador::soma(&mut tx, &s, &a.mes, com_repasse).await?;
    let m = monta(&mut tx, a.mes, r).await?;
    tx.commit().await?;
    Ok(Json(m))
}
