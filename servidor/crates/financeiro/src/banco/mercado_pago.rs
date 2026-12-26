//! O tradutor do Mercado Pago, que tem API própria (mercadopago.com.br/developers, Orders). A chave é uma só, o Access
//! Token. A Silvea cria a cobrança, pergunta por ela pelo número e a cancela quando a conta fecha de outro jeito.
//!
//! O paciente não vai junto: nem nome, nem documento, nem e-mail. O e-mail que a API exige é o que a gerência escreveu.

use nucleo::saida::{Falha, Method, Url, Veio};
use serde_json::{Value, json};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use super::fala::{Banco, Cobranca, Como, Criada, Entrou, Recusa, centavos, nao, reais, serve_de_codigo};

const CHAVE: Recusa = nao("O Mercado Pago não reconheceu a chave. Copie o Access Token de novo, inteiro.");
const NAO_LE: Recusa = nao(
    "O Mercado Pago criou a cobrança de prova, mas não deixou ler com esta chave. No site dele, crie uma conta de teste \
     de vendedor e use a chave de produção dessa conta.",
);
const EMAIL: Recusa =
    nao("O Mercado Pago não aceitou o e-mail. Use outro da clínica, que não seja o da conta dele.");
const NAO_CRIOU: Recusa =
    nao("O Mercado Pago não criou a cobrança. Confira se a conta dele já tem chave Pix cadastrada.");
pub(super) const DEMORA: &str = "O Mercado Pago aceitou a cobrança e ainda não entregou o código.";
/// Quanto esperar por um código que não veio na primeira resposta. Quem pediu está com a tela aberta.
const ESPERAS_MS: [u64; 3] = [600, 1200, 1800];
const ESTRANHA: Recusa = nao("O Mercado Pago respondeu de um jeito que a Silvea não conhece.");

/// Recusou esta cobrança, e não a conversa: pedir de novo com o mesmo número traria a mesma resposta.
pub(super) fn de_vez(r: &Recusa) -> bool {
    [NAO_CRIOU, EMAIL].contains(r)
}

/// Só a palavra do erro, sem o que veio escrito em volta.
fn motivo(corpo: &[u8]) -> String {
    let j: Value = serde_json::from_slice(corpo).unwrap_or_default();
    let c = [&j["errors"][0]["code"], &j["code"], &j["error"]].into_iter().find_map(Value::as_str);
    c.unwrap_or("sem motivo")
        .chars()
        .filter(|c| c.is_ascii_lowercase() || "_ ".contains(*c))
        .take(60)
        .collect()
}

fn o_codigo(j: &Value) -> Option<String> {
    let c = j["transactions"]["payments"][0]["payment_method"]["qr_code"].as_str()?;
    serve_de_codigo(c).then(|| c.to_owned())
}

fn da_falha(f: Falha) -> Recusa {
    match f {
        Falha::Demorou => nao("O Mercado Pago demorou demais para responder."),
        Falha::Endereco(_) | Falha::Montagem | Falha::Caiu => {
            nao("Não deu para falar com o Mercado Pago agora.")
        }
    }
}

fn do_numero(v: &Veio) -> Recusa {
    match v.status {
        401 | 403 => CHAVE,
        429 => Recusa { espera_s: v.espera_s, ..nao("O Mercado Pago pediu para perguntar menos vezes.") },
        500..=599 => Recusa { espera_s: v.espera_s, ..nao("O Mercado Pago está fora do ar.") },
        _ => ESTRANHA,
    }
}

