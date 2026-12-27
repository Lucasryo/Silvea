//! Medidas em cima da imagem. A tela mostra a conta enquanto a pessoa arrasta; a que fica gravada é feita aqui, com a
//! escala que o aparelho escreveu no arquivo. Sem escala não há milímetro, e a medida diz isso.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro,
    Permissao::{EditarProntuario, VerProntuario},
    Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    comum::{alcanca, anota, da_profissao, entra, leu, texto},
    estudos::marca,
};

/// Quantos milímetros vale um ponto da imagem, na largura e na altura, ali onde a medida está. Mudou aqui, muda em
/// `web/src/imagens/regra.ts`: as duas contas leem os mesmos exemplos.
pub fn escala(dados: &Value, pontos: &[[f64; 2]]) -> Option<[f64; 2]> {
    if let Some(regioes) = dados["regioes"].as_array() {
        // No ultrassom cada região tem a sua: a medida precisa caber inteira numa só, e ela precisa estar em centímetros.
        return regioes.iter().find_map(|r| {
            let n = |c: &str| r[c].as_f64();
            let (x0, y0, x1, y1) = (n("x0")?, n("y0")?, n("x1")?, n("y1")?);
            let dentro = pontos.iter().all(|[x, y]| *x >= x0 && *x <= x1 + 1.0 && *y >= y0 && *y <= y1 + 1.0);
            let cm = r["ux"] == 3 && r["uy"] == 3;
            (dentro && cm).then_some([n("dx")? * 10.0, n("dy")? * 10.0])
        });
    }
    Some([dados["espaco"][1].as_f64()?, dados["espaco"][0].as_f64()?])
}

pub fn conta(tipo: &str, dados: &Value, p: &[[f64; 2]]) -> Option<(f64, &'static str)> {
    let e = escala(dados, p);
    let anda = |a: [f64; 2], b: [f64; 2], e: [f64; 2]| [(b[0] - a[0]) * e[0], (b[1] - a[1]) * e[1]];
    match (tipo, p) {
        ("distancia", [a, b]) => {
            let [x, y] = anda(*a, *b, e?);
            Some((x.hypot(y), "mm"))
        }
        ("angulo", [a, meio, b]) => {
            // O ângulo não precisa de milímetro, só da proporção do ponto.
            let v =
                dados["aspecto"].as_array().and_then(|v| Some([v.get(1)?.as_f64()?, v.first()?.as_f64()?]));
            let e = e.or(v).unwrap_or([1.0, 1.0]);
            let (u, v) = (anda(*meio, *a, e), anda(*meio, *b, e));
            let g = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]).abs().to_degrees();
            Some((g, "graus"))
        }
        ("elipse", [a, b]) => {
            let [x, y] = anda(*a, *b, e?);
            Some((std::f64::consts::FRAC_PI_4 * x.abs() * y.abs(), "mm2"))
        }
        _ => None,
    }
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    instancia_id: Uuid,
    #[serde(default)]
    quadro: i32,
    tipo: String,
    pontos: Vec<[f64; 2]>,
    nome: Option<String>,
    media: Option<f64>,
    desvio: Option<f64>,
}

async fn uma(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Option<Value>> {
    Ok(sqlx::query_scalar(marca!("where m.id = $1"))
        .bind(id)
        .bind(s.usuario)
        .fetch_optional(&mut **tx)
        .await?)
}

fn confere(n: &Nova, dados: &Value) -> Resposta<()> {
    let quantos = match n.tipo.as_str() {
        "distancia" | "elipse" => 2,
        "angulo" => 3,
        "nota" => 1,
        _ => return Err(Erro::invalido("medida_invalida", "Esta medida não existe.")),
    };
    let lado = |c: &str| dados[c].as_f64().unwrap_or(100_000.0) + 1.0;
    let (w, h) = (lado("colunas"), lado("linhas"));
    let dentro = n
        .pontos
        .iter()
        .all(|[x, y]| x.is_finite() && y.is_finite() && (-1.0..=w).contains(x) && (-1.0..=h).contains(y));
    if n.pontos.len() != quantos || !dentro {
        return Err(Erro::invalido("medida_invalida", "A medida saiu da imagem. Faça de novo."));
    }
    if [n.media, n.desvio].into_iter().flatten().any(|v| !v.is_finite()) {
        return Err(Erro::invalido("medida_invalida", "A média não é um número."));
    }
    Ok(())
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(estudo): Caminho<Uuid>,
    Corpo(n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, EditarProntuario).await?;
    let nome = texto(n.nome.as_deref(), 60, "O nome da medida")?;
    if n.tipo == "nota" && nome.is_none() {
        return Err(Erro::invalido("falta_texto", "Escreva a nota."));
    }
    alcanca(&mut tx, &s, estudo).await?;
    let id = n.id.unwrap_or_else(novo_id);
    if let Some(v) = uma(&mut tx, &s, id).await? {
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(v)));
    }
    let (dados, quadros): (Value, i32) = sqlx::query_as(
        "select i.dados, i.quadros from estudo_instancias i join estudos e on e.clinica_id = i.clinica_id and e.id = i.estudo_id \
         where i.id = $1 and i.estudo_id = $2 and i.situacao = 'pronto' and e.tirado_em is null",
    )
    .bind(n.instancia_id)
    .bind(estudo)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    confere(&n, &dados)?;
    if n.quadro < 0 || n.quadro >= quadros {
        return Err(Erro::invalido("medida_invalida", "Este quadro não existe no filme."));
    }
    let valor = conta(&n.tipo, &dados, &n.pontos);
    sqlx::query(
        "insert into estudo_marcas (clinica_id, id, estudo_id, instancia_id, quadro, tipo, pontos, nome, valor, unidade, media, desvio, feita_por) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(estudo)
    .bind(n.instancia_id)
    .bind(n.quadro)
    .bind(&n.tipo)
    .bind(json!(n.pontos))
    .bind(nome)
    .bind(valor.map(|v| v.0))
    .bind(valor.map(|v| v.1))
    .bind(n.media.filter(|_| n.tipo == "elipse"))
    .bind(n.desvio.filter(|_| n.tipo == "elipse"))
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    anota(&mut tx, &s, ("imagem", "mediu"), estudo, json!({ "marca": id }), ("imagem", estudo)).await?;
    let v = uma(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Deserialize)]
