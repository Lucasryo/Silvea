//! Quem fez o quê, de onde e quando. Ninguém apaga, e cada linha leva o resumo da anterior: mexer numa quebra a
//! corrente dali em diante, e esta tela diz onde. Levar uma lista embora também fica escrito.

use std::fmt::Write as _;

use axum::{
    Json,
    extract::State,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Busca, Corpo},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{Postgres, QueryBuilder, types::Json as J};
use time::{Date, macros::format_description};
use uuid::Uuid;

use crate::{Casa, clinicas::historia, quem::Quem, registros};

const PAGINA: usize = 50;
/// O que cabe numa planilha levada de uma vez.
const TETO: i64 = 20_000;

/// O que é do mesmo assunto, para filtrar por ele.
const ASSUNTOS: [(&str, &[&str]); 7] = [
    (
        "acesso",
        &["entrou", "saiu", "entrou_com_reserva", "ligou_fator", "encerrou_sessao", "encerrou_outras"],
    ),
    (
        "clientes",
        &[
            "criou_clinica",
            "abriu_clinica",
            "criou_convite",
            "cortou_convite",
            "aprovou_pedido",
            "recusou_pedido",
            "mudou_teste",
            "trocou_senha_inicial",
            "mudou_contrato",
            "mudou_areas",
            "anotou",
            "avisou",
            "recolheu_aviso",
            "mudou_chegada",
            "mudou_chamado",
            "respondeu_chamado",
            "anotou_chamado",
            "mudou_limites_da_clinica",
            "conferiu_registro",
            "cancelou_espera",
        ],
    ),
    ("recursos", &["mudou_recurso", "mudou_recurso_da_clinica", "mudou_porta"]),
    (
        "cobranca",
        &[
            "mudou_plano",
            "marcou_mensalidade",
            "mexeu_assinatura",
            "assinatura_mudou",
            "deu_desconto",
            "tirou_desconto",
            "acabou_desconto",
            "trocou_plano",
            "criou_cupom",
            "mudou_cupom",
            "digitou_cupom",
            "mudou_banner",
            "mudou_planos_do_site",
            "mudou_dados",
            "pos_gasto",
            "mudou_gasto",
            "tirou_gasto",
            "mudou_limites_do_plano",
        ],
    ),
    (
        "equipe",
        &[
            "pos_pessoa",
            "cortou_pessoa",
            "voltou_pessoa",
            "mudou_papel",
            "criou_chave",
            "cortou_chave",
            "pos_tarefa",
            "mudou_tarefa",
            "tirou_tarefa",
        ],
    ),
    (
        "operacao",
        &[
            "resolveu_erro",
            "ignorou_erro",
            "reabriu_erro",
            "assumiu_erro",
            "largou_erro",
            "mudou_regra",
            "abriu_incidente",
            "assumiu_incidente",
            "viu_incidente",
            "largou_incidente",
            "publicou_incidente",
            "recolheu_incidente",
            "anotou_incidente",
            "parou_ligacao",
            "voltou_ligacao",
            "mudou_provedor",
            "pos_canal",
            "mudou_canal",
            "tirou_canal",
        ],
    ),
    ("saida", &["exportou"]),
];

#[derive(Deserialize, Default)]
pub struct Filtro {
    clinica_id: Option<Uuid>,
    quem: Option<Uuid>,
    assunto: Option<String>,
    de: Option<String>,
    ate: Option<String>,
    busca: Option<String>,
    /// O número da última linha que se viu.
    cursor: Option<i64>,
}

fn dia(t: &str) -> Resposta<Date> {
    Date::parse(t, format_description!("[year]-[month]-[day]"))
        .map_err(|_| Erro::invalido("dia_invalido", "Este dia não serve."))
}

const DE: &str = "select to_jsonb(x) from (select h.id, h.n, h.quando, h.acao, h.origem, h.aparelho, u.nome as quem, \
    case when c.id is not null then jsonb_build_object('id', c.id, 'nome', c.nome) end as clinica, h.detalhe, left(encode(h.elo, 'hex'), 12) as elo \
    from plataforma_historico h left join plataforma_usuarios u on u.id = h.usuario_id left join clinicas c on c.id = h.clinica_id where true";

