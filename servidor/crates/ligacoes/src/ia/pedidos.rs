//! O que a IA quer mudar espera aqui até uma pessoa decidir. Antes de entrar na fila o pedido é ensaiado pela mesma regra
//! que vai executá-lo, e o ensaio é jogado fora: ninguém recebe para aprovar o que não daria certo. Aprovado, roda a
//! mesma função da API aberta, no passo de quem aprovou, e volta pelo mesmo histórico.

use std::sync::Arc;

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Resposta, Sessao,
    auditoria::registra_de,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos::publica,
    novo_id,
    sessao::{Quem, resume},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::{FromRow, types::Json as J};
use uuid::Uuid;

use super::ferramentas::{FERRAMENTAS, Ferramenta};
use crate::{
    aberta::{Chave, Ped, Rota, Vagas, campos::confere},
    comum::{Hora, anota, texto},
    ia::exige_modulo,
};

pub const EVENTO: &str = "pedido_ia";
/// Fila maior que isto ninguém lê: vira aprovar sem olhar.
const NA_FILA: i64 = 30;
const PAGINA: usize = 50;

#[derive(FromRow)]
pub struct Andamento {
    numero: i32,
    ferramenta: String,
    situacao: String,
    expira_em: Hora,
    ajustado: bool,
    recado: Option<String>,
    feito: Option<Uuid>,
}
impl Andamento {
    pub fn json(&self) -> Value {
        json!({ "pedido": self.numero, "ferramenta": self.ferramenta, "situacao": self.situacao, "vence_em": self.expira_em,
            "ajustado": self.ajustado, "recado": self.recado, "id": self.feito })
    }
}

macro_rules! andamento {
    ($depois:literal) => {
        concat!(
            "select p.numero, p.ferramenta, case when p.situacao = 'espera' and p.expira_em <= now() then 'vencido' \
                    when s.desfeito_em is not null then 'desfeito' else p.situacao end as situacao, p.expira_em, p.ajustado, p.recado, p.feito \
             from ligacoes_ia_pedidos p left join passos s on s.clinica_id = p.clinica_id and s.id = p.passo where p.chave_id = $1 ",
            $depois
        )
    };
}

/// Só os da própria chave: uma IA não sabe o que a outra pediu.
pub async fn andam(tx: &mut Tx, chave: Uuid, numero: Option<i64>) -> Resposta<Vec<Andamento>> {
    Ok(sqlx::query_as(andamento!("and ($2::int8 is null or p.numero = $2) order by p.numero desc limit 20"))
        .bind(chave)
        .bind(numero)
        .fetch_all(&mut **tx)
        .await?)
}

/// Como está agora o que o pedido quer mudar. A versão anda até quando se grava o mesmo valor: não conta.
async fn retrato(tx: &mut Tx, alvo: Option<Uuid>) -> Resposta<Option<String>> {
    Ok(sqlx::query_scalar(
        "select md5((to_jsonb(c) - 'versao')::text) from compromissos c where id = $1 \
         union all select md5((to_jsonb(p) - 'versao')::text) from pacientes p where id = $1",
    )
    .bind(alvo)
    .fetch_optional(&mut **tx)
    .await?)
}

