//! Arcada em 3D: a boca do paciente, o plano e o orçamento que sai dele. Módulo `arcada_3d`.
//! O sistema guarda o que a pessoa marcou e soma os preços da clínica. Não escolhe tratamento nem inventa preço.

use std::collections::{BTreeMap, BTreeSet};

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use time::{OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::{leitura, texto::limpa};

const MODULO: &str = "arcada_3d";
const PAGINA: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Face {
    O,
    V,
    L,
    M,
    D,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum NaFace {
    Carie,
    Rest,
}

/// A tela marca com 1 e 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum Marca {
    Sim(bool),
    Numero(u8),
}

/// Um dente, só com o que a tela conhece. Campo a mais é erro da tela, não vira dado perdido.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Dente {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    f: BTreeMap<Face, NaFace>,
    #[serde(skip_serializing_if = "Option::is_none")]
    falta: Option<Marca>,
    #[serde(skip_serializing_if = "Option::is_none")]
    polpa: Option<Marca>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trinca: Option<Marca>,
    #[serde(skip_serializing_if = "Option::is_none")]
    canal: Option<Marca>,
    #[serde(skip_serializing_if = "Option::is_none")]
    coroa: Option<Marca>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "impl")]
    implante: Option<Marca>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ponte: Option<Marca>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nota: Option<String>,
}

type Dentes = BTreeMap<String, Dente>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Caminho3d {
    Rest,
    Canal,
    Coroa,
    Impl,
    Ponte,
    Extr,
    Espera,
}

