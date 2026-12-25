//! Quais áreas a clínica atende. A primeira dá a palavra da tela. Quem escolhe é a Silvea, no painel: aqui só se lê.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    areas::{self, AREAS, AreaDaSaude},
    auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(sqlx::FromRow)]
struct Profissional {
    id: Uuid,
    nome: String,
    conselho: Option<String>,
    /// A que a gerência disse. Vazia, vale o conselho.
    area: Option<String>,
}

impl Profissional {
    fn da(&self, escolhidas: &[String]) -> &'static AreaDaSaude {
        areas::da_pessoa(self.area.as_deref(), self.conselho.as_deref(), escolhidas)
    }
}

/// A escolha da clínica, na ordem dela, a versão e o jeito de trabalhar. Versão zero é quem ainda não escolheu.
async fn escolha(tx: &mut Tx) -> Resposta<(Vec<String>, i32, String)> {
    let achou: Option<(Vec<String>, i32, String)> =
        sqlx::query_as("select areas, versao, jeito from clinica_areas").fetch_optional(&mut **tx).await?;
    Ok(achou.unwrap_or_else(|| (vec![], 0, areas::JEITOS[0].to_owned())))
}

async fn monta(tx: &mut Tx, s: &Sessao) -> Resposta<Value> {
    let (escolhidas, versao, jeito) = escolha(tx).await?;
    let gerencia = s.permissoes.tem(Permissao::GerenciarUsuarios);
    let gente: Vec<Profissional> = if gerencia || s.profissional.is_some() {
        sqlx::query_as(
            "select p.id, p.nome, coalesce(f.conselho, p.conselho) as conselho, p.area \
             from profissionais p left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id \
             where p.id = $1 or ($2 and p.ativo) order by p.ordem, p.nome limit 500",
        )
        .bind(s.profissional)
        .bind(gerencia)
        .fetch_all(&mut **tx)
        .await?
    } else {
        vec![]
    };
    let lugar = |a: &AreaDaSaude| escolhidas.iter().position(|e| e == a.id);
    let mut itens: Vec<&AreaDaSaude> = AREAS.iter().collect();
    itens.sort_by_key(|a| lugar(a).unwrap_or(usize::MAX));
    let itens: Vec<Value> = itens
        .into_iter()
        .map(|a| {
            json!({ "id": a.id, "nome": a.nome, "texto": a.texto, "conselho": a.conselho, "modulos": a.modulos,
                "escolhida": lugar(a).is_some() })
        })
        .collect();
    let principal = areas::da_clinica(&escolhidas)[0];
    let minha = s.profissional.and_then(|id| gente.iter().find(|p| p.id == id)).map(|p| p.da(&escolhidas).id);
    let mut v = json!({ "itens": itens, "palavras": principal.palavras, "minha": minha, "jeito": jeito,
        "ordem": escolhidas,
        "mais": escolhidas.get(1..).unwrap_or_default(), "versao": versao });
    if gerencia {
        v["profissionais"] = gente
            .iter()
            .map(|p| {
                json!({ "id": p.id, "nome": p.nome, "conselho": p.conselho, "area": p.da(&escolhidas).id, "dita": p.area.is_some() })
            })
            .collect();
    }
    Ok(v)
}

pub async fn ve(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let v = monta(&mut tx, &s).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Dele {
    area: Option<String>,
}

pub async fn do_profissional(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Dele>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::GerenciarUsuarios)?;
    if e.area.as_deref().is_some_and(|a| areas::acha(a).is_none()) {
        return Err(Erro::invalido("area_desconhecida", "Esta área não existe."));
    }
    let mut tx = app.tx(&s).await?;
    if let Some(a) = &e.area {
        let (escolhidas, ..) = escolha(&mut tx).await?;
        if areas::da_clinica(&escolhidas).iter().all(|x| x.id != a) {
            return Err(Erro::invalido("fora_da_clinica", "A clínica não tem esta área. Fale com a Silvea."));
        }
    }
    // Igual ao que já era não vira passo: não haveria o que desfazer.
    let (mudou, pessoa): (bool, Option<Uuid>) = sqlx::query_as(
        "with a as (select id, area, usuario_id from profissionais where id = $1 for update), \
             m as (update profissionais p set area = $2, versao = p.versao + 1 from a where p.id = a.id and a.area is distinct from $2 returning p.id) \
         select exists (select from m), usuario_id from a",
    )
    .bind(id)
    .bind(&e.area)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if mudou {
        let d = json!({ "area": e.area });
        auditoria::registra(&mut tx, &s, "mudou_area", "profissional", Some(id), Some(d)).await?;
        // A área vai na sessão: sem isto, a pessoa continuaria na de antes.
        if let Some(p) = pessoa {
            eventos::publica(&mut tx, s.clinica.id, "sessao", p, 0).await?;
        }
    }
    tx.commit().await?;
    if let Some(p) = pessoa.filter(|_| mudou) {
        app.esquece_pessoa(s.clinica.id, p).await;
    }
    Ok(StatusCode::NO_CONTENT)
}
