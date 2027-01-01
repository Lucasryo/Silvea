//! Quem está dentro agora, e como tirar. Sessão encerrada cai na hora, em todos os servidores.

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, auditoria, erro::Corpo, eventos::publica, sessao::Quem};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

/// `Chrome no Windows` e o desenho que a tela mostra. O texto que o navegador manda não vai para a tela: é longo
/// e qualquer um escreve o que quiser nele.
pub fn aparelho(agente: &str) -> (&'static str, String) {
    let tem = |p: &str| agente.contains(p);
    let (tipo, sistema) = if tem("iPad") {
        ("tab", "iPad")
    } else if tem("iPhone") {
        ("cel", "iPhone")
    } else if tem("Android") {
        (if tem("Mobile") { "cel" } else { "tab" }, "Android")
    } else if tem("Windows") {
        ("pc", "Windows")
    } else if tem("Macintosh") {
        ("pc", "Mac")
    } else if tem("CrOS") {
        ("pc", "Chromebook")
    } else if tem("Linux") {
        ("pc", "Linux")
    } else {
        return ("outro", "Aparelho desconhecido".into());
    };
    // A ordem importa: quase todos também dizem que são Chrome e Safari.
    let navegador = [
        ("SilveaAndroid/", "Aplicativo"),
        ("Edg", "Edge"),
        ("OPR/", "Opera"),
        ("SamsungBrowser", "Samsung Internet"),
        ("Firefox", "Firefox"),
        ("FxiOS", "Firefox"),
        ("Chrome", "Chrome"),
        ("CriOS", "Chrome"),
        ("Safari", "Safari"),
    ]
    .iter()
    .find(|(p, _)| tem(p))
    .map_or("Navegador", |(_, n)| n);
    (tipo, format!("{navegador} no {sistema}"))
}

#[derive(FromRow)]
struct Linha {
    id: Uuid,
    usuario_id: Uuid,
    nome: String,
    cargo: String,
    agente: Option<String>,
    desde: OffsetDateTime,
    visto_em: OffsetDateTime,
    minha: bool,
    hora: i32,
    /// Aparelhos das 30 entradas anteriores desta pessoa. Vazio quando esta é a primeira.
    antes: Vec<String>,
}

#[derive(FromRow)]
struct Minha {
    id: Uuid,
    agente: Option<String>,
    desde: OffsetDateTime,
    visto_em: OffsetDateTime,
    esta: bool,
}

/// Onde a própria pessoa está dentro agora, e os aparelhos que ela disse que confia.
pub async fn meus(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let l: Vec<Minha> = sqlx::query_as(
        "select md5(encode(token_hash, 'hex'))::uuid as id, agente, criada_em as desde, vista_em as visto_em, token_hash = $2 as esta \
         from sessoes where usuario_id = $1 and expira_em > now() order by token_hash = $2 desc, vista_em desc limit 50",
    )
    .bind(s.usuario)
    .bind(s.resumo_token.as_slice())
    .fetch_all(&mut *tx)
    .await?;
    let confiaveis = crate::fator::confiaveis(&mut tx, s.usuario).await?;
    tx.commit().await?;
    let telas: Vec<Value> = l
        .into_iter()
        .map(|l| {
            let (tipo, nome) = aparelho(l.agente.as_deref().unwrap_or(""));
            json!({ "id": l.id, "aparelho": { "tipo": tipo, "nome": nome }, "desde": escreve(l.desde),
                    "visto_em": escreve(l.visto_em), "esta": l.esta })
        })
        .collect();
    Ok(Json(json!({ "telas": telas, "confiaveis": confiaveis })))
}

#[derive(Deserialize)]
pub struct EncerrarMinha {
    /// Uma tela. Sem ela, todas menos esta.
    id: Option<Uuid>,
}

/// Esqueceu aberto no computador da recepção: a própria pessoa fecha daqui, sem pedir à gerência.
pub async fn encerra_minhas(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<EncerrarMinha>,
) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let n = sqlx::query(
        "delete from sessoes where usuario_id = $1 and token_hash <> $2 \
           and ($3::uuid is null or md5(encode(token_hash, 'hex'))::uuid = $3)",
    )
    .bind(s.usuario)
    .bind(s.resumo_token.as_slice())
    .bind(e.id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 && e.id.is_some() {
        return Err(Erro::NaoEncontrado);
    }
    if n > 0 {
        let detalhe = json!({ "telas": n });
        auditoria::registra(&mut tx, &s, "encerrou_acesso", "usuario", Some(s.usuario), Some(detalhe))
            .await?;
        publica(&mut tx, s.clinica.id, "sessao", s.usuario, 0).await?;
    }
    tx.commit().await?;
    app.esquece_pessoa(s.clinica.id, s.usuario).await;
    Ok(Json(json!({ "encerradas": n })))
}

#[derive(FromRow)]
struct Recusa {
    usuario_id: Option<Uuid>,
    nome: Option<String>,
    tentativas: i16,
    presa: bool,
    ultima_em: OffsetDateTime,
}

