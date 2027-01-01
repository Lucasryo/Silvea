//! A conta da Silvea no fornecedor de pagamento, como o painel guardou.

use axum::{Json, extract::State};
use nucleo::{Erro, Resposta, banco::Tx, erro::Corpo};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as J;

use super::stripe;
use crate::{Casa, clinicas::historia, quem::Manda};

/// O assunto do segredo no cofre.
pub const SEGREDO: &str = "provedor/cobranca";

/// O que fica à vista de quem cuida do painel.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Campos {
    /// Só em máquina de quem desenvolve: o fornecedor de mentira. No ar ele não vale, mesmo escrito aqui.
    pub endereco: Option<String>,
}

/// O que fica no cofre.
#[derive(Clone, Serialize, Deserialize)]
pub struct Segredos {
    pub chave: String,
    /// Confere que o aviso veio mesmo do fornecedor.
    pub aviso: String,
}

#[derive(Clone)]
pub struct Conta {
    /// Sem barra no fim.
    pub endereco: String,
    pub segredos: Segredos,
}

const NO_AR: &str = "https://api.stripe.com";

/// A conta, se a cobrança está ligada no painel.
pub async fn conta(casa: &Casa) -> Resposta<Option<Conta>> {
    let l: Option<(J<Campos>, Vec<u8>)> =
        sqlx::query_as("select campos, segredo from plataforma_provedores where id = 'cobranca' and ligado")
            .fetch_optional(&casa.banco)
            .await?;
    let Some((J(campos), fechado)) = l else { return Ok(None) };
    let claro = casa.app.cofre()?.abre(SEGREDO, &fechado)?;
    let segredos =
        serde_json::from_slice(&claro).map_err(|_| Erro::Interno("a chave da cobrança não abriu".into()))?;
    let de_mentira = campos.endereco.filter(|_| !casa.app.config.cookie_seguro);
    let endereco = de_mentira.unwrap_or_else(|| NO_AR.into()).trim_end_matches('/').to_owned();
    Ok(Some(Conta { endereco, segredos }))
}

/// O que o painel mostra: quando foi a última conversa, e o que o fornecedor respondeu quando não deu certo. A página
/// aberta pergunta a cada poucos segundos: sem novidade, uma escrita por minuto basta.
pub async fn anota(casa: &Casa, erro: Option<&str>) -> Resposta<()> {
    sqlx::query(
        "update plataforma_provedores set usado_em = now(), ultimo_erro = left($1, 200) where id = 'cobranca' \
           and (ultimo_erro is distinct from left($1, 200) or usado_em is null or usado_em < now() - interval '1 minute')",
    )
    .bind(erro)
    .execute(&casa.banco)
    .await?;
    Ok(())
}

fn da_teste(chave: &str) -> bool {
    chave.contains("_test_")
}

/// O endereço que se cadastra no fornecedor, para ele avisar cada pagamento.
fn avisos_em(casa: &Casa) -> String {
    let c = &casa.app.config;
    if c.cookie_seguro {
        format!("https://abrir.{}/chega/cobranca/stripe", c.dominio_base)
    } else {
        format!("http://abrir.{}:{}/chega/cobranca/stripe", c.dominio_base, c.porta)
    }
}

async fn le(casa: &Casa, tx: &mut Tx) -> Resposta<Value> {
    let avisos = avisos_em(casa);
    let v: Option<J<Value>> = sqlx::query_scalar(
        "select jsonb_build_object('ligado', ligado, 'final', final, 'teste', campos -> 'teste', 'endereco', campos -> 'endereco', \
            'mudou_em', mudou_em, 'versao', versao, 'usado_em', usado_em, 'ultimo_erro', ultimo_erro) \
         from plataforma_provedores where id = 'cobranca'",
    )
    .fetch_optional(&mut **tx)
    .await?;
    let mut v = v.map_or_else(
        || {
            json!({ "ligado": false, "final": null, "teste": null, "endereco": null, "mudou_em": null, "versao": 0,
                "usado_em": null, "ultimo_erro": null })
        },
        |v| v.0,
    );
    v["id"] = "cobranca".into();
    v["avisos_em"] = avisos.into();
    Ok(v)
}

/// `GET /plataforma/provedores/cobranca`.
pub async fn ve(State(casa): State<Casa>, Manda(_): Manda) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let v = le(&casa, &mut tx).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Mudar {
    /// Zero quando ainda não havia nada.
    versao: i32,
    ligado: bool,
    /// Em branco mantém o de antes, nos dois.
    chave: Option<String>,
    aviso: Option<String>,
    endereco: Option<String>,
}

fn segredo_serve(s: &str, comecos: &[&str]) -> bool {
    (16..=400).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && comecos.iter().any(|c| s.starts_with(c))
}