async fn busca(tx: &mut Tx, f: &Filtro, teto: i64) -> Resposta<Vec<J<Value>>> {
    let mut b: QueryBuilder<Postgres> = QueryBuilder::new(DE);
    if let Some(c) = f.clinica_id {
        b.push(" and h.clinica_id = ").push_bind(c);
    }
    if let Some(q) = f.quem {
        b.push(" and h.usuario_id = ").push_bind(q);
    }
    if let Some(a) = f.assunto.as_deref() {
        let l = ASSUNTOS
            .iter()
            .find(|x| x.0 == a)
            .ok_or_else(|| Erro::invalido("assunto_desconhecido", "Escolha um assunto da lista."))?
            .1;
        b.push(" and h.acao = any(").push_bind(l).push(")");
    }
    if let Some(d) = f.de.as_deref() {
        b.push(" and h.quando >= ").push_bind(dia(d)?).push("::timestamp at time zone 'America/Sao_Paulo'");
    }
    if let Some(d) = f.ate.as_deref() {
        b.push(" and h.quando < (")
            .push_bind(dia(d)?)
            .push("::date + 1)::timestamp at time zone 'America/Sao_Paulo'");
    }
    if let Some(t) = f.busca.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        let t: String = t.chars().take(80).collect();
        b.push(" and position(sem_acento(")
            .push_bind(t)
            .push(") in sem_acento(concat_ws(' ', u.nome, c.nome, replace(h.acao, '_', ' '), h.detalhe::text, h.origem))) > 0");
    }
    if let Some(n) = f.cursor {
        b.push(" and h.n < ").push_bind(n);
    }
    b.push(" order by h.n desc limit ").push_bind(teto).push(") x");
    Ok(b.build_query_scalar().fetch_all(&mut **tx).await?)
}

pub async fn lista(State(casa): State<Casa>, _q: Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let mut l = busca(&mut tx, &f, PAGINA as i64 + 1).await?;
    tx.commit().await?;
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let cursor = l.last().filter(|_| mais).map(|h| h["n"].clone());
    Ok(Json(json!({ "itens": l, "cursor": cursor })))
}

/// Refaz a conta desde a primeira linha.
pub async fn confere(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let (total, quebrou, selo): (i64, Option<i64>, Option<String>) =
        sqlx::query_as("select total, quebrou, selo from confere_historico()").fetch_one(&casa.banco).await?;
    Ok(Json(json!({ "total": total, "quebrou": quebrou, "selo": selo })))
}

#[derive(Deserialize)]
pub struct Leva {
    o_que: String,
    #[serde(default)]
    filtro: Value,
}

/// Planilha que o Excel daqui abre direto: ponto e vírgula, com a marca de UTF-8. Texto que começaria uma conta sai com
/// aspa simples na frente, para não virar fórmula.
pub fn planilha(colunas: &[(&str, &str)], linhas: &[J<Value>]) -> String {
    let mut s = String::from("\u{feff}");
    let celula = |s: &mut String, t: &str, i: usize| {
        if i > 0 {
            s.push(';');
        }
        let perigo = t.starts_with(['=', '+', '-', '@', '\t', '\r']) && t.parse::<f64>().is_err();
        let _ = write!(s, "\"{}{}\"", if perigo { "'" } else { "" }, t.replace('"', "\"\""));
    };
    colunas.iter().enumerate().for_each(|(i, c)| celula(&mut s, c.1, i));
    s.push_str("\r\n");
    for l in linhas {
        for (i, (campo, _)) in colunas.iter().enumerate() {
            let v = campo.split('.').fold(&l.0, |v, k| &v[k]);
            let t = match v {
                Value::Null => String::new(),
                Value::String(t) => t.clone(),
                v => v.to_string(),
            };
            celula(&mut s, &t, i);
        }
        s.push_str("\r\n");
    }
    s
}

