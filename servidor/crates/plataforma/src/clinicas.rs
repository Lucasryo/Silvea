use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos::publica,
    modulos::{MODULOS, Padrao},
    novo_id, senha,
    sessao::novo_token,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{Date, OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::{Casa, quem::Quem};

const PAGINA: usize = 50;
const SITUACOES: [&str; 5] = ["implantacao", "ativa", "atencao", "suspensa", "encerrada"];
/// Neutra até a clínica escolher a dela, em `/marca`.
const COR: &str = "#57534B";
const SUAVE: &str = "#F7F7F5";

#[derive(FromRow)]
struct Linha {
    id: Uuid,
    slug: String,
    nome: String,
    cor: String,
    plano_id: String,
    plano: String,
    area: Option<String>,
    situacao: String,
    passo: i16,
    aviso: Option<String>,
    responsavel: String,
    desde: Date,
    versao: i32,
    usuarios: i64,
    modulos: Vec<String>,
    usada_em: Option<OffsetDateTime>,
}

/// O banco manda só o que a clínica mudou, como `estoque desligado`. O resto é o padrão do código.
fn ligados(mudou: &[String]) -> Vec<&'static str> {
    MODULOS
        .iter()
        .filter(|m| {
            let estado = mudou.iter().filter_map(|x| x.split_once(' ')).find(|(id, _)| *id == m.id);
            match (m.padrao, estado) {
                (Padrao::Fixo, _) => true,
                (Padrao::EmBreve, _) => false,
                (_, Some((_, e))) => e != "desligado",
                (p, None) => p != Padrao::Desligado,
            }
        })
        .map(|m| m.id)
        .collect()
}

impl Linha {
    fn json(&self, base: &str) -> Value {
        json!({
            "id": self.id, "nome": self.nome, "slug": self.slug, "endereco": format!("{}.{base}", self.slug),
            "cor": self.cor, "area": self.area, "situacao": self.situacao, "passo": self.passo, "aviso": self.aviso,
            "plano": { "id": self.plano_id, "nome": self.plano }, "responsavel": self.responsavel,
            "desde": self.desde.to_string(), "usuarios": self.usuarios, "modulos": ligados(&self.modulos),
            "usada_em": self.usada_em.and_then(|t| t.format(&Rfc3339).ok()), "versao": self.versao,
        })
    }
}

macro_rules! clinicas {
    ($filtro:literal) => {
        concat!(
            "select c.id, c.slug, c.nome, c.cor, k.plano_id, p.nome as plano, k.area, k.situacao, k.passo, k.aviso, \
                    k.responsavel, k.desde, k.versao, u.usuarios, u.modulos, u.usada_em \
             from (select c.id, c.slug, c.nome, c.cor from clinicas c join contratos k on k.clinica_id = c.id ",
            $filtro,
            ") c join contratos k on k.clinica_id = c.id join planos p on p.id = k.plano_id \
             cross join lateral uso_da_clinica(c.id) u order by c.nome, c.id"
        )
    };
}

#[derive(Deserialize)]
pub struct Filtro {
    situacao: Option<String>,
    busca: Option<String>,
    cursor: Option<Uuid>,
}