/// Põe na fila. O mesmo pedido, repetido enquanto espera, devolve o que já está lá.
pub async fn pede(p: &Ped, r: &Rota, f: &Ferramenta, por_que: Option<String>) -> Resposta<Andamento> {
    let por_que = texto(por_que, 300, "Por quê")?;
    let mut ensaio = p.app.tx_do_paciente(p.clinica.id).await?;
    let antes = retrato(&mut ensaio, p.id).await?;
    let deu = (r.faz)(p, &mut ensaio).await;
    // Com erro no ensaio a transação já não lê mais nada.
    let igual = deu.is_ok() && antes.is_some() && antes == retrato(&mut ensaio, p.id).await?;
    ensaio.rollback().await?;
    deu?;
    if igual {
        return Err(Erro::conflito("nada_muda", "Já está assim na clínica. Não há o que pedir."));
    }

    let corpo = Value::Object(p.corpo.clone());
    let resumo = resume(&format!("{} {:?} {corpo}", f.nome, p.id));
    let mut tx = p.app.tx_da_clinica(p.clinica.id).await?;
    // Uma fila por clínica: o número anda de um em um, e o teto não passa com pedidos juntos.
    sqlx::query("select pg_advisory_xact_lock(hashtextextended('ia/' || $1::text, 0))")
        .bind(p.clinica.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("update ligacoes_ia_pedidos set situacao = 'vencido', versao = versao + 1 where situacao = 'espera' and expira_em <= now()")
        .execute(&mut *tx)
        .await?;
    let ja: Option<i32> = sqlx::query_scalar(
        "select numero from ligacoes_ia_pedidos where chave_id = $1 and resumo = $2 and situacao = 'espera'",
    )
    .bind(p.chave.id)
    .bind(resumo.as_slice())
    .fetch_optional(&mut *tx)
    .await?;
    let numero = if let Some(n) = ja {
        n
    } else {
        let id = novo_id();
        // Vence em um dia, ou quando o horário começa, o que vier antes.
        let novo: Option<i32> = sqlx::query_scalar(
            "insert into ligacoes_ia_pedidos (clinica_id, id, numero, chave_id, ferramenta, alvo, corpo, por_que, resumo, expira_em) \
             select $1, $2, coalesce((select max(numero) from ligacoes_ia_pedidos), 0) + 1, $3, $4, $5, $6, $7, $8, \
                    least(now() + interval '1 day', ($6->>'comeca_em')::timestamptz, (select inicio from compromissos where id = $5)) \
             where (select count(*) from ligacoes_ia_pedidos where chave_id = $3 and situacao = 'espera') < $9 returning numero",
        )
        .bind(p.clinica.id)
        .bind(id)
        .bind(p.chave.id)
        .bind(f.nome)
        .bind(p.id)
        .bind(&corpo)
        .bind(por_que)
        .bind(resumo.as_slice())
        .bind(NA_FILA)
        .fetch_optional(&mut *tx)
        .await?;
        let n = novo.ok_or_else(|| {
            Erro::conflito(
                "fila_cheia",
                format!(
                    "Já há {NA_FILA} pedidos esperando a clínica. Espere alguém decidir antes de pedir mais."
                ),
            )
        })?;
        publica(&mut tx, p.clinica.id, EVENTO, id, 1).await?;
        n
    };
    let a = andam(&mut tx, p.chave.id, Some(numero.into())).await?;
    tx.commit().await?;
    a.into_iter().next().ok_or(Erro::NaoEncontrado)
}

/// O que esta pessoa aprova é o que ela mesma poderia fazer. Quem cuida das ligações vê tudo.
fn dela(s: &Sessao) -> Vec<&'static str> {
    FERRAMENTAS
        .iter()
        .filter(|f| !f.aprova.is_empty() && f.aprova.iter().all(|p| s.permissoes.tem(*p)))
        .map(|f| f.nome)
        .collect()
}

async fn entra(app: &App, s: &Sessao) -> Resposta<Vec<&'static str>> {
    exige_modulo(app, s).await?;
    let l = dela(s);
    if l.is_empty() { Err(Erro::SemAcesso) } else { Ok(l) }
}

#[derive(FromRow)]
struct Linha {
    id: Uuid,
    numero: i32,
    versao: i32,
    chave_id: Uuid,
    ia: String,
    ferramenta: String,
    alvo: Option<Uuid>,
    corpo: J<Map<String, Value>>,
    por_que: Option<String>,
    situacao: String,
    criado_em: Hora,
    expira_em: Hora,
    ajustado: bool,
    decidido_em: Option<Hora>,
    decidido_por: Option<String>,
    recado: Option<String>,
    feito: Option<Uuid>,
    passo: Option<Uuid>,
    inicio: Option<Hora>,
    c_situacao: Option<String>,
    paciente_id: Option<Uuid>,
    paciente: Option<String>,
    tipo: Option<String>,
    tipo_id: Option<Uuid>,
    profissional: Option<String>,
    profissional_id: Option<Uuid>,
    ficha: Option<J<Map<String, Value>>>,
    visto: Option<i32>,
}

