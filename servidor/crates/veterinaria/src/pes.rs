//! O mapa do pé: cada achado num ponto da planta ou do dorso, aberto até alguém dizer que sarou.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro,
    Permissao::{EditarProntuario, VerProntuario},
    Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos, novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::tipos::{entra, leu, talvez, veio};

const MODULO: &str = "mapa_pe";
const TIPOS: [&str; 8] =
    ["calo", "calosidade", "fissura", "unha_encravada", "micose", "verruga", "ferida", "outro"];

macro_rules! achado {
    () => {
        "jsonb_build_object('id', a.id, 'paciente_id', a.paciente_id, 'atendimento_id', a.atendimento_id, 'lado', a.lado, 'vista', a.vista, \
             'x', a.x, 'y', a.y, 'tipo', a.tipo, 'tamanho_mm', a.tamanho_mm, 'nota', a.nota, 'situacao', a.situacao, \
             'quando', to_jsonb(a.criada_em), 'resolvido_em', to_jsonb(a.resolvido_em), \
             'por', (select u.nome from usuarios u where u.clinica_id = a.clinica_id and u.id = a.feita_por), \
             'pode_mudar', case when a.atendimento_id is null then a.criada_em >= now() - interval '24 hours' \
                 else exists (select 1 from atendimentos t where t.clinica_id = a.clinica_id and t.id = a.atendimento_id and t.situacao <> 'encerrado') end, \
             'versao', a.versao)"
    };
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, VerProntuario, MODULO).await?;
    leu(&mut tx, &s, paciente).await?;
    // O que foi escrito no prontuário errado sai do desenho, como o atendimento.
    let itens: Vec<Value> = sqlx::query_scalar(concat!(
        "select ",
        achado!(),
        " from pes_achados a where a.paciente_id = $1 \
             and not exists (select from atendimentos t where t.clinica_id = a.clinica_id and t.id = a.atendimento_id and t.enganado_em is not null) \
         order by a.situacao, a.criada_em desc, a.id desc limit 500"
    ))
    .bind(paciente)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

async fn um(tx: &mut Tx, id: Uuid, paciente: Option<Uuid>) -> Resposta<Value> {
    sqlx::query_scalar(concat!(
        "select ",
        achado!(),
        " from pes_achados a where a.id = $1 and ($2::uuid is null or a.paciente_id = $2)"
    ))
    .bind(id)
    .bind(paciente)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

fn torto(t: &str) -> Erro {
    Erro::invalido("achado_invalido", t)
}

/// O que veio, conferido. Serve ao novo e à mudança: o que não veio não se confere.
#[derive(Default)]
struct Campos<'a> {
    lado: Option<&'a str>,
    vista: Option<&'a str>,
    x: Option<f32>,
    y: Option<f32>,
    tipo: Option<&'a str>,
    tamanho: Option<i16>,
}

impl Campos<'_> {
    fn confere(&self) -> Resposta<()> {
        if self.lado.is_some_and(|l| !["direito", "esquerdo"].contains(&l)) {
            return Err(torto("Diga se é o pé direito ou o esquerdo."));
        }
        if self.vista.is_some_and(|v| !["planta", "dorso"].contains(&v)) {
            return Err(torto("Diga se é na planta ou no dorso do pé."));
        }
        if [self.x, self.y].iter().flatten().any(|v| !(0.0..=1.0).contains(v)) {
            return Err(torto("O ponto ficou fora do pé. Toque de novo no lugar certo."));
        }
        if self.tipo.is_some_and(|t| !TIPOS.contains(&t)) {
            return Err(torto("Escolha o que é na lista."));
        }
        if self.tamanho.is_some_and(|t| !(1..=300).contains(&t)) {
            return Err(torto("Confira o tamanho, em milímetros, de 1 a 300."));
        }
        Ok(())
    }
}

/// O banco barra o que é de atendimento encerrado, ou de mais de um dia.
fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some("ja_encerrado") => Erro::conflito(
            "ja_encerrado",
            "O atendimento já foi encerrado. Marque como resolvido, ou registre outro achado.",
        ),
        Some("passou_um_dia") => Erro::conflito(
            "passou_um_dia",
            "Passou um dia desde o registro. Marque como resolvido, ou registre outro achado.",
        ),
        Some("atendimento_de_outro" | "pes_achados_clinica_id_atendimento_id_fkey") => Erro::NaoEncontrado,
        _ => e,
    }
}