impl Banco<'_> {
    async fn mp(
        &self,
        metodo: Method,
        resto: &[&str],
        vez: &str,
        corpo: Option<Value>,
    ) -> Result<Veio, Recusa> {
        let mut u: Url = self.s.endereco.parse().map_err(|_| ESTRANHA)?;
        u.path_segments_mut().map_err(|()| ESTRANHA)?.pop_if_empty().extend(["v1", "orders"]).extend(resto);
        let corpo = corpo.map(|c| ("application/json", c.to_string()));
        // A mesma vez mandada de novo devolve a mesma cobrança, e não outra.
        let vez = (!vez.is_empty()).then_some(("x-idempotency-key", vez));
        let quem = Some(format!("Bearer {}", self.s.segredo));
        self.vai(u, metodo, quem, vez, corpo).await?.map_err(da_falha)
    }

    pub(super) async fn mp_cria(&self, c: &Cobranca<'_>) -> Result<Criada, Recusa> {
        let valor = reais(c.valor);
        // Na prova sem dinheiro, estes dois é que fazem o Mercado Pago aprovar sozinho.
        let quem = if self.s.ensaio {
            json!({ "email": "test_payer@testuser.com", "first_name": "APRO" })
        } else {
            json!({ "email": self.s.email })
        };
        let marca = c.id.simple().to_string();
        let corpo = json!({
            "type": "online",
            "processing_mode": "automatic",
            "external_reference": marca,
            "description": format!("Pagamento para {}", c.nome),
            "total_amount": valor,
            "payer": quem,
            "transactions": { "payments": [{
                "amount": valor,
                "payment_method": { "id": "pix", "type": "bank_transfer" },
                "expiration_time": format!("P{}D", c.dias),
            }] },
        });
        let v = self.mp(Method::POST, &[], &marca, Some(corpo)).await?;
        if !v.certo() {
            tracing::warn!(status = v.status, motivo = motivo(&v.corpo), "o Mercado Pago recusou a cobrança");
            let texto = String::from_utf8_lossy(&v.corpo).to_lowercase();
            return Err(match v.status {
                400 | 402 | 403 | 422 if texto.contains("email") => EMAIL,
                400 | 402 | 404 | 409 | 422 => NAO_CRIOU,
                _ => do_numero(&v),
            });
        }
        let j: Value = serde_json::from_slice(&v.corpo).map_err(|_| ESTRANHA)?;
        let numero = j["id"].as_str().filter(|n| so_letras(n)).ok_or(ESTRANHA)?.to_owned();
        let codigo = match o_codigo(&j) {
            Some(c) => Some(c),
            None => self.mp_espera(c.id, &numero).await?,
        };
        Ok(Criada { numero, codigo })
    }

    /// O Mercado Pago pode aceitar a cobrança e fazer o código depois.
    pub(super) async fn mp_espera(&self, id: Uuid, numero: &str) -> Result<Option<String>, Recusa> {
        for ms in ESPERAS_MS {
            tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
            match self.mp_ve(id, numero).await {
                Ok((_, Some(c))) => return Ok(Some(c)),
                Ok((Como::Acabou, None)) => return Err(NAO_CRIOU),
                Ok((Como::Paga(_), None)) => return Ok(None),
                Ok((Como::Aberta, None)) => {}
                Err(r) if r == CHAVE => return Err(NAO_LE),
                Err(r) => return Err(r),
            }
        }
        Ok(None)
    }

    pub(super) async fn mp_como(&self, id: Uuid, numero: &str) -> Result<Como, Recusa> {
        self.mp_ve(id, numero).await.map(|v| v.0)
    }

    /// Como está, e o código, quando já há um.
    pub(super) async fn mp_ve(&self, id: Uuid, numero: &str) -> Result<(Como, Option<String>), Recusa> {
        let v = self.mp(Method::GET, &[numero], "", None).await?;
        if v.status == 404 {
            return Ok((Como::Acabou, None));
        }
        if !v.certo() {
            return Err(do_numero(&v));
        }
        let j = serde_json::from_slice(&v.corpo).map_err(|_| ESTRANHA)?;
        Ok((le(&j, id)?, o_codigo(&j)))
    }

    pub(super) async fn mp_cancela(&self, id: Uuid, numero: &str) -> Result<bool, Recusa> {
        let vez = format!("{}-fim", id.simple());
        let v = self.mp(Method::POST, &[numero, "cancel"], &vez, None).await?;
        match v.status {
            200..=299 | 404 => Ok(true),
            // Paga, ou já cancelada: a próxima pergunta diz qual das duas.
            400 | 409 | 422 => Ok(false),
            _ => Err(do_numero(&v)),
        }
    }

    /// Ler com esta chave, na hora de ligar: há chave de teste que cria e não lê.
    pub(super) async fn mp_prova(&self, id: Uuid, numero: &str) -> Result<(), Recusa> {
        match self.mp_como(id, numero).await {
            Err(r) if r == CHAVE => Err(NAO_LE),
            r => r.map(|_| ()),
        }
    }
}