macro_rules! linha {
    ($depois:literal) => {
        concat!(
            "select p.id, p.numero, p.versao, p.chave_id, k.nome as ia, p.ferramenta, p.alvo, p.corpo, p.por_que, \
                case when p.situacao = 'espera' and (p.expira_em <= now() or k.cortada_em is not null or k.expira_em <= now()) then 'vencido' \
                     when s.desfeito_em is not null then 'desfeito' else p.situacao end as situacao, \
                p.criado_em, p.expira_em, p.ajustado, p.decidido_em, u.nome as decidido_por, p.recado, p.feito, p.passo, \
                coalesce(c.inicio, (p.corpo->>'comeca_em')::timestamptz) as inicio, c.situacao as c_situacao, \
                coalesce(q.id, f.id) as paciente_id, \
                coalesce(q.nome_social, q.nome, f.nome_social, f.nome, p.corpo->'paciente'->>'nome', p.corpo->>'nome') as paciente, \
                t.nome as tipo, t.id as tipo_id, d.nome as profissional, d.id as profissional_id, \
                case when f.id is not null then jsonb_build_object('nome', f.nome, 'nome_social', f.nome_social, 'nascimento', f.nascimento, 'cpf', f.cpf, \
                     'telefone', f.telefone, 'email', f.email, 'convenio', f.convenio, 'convenio_validade', f.convenio_validade) end as ficha, \
                coalesce(c.versao, f.versao) as visto \
             from ligacoes_ia_pedidos p \
                join ligacoes_chaves k on k.clinica_id = p.clinica_id and k.id = p.chave_id \
                left join usuarios u on u.clinica_id = p.clinica_id and u.id = p.decidido_por \
                left join passos s on s.clinica_id = p.clinica_id and s.id = p.passo \
                left join compromissos c on c.clinica_id = p.clinica_id and c.id = p.alvo \
                left join pacientes f on f.clinica_id = p.clinica_id and f.id = p.alvo \
                left join pacientes q on q.clinica_id = p.clinica_id and q.id = coalesce(c.paciente_id, (p.corpo->'paciente'->>'id')::uuid) \
                left join tipos_atendimento t on t.clinica_id = p.clinica_id and t.id = coalesce(c.tipo_id, (p.corpo->>'tipo_id')::uuid) \
                left join profissionais d on d.clinica_id = p.clinica_id and d.id = coalesce(c.profissional_id, (p.corpo->>'profissional_id')::uuid) ",
            $depois
        )
    };
}

impl Linha {
    /// Campo por campo, o que está e o que ficaria. Só enquanto espera: depois, o "antes" já é outro.
    fn mudancas(&self) -> Vec<Value> {
        let l = |campo: &str, antes: Value, depois: Value| json!({ "campo": campo, "antes": antes, "depois": depois });
        match self.ferramenta.as_str() {
            "confirmar_horario" => vec![l("situacao", json!(self.c_situacao), "confirmado".into())],
            "desmarcar_horario" => vec![
                l("situacao", json!(self.c_situacao), "cancelado".into()),
                l("motivo", Value::Null, self.corpo.0.get("motivo").cloned().unwrap_or_default()),
            ],
            "marcar_horario" => {
                let quem = self.corpo.0.get("paciente").and_then(Value::as_object);
                quem.into_iter()
                    .flatten()
                    .filter(|(k, v)| !matches!(k.as_str(), "id" | "nome") && !v.is_null())
                    .map(|(k, v)| l(k, Value::Null, v.clone()))
                    .collect()
            }
            _ => {
                let vazia = Map::new();
                let antes = self.ficha.as_ref().map_or(&vazia, |f| &f.0);
                self.corpo
                    .0
                    .iter()
                    .filter(|(k, _)| !matches!(k.as_str(), "id" | "versao"))
                    .filter(|(k, v)| antes.get(*k).unwrap_or(&Value::Null) != *v)
                    .map(|(k, v)| l(k, antes.get(k).cloned().unwrap_or_default(), v.clone()))
                    .collect()
            }
        }
    }
    fn json(&self, aprova: &[&str]) -> Value {
        let espera = self.situacao == "espera";
        let f = FERRAMENTAS.iter().find(|f| f.nome == self.ferramenta);
        json!({ "id": self.id, "numero": self.numero, "versao": self.versao, "ia": { "id": self.chave_id, "nome": self.ia },
            "ferramenta": self.ferramenta, "titulo": f.map(|f| f.titulo), "por_que": self.por_que, "situacao": self.situacao,
            "criado_em": self.criado_em, "vence_em": self.expira_em, "ajustado": self.ajustado, "decidido_em": self.decidido_em,
            "decidido_por": self.decidido_por, "recado": self.recado,
            "quem": self.paciente, "paciente_id": self.paciente_id, "tipo": self.tipo, "profissional": self.profissional, "quando": self.inicio,
            // Para mostrar o dia em volta e trocar a hora antes de aprovar.
            "tipo_id": self.tipo_id, "profissional_id": self.profissional_id,
            "mudancas": if espera { self.mudancas() } else { vec![] },
            "visto": self.visto, "pode": espera && aprova.contains(&self.ferramenta.as_str()),
            "tem_volta": f.is_some_and(|f| !f.sempre_pede), "passo": self.passo, "alvo": self.alvo, "feito": self.feito })
    }
}

