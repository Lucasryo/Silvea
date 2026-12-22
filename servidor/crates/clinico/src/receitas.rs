//! Receita: rascunho com avisos, assinatura com PIN e cancelamento com motivo.

use std::sync::Arc;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json as Jsonb;
use time::{OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::{
    atendimentos::id_repetido,
    avisos::{self, Alergia, Aviso, Ciente, Item, Uso, alergias_de, usos_de},
    catalogo::{self, Catalogo},
    leitura,
    resumo::{self, Dono},
    texto::aceita,
};

/// Colunas da receita `r`, com o que a regra dos avisos precisa quando ainda é rascunho. `$1` é o fuso.
macro_rules! colunas {
    () => {
        concat!(
            "r.id, r.paciente_id, r.profissional_id, r.atendimento_id, r.situacao, r.itens, r.avisos_vistos, r.criada_em, \
         r.assinada_em, encode(r.resumo_hash, 'hex') as resumo_hash, r.cancelada_em, r.cancelada_motivo, r.versao, \
         now() as agora, \
         jsonb_build_object('id', p.id, 'nome', p.nome, 'nome_social', p.nome_social, 'nascimento', p.nascimento) as paciente, \
         jsonb_build_object('id', f.id, 'nome', f.nome, 'conselho', f.conselho) as profissional, \
         case when r.situacao = 'rascunho' then ",
            alergias_de!("r.paciente_id"),
            " end as alergias, case when r.situacao = 'rascunho' then ",
            usos_de!("r.paciente_id"),
            " end as usos "
        )
    };
}
macro_rules! gente {
    () => {
        " join pacientes p on p.id = r.paciente_id join profissionais f on f.id = r.profissional_id "
    };
}

#[derive(sqlx::FromRow)]
struct Linha {
    id: Uuid,
    paciente_id: Uuid,
    profissional_id: Uuid,
    atendimento_id: Option<Uuid>,
    situacao: String,
    itens: Jsonb<Vec<Item>>,
    avisos_vistos: Jsonb<Vec<Aviso>>,
    criada_em: OffsetDateTime,
    assinada_em: Option<OffsetDateTime>,
    resumo_hash: Option<String>,
    cancelada_em: Option<OffsetDateTime>,
    cancelada_motivo: Option<String>,
    versao: i32,
    agora: OffsetDateTime,
    paciente: Value,
    profissional: Value,
    alergias: Option<Jsonb<Vec<Alergia>>>,
    usos: Option<Jsonb<Vec<Uso>>>,
    /// Só na gravação do rascunho: a versão nova, quando gravou.
    #[sqlx(default)]
    nova: Option<i32>,
}

#[derive(Serialize)]
pub struct Receita {
    id: Uuid,
    paciente: Value,
    profissional: Value,
    atendimento_id: Option<Uuid>,
    situacao: String,
    itens: Vec<Item>,
    avisos: Vec<Aviso>,
    #[serde(with = "rfc3339")]
    criada_em: OffsetDateTime,
    #[serde(with = "rfc3339::option")]
    assinada_em: Option<OffsetDateTime>,
    resumo_hash: Option<String>,
    #[serde(with = "rfc3339::option")]
    cancelada_em: Option<OffsetDateTime>,
    cancelada_motivo: Option<String>,
    versao: i32,
}

/// O que a regra dos avisos precisa além da receita. A folha de infusão usa a mesma.
pub struct Regra {
    pub catalogo: Arc<Catalogo>,
    pub repeticao: bool,
}

impl Regra {
    pub async fn nova(app: &App, s: &Sessao) -> Resposta<Self> {
        Ok(Self {
            repeticao: app.modulo_ligado(s, "alergia_interacao").await?,
            catalogo: catalogo::do_banco(app, s).await?,
        })
    }
    fn avisos(&self, l: &Linha) -> Vec<Aviso> {
        let alergias = l.alergias.as_ref().map_or(&[][..], |a| &a.0);
        let usos = l.usos.as_ref().map_or(&[][..], |u| &u.0);
        avisos::avisos(alergias, usos, &l.itens, &self.catalogo, self.repeticao)
    }
}

impl Receita {
    /// Rascunho mostra os avisos de agora. Assinada mostra os que foram vistos.
    fn de(l: Linha, regra: Option<&Regra>) -> Self {
        let avisos = match regra {
            Some(r) if l.situacao == "rascunho" => r.avisos(&l),
            _ => l.avisos_vistos.0,
        };
        Self {
            id: l.id,
            paciente: l.paciente,
            profissional: l.profissional,
            atendimento_id: l.atendimento_id,
            situacao: l.situacao,
            itens: l.itens.0,
            avisos,
            criada_em: l.criada_em,
            assinada_em: l.assinada_em,
            resumo_hash: l.resumo_hash,
            cancelada_em: l.cancelada_em,
            cancelada_motivo: l.cancelada_motivo,
            versao: l.versao,
        }
    }
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    paciente_id: Uuid,
    atendimento_id: Option<Uuid>,
    itens: Vec<Item>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(mut e): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Receita>)> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    let regra = Regra::nova(&app, &s).await?;
    avisos::arruma(&mut e.itens, &regra.catalogo)?;
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let nova = sqlx::query_as::<_, Linha>(concat!(
        "with nova as ( \
             insert into receitas (clinica_id, id, paciente_id, profissional_id, atendimento_id, itens) \
             select $2, $3, p.id, $5, $6, $7 from pacientes p where p.id = $4 and ($6 is null \
                 or exists (select from atendimentos a where a.id = $6 and a.paciente_id = p.id)) \
             on conflict do nothing returning *), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $2, $8, $9, 'criou_receita', 'receita', nova.id from nova) \
         select ",
        colunas!(),
        "from nova r",
        gente!()
    ))
    .bind(&s.clinica.fuso)
    .bind(s.clinica.id)
    .bind(id)
    .bind(e.paciente_id)
    .bind(profissional)
    .bind(e.atendimento_id)
    .bind(Jsonb(&e.itens))
    .bind(novo_id())
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    let l = if let Some(l) = nova {
        l
    } else {
        // O mesmo pedido de novo, ou um id que não é daqui.
        let antiga = busca(&mut tx, &s, id).await?;
        match antiga {
            Some(l) if l.paciente_id == e.paciente_id && l.profissional_id == profissional => l,
            Some(_) => return Err(id_repetido()),
            // Paciente de outra clínica, ou atendimento que não é deste paciente.
            None => return Err(Erro::NaoEncontrado),
        }
    };
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(Receita::de(l, Some(&regra)))))
}

