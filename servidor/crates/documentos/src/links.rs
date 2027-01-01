//! Link para o celular do paciente. O segredo aparece uma vez, para quem criou; o banco guarda só o resumo.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, areas,
    chave::Chave,
    erro::Corpo,
    novo_id,
    sessao::{Quem, novo_token},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::documentos::pode_ler;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Assunto {
    Documento,
    Receita,
    Orcamento,
    Preconsulta,
    Chegada,
    /// O paciente escolhe o próprio horário. O assunto é ele mesmo.
    Agendar,
    Opiniao,
    #[serde(rename = "plano_alimentar")]
    #[sqlx(rename = "plano_alimentar")]
    PlanoAlimentar,
    #[serde(rename = "para_casa")]
    #[sqlx(rename = "para_casa")]
    ParaCasa,
}

impl Assunto {
    pub fn nome(self) -> &'static str {
        match self {
            Self::Documento => "documento",
            Self::Receita => "receita",
            Self::Orcamento => "orcamento",
            Self::Preconsulta => "preconsulta",
            Self::Chegada => "chegada",
            Self::Agendar => "agendar",
            Self::Opiniao => "opiniao",
            Self::PlanoAlimentar => "plano_alimentar",
            Self::ParaCasa => "para_casa",
        }
    }
}

#[derive(Deserialize)]
pub struct Novo {
    assunto: Assunto,
    assunto_id: Uuid,
}

#[derive(sqlx::FromRow)]
struct Alvo {
    paciente_id: Uuid,
    chave: Chave,
    /// A ficha tem o que a chave pede.
    tem_chave: bool,
    /// Está num estado que o paciente pode ver.
    serve: bool,
    /// Só documento: quem assina diz quem pode ler.
    assina: Option<String>,
    /// De quem é o que o link abre, quando é de um profissional, e a área do programa para casa.
    #[sqlx(default)]
    de: Option<Uuid>,
    #[sqlx(default)]
    da_area: Option<String>,
    expira_em: OffsetDateTime,
    agora: OffsetDateTime,
}