/// O número entra no endereço da pergunta: nada além de letra, número e traço.
fn so_letras(n: &str) -> bool {
    (1..=80).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn le(j: &Value, id: Uuid) -> Result<Como, Recusa> {
    let marca = id.simple().to_string();
    if j["external_reference"].as_str() != Some(&marca) {
        return Err(ESTRANHA);
    }
    let p = &j["transactions"]["payments"][0];
    let texto = |v: &Value| v.as_str().filter(|t| !t.is_empty()).map(str::to_owned);
    let devolvido = match j["status"].as_str() {
        Some("processed") => j["status_detail"].as_str() == Some("partially_refunded"),
        Some("refunded" | "charged_back") => true,
        Some("canceled" | "failed" | "expired") => return Ok(Como::Acabou),
        Some(_) => return Ok(Como::Aberta),
        None => return Err(ESTRANHA),
    };
    let valor = [&j["total_paid_amount"], &p["paid_amount"], &p["amount"]]
        .into_iter()
        .find_map(|v| centavos(v.as_str()?).filter(|v| *v > 0))
        .ok_or(ESTRANHA)?;
    let quando = texto(&j["last_updated_date"]).and_then(|t| OffsetDateTime::parse(&t, &Rfc3339).ok());
    Ok(Como::Paga(Entrou {
        // O número que o Banco Central deu, quando ele conta. Senão, o do pagamento.
        numero: texto(&p["payment_method"]["e2e_id"])
            .or_else(|| texto(&p["id"]))
            .filter(|n| n.len() <= 64)
            .ok_or(ESTRANHA)?,
        marca,
        valor,
        quando: quando.unwrap_or_else(OffsetDateTime::now_utc),
        devolvido,
    }))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn ordem(id: Uuid, status: &str, detalhe: &str) -> Value {
        json!({ "id": "ORD01", "external_reference": id.simple().to_string(), "status": status, "status_detail": detalhe,
            "total_paid_amount": "150.00", "last_updated_date": "2026-12-21T10:20:31.358Z",
            "transactions": { "payments": [{ "id": "PAY01", "amount": "150.00", "paid_amount": "150.00",
                "payment_method": { "id": "pix", "e2e_id": "E123" } }] } })
    }

    #[test]
    fn so_a_processada_e_dinheiro_na_conta() {
        let id = Uuid::from_u128(7);
        let Como::Paga(e) = le(&ordem(id, "processed", "accredited"), id).unwrap() else { panic!("paga") };
        assert_eq!((e.valor, &*e.numero, e.devolvido), (15_000, "E123", false));
        for (s, d) in
            [("action_required", "waiting_transfer"), ("created", "created"), ("processing", "in_process")]
        {
            assert_eq!(le(&ordem(id, s, d), id).unwrap(), Como::Aberta, "{s}");
        }
        for s in ["canceled", "failed", "expired"] {
            assert_eq!(le(&ordem(id, s, "expired"), id).unwrap(), Como::Acabou, "{s}");
        }
        for (s, d) in
            [("refunded", "refunded"), ("processed", "partially_refunded"), ("charged_back", "settled")]
        {
            assert!(matches!(le(&ordem(id, s, d), id).unwrap(), Como::Paga(e) if e.devolvido), "{s}");
        }
    }

    #[test]
    fn cobranca_de_outro_e_resposta_torta_nao_viram_baixa() {
        let id = Uuid::from_u128(7);
        assert!(le(&ordem(Uuid::from_u128(8), "processed", "accredited"), id).is_err());
        assert!(le(&json!({}), id).is_err());
        let mut sem_valor = ordem(id, "processed", "accredited");
        sem_valor["total_paid_amount"] = Value::Null;
        sem_valor["transactions"]["payments"][0]["paid_amount"] = Value::Null;
        sem_valor["transactions"]["payments"][0]["amount"] = json!(150);
        assert!(le(&sem_valor, id).is_err());
        assert!(so_letras("ORD01-a") && !so_letras("../users/me") && !so_letras(""));
    }
}
