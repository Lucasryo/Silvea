//! A conta da Silvea no fornecedor de pagamento, como o painel guardou.

use nucleo::{Erro, Resposta};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as J;

use crate::Casa;

/// O assunto do segredo no cofre.
pub const SEGREDO: &str = "provedor/cobranca";

/// O que fica à vista de quem cuida do painel.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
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
