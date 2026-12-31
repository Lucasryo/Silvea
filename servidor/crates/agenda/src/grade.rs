//! `GET /agenda`, a rota mais pedida. A resposta pronta fica em memória até algo mudar na clínica.
//!
//! Cada clínica tem uma vez, um número que troca a cada mudança. A resposta é guardada com a vez que valia
//! antes de ler o banco. Mudou no meio da leitura, a vez troca, e o que foi lido fica com uma chave que
//! ninguém mais pede: resposta velha nunca passa por nova.

use std::{
    convert::Infallible,
    hash::{DefaultHasher, Hash, Hasher},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use axum::{
    Extension,
    body::{Body, Bytes},
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::stream;
use moka::future::Cache;
use nucleo::{App, Erro, Permissao, Resposta, Sessao, erro::Busca, eventos::Aviso, sessao::Quem};
use serde::Deserialize;
use time::OffsetDateTime;
use tokio::sync::broadcast::{Receiver, error::TryRecvError};
use uuid::Uuid;

use crate::tipos::{Compromisso, Dia, Hora, colunas};

/// Rede de segurança para mudança feita fora do sistema, que não avisa.
const VALIDADE: Duration = Duration::from_secs(15);
const TAMANHO: u64 = 32 << 20;

struct Casa {
    avisos: Mutex<Receiver<Aviso>>,
    vez: AtomicU64,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Chave {
    clinica: Uuid,
    vez: u64,
    de: Dia,
    ate: Dia,
}

struct Pronta {
    etag: HeaderValue,
    /// O corpo sem o começo: `agora` muda a cada pedido e entra na saída.
    resto: Bytes,
}

pub struct Memoria {
    /// Único no servidor: clínica que saiu da memória e voltou não repete vez antiga.
    conta: AtomicU64,
    casas: Cache<Uuid, Arc<Casa>>,
    prontas: Cache<Chave, Arc<Pronta>>,
}

impl Default for Memoria {
    fn default() -> Self {
        Self {
            conta: AtomicU64::new(1),
            casas: Cache::builder().max_capacity(10_000).time_to_idle(Duration::from_secs(60)).build(),
            prontas: Cache::builder()
                .max_capacity(TAMANHO)
                .weigher(|_, p: &Arc<Pronta>| u32::try_from(p.resto.len() + 256).unwrap_or(u32::MAX))
                .time_to_live(VALIDADE)
                .build(),
        }
    }
}

impl Memoria {
    fn nova_vez(&self) -> u64 {
        self.conta.fetch_add(1, Ordering::Relaxed)
    }

    /// A vez da clínica agora. Lê os avisos que chegaram desde a última pergunta, sem tarefa ligada à toa.
    async fn vez(&self, app: &App, clinica: Uuid) -> u64 {
        let casa = self
            .casas
            .get_with(clinica, async {
                Arc::new(Casa {
                    avisos: Mutex::new(app.eventos.escuta(clinica)),
                    vez: AtomicU64::new(self.nova_vez()),
                })
            })
            .await;
        let mut avisos = casa.avisos.lock().unwrap_or_else(PoisonError::into_inner);
        let mut mudou = false;
        loop {
            match avisos.try_recv() {
                Ok(Aviso::Mudou(e)) => {
                    mudou |= matches!(e.tipo.as_str(), "compromisso" | "bloqueio" | "paciente");
                }
                Ok(Aviso::Esqueca | Aviso::Recarregue(_)) | Err(TryRecvError::Lagged(_)) => mudou = true,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Closed) => {
                    *avisos = app.eventos.escuta(clinica);
                    mudou = true;
                }
            }
        }
        if mudou {
            casa.vez.store(self.nova_vez(), Ordering::Release);
        }
        casa.vez.load(Ordering::Acquire)
    }

    /// Quem mudou vê a mudança no pedido seguinte, sem esperar o aviso dar a volta pelo banco.
    pub async fn esquece(&self, clinica: Uuid) {
        if let Some(c) = self.casas.get(&clinica).await {
            c.vez.store(self.nova_vez(), Ordering::Release);
        }
    }

    async fn pronta(&self, app: &App, s: &Sessao, de: Dia, ate: Dia) -> Resposta<Arc<Pronta>> {
        let vez = self.vez(app, s.clinica.id).await;
        // Muitas telas pedindo juntas esperam a mesma leitura.
        self.prontas
            .try_get_with(Chave { clinica: s.clinica.id, vez, de, ate }, le(app, s, de, ate))
            .await
            .map_err(|e| repassa(&e))
    }
}

/// O erro é de todas as telas que esperavam, e o original não se copia.
pub fn repassa(e: &Erro) -> Erro {
    match e {
        Erro::Cheio | Erro::Banco(sqlx::Error::PoolTimedOut) => Erro::Cheio,
        // Sem o texto do banco, que pode citar dado de paciente.
        Erro::Banco(sqlx::Error::Database(d)) => {
            Erro::Interno(format!("leitura dividida: banco {:?}", d.code()))
        }
        _ => Erro::Interno("leitura dividida falhou".into()),
    }
}

async fn le(app: &App, s: &Sessao, de: Dia, ate: Dia) -> Resposta<Arc<Pronta>> {
    let mut tx = app.tx(s).await?;
    // Compromisso tem até 12 horas: o que começou antes e ainda corre entra, e o índice por início serve.
    let compromissos: Vec<Compromisso> = sqlx::query_as(concat!(
        "select ",
        colunas!(),
        " from compromissos c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
          where c.inicio > ($1::date::timestamp at time zone $3) - interval '12 hours' \
            and c.inicio < (($2::date + 1)::timestamp at time zone $3) \
            and c.fim > ($1::date::timestamp at time zone $3) \
          order by c.inicio, c.id"
    ))
    .bind(de)
    .bind(ate)
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    let mut donos: Vec<Uuid> = compromissos.iter().map(|c| c.profissional_id).collect();
    donos.sort_unstable();
    donos.dedup();
    // Quem saiu da clínica continua na tela enquanto tiver gente marcada: senão o horário some da vista.
    let base: String = sqlx::query_scalar(
        "select json_build_object( \
           'profissionais', (select coalesce(json_agg(json_build_object('id', d.id, 'nome', d.nome, 'curto', d.curto, \
                'sala_id', d.sala_id, 'usuario_id', d.usuario_id, \
                'tipos', (select coalesce(json_agg(json_build_object('id', t.id, \
                                 'duracao_min', coalesce(pt.duracao_min, t.duracao_min)) order by t.ordem, t.id), '[]') \
                          from profissional_tipos pt join tipos_atendimento t \
                            on t.clinica_id = pt.clinica_id and t.id = pt.tipo_id and t.ativo \
                          where pt.clinica_id = d.clinica_id and pt.profissional_id = d.id), \
                'expediente', (select coalesce(json_agg(json_build_object('dia', e.dia, 'de_min', e.de_min, \
                                      'ate_min', e.ate_min) order by e.dia, e.de_min), '[]') \
                               from expedientes e \
                               where e.clinica_id = d.clinica_id and e.profissional_id = d.id), \
                'especialidades', coalesce((select jsonb_path_query_array(f.especialidades, '$[*].nome') from profissionais_ficha f \
                               where f.clinica_id = d.clinica_id and f.profissional_id = d.id), '[]')) \
                order by d.ordem, d.id), '[]') from profissionais d where d.ativo or d.id = any($1)), \
           'salas', (select coalesce(json_agg(json_build_object('id', id, 'nome', nome) order by ordem, id), '[]') \
                     from salas where ativa), \
           'tipos', (select coalesce(json_agg(json_build_object('id', id, 'nome', nome, 'duracao_min', duracao_min, \
                     'cor', cor, 'por_video', por_video, 'especialidade', especialidade) order by ordem, id), '[]') from tipos_atendimento where ativo), \
           'equipamentos', (select coalesce(json_agg(json_build_object('id', id, 'nome', nome) order by ordem, id), '[]') \
                     from equipamentos where ativo), \
           'bloqueios', (select coalesce(json_agg(json_build_object('id', id, 'profissional_id', profissional_id, \
                     'sala_id', sala_id, 'inicio', inicio, 'fim', fim, 'motivo', motivo) order by inicio, id), '[]') \
                     from bloqueios where fim > ($2::date::timestamp at time zone $4) \
                       and inicio < (($3::date + 1)::timestamp at time zone $4)), \
           'aberto', (select json_agg(json_build_object('dia', dia, 'de_min', de_min, 'ate_min', ate_min) order by dia) \
                     from horarios_clinica))::text",
    )
    .bind(donos)
    .bind(de)
    .bind(ate)
    .bind(&s.clinica.fuso)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    let meio = base.trim().strip_prefix('{').and_then(|b| b.strip_suffix('}'));
    let meio = meio.ok_or_else(|| Erro::Interno("agenda sem base".into()))?;
    let lista = serde_json::to_string(&compromissos).map_err(|e| Erro::Interno(e.to_string()))?;
    let resto = format!("{meio},\"compromissos\":{lista}}}");
    let mut h = DefaultHasher::new();
    resto.hash(&mut h);
    // Fraco (`W/`): a mesma resposta pode sair comprimida.
    let etag = HeaderValue::from_str(&format!("W/\"{:016x}\"", h.finish()))
        .map_err(|e| Erro::Interno(e.to_string()))?;
    Ok(Arc::new(Pronta { etag, resto: resto.into() }))
}

#[derive(Deserialize)]
pub struct Periodo {
    de: Dia,
    ate: Dia,
}

pub async fn agenda(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Busca(q): Busca<Periodo>,
    h: HeaderMap,
) -> Resposta<Response> {
    s.exige(Permissao::VerAgenda)?;
    if !(0..42).contains(&(q.ate.0 - q.de.0).whole_days()) || !(2000..2200).contains(&q.de.0.year()) {
        return Err(Erro::invalido("periodo_invalido", "Escolha até 42 dias."));
    }
    let p = memoria.pronta(&app, &s, q.de, q.ate).await?;
    if tem_igual(&h, &p.etag) {
        return Ok((StatusCode::NOT_MODIFIED, [(header::ETAG, p.etag.clone())]).into_response());
    }
    let agora =
        serde_json::to_string(&Hora(OffsetDateTime::now_utc())).map_err(|e| Erro::Interno(e.to_string()))?;
    // Dois pedaços: o grande é o mesmo de todas as telas, sem copiar 300 KB por pedido.
    let comeco = Bytes::from(format!("{{\"agora\":{agora},"));
    let tamanho = comeco.len() + p.resto.len();
    let corpo = Body::from_stream(stream::iter([Ok::<_, Infallible>(comeco), Ok(p.resto.clone())]));
    let cabecalhos = [
        (header::CONTENT_TYPE, HeaderValue::from_static("application/json")),
        (header::CONTENT_LENGTH, tamanho.into()),
        (header::ETAG, p.etag.clone()),
    ];
    Ok((cabecalhos, corpo).into_response())
}

fn tem_igual(h: &HeaderMap, etag: &HeaderValue) -> bool {
    let nu = |v: &str| v.trim().trim_start_matches("W/").to_owned();
    let Ok(meu) = etag.to_str().map(nu) else { return false };
    h.get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .any(|v| nu(v) == meu)
}
