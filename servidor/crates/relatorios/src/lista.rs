use std::borrow::Cow;

use axum::{
    Json,
    extract::State,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use nucleo::{
    App, Erro, Resposta, Sessao, areas, auditoria,
    banco::Tx,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Postgres, SqlSafeStr, types::Json as Jsonb};
use uuid::Uuid;

use crate::{
    arquivo::{self, Capa},
    forma::{Coluna, Dia, Tabela, Trecho, totais, trecho},
    modelos::{MODELOS, Modelo},
    palavras,
};

/// Na tela e no arquivo. Acima disto ninguém lê, e o servidor não monta um ano inteiro na memória.
const NA_TELA: usize = 500;
pub const NO_ARQUIVO: usize = 20_000;

pub fn pode(s: &Sessao, m: &Modelo) -> bool {
    m.pede.iter().all(|p| s.permissoes.tem(*p))
}

/// O relatório que é um módulo. Os outros vêm com o sistema.
fn modulo(m: &Modelo) -> Option<&'static str> {
    (m.id == "margem").then_some("margem")
}

/// De que profissões é o relatório. Vazio, de todas. O Receita Saúde é destas seis: IN RFB 2.240/2024.
fn das_areas(m: &Modelo) -> &'static [&'static str] {
    if m.id == "receita_saude" {
        &["medica", "odonto", "psicologia", "fisioterapia", "fono", "terapia_ocupacional"]
    } else {
        &[]
    }
}
fn serve(m: &Modelo, areas: &[String]) -> bool {
    let so = das_areas(m);
    so.is_empty() || areas::alguma(areas, so)
}

/// Só os que a pessoa pode abrir. Sem nenhum, a tela nem aparece no menu.
pub async fn quais(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let com_margem = app.modulo_ligado(&s, "margem").await?;
    let mut tx = app.tx(&s).await?;
    let casa = areas::da_casa(&mut tx).await?;
    tx.commit().await?;
    let itens: Vec<Value> = MODELOS
        .iter()
        .filter(|m| pode(&s, m) && (com_margem || modulo(m).is_none()) && serve(m, &casa))
        .map(|m| {
            json!({ "id": m.id, "grupo": m.grupo, "nome": m.nome, "diz": m.diz, "por_profissional": m.por_profissional })
        })
        .collect();
    Ok(Json(json!({ "itens": itens })))
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Formato {
    Csv,
    Xlsx,
}

#[derive(Deserialize)]
pub struct Pedido {
    pub de: Dia,
    pub ate: Dia,
    profissional_id: Option<Uuid>,
    formato: Option<Formato>,
}

#[derive(Serialize)]
struct Pronto {
    id: &'static str,
    nome: &'static str,
    de: Dia,
    ate: Dia,
    #[serde(flatten)]
    tabela: Tabela,
    definicoes: &'static [&'static str],
}

#[derive(Clone, Copy)]
pub struct Periodo<'a> {
    pub fuso: &'a str,
    pub de: Dia,
    pub ate: Dia,
    pub quem: Option<Uuid>,
}

/// A única porta para os números: tela, planilha, RDO e fechamento do dia passam por aqui.
async fn pergunta<T>(
    tx: &mut Tx,
    sql: impl SqlSafeStr,
    m: &'static Modelo,
    p: Periodo<'_>,
    t: Trecho,
    limite: usize,
) -> Resposta<Vec<T>>
where
    T: sqlx::Type<Postgres> + for<'r> sqlx::Decode<'r, Postgres> + Send + Unpin,
{
    Ok(sqlx::query_scalar(sql)
        .bind(p.fuso)
        .bind(p.de)
        .bind(p.ate)
        .bind(p.quem.filter(|_| m.por_profissional))
        .bind(t.i_de)
        .bind(t.i_ate)
        .bind(i64::try_from(limite).unwrap_or(i64::MAX))
        .fetch_all(&mut **tx)
        .await?)
}

/// O relatório com os nomes de coluna que esta clínica usa.
pub async fn roda(
    tx: &mut Tx,
    m: &'static Modelo,
    p: Periodo<'_>,
    t: Trecho,
    limite: usize,
) -> Resposta<Tabela> {
    let mut r = roda_sem_nome(tx, m, p, t, limite).await?;
    r.colunas = colunas_da_casa(tx, m).await?;
    Ok(r)
}

/// O mesmo relatório para quem só usa os números: não pergunta ao banco como a clínica chama o paciente.
pub async fn roda_sem_nome(
    tx: &mut Tx,
    m: &'static Modelo,
    p: Periodo<'_>,
    t: Trecho,
    limite: usize,
) -> Resposta<Tabela> {
    let mut linhas: Vec<Vec<Value>> = pergunta::<Jsonb<Vec<Value>>>(tx, m.sql, m, p, t, limite + 1)
        .await?
        .into_iter()
        .map(|l| l.0)
        .collect();
    let cortada = linhas.len() > limite;
    linhas.truncate(limite);
    if m.id == "equipe" {
        // O histórico guarda códigos. Quem lê o relatório recebe a frase.
        for l in &mut linhas {
            if let [_, Value::String(alvo), Value::String(acao), ..] = &mut l[..] {
                *acao = palavras::fez(alvo, acao);
                *alvo = palavras::onde(alvo);
            }
        }
    }
    Ok(Tabela { colunas: Cow::Borrowed(m.colunas), total: totais(m.colunas, &linhas), linhas, cortada })
}

