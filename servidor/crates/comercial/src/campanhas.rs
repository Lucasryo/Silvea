//! Mensagem para muita gente, só para quem disse sim. Nada sai sozinho: preparar põe cada mensagem na fila da
//! recepção, e recolher tira da fila o que ainda não foi mandado. O público nunca é escolhido por doença.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::tipos::{Hora, Versao, exige, registra, traduz};

/// Quem recebeu campanha há menos que isto descansa.
const DESCANSO_DIAS: i32 = 30;
const POR_VEZ: i64 = 500;
/// Sempre no fim, e a pessoa que escreve não tira.
const SAIDA: &str = "Para não receber mais, responda SAIR.";

#[derive(Serialize, FromRow)]
pub struct Campanha {
    id: Uuid,
    nome: String,
    publico: String,
    dias: i16,
    texto: String,
    situacao: String,
    preparada_em: Option<Hora>,
    criada_em: Hora,
    versao: i32,
    na_fila: i64,
    enviadas: i64,
    /// Marcaram horário até 30 dias depois de receber.
    marcaram: i64,
}

macro_rules! campanha {
    ($filtro:literal) => {
        concat!(
            "select k.id, k.nome, k.publico, k.dias, k.texto, k.situacao, k.preparada_em, k.criada_em, k.versao, \
                    m.na_fila, m.enviadas, m.marcaram from campanhas k cross join lateral ( \
                 select count(*) filter (where m.situacao in ('pronta', 'aprovada')) as na_fila, \
                        count(*) filter (where m.situacao = 'enviada') as enviadas, \
                        count(distinct m.paciente_id) filter (where m.situacao = 'enviada' and exists ( \
                            select 1 from compromissos c where c.paciente_id = m.paciente_id and c.criado_em > m.enviada_em \
                              and c.criado_em < m.enviada_em + interval '30 days' and c.situacao <> 'cancelado')) as marcaram \
                 from mensagens m where m.assunto = 'campanha' and m.assunto_id = k.id) m ",
            $filtro
        )
    };
}

async fn entra(app: &App, s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::GerenciarCampanhas)?;
    app.exige_modulo(s, "campanhas").await
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let l: Vec<Campanha> = sqlx::query_as(campanha!("order by k.criada_em desc, k.id desc limit 100"))
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l })))
}

