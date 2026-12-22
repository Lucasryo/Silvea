//! De 0 a 10 e uma frase, depois do atendimento. O convite sai igual para todo mundo e a resposta não muda.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Resposta, banco::Tx, erro::Corpo, novo_id};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    links::Assunto,
    paciente::{Conteudo, apelido},
    porta::{Aberto, Batida, fechado},
};

pub async fn para_o_paciente(tx: &mut Tx, l: &Aberto) -> Resposta<Conteudo> {
    Ok(sqlx::query_as(concat!(
        "select ",
        apelido!(),
        ", jsonb_build_object('profissional', f.nome, 'quando', c.inicio, 'nota', o.nota, 'texto', o.texto) \
         from compromissos c join pacientes p on p.id = c.paciente_id \
         join profissionais f on f.id = c.profissional_id left join opinioes o on o.compromisso_id = c.id \
         where c.id = $1 and c.situacao = 'finalizado'"
    ))
    .bind(l.assunto_id)
    .fetch_optional(&mut **tx)
    .await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opiniao {
    nota: i16,
    texto: Option<String>,
}

/// Nota até 6 vira tarefa da gerência na hora: quem saiu triste recebe uma ligação no mesmo dia. A tarefa leva a
/// nota e o paciente, nunca o que ele escreveu, porque tarefa é vista por mais gente.
pub async fn responde(State(app): State<App>, b: Batida, Corpo(e): Corpo<Opiniao>) -> Resposta<Json<Value>> {
    let (mut tx, l) = b.para(&app, &[Assunto::Opiniao]).await?;
    let texto = e.texto.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    if !(0..=10).contains(&e.nota) {
        return Err(Erro::invalido("nota_invalida", "Escolha uma nota de 0 a 10."));
    }
    if texto.as_ref().is_some_and(|t| t.chars().count() > 1000) {
        return Err(Erro::invalido("texto_longo", "Escreva em até 1000 letras."));
    }
    let (id, tarefa) = (novo_id(), novo_id());
    let gravou: Option<i32> = sqlx::query_scalar(
        "with o as ( \
             insert into opinioes (clinica_id, id, compromisso_id, paciente_id, profissional_id, nota, texto) \
             select c.clinica_id, $2, c.id, c.paciente_id, c.profissional_id, $3, $4 from compromissos c \
             where c.id = $1 and c.situacao = 'finalizado' \
             on conflict on constraint uma_por_visita do nothing returning *), \
         t as ( \
             insert into tarefas (clinica_id, id, texto, de, para_cargo, paciente_id, prazo) \
             select o.clinica_id, $5, 'O paciente deu nota ' || o.nota || '. Ligue hoje para ouvir e resolver.', k.criado_por, \
                 'Gerencia', o.paciente_id, now() + interval '4 hours' \
             from o join links k on k.token_hash = $6 where o.nota <= 6 returning id, versao) \
         select coalesce(avisa('opiniao', o.id, o.versao), 0) + (select count(avisa('tarefa', t.id, t.versao)) from t)::int from o",
    )
    .bind(l.assunto_id)
    .bind(id)
    .bind(e.nota)
    .bind(&texto)
    .bind(tarefa)
    .bind(b.link_resumo().as_slice())
    .fetch_optional(&mut *tx)
    .await?;
    if gravou.is_none() {
        // Repetir o mesmo envio, por queda de rede, responde igual. Outra resposta não passa por cima.
        let (nota, antes): (i16, Option<String>) =
            sqlx::query_as("select nota, texto from opinioes where compromisso_id = $1")
                .bind(l.assunto_id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(fechado)?;
        if (nota, &antes) != (e.nota, &texto) {
            return Err(Erro::conflito("ja_respondeu", "Sua opinião já foi enviada. Obrigado."));
        }
    }
    tx.commit().await?;
    Ok(Json(json!({ "nota": e.nota, "texto": texto })))
}