fn le<T: serde::de::DeserializeOwned>(v: Value) -> Resposta<T> {
    serde_json::from_value(v).map_err(|_| Erro::invalido("filtro_invalido", "Este filtro não serve."))
}

/// `POST /plataforma/exportar`: a planilha do que está na tela, com o filtro da tela.
pub async fn exporta(State(casa): State<Casa>, q: Quem, Corpo(l): Corpo<Leva>) -> Resposta<Response> {
    let filtro = if l.filtro.is_null() { json!({}) } else { l.filtro };
    let (texto, linhas) = match l.o_que.as_str() {
        "auditoria" => {
            let mut tx = casa.tx().await?;
            let f: Filtro = le(filtro.clone())?;
            let v = busca(&mut tx, &f, TETO).await?;
            tx.commit().await?;
            let c = [
                ("n", "Número"),
                ("quando", "Quando"),
                ("quem", "Quem"),
                ("acao", "Ação"),
                ("clinica.nome", "Clínica"),
                ("detalhe", "Detalhe"),
                ("origem", "Endereço"),
                ("aparelho", "Aparelho"),
                ("elo", "Selo"),
            ];
            (planilha(&c, &v), v.len())
        }
        "registros" => {
            let f: registros::Filtro = le(filtro.clone())?;
            let v = registros::linhas(&casa, &f, TETO).await?;
            let c = [
                ("em", "Quando"),
                ("nivel", "Tipo"),
                ("metodo", "Método"),
                ("rota", "Caminho"),
                ("status", "Resposta"),
                ("ms", "Milésimos"),
                ("codigo", "Código"),
                ("texto", "Texto"),
                ("clinica.nome", "Clínica"),
                ("servidor", "Servidor"),
                ("versao", "Versão"),
                ("aparelho", "Aparelho"),
                ("origem", "Rede"),
                ("id", "Pedido"),
            ];
            (planilha(&c, &v), v.len())
        }
        "uso" => {
            let v = crate::uso::linhas(&casa).await?;
            let c = [
                ("nome", "Clínica"),
                ("plano", "Plano"),
                ("situacao", "Situação"),
                ("pessoas", "Pessoas"),
                ("media", "Pessoas por dia, 30 dias"),
                ("dias", "Dias com uso, em 30"),
                ("pedidos", "Pedidos, 30 dias"),
                ("falhas", "Falhas, 30 dias"),
                ("arquivos_mb", "Arquivos, MB"),
                ("ultima", "Último uso"),
            ];
            (planilha(&c, &v), v.len())
        }
        _ => return Err(Erro::invalido("lista_desconhecida", "Esta lista não sai em planilha.")),
    };
    let mut tx = casa.tx().await?;
    historia(&mut tx, &q, "exportou", None, json!({ "o_que": l.o_que, "linhas": linhas, "filtro": filtro }))
        .await?;
    tx.commit().await?;
    let nome = format!("attachment; filename=\"silvea-{}.csv\"", l.o_que);
    let mut r = texto.into_response();
    r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/csv; charset=utf-8"));
    if let Ok(v) = nome.parse() {
        r.headers_mut().insert(header::CONTENT_DISPOSITION, v);
    }
    Ok(r)
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn planilha_nao_vira_formula() {
        let l = [J(json!({ "a": "=1+1", "b": -3, "c": { "d": "diz \"oi\"" } }))];
        assert_eq!(
            planilha(&[("a", "A"), ("b", "B"), ("c.d", "D"), ("x", "X")], &l),
            "\u{feff}\"A\";\"B\";\"D\";\"X\"\r\n\"'=1+1\";\"-3\";\"diz \"\"oi\"\"\";\"\"\r\n"
        );
    }

    #[test]
    fn acao_e_de_um_assunto_so() {
        let mut l: Vec<&str> = ASSUNTOS.iter().flat_map(|a| a.1.iter().copied()).collect();
        let n = l.len();
        l.sort_unstable();
        l.dedup();
        assert_eq!(l.len(), n);
    }
}
