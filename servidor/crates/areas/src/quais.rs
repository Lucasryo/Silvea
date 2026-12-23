//! Quais áreas a clínica atende. A primeira dá a palavra da tela, e escolher uma liga as ferramentas dela.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    areas::{self, AREAS, AreaDaSaude},
    auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos, modulos,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

/// `CRM 123456 SP` vira `CRM`. O campo curto só tem a sigla.
fn sigla(conselho: &str) -> &str {
    let t = conselho.trim();
    t.find(|c: char| !c.is_alphabetic()).map_or(t, |i| &t[..i])
}

/// A área de quem tem este conselho. CREFITO serve a duas: vale a que a clínica atende.
fn pelo_conselho(conselho: Option<&str>, escolhidas: &[String]) -> Option<&'static AreaDaSaude> {
    let s = sigla(conselho?);
    let serve = |a: &&AreaDaSaude| a.conselho.iter().any(|c| c.eq_ignore_ascii_case(s));
    AREAS
        .iter()
        .filter(serve)
        .find(|a| escolhidas.iter().any(|e| e == a.id))
        .or_else(|| areas::do_conselho(s))
}

#[derive(sqlx::FromRow)]
struct Profissional {
    id: Uuid,
    nome: String,
    conselho: Option<String>,
    /// A que a gerência disse. Vazia, vale o conselho.
    area: Option<String>,
}

impl Profissional {
    fn da(&self, escolhidas: &[String]) -> Option<&'static AreaDaSaude> {
        self.area
            .as_deref()
            .and_then(areas::acha)
            .or_else(|| pelo_conselho(self.conselho.as_deref(), escolhidas))
    }
}

/// A escolha da clínica, na ordem dela, e a versão. Zero é quem ainda não escolheu.
async fn escolha(tx: &mut Tx) -> Resposta<(Vec<String>, i32)> {
    let achou: Option<(Vec<String>, i32)> =
        sqlx::query_as("select areas, versao from clinica_areas").fetch_optional(&mut **tx).await?;
    Ok(achou.unwrap_or_default())
}

