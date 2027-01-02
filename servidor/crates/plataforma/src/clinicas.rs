use std::collections::HashMap;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta, areas,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos::publica,
    modulos::acha,
    novo_id, senha,
    sessao::novo_token,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use time::{Date, OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::{
    Casa, areas as tipos,
    assinatura::{aumento, trabalha::fecha_a_pagina},
    financeiro::ABERTAS,
    quem::{Atende, AtendeOuCobra, Papel, Quem},
    recursos::{Regua, hoje},
};

const PAGINA: usize = 50;
const SITUACOES: [&str; 5] = ["implantacao", "ativa", "atencao", "suspensa", "encerrada"];

#[derive(FromRow)]
pub struct Linha {
    id: Uuid,
    slug: String,
    nome: String,
    pub plano_id: String,
    plano: String,
    area: Option<String>,
    situacao: String,
    passo: i16,
    aviso: Option<String>,
    responsavel: String,
    desde: Date,
    versao: i32,
    usuarios: i64,
    /// Quantas pessoas cabem hoje: o plano, as compradas e o combinado só com ela. Nulo é sem limite.
    cabem: Option<i32>,
    pub modulos: Vec<String>,
    usada_em: Option<OffsetDateTime>,
    valor: Option<i64>,
    a_mais: i32,
    a_mais_valor: i64,
    /// O que ficou do plano de antes, quando ele mudou com a clínica dentro.
    de_antes: Option<J<Value>>,
    dia_vence: i16,
    telefone: Option<String>,
    email: Option<String>,
    pedidos: Vec<String>,
    desconto: Option<J<Value>>,
    /// Quem nunca teve área escolhida é médica, na versão zero.
    pub areas: Vec<String>,
    pub areas_versao: i32,
    pub jeito: String,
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

/// Se cada uma pagou o mês, o que ficou de meses antes e quantos chamados ainda esperam a Silvea.
/// Sem mês é quem ainda não paga: está chegando, ou nunca fez o primeiro pagamento.
async fn em_dia(tx: &mut Tx, ids: &[Uuid]) -> Resposta<HashMap<Uuid, J<Value>>> {
    // Texto nosso, sem nada de fora.
    let l: Vec<(Uuid, J<Value>)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{ABERTAS}, velhas as (select clinica_id, count(*) as n, sum(valor)::bigint as valor, min(vence) as desde from ab \
             where vence < date_trunc('month', $1::date)::date group by clinica_id) \
         select c.clinica_id, jsonb_build_object( \
           'mes', case when f.mes is not null or (c.situacao in ('ativa', 'atencao', 'suspensa') and not c.a_pagar) then jsonb_build_object( \
               'situacao', coalesce(f.situacao, 'aberta'), 'em', f.em, \
               'vence', mensalidade_vence(c.clinica_id, date_trunc('month', $1::date)::date)) end, \
           'sozinha', exists (select from assinaturas a where a.clinica_id = c.clinica_id and a.situacao in ('marcada', 'ativa', 'atrasada')), \
           'recusou', exists (select from assinaturas a where a.clinica_id = c.clinica_id and a.situacao = 'atrasada'), \
           'antes', case when v.n is not null then jsonb_build_object('meses', v.n, 'valor', v.valor, 'desde', v.desde) end, \
           'chamados', (select count(*) from ajuda_chamados h where h.clinica_id = c.clinica_id and h.situacao in ('novo', 'andando')), \
           'aumento', (select jsonb_build_object('para', u.para, 'em', u.vale_em, 'avisados', u.avisados) from assinatura_aumentos u \
             where u.clinica_id = c.clinica_id and u.situacao = 'marcado')) \
         from contratos c left join velhas v on v.clinica_id = c.clinica_id \
           left join plataforma_faturas f on f.clinica_id = c.clinica_id and f.mes = date_trunc('month', $1::date)::date \
         where c.clinica_id = any($2)"
    )))
    .bind(hoje())
    .bind(ids)
    .fetch_all(&mut **tx)
    .await?;
    Ok(l.into_iter().collect())
}

