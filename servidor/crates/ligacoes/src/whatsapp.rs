//! WhatsApp oficial, pela Cloud API da Meta (developers.facebook.com/documentation/business-messaging/whatsapp). Só sai
//! o que alguém aprovou na tela de mensagens. Aceitar não é entregar: a entrega vem depois, por `chega`.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

use nucleo::{
    App, Erro, Resposta, auditoria,
    limites_plano::cabe,
    saida::{self, Falha, Method, Pedido, Url, Veio, header},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    comum::{Linha, registra, so_numeros},
    envio::PRAZO,
};

pub const LIGACAO: &str = "whatsapp_oficial";
const BASE: &str = "https://graph.facebook.com/v27.0";
/// Resposta de erro da Meta cabe folgada aqui.
const LE: usize = 16 * 1024;
const TENTATIVAS: i16 = 3;

#[derive(Clone, Serialize, Deserialize)]
pub struct Segredos {
    pub token: String,
    pub segredo_do_app: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Campos {
    pub numero_id: String,
    pub modelo: Option<String>,
    pub idioma: String,
}

pub fn assunto(clinica: Uuid) -> String {
    format!("ligacao/{clinica}/{LIGACAO}")
}

static DE_TESTE: Mutex<Option<HashMap<Uuid, String>>> = Mutex::new(None);

/// Só para teste: a Meta desta clínica é um servidor falso neste computador. Em servidor de verdade não muda nada, quem
/// pergunta confere antes.
#[doc(hidden)]
pub fn meta_de_teste(clinica: Uuid, base: String) {
    DE_TESTE.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_default().insert(clinica, base);
}

fn base(app: &App, clinica: Uuid) -> String {
    let falso = saida::solto(app)
        .then(|| DE_TESTE.lock().unwrap_or_else(PoisonError::into_inner).as_ref()?.get(&clinica).cloned())
        .flatten();
    falso.unwrap_or_else(|| BASE.to_owned())
}

async fn chama(
    app: &App,
    clinica: Uuid,
    token: &str,
    metodo: Method,
    caminho: &str,
    corpo: Option<Value>,
) -> Result<Veio, Falha> {
    let u: Url = format!("{}/{caminho}", base(app, clinica)).parse().map_err(|_| Falha::Montagem)?;
    let mut h = header::HeaderMap::new();
    let mut quem = header::HeaderValue::from_str(&format!("Bearer {token}")).map_err(|_| Falha::Montagem)?;
    quem.set_sensitive(true);
    h.insert(header::AUTHORIZATION, quem);
    if corpo.is_some() {
        h.insert(header::CONTENT_TYPE, header::HeaderValue::from_static("application/json"));
    }
    let corpo = corpo.map(|c| c.to_string().into_bytes()).unwrap_or_default();
    saida::manda(app, u, Pedido { metodo, cabecalhos: h, corpo, prazo: PRAZO, le: LE }).await
}

/// O que cada recusa quer dizer, e o que fazer. Os números são da lista publicada pela Meta.
pub fn em_palavras(codigo: i64) -> &'static str {
    match codigo {
        0 | 190 => "O token não vale mais. Gere outro na Meta e troque aqui.",
        3 | 10 | 200..=299 => "O token não tem permissão para mandar por este número.",
        4 | 80007 | 130429 | 131056 => "O WhatsApp pediu para ir mais devagar.",
        100 | 33 => "A Meta não reconheceu o número. Confira o Phone number ID.",
        131026 => "Este telefone não recebe pelo WhatsApp.",
        131030 => "O número ainda é de teste na Meta, e este telefone não está na lista dele.",
        131047 => {
            "Passou de 24 horas da última resposta da pessoa. Para escrever antes dela, é preciso um modelo aprovado."
        }
        131049 => "A Meta segurou esta mensagem para não cansar a pessoa. Tente outro dia.",
        131050 => "A pessoa pediu para não receber mais.",
        132000 | 132012 => "O modelo tem outra quantidade de espaços. O daqui precisa ter um só, o do texto.",
        132001 => "O modelo não existe, não foi aprovado ou está em outro idioma.",
        132015 | 132016 => "A Meta parou este modelo porque muita gente reclamou dele. Use outro.",
        131048 => {
            "A Meta segurou este número porque muita gente bloqueou ou denunciou. Veja a qualidade dele na Meta."
        }
        133010 => "O número ainda não foi registrado na Meta.",
        _ => "O WhatsApp recusou a mensagem.",
    }
}

