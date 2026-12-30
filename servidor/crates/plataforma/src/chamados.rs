//! Os pedidos de ajuda, do lado da Silvea. O código de oito letras que a pessoa viu leva direto ao pedido que falhou.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos::publica,
    novo_id,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    Casa,
    ajuda::{prazo, sem_documento},
    clinicas::{historia, medido},
    pecas::veio,
    quem::{AtendeOuOpera, Quem},
};

const PAGINA: usize = 100;
const SITUACOES: [&str; 4] = ["novo", "andando", "espera_clinica", "resolvido"];
const PRIORIDADES: [&str; 3] = ["normal", "alta", "parou"];

/// Liga o código ao pedido que falhou. O registro chega ao banco segundos depois do erro, e o chamado pode ganhar dele.
pub async fn liga(casa: &Casa) -> Resposta<()> {
    sqlx::query(
        "update ajuda_chamados c set registro_id = r.id, erro_id = r.erro_id \
         from (select c.clinica_id, c.id as chamado, x.id, x.erro_id from ajuda_chamados c cross join lateral ( \
                 select r.id, r.erro_id from plataforma_registros r where r.id between rpad(c.codigo, 32, '0')::uuid and rpad(c.codigo, 32, 'f')::uuid \
                   and r.clinica_id = c.clinica_id order by r.em desc limit 1) x \
               where c.codigo is not null and c.registro_id is null and c.criado_em > now() - interval '2 days' limit 200) r \
         where c.clinica_id = r.clinica_id and c.id = r.chamado",
    )
    .execute(&casa.banco)
    .await?;
    Ok(())
}

macro_rules! chamado {
    ($mais:literal, $resto:literal) => {
        concat!(
            "select jsonb_build_object('id', c.id, 'n', c.n, 'clinica', jsonb_build_object('id', k.id, 'nome', k.nome), 'quem', c.quem, \
                'assunto', c.assunto, 'situacao', c.situacao, 'prioridade', c.prioridade, \
                'dono', case when u.id is not null then jsonb_build_object('id', u.id, 'nome', u.nome) end, 'tela', c.tela, 'codigo', c.codigo, \
                'registro', c.registro_id, 'erro_id', c.erro_id, 'criado_em', c.criado_em, 'mexeu_em', c.mexeu_em, 'resolvido_em', c.resolvido_em, \
                'primeira_resposta_min', (extract(epoch from c.respondido_em - c.criado_em) / 60)::int, 'prazo_em', c.prazo_em, 'nota', c.nota, \
                'versao', c.versao",
            $mais,
            ") from ajuda_chamados c join clinicas k on k.id = c.clinica_id left join plataforma_usuarios u on u.id = c.dono_id ",
            $resto
        )
    };
}

