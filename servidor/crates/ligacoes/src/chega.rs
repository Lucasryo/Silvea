//! O que chega de fora. Confere quem mandou, guarda e responde na hora; trata depois, uma vez por evento. Hoje só o
//! WhatsApp fala por aqui. O que veio fica fechado no cofre até ser tratado, e então é apagado.
//!
//! "Confirmo" e "Não vou" viram sugestão: quem muda a agenda é uma pessoa.

use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use hmac::{Hmac, KeyInit as _, Mac as _};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    clinica::DoEndereco,
    erro::{Busca, Caminho},
    novo_id,
    sessao::{Quem, resume},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    aberta::pacientes::mesmo_telefone,
    comum::{Hora, Linha, MODULO, PAGINA, ligado, recusa, registra, so_numeros},
    whatsapp::{self, LIGACAO},
};

const TENTA: i16 = 5;

/// `X-Hub-Signature-256: sha256=<hex>`, com o segredo do aplicativo sobre o corpo como veio. A comparação leva o mesmo
/// tempo para qualquer engano.
#[must_use]
pub fn assinatura_certa(segredo: &str, corpo: &[u8], cabecalho: &str) -> bool {
    let Some(hexa) = cabecalho.strip_prefix("sha256=").filter(|h| h.len() == 64 && h.is_ascii()) else {
        return false;
    };
    let veio: Option<Vec<u8>> =
        (0..64).step_by(2).map(|i| u8::from_str_radix(&hexa[i..i + 2], 16).ok()).collect();
    let (Some(veio), Ok(mut m)) = (veio, Hmac::<Sha256>::new_from_slice(segredo.as_bytes())) else {
        return false;
    };
    m.update(corpo);
    m.verify_slice(&veio).is_ok()
}

struct Porta {
    campos: whatsapp::Campos,
    segredos: whatsapp::Segredos,
}

/// Quem não acerta o endereço não descobre se a ligação existe.
async fn porta(app: &App, clinica: Uuid, ligacao: &str, segredo: &str) -> Resposta<Porta> {
    if ligacao != LIGACAO || segredo.len() != 64 || !ligado(app, clinica, MODULO).await? {
        return Err(Erro::NaoEncontrado);
    }
    let mut tx = app.tx_da_clinica(clinica).await?;
    let l: Option<(Value, Vec<u8>, bool)> = sqlx::query_as(
        "select campos, segredos, exists (select 1 from ligacoes_paradas p where p.ligacao = l.ligacao) from ligacoes l \
         where l.ligacao = $1 and l.chega_resumo = $2 and l.ligada and l.segredos is not null",
    )
    .bind(ligacao)
    .bind(resume(segredo).as_slice())
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let (campos, fechado, parada) = l.ok_or(Erro::NaoEncontrado)?;
    if parada {
        // A Meta tenta de novo por dias: nada se perde enquanto está parada.
        return Err(recusa(503, "ligacao_parada", "Esta ligação está parada por agora.", Some(300)));
    }
    Ok(Porta {
        campos: serde_json::from_value(campos).unwrap_or_default(),
        segredos: whatsapp::abre(app, clinica, &fechado)?,
    })
}

#[derive(Deserialize)]
pub struct Verifica {
    #[serde(rename = "hub.mode")]
    modo: Option<String>,
    #[serde(rename = "hub.verify_token")]
    token: Option<String>,
    #[serde(rename = "hub.challenge")]
    desafio: Option<String>,
}

/// A Meta confere o endereço uma vez, ao cadastrar: o código dela é o mesmo segredo do endereço.
pub async fn verifica(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    Caminho((ligacao, segredo)): Caminho<(String, String)>,
    Busca(v): Busca<Verifica>,
) -> Resposta<String> {
    porta(&app, c.id, &ligacao, &segredo).await?;
    let certo =
        v.modo.as_deref() == Some("subscribe") && v.token.is_some_and(|t| resume(&t) == resume(&segredo));
    let desafio =
        v.desafio.filter(|d| certo && d.len() <= 200 && d.bytes().all(|b| b.is_ascii_alphanumeric()));
    let Some(d) = desafio else { return Err(Erro::SemAcesso) };
    let mut tx = app.tx_da_clinica(c.id).await?;
    let linha = Linha {
        ligacao: LIGACAO,
        sentido: "entrou",
        o_que: "Endereço conferido",
        certa: true,
        status: Some(200),
        ms: None,
        erro: None,
    };
    registra(&mut tx, c.id, linha).await?;
    tx.commit().await?;
    Ok(d)
}

