//! O que a Silvea fez, em palavras: cada rotina, cada caso, o que voltou depois e o desfazer do que ainda dá.

use std::collections::BTreeMap;

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    banco::Tx,
    erro::{Busca, Corpo},
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    Cena, MODULO,
    gatilhos::{Voz, acha},
    prova::plural,
};
use crate::tipos::{Dia, Hora, Mudanca, registra};

const CASOS: i64 = 400;

/// Uma pessoa conta uma vez por caso, e só depois de a mensagem ter saído de verdade. Não promete que foi a mensagem:
/// diz o que aconteceu depois dela.
macro_rules! voltou {
    () => {
        "case when m.enviada_em is null then null else case r.quando \
             when 'r_confirma' then (select min(h.quando) from auditoria h where h.alvo_id = f.sobre and h.acao like 'confirmou%' \
                 and h.quando > m.enviada_em and h.quando < m.enviada_em + interval '7 days') \
             when 'r_falta' then (select min(n.criado_em) from compromissos n where n.paciente_id = f.paciente_id \
                 and n.criado_em > m.enviada_em and n.criado_em < m.enviada_em + interval '30 days' and n.situacao <> 'cancelado') \
             when 'r_retorno' then (select min(n.criado_em) from compromissos n join compromissos o on o.id = f.sobre \
                 where n.paciente_id = f.paciente_id and n.profissional_id = o.profissional_id and n.criado_em > m.enviada_em \
                 and n.criado_em < m.enviada_em + interval '30 days' and n.situacao <> 'cancelado') \
             when 'r_vaga' then (select min(n.criado_em) from compromissos n join compromissos o on o.id = f.sobre \
                 where n.paciente_id = f.paciente_id and n.profissional_id = o.profissional_id and n.criado_em > m.enviada_em \
                 and n.situacao <> 'cancelado' and n.inicio < o.fim and n.fim > o.inicio) \
             when 'r_orcamento' then (select o.respondido_em from orcamentos o where o.id = f.sobre and o.situacao = 'fechado' \
                 and o.respondido_em > m.enviada_em) \
             when 'r_conta' then (select l.confirmado_em from lancamentos l where l.id = f.sobre and l.situacao = 'confirmado' \
                 and l.confirmado_em > m.enviada_em) end end"
    };
}

#[derive(FromRow)]
struct Linha {
    id: Uuid,
    regra_id: Uuid,
    quando_regra: String,
    dia: Dia,
    quando: Hora,
    passo: i16,
    situacao: String,
    porque: Option<String>,
    alvo: String,
    sobre: Uuid,
    paciente_id: Option<Uuid>,
    nome: Option<String>,
    texto: Option<String>,
    mensagem: Option<String>,
    tarefa: Option<String>,
    tarefa_feita: bool,
    voltou_em: Option<Hora>,
}

