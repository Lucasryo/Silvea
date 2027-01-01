//! Planilha que entra: enviar, conferir as colunas, ver o que vai entrar, confirmar e, se for o caso, desfazer.
//! Nada entra antes de a pessoa confirmar.

mod entende;
pub mod mudanca;
mod trabalho;

use axum::{
    Json,
    body::Body,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use time::OffsetDateTime;
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::comum::{Hora, Mudanca, motivo, registra};
use entende::{Achada, campos, reconhece};

pub const ARQUIVO_MAX: usize = 10 << 20;
/// Duas planilhas abertas por vez em cada servidor. A terceira espera sem gastar memória: o arquivo só é lido depois.
static ABRINDO: Semaphore = Semaphore::const_new(2);
const PAGINA: i64 = 100;

const TIPOS: [&str; 3] = ["pacientes", "agenda", "procedimentos"];

fn pode(s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::ConfigurarModulos)
}

#[derive(Deserialize)]
pub struct Envio {
    id: Option<Uuid>,
    #[serde(default)]
    tipo: String,
    nome: Option<String>,
}

pub async fn envia(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(e): Busca<Envio>,
    corpo: Body,
) -> Resposta<(StatusCode, Json<Value>)> {
    pode(&s)?;
    if !TIPOS.contains(&e.tipo.as_str()) {
        return Err(Erro::invalido("tipo_desconhecido", "Escolha pacientes, agenda ou procedimentos."));
    }
    let id = e.id.unwrap_or_else(novo_id);
    let nome: String = e.nome.unwrap_or_default().chars().filter(|c| !c.is_control()).take(160).collect();
    let nome = if nome.trim().is_empty() { "planilha".into() } else { nome.trim().to_owned() };
    let mut tx = app.tx(&s).await?;
    // Quem mandou e nunca confirmou deixou nome e CPF parados aqui. Uma semana é tempo de decidir.
    sqlx::query(
        "delete from importacoes where id in (select id from importacoes where situacao in ('recebendo','lida','conferindo','conferida') and mudanca_id is null \
           and criada_em < now() - case situacao when 'recebendo' then interval '1 hour' else interval '7 days' end \
           order by criada_em limit 2 for update skip locked)",
    )
    .execute(&mut *tx)
    .await?;
    let ja = sqlx::query("select 1 from importacoes where id = $1 and situacao <> 'recebendo'")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    if ja.is_some() {
        // A resposta se perdeu e a tela mandou de novo.
        let r = detalhe(&mut tx, id).await?;
        tx.commit().await?;
        return Ok((StatusCode::CREATED, Json(r)));
    }
    tx.commit().await?;

    let vaga = ABRINDO.acquire().await.map_err(|e| Erro::Interno(e.to_string()))?;
    let bytes = axum::body::to_bytes(corpo, ARQUIVO_MAX).await.map_err(|_| {
        Erro::invalido("arquivo_grande", "Não recebi o arquivo inteiro. O limite é de 10 MB.")
    })?;
    let tipo = e.tipo.clone();
    let (colunas, linhas) =
        tokio::task::spawn_blocking(move || planilha::le(&bytes).map(|t| reconhece(&tipo, t)))
            .await
            .map_err(|e| Erro::Interno(e.to_string()))??;
    drop(vaga);
    if linhas.is_empty() {
        return Err(Erro::invalido(
            "planilha_vazia",
            "Só achei o cabeçalho. Não há nenhuma linha para entrar.",
        ));
    }

    let mut tx = app.tx(&s).await?;
    let nova = sqlx::query(
        "insert into importacoes (clinica_id, id, tipo, arquivo, colunas, total, criada_por) \
         values ($1, $2, $3, $4, $5, $6, $7) on conflict do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&e.tipo)
    .bind(nome)
    .bind(J(&colunas))
    .bind(i32::try_from(linhas.len()).unwrap_or(i32::MAX))
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    if nova.rows_affected() == 0 {
        return Err(Erro::conflito("ja_enviando", "Este arquivo já está chegando por outra tela."));
    }
    tx.commit().await?;
    // Em lotes, cada um na sua transação: ninguém espera por vinte mil linhas.
    for lote in linhas.chunks(1000) {
        let n: Vec<i32> = lote.iter().map(|l| l.0).collect();
        let c: Vec<Value> = lote.iter().map(|l| json!(l.1)).collect();
        let mut tx = app.tx(&s).await?;
        sqlx::query(
            "insert into importacao_linhas (clinica_id, importacao_id, n, celulas) select $1, $2, * from unnest($3::int[], $4::jsonb[])",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(n)
        .bind(c)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
    }
    let mut tx = app.tx(&s).await?;
    sqlx::query("update importacoes set situacao = 'lida' where id = $1").bind(id).execute(&mut *tx).await?;
    let r = detalhe(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(r)))
}

#[derive(sqlx::FromRow)]
struct Importacao {
    id: Uuid,
    tipo: String,
    arquivo: String,
    situacao: String,
    colunas: J<Vec<Achada>>,
    total: i32,
    andou: i32,
    criada_por: String,
    criada_em: OffsetDateTime,
    confirmada_em: Option<OffsetDateTime>,
    desfeita_em: Option<OffsetDateTime>,
    versao: i32,
}

const LINHA: &str = "select i.id, i.tipo, i.arquivo, i.situacao, i.colunas, i.total, i.andou, u.nome as criada_por, i.criada_em, \
     i.confirmada_em, i.desfeita_em, i.versao from importacoes i join usuarios u on u.clinica_id = i.clinica_id and u.id = i.criada_por";

impl Importacao {
    fn resumo(&self) -> Value {
        json!({
            "id": self.id, "tipo": self.tipo, "arquivo": self.arquivo, "situacao": self.situacao, "total": self.total,
            "andou": self.andou, "criada_por": self.criada_por, "criada_em": Hora(self.criada_em),
            "confirmada_em": self.confirmada_em.map(Hora), "desfeita_em": self.desfeita_em.map(Hora), "versao": self.versao,
        })
    }
}

async fn detalhe(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    // Texto fixo, montado só com a lista de colunas acima.
    let i: Importacao =
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{LINHA} where i.id = $1 and i.mudanca_id is null")))
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    let contas: Value = sqlx::query_scalar(
        "select coalesce(jsonb_object_agg(situacao, n), '{}') || jsonb_build_object('com_aviso', coalesce(sum(a), 0), \
             'mesmo_nome', coalesce(sum(m), 0)) \
         from (select situacao, count(*) as n, count(porque) filter (where situacao = 'nova' and alvo_id is null) as a, \
                 count(alvo_id) filter (where situacao = 'nova') as m \
               from importacao_linhas where importacao_id = $1 group by situacao) x",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    let mut r = i.resumo();
    let lista = campos(&i.tipo);
    if i.tipo == "pacientes" {
        // Só quantos: o que é de cada um está na ficha, para quem atende conferir.
        r["com_alergia"] = sqlx::query_scalar::<_, i64>(
            "select (select count(*) from importacao_linhas where importacao_id = $1 and situacao = 'nova' and dados ? 'alergias') \
                  + (select count(distinct paciente_id) from alergias where trazida_de = $1)",
        )
        .bind(id)
        .fetch_one(&mut **tx)
        .await?
        .into();
    }
    r["colunas"] = json!(i.colunas.0);
    r["contas"] = contas;
    r["campos"] = lista
        .iter()
        .map(|c| json!({ "id": c.campo.id, "nome": c.campo.nome, "obrigatorio": c.obrigatorio }))
        .collect();
    r["faltam"] = lista
        .iter()
        .filter(|c| c.obrigatorio && !i.colunas.iter().any(|a| a.campo.as_deref() == Some(c.campo.id)))
        .map(|c| c.campo.id)
        .collect();
    Ok(r)
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    // Texto fixo, montado só com a lista de colunas acima.
    let l: Vec<Importacao> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{LINHA} where i.situacao <> 'recebendo' and i.mudanca_id is null order by i.criada_em desc, i.id desc limit 50"
    )))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l.iter().map(Importacao::resumo).collect::<Vec<_>>() })))
}