/// Só o que vamos usar. O resto do que a Meta manda não é guardado nem um instante.
#[derive(Serialize, Deserialize)]
#[serde(tag = "o", rename_all = "lowercase")]
enum Noticia {
    Situacao { id: String, situacao: String, erro: Option<i64> },
    Resposta { id: String, de: Option<String>, quando: i64, texto: Option<String>, responde: Option<String> },
}
impl Noticia {
    fn evento(&self) -> String {
        match self {
            Self::Situacao { id, situacao, .. } => format!("s/{situacao}/{id}"),
            Self::Resposta { id, .. } => format!("m/{id}"),
        }
    }
}

fn noticias(v: &Value, numero_id: &str) -> Vec<Noticia> {
    let texto = |v: &Value| v.as_str().map(str::to_owned);
    let lista = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let mut l = vec![];
    for valor in lista(&v["entry"]).iter().flat_map(|e| lista(&e["changes"])).map(|c| c["value"].clone()) {
        // Um aplicativo pode ter vários números, e cada clínica só ouve o seu.
        if valor["metadata"]["phone_number_id"].as_str() != Some(numero_id) {
            continue;
        }
        for s in lista(&valor["statuses"]) {
            if let (Some(id), Some(situacao)) = (texto(&s["id"]), texto(&s["status"])) {
                l.push(Noticia::Situacao { id, situacao, erro: s["errors"][0]["code"].as_i64() });
            }
        }
        for m in lista(&valor["messages"]) {
            let Some(id) = texto(&m["id"]) else { continue };
            // Reação a uma mensagem não é resposta.
            if m["type"] == "reaction" {
                continue;
            }
            let escreveu = [
                &m["text"]["body"],
                &m["button"]["text"],
                &m["interactive"]["button_reply"]["title"],
                &m["interactive"]["list_reply"]["title"],
            ]
            .into_iter()
            .find_map(texto);
            l.push(Noticia::Resposta {
                id,
                de: texto(&m["from"]),
                quando: m["timestamp"].as_str().and_then(|t| t.parse().ok()).unwrap_or(0),
                texto: escreveu,
                responde: texto(&m["context"]["id"]),
            });
        }
    }
    l
}

pub async fn chega(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    Caminho((ligacao, segredo)): Caminho<(String, String)>,
    h: HeaderMap,
    corpo: Bytes,
) -> Resposta<StatusCode> {
    let p = porta(&app, c.id, &ligacao, &segredo).await?;
    let assinou = h.get("x-hub-signature-256").and_then(|v| v.to_str().ok()).unwrap_or_default();
    if !assinatura_certa(&p.segredos.segredo_do_app, &corpo, assinou) {
        let mut tx = app.tx_da_clinica(c.id).await?;
        let erro = Some("A assinatura não confere. Veja se a chave secreta do aplicativo é a certa.");
        registra(
            &mut tx,
            c.id,
            Linha {
                ligacao: LIGACAO,
                sentido: "entrou",
                o_que: "Notícia recusada",
                certa: false,
                status: Some(401),
                ms: None,
                erro,
            },
        )
        .await?;
        tx.commit().await?;
        return Err(recusa(401, "assinatura", "A assinatura não confere.", None));
    }
    let v: Value = serde_json::from_slice(&corpo)
        .map_err(|_| Erro::invalido("pedido_invalido", "O corpo precisa ser JSON."))?;
    let l: Vec<Noticia> =
        noticias(&v, &p.campos.numero_id).into_iter().filter(|n| n.evento().len() <= 300).collect();
    if l.is_empty() {
        return Ok(StatusCode::OK);
    }
    let cofre = app.cofre()?;
    let mut fechadas = Vec::with_capacity(l.len());
    for n in &l {
        let texto = serde_json::to_vec(n).map_err(|e| Erro::Interno(e.to_string()))?;
        fechadas.push(cofre.fecha(&assunto(c.id), &texto)?);
    }
    let mut tx = app.tx_da_clinica(c.id).await?;
    sqlx::query(
        "insert into ligacoes_chegou (clinica_id, ligacao, evento, veio) select $1, $2, e, v from unnest($3::text[], $4::bytea[]) x(e, v) on conflict do nothing",
    )
    .bind(c.id)
    .bind(LIGACAO)
    .bind(l.iter().map(Noticia::evento).collect::<Vec<_>>())
    .bind(fechadas)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::OK)
}