pub async fn lista(State(casa): State<Casa>, _q: Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    if f.situacao.as_deref().is_some_and(|s| !SITUACOES.contains(&s)) {
        return Err(Erro::invalido("situacao_desconhecida", "Escolha uma situação da lista."));
    }
    let busca = f.busca.map(|b| b.trim().chars().take(60).collect::<String>()).unwrap_or_default();
    let mut tx = casa.tx().await?;
    let mut l: Vec<Linha> = sqlx::query_as(clinicas!(
        "where ($1::text is null or k.situacao = $1) \
           and ($2 = '' or position(sem_acento($2) in sem_acento(c.nome || ' ' || c.slug || ' ' || k.responsavel)) > 0) \
           and ($3::uuid is null or (c.nome, c.id) > (select nome, id from clinicas where id = $3)) \
         order by c.nome, c.id limit $4"
    ))
    .bind(&f.situacao)
    .bind(&busca)
    .bind(f.cursor)
    .bind(PAGINA as i64 + 1)
    .fetch_all(&mut *tx)
    .await?;
    let contas: Vec<(String, i64)> =
        sqlx::query_as("select situacao, count(*) from contratos group by situacao")
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let cursor = l.last().filter(|_| mais).map(|c| c.id);
    let conta = |s: &str| contas.iter().find(|(k, _)| k == s).map_or(0, |(_, n)| *n);
    let base = &casa.app.config.dominio_base;
    Ok(Json(json!({
        "itens": l.iter().map(|c| c.json(base)).collect::<Vec<_>>(), "cursor": cursor,
        "somas": SITUACOES.iter().map(|s| ((*s).to_owned(), json!(conta(s)))).collect::<serde_json::Map<_, _>>(),
    })))
}