#[derive(Deserialize)]
pub struct Filtro {
    /// `espera`, que é o de sempre, ou `decididos`.
    situacao: Option<String>,
    cursor: Option<Uuid>,
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    let aprova = entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let decididos = match f.situacao.as_deref() {
        None | Some("espera") => false,
        Some("decididos") => true,
        _ => return Err(Erro::invalido("situacao_desconhecida", "Escolha espera ou decididos.")),
    };
    // Na fila, o que vence primeiro. No que já foi, o mais novo.
    let mut l: Vec<Linha> = if decididos {
        sqlx::query_as(linha!(
            "where p.ferramenta = any($1) and ($2::uuid is null or p.id < $2) and (p.situacao <> 'espera' or p.expira_em <= now()) order by p.id desc limit 51"
        ))
        .bind(&aprova)
        .bind(f.cursor)
        .fetch_all(&mut *tx)
        .await?
    } else {
        sqlx::query_as(linha!(
            "where p.ferramenta = any($1) and p.situacao = 'espera' and p.expira_em > now() and k.cortada_em is null and k.expira_em > now() \
             order by p.expira_em, p.id limit 51"
        ))
        .bind(&aprova)
        .fetch_all(&mut *tx)
        .await?
    };
    tx.commit().await?;
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let cursor = l.last().filter(|_| mais && decididos).map(|x| x.id);
    Ok(Json(json!({ "itens": l.iter().map(|x| x.json(&aprova)).collect::<Vec<_>>(), "cursor": cursor })))
}

async fn um(tx: &mut Tx, id: Uuid, aprova: &[&str]) -> Resposta<Value> {
    let l: Linha = sqlx::query_as(linha!("where p.id = $1 and p.ferramenta = any($2)"))
        .bind(id)
        .bind(aprova)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    Ok(l.json(aprova))
}

#[derive(FromRow)]
struct Parado {
    numero: i32,
    ferramenta: String,
    alvo: Option<Uuid>,
    corpo: J<Map<String, Value>>,
    situacao: String,
    versao: i32,
    venceu: bool,
    chave_id: Uuid,
    nome: String,
    criada_por: Uuid,
    alcance: Vec<String>,
    chave_vale_ate: Hora,
    modo: Option<String>,
    visto: Option<i32>,
}