#[derive(Deserialize)]
pub struct Filtro {
    /// Uma da lista, ou `abertos`: tudo menos o resolvido.
    situacao: Option<String>,
    /// De quem está cuidando, ou `ninguem`.
    quem: Option<String>,
    busca: Option<String>,
    clinica: Option<Uuid>,
    cursor: Option<i64>,
}
pub async fn lista(State(casa): State<Casa>, _q: Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    if f.situacao.as_deref().is_some_and(|s| s != "abertos" && !SITUACOES.contains(&s)) {
        return Err(Erro::invalido("situacao_desconhecida", "Escolha uma situação da lista."));
    }
    let dono = match f.quem.as_deref() {
        None | Some("ninguem") => None,
        Some(q) => Some(q.parse::<Uuid>().map_err(|_| Erro::NaoEncontrado)?),
    };
    let busca: String = f.busca.as_deref().unwrap_or("").trim().chars().take(60).collect();
    let numero: Option<i64> = busca.trim_start_matches('#').parse().ok();
    let mut tx = casa.tx().await?;
    let mut l: Vec<J<Value>> = sqlx::query_scalar(chamado!(
        "",
        "where ($1::text is null or c.situacao = $1 or ($1 = 'abertos' and c.situacao <> 'resolvido')) \
           and ($2::uuid is null or c.dono_id = $2) and (not $3 or c.dono_id is null) \
           and ($4 = '' or c.n = $5 or position(sem_acento($4) in sem_acento(c.assunto || ' ' || k.nome || ' ' || c.quem || ' ' || coalesce(c.codigo, ''))) > 0) \
           and ($6::uuid is null or c.clinica_id = $6) and ($7::bigint is null or c.n < $7) order by c.n desc limit $8"
    ))
    .bind(&f.situacao)
    .bind(dono)
    .bind(f.quem.as_deref() == Some("ninguem"))
    .bind(&busca)
    .bind(numero)
    .bind(f.clinica)
    .bind(f.cursor)
    .bind(PAGINA as i64 + 1)
    .fetch_all(&mut *tx)
    .await?;
    let somas: J<Value> = sqlx::query_scalar(
        "select jsonb_build_object('novo', count(*) filter (where situacao = 'novo'), 'andando', count(*) filter (where situacao = 'andando'), \
           'espera_clinica', count(*) filter (where situacao = 'espera_clinica'), 'atrasados', count(*) filter (where prazo_em < now())) \
         from ajuda_chamados where situacao in ('novo', 'andando', 'espera_clinica')",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let cursor = l.last().filter(|_| mais).map(|c| c["n"].clone());
    Ok(Json(json!({ "itens": l, "cursor": cursor, "somas": somas })))
}

async fn inteiro(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    let v: Option<J<Value>> = sqlx::query_scalar(chamado!(
        ", 'mensagens', (select coalesce(jsonb_agg(jsonb_build_object('quando', m.quando, 'de', m.de, 'quem', m.quem, 'texto', m.texto) order by m.quando, m.id), '[]') \
             from (select * from ajuda_mensagens m where m.clinica_id = c.clinica_id and m.chamado_id = c.id order by m.quando desc, m.id desc limit 300) m)",
        "where c.id = $1"
    ))
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(v.ok_or(Erro::NaoEncontrado)?.0)
}
fn clinica_de(v: &Value) -> Option<Uuid> {
    v["clinica"]["id"].as_str()?.parse().ok()
}

pub async fn um(State(casa): State<Casa>, _q: Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let v = inteiro(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Mudar {
    versao: i32,
    situacao: Option<String>,
    prioridade: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    dono: Option<Option<Uuid>>,
}
pub async fn muda(
    State(casa): State<Casa>,
    AtendeOuOpera(q): AtendeOuOpera,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    if m.situacao.as_deref().is_some_and(|s| !SITUACOES.contains(&s)) {
        return Err(Erro::invalido("situacao_desconhecida", "Escolha uma situação da lista."));
    }
    if m.prioridade.as_deref().is_some_and(|p| !PRIORIDADES.contains(&p)) {
        return Err(Erro::invalido("prioridade_desconhecida", "Escolha normal, alta ou parou o trabalho."));
    }
    let mut tx = casa.tx().await?;
    let antes = inteiro(&mut tx, id).await?;
    // Mudar o peso refaz o prazo a partir da última vez que a clínica falou, e não de agora.
    let falou: Option<OffsetDateTime> = sqlx::query_scalar(
        "select max(m.quando) from ajuda_mensagens m join ajuda_chamados c on c.clinica_id = m.clinica_id and c.id = m.chamado_id \
         where c.id = $1 and m.de = 'clinica'",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    let novo_prazo = m.prioridade.as_deref().map(|p| prazo(p, falou.unwrap_or_else(OffsetDateTime::now_utc)));
    let mudou = sqlx::query(
        "update ajuda_chamados set situacao = coalesce($3, situacao), prioridade = coalesce($4, prioridade), \
           dono_id = case when $5 then $6 else dono_id end, \
           resolvido_em = case when coalesce($3, situacao) = 'resolvido' then coalesce(resolvido_em, now()) end, \
           prazo_em = case when coalesce($3, situacao) in ('resolvido', 'espera_clinica') then null \
             when prazo_em is not null then coalesce($7, prazo_em) end, \
           mexeu_em = now(), versao = versao + 1 where id = $1 and versao = $2",
    )
    .bind(id)
    .bind(m.versao)
    .bind(&m.situacao)
    .bind(&m.prioridade)
    .bind(m.dono.is_some())
    .bind(m.dono.flatten())
    .bind(novo_prazo)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        let e = Erro::from(e);
        if e.regra() == Some("ajuda_chamados_dono_id_fkey") { Erro::NaoEncontrado } else { e }
    })?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let v = inteiro(&mut tx, id).await?;
    let foto = |v: &Value| json!({ "situacao": v["situacao"], "prioridade": v["prioridade"], "dono": v["dono"]["nome"] });
    let clinica = clinica_de(&v);
    let d = json!({ "n": v["n"], "de": foto(&antes), "para": foto(&v) });
    historia(&mut tx, &q, "mudou_chamado", clinica, d).await?;
    if let Some(c) = clinica {
        publica(&mut tx, c, "ajuda", id, m.versao + 1).await?;
    }
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Mensagem {
    id: Option<Uuid>,
    texto: String,
    /// Só a equipe da Silvea lê.
    #[serde(default)]
    interna: bool,
}
pub async fn responde(
    State(casa): State<Casa>,
    AtendeOuOpera(q): AtendeOuOpera,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mensagem>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let texto = medido(&m.texto, 1, 4000, "Mensagem")?;
    // O telefone que a Silvea dá para a clínica ligar é dela. Na conversa de dentro, pode ser de paciente.
    let texto = if m.interna { sem_documento(&texto).chars().take(4000).collect() } else { texto };
    let mensagem = m.id.unwrap_or_else(novo_id);
    let mut tx = casa.tx().await?;
    let clinica = clinica_de(&inteiro(&mut tx, id).await?).ok_or(Erro::NaoEncontrado)?;
    let entrou = sqlx::query(
        "insert into ajuda_mensagens (clinica_id, id, chamado_id, de, quem, texto) values ($1, $2, $3, $4, $5, $6) \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(clinica)
    .bind(mensagem)
    .bind(id)
    .bind(if m.interna { "nota" } else { "silvea" })
    .bind(&q.nome)
    .bind(texto)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if entrou && !m.interna {
        let versao: i32 = sqlx::query_scalar(
            "update ajuda_chamados set situacao = case when situacao = 'resolvido' then situacao else 'espera_clinica' end, \
               respondido_em = coalesce(respondido_em, now()), prazo_em = null, dono_id = coalesce(dono_id, $2), mexeu_em = now(), \
               versao = versao + 1 where id = $1 returning versao",
        )
        .bind(id)
        .bind(q.id)
        .fetch_one(&mut *tx)
        .await?;
        publica(&mut tx, clinica, "ajuda", id, versao).await?;
        // Só que há resposta: o texto pode falar da clínica, e fica lá dentro.
        sqlx::query(
            "select avisa_da_silvea(clinica_id, usuario_id, 'ajuda', $2, jsonb_build_object('n', n), now(), now() + interval '2 days') \
             from ajuda_chamados where id = $1 and usuario_id is not null",
        )
        .bind(id)
        .bind(mensagem.to_string())
        .execute(&mut *tx)
        .await?;
    }
    let v = inteiro(&mut tx, id).await?;
    if entrou {
        let acao = if m.interna { "anotou_chamado" } else { "respondeu_chamado" };
        historia(&mut tx, &q, acao, clinica, json!({ "n": v["n"] })).await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}