async fn uma(tx: &mut Tx, id: Uuid) -> Resposta<Linha> {
    sqlx::query_as(clinicas!("where c.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

#[derive(Serialize, FromRow)]
pub struct Plano {
    id: String,
    nome: String,
    /// Centavos por mês.
    preco: i64,
    usuarios_ate: Option<i32>,
}

pub async fn planos(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let l: Vec<Plano> = sqlx::query_as(
        "select id, nome, preco, usuarios_ate from planos order by usuarios_ate nulls last limit 20",
    )
    .fetch_all(&casa.banco)
    .await?;
    Ok(Json(json!({ "itens": l })))
}

fn medido(t: &str, min: usize, max: usize, campo: &str) -> Resposta<String> {
    let t = t.trim();
    if (min..=max).contains(&t.chars().count()) {
        Ok(t.to_owned())
    } else {
        Err(Erro::invalido("texto_invalido", format!("{campo}: escreva de {min} a {max} letras.")))
    }
}

/// O nome da regra do banco vira recado.
fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some("clinicas_slug_key") => {
            Erro::conflito("slug_repetido", "Já existe uma clínica com este endereço.")
        }
        Some("slug_reservado") => {
            Erro::invalido("slug_reservado", "Este endereço é do Silvea. Escolha outro.")
        }
        Some("contratos_plano_id_fkey") => Erro::invalido("plano_desconhecido", "Escolha um plano da lista."),
        _ => e,
    }
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    nome: String,
    slug: String,
    plano: String,
    area: Option<String>,
    responsavel: String,
    email: String,
}

fn confere_slug(s: &str) -> Resposta<()> {
    let serve = (1..=40).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-');
    if serve {
        Ok(())
    } else {
        Err(Erro::invalido("slug_invalido", "O endereço usa letras minúsculas sem acento, números e traço."))
    }
}

pub async fn cria(
    State(casa): State<Casa>,
    q: Quem,
    Corpo(n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let nome = medido(&n.nome, 2, 80, "Nome")?;
    let responsavel = medido(&n.responsavel, 2, 120, "Responsável")?;
    let area =
        n.area.as_deref().filter(|a| !a.trim().is_empty()).map(|a| medido(a, 2, 80, "Área")).transpose()?;
    let slug = n.slug.trim().to_lowercase();
    confere_slug(&slug)?;
    let email = n.email.trim().to_lowercase();
    if email.len() > 200 || email.split_once('@').is_none_or(|(a, b)| a.is_empty() || b.is_empty()) {
        return Err(Erro::invalido("email_invalido", "Este e-mail não parece certo."));
    }
    let id = n.id.unwrap_or_else(novo_id);
    // Sorteada aqui e mostrada uma vez só. No banco fica o embaralhado.
    let inicial = novo_token()?.0.chars().take(16).enumerate().fold(String::new(), |mut s, (i, c)| {
        if i > 0 && i % 4 == 0 {
            s.push('-');
        }
        s.push(c);
        s
    });
    let hash = senha::embaralha(inicial.clone()).await?;

    let mut tx = casa.tx().await?;
    let criou = sqlx::query(
        "insert into clinicas (id, slug, nome, cor, suave) values ($1, $2, $3, $4, $5) on conflict (id) do nothing",
    )
    .bind(id)
    .bind(&slug)
    .bind(&nome)
    .bind(COR)
    .bind(SUAVE)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected()
        == 1;
    if criou {
        sqlx::query(
            "insert into contratos (clinica_id, plano_id, area, responsavel) values ($1, $2, $3, $4)",
        )
        .bind(id)
        .bind(&n.plano)
        .bind(&area)
        .bind(&responsavel)
        .execute(&mut *tx)
        .await
        .map_err(traduz)?;
    }
    let vale: bool = sqlx::query_scalar("select prepara_clinica($1, $2, $3, $4, $5)")
        .bind(id)
        .bind(novo_id())
        .bind(&responsavel)
        .bind(&email)
        .bind(hash)
        .fetch_one(&mut *tx)
        .await?;
    let c = uma(&mut tx, id).await?;
    if c.slug != slug {
        return Err(Erro::conflito("id_repetido", "Este cadastro já foi usado para outra clínica."));
    }
    if criou {
        historia(&mut tx, &q, "criou_clinica", id, json!({ "slug": slug, "plano": n.plano })).await?;
    } else if vale {
        historia(&mut tx, &q, "trocou_senha_inicial", id, json!({})).await?;
    }
    // O endereço pode estar na memória como "não existe".
    publica(&mut tx, id, "cache", id, 1).await?;
    tx.commit().await?;
    casa.app.esquece(id).await;
    let mut r = c.json(&casa.app.config.dominio_base);
    // Nulo quando alguém da clínica já entrou: daí em diante a senha é dela.
    r["senha_inicial"] = json!(vale.then_some(inicial));
    Ok((StatusCode::CREATED, Json(r)))
}

async fn historia(tx: &mut Tx, q: &Quem, acao: &str, clinica: Uuid, detalhe: Value) -> Resposta<()> {
    sqlx::query(
        "insert into plataforma_historico (id, usuario_id, acao, clinica_id, detalhe) values ($1, $2, $3, $4, $5)",
    )
    .bind(novo_id())
    .bind(q.id)
    .bind(acao)
    .bind(clinica)
    .bind(detalhe)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Mudar {
    versao: i32,
    plano: Option<String>,
    situacao: Option<String>,
    passo: Option<i16>,
    area: Option<String>,
    responsavel: Option<String>,
    /// O que a gerência da clínica vai ler. Obrigatório para suspender ou encerrar.
    aviso: Option<String>,
}

pub async fn muda(
    State(casa): State<Casa>,
    q: Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    if m.situacao.as_deref().is_some_and(|s| !SITUACOES.contains(&s)) {
        return Err(Erro::invalido("situacao_desconhecida", "Escolha uma situação da lista."));
    }
    if m.passo.is_some_and(|p| !(1..=5).contains(&p)) {
        return Err(Erro::invalido("passo_invalido", "A implantação tem 5 passos."));
    }
    let aviso = m.aviso.as_deref().map(|a| medido(a, 3, 300, "Aviso")).transpose()?;
    let para = matches!(m.situacao.as_deref(), Some("suspensa" | "encerrada"));
    if para && aviso.is_none() {
        return Err(Erro::invalido("falta_aviso", "Escreva o que a clínica vai ler sobre a suspensão."));
    }
    let area = m.area.as_deref().map(|a| medido(a, 2, 80, "Área")).transpose()?;
    let responsavel = m.responsavel.as_deref().map(|r| medido(r, 2, 120, "Responsável")).transpose()?;

    let mut tx = casa.tx().await?;
    let antes = uma(&mut tx, id).await?;
    let mudou = sqlx::query(
        "update contratos set plano_id = coalesce($3, plano_id), situacao = coalesce($4, situacao), \
           passo = coalesce($5, passo), area = coalesce($6, area), responsavel = coalesce($7, responsavel), \
           aviso = case when $8::text is not null then $8 when $4 in ('ativa','implantacao') then null else aviso end, \
           versao = versao + 1 where clinica_id = $1 and versao = $2",
    )
    .bind(id)
    .bind(m.versao)
    .bind(&m.plano)
    .bind(&m.situacao)
    .bind(m.passo)
    .bind(area)
    .bind(responsavel)
    .bind(aviso)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let c = uma(&mut tx, id).await?;
    let foto = |c: &Linha| json!({ "plano": c.plano_id, "situacao": c.situacao, "passo": c.passo, "aviso": c.aviso });
    let detalhe = json!({ "de": foto(&antes), "para": foto(&c) });
    historia(&mut tx, &q, "mudou_contrato", id, detalhe).await?;
    // Suspender vale agora, em todos os servidores, e não daqui a um minuto.
    publica(&mut tx, id, "cache", id, c.versao).await?;
    tx.commit().await?;
    casa.app.esquece(id).await;
    Ok(Json(c.json(&casa.app.config.dominio_base)))
}

#[derive(Deserialize)]
pub struct DoHistorico {
    clinica_id: Option<Uuid>,
    cursor: Option<Uuid>,
}

pub async fn historico(
    State(casa): State<Casa>,
    _q: Quem,
    Busca(f): Busca<DoHistorico>,
) -> Resposta<Json<Value>> {
    type Fato = (Uuid, OffsetDateTime, String, Option<String>, Option<Uuid>, Option<String>, Option<Value>);
    const DE: &str = "select h.id, h.quando, h.acao, u.nome, h.clinica_id, c.nome, h.detalhe from (";
    const ATE: &str = " order by id desc limit $3) h left join plataforma_usuarios u on u.id = h.usuario_id \
        left join clinicas c on c.id = h.clinica_id order by h.id desc";
    let filtro = if f.clinica_id.is_some() {
        "select * from plataforma_historico where clinica_id = $1 and ($2::uuid is null or id < $2)"
    } else {
        "select * from plataforma_historico where $1::uuid is null and id < coalesce($2, 'ffffffff-ffff-ffff-ffff-ffffffffffff')"
    };
    // Só junta os pedaços fixos acima.
    let mut l: Vec<Fato> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{DE}{filtro}{ATE}")))
        .bind(f.clinica_id)
        .bind(f.cursor)
        .bind(PAGINA as i64 + 1)
        .fetch_all(&casa.banco)
        .await?;
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let cursor = l.last().filter(|_| mais).map(|h| h.0);
    let itens: Vec<Value> = l
        .into_iter()
        .map(|(id, quando, acao, quem, clinica, nome, detalhe)| {
            json!({ "id": id, "quando": quando.format(&Rfc3339).ok(), "acao": acao, "quem": quem,
                "clinica": clinica.map(|id| json!({ "id": id, "nome": nome })), "detalhe": detalhe })
        })
        .collect();
    Ok(Json(json!({ "itens": itens, "cursor": cursor })))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn modulo_ligado_e_o_padrao_mais_o_que_mudou() {
        let l = ligados(&["estoque desligado".into(), "infusao ligado".into(), "agenda desligado".into()]);
        assert!(!l.contains(&"estoque") && l.contains(&"infusao") && l.contains(&"recados"));
        assert!(l.contains(&"agenda"), "fixo não desliga");
        assert!(!l.contains(&"telemedicina"), "em breve não conta");
    }

    #[test]
    fn endereco_que_serve() {
        assert!(confere_slug("ipe-sul2").is_ok());
        for s in ["", "-a", "a-", "Ipê", "a.b", "a b"] {
            assert!(confere_slug(s).is_err(), "{s}");
        }
    }
}
