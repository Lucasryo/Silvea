//! A clínica, quem atende, os contatos novos, o que entrou e as notas.

use axum::http::StatusCode;
use nucleo::{Erro, Resposta, banco::Tx, novo_id};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{Ped, pagina, periodo};
use crate::comum::{Dia, Hora, exige, ligado, so_numeros, texto};

const PAGINA: usize = 100;

pub async fn inicio(p: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    let agora: String = sqlx::query_scalar("select hora_da_clinica(now(), $1)")
        .bind(&p.clinica.fuso)
        .fetch_one(&mut **tx)
        .await?;
    Ok((
        StatusCode::OK,
        json!({ "clinica": p.clinica.nome, "fuso": p.clinica.fuso, "agora": agora, "chave": p.chave.nome, "alcance": p.chave.alcance, "expira_em": Hora(p.chave.expira_em) }),
    ))
}

pub async fn profissionais(_: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    let l: Vec<(Uuid, String, Option<String>, Vec<Uuid>)> = sqlx::query_as(
        "select d.id, d.nome, d.conselho, array(select t.tipo_id from profissional_tipos t where t.clinica_id = d.clinica_id and t.profissional_id = d.id order by 1) \
         from profissionais d where d.ativo order by d.ordem, d.id limit 200",
    )
    .fetch_all(&mut **tx)
    .await?;
    let itens: Vec<_> =
        l.into_iter().map(|(id, nome, conselho, tipos)| json!({ "id": id, "nome": nome, "conselho": conselho, "tipos": tipos })).collect();
    Ok((StatusCode::OK, json!({ "itens": itens, "cursor": null })))
}

pub async fn tipos(_: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    let l: Vec<(Uuid, String, i16, bool)> =
        sqlx::query_as("select id, nome, duracao_min, online from tipos_atendimento where ativo order by ordem, id limit 200")
            .fetch_all(&mut **tx)
            .await?;
    let itens: Vec<_> =
        l.into_iter().map(|(id, nome, min, online)| json!({ "id": id, "nome": nome, "duracao_min": min, "marca_por_fora": online })).collect();
    Ok((StatusCode::OK, json!({ "itens": itens, "cursor": null })))
}

#[derive(Deserialize)]
struct Contato {
    id: Option<Uuid>,
    nome: String,
    telefone: Option<String>,
    email: Option<String>,
    origem: String,
    mensagem: Option<String>,
}

pub async fn contato(p: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    // Sem a lista de novos contatos ninguém veria esta pessoa: melhor dizer do que perder.
    if !ligado(&p.app, p.clinica.id, "novos_contatos").await? {
        return Err(Erro::ModuloDesligado);
    }
    let c: Contato = Ped::le(&p.corpo)?;
    let nome = exige(&c.nome, 2, 160, "Nome")?;
    let origem = exige(&c.origem, 2, 60, "Origem")?;
    let fone = c
        .telefone
        .as_deref()
        .map(|t| nucleo::registros::telefone_lido(t).unwrap_or_else(|| so_numeros(t)))
        .filter(|t| !t.is_empty());
    let email = texto(c.email, 160, "E-mail")?.map(|e| e.to_lowercase());
    if fone.as_ref().is_some_and(|t| !(10..=13).contains(&t.len())) {
        return Err(Erro::invalido("telefone_invalido", "Confira o telefone, com DDD."));
    }
    if email.as_ref().is_some_and(|e| e.len() < 5 || !e.contains('@')) {
        return Err(Erro::invalido("email_invalido", "Confira o e-mail."));
    }
    if fone.is_none() && email.is_none() {
        return Err(Erro::invalido("falta_contato", "Mande o telefone ou o e-mail."));
    }
    let mensagem = c.mensagem.map(|m| m.trim().to_owned()).filter(|m| !m.is_empty());
    let id = c.id.unwrap_or_else(novo_id);
    // Quem criou a chave responde pelo contato até alguém pegar.
    let nova: bool = sqlx::query_scalar(
        "with o as (insert into origens (clinica_id, id, nome) values ($1, $2, $3) on conflict (clinica_id, lower(nome)) do update set nome = origens.nome returning id), \
              c as (insert into contatos (clinica_id, id, nome, telefone, email, origem_id, criado_por) \
                    select $1, $4, $5, $6, $7, o.id, $8 from o on conflict (clinica_id, id) do nothing returning id) \
         select exists (select 1 from c)",
    )
    .bind(p.clinica.id)
    .bind(novo_id())
    .bind(origem)
    .bind(id)
    .bind(nome)
    .bind(fone)
    .bind(email)
    .bind(p.chave.criada_por)
    .fetch_one(&mut **tx)
    .await?;
    if nova {
        if let Some(m) = mensagem {
            sqlx::query("insert into contato_passos (clinica_id, id, contato_id, tipo, texto, por) values ($1, $2, $3, 'anotacao', $4, $5)")
                .bind(p.clinica.id)
                .bind(novo_id())
                .bind(id)
                .bind(m)
                .bind(p.chave.criada_por)
                .execute(&mut **tx)
                .await?;
        }
        let detalhe = json!({ "chave": p.chave.quem() });
        nucleo::auditoria::registra_de(
            tx,
            p.clinica.id,
            None,
            "criou_pela_ligacao",
            "contato",
            Some(id),
            Some(detalhe),
        )
        .await?;
        sqlx::query("select avisa('contato', $1, 1)").bind(id).execute(&mut **tx).await?;
    }
    Ok((StatusCode::CREATED, json!({ "id": id })))
}