fn assunto(clinica: Uuid) -> String {
    format!("chegou/{clinica}/{LIGACAO}")
}

/// Trata uma notícia. O que ainda não casa com nada tenta de novo daqui a pouco: a entrega pode chegar antes de a
/// mensagem terminar de ser anotada como enviada.
pub async fn trata(app: &App, clinica: Uuid, ligacao: &str, evento: &str) -> Resposta<()> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    let veio: Option<(Vec<u8>, i16)> = sqlx::query_as(
        "select veio, tentativas from ligacoes_chegou where ligacao = $1 and evento = $2 and tratado_em is null for update skip locked",
    )
    .bind(ligacao)
    .bind(evento)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((fechado, tentativas)) = veio else { return Ok(()) };
    let n: Option<Noticia> =
        app.cofre()?.abre(&assunto(clinica), &fechado).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let pronto = match n {
        Some(Noticia::Situacao { id, situacao, erro }) => {
            anda(&mut tx, clinica, &id, &situacao, erro).await?
        }
        Some(Noticia::Resposta { id, de, quando, texto, responde }) => {
            resposta(&mut tx, clinica, &id, de.as_deref(), quando, texto, responde.as_deref()).await?;
            true
        }
        None => true,
    };
    if pronto || tentativas + 1 >= TENTA {
        sqlx::query("update ligacoes_chegou set veio = null, tratado_em = now(), tentativas = tentativas + 1 where ligacao = $1 and evento = $2")
    } else {
        sqlx::query("update ligacoes_chegou set tentativas = tentativas + 1 where ligacao = $1 and evento = $2")
    }
    .bind(ligacao)
    .bind(evento)
    .execute(&mut *tx)
    .await?;
    Ok(tx.commit().await?)
}

/// Só anda para a frente: "entregue" que chega depois de "lida" não muda nada. Falso é que a mensagem não é conhecida.
async fn anda(
    tx: &mut nucleo::banco::Tx,
    clinica: Uuid,
    fora: &str,
    situacao: &str,
    erro: Option<i64>,
) -> Resposta<bool> {
    let (para, de): (&str, &[&str]) = match situacao {
        "sent" => return Ok(true),
        "delivered" => ("entregue", &["saiu"]),
        "read" | "played" => ("lida", &["saiu", "entregue"]),
        "failed" => ("falhou", &["saiu"]),
        _ => return Ok(true),
    };
    let porque = (para == "falhou").then(|| whatsapp::em_palavras(erro.unwrap_or(-1)));
    let achou: Option<(Uuid, bool)> = sqlx::query_as(
        "with a as (select mensagem_id, situacao = any($3) as anda from mensagens_fora where fora_id = $1), \
              m as (update mensagens_fora f set situacao = $2, erro = $4, mudou_em = now() from a where f.mensagem_id = a.mensagem_id and a.anda returning 1), \
              n as (select count(*) from m) \
         select a.mensagem_id, a.anda from a, n",
    )
    .bind(fora)
    .bind(para)
    .bind(de)
    .bind(porque)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((mensagem, andou)) = achou else { return Ok(false) };
    if andou && para == "falhou" {
        whatsapp::muda_mensagem(tx, clinica, mensagem, "falhou", porque).await?;
        registra(
            tx,
            clinica,
            Linha {
                ligacao: LIGACAO,
                sentido: "entrou",
                o_que: "Mensagem não entregue",
                certa: false,
                status: None,
                ms: None,
                erro: porque,
            },
        )
        .await?;
    }
    Ok(true)
}

/// "Confirmo", "sim, vou" e "não vou poder" dizem o que a pessoa quer. Frase comprida, não: gente lê.
#[must_use]
pub fn entende(texto: &str) -> Option<&'static str> {
    let limpo: String =
        texto.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let p: Vec<&str> = limpo.split_whitespace().collect();
    if p.is_empty() || p.len() > 6 {
        return None;
    }
    let tem = |l: &[&str]| p.iter().any(|x| l.contains(x));
    let nega = tem(&["não", "nao", "n"]);
    if tem(&["desmarcar", "desmarca", "cancelar", "cancela", "desmarque", "cancele"]) {
        return (!nega).then_some("desmarcar");
    }
    if nega {
        return tem(&["vou", "posso", "poderei", "consigo", "irei"]).then_some("desmarcar");
    }
    (tem(&["confirmo", "confirmado", "confirmada", "confirmar", "vou", "irei"])
        || matches!(p.as_slice(), ["sim"] | ["1"] | ["ok"]))
    .then_some("confirmar")
}