/// Junta à linha o que ela alcança, quanto usa e se está em dia.
async fn completas(tx: &mut Tx, l: &[Linha], base: &str) -> Resposta<Vec<Value>> {
    let ids: Vec<Uuid> = l.iter().map(|c| c.id).collect();
    let regua = Regua::le(tx, Some(&ids)).await?;
    let uso = dias_de_uso(tx, &ids).await?;
    let dia = em_dia(tx, &ids).await?;
    Ok(l.iter().map(|c| c.json(base, &regua, uso.get(&c.id), dia.get(&c.id))).collect())
}

impl Linha {
    /// O que ficou do plano de antes, com o nome de cada recurso.
    fn ficou(&self) -> Option<Value> {
        let mut v = self.de_antes.as_ref()?.0.clone();
        let nomes = |m: &Value| m.as_str().and_then(acha).map(|m| m.nome);
        let leva: Vec<&str> = v["leva"].as_array().into_iter().flatten().filter_map(nomes).collect();
        let ids = v["leva"].clone();
        v["leva"] = json!(leva);
        v["leva_ids"] = ids;
        Some(v)
    }
    fn json(&self, base: &str, r: &Regua, uso: Option<&[i64; 14]>, dia: Option<&J<Value>>) -> Value {
        json!({
            "id": self.id, "nome": self.nome, "slug": self.slug, "endereco": format!("{}.{base}", self.slug),
            "area": self.area, "situacao": self.situacao, "passo": self.passo, "aviso": self.aviso,
            "plano": { "id": self.plano_id, "nome": self.plano }, "responsavel": self.responsavel,
            "desde": self.desde.to_string(), "usuarios": self.usuarios, "cabem": self.cabem, "modulos": r.funcionam(self.id, &self.plano_id, &self.modulos),
            "usada_em": self.usada_em.and_then(|t| t.format(&Rfc3339).ok()), "versao": self.versao,
            "valor": self.valor, "a_mais": self.a_mais, "a_mais_valor": self.a_mais_valor, "de_antes": self.ficou(), "dia_vence": self.dia_vence, "telefone": self.telefone, "email": self.email,
            "pedidos": self.pedidos, "desconto": self.desconto, "em_dia": dia,
            "areas": { "ids": self.areas, "jeito": self.jeito, "versao": self.areas_versao },
            "experimenta": r.experimenta(self.id), "uso": uso.copied().unwrap_or_default(),
        })
    }
}

macro_rules! clinicas {
    ($filtro:literal) => {
        concat!(
            "select c.id, c.slug, c.nome, k.plano_id, p.nome as plano, k.area, k.situacao, k.passo, k.aviso, \
                    k.responsavel, k.desde, k.versao, u.usuarios, teto_do_limite(c.id, 'pessoas') as cabem, u.modulos, u.usada_em, \
                    k.valor, k.a_mais, k.a_mais_valor, k.dia_vence, k.telefone, k.email, \
                    case when k.limites_de_antes <> '{}' or k.leva_de_antes <> '{}' or k.valor_de_antes \
                      then jsonb_build_object('limites', k.limites_de_antes, 'leva', k.leva_de_antes, 'valor', k.valor_de_antes) end as de_antes, \
                    coalesce(s.areas, '{medica}') as areas, coalesce(s.versao, 0) as areas_versao, \
                    coalesce(s.jeito, 'equipe') as jeito, \
                    case when k.desconto_ate >= (now() at time zone 'America/Sao_Paulo')::date \
                      then jsonb_build_object('valor', k.desconto, 'ate', k.desconto_ate, 'motivo', k.desconto_motivo) end as desconto, \
                    coalesce((select array_agg(x.modulo order by x.em) from recursos_pedidos x \
                        where x.clinica_id = c.id and x.respondido_em is null), '{}') as pedidos \
             from (select c.id, c.slug, c.nome from clinicas c join contratos k on k.clinica_id = c.id ",
            $filtro,
            ") c join contratos k on k.clinica_id = c.id join planos p on p.id = k.plano_id \
             left join clinica_areas s on s.clinica_id = c.id \
             cross join lateral uso_da_clinica(c.id) u order by c.nome, c.id"
        )
    };
}