fn cursor(p: &Ped) -> Option<Uuid> {
    p.busca.get("cursor").and_then(Value::as_str).and_then(|t| t.parse().ok())
}

type Entrou = (Uuid, Dia, bool, i64, Option<String>, Option<Uuid>, Option<Uuid>, Option<Uuid>);

/// Sem a descrição: ela costuma dizer o procedimento.
pub async fn recebimentos(p: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    let (de, ate) = periodo(&p.busca)?;
    let l: Vec<Entrou> = sqlx::query_as(
        "select l.id, l.dia, l.estorno_de is not null, abs(l.valor), l.forma, l.paciente_id, l.compromisso_id, l.estorno_de from lancamentos l \
         where l.dia between greatest($1::date, coalesce((select x.dia from lancamentos x where x.id = $3), '-infinity')) and $2::date \
           and ($3::uuid is null or (l.dia, l.id) > (select x.dia, x.id from lancamentos x where x.id = $3)) \
           and l.situacao = 'confirmado' and (l.tipo = 'entrada' or l.estorno_de is not null) order by l.dia, l.id limit 101",
    )
    .bind(de)
    .bind(ate)
    .bind(cursor(p))
    .fetch_all(&mut **tx)
    .await?;
    let itens = l
        .into_iter()
        .map(|(id, dia, volta, valor, forma, paciente, horario, devolve)| {
            json!({ "id": id, "dia": dia, "tipo": if volta { "devolvido" } else { "recebido" }, "valor": valor, "forma": forma,
                "paciente_id": paciente, "horario_id": horario, "devolve": devolve })
        })
        .collect();
    Ok((StatusCode::OK, pagina(itens, PAGINA)))
}

pub async fn opinioes(p: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    let (de, ate) = periodo(&p.busca)?;
    let l: Vec<(Uuid, Hora, i16, Uuid, Uuid)> = sqlx::query_as(
        "select o.id, o.quando, o.nota, o.profissional_id, o.compromisso_id from opinioes o \
         where o.quando >= $1::date::timestamp at time zone $4 \
           and o.quando < ($2::date + 1)::timestamp at time zone $4 \
           and ($3::uuid is null or (o.quando, o.id) < (select x.quando, x.id from opinioes x where x.id = $3)) \
         order by o.quando desc, o.id desc limit 101",
    )
    .bind(de)
    .bind(ate)
    .bind(cursor(p))
    .bind(&p.clinica.fuso)
    .fetch_all(&mut **tx)
    .await?;
    let itens = l
        .into_iter()
        .map(|(id, quando, nota, prof, horario)| json!({ "id": id, "quando": quando, "nota": nota, "profissional_id": prof, "horario_id": horario }))
        .collect();
    Ok((StatusCode::OK, pagina(itens, PAGINA)))
}