/// `PUT /plataforma/provedores/cobranca`. Desligar apaga a chave; com clínica assinando, não desliga: o fornecedor
/// continuaria cobrando sem ninguém aqui saber.
pub async fn muda(
    State(casa): State<Casa>,
    Manda(q): Manda,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    let limpo = |t: Option<String>| t.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty() && m.ligado);
    let (chave, aviso) = (limpo(m.chave.clone()), limpo(m.aviso.clone()));
    if chave.as_deref().is_some_and(|c| !segredo_serve(c, &["sk_live_", "rk_live_", "sk_test_", "rk_test_"]))
    {
        return Err(Erro::invalido(
            "chave_invalida",
            "Esta não parece a chave secreta. Ela começa com sk_ ou rk_.",
        ));
    }
    // Com a chave de teste, um cartão de mentira viraria clínica paga de verdade.
    if casa.app.config.cookie_seguro && chave.as_deref().is_some_and(da_teste) {
        return Err(Erro::invalido(
            "chave_de_teste",
            "Esta chave é de teste. Aqui só vale a que cobra de verdade.",
        ));
    }
    if aviso.as_deref().is_some_and(|a| !segredo_serve(a, &["whsec_"])) {
        return Err(Erro::invalido(
            "segredo_invalido",
            "Este não parece o segredo dos avisos. Ele começa com whsec_.",
        ));
    }
    let mut tx = casa.tx().await?;
    let antes = le(&casa, &mut tx).await?;
    let guardado: Option<Vec<u8>> =
        sqlx::query_scalar("select segredo from plataforma_provedores where id = 'cobranca'")
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
    let velhos: Option<Segredos> = guardado
        .map(|g| casa.app.cofre()?.abre(SEGREDO, &g))
        .transpose()?
        .and_then(|c| serde_json::from_slice(&c).ok());
    let novos = if m.ligado {
        let falta =
            || Erro::invalido("falta_segredo", "Cole a chave e o segredo dos avisos que o fornecedor deu.");
        let (vc, va) = velhos.map_or((None, None), |v| (Some(v.chave), Some(v.aviso)));
        Some(Segredos { chave: chave.or(vc).ok_or_else(falta)?, aviso: aviso.or(va).ok_or_else(falta)? })
    } else {
        let assinam: bool = sqlx::query_scalar(
            "select exists (select from assinaturas where situacao in ('marcada', 'ativa', 'atrasada')) \
                 or exists (select from assinatura_tentativas where situacao = 'aberta')",
        )
        .fetch_one(&mut *tx)
        .await?;
        if assinam {
            return Err(Erro::conflito(
                "tem_assinatura",
                "Há clínica assinando ou com o pagamento aberto. Pare de cobrar cada uma antes de desligar.",
            ));
        }
        None
    };
    let endereco = m.endereco.map(|e| e.trim().to_owned()).filter(|e| !e.is_empty());
    let endereco = endereco.or_else(|| antes["endereco"].as_str().map(str::to_owned));
    let endereco = endereco.filter(|_| !casa.app.config.cookie_seguro);
    if endereco.as_deref().is_some_and(|e| nucleo::saida::le_endereco(e, true).is_err()) {
        return Err(Erro::invalido("endereco_invalido", "Confira o endereço."));
    }
    let fim = novos.as_ref().map(|n| n.chave[n.chave.len().saturating_sub(4)..].to_owned());
    let teste = novos.as_ref().map(|n| da_teste(&n.chave));
    let fechado = novos
        .as_ref()
        .map(|n| casa.app.cofre()?.fecha(SEGREDO, json!(n).to_string().as_bytes()))
        .transpose()?;
    // A linha vazia vem antes: o banco confere a linha nova inteira mesmo quando ela só ia mudar a que existe.
    if m.versao == 0 {
        sqlx::query(
            "insert into plataforma_provedores (id, versao) values ('cobranca', 0) on conflict do nothing",
        )
        .execute(&mut *tx)
        .await?;
    }
    let mudou = sqlx::query(
        "update plataforma_provedores set ligado = $2, campos = $3, segredo = $4, final = $5, ultimo_erro = null, mudou_em = now(), \
           versao = versao + 1 where id = 'cobranca' and versao = $1",
    )
    .bind(m.versao)
    .bind(m.ligado)
    .bind(json!({ "endereco": endereco, "teste": teste }))
    .bind(fechado)
    .bind(fim)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let trocou =
        m.chave.is_some_and(|c| !c.trim().is_empty()) || m.aviso.is_some_and(|a| !a.trim().is_empty());
    let d = json!({ "qual": "cobranca", "ligado": m.ligado, "trocou_segredo": trocou && m.ligado });
    historia(&mut tx, &q, "mudou_provedor", None, d).await?;
    let v = le(&casa, &mut tx).await?;
    tx.commit().await?;
    Ok(Json(v))
}

/// `POST /plataforma/provedores/cobranca/provar`: a chave serve? Não cobra nem muda nada lá.
pub async fn prova(State(casa): State<Casa>, Manda(_): Manda) -> Resposta<Json<Value>> {
    let c = conta(&casa).await?;
    let c = c.ok_or_else(|| Erro::conflito("cobranca_desligada", "Ligue a cobrança antes de provar."))?;
    // No computador de quem desenvolve, com a chave de teste, os avisos vêm por um túnel, e não há o que conferir lá.
    let avisos = avisos_em(&casa);
    let confere = casa.app.config.cookie_seguro || !da_teste(&c.segredos.chave);
    let erro = stripe::prova(&casa.app, &c, confere.then_some(avisos.as_str())).await.err().map(|e| e.porque);
    anota(&casa, erro.as_deref()).await?;
    Ok(Json(json!({ "chegou": erro.is_none(), "erro": erro })))
}