fn escreve(t: OffsetDateTime) -> Option<String> {
    t.format(&Rfc3339).ok()
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::GerenciarUsuarios)?;
    let mut tx = app.tx(&s).await?;
    let l: Vec<Linha> = sqlx::query_as(
        "select md5(encode(s.token_hash, 'hex'))::uuid as id, s.usuario_id, u.nome, u.cargo, s.agente, \
                s.criada_em as desde, s.vista_em as visto_em, s.token_hash = $1 as minha, \
                extract(hour from s.criada_em at time zone $2)::int as hora, \
                array(select e.aparelho from (select a.detalhe->>'aparelho' as aparelho from auditoria a \
                        where a.acao = 'entrou' and a.usuario_id = s.usuario_id \
                          and a.quando < s.criada_em - interval '1 minute' order by a.quando desc limit 30) e \
                      where e.aparelho is not null) as antes \
         from sessoes s join usuarios u on u.clinica_id = s.clinica_id and u.id = s.usuario_id \
         where s.expira_em > now() order by s.vista_em desc, s.token_hash limit 200",
    )
    .bind(s.resumo_token.as_slice())
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    // O banco guarda só o resumo do e-mail tentado. Dá para dizer de quem é quando ele é da equipe.
    let recusas: Vec<Recusa> = sqlx::query_as(
        "select u.id as usuario_id, u.nome, e.tentativas, e.presa, e.em as ultima_em \
         from (select conta, least(sum(erros), 999)::smallint as tentativas, coalesce(bool_or(presa_ate > now()), false) as presa, max(em) as em \
               from entradas where em > now() - interval '1 day' and conta is not null \
               group by conta order by 4 desc limit 50) e \
         left join usuarios u on sha256(convert_to(u.email, 'UTF8')) = e.conta order by e.em desc",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let sessoes: Vec<Value> = l
        .into_iter()
        .map(|l| {
            let (tipo, nome) = aparelho(l.agente.as_deref().unwrap_or(""));
            let mut sinais = vec![];
            if !l.antes.is_empty() && !l.antes.contains(&nome) {
                sinais.push(json!({ "id": "aparelho_novo", "texto": format!("{} não costuma entrar por este aparelho.", l.nome) }));
            }
            if !(6..22).contains(&l.hora) {
                sinais.push(json!({ "id": "hora", "texto": format!("Entrou fora de hora, às {} horas.", l.hora) }));
            }
            json!({
                "id": l.id, "pessoa": { "id": l.usuario_id, "nome": l.nome, "cargo": l.cargo },
                "aparelho": { "tipo": tipo, "nome": nome }, "desde": escreve(l.desde), "visto_em": escreve(l.visto_em),
                "minha": l.minha, "sinais": sinais,
            })
        })
        .collect();
    let recusadas: Vec<Value> = recusas
        .into_iter()
        .map(|r| {
            json!({ "pessoa": r.usuario_id.map(|id| json!({ "id": id, "nome": r.nome })),
                "tentativas": r.tentativas, "presa": r.presa, "ultima_em": escreve(r.ultima_em) })
        })
        .collect();
    Ok(Json(json!({ "sessoes": sessoes, "recusadas": recusadas })))
}

#[derive(Deserialize)]
pub struct Encerrar {
    /// Uma tela só.
    sessao_id: Option<Uuid>,
    /// Todas as telas de uma pessoa.
    usuario_id: Option<Uuid>,
    #[serde(default)]
    todos_menos_eu: bool,
}

pub async fn encerra(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Encerrar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::GerenciarUsuarios)?;
    let quantos = usize::from(e.sessao_id.is_some())
        + usize::from(e.usuario_id.is_some())
        + usize::from(e.todos_menos_eu);
    if quantos != 1 {
        return Err(Erro::invalido("pedido_invalido", "Escolha uma tela, uma pessoa ou todas menos a sua."));
    }
    let mut tx = app.tx(&s).await?;
    // A tela de quem pede nunca cai junto: para isso existe sair.
    let (n, gente): (i64, Vec<Uuid>) = sqlx::query_as(
        "with fora as (delete from sessoes where token_hash <> $1 \
                         and ($4 or usuario_id = $3 or md5(encode(token_hash, 'hex'))::uuid = $2) returning usuario_id), \
              q as (select usuario_id, count(*) as n, avisa('sessao', usuario_id, 0) from fora group by usuario_id) \
         select coalesce(sum(n), 0)::bigint, coalesce(array_agg(usuario_id), '{}') from q",
    )
    .bind(s.resumo_token.as_slice())
    .bind(e.sessao_id)
    .bind(e.usuario_id)
    .bind(e.todos_menos_eu)
    .fetch_one(&mut *tx)
    .await?;
    if n > 0 {
        let detalhe = json!({ "telas": n, "todos": e.todos_menos_eu });
        let alvo = if e.todos_menos_eu { None } else { gente.first().copied() };
        auditoria::registra(&mut tx, &s, "encerrou_acesso", "usuario", alvo, Some(detalhe)).await?;
    } else if !e.todos_menos_eu {
        return Err(Erro::NaoEncontrado);
    }
    tx.commit().await?;
    for u in gente {
        app.esquece_pessoa(s.clinica.id, u).await;
    }
    Ok(Json(json!({ "encerradas": n })))
}

#[cfg(test)]
mod testes {
    use super::aparelho;

    #[test]
    fn nome_curto_do_aparelho() {
        let casos = [
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/140.0 Safari/537.36",
                "pc",
                "Chrome no Windows",
            ),
            ("Mozilla/5.0 (Windows NT 10.0) Chrome/140.0 Safari/537.36 Edg/140.0", "pc", "Edge no Windows"),
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Version/18.0 Mobile/15E Safari/604.1",
                "cel",
                "Safari no iPhone",
            ),
            ("Mozilla/5.0 (Linux; Android 15; SM-X) Chrome/140.0 Safari/537.36", "tab", "Chrome no Android"),
            ("<script>alert(1)</script>", "outro", "Aparelho desconhecido"),
            (
                "Mozilla/5.0 (Linux; Android 16; Pixel 9; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/148.0 Mobile Safari/537.36 SilveaAndroid/0.1",
                "cel",
                "Aplicativo no Android",
            ),
        ];
        for (agente, tipo, nome) in casos {
            assert_eq!(aparelho(agente), (tipo, nome.to_owned()));
        }
    }
}