/// Quanto cada link vale. Pouco, e nunca depois do assunto: documento até o fim do dia (ou do dia seguinte, quando
/// faltam menos de 2 horas), receita 7 dias, orçamento até a validade dele e no máximo 30 dias (fechado, 30 dias, para ver o que vence), consulta até o
/// fim do dia dela, plano alimentar e programa para casa até ele acabar e no máximo 90 dias. Trava o paciente: dois links do mesmo assunto saem um de cada vez.
macro_rules! alvo {
    ($colunas:literal, $tabela:literal) => {
        concat!(
            "select p.id as paciente_id, k.chave, k.valor is not null as tem_chave, now() as agora, ",
            $colunas,
            " from ",
            $tabela,
            " x join pacientes p on p.id = x.paciente_id cross join lateral chave_do_paciente(p.id) k \
             where x.id = $1 for no key update of p"
        )
    };
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    h: HeaderMap,
    Corpo(e): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let sql = match e.assunto {
        Assunto::Documento => {
            s.exige(Permissao::VerDocumentos)?;
            alvo!(
                "x.situacao in ('emitido', 'aguarda_paciente', 'assinado') \
                    and not exists (select from atendimentos t where t.id = x.atendimento_id and t.enganado_em is not null) as serve, x.assina, \
                 (date_trunc('day', now() at time zone $2 + interval '2 hours') + interval '1 day') at time zone $2 as expira_em, \
                 case when x.assina in ('profissional', 'os_dois') then x.profissional_id end as de",
                "documentos"
            )
        }
        Assunto::Receita => {
            s.exige(Permissao::VerProntuario)?;
            alvo!(
                "x.situacao = 'assinada' and $2 <> '' \
                    and not exists (select from atendimentos t where t.id = x.atendimento_id and t.enganado_em is not null) as serve, null::text as assina, now() + interval '7 days' as expira_em, x.profissional_id as de",
                "receitas"
            )
        }
        Assunto::Orcamento => {
            s.exige(Permissao::VenderPacote)?;
            alvo!(
                "x.situacao in ('enviado', 'fechado') as serve, null::text as assina, case when x.situacao = 'fechado' \
                 then now() + interval '30 days' else least(now() + interval '30 days', \
                 coalesce((x.valido_ate + 1)::timestamp at time zone $2, now() + interval '15 days')) end as expira_em",
                "orcamentos"
            )
        }
        Assunto::Preconsulta => {
            if s.exige(Permissao::EditarAgenda).is_err() {
                s.exige(Permissao::MovimentarFila)?;
            }
            alvo!(
                "x.situacao in ('marcado', 'confirmado', 'chegou') as serve, null::text as assina, \
                 (date_trunc('day', x.inicio at time zone $2) + interval '1 day') at time zone $2 as expira_em, x.profissional_id as de",
                "compromissos"
            )
        }
        // Por vídeo, quem caiu ou perdeu o link volta com a consulta já aberta.
        Assunto::Chegada => {
            if s.exige(Permissao::EditarAgenda).is_err() {
                s.exige(Permissao::MovimentarFila)?;
            }
            alvo!(
                "(x.situacao in ('marcado', 'confirmado', 'chegou') or x.situacao = 'atendimento' and coalesce(x.por_video, \
                     (select y.por_video from tipos_atendimento y where y.id = x.tipo_id))) as serve, null::text as assina, \
                 (date_trunc('day', x.inicio at time zone $2) + interval '1 day') at time zone $2 as expira_em",
                "compromissos"
            )
        }
        Assunto::Agendar => {
            s.exige(Permissao::EditarAgenda)?;
            app.exige_modulo(&s, "agendamento_online").await?;
            alvo!(
                "$2 <> '' as serve, null::text as assina, now() + interval '7 days' as expira_em",
                "(select id, id as paciente_id from pacientes)"
            )
        }
        // Uma por mês: quem vem toda semana não recebe pergunta toda semana.
        Assunto::Opiniao => {
            if s.exige(Permissao::EditarAgenda).is_err() {
                s.exige(Permissao::MovimentarFila)?;
            }
            alvo!(
                "x.situacao = 'finalizado' and $2 <> '' and x.inicio > now() - interval '30 days' and not exists ( \
                     select 1 from opinioes o where o.paciente_id = x.paciente_id and o.quando > now() - interval '30 days') \
                     as serve, null::text as assina, now() + interval '14 days' as expira_em",
                "compromissos"
            )
        }
        // A pessoa segue o plano por semanas: o link dura até ele acabar, e no máximo 90 dias.
        Assunto::PlanoAlimentar => {
            s.exige(Permissao::VerProntuario)?;
            app.exige_modulo(&s, "nutricao").await?;
            alvo!(
                "x.situacao = 'valendo' as serve, null::text as assina, least(now() + interval '90 days', \
                 coalesce((x.ate + 1)::timestamp at time zone $2, now() + interval '90 days')) as expira_em",
                "planos_alimentares"
            )
        }
        Assunto::ParaCasa => {
            s.exige(Permissao::VerProntuario)?;
            app.exige_modulo(&s, "para_casa").await?;
            alvo!(
                "x.situacao = 'andando' as serve, null::text as assina, least(now() + interval '90 days', \
                 coalesce((x.ate + 1)::timestamp at time zone $2, now() + interval '90 days')) as expira_em, x.area as da_area",
                "casa_programas"
            )
        }
    };
    let (segredo, resumo) = novo_token()?;
    let mut tx = app.tx(&s).await?;
    let a = sqlx::query_as::<_, Alvo>(sql)
        .bind(e.assunto_id)
        .bind(&s.clinica.fuso)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    if let Some(assina) = &a.assina {
        pode_ler(&s, assina)?;
    }
    let da_area = areas::de_outra(&mut tx, &s).await?.exige(a.de);
    // A resposta que o paciente já deu só sai por um link de quem poderia lê-la no prontuário.
    let le =
        e.assunto == Assunto::Preconsulta && da_area.is_ok() && s.permissoes.tem(Permissao::VerProntuario);
    if e.assunto != Assunto::Preconsulta {
        da_area?;
    }
    if s.area.zip(a.da_area.as_deref()).is_some_and(|(minha, dela)| minha != dela) {
        return Err(Erro::NaoEncontrado);
    }
    if e.assunto == Assunto::PlanoAlimentar && !a.serve {
        return Err(Erro::conflito("rascunho", "Ponha o plano para valer antes de mandar ao paciente."));
    }
    if e.assunto == Assunto::ParaCasa && !a.serve {
        return Err(Erro::conflito("encerrado", "O programa está encerrado. Retome antes de mandar."));
    }
    if !a.serve || a.expira_em <= a.agora {
        return Err(Erro::conflito("sem_link", "Isto ainda não está pronto para o paciente, ou já passou."));
    }
    if !a.tem_chave {
        return Err(match a.chave {
            Chave::Nascimento => Erro::invalido(
                "falta_nascimento",
                "Preencha a data de nascimento na ficha: é ela que abre o link.",
            ),
            Chave::Telefone => {
                Erro::invalido("falta_telefone", "Preencha o telefone do tutor: é ele que abre o link.")
            }
        });
    }
    grava(&mut tx, &s, &e, &a, &resumo, le).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "url": format!("{}/p#{segredo}", endereco(&app, &h)?),
            "expira_em": a.expira_em.format(&Rfc3339).ok(),
        })),
    ))
}

async fn grava(
    tx: &mut nucleo::banco::Tx,
    s: &Sessao,
    e: &Novo,
    a: &Alvo,
    resumo: &[u8; 32],
    le: bool,
) -> Resposta<()> {
    // O `insert` lê a conta de quem foi encerrado para vir depois: o índice só aceita um link vivo por assunto.
    sqlx::query(
        "with fecha as ( \
             update links set encerrado_em = now() where assunto = $4 and assunto_id = $5 and encerrado_em is null and not por_email \
             returning 1), \
         novo as ( \
             insert into links (clinica_id, token_hash, paciente_id, assunto, assunto_id, expira_em, criado_por, le_respostas) \
             select $1, $2, $3, $4, $5, $6, $7, $9 from (select count(*) from fecha) f) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) values ($1, $8, $7, 'criou_link', $4, $5)",
    )
    .bind(s.clinica.id)
    .bind(resumo.as_slice())
    .bind(a.paciente_id)
    .bind(e.assunto.nome())
    .bind(e.assunto_id)
    .bind(a.expira_em)
    .bind(s.usuario)
    .bind(novo_id())
    .bind(le)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// O endereço da clínica como a pessoa o abriu. O nome já foi conferido na entrada da rota; a porta só existe
/// no computador de quem desenvolve. O segredo vai depois do `#`: essa parte o navegador não manda a servidor
/// nenhum, então não aparece em registro de rede.
fn endereco(app: &App, h: &HeaderMap) -> Resposta<String> {
    let host = h.get(header::HOST).and_then(|h| h.to_str().ok()).ok_or(Erro::NaoEncontrado)?;
    let (nome, porta) = host.rsplit_once(':').unwrap_or((host, ""));
    let https = if app.config.cookie_seguro { "https" } else { "http" };
    Ok(match porta.parse::<u16>() {
        Ok(p) => format!("{https}://{nome}:{p}"),
        Err(_) => format!("{https}://{nome}"),
    })
}
