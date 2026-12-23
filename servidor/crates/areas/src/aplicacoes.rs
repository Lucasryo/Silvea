//! Mapa de aplicação: onde, quanto e de que lote. A soma é conta; o limite é o que a pessoa escreveu para ela
//! mesma. A Silvea avisa quando passa e não diz quanto aplicar.

use std::collections::BTreeSet;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use time::{Date, OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::{
    comum::{Pagina, anota, cursor, dia, em_pagina, fixo, ja_foi, le_cursor, leu, nome, texto},
    fichas::{arredonda, escrito},
};

const MODULO: &str = "mapa_aplicacao";
const OUTRA: &str = "Registre outra aplicação.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Desenho {
    Rosto,
    Corpo,
}
impl Desenho {
    fn t(self) -> &'static str {
        match self {
            Self::Rosto => "rosto",
            Self::Corpo => "corpo",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Unidade {
    U,
    #[serde(rename = "ml")]
    Ml,
}
impl Unidade {
    fn t(self) -> &'static str {
        match self {
            Self::U => "U",
            Self::Ml => "ml",
        }
    }
}

/// Um ponto, só com o que a tela conhece. Campo a mais é erro da tela, não vira dado perdido.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ponto {
    id: String,
    x: f64,
    y: f64,
    produto: String,
    #[serde(default)]
    lote: Option<String>,
    #[serde(default, with = "dia::option")]
    validade: Option<Date>,
    quantidade: f64,
    unidade: Unidade,
    #[serde(default)]
    plano: Option<String>,
    #[serde(default)]
    nota: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Limite {
    produto: String,
    maximo: f64,
    /// Sem dizer, vale para as duas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unidade: Option<Unidade>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct Soma {
    produto: String,
    unidade: Unidade,
    total: f64,
}

fn recusa<T>(m: &str) -> Resposta<T> {
    Err(Erro::invalido("mapa_invalido", m))
}

fn quantidade(v: f64) -> Resposta<f64> {
    let v = arredonda(v, 3);
    if v > 0.0 && v <= 10_000.0 { Ok(v) } else { recusa("Uma das quantidades não vale. Confira.") }
}

fn confere_pontos(pontos: Vec<Ponto>, no_dia: Date) -> Resposta<Vec<Ponto>> {
    if pontos.is_empty() || pontos.len() > 200 {
        return recusa("Marque de 1 a 200 pontos.");
    }
    let mut vistos = BTreeSet::new();
    pontos
        .into_iter()
        .map(|p| {
            let certo = Ponto {
                produto: nome(&p.produto, 120, "O nome do produto")?,
                lote: texto(p.lote, 40, "O lote")?,
                plano: texto(p.plano, 60, "O plano")?,
                nota: texto(p.nota, 300, "A nota do ponto")?,
                quantidade: quantidade(p.quantidade)?,
                x: arredonda(p.x, 4),
                y: arredonda(p.y, 4),
                ..p
            };
            if certo.id.is_empty()
                || certo.id.len() > 40
                || certo.id.contains('\0')
                || !vistos.insert(certo.id.clone())
            {
                return recusa("Um dos pontos veio repetido. Recarregue a tela.");
            }
            if ![certo.x, certo.y].iter().all(|v| (0.0..=1.0).contains(v)) {
                return recusa("Um dos pontos ficou fora do desenho.");
            }
            if let Some(v) = certo.validade.filter(|v| *v < no_dia) {
                let qual = certo.lote.as_deref().map(|l| format!("O lote {l}")).unwrap_or("O lote".into());
                return Err(Erro::invalido(
                    "lote_vencido",
                    format!(
                        "{qual} de {} venceu em {}. Use outro.",
                        certo.produto,
                        ::papel::escrita::em_data(v)
                    ),
                ));
            }
            Ok(certo)
        })
        .collect()
}

fn confere_limites(limites: Vec<Limite>) -> Resposta<Vec<Limite>> {
    if limites.len() > 40 {
        return recusa("São até 40 limites.");
    }
    limites
        .into_iter()
        .map(|l| {
            Ok(Limite {
                produto: nome(&l.produto, 120, "O nome do produto")?,
                maximo: quantidade(l.maximo)?,
                ..l
            })
        })
        .collect()
}

fn mesmo(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Uma linha por produto e unidade, na ordem em que apareceram. Unidade diferente nunca se soma.
fn somas(pontos: &[Ponto]) -> Vec<Soma> {
    let mut sai: Vec<Soma> = vec![];
    for p in pontos {
        match sai.iter_mut().find(|s| s.unidade == p.unidade && mesmo(&s.produto, &p.produto)) {
            Some(s) => s.total = arredonda(s.total + p.quantidade, 3),
            None => {
                sai.push(Soma {
                    produto: p.produto.clone(),
                    unidade: p.unidade,
                    total: arredonda(p.quantidade, 3),
                });
            }
        }
    }
    sai
}

fn avisos(somas: &[Soma], limites: &[Limite]) -> Vec<String> {
    somas
        .iter()
        .flat_map(|s| {
            limites
                .iter()
                .filter(|l| {
                    mesmo(&l.produto, &s.produto)
                        && l.unidade.is_none_or(|u| u == s.unidade)
                        && s.total > l.maximo
                })
                .map(|l| {
                    let u = s.unidade.t();
                    format!(
                        "{}: a soma deu {} {u}, e o limite que você escreveu é {} {u}.",
                        s.produto,
                        escrito(s.total),
                        escrito(l.maximo)
                    )
                })
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct Guardada {
    id: Uuid,
    paciente_id: Uuid,
    quando: OffsetDateTime,
    por: Option<String>,
    desenho: String,
    pontos: Jsonb<Vec<Ponto>>,
    limites: Jsonb<Vec<Limite>>,
    atendimento_id: Option<Uuid>,
    feita_por: Uuid,
    pode_mudar: bool,
    versao: i32,
}

macro_rules! colunas {
    () => {
        "v.id, v.paciente_id, v.quando, v.desenho, v.pontos, v.limites, v.atendimento_id, v.feita_por, v.versao, \
         (select u.nome from usuarios u where u.clinica_id = v.clinica_id and u.id = v.feita_por) as por, \
         v.feita_por = $1 and case when v.atendimento_id is null then v.criada_em > now() - interval '24 hours' \
             else exists (select from atendimentos a where a.clinica_id = v.clinica_id and a.id = v.atendimento_id and a.situacao = 'aberto') end \
             as pode_mudar"
    };
}

impl Guardada {
    fn json(&self) -> Resposta<Value> {
        let somas = somas(&self.pontos);
        let quando = self
            .quando
            .format(&time::format_description::well_known::Rfc3339)
            .map_err(|e| Erro::Interno(format!("hora: {e}")))?;
        Ok(
            json!({ "id": self.id, "paciente_id": self.paciente_id, "quando": quando, "por": self.por, "desenho": self.desenho,
            "pontos": self.pontos.0, "limites": self.limites.0, "avisos": avisos(&somas, &self.limites), "somas": somas,
            "atendimento_id": self.atendimento_id, "pode_mudar": self.pode_mudar, "versao": self.versao }),
        )
    }
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(p): Busca<Pagina>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let ate = le_cursor(p.cursor.as_deref())?;
    let mut tx = app.tx(&s).await?;
    leu(&mut tx, &s, paciente).await?;
    let itens: Vec<Guardada> = sqlx::query_as(concat!(
        "select ",
        colunas!(),
        " from aplicacoes v where v.paciente_id = $2 and (v.quando, v.id) < ($3, $4) \
             and not exists (select from atendimentos a where a.clinica_id = v.clinica_id and a.id = v.atendimento_id and a.enganado_em is not null) \
         order by v.quando desc, v.id desc limit 31"
    ))
    .bind(s.usuario)
    .bind(paciente)
    .bind(ate.0)
    .bind(ate.1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens = itens.iter().map(|g| Ok((g.json()?, (g.quando, g.id)))).collect::<Resposta<Vec<_>>>()?;
    Ok(Json(em_pagina(itens, |(q, id)| cursor(*q, *id))))
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    #[serde(default, with = "rfc3339::option")]
    quando: Option<OffsetDateTime>,
    desenho: Desenho,
    pontos: Vec<Ponto>,
    #[serde(default)]
    limites: Vec<Limite>,
    atendimento_id: Option<Uuid>,
}

/// O dia na hora da clínica: o lote que vence hoje ainda vale até a noite.
async fn dia_de(tx: &mut Tx, s: &Sessao, quando: OffsetDateTime) -> Resposta<Date> {
    Ok(sqlx::query_scalar("select ($1 at time zone $2)::date")
        .bind(quando)
        .bind(&s.clinica.fuso)
        .fetch_one(&mut **tx)
        .await?)
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let quando = ja_foi(e.quando.unwrap_or_else(OffsetDateTime::now_utc))?;
    let limites = confere_limites(e.limites)?;
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let pontos = confere_pontos(e.pontos, dia_de(&mut tx, &s, quando).await?)?;
    let nova: Option<Guardada> = sqlx::query_as(concat!(
        "with v as (insert into aplicacoes (clinica_id, id, paciente_id, quando, desenho, pontos, limites, atendimento_id, feita_por) \
             select $2, $3, p.id, $5, $6, $7, $8, $9, $1 from pacientes p where p.id = $4 on conflict (clinica_id, id) do nothing returning *) select ",
        colunas!(),
        " from v"
    ))
    .bind(s.usuario)
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(quando)
    .bind(e.desenho.t())
    .bind(Jsonb(&pontos))
    .bind(Jsonb(&limites))
    .bind(e.atendimento_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| fixo(e.into(), OUTRA))?;
    let Some(g) = nova else {
        let g = uma(&mut tx, &s, id).await?;
        if g.paciente_id != paciente || g.feita_por != s.usuario {
            return Err(Erro::NaoEncontrado);
        }
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(g.json()?)));
    };
    anota(&mut tx, &s, "marcou_aplicacao", paciente, "aplicacao", id, 1).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(g.json()?)))
}

async fn uma(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Guardada> {
    sqlx::query_as(concat!("select ", colunas!(), " from aplicacoes v where v.id = $2"))
        .bind(s.usuario)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    #[serde(default, with = "rfc3339::option")]
    quando: Option<OffsetDateTime>,
    desenho: Desenho,
    pontos: Vec<Ponto>,
    #[serde(default)]
    limites: Vec<Limite>,
}

pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let limites = confere_limites(e.limites)?;
    let mut tx = app.tx(&s).await?;
    let g = uma(&mut tx, &s, id).await?;
    if g.feita_por != s.usuario {
        return Err(Erro::SemAcesso);
    }
    let quando = e.quando.map_or(Ok(g.quando), ja_foi)?;
    let pontos = confere_pontos(e.pontos, dia_de(&mut tx, &s, quando).await?)?;
    let g: Guardada = sqlx::query_as(concat!(
        "with v as (update aplicacoes set quando = $4, desenho = $5, pontos = $6, limites = $7, versao = versao + 1 \
             where id = $2 and versao = $3 returning *) select ",
        colunas!(),
        " from v"
    ))
    .bind(s.usuario)
    .bind(id)
    .bind(e.versao)
    .bind(quando)
    .bind(e.desenho.t())
    .bind(Jsonb(&pontos))
    .bind(Jsonb(&limites))
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| fixo(e.into(), OUTRA))?
    .ok_or(Erro::VersaoAntiga)?;
    anota(&mut tx, &s, "mudou_aplicacao", g.paciente_id, "aplicacao", id, g.versao).await?;
    tx.commit().await?;
    Ok(Json(g.json()?))
}

/// O mapa de antes, pronto para conferir. Não grava: sem lote e sem validade, porque o frasco de hoje é outro.
pub async fn repete(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let g = uma(&mut tx, &s, id).await?;
    leu(&mut tx, &s, g.paciente_id).await?;
    tx.commit().await?;
    let pontos: Vec<Ponto> = g
        .pontos
        .0
        .into_iter()
        .map(|p| Ponto { id: novo_id().to_string(), lote: None, validade: None, ..p })
        .collect();
    let somas = somas(&pontos);
    Ok(Json(
        json!({ "de": id, "paciente_id": g.paciente_id, "desenho": g.desenho, "pontos": pontos, "limites": g.limites.0,
        "avisos": avisos(&somas, &g.limites), "somas": somas }),
    ))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;

    const HOJE: Date = date!(2026 - 12 - 21);

    fn p(id: &str, produto: &str, quantidade: f64, unidade: Unidade) -> Ponto {
        Ponto {
            id: id.into(),
            x: 0.5,
            y: 0.25,
            produto: produto.into(),
            lote: Some("A1".into()),
            validade: Some(HOJE),
            quantidade,
            unidade,
            plano: None,
            nota: None,
        }
    }

    #[test]
    fn soma_por_produto_e_unidade_sem_misturar() {
        let l = [
            p("1", "Toxina", 0.1, Unidade::Ml),
            p("2", "toxina", 0.2, Unidade::Ml),
            p("3", "Toxina", 4.0, Unidade::U),
            p("4", "Ácido", 1.0, Unidade::Ml),
            p("5", "ÁCIDO", 0.5, Unidade::Ml),
        ];
        let s = somas(&l);
        let lido: Vec<_> = s.iter().map(|s| (s.produto.as_str(), s.unidade.t(), s.total)).collect();
        assert_eq!(lido, [("Toxina", "ml", 0.3), ("Toxina", "U", 4.0), ("Ácido", "ml", 1.5)]);
        let lim = |maximo, unidade| vec![Limite { produto: "TOXINA".into(), maximo, unidade }];
        assert_eq!(
            avisos(&s, &lim(3.5, None)),
            ["Toxina: a soma deu 4 U, e o limite que você escreveu é 3,5 U."]
        );
        assert!(avisos(&s, &lim(4.0, None)).is_empty(), "igual ao limite não passou");
        assert!(avisos(&s, &lim(0.2, Some(Unidade::Ml))).len() == 1);
    }

    #[test]
    fn lote_que_vence_hoje_vale_e_o_de_ontem_nao() {
        assert!(confere_pontos(vec![p("1", "Toxina", 4.0, Unidade::U)], HOJE).is_ok());
        let e = confere_pontos(vec![p("1", "Toxina", 4.0, Unidade::U)], date!(2026 - 12 - 22)).unwrap_err();
        assert_eq!(e.to_string(), "lote_vencido: O lote A1 de Toxina venceu em 21/12/2026. Use outro.");
    }

    #[test]
    fn ponto_fora_repetido_ou_sem_quantidade_nao_entra() {
        let bom = p("1", "Toxina", 4.0, Unidade::U);
        for ruim in [
            vec![],
            vec![bom.clone(), bom.clone()],
            vec![Ponto { x: 1.2, ..bom.clone() }],
            vec![Ponto { y: f64::NAN, ..bom.clone() }],
            vec![Ponto { quantidade: 0.0, ..bom.clone() }],
            vec![Ponto { quantidade: -1.0, ..bom.clone() }],
            vec![Ponto { produto: " ".into(), ..bom }],
        ] {
            assert!(confere_pontos(ruim, HOJE).is_err());
        }
        let v = json!({ "id": "1", "x": 0, "y": 1, "produto": "Toxina", "quantidade": 2, "unidade": "ml", "cor": "azul" });
        assert!(serde_json::from_value::<Ponto>(v).is_err());
    }
}
