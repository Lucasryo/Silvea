//! "Cheguei", sem link: a pessoa aponta a câmera para a televisão da sala e diz o primeiro nome e quando nasceu.
//! Do animal, o tutor diz o nome dele e os 4 últimos números do próprio telefone.
//!
//! O código na televisão troca a cada dez minutos, então só quem está na sala avisa. Quem acerta recebe um link de
//! chegada igual ao que a recepção mandaria, e dali em diante vale a porta de sempre, em `documentos`. Quem erra lê
//! sempre a mesma resposta: não dá para descobrir quem tem consulta hoje.

use std::{
    sync::{
        Arc, LazyLock,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::Duration,
};

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Method},
};
use moka::future::Cache;
use nucleo::{
    App, Erro, Resposta,
    chave::Dita,
    clinica::DoEndereco,
    erro::Corpo,
    novo_id,
    sessao::{exige_marca, novo_token},
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::telas::porta_vale;

/// Erros por televisão em dez minutos. Uma sala cheia erra pouco; quem adivinha, muito.
const ERROS: u32 = 30;
static CONTAS: LazyLock<Cache<(Uuid, Uuid), Arc<AtomicU32>>> =
    LazyLock::new(|| Cache::builder().max_capacity(5_000).time_to_live(Duration::from_secs(600)).build());

#[derive(Deserialize)]
pub struct Chega {
    tela: Uuid,
    porta: String,
    nome: String,
    #[serde(flatten)]
    chave: Dita,
}

fn nao_achei() -> Erro {
    Erro::invalido(
        "nao_achei",
        "Não achei consulta para hoje com estes dados. Fale com a recepção, que resolve rápido.",
    )
}

pub async fn chega(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
    Corpo(e): Corpo<Chega>,
) -> Resposta<Json<Value>> {
    exige_marca(&Method::POST, &h)?;
    let (chave, valor) =
        e.chave.le()?.ok_or_else(|| Erro::invalido("pedido_invalido", "O pedido veio incompleto."))?;
    let conta = CONTAS.get_with((c.id, e.tela), async { Arc::default() }).await;
    if conta.fetch_add(1, Relaxed) >= ERROS {
        return Err(Erro::MuitasTentativas { segundos: 600 });
    }
    let nome = e.nome.split_whitespace().next().unwrap_or("").to_owned();
    let mut tx = app.tx_da_clinica(c.id).await?;
    let tela: Option<(Vec<u8>, Uuid, OffsetDateTime)> = sqlx::query_as(
        "select segredo_hash, ligada_por, now() from telas_sala \
         where id = $1 and ligada_em is not null and desligada_em is null",
    )
    .bind(e.tela)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((resumo, por, agora)) = tela else { return Err(nao_achei()) };
    if !porta_vale(&resumo, &e.porta, agora.unix_timestamp()) {
        conta.fetch_sub(1, Relaxed);
        return Err(Erro::invalido(
            "porta_velha",
            "Este código já trocou. Aponte a câmera de novo para a tela.",
        ));
    }
    // O próximo horário de hoje de quem tem este primeiro nome e esta chave. Duas pessoas iguais: a recepção resolve.
    let achei: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "select distinct on (c.paciente_id) c.paciente_id, c.id from compromissos c join pacientes p on p.id = c.paciente_id \
             cross join lateral chave_do_paciente(p.id) k \
         where c.inicio >= date_trunc('day', now() at time zone $1) at time zone $1 \
             and c.inicio < (date_trunc('day', now() at time zone $1) + interval '1 day') at time zone $1 \
             and c.situacao in ('marcado', 'confirmado', 'chegou') and k.chave = $2 and k.valor = $4 \
             and sem_acento($3) in (sem_acento(split_part(p.nome, ' ', 1)), sem_acento(split_part(p.nome_social, ' ', 1))) \
         order by c.paciente_id, c.situacao = 'chegou', c.inicio limit 2",
    )
    .bind(&c.fuso)
    .bind(chave)
    .bind(&nome)
    .bind(valor)
    .fetch_all(&mut *tx)
    .await?;
    let [(paciente, compromisso)] = achei[..] else { return Err(nao_achei()) };
    conta.fetch_sub(1, Relaxed);
    let (link, resumo) = novo_token()?;
    sqlx::query("select 1 from pacientes where id = $1 for no key update")
        .bind(paciente)
        .execute(&mut *tx)
        .await?;
    sqlx::query("update links set encerrado_em = now() where assunto = 'chegada' and assunto_id = $1 and encerrado_em is null and not por_email")
        .bind(compromisso)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "insert into auditoria (clinica_id, id, acao, alvo, alvo_id, detalhe) \
         values ($1, $2, 'chegou_pela_tela', 'compromisso', $3, jsonb_build_object('tela', $4::uuid))",
    )
    .bind(c.id)
    .bind(novo_id())
    .bind(compromisso)
    .bind(e.tela)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "insert into links (clinica_id, token_hash, paciente_id, assunto, assunto_id, expira_em, criado_por) \
         values ($1, $2, $3, 'chegada', $4, (date_trunc('day', now() at time zone $6) + interval '1 day') at time zone $6, $5)",
    )
    .bind(c.id)
    .bind(resumo.as_slice())
    .bind(paciente)
    .bind(compromisso)
    .bind(por)
    .bind(&c.fuso)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "link": link })))
}
