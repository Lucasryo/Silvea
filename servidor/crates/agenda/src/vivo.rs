//! `GET /ao-vivo`: uma conexão aberta por tela. O aviso traz só o id; o compromisso é lido uma vez por
//! servidor e o mesmo pedaço de memória vai para todas as telas.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use axum::{
    Extension,
    body::{Body, Bytes},
    extract::{FromRequestParts, Request, State},
    http::{HeaderMap, HeaderValue, header, request::Parts},
    response::{IntoResponse, Response},
};
use futures_util::stream;
use moka::future::Cache;
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    eventos::{Aviso, Evento},
    novo_id,
    sessao::Quem,
};
use tokio::{
    sync::broadcast::{Receiver, error::RecvError},
    time::{Instant, Interval, MissedTickBehavior, interval_at},
};
use uuid::Uuid;

use crate::{grade::repassa, tipos::le_compromisso};

/// O que chega às telas só como endereço. Tipo fora desta lista não sai do servidor.
const MUDOU: [&str; 46] = [
    "aparelho",
    "aplicacao",
    "autorizacao",
    "avaliacao",
    "aviso",
    "caixa",
    "campanha",
    "chamada",
    "cirurgia",
    "clube",
    "confirmacao",
    "contato",
    "convenio",
    "documento",
    "empresa",
    "estoque",
    "grupo",
    "ia",
    "imagem",
    "infusao",
    "internacao",
    "mensagem",
    "meta",
    "mural",
    "nota",
    "opiniao",
    "orcamento",
    "pacote_vendido",
    "para_casa",
    "pe",
    "pedido_ia",
    "plano_alimentar",
    "prevencao",
    "procedimento",
    "producao",
    "recado",
    "recibo",
    "recordatorio",
    "repasse",
    "tarefa",
    "tratamento",
    "tutor",
    "vacina",
    "vaga",
    "video",
    "vigilancia",
];
const SINAL: Duration = Duration::from_secs(20);
/// A cada quantos sinais a sessão é conferida no banco, e não na memória. São 40 segundos: quem perdeu o acesso
/// sai antes de um minuto mesmo que o aviso se perca. `nucleo::vigia` corta na hora quando o aviso chega.
const CONFERE_NO_BANCO: u8 = 2;

/// Com nome, e não comentário: o navegador só conta à tela o que tem nome, e é por este que ela sabe que o fio não parou.
const VIVO: Bytes = Bytes::from_static(b"event: vivo\ndata: {}\n\n");
const RECARREGUE: Bytes = Bytes::from_static(b"event: recarregue\ndata: {}\n\n");
const MODULOS: Bytes = Bytes::from_static(b"event: modulos\ndata: {}\n\n");
const AJUDA: Bytes = Bytes::from_static(b"event: ajuda\ndata: {}\n\n");
const COMUNICADO: Bytes = Bytes::from_static(b"event: comunicado\ndata: {}\n\n");

/// O que as telas deste servidor dividem.
pub struct Prontos {
    /// Compromissos lidos há pouco, prontos para enviar.
    lidos: Cache<(Uuid, Uuid, i32), Option<Bytes>>,
    leituras: AtomicU64,
    sinal: Duration,
}

impl Default for Prontos {
    fn default() -> Self {
        Self::com_sinal(SINAL)
    }
}

impl Prontos {
    fn com_sinal(sinal: Duration) -> Self {
        let lidos = Cache::builder().max_capacity(5_000).time_to_live(Duration::from_secs(10)).build();
        Self { lidos, leituras: AtomicU64::new(0), sinal }
    }

    async fn compromisso(&self, app: &App, e: &Evento) -> Resposta<Option<Bytes>> {
        self.lidos
            .try_get_with((e.clinica, e.id, e.versao), async {
                self.leituras.fetch_add(1, Ordering::Relaxed);
                le(app, e.clinica, e.id).await
            })
            .await
            .map_err(|e| repassa(&e))
    }
}

async fn le(app: &App, clinica: Uuid, id: Uuid) -> Resposta<Option<Bytes>> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    let c = le_compromisso(&mut tx, id).await?;
    tx.commit().await?;
    c.map(|c| {
        let json = serde_json::to_string(&c).map_err(|e| Erro::Interno(e.to_string()))?;
        Ok(format!("event: compromisso\ndata: {json}\n\n").into())
    })
    .transpose()
}

/// Os que só mandam a tela buscar de novo.
fn sem_dado(tipo: &str) -> Option<Bytes> {
    match tipo {
        "modulos" => Some(MODULOS),
        "comunicado" => Some(COMUNICADO),
        // Só avisa que a equipe respondeu. Quem abriu o pedido busca pela rota, que confere quem pode ler.
        "ajuda" => Some(AJUDA),
        // Raros, e mexem com muitos cartões. A resposta da agenda é lida uma vez para todas as telas.
        "bloqueio" | "paciente" => Some(RECARREGUE),
        _ => None,
    }
}

struct Tela {
    app: App,
    prontos: Arc<Prontos>,
    sessao: Arc<Sessao>,
    /// Endereço e cookie do pedido, para conferir a sessão de novo pelo mesmo caminho da entrada.
    pedido: Parts,
    avisos: Receiver<Aviso>,
    sinal: Interval,
    sinais: u8,
    abertura: Option<Bytes>,
}