fn codigo(v: &Veio) -> i64 {
    serde_json::from_slice::<Value>(&v.corpo)
        .ok()
        .and_then(|j| j["error"]["code"].as_i64())
        .unwrap_or(if v.status == 401 { 190 } else { -1 })
}

/// Pergunta à Meta de quem é o número. Não manda nada para ninguém.
pub async fn prova(app: &App, clinica: Uuid, c: &Campos, s: &Segredos) -> (Vec<Value>, Linha<'static>) {
    let r = chama(
        app,
        clinica,
        &s.token,
        Method::GET,
        &format!("{}?fields=verified_name,display_phone_number", c.numero_id),
        None,
    )
    .await;
    let (certo, texto, erro): (bool, String, Option<&'static str>) = match &r {
        Ok(v) if v.certo() => {
            let j: Value = serde_json::from_slice(&v.corpo).unwrap_or_default();
            let nome = j["verified_name"].as_str().unwrap_or("sem nome").chars().take(80).collect::<String>();
            let numero =
                j["display_phone_number"].as_str().unwrap_or_default().chars().take(30).collect::<String>();
            (true, format!("Fala como {nome}, {numero}."), None)
        }
        Ok(v) => {
            let t = em_palavras(codigo(v));
            (false, t.into(), Some(t))
        }
        Err(Falha::Demorou) => (
            false,
            "A Meta não respondeu em 10 segundos.".into(),
            Some("A Meta não respondeu em 10 segundos."),
        ),
        Err(_) => (
            false,
            "Não deu para falar com a Meta agora.".into(),
            Some("Não deu para falar com a Meta agora."),
        ),
    };
    let (status, ms) =
        r.as_ref().map_or((None, None), |v| (i16::try_from(v.status).ok(), i32::try_from(v.ms).ok()));
    let passos = vec![json!({ "nome": "Número", "certo": certo, "texto": texto })];
    (
        passos,
        Linha {
            ligacao: LIGACAO,
            sentido: "saiu",
            o_que: "Teste da ligação",
            certa: certo,
            status,
            ms,
            erro,
        },
    )
}

#[derive(FromRow)]
struct Mensagem {
    texto: String,
    assunto: String,
    telefone: Option<String>,
    campos: Value,
    segredos: Vec<u8>,
    /// A pessoa escreveu nas últimas 24 horas: dá para responder com texto livre.
    conversa: bool,
    aceita: bool,
    faleceu: bool,
    tentativa: i16,
    /// Alguém pegou, mandou e não voltou para contar.
    perdida: bool,
}

/// 55 na frente quando falta: a Meta quer o número com o país.
pub fn com_pais(t: &str) -> Option<String> {
    let de_fora = t.trim().starts_with('+') && !so_numeros(t).starts_with("55");
    let n = nucleo::registros::telefone_lido(t).unwrap_or_else(|| so_numeros(t));
    match n.len() {
        8..=15 if de_fora => Some(format!("+{n}")),
        10 | 11 => Some(format!("+55{n}")),
        12..=15 => Some(format!("+{n}")),
        _ => None,
    }
}

fn corpo(m: &Mensagem, c: &Campos, para: &str) -> Option<Value> {
    let mut v = json!({ "messaging_product": "whatsapp", "recipient_type": "individual", "to": para });
    if m.conversa {
        v["type"] = "text".into();
        v["text"] = json!({ "preview_url": false, "body": m.texto });
        return Some(v);
    }
    let modelo = c.modelo.as_deref()?;
    // Valor de modelo não pode ter linha nova nem espaço repetido.
    let texto = m.texto.split_whitespace().collect::<Vec<_>>().join(" ");
    v["type"] = "template".into();
    v["template"] = json!({ "name": modelo, "language": { "code": c.idioma },
        "components": [{ "type": "body", "parameters": [{ "type": "text", "text": texto }] }] });
    Some(v)
}