/// "SAIR", como a campanha manda responder. Vale a palavra sozinha: "vou sair agora" é conversa.
fn quer_sair(texto: &str) -> bool {
    let limpo: String =
        texto.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let p: Vec<&str> = limpo.split_whitespace().collect();
    matches!(p.as_slice(), ["sair" | "parar" | "pare"] | ["quero", "sair" | "parar"])
}

/// O não às campanhas, em todas as fichas deste telefone, e as que ainda iam sair ficam. Consulta e recado continuam.
async fn sai_das_campanhas(tx: &mut nucleo::banco::Tx, clinica: Uuid, fone: &str) -> Resposta<()> {
    let l: Vec<(Uuid, String)> = sqlx::query_as(
        "select p.id, p.telefone from pacientes p \
         where fim_do_telefone(p.telefone) = fim_do_telefone($1) and p.telefone is not null and p.junto_de is null",
    )
    .bind(fone)
    .fetch_all(&mut **tx)
    .await?;
    for (id, _) in l.iter().filter(|p| mesmo_telefone(&p.1, fone)) {
        sqlx::query(
            "with m as (update mensagens set situacao = 'cancelada', versao = versao + 1 \
                        where paciente_id = $3 and assunto = 'campanha' and situacao in ('pronta', 'aprovada') returning id, versao), \
                  a as (select avisa('mensagem', id, versao) from m) \
             insert into consentimentos (clinica_id, id, paciente_id, finalidade, aceita, origem) \
             select $1, $2, $3, 'campanhas', false, 'Respondeu SAIR no WhatsApp' from (select count(*) from a) x",
        )
        .bind(clinica)
        .bind(novo_id())
        .bind(id)
        .execute(&mut **tx)
        .await?;
        let d = json!({ "finalidade": "campanhas", "aceita": false });
        auditoria::registra_de(tx, clinica, None, "registrou_consentimento", "paciente", Some(*id), Some(d))
            .await?;
    }
    Ok(())
}

