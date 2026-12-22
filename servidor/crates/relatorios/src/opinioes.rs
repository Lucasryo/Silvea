//! O que os pacientes responderam. Quem cuida da clínica lê tudo e trata; quem atende vê só a própria nota, sem
//! nome nem frase, para ninguém sair perguntando quem foi.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, auditoria,
    erro::{Busca, Caminho, Corpo},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::forma::{Dia, Hora, nps, trecho};

const PAGINA: usize = 50;

#[derive(Deserialize)]
pub struct Pedido {
    de: Dia,
    ate: Dia,
    profissional_id: Option<Uuid>,
    /// Só nota até 6 que ninguém tratou.
    #[serde(default)]
    abertas: bool,
    cursor: Option<Uuid>,
}

#[derive(Serialize, FromRow)]
struct Opiniao {
    id: Uuid,
    quando: Hora,
    nota: i16,
    texto: Option<String>,
    paciente_id: Option<Uuid>,
    paciente: Option<String>,
    telefone: Option<String>,
    profissional: String,
    tratada_em: Option<Hora>,
    tratada_por: Option<String>,
    tratamento: Option<String>,
    versao: i32,
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(b): Busca<Pedido>) -> Resposta<Json<Value>> {
    let ve_tudo = s.permissoes.tem(Permissao::VerIndicadores);
    let quem = if ve_tudo { b.profissional_id } else { Some(s.profissional.ok_or(Erro::SemAcesso)?) };
    let mut tx = app.tx(&s).await?;
    let t = trecho(&mut tx, &s.clinica.fuso, b.de, b.ate).await?;
    // `notas[1]` é quantas vezes deram 0, `notas[11]` quantas deram 10.
    let notas: Vec<i64> = sqlx::query_scalar(
        "select array(select count(o.nota) from generate_series(0, 10) n \
             left join opinioes o on o.nota = n and o.quando >= $1 and o.quando < $2 \
                 and ($3::uuid is null or o.profissional_id = $3) group by n order by n)",
    )
    .bind(t.i_de)
    .bind(t.i_ate)
    .bind(quem)
    .fetch_one(&mut *tx)
    .await?;
    let mut itens: Vec<Opiniao> = vec![];
    if ve_tudo {
        itens = sqlx::query_as(
            "select o.id, o.quando, o.nota, o.texto, f.curto as profissional, o.tratada_em, u.nome as tratada_por, \
                 o.tratamento, o.versao, case when $6 then p.id end as paciente_id, \
                 case when $6 then coalesce(p.nome_social, p.nome) end as paciente, case when $6 then p.telefone end as telefone \
             from opinioes o join pacientes p on p.id = o.paciente_id join profissionais f on f.id = o.profissional_id \
             left join usuarios u on u.id = o.tratada_por \
             where o.quando >= $1 and o.quando < $2 and ($3::uuid is null or o.profissional_id = $3) \
                 and (not $4 or (o.nota <= 6 and o.tratada_em is null)) \
                 and ($5::uuid is null or (o.quando, o.id) < (select k.quando, k.id from opinioes k where k.id = $5)) \
             order by o.quando desc, o.id desc limit $7",
        )
        .bind(t.i_de)
        .bind(t.i_ate)
        .bind(quem)
        .bind(b.abertas)
        .bind(b.cursor)
        .bind(s.permissoes.tem(Permissao::VerFichaPaciente))
        .bind(i64::try_from(PAGINA + 1).unwrap_or(i64::MAX))
        .fetch_all(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    let mais = itens.len() > PAGINA;
    itens.truncate(PAGINA);
    let (n, bom, ruim) = (notas.iter().sum(), notas.iter().skip(9).sum(), notas.iter().take(7).sum());
    Ok(Json(json!({
        "respostas": n, "nps": nps(bom, ruim, n), "notas": notas, "so_a_nota": !ve_tudo,
        "cursor": itens.last().filter(|_| mais).map(|o| o.id), "itens": itens,
    })))
}

#[derive(Deserialize)]
pub struct Tratar {
    versao: i32,
    tratamento: String,
}

pub async fn trata(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Tratar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerIndicadores)?;
    let tratamento = e.tratamento.trim();
    if !(3..=500).contains(&tratamento.chars().count()) {
        return Err(Erro::invalido("falta_texto", "Conte em uma frase o que foi feito."));
    }
    let mut tx = app.tx(&s).await?;
    let versao: Option<i32> = sqlx::query_scalar(
        "with o as (update opinioes set tratada_em = now(), tratada_por = $3, tratamento = $4, versao = versao + 1 \
             where id = $1 and versao = $2 returning id, versao) select avisa('opiniao', id, versao) from o",
    )
    .bind(id)
    .bind(e.versao)
    .bind(s.usuario)
    .bind(tratamento)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(versao) = versao else {
        let existe: bool = sqlx::query_scalar("select exists (select 1 from opinioes where id = $1)")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        return Err(if existe { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    };
    auditoria::registra(&mut tx, &s, "tratou", "opiniao", Some(id), None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "versao": versao })))
}