impl Caminho3d {
    /// Nome na tabela de preços e as etapas que somam o preço quando ele não está inteiro.
    fn ficha(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Rest => ("Restauração", &[]),
            Self::Canal => ("Canal e coroa", &["Tratamento de canal", "Coroa"]),
            Self::Coroa => ("Coroa", &[]),
            Self::Impl => ("Implante e coroa", &["Implante", "Coroa do implante"]),
            Self::Ponte => ("Ponte de três dentes", &["Preparo da ponte", "Ponte"]),
            Self::Extr => ("Extração", &[]),
            Self::Espera => ("Esperar", &[]),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Passo {
    /// Da tela, para ela achar o passo. Número ou texto.
    id: Value,
    n: u8,
    k: Caminho3d,
    /// Fica no plano e não vai para o orçamento.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    fora: bool,
    /// Outro item da tabela de preços, escolhido pela pessoa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    procedimento_id: Option<Uuid>,
    /// Em que visita entra. Sem dizer, a primeira.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    visita: Option<u8>,
}

fn existe(n: u8) -> bool {
    (1..=4).contains(&(n / 10)) && (1..=8).contains(&(n % 10))
}

fn confere(dentes: &Dentes, plano: &[Passo]) -> Resposta<()> {
    let recusa = |m: &str| Err(Erro::invalido("arcada_invalida", m));
    for (n, d) in dentes {
        // Sem zero nem sinal na frente: `046` seria um segundo registro do mesmo dente.
        if !n.parse::<u8>().is_ok_and(|v| existe(v) && v.to_string() == *n) {
            return recusa("Um dos dentes não existe.");
        }
        let marcas = [d.falta, d.polpa, d.trinca, d.canal, d.coroa, d.implante, d.ponte];
        if marcas.into_iter().flatten().any(|m| matches!(m, Marca::Numero(n) if n > 1)) {
            return recusa("Uma das marcas não vale.");
        }
        if d.nota.as_ref().is_some_and(|t| t.contains('\0') || t.chars().count() > 500) {
            return recusa("Uma das notas passou de 500 letras.");
        }
    }
    let mut vistos = BTreeSet::new();
    for p in plano {
        let id = match &p.id {
            Value::Number(_) => true,
            Value::String(t) => t.len() <= 40 && !t.contains('\0'),
            _ => false,
        };
        if !id || !existe(p.n) || p.visita.is_some_and(|v| !(1..=24).contains(&v)) {
            return recusa("Confira o plano.");
        }
        if !vistos.insert(p.n) {
            return recusa("Cada dente tem um caminho só no plano.");
        }
    }
    Ok(())
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Arcada {
    dentes: Value,
    plano: Value,
    /// Zero é a boca que ninguém marcou ainda.
    versao: i32,
    #[serde(with = "rfc3339::option")]
    mudada_em: Option<OffsetDateTime>,
    mudada_por: Option<String>,
    orcamento: Option<Value>,
}

/// Colunas da arcada `a`, com as faltas preenchidas quando ela ainda não existe.
macro_rules! colunas {
    () => {
        "coalesce(a.dentes, '{}') as dentes, coalesce(a.plano, '[]') as plano, coalesce(a.versao, 0) as versao, a.mudada_em, \
         (select u.nome from usuarios u where u.id = a.mudada_por) as mudada_por, \
         (select jsonb_build_object('id', o.id, 'situacao', o.situacao) from orcamentos o where o.id = a.orcamento_id and o.situacao <> 'cancelado') \
             as orcamento "
    };
}

pub async fn le(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
) -> Resposta<Json<Arcada>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let leitura = leitura::comeca(&s, paciente).await;
    let mut tx = app.tx(&s).await?;
    let a = sqlx::query_as::<_, Arcada>(concat!(
        "select ",
        colunas!(),
        ", case when $2 then anota_leitura($3, p.id) end as anotou \
         from pacientes p left join arcadas a on a.paciente_id = p.id where p.id = $1"
    ))
    .bind(paciente)
    .bind(leitura.nova)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    leitura.fecha(tx).await?;
    Ok(Json(a))
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    dentes: Dentes,
    plano: Vec<Passo>,
}

/// Cada gravação vira uma versão que não muda mais: o que estava marcado antes continua guardado. Com atendimento
/// aberto por quem marca, a versão fica ligada a ele: se era outra pessoa, a boca vai junto com o texto.
pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<Arcada>> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    confere(&e.dentes, &e.plano)?;
    let interno = |e: serde_json::Error| Erro::Interno(e.to_string());
    let (dentes, plano) =
        (serde_json::to_value(&e.dentes).map_err(interno)?, serde_json::to_value(&e.plano).map_err(interno)?);
    let mut tx = app.tx(&s).await?;
    let nova = sqlx::query_as::<_, Arcada>(concat!(
        "with nele as ( \
             select t.id from atendimentos t where t.paciente_id = $2 and t.profissional_id = $8 and t.situacao = 'aberto' \
             order by t.comecou_em desc, t.id desc limit 1 for share), \
         a as ( \
             insert into arcadas (clinica_id, paciente_id, dentes, plano, mudada_por) \
             select $1, p.id, $3, $4, $5 from pacientes p where p.id = $2 \
                 and ($6 = 0 or exists (select from arcadas x where x.paciente_id = p.id)) \
             on conflict (clinica_id, paciente_id) do update set dentes = $3, plano = $4, mudada_por = $5, \
                 mudada_em = now(), versao = arcadas.versao + 1 where arcadas.versao = $6 returning *), \
         guarda as ( \
             insert into arcada_versoes (clinica_id, paciente_id, versao, dentes, plano, usuario_id, atendimento_id) \
             select $1, $2, a.versao, $3, $4, $5, (select id from nele) from a), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $1, $7, $5, 'mudou_arcada', 'paciente', $2 from a) \
         select ",
        colunas!(),
        "from a"
    ))
    .bind(s.clinica.id)
    .bind(paciente)
    .bind(&dentes)
    .bind(&plano)
    .bind(s.usuario)
    .bind(e.versao)
    .bind(novo_id())
    .bind(s.profissional)
    .fetch_optional(&mut *tx)
    .await?;
    let a = match nova {
        Some(a) => a,
        None => sqlx::query_as::<_, Arcada>(concat!(
            "select ",
            colunas!(),
            "from pacientes p left join arcadas a on a.paciente_id = p.id where p.id = $1"
        ))
        .bind(paciente)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
        // Uma versão à frente com a mesma boca é o mesmo envio, repetido por queda de rede.
        .and_then(|a| {
            let mesma = a.versao == e.versao + 1 && a.dentes == dentes && a.plano == plano;
            if mesma { Ok(a) } else { Err(Erro::VersaoAntiga) }
        })?,
    };
    tx.commit().await?;
    Ok(Json(a))
}

#[derive(Deserialize)]
pub struct Pagina {
    /// A última versão que apareceu.
    cursor: Option<i32>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Versao {
    versao: i32,
    #[serde(with = "rfc3339")]
    quando: OffsetDateTime,
    por: Option<String>,
}

/// Quem mudou e quando. A boca de cada versão se abre uma por vez.
pub async fn versoes(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(p): Busca<Pagina>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let mut itens = sqlx::query_as::<_, Versao>(
        "select v.versao, v.quando, (select u.nome from usuarios u where u.id = v.usuario_id) as por \
         from arcada_versoes v where v.paciente_id = $1 and v.versao < $2 order by v.versao desc limit 31",
    )
    .bind(paciente)
    .bind(p.cursor.unwrap_or(i32::MAX))
    .fetch_all(&mut *tx)
    .await?;
    if itens.is_empty() {
        let existe: bool = sqlx::query_scalar("select exists (select from pacientes where id = $1)")
            .bind(paciente)
            .fetch_one(&mut *tx)
            .await?;
        if !existe {
            return Err(Erro::NaoEncontrado);
        }
    }
    tx.commit().await?;
    let tem_mais = itens.len() > PAGINA;
    itens.truncate(PAGINA);
    let cursor = itens.last().filter(|_| tem_mais).map(|v| v.versao);
    Ok(Json(json!({ "itens": itens, "cursor": cursor })))
}

pub async fn versao(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((paciente, versao)): Caminho<(Uuid, i32)>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let leitura = leitura::comeca(&s, paciente).await;
    let mut tx = app.tx(&s).await?;
    let (v, _): (Value, Option<i32>) = sqlx::query_as(
        "select jsonb_build_object('versao', v.versao, 'quando', v.quando, 'dentes', v.dentes, 'plano', v.plano, \
                 'por', (select u.nome from usuarios u where u.id = v.usuario_id)), \
             case when $3 then anota_leitura($4, v.paciente_id) end \
         from arcada_versoes v where v.paciente_id = $1 and v.versao = $2",
    )
    .bind(paciente)
    .bind(versao)
    .bind(leitura.nova)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    leitura.fecha(tx).await?;
    Ok(Json(v))
}

#[derive(Debug, Clone, Deserialize)]
struct Preco {
    id: Uuid,
    nome: String,
    preco: i64,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct ItemOrcado {
    procedimento_id: Option<Uuid>,
    descricao: String,
    detalhe: Value,
    preco: i64,
    /// A clínica ainda não pôs preço nisto: entra com zero e alguém precisa completar.
    sem_preco: bool,
}

/// Um item por tratamento. O preço vem da tabela da clínica: o item escolhido, o de mesmo nome ou a soma das
/// etapas. Não achou, não inventa.
fn itens(dentes: &Dentes, plano: &[Passo], tabela: &[Preco]) -> Vec<ItemOrcado> {
    let por_nome = |nome: &str| tabela.iter().find(|p| limpa(&p.nome) == limpa(nome));
    plano
        .iter()
        .filter(|p| !p.fora && p.k != Caminho3d::Espera)
        .map(|p| {
            let (nome, etapas) = p.k.ficha();
            let achado =
                p.procedimento_id.and_then(|id| tabela.iter().find(|t| t.id == id)).or_else(|| por_nome(nome));
            let soma = || etapas.iter().map(|e| por_nome(e).map(|p| p.preco)).sum::<Option<i64>>();
            let preco = achado.map(|a| a.preco).or_else(|| (!etapas.is_empty()).then(soma).flatten());
            let faces: Vec<Face> = dentes
                .get(&p.n.to_string())
                .filter(|_| p.k == Caminho3d::Rest)
                .map(|d| d.f.iter().filter(|(_, e)| **e == NaFace::Carie).map(|(f, _)| *f).collect())
                .unwrap_or_default();
            ItemOrcado {
                procedimento_id: achado.map(|a| a.id),
                descricao: format!("{}, dente {}", achado.map_or(nome, |a| &a.nome), p.n),
                detalhe: json!({ "dente": p.n, "faces": faces, "tratamento": p.k, "visita": p.visita.unwrap_or(1) }),
                preco: preco.unwrap_or(0),
                sem_preco: preco.is_none(),
            }
        })
        .collect()
}

#[derive(Deserialize)]
pub struct Pedido {
    versao: i32,
}

#[derive(sqlx::FromRow)]
struct ParaOrcar {
    versao: i32,
    dentes: Jsonb<Dentes>,
    plano: Jsonb<Vec<Passo>>,
    orcamento_id: Option<Uuid>,
    tabela: Jsonb<Vec<Preco>>,
}

/// Cria o orçamento em rascunho, ou atualiza o rascunho que já saiu desta arcada. Só troca os itens que vieram
/// daqui: o que o balcão acrescentou fica. Enviado ou respondido não muda, e nasce outro.
pub async fn orca(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<Pedido>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    // Travar a arcada põe dois pedidos juntos em fila: o segundo encontra o rascunho do primeiro.
    let a = sqlx::query_as::<_, ParaOrcar>(
        "select a.versao, a.dentes, a.plano, a.orcamento_id, \
             (select coalesce(jsonb_agg(jsonb_build_object('id', t.id, 'nome', t.nome, 'preco', t.preco) order by t.nome), '[]') \
                 from (select * from procedimentos x where x.ativo order by x.nome limit 2000) t) as tabela \
         from arcadas a where a.paciente_id = $1 for no key update of a",
    )
    .bind(paciente)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if a.versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    let novos = itens(&a.dentes.0, &a.plano.0, &a.tabela.0);
    if novos.is_empty() {
        return Err(Erro::invalido("plano_vazio", "Ponha ao menos um tratamento no plano."));
    }
    // Só tira os itens antigos se o orçamento ainda é rascunho, e já o deixa travado.
    let antigo: Option<(Uuid, i64)> = sqlx::query_as(
        "with o as (select id from orcamentos where id = $1 and situacao = 'rascunho' for update), \
         d as (delete from orcamento_itens i using o where i.orcamento_id = o.id and i.detalhe ? 'tratamento' returning 1) \
         select id, (select count(*) from d) from o",
    )
    .bind(a.orcamento_id)
    .fetch_optional(&mut *tx)
    .await?;
    let id = antigo.map_or_else(novo_id, |a| a.0);
    // "Duas restaurações" com quatro dentro engana quem lê: mudou o tanto de itens, o nome volta a ser o da arcada.
    let outro_nome = antigo.is_some_and(|a| usize::try_from(a.1) != Ok(novos.len()));
    if antigo.is_none() {
        sqlx::query(
            "insert into orcamentos (clinica_id, id, paciente_id, profissional_id, titulo, origem, criado_por) \
             values ($1, $2, $3, $4, 'Plano da arcada', 'arcada', $5)",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(paciente)
        .bind(profissional)
        .bind(s.usuario)
        .execute(&mut *tx)
        .await?;
    }
    // Desconto e parcelas de um rascunho mexido no balcão cabem de novo no total que mudou.
    let total: i64 = sqlx::query_scalar(
        "with resta as (select coalesce(max(ordem), 0) as ordem, coalesce(sum(preco * quantidade), 0)::bigint as total \
             from orcamento_itens where orcamento_id = $2), \
         novos as ( \
             insert into orcamento_itens (clinica_id, orcamento_id, ordem, procedimento_id, descricao, detalhe, preco) \
             select $1, $2, resta.ordem + i.n, (i.v ->> 'procedimento_id')::uuid, i.v ->> 'descricao', i.v -> 'detalhe', \
                 (i.v ->> 'preco')::bigint \
             from jsonb_array_elements($3) with ordinality i(v, n), resta returning preco), \
         soma as (select resta.total + (select sum(preco) from novos)::bigint as total from resta), \
         o as ( \
             update orcamentos x set total = soma.total, desconto = least(x.desconto, soma.total), \
                 parcelas = least(x.parcelas, greatest(1, soma.total - least(x.desconto, soma.total))), \
                 desconto_aprovado_por = case when x.total = soma.total then x.desconto_aprovado_por end, \
                 titulo = case when $7 then 'Plano da arcada' else x.titulo end, versao = x.versao + 1 \
             from soma where x.id = $2 returning x.total), \
         liga as (update arcadas set orcamento_id = $2 where paciente_id = $4), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             values ($1, $5, $6, 'orcou_arcada', 'orcamento', $2)) \
         select total from o",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(Jsonb(&novos))
    .bind(paciente)
    .bind(novo_id())
    .bind(s.usuario)
    .bind(outro_nome)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let sem_preco = novos.iter().filter(|i| i.sem_preco).count();
    let mut v = json!({
        "orcamento": { "id": id, "situacao": "rascunho" }, "itens": novos, "total": total, "sem_preco": sem_preco,
    });
    // Quem não vê preço na clínica não o lê aqui.
    if ![Permissao::VerFinanceiro, Permissao::VenderPacote, Permissao::LancarAtendimento]
        .into_iter()
        .any(|p| s.permissoes.tem(p))
    {
        v["total"] = Value::Null;
        for i in v["itens"].as_array_mut().into_iter().flatten() {
            i["preco"] = Value::Null;
        }
    }
    Ok((StatusCode::CREATED, Json(v)))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn le(d: Value, p: Value) -> Result<(Dentes, Vec<Passo>), String> {
        let d: Dentes = serde_json::from_value(d).map_err(|e| e.to_string())?;
        let p: Vec<Passo> = serde_json::from_value(p).map_err(|e| e.to_string())?;
        confere(&d, &p).map_err(|e| e.to_string())?;
        Ok((d, p))
    }

    #[test]
    fn a_boca_do_prototipo_vai_e_volta_igual() {
        let d = json!({ "21": { "trinca": 1, "nota": "Quebrou em novembro." }, "24": { "canal": 1, "coroa": 1 },
            "36": { "falta": 1 }, "46": { "f": { "O": "carie", "D": "carie" } }, "11": { "impl": true } });
        let p = json!([{ "id": 1, "n": 46, "k": "rest" }, { "id": "a", "n": 21, "k": "rest", "fora": true }]);
        let (dd, pp) = le(d.clone(), p.clone()).unwrap();
        assert_eq!((json!(dd), json!(pp)), (d, p));
    }

    #[test]
    fn recusa_dente_e_marca_que_nao_existem() {
        for d in [
            json!({ "19": {} }),
            json!({ "046": {} }),
            json!({ "51": {} }),
            json!({ "46": { "x": 1 } }),
            json!({ "46": { "falta": 2 } }),
            json!({ "46": { "f": { "Z": "carie" } } }),
        ] {
            assert!(le(d.clone(), json!([])).is_err(), "{d}");
        }
        let dois = json!([{ "id": 1, "n": 46, "k": "rest" }, { "id": 2, "n": 46, "k": "coroa" }]);
        assert!(le(json!({}), dois).is_err());
        assert!(le(json!({}), json!([{ "id": 1, "n": 46, "k": "milagre" }])).is_err());
    }

    #[test]
    fn preco_vem_da_tabela_ou_fica_em_branco() {
        let tabela: Vec<Preco> = [
            ("restauracao", 24_000),
            ("Tratamento de canal", 98_000),
            ("Coroa", 165_000),
            ("Clareamento", 50_000),
        ]
        .into_iter()
        .enumerate()
        .map(|(n, (nome, preco))| Preco { id: Uuid::from_u128(n as u128), nome: nome.into(), preco })
        .collect();
        let (d, p) = le(
            json!({ "46": { "f": { "O": "carie", "D": "carie", "M": "rest" } } }),
            json!([{ "id": 1, "n": 46, "k": "rest" }, { "id": 2, "n": 14, "k": "canal" }, { "id": 3, "n": 36, "k": "impl" },
                { "id": 4, "n": 11, "k": "espera" }, { "id": 5, "n": 12, "k": "coroa", "fora": true },
                { "id": 6, "n": 13, "k": "coroa", "procedimento_id": Uuid::from_u128(3) }]),
        )
        .unwrap();
        let l = itens(&d, &p, &tabela);
        let visto: Vec<_> = l.iter().map(|i| (i.descricao.as_str(), i.preco, i.sem_preco)).collect();
        assert_eq!(
            visto,
            [
                ("restauracao, dente 46", 24_000, false),
                ("Canal e coroa, dente 14", 263_000, false),
                ("Implante e coroa, dente 36", 0, true),
                ("Clareamento, dente 13", 50_000, false),
            ]
        );
        assert_eq!(
            l[0].detalhe,
            json!({ "dente": 46, "faces": ["O", "D"], "tratamento": "rest", "visita": 1 })
        );
    }
}