async fn monta(tx: &mut Tx, s: &Sessao) -> Resposta<Value> {
    let (escolhidas, versao) = escolha(tx).await?;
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
    let principal = escolhidas.first().and_then(|a| areas::acha(a)).unwrap_or(&AREAS[0]);
    let minha =
        s.profissional.and_then(|id| gente.iter().find(|p| p.id == id)).and_then(|p| p.da(&escolhidas));
    let mut v = json!({ "itens": itens, "palavras": principal.palavras, "minha": minha.map(|a| a.id),
        "ordem": escolhidas,
        "mais": escolhidas.get(1..).unwrap_or_default(), "versao": versao });
    if gerencia {
        v["profissionais"] = gente
            .iter()
            .map(|p| {
                json!({ "id": p.id, "nome": p.nome, "conselho": p.conselho, "area": p.da(&escolhidas).map(|a| a.id), "dita": p.area.is_some() })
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
pub struct Escolha {
    areas: Vec<String>,
    versao: i32,
}

pub async fn escolhe(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Escolha>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let mut escolhidas: Vec<&'static AreaDaSaude> = vec![];
    for id in &e.areas {
        let a = areas::acha(id).ok_or_else(|| {
            Erro::invalido("area_desconhecida", "Uma das áreas não existe. Recarregue a tela.")
        })?;
        if !escolhidas.iter().any(|x| x.id == a.id) {
            escolhidas.push(a);
        }
    }
    if escolhidas.is_empty() {
        return Err(Erro::invalido("sem_area", "Escolha pelo menos uma área."));
    }
    let ids: Vec<&str> = escolhidas.iter().map(|a| a.id).collect();

    let mut tx = app.tx(&s).await?;
    let ajustes = modulos::le(&mut tx, s.clinica.id).await?;
    let (mut ligou, mut fora): (Vec<&str>, Vec<&str>) = (vec![], vec![]);
    for id in escolhidas.iter().flat_map(|a| a.modulos) {
        let Some(m) = modulos::acha(id) else { continue };
        if ligou.contains(id) || fora.contains(id) {
            continue;
        }
        if ajustes.get(*id).is_some_and(|a| a.fora.is_some()) {
            fora.push(id);
        } else if modulos::estado(&ajustes, m) == "desligado" {
            ligou.push(id);
        }
    }
    let (antes, versao) = escolha(&mut tx).await?;
    if versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    let mudou = antes != ids;
    if mudou {
        let gravou = sqlx::query(
            "insert into clinica_areas (clinica_id, areas) values ($1, $2) \
             on conflict (clinica_id) do update set areas = $2, versao = clinica_areas.versao + 1 where clinica_areas.versao = $3",
        )
        .bind(s.clinica.id)
        .bind(&ids)
        .bind(e.versao)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if gravou == 0 {
            return Err(Erro::VersaoAntiga);
        }
    }
    if !ligou.is_empty() {
        // Quem já tinha escolhido cargos ou pessoas continua com a escolha: aqui só muda de desligado para ligado.
        sqlx::query(
            "insert into modulos_clinica (clinica_id, modulo, estado) select $1, m, 'ligado' from unnest($2::text[]) m \
             on conflict (clinica_id, modulo) do update set estado = 'ligado', versao = modulos_clinica.versao + 1",
        )
        .bind(s.clinica.id)
        .bind(&ligou)
        .execute(&mut *tx)
        .await?;
    }
    if mudou || !ligou.is_empty() {
        let d = json!({ "areas": ids, "ligou": ligou });
        auditoria::registra(&mut tx, &s, "mudou_areas", "clinica", Some(s.clinica.id), Some(d)).await?;
        eventos::publica(&mut tx, s.clinica.id, "modulos", s.clinica.id, versao + 1).await?;
    }
    let mut v = monta(&mut tx, &s).await?;
    tx.commit().await?;
    app.esquece_modulos(s.clinica.id).await;
    v["ligou"] = json!(ligou);
    v["fora"] = json!(fora);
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
    // Igual ao que já era não vira passo: não haveria o que desfazer.
    let mudou: bool = sqlx::query_scalar(
        "with a as (select id, area from profissionais where id = $1 for update), \
             m as (update profissionais p set area = $2, versao = p.versao + 1 from a where p.id = a.id and a.area is distinct from $2 returning p.id) \
         select exists (select from m) from a",
    )
    .bind(id)
    .bind(&e.area)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if mudou {
        let d = json!({ "area": e.area });
        auditoria::registra(&mut tx, &s, "mudou_area", "profissional", Some(id), Some(d)).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn conselho_diz_a_area_e_a_clinica_desempata() {
        let nenhuma: Vec<String> = vec![];
        let id = |c: &str, e: &[String]| pelo_conselho(Some(c), e).map(|a| a.id);
        assert_eq!(id("CRM 123456 SP", &nenhuma), Some("medica"));
        assert_eq!(id("CRFa 2-1234", &nenhuma), Some("fono"));
        assert_eq!(id("crn", &nenhuma), Some("nutricao"));
        assert_eq!(id("CREFITO-3/1234", &nenhuma), Some("fisioterapia"));
        assert_eq!(id("CREFITO 3", &["terapia_ocupacional".into()]), Some("terapia_ocupacional"));
        assert_eq!(id("OAB 1", &nenhuma), None);
        assert_eq!(pelo_conselho(None, &nenhuma).map(|a| a.id), None);
    }

    /// Escolher uma área liga os módulos dela sozinhos: nenhum pode precisar de outro que ela não liga.
    #[test]
    fn modulo_de_area_nao_precisa_de_outro() {
        for a in AREAS {
            for m in a.modulos {
                let baixo = modulos::acha(m).and_then(|m| m.depende);
                assert!(baixo.is_none_or(|b| a.modulos.contains(&b)), "{}: {m}", a.id);
            }
        }
    }
}