enum Fim {
    Saiu(String),
    DeNovo(i64, String),
    Falhou(String),
}

/// Uma mensagem aprovada. Pega a vez numa transação curta, manda sem nenhuma aberta e conta o que houve em outra.
pub async fn manda(app: &App, clinica: Uuid, id: Uuid) -> Resposta<()> {
    // Antes da transação: a resposta pode vir do banco, e trinta mensagens juntas prenderiam uma conexão cada, à espera de outra.
    let ligadas = crate::comum::ligado(app, clinica, crate::comum::MODULO).await?;
    let mut tx = app.tx_da_clinica(clinica).await?;
    let m: Option<Mensagem> = sqlx::query_as(
        "select m.texto, m.assunto, p.telefone, l.campos, l.segredos, coalesce(f.tentativa, 0::smallint) as tentativa, \
                coalesce(f.situacao = 'mandando', false) as perdida, \
                exists (select 1 from mensagens_recebidas r where fim_do_telefone(r.telefone) = fim_do_telefone(p.telefone) \
                          and r.quando > now() - interval '24 hours') as conversa, \
                coalesce((select c.aceita from consentimentos c where c.paciente_id = m.paciente_id \
                            and c.finalidade = case m.assunto when 'campanha' then 'campanhas' else 'mensagens' end \
                          order by c.quando desc, c.id desc limit 1), true) as aceita, \
                m.assunto in ('campanha', 'confirmacao', 'retorno') and exists (select 1 from pacientes_ficha k \
                  where k.clinica_id = m.clinica_id and k.paciente_id = m.paciente_id and k.falecido_em is not null) as faleceu \
         from mensagens m join pacientes p on p.clinica_id = m.clinica_id and p.id = m.paciente_id \
         join ligacoes l on l.clinica_id = m.clinica_id and l.ligacao = 'whatsapp_oficial' and l.ligada and l.segredos is not null \
         left join mensagens_fora f on f.clinica_id = m.clinica_id and f.mensagem_id = m.id and f.situacao in ('mandando', 'espera') \
         where m.id = $1 and m.situacao = 'aprovada' and m.canal = 'whatsapp' and m.sair_em <= now() \
           and (f.mensagem_id is null or coalesce(f.mandando_ate, f.proxima_em) <= now()) \
         for update of m skip locked",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(m) = m else { return Ok(()) };
    if m.perdida {
        // Pode ter chegado. Mandar outra seria pior do que perguntar a quem aprovou.
        let t = "O servidor parou no meio e não deu para saber se chegou. Confira antes de mandar de novo.";
        guarda(&mut tx, clinica, id, m.tentativa, Fim::Falhou(t.into()), None, None).await?;
        return Ok(tx.commit().await?);
    }
    // O sim pode ter sido retirado depois de aprovada.
    if !m.aceita {
        let t = "Esta pessoa pediu para não receber mensagens.";
        guarda(&mut tx, clinica, id, m.tentativa, Fim::Falhou(t.into()), None, None).await?;
        return Ok(tx.commit().await?);
    }
    // A ficha pode ter mudado depois de aprovada: convite para quem morreu chega na família.
    if m.faleceu {
        let t = "A ficha diz que esta pessoa faleceu.";
        guarda(&mut tx, clinica, id, m.tentativa, Fim::Falhou(t.into()), None, None).await?;
        return Ok(tx.commit().await?);
    }
    // Quem não pode sair agora sai da frente: a fila é uma só para todas as clínicas.
    if !ligadas {
        espera(&mut tx, clinica, id, 10, "As ligações estão desligadas. Esta sai quando voltarem.").await?;
        return Ok(tx.commit().await?);
    }
    if m.assunto == "campanha" && !cabe(&mut tx, clinica, "mensagens_mes").await? {
        espera(&mut tx, clinica, id, 60, "As mensagens do mês acabaram. Esta espera o mês virar.").await?;
        return Ok(tx.commit().await?);
    }
    let c: Campos = serde_json::from_value(m.campos.clone()).unwrap_or_default();
    let pronto =
        m.telefone.as_deref().and_then(com_pais).ok_or("O telefone da ficha está incompleto.").and_then(
            |para| {
                corpo(&m, &c, &para)
                    .ok_or("Para escrever antes da pessoa, cadastre o nome de um modelo aprovado na Meta.")
            },
        );
    let tentativa = m.tentativa + 1;
    // Antes de pegar a vez: sem a chave do cofre a mensagem espera, em vez de parecer que saiu.
    let s: Segredos = match abre(app, clinica, &m.segredos) {
        Ok(s) => s,
        Err(e) => {
            tracing::error!(clinica = %clinica, erro = %e, "o segredo do WhatsApp não abriu");
            espera(&mut tx, clinica, id, 10, "A ligação não abriu. Confira o WhatsApp em Ligações.").await?;
            return Ok(tx.commit().await?);
        }
    };
    let corpo = match pronto {
        Ok(c) => c,
        Err(t) => {
            guarda(&mut tx, clinica, id, tentativa, Fim::Falhou(t.into()), None, None).await?;
            return Ok(tx.commit().await?);
        }
    };
    sqlx::query(
        "insert into mensagens_fora (clinica_id, mensagem_id, situacao, tentativa, mandando_ate) values ($1, $2, 'mandando', $3, now() + interval '45 seconds') \
         on conflict (clinica_id, mensagem_id) do update set situacao = 'mandando', tentativa = $3, mandando_ate = excluded.mandando_ate, \
             proxima_em = null, fora_id = null, erro = null, mudou_em = now()",
    )
    .bind(clinica)
    .bind(id)
    .bind(tentativa)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let r =
        chama(app, clinica, &s.token, Method::POST, &format!("{}/messages", c.numero_id), Some(corpo)).await;
    let (status, ms) =
        r.as_ref().map_or((None, None), |v| (i16::try_from(v.status).ok(), i32::try_from(v.ms).ok()));
    let mut tx = app.tx_da_clinica(clinica).await?;
    guarda(&mut tx, clinica, id, tentativa, que_fim(&r, tentativa), status, ms).await?;
    Ok(tx.commit().await?)
}

pub fn abre(app: &App, clinica: Uuid, fechado: &[u8]) -> Resposta<Segredos> {
    serde_json::from_slice(&app.cofre()?.abre(&assunto(clinica), fechado)?)
        .map_err(|_| Erro::Interno("segredo do WhatsApp torto".into()))
}

fn que_fim(r: &Result<Veio, Falha>, tentativa: i16) -> Fim {
    let de_novo = |t: &str| {
        if tentativa < TENTATIVAS {
            Fim::DeNovo(60 * i64::from(tentativa) * i64::from(tentativa), t.into())
        } else {
            Fim::Falhou(t.into())
        }
    };
    match r {
        Ok(v) if v.certo() => {
            let id = serde_json::from_slice::<Value>(&v.corpo)
                .ok()
                .and_then(|j| j["messages"][0]["id"].as_str().map(str::to_owned));
            // Aceita sem número é aceita assim mesmo: só não vai dar para saber se chegou.
            Fim::Saiu(id.filter(|i| (1..=300).contains(&i.len())).unwrap_or_default())
        }
        Ok(v) => {
            let c = codigo(v);
            let t = em_palavras(c);
            if v.status >= 500 || v.status == 429 || matches!(c, 4 | 80007 | 130429 | 131056) {
                de_novo(t)
            } else {
                Fim::Falhou(t.into())
            }
        }
        Err(Falha::Endereco(_) | Falha::Montagem) => de_novo("Não deu para chegar à Meta."),
        Err(Falha::Demorou | Falha::Caiu) => Fim::Falhou(
            "A Meta não respondeu, e não deu para saber se chegou. Confira antes de mandar de novo.".into(),
        ),
    }
}

async fn espera(
    tx: &mut nucleo::banco::Tx,
    clinica: Uuid,
    id: Uuid,
    minutos: i32,
    porque: &str,
) -> Resposta<()> {
    sqlx::query(
        "insert into mensagens_fora (clinica_id, mensagem_id, situacao, tentativa, proxima_em, erro) \
         values ($1, $2, 'espera', 0, now() + make_interval(mins => $3), $4) \
         on conflict (clinica_id, mensagem_id) do update set situacao = 'espera', proxima_em = excluded.proxima_em, mandando_ate = null, erro = excluded.erro, mudou_em = now()",
    )
    .bind(clinica)
    .bind(id)
    .bind(minutos)
    .bind(porque)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn guarda(
    tx: &mut nucleo::banco::Tx,
    clinica: Uuid,
    id: Uuid,
    tentativa: i16,
    f: Fim,
    status: Option<i16>,
    ms: Option<i32>,
) -> Resposta<()> {
    let (fora, espera, erro, mensagem) = match &f {
        Fim::Saiu(_) => ("saiu", None, None, Some("enviada")),
        Fim::DeNovo(s, t) => ("espera", Some(*s), Some(t.as_str()), None),
        Fim::Falhou(t) => ("falhou", None, Some(t.as_str()), Some("falhou")),
    };
    let numero = match &f {
        Fim::Saiu(n) if !n.is_empty() => Some(n.as_str()),
        _ => None,
    };
    sqlx::query(
        "insert into mensagens_fora (clinica_id, mensagem_id, situacao, fora_id, tentativa, proxima_em, erro) \
         values ($1, $2, $3, $4, $5, now() + make_interval(secs => $6), left($7, 200)) \
         on conflict (clinica_id, mensagem_id) do update set situacao = excluded.situacao, fora_id = excluded.fora_id, tentativa = excluded.tentativa, \
             proxima_em = excluded.proxima_em, mandando_ate = null, erro = excluded.erro, mudou_em = now()",
    )
    .bind(clinica)
    .bind(id)
    .bind(fora)
    .bind(numero)
    .bind(tentativa)
    .bind(espera.map(|s| s as f64))
    .bind(erro)
    .execute(&mut **tx)
    .await?;
    if let Some(m) = mensagem {
        muda_mensagem(tx, clinica, id, m, erro).await?;
    }
    registra(
        tx,
        clinica,
        Linha {
            ligacao: LIGACAO,
            sentido: "saiu",
            o_que: "Mensagem",
            certa: erro.is_none(),
            status,
            ms,
            erro,
        },
    )
    .await
}

/// A mensagem é da tela de mensagens; aqui só anda quem está de pé, e a tela recebe na hora.
pub async fn muda_mensagem(
    tx: &mut nucleo::banco::Tx,
    clinica: Uuid,
    id: Uuid,
    para: &str,
    erro: Option<&str>,
) -> Resposta<()> {
    let acao = if para == "enviada" { "saiu_pela_ligacao" } else { "falhou_pela_ligacao" };
    let detalhe = erro.map(|e| json!({ "erro": e }));
    auditoria::registra_de(tx, clinica, None, acao, "mensagem", Some(id), detalhe).await?;
    sqlx::query(
        "with m as (update mensagens set situacao = $2, enviada_em = case when $2 = 'enviada' then now() end, \
                       tentativas = least(tentativas + 1, 1000), versao = versao + 1 \
                    where id = $1 and (situacao = 'aprovada' or (situacao = 'enviada' and $2 = 'falhou')) returning id, versao) \
         select avisa('mensagem', id, versao) from m",
    )
    .bind(id)
    .bind(para)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// O que a tela pede e o que serve. Segredo em branco é o de antes.
pub fn confere(campos: &Map<String, Value>, antes: Option<Segredos>) -> Resposta<(Campos, Segredos)> {
    let t = |n: &str| {
        campos.get(n).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(str::to_owned)
    };
    if campos
        .keys()
        .any(|k| !matches!(k.as_str(), "numero_id" | "token" | "segredo_do_app" | "modelo" | "idioma"))
    {
        return Err(Erro::invalido("campo_desconhecido", "Há um campo que esta ligação não usa."));
    }
    let numero_id = t("numero_id")
        .filter(|n| (5..=30).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| {
            Erro::invalido("numero_id_invalido", "O Phone number ID só tem números, e não é o telefone.")
        })?;
    let modelo = t("modelo");
    if modelo.as_ref().is_some_and(|m| {
        m.len() > 512 || !m.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    }) {
        return Err(Erro::invalido(
            "modelo_invalido",
            "O nome do modelo só tem letras minúsculas, números e traço baixo.",
        ));
    }
    let idioma = t("idioma").unwrap_or_else(|| "pt_BR".into());
    if idioma.len() > 12 || !idioma.bytes().all(|b| b.is_ascii_alphabetic() || b == b'_') {
        return Err(Erro::invalido("idioma_invalido", "O idioma é como pt_BR."));
    }
    let segredo = |n: &str, antes: Option<String>, falta: &'static str| {
        t(n).or(antes)
            .filter(|s| (16..=1000).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_graphic()))
            .ok_or_else(|| Erro::invalido("falta_segredo", falta))
    };
    let token = segredo("token", antes.as_ref().map(|a| a.token.clone()), "Cole o token inteiro.")?;
    let segredo_do_app = segredo(
        "segredo_do_app",
        antes.map(|a| a.segredo_do_app),
        "Cole a chave secreta do aplicativo inteira.",
    )?;
    Ok((Campos { numero_id, modelo, idioma }, Segredos { token, segredo_do_app }))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn telefone_vai_com_o_pais() {
        assert_eq!(com_pais("(11) 90000-0001").as_deref(), Some("+5511900000001"));
        assert_eq!(com_pais("5511900000001").as_deref(), Some("+5511900000001"));
        assert_eq!(com_pais("011 90000-0001").as_deref(), Some("+5511900000001"));
        assert_eq!(com_pais("011 3000-0001").as_deref(), Some("+551130000001"));
        assert_eq!(com_pais("+351 912 345 678").as_deref(), Some("+351912345678"));
        assert_eq!(com_pais("+1 202 555 0101").as_deref(), Some("+12025550101"));
        assert_eq!(com_pais("90000-0001"), None);
    }

    #[test]
    fn resposta_perdida_nao_manda_duas_vezes() {
        assert!(matches!(que_fim(&Err(Falha::Demorou), 1), Fim::Falhou(_)));
        let v = |status, corpo: &str| {
            Ok(Veio { status, corpo: corpo.as_bytes().to_vec(), ms: 1, espera_s: None })
        };
        assert!(
            matches!(que_fim(&v(200, r#"{"messages":[{"id":"wamid.A"}]}"#), 1), Fim::Saiu(n) if n == "wamid.A")
        );
        assert!(matches!(que_fim(&v(503, ""), 1), Fim::DeNovo(60, _)));
        assert!(matches!(que_fim(&v(503, ""), 3), Fim::Falhou(_)));
        assert!(
            matches!(que_fim(&v(400, r#"{"error":{"code":131047}}"#), 1), Fim::Falhou(t) if t.contains("24 horas"))
        );
        assert!(matches!(que_fim(&v(400, r#"{"error":{"code":130429}}"#), 1), Fim::DeNovo(..)));
    }

    #[test]
    fn segredo_em_branco_fica_o_de_antes() {
        let c = |v: Value| {
            confere(
                v.as_object().unwrap(),
                Some(Segredos { token: "t".repeat(20), segredo_do_app: "s".repeat(32) }),
            )
        };
        let (campos, s) = c(json!({ "numero_id": "106540352242922", "token": "" })).ok().unwrap();
        assert_eq!((campos.idioma.as_str(), s.token.len()), ("pt_BR", 20));
        assert!(c(json!({ "numero_id": "+55 11" })).is_err());
        assert!(c(json!({ "numero_id": "106540352242922", "banco": "x" })).is_err());
        assert!(confere(json!({ "numero_id": "106540352242922" }).as_object().unwrap(), None).is_err());
    }
}
