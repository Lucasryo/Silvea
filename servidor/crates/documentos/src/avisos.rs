//! O que o paciente disse pelo celular e uma pessoa da equipe confere. Conferir não registra nada sozinho:
//! alergia se registra no prontuário, cadastro se muda na ficha, orçamento se responde no financeiro.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::texto::{self, aceita_opcional, le_cursor};

/// Cada tipo é de quem resolve: a recepção não vê alergia, e quem não vende não vê orçamento.
const QUEM: [(&str, Permissao); 3] = [
    ("alergia", Permissao::VerProntuario),
    ("cadastro", Permissao::EditarPaciente),
    ("orcamento", Permissao::VenderPacote),
];

fn tipos(s: &Sessao) -> Resposta<Vec<&'static str>> {
    let l: Vec<_> = QUEM.iter().filter(|(_, p)| s.exige(*p).is_ok()).map(|(t, _)| *t).collect();
    if l.is_empty() { Err(Erro::SemAcesso) } else { Ok(l) }
}

#[derive(Deserialize)]
pub struct Filtro {
    paciente_id: Option<Uuid>,
    cursor: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Aviso {
    id: Uuid,
    tipo: String,
    paciente: Value,
    assunto_id: Uuid,
    dados: Value,
    #[serde(with = "rfc3339")]
    criado_em: OffsetDateTime,
}

const PAGINA: usize = 50;

/// Só os que esperam alguém, o mais antigo primeiro.
pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    let tipos = tipos(&s)?;
    let (quando, ultimo) =
        le_cursor(f.cursor.as_deref())?.unwrap_or((OffsetDateTime::UNIX_EPOCH, Uuid::nil()));
    let mut tx = app.tx(&s).await?;
    // Aviso de alergia é dado de prontuário: quem leu entra no histórico, uma vez por paciente e hora.
    let mut itens = sqlx::query_as::<_, Aviso>(
        "select a.id, a.tipo, a.assunto_id, a.dados, a.criado_em, \
             (select jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) \
                 from pacientes p where p.id = a.paciente_id) as paciente, \
             case when a.tipo = 'alergia' then anota_leitura($5, a.paciente_id) end as anotou \
         from (select * from avisos_paciente x where x.conferido_em is null and x.tipo = any($1) \
                 and (x.criado_em, x.id) > ($2, $3) and ($4::uuid is null or x.paciente_id = $4) \
               order by x.criado_em, x.id limit 51) a order by a.criado_em, a.id",
    )
    .bind(tipos)
    .bind(quando)
    .bind(ultimo)
    .bind(f.paciente_id)
    .bind(s.usuario)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let tem_mais = itens.len() > PAGINA;
    itens.truncate(PAGINA);
    let cursor = itens.last().filter(|_| tem_mais).map(|u| texto::cursor(u.criado_em, u.id));
    Ok(Json(json!({ "itens": itens, "cursor": cursor })))
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Resultado {
    /// A pessoa registrou no lugar certo.
    Registrado,
    /// Conferiu com o paciente e não era.
    Descartado,
    Visto,
}

impl Resultado {
    fn nome(self) -> &'static str {
        match self {
            Self::Registrado => "registrado",
            Self::Descartado => "descartado",
            Self::Visto => "visto",
        }
    }
}

#[derive(Deserialize)]
pub struct Conferencia {
    resultado: Resultado,
    nota: Option<String>,
}

pub async fn confere(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Conferencia>,
) -> Resposta<StatusCode> {
    let tipos = tipos(&s)?;
    let nota = aceita_opcional(e.nota.as_deref(), 500)?;
    let mut tx = app.tx(&s).await?;
    // A nota fica no aviso, não no histórico geral: pode ter dado de saúde.
    let (tipo, conferiu, _): (String, bool, Option<i32>) = sqlx::query_as(
        "with c as ( \
             update avisos_paciente set conferido_em = now(), conferido_por = $4, resultado = $5, nota = $6 \
             where id = $2 and conferido_em is null and tipo = any($7) returning id, tipo), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
             select $1, $3, $4, 'conferiu_aviso', 'aviso', c.id, jsonb_build_object('tipo', c.tipo, 'resultado', $5) from c) \
         select a.tipo, exists (select from c), (select avisa('aviso', c.id, 0) from c) \
         from avisos_paciente a where a.id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(novo_id())
    .bind(s.usuario)
    .bind(e.resultado.nome())
    .bind(nota)
    .bind(&tipos)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if !tipos.contains(&tipo.as_str()) {
        return Err(Erro::SemAcesso);
    }
    if !conferiu {
        return Err(Erro::conflito("ja_conferido", "Outra pessoa já conferiu este aviso."));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