pub async fn uma(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let r = detalhe(&mut tx, id).await?;
    let parada: bool = sqlx::query_scalar(
        "select situacao in ('conferindo','entrando','desfazendo') and vivo_em < now() - interval '20 seconds' \
         from importacoes where id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .flatten()
    .unwrap_or(false);
    tx.commit().await?;
    if parada {
        // O servidor que fazia caiu. Continua daqui, de onde parou.
        trabalho::comeca(app, s.clinica.clone(), id);
    }
    Ok(Json(r))
}

#[derive(Deserialize)]
pub struct Filtro {
    situacao: Option<String>,
    cursor: Option<i32>,
}

#[derive(sqlx::FromRow)]
struct Vista {
    n: i32,
    situacao: String,
    porque: Option<String>,
    alvo_id: Option<Uuid>,
    nome: Option<String>,
    celulas: Option<Value>,
}

pub async fn linhas(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Value>> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    // Quem não abre o prontuário vê que a linha existe e por que ficou de fora, sem ler o que está escrito nela.
    let tipo: Option<String> = sqlx::query_scalar("select tipo from importacoes where id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let esconde = tipo.is_some_and(|t| mudanca::e_clinico(&t)) && !s.permissoes.tem(Permissao::VerProntuario);
    let mut l: Vec<Vista> = sqlx::query_as(
        "select l.n, l.situacao, l.porque, l.alvo_id, coalesce(l.dados->>'nome', l.dados->>'paciente', p.nome, r.nome) as nome, l.celulas \
         from importacao_linhas l left join pacientes p on p.clinica_id = l.clinica_id and p.id = l.alvo_id \
         left join procedimentos r on r.clinica_id = l.clinica_id and r.id = l.alvo_id \
         where l.importacao_id = $1 and l.n > $2 and ($3::text is null or l.situacao = $3 \
             or $3 = 'mesmo_nome' and l.situacao = 'nova' and l.alvo_id is not null) order by l.n limit $4",
    )
    .bind(id)
    .bind(f.cursor.unwrap_or(0))
    .bind(f.situacao)
    .bind(PAGINA + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mais = l.len() as i64 > PAGINA;
    if mais {
        l.pop();
    }
    let cursor = l.last().filter(|_| mais).map(|l| l.n);
    let itens: Vec<Value> = l
        .into_iter()
        .map(|l| json!({ "linha": l.n, "situacao": l.situacao, "porque": l.porque, "alvo_id": l.alvo_id, "nome": l.nome, "celulas": l.celulas.filter(|_| !esconde) }))
        .collect();
    Ok(Json(json!({ "itens": itens, "cursor": cursor })))
}

/// Uma célula de planilha. Texto que começa como fórmula rodaria no computador de quem abre; telefone com `+` não roda.
fn celula(t: &str) -> String {
    let formula = t.starts_with(['=', '+', '@', '\t', '\r', '-'])
        && !t.chars().all(|c| c.is_ascii_digit() || " ()+-.,".contains(c));
    let t = if formula { format!("'{t}") } else { t.to_owned() };
    if t.contains([';', '"', '\n', '\r']) { format!("\"{}\"", t.replace('"', "\"\"")) } else { t }
}

/// Só as linhas que ficaram de fora, com as colunas do arquivo e o motivo no fim. Consertou, manda este mesmo arquivo.
pub async fn fora(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Response> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let (arquivo, J(colunas)): (String, J<Vec<Achada>>) =
        sqlx::query_as("select arquivo, colunas from importacoes where id = $1 and mudanca_id is null")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    let l: Vec<(i32, J<Vec<String>>, Option<String>)> = sqlx::query_as(
        "select n, celulas, porque from importacao_linhas \
         where importacao_id = $1 and situacao in ('erro','repete') and celulas is not null order by n",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut t = String::from("\u{feff}");
    for c in &colunas {
        t.push_str(&celula(&c.nome));
        t.push(';');
    }
    t.push_str("Linha no arquivo;Por que ficou de fora\r\n");
    for (n, J(celulas), porque) in l {
        for i in 0..colunas.len() {
            t.push_str(&celula(celulas.get(i).map_or("", String::as_str)));
            t.push(';');
        }
        t.push_str(&format!("{n};{}\r\n", celula(porque.as_deref().unwrap_or_default())));
    }
    // Só letra simples no nome: o cabeçalho não leva acento.
    let base = entende::limpo(arquivo.rsplit_once('.').map_or(arquivo.as_str(), |a| a.0)).replace(' ', "-");
    let base: String = base.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(60).collect();
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"ficou-de-fora-{base}.csv\"")),
        ],
        t,
    )
        .into_response())
}

