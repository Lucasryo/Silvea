//! Avaliação: uma ficha preenchida num dia, com as contas guardadas junto. Só quem fez muda, e enquanto o
//! atendimento está aberto. Depois, faz outra: as duas ficam na linha do tempo.

use std::collections::BTreeMap;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, areas,
    banco::Tx,
    bicho::{self, Antes, Medido},
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use time::{Date, OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::{
    comum::{
        Versao, anota, cursor, em_pagina, fixo, ja_foi, le_cursor, leu, outra_area, so_a_dela, texto, veio,
    },
    contas::{self, Feitas},
    fichas::{self, Ficha, Tipo, Valores},
};

pub const MODULO: &str = "modelos_especialidade";
const OUTRA: &str = "Faça outra avaliação.";
/// Até onde um gráfico ainda se lê.
const PONTOS: usize = 60;

#[derive(Deserialize)]
pub struct DaArea {
    area: Option<String>,
}

pub async fn fichas(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<DaArea>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let area = so_a_dela(&mut tx, &s).await?;
    tx.commit().await?;
    let mut itens = fichas::da_area(area);
    itens.retain(|f| q.area.as_deref().is_none_or(|a| f.areas.contains(&a)));
    let itens: Vec<Value> = itens
        .into_iter()
        .map(|f| {
            let mut v = json!(f);
            v["enfermagem"] = f.da_enfermagem().into();
            v
        })
        .collect();
    Ok(Json(json!({ "itens": itens })))
}

/// Quem atende preenche todas. Quem é da enfermagem, sinais, peso e triagem, sem abrir o resto do prontuário.
fn preenche(s: &Sessao, f: &Ficha) -> Resposta<()> {
    if f.da_enfermagem() && s.permissoes.tem(Permissao::ChecarInfusao) {
        return Ok(());
    }
    s.exige(Permissao::EditarProntuario)
}

/// A ficha de uma profissão não se lê nem se preenche por outra.
async fn da_minha_area(tx: &mut Tx, s: &Sessao, f: &Ficha) -> Resposta<()> {
    // Medida de animal só onde se atende animal, também quando a clínica tem uma área só.
    let de_animal = |a: &areas::AreaDaSaude| a.palavras.responsavel.is_some();
    if f.id == "sinais_animal" && !areas::da_clinica(&areas::da_casa(tx).await?).into_iter().any(de_animal) {
        return Err(outra_area());
    }
    match so_a_dela(tx, s).await? {
        Some(a) if !f.areas.contains(&a) => Err(outra_area()),
        _ => Ok(()),
    }
}

/// A avaliação `v` como a tela lê. `$1` é quem pede: só o dono recebe `pode_mudar`.
macro_rules! avaliacao {
    () => {
        "jsonb_build_object('id', v.id, 'paciente_id', v.paciente_id, 'ficha', v.ficha, 'quando', v.quando, \
             'por', (select u.nome from usuarios u where u.clinica_id = v.clinica_id and u.id = v.feita_por), \
             'valores', v.valores, 'contas', v.contas, 'faltou', v.faltou, 'nota', v.nota, 'atendimento_id', v.atendimento_id, \
             'pode_mudar', v.feita_por = $1 and case when v.atendimento_id is null then v.criada_em > now() - interval '24 hours' \
                 else exists (select from atendimentos a where a.clinica_id = v.clinica_id and a.id = v.atendimento_id and a.situacao = 'aberto') end, \
             'versao', v.versao)"
    };
}

fn com_avisos(mut v: Value) -> Value {
    let ficha = v["ficha"].as_str().unwrap_or_default();
    let avisos = v["valores"].as_object().map(|x| fichas::avisos(ficha, x)).unwrap_or_default();
    v["avisos"] = json!(avisos);
    v
}

#[derive(Deserialize)]
pub struct Procura {
    ficha: Option<String>,
    cursor: Option<String>,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(q): Busca<Procura>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let ate = le_cursor(q.cursor.as_deref())?;
    let mut tx = app.tx(&s).await?;
    leu(&mut tx, &s, paciente).await?;
    let da_area: Option<Vec<&str>> =
        so_a_dela(&mut tx, &s).await?.map(|a| fichas::da_area(Some(a)).iter().map(|f| f.id).collect());
    // Duas profissões usam a mesma escala, e cada uma lê a que ela aplicou.
    let outra = areas::de_outra(&mut tx, &s).await?;
    // O que foi escrito no prontuário errado sai da linha, como o atendimento.
    let itens: Vec<(Value, OffsetDateTime, Uuid)> = sqlx::query_as(concat!(
        "select ",
        avaliacao!(),
        ", v.quando, v.id from avaliacoes v where v.paciente_id = $2 and ($3::text is null or v.ficha = $3) \
             and ($6::text[] is null or v.ficha = any($6)) and (v.feita_por = any($7)) is not true \
             and (v.quando, v.id) < ($4, $5) \
             and not exists (select from atendimentos a where a.clinica_id = v.clinica_id and a.id = v.atendimento_id and a.enganado_em is not null) \
         order by v.quando desc, v.id desc limit 31"
    ))
    .bind(s.usuario)
    .bind(paciente)
    .bind(&q.ficha)
    .bind(ate.0)
    .bind(ate.1)
    .bind(da_area)
    .bind(outra.usuarios)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens = itens.into_iter().map(|(v, q, id)| (com_avisos(v), (q, id))).collect();
    Ok(Json(em_pagina(itens, |(q, id)| cursor(*q, *id))))
}

/// Idade e sexo do cadastro, no dia da avaliação. Sem o paciente nesta clínica, nada.
async fn do_cadastro(
    tx: &mut Tx,
    s: &Sessao,
    paciente: Uuid,
    quando: OffsetDateTime,
    f: &Ficha,
) -> Resposta<contas::Quem> {
    let (nasceu, sexo, dia): (Option<Date>, Option<String>, Date) = sqlx::query_as(
        "select p.nascimento, f.sexo, ($2 at time zone $3)::date \
         from pacientes p left join pacientes_ficha f on f.clinica_id = p.clinica_id and f.paciente_id = p.id where p.id = $1",
    )
    .bind(paciente)
    .bind(quando)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let idade = nasceu.filter(|n| *n <= dia).map(|n| ::papel::idade(n, dia));
    let mut quem = contas::Quem::novo(idade, sexo.as_deref());
    // A altura do adulto quase não muda: a de até cinco anos serve, como nos cálculos. A da criança se mede de novo.
    if idade.is_some_and(|i| i >= 18) && f.campo("altura").is_some() {
        quem.altura = sqlx::query_scalar(
            "select (v.valores ->> 'altura')::float8 from avaliacoes v \
             where v.paciente_id = $1 and v.ficha = $2 and v.quando <= $3 and v.quando > $3 - interval '1825 days' \
               and jsonb_typeof(v.valores -> 'altura') = 'number' \
               and not exists (select from atendimentos a where a.clinica_id = v.clinica_id and a.id = v.atendimento_id and a.enganado_em is not null) \
             order by v.quando desc, v.id desc limit 1",
        )
        .bind(paciente)
        .bind(f.id)
        .bind(quando)
        .fetch_optional(&mut **tx)
        .await?;
    }
    Ok(quem)
}

#[derive(Deserialize)]
pub struct Rascunho {
    paciente_id: Uuid,
    #[serde(default)]
    valores: Valores,
}

/// A conta ao vivo, enquanto a pessoa preenche. Não grava.
pub async fn conta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(ficha): Caminho<String>,
    Corpo(e): Corpo<Rascunho>,
) -> Resposta<Json<Value>> {
    s.exige_cuidado()?;
    app.exige_modulo(&s, MODULO).await?;
    let f = fichas::acha(&ficha)?;
    preenche(&s, f)?;
    let mut tx = app.tx(&s).await?;
    da_minha_area(&mut tx, &s, f).await?;
    let quem = do_cadastro(&mut tx, &s, e.paciente_id, OffsetDateTime::now_utc(), f).await?;
    tx.commit().await?;
    let (valores, fora) = fichas::aproveita(f, &e.valores);
    let Feitas { contas, faltou } = contas::faz(f, &valores, quem);
    Ok(Json(
        json!({ "contas": contas, "faltou": faltou, "fora": fora, "avisos": fichas::avisos(f.id, &valores) }),
    ))
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    ficha: String,
    #[serde(default, with = "rfc3339::option")]
    quando: Option<OffsetDateTime>,
    valores: Valores,
    nota: Option<String>,
    atendimento_id: Option<Uuid>,
    /// A pessoa olhou de novo o número que a Silvea estranhou.
    #[serde(default)]
    conferido: bool,
}