async fn le(tx: &mut Tx, id: Uuid) -> Resposta<Campanha> {
    sqlx::query_as(campanha!("where k.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

pub async fn uma(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Campanha>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let c = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(c))
}

#[derive(Deserialize)]
pub struct Gravar {
    versao: Option<i32>,
    nome: String,
    publico: String,
    dias: i16,
    texto: String,
}

/// Só `{nome}` e `{clinica}` viram outra coisa. Chave desconhecida sairia escrita para o paciente.
fn confere_texto(t: &str) -> Resposta<()> {
    let limpo = t.replace("{nome}", "").replace("{clinica}", "");
    if limpo.contains(['{', '}']) {
        return Err(Erro::invalido("chave_desconhecida", "Use só {nome} e {clinica} entre chaves."));
    }
    if limpo.trim().chars().count() < 10 {
        return Err(Erro::invalido("falta_texto", "Mensagem: escreva um pouco mais."));
    }
    Ok(())
}

pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(g): Corpo<Gravar>,
) -> Resposta<Json<Campanha>> {
    entra(&app, &s).await?;
    let nome = exige(Some(g.nome), 80, "Nome")?;
    let texto = exige(Some(g.texto), 900, "Mensagem")?;
    confere_texto(&texto)?;
    let limite = match g.publico.as_str() {
        "aniversario" => 1..=60,
        "sumiu" => 30..=1825,
        "orcamento_parado" => 1..=365,
        _ => return Err(Erro::invalido("publico_desconhecido", "Escolha para quem é a campanha.")),
    };
    if !limite.contains(&g.dias) {
        return Err(Erro::invalido(
            "dias_invalidos",
            format!("Use de {} a {} dias.", limite.start(), limite.end()),
        ));
    }
    let mut tx = app.tx(&s).await?;
    let versao: i32 = sqlx::query_scalar(
        "insert into campanhas as k (clinica_id, id, nome, publico, dias, texto, criada_por) \
         select $1, $2, $3, $4, $5, $6, $7 where $8::int is null or exists (select 1 from campanhas where id = $2) \
         on conflict (clinica_id, id) do update set nome = excluded.nome, publico = excluded.publico, dias = excluded.dias, \
             texto = excluded.texto, versao = k.versao + 1 where k.versao = $8 and k.situacao = 'rascunho' \
         returning versao",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(nome)
    .bind(&g.publico)
    .bind(g.dias)
    .bind(texto)
    .bind(s.usuario)
    .bind(g.versao)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?
    .ok_or(Erro::VersaoAntiga)?;
    registra(&mut tx, &s, if versao == 1 { "criou" } else { "mudou" }, ("campanha", id, versao), json!({}))
        .await?;
    let c = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(c))
}

/// O dia e o mês num número só: 31 de dezembro é 1231.
macro_rules! dia_e_mes {
    ($d:literal) => {
        concat!("(extract(month from ", $d, ") * 100 + extract(day from ", $d, "))::int")
    };
}

/// Os aniversários que caem em `$dias` dias, a partir de `$de`. É uma lista só, feita uma vez, e não uma conta por
/// paciente. Quem nasceu em 29 de fevereiro faz anos no dia 28 dos outros anos, como nas rotinas.
macro_rules! aniversarios {
    ($de:literal, $dias:literal) => {
        concat!(
            "array(select unnest(array[",
            dia_e_mes!("d"),
            ", case when to_char(d, 'MMDD') = '0228' and to_char(d + 1, 'MMDD') = '0301' then 229 end]) \
               from generate_series(0, ",
            $dias,
            " - 1) n cross join lateral (select ",
            $de,
            " + n as d) x)"
        )
    };
}

/// Quem a campanha alcança e por que alguém fica de fora. `$1` público, `$2` dias, `$3` fuso, `$4` descanso.
macro_rules! publico {
    ($depois:literal) => {
        concat!(
            "with alvo as materialized ( \
               select p.id, coalesce(p.nome_social, p.nome) as nome, p.telefone from pacientes p \
               where not exists (select 1 from pacientes_ficha f where f.paciente_id = p.id and f.falecido_em is not null) and case $1 \
                 when 'aniversario' then ",
            dia_e_mes!("p.nascimento"),
            " = any (",
            aniversarios!("(now() at time zone $3)::date", "$2::int"),
            ") \
                 when 'sumiu' then exists (select 1 from compromissos c where c.paciente_id = p.id and c.situacao = 'finalizado') \
                   and not exists (select 1 from compromissos c where c.paciente_id = p.id and c.situacao not in ('cancelado', 'faltou') \
                                     and c.inicio > now() - make_interval(days => $2)) \
                 else exists (select 1 from orcamentos o where o.paciente_id = p.id and o.situacao = 'enviado' \
                                and o.enviado_em < now() - make_interval(days => $2) \
                                and (o.valido_ate is null or o.valido_ate >= (now() at time zone $3)::date)) end), \
             v as materialized (select a.*, \
                 coalesce((select c.aceita from consentimentos c where c.paciente_id = a.id and c.finalidade = 'campanhas' \
                            order by c.quando desc, c.id desc limit 1), false) as aceita, \
                 exists (select 1 from mensagens m where m.paciente_id = a.id and m.assunto = 'campanha' \
                           and m.situacao <> 'cancelada' and m.criada_em > now() - make_interval(days => $4)) as descansa \
               from alvo a), \
             vai as (select * from v where aceita and telefone is not null and not descansa) ",
            $depois
        )
    };
}

/// A mensagem como a pessoa vai ler: primeiro nome, nome da clínica e como sair.
fn escreve(texto: &str, nome: &str, clinica: &str) -> String {
    let primeiro = nome.split_whitespace().next().unwrap_or(nome);
    format!("{}\n\n{SAIDA}", texto.replace("{nome}", primeiro).replace("{clinica}", clinica))
}

#[derive(FromRow)]
struct Contas {
    publico: i64,
    sem_permissao: i64,
    sem_telefone: i64,
    descansam: i64,
    vao: i64,
}

async fn conta(tx: &mut Tx, s: &Sessao, c: &Campanha) -> Resposta<Value> {
    let n: Contas = sqlx::query_as(publico!(
        "select count(*) as publico, count(*) filter (where not aceita) as sem_permissao, \
                count(*) filter (where aceita and telefone is null) as sem_telefone, \
                count(*) filter (where aceita and telefone is not null and descansa) as descansam, \
                (select count(*) from vai) as vao from v"
    ))
    .bind(&c.publico)
    .bind(i32::from(c.dias))
    .bind(&s.clinica.fuso)
    .bind(DESCANSO_DIAS)
    .fetch_one(&mut **tx)
    .await?;
    Ok(json!({ "publico": n.publico, "sem_permissao": n.sem_permissao, "sem_telefone": n.sem_telefone,
               "receberam_ha_pouco": n.descansam, "vao_receber": n.vao.min(POR_VEZ), "ficam_para_depois": (n.vao - POR_VEZ).max(0) }))
}

/// As contas e um exemplo, antes de pôr qualquer coisa na fila.
pub async fn previa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let c = le(&mut tx, id).await?;
    let mut r = conta(&mut tx, &s, &c).await?;
    tx.commit().await?;
    r["exemplo"] = escreve(&c.texto, "Nome", &s.clinica.nome).into();
    Ok(Json(r))
}