#[derive(Deserialize)]
pub struct Pedido {
    /// 1 é ontem e hoje. 7 é a semana.
    dias: Option<i32>,
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(p): Busca<Pedido>) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    app.exige_modulo(&s, MODULO).await?;
    let dias = p.dias.unwrap_or(7);
    if ![1, 7, 30].contains(&dias) {
        return Err(Erro::invalido("periodo", "Escolha ontem, a semana ou o mês."));
    }
    let ve = s.permissoes.tem(Permissao::VerFichaPaciente);
    let mut tx = app.tx(&s).await?;
    let cena = Cena::le(&mut tx, &s.clinica.fuso, OffsetDateTime::now_utc()).await?;
    let hoje = cena.agora.date();
    let de = hoje - time::Duration::days(dias.into());
    let casos: Vec<Linha> = sqlx::query_as(concat!(
        "select f.id, f.regra_id, r.quando as quando_regra, f.dia, f.quando, f.passo, f.situacao, f.porque, f.alvo, f.sobre, \
                f.paciente_id, coalesce(p.nome_social, p.nome) as nome, coalesce(m.texto, t.texto) as texto, \
                m.situacao as mensagem, case when t.id is not null then coalesce(u.nome, t.para_cargo) end as tarefa, \
                t.feita_em is not null as tarefa_feita, ",
        voltou!(),
        " as voltou_em \
         from (select * from rotina_feitos where dia >= $1 order by dia desc, quando desc, id desc limit $2) f \
         join regras r on r.id = f.regra_id left join pacientes p on p.id = f.paciente_id \
         left join mensagens m on m.id = f.mensagem_id left join tarefas t on t.id = f.tarefa_id \
         left join usuarios u on u.id = t.para order by f.quando desc, f.id desc"
    ))
    .bind(Dia(de))
    .bind(CASOS)
    .fetch_all(&mut *tx)
    .await?;
    let contas = contas(&mut tx, Dia(de)).await?;
    tx.commit().await?;

    let mut grupos: BTreeMap<Uuid, Vec<&Linha>> = BTreeMap::new();
    for c in &casos {
        grupos.entry(c.regra_id).or_default().push(c);
    }
    let itens: Vec<Value> = contas
        .iter()
        .map(|c| {
            let g = acha(&c.quando);
            json!({
                "regra_id": c.regra_id, "quando": c.quando, "nome": g.map_or("Rotina", |g| g.nome),
                "mensagens": c.mensagens, "tarefas": c.tarefas, "mostrou": c.mostrou, "segurou": c.segurou, "retirou": c.retirou,
                "desfeitos": c.desfeitos, "esperam": c.esperam, "sairam": c.sairam, "voltaram": c.voltaram,
                "voltou": g.and_then(|g| g.voltou).map(|(um, uns)| if c.voltaram == 1 { um } else { uns }),
                "frase": em_palavras(c, &cena.voz),
                "casos": grupos.get(&c.regra_id).into_iter().flatten().map(|l| caso(l, ve)).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(Json(json!({
        "de": Dia(de), "ate": Dia(hoje), "frase": resumo(&contas), "paradas": cena.paradas, "whatsapp": cena.whatsapp, "itens": itens,
        "cortada": i64::try_from(casos.len()).unwrap_or(0) >= CASOS,
    })))
}

fn caso(l: &Linha, ve: bool) -> Value {
    // Sai de volta o que ainda está com a clínica: mensagem que não foi, tarefa que ninguém fez.
    let volta = l.situacao == "fez"
        && (matches!(l.mensagem.as_deref(), Some("pronta" | "aprovada" | "falhou"))
            || (l.tarefa.is_some() && !l.tarefa_feita));
    json!({
        "id": l.id, "dia": l.dia, "quando": l.quando, "passo": l.passo, "situacao": l.situacao, "porque": l.porque, "alvo": l.alvo,
        "sobre": l.sobre, "paciente_id": l.paciente_id.filter(|_| ve), "nome": l.nome.as_ref().filter(|_| ve),
        "texto": l.texto.as_ref().filter(|_| ve || l.paciente_id.is_none()), "mensagem": l.mensagem, "tarefa": l.tarefa,
        "tarefa_feita": l.tarefa_feita, "voltou_em": l.voltou_em, "da_para_voltar": volta, "rotina": l.quando_regra,
    })
}

#[derive(FromRow)]
pub struct Conta {
    regra_id: Uuid,
    quando: String,
    mensagens: i64,
    tarefas: i64,
    mostrou: i64,
    segurou: i64,
    retirou: i64,
    desfeitos: i64,
    esperam: i64,
    sairam: i64,
    voltaram: i64,
}

/// Os números vêm do banco inteiro, não da página de casos.
async fn contas(tx: &mut Tx, de: Dia) -> Resposta<Vec<Conta>> {
    Ok(sqlx::query_as(concat!(
        "select x.regra_id, x.quando_regra as quando, \
                count(*) filter (where situacao = 'fez' and ms in ('pronta', 'falhou', 'aprovada', 'enviada')) as mensagens, \
                count(*) filter (where situacao = 'fez' and tarefa_id is not null) as tarefas, \
                count(*) filter (where situacao = 'mostrou') as mostrou, count(*) filter (where situacao = 'segurou') as segurou, \
                count(*) filter (where situacao = 'retirou') as retirou, count(*) filter (where situacao = 'desfeito') as desfeitos, \
                count(*) filter (where situacao = 'fez' and ms in ('pronta', 'falhou')) as esperam, \
                count(*) filter (where ms = 'enviada') as sairam, count(distinct alvo) filter (where voltou is not null) as voltaram \
         from (select f.*, r.quando as quando_regra, m.situacao as ms, ",
        voltou!(),
        " as voltou from rotina_feitos f join regras r on r.id = f.regra_id left join mensagens m on m.id = f.mensagem_id \
          where f.dia >= $1) x group by 1, 2 order by max(x.quando) desc, 1"
    ))
    .bind(de)
    .fetch_all(&mut **tx)
    .await?)
}

fn n(x: i64, um: &str, uns: &str) -> String {
    plural(usize::try_from(x).unwrap_or(0), um, uns)
}

/// Uma rotina em uma ou duas frases. Só entra o que aconteceu.
fn em_palavras(c: &Conta, v: &Voz) -> String {
    let mut l = vec![];
    if c.sairam > 0 {
        l.push(format!("{} para {}.", n(c.sairam, "mensagem saiu", "mensagens saíram"), plural_do(v)));
    }
    if c.esperam > 0 {
        l.push(format!("{} o seu sim.", n(c.esperam, "mensagem espera", "mensagens esperam")));
    }
    let indo = c.mensagens - c.sairam - c.esperam;
    if indo > 0 {
        l.push(format!("{} na hora certa.", n(indo, "mensagem sai", "mensagens saem")));
    }
    if c.tarefas > 0 {
        l.push(format!("{} para a equipe.", n(c.tarefas, "tarefa", "tarefas")));
    }
    if c.mostrou > 0 {
        l.push(format!("Teria agido {}. Só mostrou.", n(c.mostrou, "vez", "vezes")));
    }
    if c.voltaram > 0
        && let Some((um, uns)) = acha(&c.quando).and_then(|g| g.voltou)
    {
        l.push(format!("{} depois da mensagem.", n(c.voltaram, um, uns)));
    }
    if c.retirou > 0 {
        l.push(format!("{} da fila, porque já não fazia sentido.", n(c.retirou, "saiu", "saíram")));
    }
    if c.segurou > 0 {
        l.push(format!("Um freio segurou {}.", n(c.segurou, "vez", "vezes")));
    }
    if c.desfeitos > 0 {
        l.push(format!("A equipe desfez {}.", c.desfeitos));
    }
    l.join(" ")
}

fn plural_do(v: &Voz) -> &'static str {
    if v.dono == "tutor" { "tutores" } else { "pacientes" }
}

/// Tudo numa frase, para o alto da lista e para o Hoje.
fn resumo(l: &[Conta]) -> Option<String> {
    let soma = |f: fn(&Conta) -> i64| l.iter().map(f).sum::<i64>();
    let (sairam, esperam, tarefas) = (soma(|c| c.sairam), soma(|c| c.esperam), soma(|c| c.tarefas));
    let mostrou = soma(|c| c.mostrou);
    let mut p = vec![];
    if sairam > 0 {
        p.push(n(sairam, "mensagem saiu", "mensagens saíram"));
    }
    if tarefas > 0 {
        p.push(n(tarefas, "tarefa criada", "tarefas criadas"));
    }
    for c in l.iter().filter(|c| c.voltaram > 0) {
        if let Some((um, uns)) = acha(&c.quando).and_then(|g| g.voltou) {
            p.push(n(c.voltaram, um, uns));
        }
    }
    if esperam > 0 {
        p.push(n(esperam, "espera o seu sim", "esperam o seu sim"));
    }
    if p.is_empty() && mostrou > 0 {
        p.push(n(mostrou, "vez em que teria agido", "vezes em que teria agido"));
    }
    (!p.is_empty()).then(|| p.join(", ") + ".")
}

/// Uma linha no Hoje da gerência: de ontem para cá.
#[derive(Debug, serde::Serialize)]
pub struct NoDia {
    pub texto: String,
    pub esperam: i64,
}

/// Uma rotina que parou sozinha, e os números que fizeram ela parar.
#[derive(Debug, FromRow)]
pub struct Parada {
    pub id: Uuid,
    quando: String,
    ia: i64,
    normal: i64,
}

impl Parada {
    pub fn nome(&self) -> &'static str {
        acha(&self.quando).map_or("Rotina", |g| g.nome)
    }
    pub fn porque(&self) -> String {
        porque_parou(self.ia, self.normal)
    }
}

pub fn porque_parou(ia: i64, normal: i64) -> String {
    let costuma = if normal <= 0 { "quase nunca age".to_owned() } else { format!("a média é {normal}") };
    format!("Ia agir {} num dia só, e {costuma}. Nada saiu.", n(ia, "vez", "vezes"))
}

pub async fn no_dia(tx: &mut Tx, fuso: &str) -> Resposta<(Option<NoDia>, Vec<Parada>)> {
    let ontem: Dia = sqlx::query_scalar("select (now() at time zone $1)::date - 1")
        .bind(fuso)
        .fetch_one(&mut **tx)
        .await?;
    let l = contas(tx, ontem).await?;
    let paradas = sqlx::query_as(
        "select id, quando, coalesce((parou ->> 'ia')::bigint, 0) as ia, coalesce((parou ->> 'normal')::float8, 0)::bigint as normal \
         from regras where parou is not null and ligada order by ordem limit 3",
    )
    .fetch_all(&mut **tx)
    .await?;
    let texto = resumo(&l).map(|texto| NoDia { texto, esperam: l.iter().map(|c| c.esperam).sum() });
    Ok((texto, paradas))
}

#[derive(Deserialize)]
pub struct Desfaz {
    ids: Vec<Uuid>,
}

/// Tira da fila as mensagens que ainda não saíram e as tarefas que ninguém fez. O que já saiu fica, e a resposta diz.
pub async fn desfaz(State(app): State<App>, Quem(s): Quem, Corpo(d): Corpo<Desfaz>) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    if d.ids.is_empty() || d.ids.len() > 400 {
        return Err(Erro::invalido("quantos", "Escolha de um a quatrocentos."));
    }
    let mut tx = app.tx(&s).await?;
    let l: Vec<(Uuid, Uuid, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "select f.id, f.regra_id, m.id, t.id from rotina_feitos f \
         left join mensagens m on m.id = f.mensagem_id and m.situacao in ('pronta', 'aprovada', 'falhou') \
         left join tarefas t on t.id = f.tarefa_id and t.feita_em is null \
         where f.id = any($1) and f.situacao = 'fez' and (m.id is not null or t.id is not null) \
         order by f.id for update of f",
    )
    .bind(&d.ids)
    .fetch_all(&mut *tx)
    .await?;
    let Some(regra) = l.first().map(|x| x.1) else {
        let ha: bool = sqlx::query_scalar("select exists (select 1 from rotina_feitos where id = any($1))")
            .bind(&d.ids)
            .fetch_one(&mut *tx)
            .await?;
        return Err(if ha {
            Erro::conflito(
                "ja_saiu",
                "O que já saiu ou já foi feito não volta. Mande outra mensagem corrigindo.",
            )
        } else {
            Erro::NaoEncontrado
        });
    };
    let detalhe = json!({ "quantos": l.len() });
    registra(
        &mut tx,
        &s,
        Mudanca {
            acao: "desfez_rotina",
            alvo: "regra",
            id: regra,
            versao: 1,
            detalhe,
            avisa: Some(("mensagem", regra)),
        },
    )
    .await?;
    let ids: Vec<Uuid> = l.iter().map(|x| x.0).collect();
    let mensagens: Vec<Uuid> = l.iter().filter_map(|x| x.2).collect();
    let tarefas: Vec<Uuid> = l.iter().filter_map(|x| x.3).collect();
    sqlx::query(
        "with m as (update mensagens set situacao = 'cancelada', versao = versao + 1 \
                    where id = any($2) and situacao in ('pronta', 'aprovada', 'falhou')) \
         update rotina_feitos set situacao = 'desfeito', porque = 'Desfeito por alguém da equipe.', versao = versao + 1 where id = any($1)",
    )
    .bind(&ids)
    .bind(&mensagens)
    .execute(&mut *tx)
    .await?;
    if !tarefas.is_empty() {
        sqlx::query("select tira_tarefas_da_rotina($1)").bind(&tarefas).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "desfeitos": ids.len(), "ja_tinham_ido": d.ids.len().saturating_sub(ids.len()) })))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn conta() -> Conta {
        Conta {
            regra_id: Uuid::nil(),
            quando: "r_confirma".into(),
            mensagens: 14,
            tarefas: 2,
            mostrou: 0,
            segurou: 1,
            retirou: 0,
            desfeitos: 0,
            esperam: 3,
            sairam: 11,
            voltaram: 8,
        }
    }

    #[test]
    fn conta_o_que_houve_em_palavras() {
        let v = Voz { um: "paciente", dono: "paciente", ato: "consulta" };
        assert_eq!(
            em_palavras(&conta(), &v),
            "11 mensagens saíram para pacientes. 3 mensagens esperam o seu sim. 2 tarefas para a equipe. \
             8 confirmaram depois da mensagem. Um freio segurou 1 vez."
        );
        assert_eq!(
            resumo(&[conta()]).unwrap(),
            "11 mensagens saíram, 2 tarefas criadas, 8 confirmaram, 3 esperam o seu sim."
        );
        assert_eq!(resumo(&[]), None);
        assert_eq!(porque_parou(300, 12), "Ia agir 300 vezes num dia só, e a média é 12. Nada saiu.");
    }
}
