//! Mensagens para o paciente. Nada sai sem alguém aprovar. Com o WhatsApp oficial ligado, a aprovada vai por ele
//! (crate `ligacoes`); sem canal, alguém copia e manda pelo telefone da clínica.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::tipos::{Citado, Hora, Lista, exige_texto, traduz};

const PAGINA: usize = 50;
/// O que a tela diz ao lado da mensagem, conforme a clínica tenha ou não o WhatsApp oficial de pé.
fn aviso(situacao: &str, sozinha: bool) -> &'static str {
    match (situacao, sozinha) {
        ("enviada", _) => "Esta mensagem já foi.",
        ("cancelada", _) => "Esta mensagem não vai sair.",
        ("aprovada", true) => "Sai pelo WhatsApp da clínica na hora marcada.",
        (_, true) => "Nada foi enviado. Depois de aprovada, sai pelo WhatsApp da clínica na hora marcada.",
        _ => "Nada foi enviado. A clínica não tem canal contratado: copie o texto e mande pelo telefone.",
    }
}
const SITUACOES: [&str; 5] = ["pronta", "aprovada", "enviada", "falhou", "cancelada"];

#[derive(FromRow)]
struct Linha {
    id: Uuid,
    paciente_id: Uuid,
    paciente: String,
    telefone: Option<String>,
    pode: Option<bool>,
    canal: String,
    texto: String,
    situacao: String,
    assunto: String,
    assunto_id: Option<Uuid>,
    sair_em: Hora,
    aprovada_por: Option<String>,
    enviada_em: Option<Hora>,
    criada_em: Hora,
    versao: i32,
    sozinha: bool,
}

#[derive(Serialize)]
pub struct Mensagem {
    id: Uuid,
    paciente: Option<Citado>,
    telefone: Option<String>,
    /// O que o paciente respondeu sobre receber mensagens. Nulo é que ninguém perguntou.
    paciente_aceita: Option<bool>,
    canal: String,
    texto: String,
    situacao: String,
    assunto: String,
    assunto_id: Option<Uuid>,
    sair_em: Hora,
    aprovada_por: Option<String>,
    enviada_em: Option<Hora>,
    criada_em: Hora,
    /// Verdade quando a clínica ligou o WhatsApp oficial e a mensagem ainda pode sair por ele.
    sai_sozinha: bool,
    aviso: &'static str,
    versao: i32,
}

impl Linha {
    fn para(self, s: &Sessao) -> Mensagem {
        let ve = s.permissoes.tem(Permissao::VerFichaPaciente);
        Mensagem {
            paciente: Citado::para(s, Some(self.paciente_id), Some(self.paciente)),
            telefone: self.telefone.filter(|_| ve),
            paciente_aceita: self.pode,
            sai_sozinha: self.sozinha && matches!(&*self.situacao, "pronta" | "aprovada"),
            aviso: aviso(&self.situacao, self.sozinha),
            id: self.id,
            canal: self.canal,
            texto: self.texto,
            situacao: self.situacao,
            assunto: self.assunto,
            assunto_id: self.assunto_id,
            sair_em: self.sair_em,
            aprovada_por: self.aprovada_por,
            enviada_em: self.enviada_em,
            criada_em: self.criada_em,
            versao: self.versao,
        }
    }
}

macro_rules! mensagem {
    ($de:literal) => {
        concat!(
            "select m.id, m.paciente_id, coalesce(p.nome_social, p.nome) as paciente, p.telefone, m.canal, m.texto, \
                    m.situacao, m.assunto, m.assunto_id, m.sair_em, u.nome as aprovada_por, m.enviada_em, m.criada_em, \
                    m.versao, m.canal = 'whatsapp' and exists (select 1 from ligacoes l where l.ligacao = 'whatsapp_oficial' \
                       and l.ligada and l.segredos is not null and not exists (select 1 from ligacoes_paradas x \
                         where x.ligacao = l.ligacao)) as sozinha, (select c.aceita from consentimentos c where c.paciente_id = m.paciente_id \
                       and c.finalidade = case m.assunto when 'campanha' then 'campanhas' else 'mensagens' end \
                       order by c.quando desc, c.id desc limit 1) as pode \
             from (",
            $de,
            ") m join pacientes p on p.clinica_id = m.clinica_id and p.id = m.paciente_id \
             left join usuarios u on u.clinica_id = m.clinica_id and u.id = m.aprovada_por \
             order by m.criada_em desc, m.id desc"
        )
    };
}

