//! Assinar vários de uma vez: a fila do fim do dia. A pessoa conferiu a lista na tela, e cada item leva a versão que
//! ela viu. Um PIN abre o certificado uma vez, e cada papel é assinado sozinho: um que falha não segura os outros.

use assinatura::Caneta;
use axum::{Json, extract::State};
use clinico::assinar::{self, Ciente};
use nucleo::{App, Erro, Permissao, Resposta, erro::Corpo, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::documentos;

const MAIOR: usize = 30;

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Tipo {
    Receita,
    Infusao,
    Documento,
}

#[derive(Deserialize)]
struct Item {
    tipo: Tipo,
    id: Uuid,
    versao: i32,
    #[serde(default)]
    cientes: Vec<Ciente>,
    #[serde(default)]
    cid_autorizado: bool,
}

#[derive(Deserialize)]
pub struct Lote {
    pin: String,
    itens: Vec<Item>,
}

/// `POST /assinar-lote`
pub async fn assina(State(app): State<App>, Quem(s): Quem, Corpo(e): Corpo<Lote>) -> Resposta<Json<Value>> {
    s.exige(Permissao::Prescrever)?;
    s.exige_profissional()?;
    if e.itens.is_empty() || e.itens.len() > MAIOR {
        return Err(Erro::invalido("pedido_invalido", format!("Escolha de 1 a {MAIOR} para assinar.")));
    }
    app.exige_pin(&s, &e.pin).await?;
    let caneta = Caneta::da_pessoa(&app, &s, &e.pin).await?;
    let mut itens = Vec::with_capacity(e.itens.len());
    for i in &e.itens {
        let r = match i.tipo {
            Tipo::Receita => assinar::assina_receita(&app, &s, i.id, i.versao, &i.cientes, &caneta).await,
            Tipo::Infusao => assinar::assina_infusao(&app, &s, i.id, i.versao, &i.cientes, &caneta).await,
            Tipo::Documento => {
                Box::pin(documentos::emite_com(&app, &s, i.id, i.versao, i.cid_autorizado, &caneta))
                    .await
                    .map(drop)
            }
        };
        let mut v = json!({ "tipo": i.tipo, "id": i.id, "assinado": r.is_ok() });
        match r {
            Ok(()) => {}
            // Defeito nosso não é recado para a pessoa, e o resto da fila provavelmente cairia igual.
            Err(e @ (Erro::Banco(_) | Erro::Interno(_))) if itens.is_empty() => return Err(e),
            Err(e) => v["erro"] = recado(&e),
        }
        itens.push(v);
    }
    Ok(Json(json!({ "digital": caneta.digital(), "aviso_certificado": caneta.aviso, "itens": itens })))
}

fn recado(e: &Erro) -> Value {
    match e {
        Erro::Invalido { codigo, mensagem } | Erro::Conflito { codigo, mensagem } => {
            json!({ "codigo": codigo, "mensagem": mensagem })
        }
        Erro::VersaoAntiga => {
            json!({ "codigo": "versao_antiga", "mensagem": "Mudou depois que você conferiu. Abra de novo." })
        }
        Erro::NaoEncontrado => json!({ "codigo": "nao_encontrado", "mensagem": "Não achamos este papel." }),
        Erro::SemAcesso | Erro::ModuloDesligado => {
            json!({ "codigo": "sem_acesso", "mensagem": "Este papel não é seu para assinar." })
        }
        e => {
            tracing::error!(erro = %e, "papel do lote não saiu");
            json!({ "codigo": "erro", "mensagem": "Não saiu agora. Tente este de novo." })
        }
    }
}