/// Peso e sinais do bicho contra a espécie e o último peso dele. Só olha o que mudou nesta escrita.
async fn confere_bicho(
    tx: &mut Tx,
    f: &Ficha,
    paciente: Uuid,
    novo: &Valores,
    antes: Option<(Uuid, &Valores)>,
    conferido: bool,
) -> Resposta<()> {
    if f.id != "sinais_animal" {
        return Ok(());
    }
    let v = |id: &str| {
        novo.get(id).filter(|v| antes.is_none_or(|(_, a)| a.get(id) != Some(*v))).and_then(Value::as_f64)
    };
    let m = Medido { peso: v("peso"), fc: v("fc"), fr: v("fr"), temp: v("temperatura") };
    let especie: Option<String> = sqlx::query_scalar("select especie from animais where paciente_id = $1")
        .bind(paciente)
        .fetch_optional(&mut **tx)
        .await?;
    let ultimo = bicho_antes(tx, paciente, antes.map(|a| a.0)).await?;
    bicho::confere(especie.as_deref(), &m, ultimo, conferido)
}

async fn bicho_antes(tx: &mut Tx, paciente: Uuid, menos: Option<Uuid>) -> Resposta<Option<Antes>> {
    let l: Option<(f64, Date, bool)> = sqlx::query_as(
        "select (v.valores ->> 'peso')::float8, (v.quando at time zone c.fuso)::date, \
             coalesce(p.nascimento > (now() - interval '18 months')::date, false) \
         from avaliacoes v join pacientes p on p.clinica_id = v.clinica_id and p.id = v.paciente_id \
             join clinicas c on c.id = v.clinica_id \
         where v.paciente_id = $1 and v.ficha = 'sinais_animal' and v.id is distinct from $2 \
             and jsonb_typeof(v.valores -> 'peso') = 'number' \
             and not exists (select from atendimentos a where a.clinica_id = v.clinica_id and a.id = v.atendimento_id and a.enganado_em is not null) \
         order by v.quando desc, v.id desc limit 1",
    )
    .bind(paciente)
    .bind(menos)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(l.map(|(kg, em, cresce)| Antes { kg, em, cresce }))
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige_cuidado()?;
    app.exige_modulo(&s, MODULO).await?;
    let f = fichas::acha(&e.ficha)?;
    preenche(&s, f)?;
    let valores = fichas::confere(f, &e.valores)?;
    let nota = texto(e.nota, 4000, "A nota")?;
    let quando = ja_foi(e.quando.unwrap_or_else(OffsetDateTime::now_utc))?;
    let id = e.id.unwrap_or_else(novo_id);

    let mut tx = app.tx(&s).await?;
    da_minha_area(&mut tx, &s, f).await?;
    let quem = do_cadastro(&mut tx, &s, paciente, quando, f).await?;
    let Feitas { contas, faltou } = contas::faz(f, &valores, quem);
    // O mesmo envio de novo não se compara com ele mesmo.
    let repetiu: bool = sqlx::query_scalar("select exists (select from avaliacoes where id = $1)")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if !repetiu {
        confere_bicho(&mut tx, f, paciente, &valores, None, e.conferido).await?;
    }
    let nova: Option<Value> = sqlx::query_scalar(concat!(
        "with v as (insert into avaliacoes (clinica_id, id, paciente_id, ficha, quando, valores, contas, faltou, nota, atendimento_id, feita_por) \
             values ($2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $1) on conflict (clinica_id, id) do nothing returning *) select ",
        avaliacao!(),
        " from v"
    ))
    .bind(s.usuario)
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(f.id)
    .bind(quando)
    .bind(Jsonb(&valores))
    .bind(Jsonb(&contas))
    .bind(Jsonb(&faltou))
    .bind(&nota)
    .bind(e.atendimento_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| fixo(e.into(), OUTRA))?;
    let Some(v) = nova else {
        // O mesmo envio, repetido por queda de rede. Um id de outra coisa não existe para esta pessoa.
        let v: Value = sqlx::query_scalar(concat!(
            "select ",
            avaliacao!(),
            " from avaliacoes v where v.id = $2 and v.paciente_id = $3 and v.feita_por = $1 and v.ficha = $4"
        ))
        .bind(s.usuario)
        .bind(id)
        .bind(paciente)
        .bind(f.id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(com_avisos(v))));
    };
    anota(&mut tx, &s, "fez_avaliacao", paciente, "avaliacao", id, 1).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(com_avisos(v))))
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    valores: Option<Valores>,
    #[serde(default, deserialize_with = "veio")]
    nota: Option<Option<String>>,
    #[serde(default, with = "rfc3339::option")]
    quando: Option<OffsetDateTime>,
    #[serde(default)]
    conferido: bool,
}

