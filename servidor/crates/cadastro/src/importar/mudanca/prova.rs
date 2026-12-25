//! A prova: o que veio contra o que está guardado, conta por conta. Não repete o que a entrada disse que fez: vai de novo ao
//! banco, abre cada registro e compara a marca dele com a da linha original, letra por letra.

use nucleo::{Resposta, banco::Tx};
use serde_json::{Value, json};

use super::{
    anda::{Parte, contas},
    tipos,
};

const LOTE: i64 = 2000;
/// Cada arquivo é lido inteiro para refazer a conta dele.
const LOTE_ARQUIVOS: i64 = 40;

/// O texto guardado tem a mesma marca da linha do arquivo antigo, ou não é o mesmo texto.
const LETRAS: &str = "t.id is not null and substring(sha256(convert_to(concat_ws(E'\\x1f', t.tipo, coalesce(t.quando_texto, ''), coalesce(t.autor, ''), \
    coalesce(t.titulo, ''), t.texto), 'UTF8')) from 1 for 16) = uuid_send(l.marca)";

pub async fn lote(tx: &mut Tx, p: &Parte) -> Resposta<()> {
    sqlx::raw_sql("set local statement_timeout = '60s'").execute(&mut **tx).await?;
    let (junta, certo) = match p.tipo.as_str() {
        "pacientes" => ("left join pacientes x on x.clinica_id = l.clinica_id and x.id = l.alvo_id", "x.id is not null".to_owned()),
        "procedimentos" => ("left join procedimentos x on x.clinica_id = l.clinica_id and x.id = l.alvo_id", "x.id is not null".to_owned()),
        "evolucoes" | "anotacoes" | "remedios" => ("left join trazidos t on t.clinica_id = l.clinica_id and t.id = l.alvo_id", LETRAS.to_owned()),
        "agenda" => (
            "left join trazidos t on t.clinica_id = l.clinica_id and t.id = l.alvo_id \
             left join compromissos x on x.clinica_id = l.clinica_id and x.id = l.alvo_id",
            format!("case when l.marca is null then x.id is not null else {LETRAS} end"),
        ),
        "alergias" => (
            "",
            "exists (select 1 from alergias a where a.clinica_id = l.clinica_id and a.trazida_de = l.importacao_id and a.trazida_linha = l.n) \
              or exists (select 1 from trazidos t where t.clinica_id = l.clinica_id and t.importacao_id = l.importacao_id and t.linha = l.n)"
                .to_owned(),
        ),
        "financeiro" => (
            "",
            "(select sum(a.valor) from lancamentos a where a.clinica_id = l.clinica_id and a.trazido_de = l.importacao_id and a.trazida_linha = l.n) = l.valor"
                .to_owned(),
        ),
        "arquivos" => (
            "left join anexos x on x.clinica_id = l.clinica_id and x.id = l.alvo_id",
            "x.tamanho = l.valor and x.sha256 = (select sha256(string_agg(b.bytes, ''::bytea order by b.n)) from anexo_pedacos b \
               where b.clinica_id = l.clinica_id and b.anexo_id = l.alvo_id)"
                .to_owned(),
        ),
        _ => ("", "false".to_owned()),
    };
    // Texto fixo: as peças são as de cima.
    let (olhadas, certas, ultima): (i64, i64, Option<i32>) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "with l as materialized (select * from importacao_linhas where importacao_id = $1 and situacao = 'entrou' and n > $2 order by n limit $3) \
         select count(*), count(*) filter (where {certo}), max(l.n) from l {junta}"
    )))
    .bind(p.id)
    .bind(p.passou)
    .bind(if p.tipo == "arquivos" { LOTE_ARQUIVOS } else { LOTE })
    .fetch_one(&mut **tx)
    .await?;
    if let Some(ultima) = ultima {
        sqlx::query(
            "update importacoes set passou = $2, prova = prova || jsonb_build_object('olhadas', coalesce((prova->>'olhadas')::bigint, 0) + $3, \
               'certas', coalesce((prova->>'certas')::bigint, 0) + $4) where id = $1",
        )
        .bind(p.id)
        .bind(ultima)
        .bind(olhadas)
        .bind(certas)
        .execute(&mut **tx)
        .await?;
        return Ok(());
    }
    let c = contas(tx, p.id).await?;
    let conta = |s: &str| c.get(s).and_then(Value::as_i64).unwrap_or(0);
    let (entrou, ja, completou) = (conta("entrou"), conta("repete"), conta("completou"));
    let motivos: Vec<(String, i64)> = sqlx::query_as(
        "select case when porque like 'Não achei %' or porque like 'Não sei de quem%' or porque like 'Não diz de quem%' then 'Não deu para saber de quem é' \
                     when porque like 'Há % pessoas%' or porque like 'Há mais de uma%' then 'Mais de uma pessoa com o mesmo nome' \
                     when porque like 'O código %' then 'O código e o nome não combinam' \
                     when porque like 'Diga quem é%' then 'Falta dizer quem é na equipe' \
                     else rtrim(coalesce(porque, 'Lista não reconhecida'), '.') end as m, count(*) \
         from importacao_linhas where importacao_id = $1 and situacao in ('erro','lida') group by m order by 2 desc, 1 limit 30",
    )
    .bind(p.id)
    .fetch_all(&mut **tx)
    .await?;
    let valor: Value = sqlx::query_scalar(
        "select coalesce(jsonb_object_agg(s, v), '{}') from (select case situacao when 'lida' then 'erro' else situacao end as s, sum(valor) as v \
           from importacao_linhas where importacao_id = $1 and valor is not null group by 1) x",
    )
    .bind(p.id)
    .fetch_one(&mut **tx)
    .await?;
    // O valor que está nos lançamentos, somado de novo lá, e não na lista.
    let no_caixa: Option<i64> = if p.tipo == "financeiro" {
        sqlx::query_scalar("select sum(valor)::bigint from lancamentos where trazido_de = $1")
            .bind(p.id)
            .fetch_one(&mut **tx)
            .await?
    } else {
        None
    };
    let r = json!({
        "fechada": true, "nome": tipos::nome(&p.tipo), "contas": c, "veio": p.total, "entrou": entrou, "ja": ja, "completou": completou,
        "fora": i64::from(p.total) - entrou - ja - completou,
        "motivos": motivos.iter().map(|m| json!({ "porque": m.0, "quantas": m.1 })).collect::<Vec<_>>(),
        "valor": valor, "no_caixa": no_caixa,
    });
    sqlx::query("update importacoes set prova = prova || $2, passou = 0 where id = $1")
        .bind(p.id)
        .bind(r)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