async fn resposta(
    tx: &mut nucleo::banco::Tx,
    clinica: Uuid,
    fora: &str,
    de: Option<&str>,
    quando: i64,
    texto: Option<String>,
    responde: Option<&str>,
) -> Resposta<()> {
    // A Meta pode mandar sem o telefone quando a pessoa o esconde: sem ele não há como saber quem é.
    let Some(fone) = de.map(so_numeros).filter(|t| (8..=15).contains(&t.len())) else {
        let erro = Some("A pessoa esconde o telefone, e a resposta não diz de quem é. Veja no WhatsApp.");
        return registra(
            tx,
            clinica,
            Linha {
                ligacao: LIGACAO,
                sentido: "entrou",
                o_que: "Resposta sem telefone",
                certa: true,
                status: None,
                ms: None,
                erro,
            },
        )
        .await;
    };
    let texto = texto.map(|t| t.trim().chars().take(4000).collect::<String>()).filter(|t| !t.is_empty());
    let sugere = texto.as_deref().and_then(entende);
    let sai = texto.as_deref().is_some_and(quer_sair);
    // De qual horário é: o da mensagem que ela respondeu, ou o único que ela tem pela frente. Na dúvida, não sugere.
    let candidatos: Vec<(Uuid, Option<String>, bool)> = if sugere.is_none() {
        vec![]
    } else {
        sqlx::query_as(
            "select c.id, p.telefone, exists (select 1 from mensagens_fora f join mensagens m on m.clinica_id = f.clinica_id and m.id = f.mensagem_id \
                                              where f.fora_id = $2 and m.assunto_id = c.id) as desta \
             from pacientes p join compromissos c on c.clinica_id = p.clinica_id and c.paciente_id = p.id \
             where fim_do_telefone(p.telefone) = fim_do_telefone($1) and p.telefone is not null and p.junto_de is null \
               and c.situacao in ('marcado', 'confirmado') and c.inicio > now() and c.inicio < now() + interval '15 days' order by c.inicio limit 20",
        )
        .bind(&fone)
        .bind(responde)
        .fetch_all(&mut **tx)
        .await?
    };
    let dela: Vec<_> =
        candidatos.iter().filter(|c| c.1.as_deref().is_some_and(|t| mesmo_telefone(t, &fone))).collect();
    let horario = match (dela.iter().find(|c| c.2), dela.as_slice()) {
        (Some(c), _) => Some(c.0),
        (None, [c]) => Some(c.0),
        _ => None,
    };
    let id = novo_id();
    let nova = sqlx::query(
        "insert into mensagens_recebidas (clinica_id, id, fora_id, telefone, texto, quando, responde_a, sugere, compromisso_id, sugestao) \
         values ($1, $2, $3, $4, $5, case when $6 > 0 then least(to_timestamp($6), now()) else now() end, \
                 (select mensagem_id from mensagens_fora where fora_id = $7), case when $9::uuid is not null then $8 end, $9, case when $9::uuid is not null then 'aberta' end) \
         on conflict on constraint recebida_repetida do nothing",
    )
    .bind(clinica)
    .bind(id)
    .bind(fora)
    .bind(&fone)
    .bind(texto)
    .bind(quando)
    .bind(responde)
    .bind(sugere)
    .bind(horario)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if nova > 0 {
        if sai {
            sai_das_campanhas(tx, clinica, &fone).await?;
        }
        sqlx::query("select avisa('resposta', $1, 1)").bind(id).execute(&mut **tx).await?;
        registra(
            tx,
            clinica,
            Linha {
                ligacao: LIGACAO,
                sentido: "entrou",
                o_que: "Resposta",
                certa: true,
                status: Some(200),
                ms: None,
                erro: None,
            },
        )
        .await?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------
// A caixa de entrada: quem cuida da agenda lê e decide.
// ---------------------------------------------------------------------------------------------------------------------

async fn da_agenda(app: &App, s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::EditarAgenda)?;
    app.exige_modulo(s, MODULO).await
}

#[derive(FromRow)]
struct Recebida {
    id: Uuid,
    telefone: String,
    texto: Option<String>,
    quando: Hora,
    sugere: Option<String>,
    sugestao: Option<String>,
    compromisso_id: Option<Uuid>,
    inicio: Option<Hora>,
    situacao: Option<String>,
    lida_em: Option<Hora>,
    versao: i32,
    pessoas: Vec<Value>,
}
impl Recebida {
    fn json(self) -> Value {
        // Dois irmãos no mesmo telefone: diz os dois, e quem lê escolhe.
        let pessoas: Vec<Value> = self
            .pessoas
            .into_iter()
            .filter(|p| p["telefone"].as_str().is_some_and(|t| mesmo_telefone(t, &self.telefone)))
            .map(|p| json!({ "id": p["id"], "nome": p["nome"] }))
            .collect();
        json!({ "id": self.id, "quando": self.quando, "telefone": self.telefone, "texto": self.texto, "pacientes": pessoas,
            "sugere": self.sugere, "sugestao": self.sugestao,
            "horario": self.compromisso_id.map(|id| json!({ "id": id, "comeca_em": self.inicio, "situacao": self.situacao })),
            "lida": self.lida_em.is_some(), "versao": self.versao })
    }
}

/// Quem tem este telefone sai da busca de paciente, que guarda os quatro últimos números de cada um. Pela segurança por
/// linha, o índice do telefone não serve aqui, e cada resposta lia todos os pacientes da clínica. O `offset 0` é a regra 10
/// do banco em `docs/OTIMIZACAO.md`.
macro_rules! recebida {
    ($depois:literal) => {
        concat!(
            "select r.id, r.telefone, r.texto, r.quando, r.sugere, r.sugestao, r.compromisso_id, c.inicio, c.situacao, r.lida_em, r.versao, \
                    array(select jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome), 'telefone', p.telefone) \
                          from (select right(fim_do_telefone(r.telefone), 4) as fim offset 0) k join paciente_palavras w on w.palavra = k.fim \
                          join pacientes p on p.clinica_id = w.clinica_id and p.id = w.paciente_id \
                          where p.clinica_id = r.clinica_id and p.telefone is not null and p.junto_de is null \
                            and fim_do_telefone(p.telefone) = fim_do_telefone(r.telefone) order by p.id limit 5) as pessoas \
             from mensagens_recebidas r left join compromissos c on c.clinica_id = r.clinica_id and c.id = r.compromisso_id ",
            $depois
        )
    };
}

#[derive(Deserialize)]
pub struct Pagina {
    cursor: Option<Uuid>,
}

pub async fn entrada(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Pagina>,
) -> Resposta<Json<Value>> {
    da_agenda(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let mut l: Vec<Recebida> =
        sqlx::query_as(recebida!("where $1::uuid is null or r.id < $1 order by r.id desc limit 51"))
            .bind(q.cursor)
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    let mais = l.len() > PAGINA as usize;
    l.truncate(PAGINA as usize);
    let cursor = l.last().filter(|_| mais).map(|r| r.id);
    Ok(Json(json!({ "itens": l.into_iter().map(Recebida::json).collect::<Vec<_>>(), "cursor": cursor })))
}

async fn uma(tx: &mut nucleo::banco::Tx, id: Uuid) -> Resposta<Json<Value>> {
    let r: Recebida = sqlx::query_as(recebida!("where r.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    Ok(Json(r.json()))
}

pub async fn lida(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    da_agenda(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    sqlx::query(
        "update mensagens_recebidas set lida_em = now(), lida_por = $2 where id = $1 and lida_em is null",
    )
    .bind(id)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    let r = uma(&mut tx, id).await?;
    tx.commit().await?;
    Ok(r)
}

#[derive(FromRow)]
struct Sugestao {
    sugere: Option<String>,
    sugestao: Option<String>,
    compromisso_id: Option<Uuid>,
    situacao: Option<String>,
    no_futuro: Option<bool>,
}

async fn sugestao(tx: &mut nucleo::banco::Tx, id: Uuid) -> Resposta<Sugestao> {
    sqlx::query_as(
        "select r.sugere, r.sugestao, r.compromisso_id, c.situacao, c.inicio > now() as no_futuro from mensagens_recebidas r \
         left join compromissos c on c.clinica_id = r.clinica_id and c.id = r.compromisso_id where r.id = $1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

/// Marca quem decidiu. Só a primeira pessoa decide.
async fn decide(tx: &mut nucleo::banco::Tx, s: &Sessao, id: Uuid, para: &str) -> Resposta<()> {
    let foi = sqlx::query(
        "update mensagens_recebidas set sugestao = $2, decidida_em = now(), decidida_por = $3, lida_em = coalesce(lida_em, now()), \
             lida_por = coalesce(lida_por, $3), versao = versao + 1 where id = $1 and sugestao = 'aberta'",
    )
    .bind(id)
    .bind(para)
    .bind(s.usuario)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if foi == 0 {
        return Err(Erro::conflito("ja_decidida", "Outra pessoa já decidiu esta sugestão."));
    }
    sqlx::query("select avisa('resposta', $1, 2)").bind(id).execute(&mut **tx).await?;
    Ok(())
}

pub async fn aceita(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    da_agenda(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let g = sugestao(&mut tx, id).await?;
    let (Some(horario), Some(sugere), Some(de)) = (g.compromisso_id, g.sugere, g.situacao) else {
        return Err(Erro::conflito("sem_sugestao", "Esta resposta não tem sugestão."));
    };
    if g.sugestao.as_deref() != Some("aberta") {
        return Err(Erro::conflito("ja_decidida", "Outra pessoa já decidiu esta sugestão."));
    }
    let (para, acao, motivo) = if sugere == "confirmar" {
        ("confirmado", "confirmou_pela_resposta", "Confirmou pelo WhatsApp")
    } else {
        ("cancelado", "cancelou_pela_resposta", "Desmarcou pelo WhatsApp")
    };
    let detalhe = json!({ "de": de, "para": para, "motivo": motivo, "resposta": id });
    nucleo::auditoria::registra(&mut tx, &s, acao, "compromisso", Some(horario), Some(detalhe)).await?;
    if de != para {
        let serve =
            g.no_futuro == Some(true) && (de == "marcado" || (de == "confirmado" && para == "cancelado"));
        if !serve {
            return Err(Erro::conflito(
                "mudou",
                "Este horário já mudou na agenda. Veja como ficou antes de decidir.",
            ));
        }
        let versao: Option<i32> = sqlx::query_scalar(
            "update compromissos set situacao = $2, motivo = $3, motivo_id = null, versao = versao + 1 where id = $1 and situacao = $4 and inicio > now() returning versao",
        )
        .bind(horario)
        .bind(para)
        .bind(motivo)
        .bind(&de)
        .fetch_optional(&mut *tx)
        .await?;
        sqlx::query("select avisa('compromisso', $1, $2)")
            .bind(horario)
            .bind(versao.ok_or(Erro::VersaoAntiga)?)
            .execute(&mut *tx)
            .await?;
    }
    decide(&mut tx, &s, id, "aceita").await?;
    let r = uma(&mut tx, id).await?;
    tx.commit().await?;
    Ok(r)
}

pub async fn recusa_sugestao(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    da_agenda(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    if sugestao(&mut tx, id).await?.sugestao.is_none() {
        return Err(Erro::conflito("sem_sugestao", "Esta resposta não tem sugestão."));
    }
    decide(&mut tx, &s, id, "recusada").await?;
    nucleo::auditoria::registra(&mut tx, &s, "recusou", "resposta", Some(id), None).await?;
    let r = uma(&mut tx, id).await?;
    tx.commit().await?;
    Ok(r)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_entende_o_que_e_claro() {
        for (t, e) in [
            ("Confirmo", Some("confirmar")),
            ("sim", Some("confirmar")),
            ("Sim, vou sim!", Some("confirmar")),
            ("Não vou", Some("desmarcar")),
            ("nao vou poder ir", Some("desmarcar")),
            ("Quero desmarcar", Some("desmarcar")),
            ("não quero desmarcar", None),
            ("Não", None),
            ("Sim, mas estou com febre e queria saber se posso ir", None),
            ("Que horas mesmo?", None),
            ("", None),
        ] {
            assert_eq!(entende(t), e, "{t}");
        }
    }

    /// HMAC-SHA256 conferido também com `openssl dgst -sha256 -hmac`.
    #[test]
    fn a_assinatura_da_meta_confere_no_corpo_inteiro() {
        let corpo = br#"{"object":"whatsapp_business_account"}"#;
        let certo = "sha256=eb594de2d8f7163b9b137654999845be839f022cd3597e091b323d417fcf5185";
        assert!(assinatura_certa("segredo do aplicativo", corpo, certo));
        assert!(!assinatura_certa("outro segredo", corpo, certo));
        assert!(!assinatura_certa("segredo do aplicativo", b"{}", certo));
        for ruim in ["", "sha256=", "sha256=zz", &certo.replace("sha256=", "sha1=")] {
            assert!(!assinatura_certa("segredo do aplicativo", corpo, ruim), "{ruim}");
        }
    }

    #[test]
    fn so_ouve_o_proprio_numero_e_larga_o_resto() {
        let v = json!({ "entry": [{ "changes": [
            { "field": "messages", "value": { "metadata": { "phone_number_id": "1" }, "contacts": [{ "profile": { "name": "Nair" } }],
                "statuses": [{ "id": "wamid.A", "status": "failed", "errors": [{ "code": 131_026 }] }],
                "messages": [{ "from": "5511900000001", "id": "wamid.B", "timestamp": "1700000000", "type": "text", "text": { "body": "Confirmo" }, "context": { "id": "wamid.A" } },
                             { "from": "5511900000001", "id": "wamid.C", "type": "reaction", "reaction": { "emoji": "x" } }] } },
            { "value": { "metadata": { "phone_number_id": "2" }, "statuses": [{ "id": "wamid.X", "status": "read" }] } }] }] });
        let l = noticias(&v, "1");
        assert_eq!(l.iter().map(Noticia::evento).collect::<Vec<_>>(), ["s/failed/wamid.A", "m/wamid.B"]);
        assert!(!serde_json::to_string(&l).unwrap_or_default().contains("Nair"));
    }

    /// Os quatro últimos números têm de entrar na busca do índice. Se virarem filtro, cada resposta lê a clínica inteira.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn a_caixa_procura_pelo_telefone(dono: sqlx::PgPool) {
        let mut tx = dono.begin().await.unwrap();
        sqlx::raw_sql(
            "set local role silvea_app; set local enable_seqscan = off; set local enable_bitmapscan = off",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        let plano: Vec<String> =
            sqlx::query_scalar(concat!("explain (costs off) ", recebida!("where r.id = $1")))
                .bind(novo_id())
                .fetch_all(&mut *tx)
                .await
                .unwrap();
        assert!(
            plano.iter().any(|l| l.contains("Index Cond") && l.contains("palavra = ")),
            "{}",
            plano.join("\n")
        );
    }
}
