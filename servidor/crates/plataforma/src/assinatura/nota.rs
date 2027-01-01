//! A nota da mensalidade. A clínica diz de quem ela é antes de pagar, e a Silvea vê no painel o que falta emitir no mês e
//! escreve o número. Quem emite é uma pessoa, fora daqui. O CPF e o endereço ficam só nesta tabela: não vão para quem
//! cobra, para o histórico nem para registro.

use axum::{Extension, Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, auditoria,
    erro::{Busca, Caminho, Corpo},
    registros::{ESTADOS, cnpj_certo, cpf_certo},
    sessao::Quem as DaClinica,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use super::rotas::monta;
use crate::{
    Casa,
    clinicas::{historia, medido},
    cobranca::{DoMes, do_mes_ou_hoje, primeiro_dia},
    quem::Cobra,
    recursos::hoje,
};

#[derive(Deserialize)]
pub struct DeQuem {
    documento: String,
    nome: String,
    cep: String,
    endereco: String,
    numero: String,
    complemento: Option<String>,
    bairro: String,
    cidade: String,
    uf: String,
}

fn so(t: &str, serve: fn(&char) -> bool) -> String {
    t.chars().filter(serve).collect::<String>().to_uppercase()
}

/// O que a tela da clínica mostra, ou nulo enquanto falta.
pub(super) async fn da_clinica(banco: &sqlx::PgPool, clinica: Uuid) -> Resposta<Value> {
    let v: Option<J<Value>> = sqlx::query_scalar(
        "select to_jsonb(n) - 'clinica_id' - 'mudou_em' - 'versao' from assinatura_notas n where clinica_id = $1",
    )
    .bind(clinica)
    .fetch_optional(banco)
    .await?;
    Ok(v.map_or(Value::Null, |v| v.0))
}

/// `PUT /assinatura/nota`.
pub async fn guarda(
    State(app): State<App>,
    Extension(casa): Extension<Casa>,
    DaClinica(s): DaClinica,
    Corpo(n): Corpo<DeQuem>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let documento = so(&n.documento, |c| c.is_ascii_alphanumeric());
    let certo = if documento.len() == 11 { cpf_certo(&documento) } else { cnpj_certo(&documento) };
    if !certo {
        return Err(Erro::invalido("documento_invalido", "Confira o CPF ou o CNPJ: algum número não bate."));
    }
    let cep = so(&n.cep, |c| c.is_ascii_digit());
    if cep.len() != 8 {
        return Err(Erro::invalido("cep_invalido", "O CEP tem 8 números."));
    }
    let uf = n.uf.trim().to_uppercase();
    if !ESTADOS.iter().any(|e| e.0 == uf) {
        return Err(Erro::invalido("uf_invalida", "Escolha o estado da lista."));
    }
    let complemento = n.complemento.as_deref().map(str::trim).filter(|c| !c.is_empty());
    sqlx::query(
        "insert into assinatura_notas as a (clinica_id, documento, nome, cep, endereco, numero, complemento, bairro, cidade, uf) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) on conflict (clinica_id) do update set documento = $2, nome = $3, cep = $4, \
           endereco = $5, numero = $6, complemento = $7, bairro = $8, cidade = $9, uf = $10, mudou_em = now(), versao = a.versao + 1",
    )
    .bind(s.clinica.id)
    .bind(&documento)
    .bind(medido(&n.nome, 2, 150, "Nome na nota")?)
    .bind(&cep)
    .bind(medido(&n.endereco, 2, 150, "Rua")?)
    .bind(medido(&n.numero, 1, 20, "Número")?)
    .bind(complemento.map(|c| medido(c, 1, 80, "Complemento")).transpose()?)
    .bind(medido(&n.bairro, 2, 80, "Bairro")?)
    .bind(medido(&n.cidade, 2, 80, "Cidade")?)
    .bind(&uf)
    .execute(&casa.banco)
    .await?;
    let mut tx = app.tx(&s).await?;
    auditoria::registra(&mut tx, &s, "disse_da_nota", "assinatura", Some(s.clinica.id), None).await?;
    tx.commit().await?;
    Ok(Json(monta(&casa, &s).await?))
}

/// `GET /plataforma/notas?mes=AAAA-MM`: o que entrou no mês e de quem é a nota. Tem CPF: só o dono e o financeiro.
pub async fn do_mes(State(casa): State<Casa>, _q: Cobra, Busca(f): Busca<DoMes>) -> Resposta<Json<Value>> {
    let mes = do_mes_ou_hoje(f.mes.as_deref())?;
    let itens: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(x order by array_position(array['cancelar', 'falta', 'sem_dados'], x.estado) nulls last, x.em, x.nome), '[]') from ( \
           select c.id, c.nome, f.valor, f.em, f.nota_numero as numero, f.nota_em, f.nota_valor, f.nota_cancelada_em, \
             to_jsonb(n) - 'clinica_id' - 'mudou_em' - 'versao' as de, \
             case when f.nota_numero is null then case when n.clinica_id is null then 'sem_dados' else 'falta' end \
               when f.nota_cancelada_em is not null then 'cancelada' \
               when f.situacao <> 'paga' or f.valor <> f.nota_valor then 'cancelar' else 'emitida' end as estado \
           from plataforma_faturas f join clinicas c on c.id = f.clinica_id left join assinatura_notas n on n.clinica_id = f.clinica_id \
           where f.mes = $1 and (f.situacao = 'paga' and f.valor > 0 or f.nota_numero is not null)) x",
    )
    .bind(mes)
    .fetch_one(&casa.banco)
    .await?;
    Ok(Json(json!({ "mes": mes.to_string(), "itens": itens })))
}