#[derive(Deserialize)]
pub struct Filtro {
    situacao: Option<String>,
    busca: Option<String>,
    area: Option<String>,
    cursor: Option<Uuid>,
}

pub async fn lista(State(casa): State<Casa>, _q: Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    if f.situacao.as_deref().is_some_and(|s| !SITUACOES.contains(&s)) {
        return Err(Erro::invalido("situacao_desconhecida", "Escolha uma situação da lista."));
    }
    if f.area.as_deref().is_some_and(|a| areas::acha(a).is_none()) {
        return Err(Erro::invalido("area_desconhecida", "Escolha uma área da lista."));
    }
    let busca = f.busca.map(|b| b.trim().chars().take(60).collect::<String>()).unwrap_or_default();
    let mut tx = casa.tx().await?;
    let mut l: Vec<Linha> = sqlx::query_as(clinicas!(
        "where ($1::text is null or k.situacao = $1) \
           and ($2 = '' or position(sem_acento($2) in sem_acento(c.nome || ' ' || c.slug || ' ' || k.responsavel)) > 0) \
           and ($3::uuid is null or (c.nome, c.id) > (select nome, id from clinicas where id = $3)) \
           and ($5::text is null or $5 = any(coalesce((select s.areas from clinica_areas s where s.clinica_id = c.id), '{medica}'))) \
         order by c.nome, c.id limit $4"
    ))
    .bind(&f.situacao)
    .bind(&busca)
    .bind(f.cursor)
    .bind(PAGINA as i64 + 1)
    .bind(&f.area)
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

/// A clínica como a tela a conhece, para quem mudou uma parte dela em outro lugar.
pub async fn uma_inteira(casa: &Casa, tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    let c = uma(tx, id).await?;
    inteira(casa, tx, c).await
}

pub async fn uma(tx: &mut Tx, id: Uuid) -> Resposta<Linha> {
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
        Some("slug_reservado" | "slug_proibido") => {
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
    /// A especialidade, em texto livre. Não muda nada no sistema.
    area: Option<String>,
    /// O tipo de sistema, a principal primeiro.
    #[serde(default)]
    areas: Vec<String>,
    /// Sozinho ou com equipe. Vazio é com equipe.
    jeito: Option<String>,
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

pub fn confere_slug(s: &str) -> Resposta<()> {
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
    Atende(q): Atende,
    Corpo(n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let nome = medido(&n.nome, 2, 80, "Nome")?;
    let responsavel = medido(&n.responsavel, 2, 120, "Responsável")?;
    let area =
        n.area.as_deref().filter(|a| !a.trim().is_empty()).map(|a| medido(a, 2, 80, "Área")).transpose()?;
    let tipo = areas::escolhidas(&n.areas)?;
    let jeito = areas::jeito(n.jeito.as_deref().unwrap_or(areas::JEITOS[0]))?;
    let slug = n.slug.trim().to_lowercase();
    confere_slug(&slug)?;
    let email = n.email.trim().to_lowercase();
    if !parece_email(&email) {
        return Err(Erro::invalido("email_invalido", "Este e-mail não parece certo."));
    }
    let ids: Vec<&str> = tipo.iter().map(|a| a.id).collect();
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
            "insert into contratos (clinica_id, plano_id, area, responsavel, desde) \
             values ($1, $2, $3, $4, (now() at time zone 'America/Sao_Paulo')::date)",
        )
        .bind(id)
        .bind(&n.plano)
        .bind(&area)
        .bind(&responsavel)
        .execute(&mut *tx)
        .await
        .map_err(traduz)?;
        sqlx::query("insert into clinica_areas (clinica_id, areas, jeito) values ($1, $2, $3)")
            .bind(id)
            .bind(&ids)
            .bind(jeito)
            .execute(&mut *tx)
            .await?;
    }
    let vale: bool = sqlx::query_scalar("select prepara_clinica($1, $2, $3, $4, $5, $6)")
        .bind(id)
        .bind(novo_id())
        .bind(&responsavel)
        .bind(&email)
        .bind(hash)
        .bind(json!(areas::tipos_iniciais(&tipo)))
        .fetch_one(&mut *tx)
        .await?;
    if uma(&mut tx, id).await?.slug != slug {
        return Err(Erro::conflito("id_repetido", "Este cadastro já foi usado para outra clínica."));
    }
    // Quem repete porque a resposta se perdeu também precisa saber.
    let fora = if vale { tipos::liga(&mut tx, id, &tipo).await?.1 } else { vec![] };
    if criou {
        let d = json!({ "slug": slug, "plano": n.plano, "areas": ids, "jeito": jeito });
        historia(&mut tx, &q, "criou_clinica", id, d).await?;
    } else if vale {
        historia(&mut tx, &q, "trocou_senha_inicial", id, json!({})).await?;
    }
    // O endereço pode estar na memória como "não existe".
    publica(&mut tx, id, "cache", id, 1).await?;
    let c = uma(&mut tx, id).await?;
    let mut r = inteira(&casa, &mut tx, c).await?;
    tx.commit().await?;
    casa.app.esquece(id).await;
    // Da área, o que o plano não leva: a venda ainda está na tela.
    r["fora"] = json!(fora);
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
    historia_de(tx, Some(q.id), acao, clinica, detalhe, q.origem.clone(), q.aparelho.clone()).await
}

/// O mesmo, quando quem fez não é da equipe: a clínica que se abriu sozinha.
pub async fn historia_de(
    tx: &mut Tx,
    quem: Option<Uuid>,
    acao: &str,
    clinica: impl Into<Option<Uuid>>,
    detalhe: Value,
    origem: Option<String>,
    aparelho: Option<String>,
) -> Resposta<()> {
    sqlx::query(
        "insert into plataforma_historico (id, usuario_id, acao, clinica_id, detalhe, origem, aparelho) \
         values ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(novo_id())
    .bind(quem)
    .bind(acao)
    .bind(clinica.into())
    .bind(detalhe)
    .bind(origem)
    .bind(aparelho)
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
    /// Larga o que tinha ficado do plano de antes: daqui em diante vale o plano como ele está.
    #[serde(default)]
    segue_o_plano: bool,
}

pub async fn muda(
    State(casa): State<Casa>,
    AtendeOuCobra(q): AtendeOuCobra,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    let de_cobranca = m.valor.is_some() || m.dia_vence.is_some() || m.plano.is_some() || m.segue_o_plano;
    let do_resto = m.passo.is_some() || m.area.is_some() || m.responsavel.is_some();
    if (q.papel == Papel::Atendimento && de_cobranca) || (q.papel == Papel::Financeiro && do_resto) {
        return Err(Erro::SemAcesso);
    }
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
    let telefone = m.telefone.as_deref().map(|t| {
        nucleo::registros::telefone_lido(t)
            .unwrap_or_else(|| t.chars().filter(char::is_ascii_digit).collect())
    });
    let email = m.email.as_deref().map(|e| e.trim().to_lowercase());
    if email.as_deref().is_some_and(|e| !e.is_empty() && !parece_email(e)) {
        return Err(Erro::invalido("email_invalido", "Este e-mail não parece certo."));
    }
    if m.dia_vence.is_some_and(|d| !(1..=28).contains(&d)) {
        return Err(Erro::invalido("dia_invalido", "Escolha um dia de 1 a 28, que todo mês tem."));
    }

    if m.situacao.as_deref() == Some("encerrada") {
        // A página de pagamento que ficou aberta morre lá fora antes: fechada a clínica, ninguém paga por ela.
        fecha_a_pagina(&casa, id).await?;
    }
    let mut tx = casa.tx().await?;
    let pagava = aumento::paga_hoje(&mut tx, id).await?;
    let antes = uma(&mut tx, id).await?;
    let outro_plano = m.plano.as_ref().is_some_and(|p| *p != antes.plano_id);
    let outro_valor = m.valor.is_some_and(|v| Some(v).filter(|v| *v >= 0) != antes.valor);
    if outro_plano || outro_valor {
        let marcada: bool = sqlx::query_scalar(
            "select exists (select from assinatura_mudancas where clinica_id = $1 and situacao in ('aberta', 'marcada'))",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if marcada {
            return Err(Erro::conflito(
                "troca_marcada",
                "A clínica já pediu uma troca de plano. Veja em Assinaturas: ela pode desistir em Meu plano.",
            ));
        }
    }
    // Encerrar não mexe no cartão: sem isto, a clínica fechada seguiria pagando todo mês.
    if m.situacao.as_deref() == Some("encerrada") && antes.situacao != "encerrada" {
        let cobra: bool = sqlx::query_scalar(
            "select exists (select from assinaturas where clinica_id = $1 and fora is not null and situacao <> 'cancelada')",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if cobra {
            return Err(Erro::conflito(
                "cobra_sozinho",
                "O cartão desta clínica continua sendo cobrado. Em Assinaturas, pare de cobrar antes de encerrar.",
            ));
        }
    }
    let mut m = m;
    // Voltar a funcionar é voltar ao que era: quem parou no meio da chegada continua a chegada.
    if m.situacao.as_deref() == Some("ativa") && matches!(antes.situacao.as_str(), "suspensa" | "encerrada") {
        let era: Option<String> = sqlx::query_scalar(
            "select detalhe -> 'de' ->> 'situacao' from plataforma_historico where clinica_id = $1 and acao = 'mudou_contrato' \
               and detalhe -> 'para' ->> 'situacao' in ('suspensa', 'encerrada') \
               and detalhe -> 'de' ->> 'situacao' not in ('suspensa', 'encerrada') order by quando desc, id desc limit 1",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        if era.as_deref() == Some("implantacao") {
            m.situacao = era;
        }
    }
    let espera = match pagava {
        Some(de) if !outro_plano && (m.segue_o_plano || m.valor.is_some()) => {
            subiria(&mut tx, id, &m, de).await?.map(|para| (de, para))
        }
        _ => None,
    };
    let mudou = sqlx::query(
        "update contratos set plano_id = coalesce($3, plano_id), situacao = coalesce($4, situacao), por_cobranca = por_cobranca and $4::text is null, \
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
    .bind(m.valor.filter(|_| espera.is_none()))
    .bind(m.dia_vence)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    if m.segue_o_plano {
        // O preço de quem assina quem cobra é o fornecedor: ele só muda se a clínica trocar de plano.
        sqlx::query(
            "update contratos k set limites_de_antes = '{}', leva_de_antes = '{}', \
               valor = case when k.valor_de_antes and not $2 and not exists (select from assinaturas a where a.clinica_id = k.clinica_id \
                 and a.fora is not null and a.situacao in ('marcada', 'ativa', 'atrasada')) then null else k.valor end \
             where k.clinica_id = $1",
        )
        .bind(id)
        .bind(espera.is_some())
        .execute(&mut *tx)
        .await?;
    }
    let aumento = match espera {
        Some((de, para)) => aumento::marca(&mut tx, id, de, para, q.id).await?,
        None => {
            if outro_plano || (pagava.is_some() && (m.segue_o_plano || m.valor.is_some())) {
                aumento::larga(&mut tx, id).await?;
            }
            Value::Null
        }
    };
    let c = uma(&mut tx, id).await?;
    if m.segue_o_plano || m.valor.is_some() || m.plano.is_some() {
        // O desconto sai do valor cheio: mensalidade menor do que ele ficaria negativa.
        let passa: bool = sqlx::query_scalar(
            "select exists (select from contratos k join planos p on p.id = k.plano_id where k.clinica_id = $1 \
               and k.desconto > coalesce(k.valor, p.preco) + k.a_mais_valor and k.desconto_ate >= (now() at time zone 'America/Sao_Paulo')::date)",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if passa {
            return Err(Erro::invalido(
                "desconto_maior",
                "O desconto que vale hoje é maior do que essa mensalidade. Tire o desconto antes.",
            ));
        }
    }
    let foto = |c: &Linha| {
        json!({ "plano": c.plano_id, "situacao": c.situacao, "passo": c.passo, "aviso": c.aviso,
            "valor": c.valor, "dia_vence": c.dia_vence, "de_antes": c.de_antes })
    };
    let detalhe = json!({ "de": foto(&antes), "para": foto(&c) });
    historia(&mut tx, &q, "mudou_contrato", id, detalhe).await?;
    if !aumento.is_null() {
        historia(&mut tx, &q, "marcou_aumento", id, aumento).await?;
    }
    // Suspender vale agora, em todos os servidores, e não daqui a um minuto.
    publica(&mut tx, id, "cache", id, c.versao).await?;
    if antes.plano_id != c.plano_id {
        // Outro plano, outros recursos: o menu de quem está com a tela aberta muda junto.
        publica(&mut tx, id, "modulos", id, c.versao).await?;
        avisa_plano(&mut tx, id, &antes.plano_id, &c.plano_id).await?;
    } else if m.segue_o_plano {
        publica(&mut tx, id, "modulos", id, c.versao).await?;
    }
    let r = inteira(&casa, &mut tx, c).await?;
    tx.commit().await?;
    casa.app.esquece(id).await;
    Ok(Json(r))
}

/// Mensalidade de quem já paga por fora não sobe na hora: o contrato fica no valor de antes até o dia avisado. Devolve o
/// valor novo, quando ele é mais do que ela paga. Quem assina só muda em Assinaturas, e lá a regra é a mesma.
async fn subiria(tx: &mut Tx, id: Uuid, m: &Mudar, pagava: i64) -> Resposta<Option<i64>> {
    Ok(sqlx::query_scalar(
        "select v.agora from contratos k join planos p on p.id = k.plano_id \
           cross join lateral (select coalesce(case when $2::bigint is not null then nullif(greatest($2, -1), -1) \
             when $3 and k.valor_de_antes then null else k.valor end, p.preco) + k.a_mais_valor as agora) v \
         where k.clinica_id = $1 and v.agora > $4 \
           and not exists (select from assinaturas a where a.clinica_id = k.clinica_id and a.situacao in ('marcada', 'ativa', 'atrasada'))",
    )
    .bind(id)
    .bind(m.valor)
    .bind(m.segue_o_plano)
    .bind(pagava)
    .fetch_optional(&mut **tx)
    .await?)
}

#[derive(Deserialize)]
pub struct Anotacao {
    texto: String,
}

/// A gerência fica sabendo que o plano é outro, venha do painel ou da assinatura.
pub async fn avisa_plano(tx: &mut Tx, clinica: Uuid, antes: &str, agora: &str) -> Resposta<()> {
    sqlx::query(
        "select avisa_da_silvea($1, null, 'plano', $4, jsonb_build_object('antes', a.nome, 'agora', b.nome), now(), \
           now() + interval '2 days') from planos a, planos b where a.id = $2 and b.id = $3",
    )
    .bind(clinica)
    .bind(antes)
    .bind(agora)
    .bind(novo_id().to_string())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// O que se combinou com a clínica, para o próximo que atender saber. Fica no histórico, que ninguém apaga.
pub async fn anota(
    State(casa): State<Casa>,
    AtendeOuCobra(q): AtendeOuCobra,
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
