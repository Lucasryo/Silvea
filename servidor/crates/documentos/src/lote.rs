//! Assinar vários de uma vez: a fila do fim do dia. A pessoa conferiu a lista na tela, e cada item leva a versão que
//! ela viu. Um PIN abre o certificado uma vez, e cada papel é assinado sozinho: um que falha não segura os outros.
//!
//! Anda por partes. Passou do tempo de uma, responde o que saiu e diz de cada um dos outros que ainda falta: a tela mostra
//! quantos já foram e pede o resto, com o mesmo PIN. O que foi assinado fica assinado, aconteça o que acontecer depois.

use std::time::{Duration, Instant};

use assinatura::Caneta;
use axum::{Json, extract::State};
use clinico::assinar::{self, Ciente};
use nucleo::{App, Erro, Permissao, Resposta, erro::Corpo, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::documentos;

const MAIOR: usize = 30;
/// Depois disto nenhum papel começa. O que já começou termina: com o certificado em nuvem, pode levar mais meio minuto.
const PARTE: Duration = Duration::from_secs(4);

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

/// `GET /para-assinar`: o que esta pessoa começou e ainda não assinou, do mais antigo. Não depende do módulo: papel
/// esquecido aparece em qualquer plano, e quem não assina em lote abre um por um.
pub async fn fila(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::Prescrever)?;
    let eu = s.exige_profissional()?;
    let mut tx = app.tx(&s).await?;
    // O nome do que está dentro ajuda a reconhecer o papel sem abrir. Rascunho vazio não é para assinar, nem o de
    // atendimento marcado como paciente errado.
    let mut itens: Vec<Value> = sqlx::query_scalar(
        "with f as ( \
           select 'receita' as tipo, id, paciente_id, criada_em as quando, versao, case when cuidado then 'Prescrição' else 'Receita' end as titulo, \
             (select string_agg(i.x->>'nome', ', ' order by i.n) from jsonb_array_elements(itens) with ordinality i(x, n) \
               where i.n <= 3) as dentro, itens, cuidado \
             from receitas where situacao = 'rascunho' and profissional_id = $1 and itens <> '[]' \
               and not exists (select from atendimentos t where t.id = atendimento_id and t.enganado_em is not null) \
           union all \
           select 'infusao', id, paciente_id, criada_em, versao, 'Folha de infusão', indicacao, null, null \
             from infusoes where situacao = 'rascunho' and profissional_id = $1 and itens <> '[]' \
           union all \
           select 'documento', id, paciente_id, criado_em, versao, titulo, null, null, null \
             from documentos where situacao = 'rascunho' and profissional_id = $1 and assina in ('profissional', 'os_dois') \
               and not exists (select from atendimentos t where t.id = atendimento_id and t.enganado_em is not null)) \
         select jsonb_build_object('tipo', f.tipo, 'id', f.id, 'versao', f.versao, 'titulo', f.titulo, 'dentro', f.dentro, \
           'saem', f.itens, 'cuidado', f.cuidado, 'quando', f.quando, 'paciente', jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome))) \
         from f join pacientes p on p.id = f.paciente_id order by f.quando, f.id limit 30",
    )
    .bind(eu)
    .fetch_all(&mut *tx)
    .await?;
    let id = |v: &Value| v["id"].as_str().and_then(|i| i.parse::<Uuid>().ok());
    let receitas: Vec<Uuid> = itens.iter().filter(|v| v["tipo"] == "receita").filter_map(id).collect();
    let faltam = assinar::trechos_das_receitas(&app, &s, &mut tx, &receitas).await?;
    tx.commit().await?;
    // O que o texto da consulta diz e ninguém respondeu: esta não entra no lote.
    for v in &mut itens {
        if let Some(f) = id(v).and_then(|i| faltam.get(&i)) {
            v["faltam"] = json!(f);
        }
    }
    // Um PIN assina vários: a lista mostra de cada receita a frase que o papel leva.
    for v in &mut itens {
        let cuidado = v["cuidado"] == true;
        v["saem"] = json!(clinico::papel::linhas(v["saem"].take(), cuidado));
        v.as_object_mut().map(|o| o.remove("cuidado"));
    }
    Ok(Json(json!({ "itens": itens })))
}

/// `POST /assinar-lote`
pub async fn assina(State(app): State<App>, Quem(s): Quem, Corpo(e): Corpo<Lote>) -> Resposta<Json<Value>> {
    s.exige(Permissao::Prescrever)?;
    s.exige_profissional()?;
    app.exige_modulo(&s, "assinar_lote").await?;
    if e.itens.is_empty() || e.itens.len() > MAIOR {
        return Err(Erro::invalido("pedido_invalido", format!("Escolha de 1 a {MAIOR} para assinar.")));
    }
    app.exige_pin(&s, &e.pin).await?;
    let caneta = Caneta::da_pessoa(&app, &s, &e.pin).await?;
    let comeco = Instant::now();
    let mut itens = Vec::with_capacity(e.itens.len());
    for i in &e.itens {
        let adiado = caneta.parou().map(|e| recado(&e)).or_else(|| {
            (!itens.is_empty() && comeco.elapsed() > PARTE)
                .then(|| json!({ "codigo": "falta", "mensagem": "Este ainda não saiu. Assine de novo para terminar." }))
        });
        if let Some(erro) = adiado {
            itens.push(json!({ "tipo": i.tipo, "id": i.id, "assinado": false, "erro": erro }));
            continue;
        }
        let r = match i.tipo {
            Tipo::Receita => assinar::assina_receita(&app, &s, i.id, i.versao, &i.cientes, &caneta).await,
            Tipo::Infusao => {
                assinar::assina_infusao(&app, &s, i.id, i.versao, &i.cientes, &caneta).await.map(|()| false)
            }
            Tipo::Documento => {
                Box::pin(documentos::emite_com(&app, &s, i.id, i.versao, i.cid_autorizado, &caneta))
                    .await
                    .map(|_| false)
            }
        };
        let mut v = json!({ "tipo": i.tipo, "id": i.id, "assinado": r.is_ok() });
        match r {
            Ok(false) => {}
            // Com certificado ou sem, esta a pessoa ainda imprime e assina à mão.
            Ok(true) => v["em_papel"] = json!(true),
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