async fn busca(tx: &mut nucleo::banco::Tx, s: &Sessao, id: Uuid) -> Resposta<Option<Linha>> {
    Ok(sqlx::query_as::<_, Linha>(concat!(
        "select ",
        colunas!(),
        "from receitas r",
        gente!(),
        "where r.id = $2"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?)
}

pub async fn le(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Receita>> {
    s.exige(Permissao::VerProntuario)?;
    let regra = Regra::nova(&app, &s).await?;
    let leitura = leitura::comeca(&s, id).await;
    let mut tx = app.tx(&s).await?;
    let l = sqlx::query_as::<_, Linha>(concat!(
        "select ",
        colunas!(),
        ", case when $3 then anota_leitura($4, r.paciente_id) end as anotou from receitas r",
        gente!(),
        "where r.id = $2"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .bind(leitura.nova)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    leitura.fecha(tx).await?;
    Ok(Json(Receita::de(l, Some(&regra))))
}

/// Só o rascunho, e só de quem escreveu. A assinada se cancela, com motivo, e fica.
pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    let mut tx = app.tx(&s).await?;
    // A leitura enxerga a receita como estava antes de apagar.
    let (de, situacao): (Uuid, String) = sqlx::query_as(
        "with tira as ( \
             delete from receitas where id = $2 and profissional_id = $3 and situacao = 'rascunho' returning id), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $1, $4, $5, 'apagou_receita', 'receita', tira.id from tira) \
         select profissional_id, situacao from receitas where id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(profissional)
    .bind(novo_id())
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if de != profissional {
        return Err(Erro::SemAcesso);
    }
    if situacao != "rascunho" {
        return Err(ja_assinada());
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    itens: Vec<Item>,
}

fn ja_assinada() -> Erro {
    Erro::conflito("assinada", "Esta receita já foi assinada. Para mudar, cancele e faça outra.")
}

/// Rascunho: sem histórico a cada salvamento, como na evolução.
pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(mut e): Corpo<Mudanca>,
) -> Resposta<Json<Receita>> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    let regra = Regra::nova(&app, &s).await?;
    avisos::arruma(&mut e.itens, &regra.catalogo)?;
    let mut tx = app.tx(&s).await?;
    // A leitura enxerga a receita como estava antes da gravação: daí saem a versão antiga e o motivo da recusa.
    let mut l = sqlx::query_as::<_, Linha>(concat!(
        "with muda as ( \
             update receitas set itens = $4, versao = versao + 1 \
             where id = $2 and versao = $3 and profissional_id = $5 and situacao = 'rascunho' returning versao) \
         select ",
        colunas!(),
        ", (select versao from muda) as nova from receitas r",
        gente!(),
        "where r.id = $2"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .bind(e.versao)
    .bind(Jsonb(&e.itens))
    .bind(profissional)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    if l.profissional_id != profissional {
        return Err(Erro::SemAcesso);
    }
    if l.situacao != "rascunho" {
        return Err(ja_assinada());
    }
    if let Some(v) = l.nova {
        l.versao = v;
        l.itens = Jsonb(e.itens);
    } else if l.versao - 1 != e.versao || l.itens.0 != e.itens {
        // Uma versão à frente com os mesmos itens é o mesmo envio, repetido por queda de rede.
        return Err(Erro::VersaoAntiga);
    }
    Ok(Json(Receita::de(l, Some(&regra))))
}

#[derive(Deserialize)]
pub struct Assinatura {
    versao: i32,
    pin: String,
    #[serde(default)]
    cientes: Vec<Ciente>,
}

pub async fn assina(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Assinatura>,
) -> Resposta<Json<Receita>> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    app.exige_pin(&s, &e.pin).await?;
    let regra = Regra::nova(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    // Travar o paciente espera quem estiver registrando alergia nele e segura a próxima até a assinatura fechar.
    // Vai num comando à parte porque só o comando seguinte enxerga o que acabou de ser gravado.
    sqlx::query(
        "select from receitas r join pacientes p on p.id = r.paciente_id where r.id = $1 for update of p, r",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let mut l = sqlx::query_as::<_, Linha>(concat!(
        "select ",
        colunas!(),
        "from receitas r",
        gente!(),
        "where r.id = $2"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if l.profissional_id != profissional {
        return Err(Erro::SemAcesso);
    }
    if l.situacao != "rascunho" {
        return Err(ja_assinada());
    }
    if l.versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    if l.itens.is_empty() {
        return Err(Erro::invalido("receita_vazia", "Ponha ao menos um item antes de assinar."));
    }
    if let Some(n) = l.itens.iter().position(|i| !i.completo()) {
        let m = format!("Item {}: diga quanto, quando, até quando e a quantidade.", n + 1);
        return Err(Erro::invalido("falta_como_tomar", m));
    }
    let mut vistos = regra.avisos(&l);
    avisos::confere(&mut vistos, &e.cientes)?;
    let json = |r: Result<Value, serde_json::Error>| r.map_err(|e| Erro::Interno(e.to_string()));
    let (itens, avisos) = (json(serde_json::to_value(&l.itens.0))?, json(serde_json::to_value(&vistos))?);
    let dono = Dono { clinica: s.clinica.id, id, paciente: l.paciente_id, profissional, quando: l.agora };
    let r = resumo::de_receita(&dono, &itens, &avisos);
    l.versao = sqlx::query_scalar(
        "with assina as ( \
             update receitas set situacao = 'assinada', itens = $4, avisos_vistos = $5, assinada_em = $6, \
                 assinada_por = $3, resumo_hash = $7, versao = versao + 1 where id = $2 returning versao), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
             values ($1, $8, $3, 'assinou_receita', 'receita', $2, jsonb_build_object('avisos', $9::int))) \
         select versao from assina",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .bind(&itens)
    .bind(&avisos)
    .bind(l.agora)
    .bind(r.as_slice())
    .bind(novo_id())
    .bind(i32::try_from(vistos.len()).unwrap_or(i32::MAX))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    l.situacao = "assinada".into();
    l.assinada_em = Some(l.agora);
    l.resumo_hash = Some(resumo::hexa(&r));
    l.avisos_vistos = Jsonb(vistos);
    Ok(Json(Receita::de(l, None)))
}

#[derive(Deserialize)]
pub struct Cancelamento {
    versao: i32,
    pin: String,
    motivo: String,
}

pub async fn cancela(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Cancelamento>,
) -> Resposta<Json<Receita>> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    let motivo = aceita(e.motivo, 500)?.trim().to_owned();
    if motivo.chars().count() < 3 {
        return Err(Erro::invalido("falta_motivo", "Diga por que está cancelando."));
    }
    app.exige_pin(&s, &e.pin).await?;
    let mut tx = app.tx(&s).await?;
    // O motivo fica na receita, não no histórico geral: pode ter dado de saúde.
    let cancelou: Option<i32> = sqlx::query_scalar(
        "with muda as ( \
             update receitas set situacao = 'cancelada', cancelada_em = now(), cancelada_por = $4, \
                 cancelada_motivo = $5, versao = versao + 1 \
             where id = $2 and versao = $3 and profissional_id = $6 and situacao = 'assinada' returning id, versao), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $1, $7, $4, 'cancelou_receita', 'receita', muda.id from muda) \
         select versao from muda",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(e.versao)
    .bind(s.usuario)
    .bind(motivo)
    .bind(profissional)
    .bind(novo_id())
    .fetch_optional(&mut *tx)
    .await?;
    let l = busca(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    if cancelou.is_none() {
        return Err(if l.profissional_id != profissional {
            Erro::SemAcesso
        } else if l.situacao == "rascunho" {
            Erro::conflito("nao_assinada", "Só dá para cancelar receita assinada.")
        } else if l.situacao == "cancelada" {
            Erro::conflito("cancelada", "Esta receita já foi cancelada.")
        } else {
            Erro::VersaoAntiga
        });
    }
    tx.commit().await?;
    Ok(Json(Receita::de(l, None)))
}