#[derive(Deserialize)]
pub struct Emitida {
    /// Em branco tira o que foi escrito errado.
    numero: String,
    /// A nota que existia foi cancelada na prefeitura.
    #[serde(default)]
    cancelada: bool,
}

/// `PUT /plataforma/notas/{clinica}/{mes}`: escreve o número da nota que uma pessoa emitiu.
pub async fn escreve(
    State(casa): State<Casa>,
    Cobra(q): Cobra,
    Caminho((clinica, mes)): Caminho<(Uuid, String)>,
    Corpo(e): Corpo<Emitida>,
) -> Resposta<Json<Value>> {
    let dia = primeiro_dia(&mes)?;
    let numero = Some(e.numero.trim()).filter(|n| !n.is_empty()).map(|n| medido(n, 1, 40, "Número da nota"));
    let numero = numero.transpose()?;
    let mut tx = casa.tx().await?;
    let era: Option<Option<String>> = sqlx::query_scalar(
        "with antes as (select nota_numero from plataforma_faturas where clinica_id = $1 and mes = $2 for update) \
         update plataforma_faturas f set nota_numero = $3, nota_em = case when $3::text is null then null when f.nota_numero is distinct from $3 then $4 else f.nota_em end, \
           nota_valor = case when $3::text is null then null when f.nota_numero is distinct from $3 then f.valor else f.nota_valor end, nota_por = $5, \
           nota_cancelada_em = case when $6 and $3::text is not null then $4 end \
         from antes where f.clinica_id = $1 and f.mes = $2 and ($3::text is null or f.nota_numero is not null or f.situacao = 'paga') \
         returning antes.nota_numero",
    )
    .bind(clinica)
    .bind(dia)
    .bind(&numero)
    .bind(hoje())
    .bind(q.id)
    .bind(e.cancelada)
    .fetch_optional(&mut *tx)
    .await?;
    let era = era.ok_or_else(|| {
        Erro::conflito("nao_entrou", "Esta mensalidade não está paga: não há nota a emitir.")
    })?;
    let d = json!({ "mes": dia.to_string(), "de": era, "para": numero, "cancelada": e.cancelada });
    historia(&mut tx, &q, "escreveu_nota", clinica, d).await?;
    tx.commit().await?;
    do_mes(State(casa), Cobra(q), Busca(DoMes { mes: Some(mes) })).await
}