#[derive(Deserialize)]
pub struct Filtro {
    situacao: Option<String>,
    cursor: Option<Uuid>,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Lista<Mensagem>>> {
    s.exige(Permissao::GerenciarCampanhas)?;
    let situacao = f.situacao.as_deref().unwrap_or("pronta");
    if !SITUACOES.contains(&situacao) {
        return Err(Erro::invalido("situacao_desconhecida", "Escolha uma situação da lista."));
    }
    let mut tx = app.tx(&s).await?;
    let q = if f.cursor.is_some() {
        sqlx::query_as(mensagem!(
            "select * from mensagens where situacao = $1 and (criada_em, id) < \
               (select criada_em, id from mensagens where id = $3) order by criada_em desc, id desc limit $2"
        ))
    } else {
        sqlx::query_as(mensagem!(
            "select * from mensagens where situacao = $1 and $3::uuid is null \
             order by criada_em desc, id desc limit $2"
        ))
    };
    let l: Vec<Linha> = q.bind(situacao).bind(PAGINA as i64 + 1).bind(f.cursor).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    let l = l.into_iter().map(|l| l.para(&s)).collect();
    Ok(Json(Lista::corta(l, PAGINA, |m: &Mensagem| m.id)))
}

async fn uma(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Mensagem> {
    let l: Option<Linha> = sqlx::query_as(mensagem!("select * from mensagens where id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;
    l.map(|l| l.para(s)).ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    paciente_id: Uuid,
    texto: String,
    assunto: Assunto,
    assunto_id: Option<Uuid>,
    sair_em: Option<Hora>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Assunto {
    Confirmacao,
    Aviso,
    Retorno,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Mensagem>)> {
    s.exige(Permissao::GerenciarCampanhas)?;
    let texto = exige_texto(n.texto, 2, 2000, "Mensagem")?;
    let assunto = match n.assunto {
        Assunto::Confirmacao => "confirmacao",
        Assunto::Aviso => "aviso",
        Assunto::Retorno => "retorno",
    };
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    sqlx::query(
        "with m as (insert into mensagens (clinica_id, id, paciente_id, texto, assunto, assunto_id, sair_em) \
                    values ($1, $2, $3, $4, $5, $6, coalesce($7, now())) \
                    on conflict (clinica_id, id) do nothing returning id), \
              h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    select $1, id_em_ordem(), $8, 'criou', 'mensagem', id, \
                           jsonb_build_object('paciente_id', $3::uuid, 'assunto', $5::text) from m) \
         select avisa('mensagem', id, 1) from m",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(n.paciente_id)
    .bind(&texto)
    .bind(assunto)
    .bind(n.assunto_id)
    .bind(n.sair_em)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    let m = uma(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(m)))
}

#[derive(Deserialize)]
pub struct Versao {
    versao: i32,
}

/// De onde a mensagem pode vir e o recado quando não pode.
async fn passa(app: &App, s: &Sessao, id: Uuid, versao: i32, para: &'static str) -> Resposta<Json<Mensagem>> {
    s.exige(Permissao::GerenciarCampanhas)?;
    let (de, acao): (&[&str], _) = match para {
        "aprovada" => (&["pronta", "falhou"], "aprovou"),
        "enviada" => (&["aprovada"], "mandou_por_fora"),
        _ => (&["pronta", "aprovada", "falhou"], "cancelou"),
    };
    let mut tx = app.tx(s).await?;
    let mudou = sqlx::query(
        "with m as (update mensagens m set situacao = $3, versao = versao + 1, \
                      aprovada_por = case when $3 = 'aprovada' then $4 else aprovada_por end, \
                      enviada_em = case when $3 = 'enviada' then now() end \
                    where id = $1 and versao = $2 and situacao = any ($5) \
                      and ($3 <> 'aprovada' or coalesce((select c.aceita from consentimentos c \
                             where c.paciente_id = m.paciente_id \
                               and c.finalidade = case m.assunto when 'campanha' then 'campanhas' else 'mensagens' end \
                             order by c.quando desc, c.id desc limit 1), m.assunto <> 'campanha')) \
                      and ($3 <> 'aprovada' or m.assunto not in ('campanha', 'confirmacao', 'retorno') \
                           or not exists (select 1 from pacientes_ficha f where f.paciente_id = m.paciente_id and f.falecido_em is not null)) \
                    returning clinica_id, id, versao), \
              h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
                    select clinica_id, id_em_ordem(), $4, $6, 'mensagem', id from m) \
         select avisa('mensagem', id, versao) from m",
    )
    .bind(id)
    .bind(versao)
    .bind(para)
    .bind(s.usuario)
    .bind(de)
    .bind(acao)
    .fetch_optional(&mut *tx)
    .await?
    .is_some();
    let m = uma(&mut tx, s, id).await?;
    let faleceu: bool = sqlx::query_scalar(
        "select exists (select 1 from mensagens m join pacientes_ficha f on f.paciente_id = m.paciente_id \
           where m.id = $1 and f.falecido_em is not null)",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    if mudou {
        return Ok(Json(m));
    }
    if m.versao != versao {
        return Err(Erro::VersaoAntiga);
    }
    if para == "aprovada" && m.paciente_aceita == Some(false) {
        return Err(Erro::conflito("paciente_nao_quer", "Esta pessoa pediu para não receber mensagens."));
    }
    if para == "aprovada" && faleceu && de.contains(&m.situacao.as_str()) {
        return Err(Erro::conflito(
            "pessoa_faleceu",
            "A ficha diz que esta pessoa faleceu. Tire esta mensagem da fila.",
        ));
    }
    Err(Erro::conflito("fora_de_hora", "A situação desta mensagem não permite isto."))
}

pub async fn aprova(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Versao>,
) -> Resposta<Json<Mensagem>> {
    passa(&app, &s, id, v.versao, "aprovada").await
}

/// A pessoa copiou e mandou por fora. É ela quem diz: o sistema não tem como saber.
pub async fn enviada(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Versao>,
) -> Resposta<Json<Mensagem>> {
    passa(&app, &s, id, v.versao, "enviada").await
}

pub async fn cancela(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Versao>,
) -> Resposta<Json<Mensagem>> {
    passa(&app, &s, id, v.versao, "cancelada").await
}
