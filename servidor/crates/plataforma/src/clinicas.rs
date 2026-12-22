use std::collections::HashMap;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos::publica,
    novo_id, senha,
    sessao::novo_token,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{Date, OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::{
    Casa,
    quem::Quem,
    recursos::{Regua, hoje},
};

const PAGINA: usize = 50;
const SITUACOES: [&str; 5] = ["implantacao", "ativa", "atencao", "suspensa", "encerrada"];

#[derive(FromRow)]
struct Linha {
    id: Uuid,
    slug: String,
    nome: String,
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
    valor: Option<i64>,
    dia_vence: i16,
    telefone: Option<String>,
    email: Option<String>,
    pedidos: Vec<String>,
}

/// Quantas pessoas usaram em cada um dos últimos 14 dias, do mais antigo para hoje.
async fn dias_de_uso(tx: &mut Tx, ids: &[Uuid]) -> Resposta<HashMap<Uuid, [i64; 14]>> {
    let l: Vec<(Uuid, i32, i64)> = sqlx::query_as(
        "select clinica_id, 13 - ($2 - dia), count(*) from plataforma_uso_dias \
         where clinica_id = any($1) and dia > $2 - 14 and dia <= $2 group by 1, 2",
    )
    .bind(ids)
    .bind(hoje())
    .fetch_all(&mut **tx)
    .await?;
    let mut m = HashMap::<_, [i64; 14]>::new();
    for (c, i, n) in l {
        if let Some(d) = usize::try_from(i).ok().and_then(|i| m.entry(c).or_default().get_mut(i)) {
            *d = n;
        }
    }
    Ok(m)
}

/// Junta à linha o que ela alcança e quanto usa.
async fn completas(tx: &mut Tx, l: &[Linha], base: &str) -> Resposta<Vec<Value>> {
    let ids: Vec<Uuid> = l.iter().map(|c| c.id).collect();
    let regua = Regua::le(tx, Some(&ids)).await?;
    let uso = dias_de_uso(tx, &ids).await?;
    Ok(l.iter().map(|c| c.json(base, &regua, uso.get(&c.id))).collect())
}

impl Linha {
    fn json(&self, base: &str, r: &Regua, uso: Option<&[i64; 14]>) -> Value {
        json!({
            "id": self.id, "nome": self.nome, "slug": self.slug, "endereco": format!("{}.{base}", self.slug),
            "area": self.area, "situacao": self.situacao, "passo": self.passo, "aviso": self.aviso,
            "plano": { "id": self.plano_id, "nome": self.plano }, "responsavel": self.responsavel,
            "desde": self.desde.to_string(), "usuarios": self.usuarios, "modulos": r.funcionam(self.id, &self.plano_id, &self.modulos),
            "usada_em": self.usada_em.and_then(|t| t.format(&Rfc3339).ok()), "versao": self.versao,
            "valor": self.valor, "dia_vence": self.dia_vence, "telefone": self.telefone, "email": self.email,
            "pedidos": self.pedidos, "experimenta": r.experimenta(self.id), "uso": uso.copied().unwrap_or_default(),
        })
    }
}

macro_rules! clinicas {
    ($filtro:literal) => {
        concat!(
            "select c.id, c.slug, c.nome, k.plano_id, p.nome as plano, k.area, k.situacao, k.passo, k.aviso, \
                    k.responsavel, k.desde, k.versao, u.usuarios, u.modulos, u.usada_em, \
                    k.valor, k.dia_vence, k.telefone, k.email, \
                    coalesce((select array_agg(x.modulo order by x.em) from recursos_pedidos x \
                        where x.clinica_id = c.id and x.respondido_em is null), '{}') as pedidos \
             from (select c.id, c.slug, c.nome from clinicas c join contratos k on k.clinica_id = c.id ",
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
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let cursor = l.last().filter(|_| mais).map(|c| c.id);
    let itens = completas(&mut tx, &l, &casa.app.config.dominio_base).await?;
    tx.commit().await?;
    let conta = |s: &str| contas.iter().find(|(k, _)| k == s).map_or(0, |(_, n)| *n);
    Ok(Json(json!({
        "itens": itens, "cursor": cursor,
        "somas": SITUACOES.iter().map(|s| ((*s).to_owned(), json!(conta(s)))).collect::<serde_json::Map<_, _>>(),
    })))
}

async fn inteira(casa: &Casa, tx: &mut Tx, c: Linha) -> Resposta<Value> {
    let mut l = completas(tx, &[c], &casa.app.config.dominio_base).await?;
    Ok(l.pop().unwrap_or_default())
}

async fn uma(tx: &mut Tx, id: Uuid) -> Resposta<Linha> {
    sqlx::query_as(clinicas!("where c.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

pub fn medido(t: &str, min: usize, max: usize, campo: &str) -> Resposta<String> {
    let t = t.trim();
    if (min..=max).contains(&t.chars().count()) {
        Ok(t.to_owned())
    } else {
        Err(Erro::invalido("texto_invalido", format!("{campo}: escreva de {min} a {max} letras.")))
    }
}

/// O nome da regra do banco vira recado.
pub fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some("clinicas_slug_key") => {
            Erro::conflito("slug_repetido", "Já existe uma clínica com este endereço.")
        }
        Some("slug_reservado") => {
            Erro::invalido("slug_reservado", "Este endereço é da Silvea. Escolha outro.")
        }
        Some("contratos_telefone_check") => {
            Erro::invalido("telefone_invalido", "Escreva o telefone com DDD, só com números.")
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

pub fn parece_email(e: &str) -> bool {
    e.len() <= 200 && e.split_once('@').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty())
}

/// Senha sorteada, em quatro pedaços de quatro. É mostrada uma vez só, e no banco fica o embaralhado.
pub fn sorteia() -> Resposta<String> {
    let l = novo_token()?.0;
    Ok([&l[0..4], &l[4..8], &l[8..12], &l[12..16]].join("-"))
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
    if !parece_email(&email) {
        return Err(Erro::invalido("email_invalido", "Este e-mail não parece certo."));
    }
    let id = n.id.unwrap_or_else(novo_id);
    let inicial = sorteia()?;
    let hash = senha::embaralha(inicial.clone()).await?;

    let mut tx = casa.tx().await?;
    let criou =
        sqlx::query("insert into clinicas (id, slug, nome) values ($1, $2, $3) on conflict (id) do nothing")
            .bind(id)
            .bind(&slug)
            .bind(&nome)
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
    let mut r = inteira(&casa, &mut tx, c).await?;
    tx.commit().await?;
    casa.app.esquece(id).await;
    // Nulo quando alguém da clínica já entrou: daí em diante a senha é dela.
    r["senha_inicial"] = json!(vale.then_some(inicial));
    Ok((StatusCode::CREATED, Json(r)))
}

/// Uma linha no histórico da Silvea. Sem clínica quando a ação vale para todas.
pub async fn historia(
    tx: &mut Tx,
    q: &Quem,
    acao: &str,
    clinica: impl Into<Option<Uuid>>,
    detalhe: Value,
) -> Resposta<()> {
    sqlx::query(
        "insert into plataforma_historico (id, usuario_id, acao, clinica_id, detalhe) values ($1, $2, $3, $4, $5)",
    )
    .bind(novo_id())
    .bind(q.id)
    .bind(acao)
    .bind(clinica.into())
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
    telefone: Option<String>,
    email: Option<String>,
    /// Centavos por mês combinados com esta clínica. Negativo volta ao preço do plano.
    valor: Option<i64>,
    dia_vence: Option<i16>,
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

    // Telefone e e-mail em branco limpam.
    let telefone = m.telefone.as_deref().map(|t| t.chars().filter(char::is_ascii_digit).collect::<String>());
    let email = m.email.as_deref().map(|e| e.trim().to_lowercase());
    if email.as_deref().is_some_and(|e| !e.is_empty() && !parece_email(e)) {
        return Err(Erro::invalido("email_invalido", "Este e-mail não parece certo."));
    }
    if m.dia_vence.is_some_and(|d| !(1..=28).contains(&d)) {
        return Err(Erro::invalido("dia_invalido", "Escolha um dia de 1 a 28, que todo mês tem."));
    }

    let mut tx = casa.tx().await?;
    let antes = uma(&mut tx, id).await?;
    let mudou = sqlx::query(
        "update contratos set plano_id = coalesce($3, plano_id), situacao = coalesce($4, situacao), \
           passo = coalesce($5, passo), area = coalesce($6, area), responsavel = coalesce($7, responsavel), \
           aviso = case when $8::text is not null then $8 when $4 in ('ativa','implantacao') then null else aviso end, \
           telefone = case when $9::text is null then telefone else nullif($9, '') end, \
           email = case when $10::text is null then email else nullif($10, '') end, \
           valor = case when $11::bigint is null then valor when $11 < 0 then null else $11 end, \
           dia_vence = coalesce($12, dia_vence), \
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
    .bind(telefone)
    .bind(email)
    .bind(m.valor)
    .bind(m.dia_vence)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let c = uma(&mut tx, id).await?;
    let foto = |c: &Linha| {
        json!({ "plano": c.plano_id, "situacao": c.situacao, "passo": c.passo, "aviso": c.aviso,
            "valor": c.valor, "dia_vence": c.dia_vence })
    };
    let detalhe = json!({ "de": foto(&antes), "para": foto(&c) });
    historia(&mut tx, &q, "mudou_contrato", id, detalhe).await?;
    // Suspender vale agora, em todos os servidores, e não daqui a um minuto.
    publica(&mut tx, id, "cache", id, c.versao).await?;
    if antes.plano_id != c.plano_id {
        // Outro plano, outros recursos: o menu de quem está com a tela aberta muda junto.
        publica(&mut tx, id, "modulos", id, c.versao).await?;
    }
    let r = inteira(&casa, &mut tx, c).await?;
    tx.commit().await?;
    casa.app.esquece(id).await;
    Ok(Json(r))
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

#[derive(Deserialize)]
pub struct Anotacao {
    texto: String,
}

/// O que se combinou com a clínica, para o próximo que atender saber. Fica no histórico, que ninguém apaga.
pub async fn anota(
    State(casa): State<Casa>,
    q: Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(a): Corpo<Anotacao>,
) -> Resposta<StatusCode> {
    let texto = medido(&a.texto, 3, 600, "Anotação")?;
    let mut tx = casa.tx().await?;
    uma(&mut tx, id).await?;
    historia(&mut tx, &q, "anotou", id, json!({ "texto": texto })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