impl Tela {
    /// O próximo pedaço para a tela, ou nada quando a pessoa perdeu o acesso.
    async fn proximo(&mut self) -> Option<Bytes> {
        if let Some(b) = self.abertura.take() {
            return Some(b);
        }
        loop {
            tokio::select! {
                a = self.avisos.recv() => match a {
                    // Na caixa: os rascunhos dessas esperas somam 14 KB e só são usados por um instante.
                    Ok(Aviso::Mudou(e)) => if let Some(b) = Box::pin(self.traduz(&e)).await {
                        return Some(b);
                    },
                    // O servidor ainda não voltou a ouvir o banco. Quando voltar, vem o `Recarregue`.
                    Ok(Aviso::Esqueca) => {}
                    // Só este leva o tempo de espalhar: os outros são de uma clínica só, e a tela busca na hora.
                    Ok(Aviso::Recarregue(ms)) => {
                        return Some(format!("event: recarregue\ndata: {{\"espalha\":{ms}}}\n\n").into());
                    }
                    Err(RecvError::Lagged(_)) => {
                        // Vai buscar tudo de novo: o resto da fila não serve mais.
                        self.avisos = self.avisos.resubscribe();
                        return Some(RECARREGUE);
                    }
                    Err(RecvError::Closed) => return None,
                },
                _ = self.sinal.tick() => return Box::pin(self.tem_acesso()).await.then_some(VIVO),
            }
        }
    }

    async fn traduz(&self, e: &Evento) -> Option<Bytes> {
        match e.tipo.as_str() {
            "compromisso" => match self.prontos.compromisso(&self.app, e).await {
                // Marcação desfeita: o horário não existe mais, e a tela que o mostra busca o dia de novo.
                Ok(b) => Some(b.unwrap_or(RECARREGUE)),
                Err(erro) => {
                    tracing::warn!(%erro, "aviso sem leitura");
                    Some(RECARREGUE)
                }
            },
            "espera" => Some(format!("event: espera\ndata: {{\"id\":\"{}\"}}\n\n", e.id).into()),
            "atendimento" => Some(
                format!("event: atendimento\ndata: {{\"id\":\"{}\",\"versao\":{}}}\n\n", e.id, e.versao)
                    .into(),
            ),
            // As outras telas só precisam saber que algo mudou. Quem pode ver busca pela rota, que confere o acesso.
            t if MUDOU.contains(&t) => Some(
                format!(
                    "event: mudou\ndata: {{\"tipo\":\"{t}\",\"id\":\"{}\",\"versao\":{}}}\n\n",
                    e.id, e.versao
                )
                .into(),
            ),
            t => sem_dado(t),
        }
    }

    /// Banco fora do ar não expulsa ninguém: só a certeza de que a sessão acabou ou perdeu a permissão.
    async fn tem_acesso(&mut self) -> bool {
        self.sinais = (self.sinais + 1) % CONFERE_NO_BANCO;
        if self.sinais == 0 && matches!(vale(&self.app, &self.sessao).await, Ok(false)) {
            return false;
        }
        match Quem::from_request_parts(&mut self.pedido, &self.app).await {
            Ok(Quem(s)) => {
                self.sessao = s;
                self.sessao.exige(Permissao::VerAgenda).is_ok()
            }
            Err(Erro::SemSessao | Erro::SemAcesso | Erro::NaoEncontrado) => false,
            Err(_) => true,
        }
    }
}

async fn vale(app: &App, s: &Sessao) -> Resposta<bool> {
    let mut tx = app.tx(s).await?;
    let vale = sqlx::query(
        "select 1 from sessoes s join usuarios u on u.clinica_id = s.clinica_id and u.id = s.usuario_id \
         where s.token_hash = $1 and s.expira_em > now() and u.ativo",
    )
    .bind(s.resumo_token.as_slice())
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(vale.is_some())
}

pub async fn ao_vivo(
    State(app): State<App>,
    Extension(prontos): Extension<Arc<Prontos>>,
    Quem(sessao): Quem,
    h: HeaderMap,
) -> Resposta<Response> {
    sessao.exige(Permissao::VerAgenda)?;
    let volta = h.contains_key("last-event-id");
    let mut pedido = Request::new(()).into_parts().0;
    for nome in [header::HOST, header::COOKIE] {
        for v in h.get_all(&nome) {
            pedido.headers.append(nome.clone(), v.clone());
        }
    }
    // Servidor reiniciou: cada tela volta num momento diferente, entre 1 e 5 segundos. O `id` faz o navegador
    // contar que está voltando, e quem volta pode ter perdido avisos.
    let espera = 1000 + novo_id().as_u128() % 4000;
    let mut abertura = format!("retry: {espera}\nid: 1\n: aberto\n\n").into_bytes();
    if volta {
        abertura.extend_from_slice(&RECARREGUE);
    }
    let mut sinal = interval_at(Instant::now() + prontos.sinal, prontos.sinal);
    sinal.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let tela = Tela {
        avisos: app.eventos.escuta(sessao.clinica.id),
        app,
        prontos,
        sessao,
        pedido,
        sinal,
        sinais: 0,
        abertura: Some(abertura.into()),
    };
    let corpo = Body::from_stream(stream::unfold(tela, async |mut t| {
        t.proximo().await.map(|b| (Ok::<_, std::convert::Infallible>(b), t))
    }));
    let cabecalhos = [
        (header::CONTENT_TYPE, HeaderValue::from_static("text/event-stream")),
        (header::CACHE_CONTROL, HeaderValue::from_static("no-store, no-transform")),
        // Sem isto o nginx junta os avisos antes de entregar.
        (header::HeaderName::from_static("x-accel-buffering"), HeaderValue::from_static("no")),
    ];
    Ok((cabecalhos, corpo).into_response())
}

#[cfg(test)]
mod testes;