pub async fn prepara(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Versao>,
) -> Resposta<Json<Campanha>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let c = le(&mut tx, id).await?;
    if c.versao != v.versao {
        return Err(Erro::VersaoAntiga);
    }
    if c.situacao != "rascunho" {
        return Err(Erro::conflito("fora_de_hora", "Esta campanha já está na fila."));
    }
    // Trava a campanha antes de escrever: dois cliques não mandam duas vezes.
    sqlx::query("update campanhas set situacao = 'preparada', preparada_em = now(), versao = versao + 1 where id = $1 and versao = $2 returning id")
        .bind(id)
        .bind(v.versao)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::VersaoAntiga)?;
    let texto = escreve(&c.texto, "{nome}", &s.clinica.nome);
    let quantas = sqlx::query(publico!(
        "insert into mensagens (clinica_id, id, paciente_id, texto, assunto, assunto_id) \
         select $5, id_em_ordem(), id, replace($6, '{nome}', split_part(btrim(nome), ' ', 1)), 'campanha', $7 \
         from vai order by nome, id limit $8"
    ))
    .bind(&c.publico)
    .bind(i32::from(c.dias))
    .bind(&s.clinica.fuso)
    .bind(DESCANSO_DIAS)
    .bind(s.clinica.id)
    .bind(texto)
    .bind(id)
    .bind(POR_VEZ)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if quantas == 0 {
        return Err(Erro::conflito(
            "ninguem_para_receber",
            "Ninguém deste público pode receber agora. Veja o motivo na prévia.",
        ));
    }
    registra(&mut tx, &s, "preparou", ("campanha", id, v.versao + 1), json!({ "mensagens": quantas }))
        .await?;
    let c = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(c))
}

