//! A hora da clínica. Nasce do estado de quem atende, acerta sozinha com o endereço enquanto não há nada marcado, e depois
//! disso muda só por escolha de gente, que antes vê o efeito.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, banco::Tx, erro::Corpo, eventos::publica, sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::comum::{Mudanca, registra};

/// As quatro horas do país, e os lugares de cada uma. A primeira de cada grupo é a que vale quando o endereço não diz outra.
const HORAS: &[(&str, &str, &[&str])] = &[
    ("Hora de Brasília", "A maior parte do país.", &["America/Sao_Paulo"]),
    (
        "Uma hora atrás de Brasília",
        "Amazonas, Mato Grosso, Mato Grosso do Sul, Rondônia e Roraima.",
        &[
            "America/Manaus",
            "America/Cuiaba",
            "America/Campo_Grande",
            "America/Porto_Velho",
            "America/Boa_Vista",
        ],
    ),
    (
        "Duas horas atrás de Brasília",
        "Acre e oeste do Amazonas.",
        &["America/Rio_Branco", "America/Eirunepe"],
    ),
    ("Uma hora à frente de Brasília", "Fernando de Noronha.", &["America/Noronha"]),
];

/// O que o endereço diz, ou nada quando ainda não há endereço.
async fn do_lugar(tx: &mut Tx) -> Resposta<Option<String>> {
    Ok(sqlx::query_scalar("select fuso_do_lugar(uf, ibge) from clinica_ficha where uf is not null")
        .fetch_optional(&mut **tx)
        .await?)
}

fn escolhas(vale: &str, lugar: Option<&str>) -> Vec<Value> {
    HORAS
        .iter()
        .map(|(nome, onde, zonas)| {
            let acha = |z: Option<&str>| zonas.iter().find(|x| Some(**x) == z);
            let id = acha(Some(vale)).or_else(|| acha(lugar)).unwrap_or(&zonas[0]);
            json!({ "id": id, "nome": nome, "diz": onde, "do_lugar": acha(lugar).is_some() })
        })
        .collect()
}

/// O que vale agora, o que dá para escolher e quantos horários ainda vêm.
pub async fn mostra(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let mut tx = app.tx(&s).await?;
    let lugar = do_lugar(&mut tx).await?;
    let (fuso, marcados, primeiro): (String, i64, Option<time::OffsetDateTime>) = sqlx::query_as(
        "select c.fuso, x.n, x.primeiro from clinicas c cross join lateral (select count(*) as n, min(k.inicio) as primeiro \
             from compromissos k where k.inicio > now() and k.situacao in ('marcado', 'confirmado', 'chegou')) x where c.id = $1",
    )
    .bind(s.clinica.id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "fuso": fuso,
        "escolhas": escolhas(&fuso, lugar.as_deref()),
        "marcados": marcados,
        "primeiro": primeiro.map(crate::comum::Hora),
    })))
}

#[derive(Deserialize)]
pub struct Escolha {
    fuso: String,
}

/// O que está marcado continua na mesma hora do relógio. O que já passou não se mexe.
pub async fn muda(State(app): State<App>, Quem(s): Quem, Corpo(e): Corpo<Escolha>) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    if !HORAS.iter().any(|h| h.2.contains(&e.fuso.as_str())) {
        return Err(Erro::invalido("fuso_desconhecido", "Escolha uma das horas da lista."));
    }
    let mut tx = app.tx(&s).await?;
    let era: String = sqlx::query_scalar("select fuso from clinicas where id = $1")
        .bind(s.clinica.id)
        .fetch_one(&mut *tx)
        .await?;
    let andaram = if era == e.fuso { 0 } else { troca(&mut tx, &s, &era, &e.fuso).await? };
    tx.commit().await?;
    app.esquece(s.clinica.id).await;
    Ok(Json(json!({ "fuso": e.fuso, "andaram": andaram })))
}

async fn troca(tx: &mut Tx, s: &Sessao, era: &str, fuso: &str) -> Resposta<i64> {
    let andaram: i64 = sqlx::query_scalar("select troca_fuso($1, $2)")
        .bind(s.clinica.id)
        .bind(fuso)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| {
            let e = Erro::from(e);
            if e.regra()
                .is_some_and(|r| r.starts_with("sem_choque") || r == "bloqueado" || r.starts_with("limite_"))
            {
                Erro::conflito(
                    "tem_gente_agora",
                    "Há um horário em andamento que ficaria em cima de outro. Troque quando o dia terminar.",
                )
            } else {
                e
            }
        })?;
    let nome = |z: &str| HORAS.iter().find(|h| h.2.contains(&z)).map_or("Outra hora", |h| h.0);
    let m = Mudanca {
        acao: "mudou_fuso",
        alvo: "clinica",
        id: s.clinica.id,
        detalhe: json!({ "de": nome(era), "para": nome(fuso), "quantos": andaram }),
        avisa: None,
    };
    registra(tx, s, m).await?;
    publica(tx, s.clinica.id, "cache", s.clinica.id, 1).await?;
    Ok(andaram)
}

/// O endereço mudou de estado ou de cidade. Sem nada marcado até hoje, a hora acerta sozinha; com a agenda andando, quem
/// decide é a pessoa, e volta o fuso que o endereço pede.
pub async fn acerta(tx: &mut Tx, s: &Sessao) -> Resposta<(bool, Option<String>)> {
    let Some(lugar) = do_lugar(tx).await? else { return Ok((false, None)) };
    let (era, vazia): (String, bool) = sqlx::query_as(
        "select fuso, not exists (select from compromissos) and not exists (select from atendimentos) from clinicas where id = $1",
    )
    .bind(s.clinica.id)
    .fetch_one(&mut **tx)
    .await?;
    if era == lugar {
        return Ok((false, None));
    }
    if vazia {
        troca(tx, s, &era, &lugar).await?;
        return Ok((true, None));
    }
    // O mesmo relógio com outro nome não é assunto de ninguém.
    let grupo = |z: &str| HORAS.iter().position(|h| h.2.contains(&z));
    Ok((false, (grupo(&era) != grupo(&lugar)).then_some(lugar)))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_escolha_fica_na_zona_de_agora_ou_na_do_endereco() {
        let e = escolhas("America/Sao_Paulo", Some("America/Cuiaba"));
        assert_eq!((e.len(), &e[0]["id"]), (4, &json!("America/Sao_Paulo")));
        assert_eq!((&e[1]["id"], &e[1]["do_lugar"]), (&json!("America/Cuiaba"), &json!(true)));
        assert_eq!(escolhas("America/Boa_Vista", None)[1]["id"], "America/Boa_Vista");
    }
}