#[derive(sqlx::FromRow)]
struct Guardada {
    paciente_id: Uuid,
    ficha: String,
    quando: OffsetDateTime,
    valores: Jsonb<Valores>,
    nota: Option<String>,
    feita_por: Uuid,
    versao: i32,
}

/// Presa até o fim, de quem pede e na versão certa.
async fn minha(tx: &mut Tx, s: &Sessao, id: Uuid, versao: i32) -> Resposta<Guardada> {
    let g: Guardada = sqlx::query_as(
        "select paciente_id, ficha, quando, valores, nota, feita_por, versao from avaliacoes where id = $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if g.feita_por != s.usuario {
        return Err(Erro::SemAcesso);
    }
    if g.versao == versao { Ok(g) } else { Err(Erro::VersaoAntiga) }
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<Value>> {
    s.exige_cuidado()?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let g = minha(&mut tx, &s, id, e.versao).await?;
    preenche(&s, fichas::acha(&g.ficha)?)?;
    let f = fichas::acha(&g.ficha)?;
    let valores = match &e.valores {
        Some(v) => {
            let v = fichas::confere(f, v)?;
            confere_bicho(&mut tx, f, g.paciente_id, &v, Some((id, &g.valores.0)), e.conferido).await?;
            v
        }
        None => g.valores.0,
    };
    let nota = e.nota.map_or(Ok(g.nota), |n| texto(n, 4000, "A nota"))?;
    let quando = e.quando.map_or(Ok(g.quando), ja_foi)?;
    let quem = do_cadastro(&mut tx, &s, g.paciente_id, quando, f).await?;
    let Feitas { contas, faltou } = contas::faz(f, &valores, quem);
    let v: Value = sqlx::query_scalar(concat!(
        "with v as (update avaliacoes set valores = $3, contas = $4, faltou = $5, nota = $6, quando = $7, versao = versao + 1 \
             where id = $2 returning *) select ",
        avaliacao!(),
        " from v"
    ))
    .bind(s.usuario)
    .bind(id)
    .bind(Jsonb(&valores))
    .bind(Jsonb(&contas))
    .bind(Jsonb(&faltou))
    .bind(&nota)
    .bind(quando)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| fixo(e.into(), OUTRA))?;
    anota(&mut tx, &s, "mudou_avaliacao", g.paciente_id, "avaliacao", id, g.versao + 1).await?;
    tx.commit().await?;
    Ok(Json(com_avisos(v)))
}

pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Versao>,
) -> Resposta<StatusCode> {
    s.exige_cuidado()?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let g = minha(&mut tx, &s, id, e.versao).await?;
    preenche(&s, fichas::acha(&g.ficha)?)?;
    sqlx::query("delete from avaliacoes where id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|e| fixo(e.into(), OUTRA))?;
    anota(&mut tx, &s, "apagou_avaliacao", g.paciente_id, "avaliacao", id, g.versao).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct DaFicha {
    ficha: String,
}

pub async fn linhas(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(q): Busca<DaFicha>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let f = fichas::acha(&q.ficha)?;
    let mut tx = app.tx(&s).await?;
    da_minha_area(&mut tx, &s, f).await?;
    leu(&mut tx, &s, paciente).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    // 300 de uma vez: numa ficha com grupo, cada linha tem os próprios 60 pontos.
    let mut itens: Vec<(Value, Jsonb<Valores>, Jsonb<Valores>)> = sqlx::query_as(
        "select to_jsonb(v.quando), v.valores, v.contas from avaliacoes v where v.paciente_id = $1 and v.ficha = $2 and (v.feita_por = any($3)) is not true \
             and not exists (select from atendimentos a where a.clinica_id = v.clinica_id and a.id = v.atendimento_id and a.enganado_em is not null) \
         order by v.quando desc, v.id desc limit 300",
    )
    .bind(paciente)
    .bind(f.id)
    .bind(outra.usuarios)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    itens.reverse();
    let itens: Vec<_> = itens.into_iter().map(|(q, v, c)| (q, v.0, c.0)).collect();
    Ok(Json(json!({ "linhas": em_linhas(f, &itens) })))
}

/// Uma linha por medida, com direito e esquerdo separados, e uma por articulação quando a ficha tem grupo.
fn em_linhas(f: &Ficha, itens: &[(Value, Valores, Valores)]) -> Vec<Value> {
    let mut sai = vec![];
    for id in f.linhas {
        let campo = f.campo(id);
        let conta = f.contas.iter().find(|c| c.id == *id);
        let nome = campo.map(|c| c.curto).or(conta.map(|c| c.nome)).unwrap_or_default();
        let unidade = campo.and_then(|c| c.unidade).or(conta.and_then(|c| c.unidade));
        let de_lado = campo.is_some_and(|c| c.tipo == Tipo::Lado);
        let mut linhas: BTreeMap<(Vec<&str>, &str), Vec<Value>> = BTreeMap::new();
        for (em, valores, contas) in itens {
            let v = if campo.is_some() { valores.get(*id) } else { contas.get(*id) };
            let Some(v) = v else { continue };
            let grupo: Vec<&str> = if de_lado {
                f.grupo
                    .iter()
                    .filter_map(|g| Some((f.campo(g)?, valores.get(*g)?)))
                    .filter_map(em_palavra)
                    .collect()
            } else {
                vec![]
            };
            let lados = if de_lado { &["d", "e"][..] } else { &[""][..] };
            for lado in lados {
                let um = if lado.is_empty() { Some(v) } else { v.get(*lado) };
                if let Some(um) = um.filter(|u| u.is_number()) {
                    linhas.entry((grupo.clone(), *lado)).or_default().push(json!({ "em": em, "v": um }));
                }
            }
        }
        for ((grupo, lado), mut pontos) in linhas {
            pontos.drain(..pontos.len().saturating_sub(PONTOS));
            let mut partes = vec![nome.to_owned()];
            partes.extend(grupo.iter().map(|g| g.to_lowercase()));
            let mut chave = vec![(*id).to_owned()];
            chave.extend(grupo.iter().map(|g| (*g).to_owned()));
            match lado {
                "d" => partes.push("direito".into()),
                "e" => partes.push("esquerdo".into()),
                _ => {}
            }
            if !lado.is_empty() {
                chave.push(lado.to_owned());
            }
            sai.push(json!({ "id": chave.join("."), "nome": partes.join(", "), "unidade": unidade, "pontos": pontos }));
        }
    }
    sai
}

/// A opção escolhida, como a tela escreve.
fn em_palavra((c, v): (&'static fichas::Campo, &Value)) -> Option<&'static str> {
    c.opcoes.iter().find(|o| matches!(o.v, fichas::V::T(t) if v.as_str() == Some(t))).map(|o| o.t)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    fn item(dia: u8, v: Value, c: Value) -> (Value, Valores, Valores) {
        let o = |v: Value| v.as_object().cloned().unwrap_or_default();
        (json!(format!("2026-12-{dia:02}")), o(v), o(c))
    }

    #[test]
    fn cada_articulacao_e_cada_lado_tem_a_sua_linha() {
        let f = fichas::acha("dor_e_movimento").unwrap();
        let j = |d: i32| json!({ "articulacao": "joelho", "movimento": "flexao", "graus": { "d": d, "e": 130 }, "dor": 7 });
        let l = em_linhas(
            f,
            &[
                item(1, j(90), json!({})),
                item(
                    8,
                    json!({ "articulacao": "ombro", "movimento": "abducao", "graus": { "d": 120 }, "dor": 5 }),
                    json!({}),
                ),
                item(15, j(110), json!({})),
            ],
        );
        let nomes: Vec<&str> = l.iter().map(|x| x["nome"].as_str().unwrap()).collect();
        assert_eq!(
            nomes,
            [
                "Dor",
                "Amplitude, joelho, flexão, direito",
                "Amplitude, joelho, flexão, esquerdo",
                "Amplitude, ombro, abdução, direito"
            ]
        );
        assert_eq!(l[0]["pontos"].as_array().unwrap().len(), 3);
        assert_eq!(
            l[1]["pontos"],
            json!([{ "em": "2026-12-01", "v": 90 }, { "em": "2026-12-15", "v": 110 }])
        );
        assert_eq!(l[1]["unidade"], "graus");
    }

    #[test]
    fn conta_vira_linha_e_o_grafico_para_em_60() {
        let f = fichas::acha("gad7").unwrap();
        let itens: Vec<_> = (0..70).map(|n| item(1, json!({ "p1": 1 }), json!({ "soma": n }))).collect();
        let l = em_linhas(f, &itens);
        let p = l[0]["pontos"].as_array().unwrap();
        assert_eq!((p.len(), &p[0]["v"], &p[59]["v"]), (60, &json!(10), &json!(69)));
    }
}
