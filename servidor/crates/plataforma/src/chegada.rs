//! Quem ainda está chegando: em que etapa, há quantos dias, com quem e o que falta. O que já foi feito vem do uso da
//! própria clínica, em sim ou não. Ninguém daqui abre o que ela cadastrou.

use axum::{Json, extract::State};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::historia,
    pecas::veio,
    quem::{Atende, Quem},
};

/// As cinco paradas do contrato, com o nome que a tela mostra.
const ETAPAS: [(&str, &str); 5] = [
    ("dados", "Dados da clínica"),
    ("modulos", "Módulos escolhidos"),
    ("migracao", "Dados do sistema antigo"),
    ("equipe", "Equipe dentro"),
    ("primeiro_dia", "Primeiro dia acompanhado"),
];
/// Antes disto a etapa está só andando.
const PARADA_DIAS: i64 = 5;

fn etapa(passo: i16) -> &'static str {
    usize::try_from(passo - 1).ok().and_then(|i| ETAPAS.get(i)).map_or("dados", |e| e.0)
}

#[derive(FromRow)]
struct Uma {
    id: Uuid,
    nome: String,
    passo: i16,
    passo_desde: OffsetDateTime,
    dias: i64,
    quem_id: Option<Uuid>,
    quem_nome: Option<String>,
    versao: i32,
    area: bool,
}
#[derive(FromRow, Default, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)]
struct Feito {
    clinica_id: Uuid,
    equipe: bool,
    pacientes: bool,
    agenda: bool,
    atendeu: bool,
    recebeu: bool,
}

/// O primeiro que falta, na ordem em que uma clínica chega.
fn trava(area: bool, f: Feito, dias: i64) -> Option<String> {
    let falta = [
        (area, "a área da clínica"),
        (f.equipe, "o primeiro profissional"),
        (f.pacientes, "o primeiro paciente"),
        (f.agenda, "o primeiro horário na agenda"),
        (f.atendeu, "o primeiro atendimento encerrado"),
        (f.recebeu, "o primeiro recebimento"),
    ]
    .into_iter()
    .find(|(ok, _)| !ok)?
    .1;
    (dias >= PARADA_DIAS).then(|| format!("Há {dias} dias na mesma etapa. Falta {falta}."))
}

async fn itens(tx: &mut Tx, so: Option<Uuid>) -> Resposta<Vec<Value>> {
    let l: Vec<Uma> = sqlx::query_as(
        "select c.id, c.nome, k.passo, k.passo_desde, greatest(0, floor(extract(epoch from now() - k.passo_desde) / 86400))::bigint as dias, \
           u.id as quem_id, u.nome as quem_nome, k.versao, k.area is not null as area \
         from contratos k join clinicas c on c.id = k.clinica_id left join plataforma_usuarios u on u.id = k.cuida_id \
         where k.situacao = 'implantacao' and ($1::uuid is null or c.id = $1) order by k.passo_desde, c.id limit 300",
    )
    .bind(so)
    .fetch_all(&mut **tx)
    .await?;
    let ids: Vec<Uuid> = l.iter().map(|c| c.id).collect();
    let feitos: Vec<Feito> =
        sqlx::query_as("select * from chegada_das_clinicas($1)").bind(&ids).fetch_all(&mut **tx).await?;
    Ok(l.iter()
        .map(|c| {
            let f = feitos.iter().find(|f| f.clinica_id == c.id).copied().unwrap_or_default();
            json!({
                "clinica": { "id": c.id, "nome": c.nome }, "etapa": etapa(c.passo),
                "desde": c.passo_desde.format(&Rfc3339).ok(), "dias": c.dias,
                "quem": c.quem_id.map(|id| json!({ "id": id, "nome": c.quem_nome })),
                "feito": {
                    "area": c.area, "equipe": f.equipe, "pacientes": f.pacientes, "agenda": f.agenda,
                    "primeiro_atendimento": f.atendeu, "primeiro_recebimento": f.recebeu,
                },
                "trava": trava(c.area, f, c.dias), "versao": c.versao,
            })
        })
        .collect())
}

pub async fn implantacao(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let itens = itens(&mut tx, None).await?;
    tx.commit().await?;
    let etapas: Vec<Value> = ETAPAS.iter().map(|(id, nome)| json!({ "id": id, "nome": nome })).collect();
    Ok(Json(json!({ "etapas": etapas, "itens": itens })))
}

#[derive(Deserialize)]
pub struct Mudar {
    versao: i32,
    etapa: Option<String>,
    /// Quem da Silvea acompanha a chegada. Nulo tira.
    #[serde(default, deserialize_with = "veio")]
    quem: Option<Option<Uuid>>,
}
/// Quando a clínica está pronta, quem muda a situação para ativa é a tela da clínica.
pub async fn muda(
    State(casa): State<Casa>,
    Atende(q): Atende,
    Caminho(clinica): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    let passo = match m.etapa.as_deref() {
        None => None,
        Some(e) => Some(
            (1i16..)
                .zip(ETAPAS)
                .find(|(_, x)| x.0 == e)
                .map(|x| x.0)
                .ok_or_else(|| Erro::invalido("etapa_desconhecida", "Escolha uma etapa da lista."))?,
        ),
    };
    let mut tx = casa.tx().await?;
    let antes = itens(&mut tx, Some(clinica)).await?.pop().ok_or(Erro::NaoEncontrado)?;
    let mudou = sqlx::query(
        "update contratos set passo = coalesce($3, passo), cuida_id = case when $4 then $5 else cuida_id end, versao = versao + 1 \
         where clinica_id = $1 and versao = $2 and situacao = 'implantacao'",
    )
    .bind(clinica)
    .bind(m.versao)
    .bind(passo)
    .bind(m.quem.is_some())
    .bind(m.quem.flatten())
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        let e = Erro::from(e);
        if e.regra() == Some("contratos_cuida_id_fkey") { Erro::NaoEncontrado } else { e }
    })?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let v = itens(&mut tx, Some(clinica)).await?.pop().ok_or(Erro::NaoEncontrado)?;
    let foto = |v: &Value| json!({ "etapa": v["etapa"], "quem": v["quem"]["nome"] });
    historia(&mut tx, &q, "mudou_chegada", clinica, json!({ "de": foto(&antes), "para": foto(&v) })).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn trava_diz_o_primeiro_que_falta() {
        let f = Feito { equipe: true, pacientes: true, recebeu: true, ..Feito::default() };
        assert_eq!(trava(true, f, 4), None, "quatro dias é o normal");
        assert_eq!(
            trava(true, f, 9).unwrap(),
            "Há 9 dias na mesma etapa. Falta o primeiro horário na agenda."
        );
        assert!(trava(false, f, 9).unwrap().contains("a área"));
        let tudo = Feito { agenda: true, atendeu: true, ..f };
        assert_eq!(trava(true, tudo, 90), None);
        assert_eq!((etapa(1), etapa(5), etapa(9)), ("dados", "primeiro_dia", "dados"));
    }
}