/// Trava o pedido e confere se ainda espera. Duas pessoas ao mesmo tempo: a segunda ouve que já foi decidido.
async fn segura(tx: &mut Tx, id: Uuid, versao: i32, aprova: &[&str]) -> Resposta<Parado> {
    let p: Parado = sqlx::query_as(
        "select p.numero, p.ferramenta, p.alvo, p.corpo, p.situacao, p.versao, \
                (p.expira_em <= now() or k.cortada_em is not null or k.expira_em <= now()) as venceu, \
                k.id as chave_id, k.nome, k.criada_por, k.alcance, k.expira_em as chave_vale_ate, k.modo, \
                coalesce((select versao from compromissos where id = p.alvo), (select versao from pacientes where id = p.alvo)) as visto \
         from ligacoes_ia_pedidos p join ligacoes_chaves k on k.clinica_id = p.clinica_id and k.id = p.chave_id \
         where p.id = $1 and p.ferramenta = any($2) for update of p",
    )
    .bind(id)
    .bind(aprova)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if p.situacao != "espera" {
        return Err(Erro::conflito("ja_decidido", "Outra pessoa já decidiu este pedido."));
    }
    if p.venceu {
        return Err(Erro::conflito(
            "pedido_vencido",
            "Este pedido venceu. Se ainda precisar, a IA pede de novo.",
        ));
    }
    if p.versao != versao {
        return Err(Erro::VersaoAntiga);
    }
    Ok(p)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sim {
    versao: i32,
    /// A versão do horário ou da ficha que a pessoa viu na tela. Mudou depois disso, ela confere de novo.
    visto: Option<i32>,
    /// O que ela ajustou, campo a campo.
    corpo: Option<Map<String, Value>>,
}

pub async fn aprova(app: App, vagas: Vagas, s: Arc<Sessao>, id: Uuid, sim: Sim) -> Resposta<Json<Value>> {
    let aprova = entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let p = segura(&mut tx, id, sim.versao, &aprova).await?;
    if p.visto != sim.visto {
        return Err(Erro::VersaoAntiga);
    }
    let f = FERRAMENTAS.iter().find(|f| f.nome == p.ferramenta).ok_or(Erro::NaoEncontrado)?;
    let r = f.rota().ok_or(Erro::NaoEncontrado)?;
    let mut corpo = p.corpo.0;
    let ajustado = sim.corpo.is_some_and(|novo| {
        let antes = corpo.clone();
        corpo.extend(novo);
        corpo != antes
    });
    if let (Some(v), Some(x)) = (p.visto, corpo.get_mut("versao")) {
        // A IA leu a ficha há horas. Quem vale é a que a pessoa acabou de ver.
        *x = v.into();
    }
    confere(r.corpo, &corpo)?;
    let chave = Chave {
        id: p.chave_id,
        nome: p.nome,
        criada_por: p.criada_por,
        alcance: p.alcance,
        expira_em: p.chave_vale_ate.0,
        restam: None,
        modo: p.modo,
    };
    let quem = chave.quem();
    let pedido = Ped {
        app: app.clone(),
        clinica: s.clinica.clone(),
        chave,
        id: p.alvo,
        busca: Map::new(),
        corpo: corpo.clone(),
        vagas,
    };
    let (_, sai) = (r.faz)(&pedido, &mut tx).await?;
    // Depois da ação: a primeira linha do histórico dá nome ao passo, e o passo é o da ação.
    anota(
        &mut tx,
        &s,
        "aprovou",
        "pedido_ia",
        Some(id),
        json!({ "numero": p.numero, "o_que": f.titulo, "chave": quem, "ajustado": ajustado }),
    )
    .await?;
    let feito = sai["id"].as_str().and_then(|t| t.parse::<Uuid>().ok());
    let versao: i32 = sqlx::query_scalar(
        "update ligacoes_ia_pedidos set situacao = 'aprovado', decidido_em = now(), decidido_por = $2, corpo = $3, ajustado = $4, feito = $5, \
                passo = nullif(current_setting('app.passo', true), '')::uuid, versao = versao + 1 where id = $1 returning versao",
    )
    .bind(id)
    .bind(s.usuario)
    .bind(Value::Object(corpo))
    .bind(ajustado)
    .bind(feito)
    .fetch_one(&mut *tx)
    .await?;
    publica(&mut tx, s.clinica.id, EVENTO, id, versao).await?;
    let v = um(&mut tx, id, &aprova).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nao {
    versao: i32,
    recado: Option<String>,
}

pub async fn recusa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(n): Corpo<Nao>,
) -> Resposta<Json<Value>> {
    let aprova = entra(&app, &s).await?;
    let recado = texto(n.recado, 300, "Recado")?;
    if recado.as_ref().is_some_and(|r| r.chars().count() < 3) {
        return Err(Erro::invalido("recado_curto", "Escreva o recado inteiro, ou deixe em branco."));
    }
    let mut tx = app.tx(&s).await?;
    let p = segura(&mut tx, id, n.versao, &aprova).await?;
    let versao: i32 = sqlx::query_scalar(
        "update ligacoes_ia_pedidos set situacao = 'recusado', decidido_em = now(), decidido_por = $2, recado = $3, versao = versao + 1 \
         where id = $1 returning versao",
    )
    .bind(id)
    .bind(s.usuario)
    .bind(recado)
    .fetch_one(&mut *tx)
    .await?;
    let titulo = FERRAMENTAS.iter().find(|f| f.nome == p.ferramenta).map(|f| f.titulo);
    let detalhe =
        json!({ "numero": p.numero, "o_que": titulo, "chave": { "id": p.chave_id, "nome": p.nome } });
    anota(&mut tx, &s, "recusou", "pedido_ia", Some(id), detalhe).await?;
    publica(&mut tx, s.clinica.id, EVENTO, id, versao).await?;
    let v = um(&mut tx, id, &aprova).await?;
    tx.commit().await?;
    Ok(Json(v))
}

/// A chave saiu: o que ela pediu não espera mais ninguém.
pub async fn larga(tx: &mut Tx, chave: Uuid) -> Resposta<()> {
    sqlx::query("update ligacoes_ia_pedidos set situacao = 'vencido', versao = versao + 1 where chave_id = $1 and situacao = 'espera'")
        .bind(chave)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Corta sem ninguém da equipe no pedido: a própria IA saiu, ou alguém usou um passe que já tinha sido trocado.
pub async fn corta_sozinho(tx: &mut Tx, clinica: Uuid, chave: Uuid, motivo: &str) -> Resposta<()> {
    let nome: Option<String> = sqlx::query_scalar(
        "update ligacoes_chaves set cortada_em = now(), cortada_por = criada_por, cortada_motivo = $2, versao = versao + 1 \
         where id = $1 and cortada_em is null returning nome",
    )
    .bind(chave)
    .bind(motivo)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(nome) = nome {
        let detalhe = json!({ "nome": nome, "motivo": motivo });
        registra_de(tx, clinica, None, "cortou", "chave", Some(chave), Some(detalhe)).await?;
        larga(tx, chave).await?;
    }
    Ok(())
}
