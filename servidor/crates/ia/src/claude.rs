//! O fornecedor de verdade. É o único arquivo que conhece a biblioteca dele.

use std::time::Duration;

use anthropic::{
    ApiErrorKind, CallError, Client, ClientBuilder,
    types::beta::messages::{
        BetaEffortLevel, BetaFallbacksParam, BetaJsonOutputFormat, BetaMessageParam, BetaOutputConfig,
        BetaStopReason, MessageCreateParams,
    },
};
use futures_util::future::BoxFuture;

use crate::porta::{Cabeca, Falha, Pergunta, Respondeu};

pub struct Claude {
    cliente: Client,
    modelo: String,
}

impl Claude {
    /// `modelo` vem da configuração, sem padrão no código: quem instala escolhe e sabe o preço.
    ///
    /// # Errors
    /// Quando a chave ou o endereço não servem.
    pub fn novo(chave: String, modelo: String) -> Result<Self, String> {
        let cliente = ClientBuilder::from_env()
            .api_key(chave)
            .timeout(Duration::from_secs(90))
            .max_retries(1)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { cliente, modelo })
    }
}

impl Cabeca for Claude {
    fn responde(&self, p: Pergunta) -> BoxFuture<'_, Result<Respondeu, Falha>> {
        Box::pin(async move {
            let pedido =
                MessageCreateParams::new(self.modelo.as_str(), [BetaMessageParam::user(p.material)], 16_000)
                    .system(p.sistema)
                    // Organizar e escolher não pedem raciocínio longo, e a pessoa está esperando com o paciente na frente.
                    .output_config(
                        BetaOutputConfig::new()
                            .effort(BetaEffortLevel::Low)
                            .format(BetaJsonOutputFormat::new(p.formato)),
                    )
                    // Recusa por engano acontece com assunto de saúde: outro modelo do mesmo fornecedor responde no lugar.
                    .add_beta("server-side-fallback-2026-07-01")
                    .fallbacks(BetaFallbacksParam::Default);
            let m = self.cliente.beta().messages().create(pedido).await.map_err(|e| falha(&e))?;
            match m.stop_reason {
                Some(BetaStopReason::EndTurn) => {}
                Some(BetaStopReason::Refusal) => return Err(Falha::Recusou),
                _ => return Err(Falha::Torto),
            }
            Ok(Respondeu {
                valor: serde_json::from_str(&m.text()).map_err(|_| Falha::Torto)?,
                entrada: i32::try_from(m.usage.input_tokens).unwrap_or(i32::MAX),
                saida: i32::try_from(m.usage.output_tokens).unwrap_or(i32::MAX),
            })
        })
    }
}

/// O registro leva só o tipo do erro: a mensagem do fornecedor pode repetir o que foi mandado.
fn falha(e: &CallError) -> Falha {
    let f = match e {
        CallError::Api(a) => match a.kind() {
            ApiErrorKind::RateLimit | ApiErrorKind::Overloaded => Falha::Ocupado,
            _ => Falha::Fora,
        },
        CallError::Timeout(_) => Falha::Ocupado,
        _ => Falha::Fora,
    };
    let tipo = match e {
        CallError::Api(a) => format!("{:?}", a.kind()),
        CallError::Timeout(_) => "demorou".into(),
        _ => "sem conexão".into(),
    };
    tracing::error!(tipo, "a IA não respondeu");
    f
}