async fn anota(
    tx: &mut Tx,
    s: &Sessao,
    acao: &'static str,
    paciente: Uuid,
    id: Uuid,
    versao: i32,
) -> Resposta<()> {
    auditoria::registra(tx, s, acao, "paciente", Some(paciente), Some(json!({ "id": id }))).await?;
    eventos::publica(tx, s.clinica.id, "pe", paciente, versao).await
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    atendimento_id: Option<Uuid>,
    lado: String,
    vista: String,
    x: f32,
    y: f32,
    tipo: String,
    tamanho_mm: Option<i16>,
    nota: Option<String>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, EditarProntuario, MODULO).await?;
    Campos {
        lado: Some(&n.lado),
        vista: Some(&n.vista),
        x: Some(n.x),
        y: Some(n.y),
        tipo: Some(&n.tipo),
        tamanho: n.tamanho_mm,
    }
    .confere()?;
    let nota = talvez(n.nota.as_deref(), "a nota", 1, 1000)?;
    let id = n.id.unwrap_or_else(novo_id);
    // A repetição de um envio que já entrou não esbarra na regra do atendimento, que pode ter encerrado no meio.
    let ja: bool = sqlx::query_scalar("select exists (select 1 from pes_achados where id = $1)")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    let dono: Option<Uuid> = if ja {
        None
    } else {
        sqlx::query_scalar(
            "insert into pes_achados (clinica_id, id, paciente_id, atendimento_id, lado, vista, x, y, tipo, tamanho_mm, nota, feita_por) \
             select $1, $2, p.id, $4, $5, $6, $7, $8, $9, $10, $11, $12 from pacientes p where p.id = $3 \
             on conflict (clinica_id, id) do nothing returning paciente_id",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(paciente)
        .bind(n.atendimento_id)
        .bind(&n.lado)
        .bind(&n.vista)
        .bind(n.x)
        .bind(n.y)
        .bind(&n.tipo)
        .bind(n.tamanho_mm)
        .bind(nota)
        .bind(s.usuario)
        .fetch_optional(&mut *tx)
        .await
        .map_err(traduz)?
    };
    let Some(dono) = dono else {
        let a = um(&mut tx, id, Some(paciente)).await?;
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(a)));
    };
    anota(&mut tx, &s, "marcou_pe", dono, id, 1).await?;
    let a = um(&mut tx, id, None).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(a)))
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    lado: Option<String>,
    vista: Option<String>,
    x: Option<f32>,
    y: Option<f32>,
    tipo: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    tamanho_mm: Option<Option<i16>>,
    #[serde(default, deserialize_with = "veio")]
    nota: Option<Option<String>>,
    situacao: Option<String>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, EditarProntuario, MODULO).await?;
    Campos {
        lado: m.lado.as_deref(),
        vista: m.vista.as_deref(),
        x: m.x,
        y: m.y,
        tipo: m.tipo.as_deref(),
        tamanho: m.tamanho_mm.flatten(),
    }
    .confere()?;
    if m.situacao.as_deref().is_some_and(|t| !["aberto", "resolvido"].contains(&t)) {
        return Err(torto("O achado está aberto ou resolvido."));
    }
    let mudou: Option<(Uuid, i32)> = sqlx::query_as(
        "update pes_achados set lado = coalesce($3, lado), vista = coalesce($4, vista), x = coalesce($5, x), y = coalesce($6, y), \
             tipo = coalesce($7, tipo), tamanho_mm = case when $8 then $9 else tamanho_mm end, nota = case when $10 then $11 else nota end, \
             situacao = coalesce($12, situacao), \
             resolvido_em = case coalesce($12, situacao) when 'resolvido' then coalesce(resolvido_em, now()) end, versao = versao + 1 \
         where id = $1 and versao = $2 returning paciente_id, versao",
    )
    .bind(id)
    .bind(m.versao)
    .bind(&m.lado)
    .bind(&m.vista)
    .bind(m.x)
    .bind(m.y)
    .bind(&m.tipo)
    .bind(m.tamanho_mm.is_some())
    .bind(m.tamanho_mm.flatten())
    .bind(m.nota.is_some())
    .bind(talvez(m.nota.flatten().as_deref(), "a nota", 1, 1000)?)
    .bind(&m.situacao)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let Some((paciente, versao)) = mudou else {
        um(&mut tx, id, None).await?;
        return Err(Erro::VersaoAntiga);
    };
    anota(&mut tx, &s, "mudou_pe", paciente, id, versao).await?;
    let a = um(&mut tx, id, None).await?;
    tx.commit().await?;
    Ok(Json(a))
}