/// Tira da fila o que ainda não foi mandado. Se nada saiu, a campanha volta a ser rascunho; se saiu, encerra.
pub async fn recolhe(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Versao>,
) -> Resposta<Json<Campanha>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let c = le(&mut tx, id).await?;
    if c.versao != v.versao {
        return Err(Erro::VersaoAntiga);
    }
    if c.situacao != "preparada" {
        return Err(Erro::conflito("fora_de_hora", "Esta campanha não está na fila."));
    }
    sqlx::query("update campanhas set versao = versao + 1 where id = $1 and versao = $2 returning id")
        .bind(id)
        .bind(v.versao)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::VersaoAntiga)?;
    let tiradas = sqlx::query(
        "update mensagens set situacao = 'cancelada', versao = versao + 1 \
         where assunto = 'campanha' and assunto_id = $1 and situacao in ('pronta', 'aprovada', 'falhou')",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    sqlx::query(
        "update campanhas set situacao = case when exists (select 1 from mensagens where assunto = 'campanha' and assunto_id = $1 \
             and situacao = 'enviada') then 'encerrada' else 'rascunho' end where id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    registra(&mut tx, &s, "recolheu", ("campanha", id, v.versao + 1), json!({ "mensagens": tiradas }))
        .await?;
    let c = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(c))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    #[test]
    fn mensagem_leva_o_primeiro_nome_e_sempre_ensina_a_sair() {
        let t = escreve("Oi, {nome}. Faz tempo! {clinica}", "Nair Coelho", "Lumiar");
        assert_eq!(t, "Oi, Nair. Faz tempo! Lumiar\n\nPara não receber mais, responda SAIR.");
    }

    /// Todo nascido em 2000, na virada do ano e em volta de fevereiro. A conta de um em um, somando os anos, é a prova.
    #[sqlx::test(migrations = false)]
    async fn quem_nasceu_em_29_de_fevereiro_tambem_faz_anos(banco: sqlx::PgPool) {
        let (prazos, de_cada, diferentes): (i64, Vec<String>, i64) = sqlx::query_as(concat!(
            "with prazo as (select de::date as de, dias from unnest(array['2026-12-29', '2026-12-31', '2027-01-01', '2027-02-20', \
                 '2027-02-27', '2027-02-28', '2027-03-01', '2028-02-27', '2028-02-28', '2028-02-29', '2028-03-01', '2100-02-28']) de, \
                 unnest(array[1, 2, 7, 60]) dias), \
             x as (select p.de, p.dias, n::date as nasceu, ",
            dia_e_mes!("n::date"),
            " = any (",
            aniversarios!("p.de", "p.dias"),
            ") is true as na_lista, exists (select 1 from generate_series(0, p.dias - 1) i \
                 where (n::date + make_interval(years => extract(year from p.de + i)::int - 2000))::date = p.de + i) as faz_anos \
               from prazo p cross join generate_series('2000-01-01'::date, '2000-12-31', '1 day') n) \
             select count(distinct (de, dias)), \
                 array_agg(de || ' ' || to_char(nasceu, 'DD/MM') order by de, nasceu) filter (where na_lista and dias = 2 \
                   and de in ('2026-12-31', '2027-02-27', '2027-02-28', '2028-02-28')), \
                 count(*) filter (where na_lista is distinct from faz_anos) from x"
        ))
        .fetch_one(&banco)
        .await
        .unwrap();
        assert_eq!((prazos, diferentes), (48, 0));
        let esperados = [
            "2026-12-31 01/01",
            "2026-12-31 31/12",
            "2027-02-27 27/02",
            "2027-02-27 28/02",
            "2027-02-27 29/02",
            "2027-02-28 28/02",
            "2027-02-28 29/02",
            "2027-02-28 01/03",
            "2028-02-28 28/02",
            "2028-02-28 29/02",
        ];
        assert_eq!(de_cada, esperados);
    }

    #[test]
    fn chave_que_nao_existe_e_barrada() {
        assert!(confere_texto("Oi, {nome}, da {clinica}: venha nos ver").is_ok());
        assert!(confere_texto("Oi, {doenca}, venha nos ver").is_err());
        assert!(confere_texto("{nome} {clinica}").is_err());
    }
}