/// Quantas linhas o relatório tem, até o limite. A consulta é a dele, e o banco não monta o que ninguém vai ler.
pub async fn quantas(
    tx: &mut Tx,
    m: &'static Modelo,
    p: Periodo<'_>,
    t: Trecho,
    limite: usize,
) -> Resposta<i64> {
    let sql = AssertSqlSafe(format!("select count(*) from ({}) x", m.sql));
    Ok(pergunta::<i64>(tx, sql, m, p, t, limite).await?.into_iter().sum())
}

/// Onde só se atende animal, a coluna diz Animal: vale para a tela, a planilha e o papel.
async fn colunas_da_casa(tx: &mut Tx, m: &'static Modelo) -> Resposta<Cow<'static, [Coluna]>> {
    if !m.tem_paciente || areas::chave_do_link(&areas::da_casa(tx).await?) != "telefone" {
        return Ok(Cow::Borrowed(m.colunas));
    }
    Ok(m.colunas
        .iter()
        .map(|c| if c.nome == "Paciente" { Coluna { nome: "Animal", ..*c } } else { *c })
        .collect())
}

/// O que a tela, a planilha e o papel mostram.
pub struct Achado {
    pub modelo: &'static Modelo,
    pub tabela: Tabela,
    /// O profissional do filtro.
    pub quem: Option<String>,
    pub hoje: Dia,
}

/// Procura o relatório, confere quem pode ver e roda. `leva` é quando o resultado sai do sistema.
pub async fn acha(
    app: &App,
    tx: &mut Tx,
    s: &Sessao,
    id: &str,
    b: &Pedido,
    limite: usize,
    leva: Option<&'static str>,
) -> Resposta<Achado> {
    let modelo = MODELOS.iter().find(|m| m.id == id).ok_or(Erro::NaoEncontrado)?;
    for p in modelo.pede {
        s.exige(*p)?;
    }
    if let Some(id) = modulo(modelo) {
        app.exige_modulo(s, id).await?;
    }
    if !das_areas(modelo).is_empty() && !serve(modelo, &areas::da_casa(tx).await?) {
        return Err(Erro::NaoEncontrado);
    }
    let t = trecho(tx, &s.clinica.fuso, b.de, b.ate).await?;
    let quem: Option<String> = match b.profissional_id.filter(|_| modelo.por_profissional) {
        Some(p) => Some(
            sqlx::query_scalar("select nome from profissionais where id = $1")
                .bind(p)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or(Erro::NaoEncontrado)?,
        ),
        None => None,
    };
    let periodo = Periodo { fuso: &s.clinica.fuso, de: b.de, ate: b.ate, quem: b.profissional_id };
    let tabela = roda(tx, modelo, periodo, t, limite).await?;
    if let Some(acao) = leva.filter(|_| modelo.tem_paciente) {
        // Lista de paciente saindo do sistema é o que a lei manda saber depois: quem levou, qual e de quando.
        let d = json!({ "relatorio": modelo.id, "de": b.de, "ate": b.ate, "linhas": tabela.linhas.len() });
        auditoria::registra(tx, s, acao, "relatorio", None, Some(d)).await?;
    }
    Ok(Achado { modelo, tabela, quem, hoje: t.hoje })
}

pub async fn um(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<String>,
    Busca(b): Busca<Pedido>,
) -> Resposta<Response> {
    let limite = if b.formato.is_some() { NO_ARQUIVO } else { NA_TELA };
    let mut tx = app.tx(&s).await?;
    let Achado { modelo: m, tabela, quem, hoje } =
        acha(&app, &mut tx, &s, &id, &b, limite, b.formato.map(|_| "baixou")).await?;
    tx.commit().await?;

    let Some(formato) = b.formato else {
        return Ok(Json(Pronto {
            id: m.id,
            nome: m.nome,
            de: b.de,
            ate: b.ate,
            tabela,
            definicoes: m.definicoes,
        })
        .into_response());
    };
    let br = |d: Dia| format!("{:02}/{:02}/{}", d.0.day(), u8::from(d.0.month()), d.0.year());
    let mut linhas = vec![format!("De {} a {}", br(b.de), br(b.ate))];
    linhas.extend(quem.map(|q| format!("Só {q}")));
    linhas.push(format!("Baixado por {} em {}", s.nome, br(hoje)));
    let capa =
        Capa { titulo: m.nome.into(), clinica: s.clinica.nome.clone(), linhas, definicoes: m.definicoes };
    // Vinte mil linhas levam mais de 1 ms: fora da linha que atende os outros pedidos.
    let bytes = tokio::task::spawn_blocking(move || match formato {
        Formato::Csv => Ok(arquivo::csv(&tabela)),
        Formato::Xlsx => arquivo::xlsx(&capa, &tabela),
    })
    .await
    .map_err(|e| Erro::Interno(format!("arquivo do relatório: {e}")))??;
    let (tipo, fim) = match formato {
        Formato::Csv => ("text/csv; charset=utf-8", "csv"),
        Formato::Xlsx => ("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "xlsx"),
    };
    let nome = format!("attachment; filename=\"{}-{}-a-{}.{fim}\"", m.id, b.de.0, b.ate.0);
    let nome = HeaderValue::from_str(&nome).map_err(|_| Erro::Interno("nome do arquivo".into()))?;
    Ok(([(header::CONTENT_TYPE, HeaderValue::from_static(tipo)), (header::CONTENT_DISPOSITION, nome)], bytes)
        .into_response())
}