pub struct Mudar {
    versao: i32,
    nome: Option<String>,
}

fn nao_mudou(ha: Option<&Value>) -> Erro {
    match ha {
        None => Erro::NaoEncontrado,
        Some(v) if v["minha"] == false => {
            Erro::conflito("de_outra_pessoa", "Esta medida é de outra pessoa. Só quem mediu muda ou apaga.")
        }
        Some(_) => Erro::VersaoAntiga,
    }
}

/// O nome, que é o que junta as visitas. A medida em si não muda: errou, apaga e faz outra.
pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, EditarProntuario).await?;
    let nome = texto(m.nome.as_deref(), 60, "O nome da medida")?;
    let foi: Option<Uuid> = sqlx::query_scalar(
        "update estudo_marcas set nome = $3, versao = versao + 1 where id = $1 and versao = $2 and feita_por = $4 and apagada_em is null \
           and (tipo <> 'nota' or $3::text is not null) returning estudo_id",
    )
    .bind(id)
    .bind(m.versao)
    .bind(nome)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    let v = uma(&mut tx, &s, id).await?;
    let Some(estudo) = foi else { return Err(nao_mudou(v.as_ref())) };
    anota(&mut tx, &s, ("imagem", "mudou_medida"), estudo, json!({ "marca": id }), ("imagem", estudo))
        .await?;
    tx.commit().await?;
    v.map(Json).ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Versao {
    versao: i32,
}

pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Versao>,
) -> Resposta<StatusCode> {
    let mut tx = entra(&app, &s, EditarProntuario).await?;
    let foi: Option<Uuid> = sqlx::query_scalar(
        "update estudo_marcas set apagada_em = now(), versao = versao + 1 where id = $1 and versao = $2 and feita_por = $3 and apagada_em is null \
         returning estudo_id",
    )
    .bind(id)
    .bind(m.versao)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(estudo) = foi else { return Err(nao_mudou(uma(&mut tx, &s, id).await?.as_ref())) };
    anota(&mut tx, &s, ("imagem", "apagou_medida"), estudo, json!({ "marca": id }), ("imagem", estudo))
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A mesma medida, visita a visita. O nome é que junta; de cada exame vale a última que fizeram.
pub async fn no_tempo(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, VerProntuario).await?;
    leu(&mut tx, &s, paciente).await?;
    let outra = nucleo::areas::de_outra(&mut tx, &s).await?.profissionais;
    let itens: Vec<Value> = sqlx::query_scalar(concat!(
        "with u as (select distinct on (sem_acento(m.nome), m.unidade, m.estudo_id) m.*, e.feito_em from estudo_marcas m \
             join estudos e on e.clinica_id = m.clinica_id and e.id = m.estudo_id \
             where e.paciente_id = $1 and e.tirado_em is null and m.apagada_em is null and m.nome is not null and m.valor is not null and",
        da_profissao!("$2"),
        "\
             order by sem_acento(m.nome), m.unidade, m.estudo_id, m.criada_em desc) \
         select jsonb_build_object('nome', (array_agg(nome order by feito_em desc))[1], 'unidade', unidade, \
             'pontos', jsonb_agg(jsonb_build_object('marca_id', id, 'estudo_id', estudo_id, 'instancia_id', instancia_id, 'quadro', quadro, \
                 'feito_em', to_jsonb(feito_em), 'valor', valor) order by feito_em, id)) \
         from u group by sem_acento(nome), unidade order by max(feito_em) desc, 1 limit 60",
    ))
    .bind(paciente)
    .bind(outra)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    /// Os mesmos exemplos que a tela confere.
    #[test]
    fn a_conta_e_a_mesma_da_tela() {
        let l: Vec<Value> = serde_json::from_str(include_str!("medidas.json")).unwrap();
        assert!(l.len() > 8);
        for c in l {
            let p: Vec<[f64; 2]> = serde_json::from_value(c["pontos"].clone()).unwrap();
            let saiu = conta(c["tipo"].as_str().unwrap(), &c["dados"], &p);
            match c["valor"].as_f64() {
                None => assert!(saiu.is_none(), "{}: {saiu:?}", c["caso"]),
                Some(v) => {
                    let (a, u) = saiu.unwrap_or_else(|| panic!("{}", c["caso"]));
                    assert!((a - v).abs() < 1e-3, "{}: {a} e não {v}", c["caso"]);
                    assert_eq!(u, c["unidade"], "{}", c["caso"]);
                }
            }
        }
    }
}