/// Muda a situação e põe o trabalho para andar. Só passa quem viu a versão de agora.
async fn vira(tx: &mut Tx, id: Uuid, versao: i32, de: &[&str], para: &str) -> Resposta<()> {
    let r: Option<(String, i32)> = sqlx::query_as(
        "select situacao, versao from importacoes where id = $1 and mudanca_id is null for update",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let (agora, v) = r.ok_or(Erro::NaoEncontrado)?;
    if v != versao {
        return Err(Erro::VersaoAntiga);
    }
    if !de.contains(&agora.as_str()) {
        return Err(Erro::conflito("passo_errado", "Esta importação não está neste passo."));
    }
    sqlx::query(
        "update importacoes set situacao = $2, andou = 0, passou = 0, vivo_em = now(), versao = versao + 1 where id = $1",
    )
    .bind(id)
    .bind(para)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Conferir {
    versao: i32,
    /// Um campo por coluna do arquivo, na ordem. Nulo é coluna que não entra. Sem a lista, vale o que foi reconhecido.
    colunas: Option<Vec<Option<String>>>,
}

pub async fn confere(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Conferir>,
) -> Resposta<(StatusCode, Json<Value>)> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    vira(&mut tx, id, c.versao, &["lida", "conferida"], "conferindo").await?;
    let (tipo, J(mut colunas)): (String, J<Vec<Achada>>) =
        sqlx::query_as("select tipo, colunas from importacoes where id = $1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    let lista = campos(&tipo);
    if let Some(novas) = c.colunas {
        if novas.len() != colunas.len() {
            return Err(Erro::invalido("colunas_erradas", "Diga o que é cada coluna do arquivo."));
        }
        for (a, n) in colunas.iter_mut().zip(novas) {
            a.campo = n;
        }
    }
    let mut ditos: Vec<&str> = colunas.iter().filter_map(|a| a.campo.as_deref()).collect();
    if ditos.iter().any(|d| !lista.iter().any(|c| c.campo.id == *d)) {
        return Err(Erro::invalido("colunas_erradas", "Há uma coluna com um campo que não existe."));
    }
    ditos.sort_unstable();
    // Duas colunas de alergia, ou de remédio, se juntam na mesma ficha. Nos outros campos, uma apagaria a outra.
    if ditos.windows(2).any(|d| d[0] == d[1] && !matches!(d[0], "alergias" | "remedios")) {
        return Err(Erro::invalido("coluna_repetida", "Duas colunas estão com o mesmo campo. Deixe só uma."));
    }
    if let Some(f) = lista.iter().find(|c| c.obrigatorio && !ditos.contains(&c.campo.id)) {
        let m = format!("Falta dizer qual coluna é {}.", f.campo.nome.to_lowercase());
        return Err(Erro::invalido("falta_coluna", m));
    }
    sqlx::query("update importacoes set colunas = $2 where id = $1")
        .bind(id)
        .bind(J(&colunas))
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "update importacao_linhas set situacao = 'lida', dados = null, porque = null, alvo_id = null \
         where importacao_id = $1 and situacao <> 'lida'",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let r = detalhe(&mut tx, id).await?;
    tx.commit().await?;
    trabalho::comeca(app, s.clinica.clone(), id);
    Ok((StatusCode::ACCEPTED, Json(r)))
}

/// Das linhas com o nome de uma ficha que já existe, quais são outra pessoa.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Outras {
    Linhas(Vec<i32>),
    /// `true`: todas são outra pessoa. `false`: nenhuma.
    Todas(bool),
}

#[derive(Deserialize)]
pub struct Confirmar {
    versao: i32,
    outras: Option<Outras>,
    /// As colunas com `cuidado` que a pessoa disse que podem ficar de fora, pela posição no arquivo.
    #[serde(default)]
    fora: Vec<usize>,
}

/// Nome igual não diz se é a mesma pessoa: quem traz a planilha diz. A mesma fica de fora, e a ficha dela não muda.
async fn separa_mesmo_nome(tx: &mut Tx, id: Uuid, outras: Option<Outras>) -> Resposta<()> {
    let duvida = sqlx::query(
        "select 1 from importacao_linhas where importacao_id = $1 and situacao = 'nova' and alvo_id is not null limit 1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    if duvida.is_none() {
        return Ok(());
    }
    let (todas, linhas) = match outras {
        Some(Outras::Todas(t)) => (t, vec![]),
        Some(Outras::Linhas(l)) => (false, l),
        None => {
            return Err(Erro::conflito(
                "mesmo_nome",
                "Há gente com o nome de uma ficha que já existe. Diga quem é outra pessoa.",
            ));
        }
    };
    sqlx::query(
        "update importacao_linhas set situacao = case when $2 or n = any($3) then 'nova' else 'repete' end, \
             alvo_id = case when $2 or n = any($3) then null else alvo_id end, \
             porque = case when $2 or n = any($3) then null else 'Você disse que é a mesma pessoa da ficha que já existe.' end \
         where importacao_id = $1 and situacao = 'nova' and alvo_id is not null",
    )
    .bind(id)
    .bind(todas)
    .bind(linhas)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn confirma(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Confirmar>,
) -> Resposta<(StatusCode, Json<Value>)> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    vira(&mut tx, id, c.versao, &["conferida"], "entrando").await?;
    separa_mesmo_nome(&mut tx, id, c.outras).await?;
    let J(colunas): J<Vec<Achada>> = sqlx::query_scalar("select colunas from importacoes where id = $1")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    // Alergia, remédio em uso e convênio não somem calados: sem um sim, a planilha inteira espera.
    if let Some((_, a)) = colunas
        .iter()
        .enumerate()
        .find(|(i, a)| a.campo.is_none() && a.cuidado.is_some() && !c.fora.contains(i))
    {
        let m =
            format!("A coluna \"{}\" não vai entrar. Diga o que ela é, ou que pode ficar de fora.", a.nome);
        return Err(Erro::conflito("coluna_sem_resposta", m));
    }
    let de_fora = colunas.iter().filter(|a| a.campo.is_none() && !a.exemplos.is_empty()).count();
    // Quem confirma é quem responde: é o nome dela que fica no histórico e em cada horário marcado.
    let novas: i64 = sqlx::query_scalar(
        "with i as (update importacoes set confirmada_em = now(), criada_por = $2 where id = $1) \
         select count(*) from importacao_linhas where importacao_id = $1 and situacao = 'nova'",
    )
    .bind(id)
    .bind(s.usuario)
    .fetch_one(&mut *tx)
    .await?;
    if novas == 0 {
        return Err(Erro::conflito("nada_para_entrar", "Nenhuma linha desta planilha pode entrar."));
    }
    let m = Mudanca {
        acao: "importou",
        alvo: "importacao",
        id,
        detalhe: json!({ "linhas": novas, "colunas_de_fora": de_fora }),
        avisa: None,
    };
    registra(&mut tx, &s, m).await?;
    let r = detalhe(&mut tx, id).await?;
    tx.commit().await?;
    trabalho::comeca(app, s.clinica.clone(), id);
    Ok((StatusCode::ACCEPTED, Json(r)))
}

#[derive(Deserialize)]
pub struct Desfazer {
    versao: i32,
    pin: String,
    motivo: String,
}

pub async fn desfaz(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(d): Corpo<Desfazer>,
) -> Resposta<(StatusCode, Json<Value>)> {
    pode(&s)?;
    let motivo = motivo(&d.motivo)?;
    app.exige_pin(&s, &d.pin).await?;
    let mut tx = app.tx(&s).await?;
    vira(&mut tx, id, d.versao, &["pronta"], "desfazendo").await?;
    sqlx::query("update importacoes set desfeita_por = $2, desfeita_motivo = $3 where id = $1")
        .bind(id)
        .bind(s.usuario)
        .bind(&motivo)
        .execute(&mut *tx)
        .await?;
    let m = Mudanca {
        acao: "desfez_importacao",
        alvo: "importacao",
        id,
        detalhe: json!({ "motivo": motivo }),
        avisa: None,
    };
    registra(&mut tx, &s, m).await?;
    let r = detalhe(&mut tx, id).await?;
    tx.commit().await?;
    trabalho::comeca(app, s.clinica.clone(), id);
    Ok((StatusCode::ACCEPTED, Json(r)))
}
