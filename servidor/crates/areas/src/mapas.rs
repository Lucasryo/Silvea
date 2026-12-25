//! Os desenhos da reabilitação: a boca e a garganta, na fono, e a casa por cômodos, na terapia ocupacional. O achado mora
//! num lugar com nome e fica aberto até alguém dizer que resolveu. A deglutição guarda o que se viu a cada consistência.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro,
    Permissao::{self, EditarProntuario, VerProntuario},
    Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::comum::{anota, fixo, leu, texto, veio};

struct Mapa {
    id: &'static str,
    modulo: &'static str,
    lugares: &'static [&'static str],
    tipos: &'static [&'static str],
}

/// Mudou aqui, muda em `web/src/areas/garganta/regra.ts` e `web/src/areas/comodos/regra.ts`.
const MAPAS: [Mapa; 2] = [
    Mapa {
        id: "garganta",
        modulo: "boca_garganta",
        lugares: &[
            "nariz",
            "labios",
            "dentes",
            "bochecha",
            "mandibula",
            "lingua_ponta",
            "lingua_dorso",
            "lingua_base",
            "palato_duro",
            "palato_mole",
            "faringe",
            "epiglote",
            "laringe",
            "esofago",
        ],
        tipos: &[
            "forca",
            "movimento",
            "coordenacao",
            "sensibilidade",
            "postura",
            "tamanho",
            "sobra",
            "lesao",
            "dor",
            "outro",
        ],
    },
    Mapa {
        id: "casa",
        modulo: "casa_comodos",
        lugares: &["entrada", "sala", "corredor", "escada", "cozinha", "quarto", "banheiro", "quintal"],
        tipos: &[
            "tapete",
            "escuro",
            "sem_apoio",
            "molhado",
            "degrau",
            "fio",
            "passagem",
            "alcance",
            "assento",
            "porta",
            "calor",
            "ajuda",
            "outro",
        ],
    },
];
const SINAIS: [&str; 10] = [
    "tosse",
    "pigarro",
    "voz_molhada",
    "engasgo",
    "falta_de_ar",
    "demora",
    "escapa_labios",
    "escapa_nariz",
    "sobra_boca",
    "varios_goles",
];
const OUTRO_ACHADO: &str = "Marque este como resolvido, ou registre outro.";

fn torto(t: &str) -> Erro {
    Erro::invalido("achado_invalido", t)
}
fn acha(id: &str) -> Resposta<&'static Mapa> {
    MAPAS.iter().find(|m| m.id == id).ok_or(Erro::NaoEncontrado)
}
fn garganta() -> &'static Mapa {
    &MAPAS[0]
}

impl Mapa {
    fn confere(&self, lugar: Option<&str>, tipo: Option<&str>, grau: Option<i16>) -> Resposta<()> {
        if lugar.is_some_and(|l| !self.lugares.contains(&l)) {
            return Err(torto("Escolha o lugar no desenho."));
        }
        if tipo.is_some_and(|t| !self.tipos.contains(&t)) {
            return Err(torto("Escolha o que é na lista."));
        }
        if grau.is_some_and(|g| !(1..=3).contains(&g)) {
            return Err(torto("Diga se é leve, médio ou forte."));
        }
        Ok(())
    }
}

/// A permissão, a transação da clínica e o módulo do desenho pedido.
async fn entra(app: &App, s: &Sessao, permissao: Permissao, m: &Mapa) -> Resposta<Tx> {
    s.exige(permissao)?;
    app.exige_modulo(s, m.modulo).await?;
    app.tx(s).await
}

macro_rules! achado {
    () => {
        "select jsonb_build_object('id', a.id, 'paciente_id', a.paciente_id, 'atendimento_id', a.atendimento_id, 'mapa', a.mapa, \
             'lugar', a.lugar, 'tipo', a.tipo, 'grau', a.grau, 'nota', a.nota, 'combinado', a.combinado, 'situacao', a.situacao, \
             'quando', to_jsonb(a.criada_em), 'resolvido_em', to_jsonb(a.resolvido_em), \
             'por', (select u.nome from usuarios u where u.clinica_id = a.clinica_id and u.id = a.feita_por), \
             'pode_mudar', case when a.atendimento_id is null then a.criada_em >= now() - interval '24 hours' \
                 else exists (select 1 from atendimentos t where t.clinica_id = a.clinica_id and t.id = a.atendimento_id and t.situacao <> 'encerrado') end, \
             'versao', a.versao) from mapa_achados a "
    };
}
macro_rules! prova {
    () => {
        "select jsonb_build_object('id', d.id, 'atendimento_id', d.atendimento_id, 'nivel', d.nivel, 'libera', d.libera, 'sinais', d.sinais, \
             'parou_em', d.parou_em, 'manobra', d.manobra, 'nota', d.nota, 'quando', to_jsonb(d.criada_em), \
             'por', (select u.nome from usuarios u where u.clinica_id = d.clinica_id and u.id = d.feita_por), 'versao', d.versao) \
         from degluticoes d "
    };
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((paciente, mapa)): Caminho<(Uuid, String)>,
) -> Resposta<Json<Value>> {
    let m = acha(&mapa)?;
    let mut tx = entra(&app, &s, VerProntuario, m).await?;
    leu(&mut tx, &s, paciente).await?;
    // O que foi escrito no prontuário errado sai do desenho, como o atendimento.
    let itens: Vec<Value> = sqlx::query_scalar(concat!(
        achado!(),
        "where a.paciente_id = $1 and a.mapa = $2 \
             and not exists (select from atendimentos t where t.clinica_id = a.clinica_id and t.id = a.atendimento_id and t.enganado_em is not null) \
         order by a.situacao, a.criada_em desc, a.id desc limit 500"
    ))
    .bind(paciente)
    .bind(m.id)
    .fetch_all(&mut *tx)
    .await?;
    let provas: Vec<Value> = if m.id == garganta().id {
        sqlx::query_scalar(concat!(
            prova!(),
            "where d.paciente_id = $1 \
                 and not exists (select from atendimentos t where t.clinica_id = d.clinica_id and t.id = d.atendimento_id and t.enganado_em is not null) \
             order by d.criada_em desc, d.id desc limit 200"
        ))
        .bind(paciente)
        .fetch_all(&mut *tx)
        .await?
    } else {
        vec![]
    };
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens, "provas": provas })))
}

async fn um(tx: &mut Tx, id: Uuid, paciente: Option<Uuid>) -> Resposta<Value> {
    sqlx::query_scalar(concat!(achado!(), "where a.id = $1 and ($2::uuid is null or a.paciente_id = $2)"))
        .bind(id)
        .bind(paciente)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

fn traduz(e: sqlx::Error, outra: &str) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some(
            "mapa_achados_clinica_id_atendimento_id_fkey" | "degluticoes_clinica_id_atendimento_id_fkey",
        ) => Erro::NaoEncontrado,
        _ => fixo(e, outra),
    }
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    atendimento_id: Option<Uuid>,
    lugar: String,
    tipo: String,
    grau: Option<i16>,
    nota: Option<String>,
    combinado: Option<String>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((paciente, mapa)): Caminho<(Uuid, String)>,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let m = acha(&mapa)?;
    let mut tx = entra(&app, &s, EditarProntuario, m).await?;
    m.confere(Some(&n.lugar), Some(&n.tipo), n.grau)?;
    let nota = texto(n.nota, 1000, "A nota")?;
    let combinado = texto(n.combinado, 300, "O combinado")?;
    if n.tipo == "outro" && nota.is_none() {
        return Err(Erro::invalido("falta_nota", "Escreva o que é."));
    }
    let id = n.id.unwrap_or_else(novo_id);
    let (repetido, aberto): (bool, bool) = sqlx::query_as(
        "select exists (select 1 from mapa_achados where id = $1), \
             $5 <> 'outro' and exists (select 1 from mapa_achados \
                 where paciente_id = $2 and mapa = $3 and lugar = $4 and tipo = $5 and situacao = 'aberto' \
                 and not exists (select from atendimentos t where t.id = atendimento_id and t.enganado_em is not null))",
    )
    .bind(id)
    .bind(paciente)
    .bind(m.id)
    .bind(&n.lugar)
    .bind(&n.tipo)
    .fetch_one(&mut *tx)
    .await?;
    // A repetição de um envio que já entrou não esbarra na regra do atendimento, que pode ter encerrado no meio.
    if repetido {
        let a = um(&mut tx, id, Some(paciente)).await?;
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(a)));
    }
    if aberto {
        return Err(Erro::conflito("ja_aberto", "Isto já está marcado aqui e continua aberto."));
    }
    sqlx::query(
        "insert into mapa_achados (clinica_id, id, paciente_id, atendimento_id, mapa, lugar, tipo, grau, nota, combinado, feita_por) \
         select $1, $2, p.id, $4, $5, $6, $7, $8, $9, $10, $11 from pacientes p where p.id = $3",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(n.atendimento_id)
    .bind(m.id)
    .bind(&n.lugar)
    .bind(&n.tipo)
    .bind(n.grau)
    .bind(nota)
    .bind(combinado)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(|e| traduz(e, OUTRO_ACHADO))?;
    let a = um(&mut tx, id, None).await?;
    anota(&mut tx, &s, "marcou_no_mapa", paciente, "mapa", id, 1).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(a)))
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    tipo: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    grau: Option<Option<i16>>,
    #[serde(default, deserialize_with = "veio")]
    nota: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    combinado: Option<Option<String>>,
    situacao: Option<String>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((mapa, id)): Caminho<(String, Uuid)>,
    Corpo(e): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    let m = acha(&mapa)?;
    let mut tx = entra(&app, &s, EditarProntuario, m).await?;
    m.confere(None, e.tipo.as_deref(), e.grau.flatten())?;
    if e.situacao.as_deref().is_some_and(|t| !["aberto", "resolvido"].contains(&t)) {
        return Err(torto("O achado está aberto ou resolvido."));
    }
    let mudou: Option<(Uuid, i32)> = sqlx::query_as(
        "update mapa_achados set tipo = coalesce($4, tipo), grau = case when $5 then $6 else grau end, \
             nota = case when $7 then $8 else nota end, combinado = case when $9 then $10 else combinado end, \
             situacao = coalesce($11, situacao), \
             resolvido_em = case coalesce($11, situacao) when 'resolvido' then coalesce(resolvido_em, now()) end, versao = versao + 1 \
         where id = $1 and mapa = $2 and versao = $3 returning paciente_id, versao",
    )
    .bind(id)
    .bind(m.id)
    .bind(e.versao)
    .bind(&e.tipo)
    .bind(e.grau.is_some())
    .bind(e.grau.flatten())
    .bind(e.nota.is_some())
    .bind(texto(e.nota.flatten(), 1000, "A nota")?)
    .bind(e.combinado.is_some())
    .bind(texto(e.combinado.flatten(), 300, "O combinado")?)
    .bind(&e.situacao)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e, OUTRO_ACHADO))?;
    let a = um(&mut tx, id, None).await?;
    let Some((paciente, versao)) = mudou else {
        return Err(if a["mapa"] == m.id { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    };
    anota(&mut tx, &s, "mudou_no_mapa", paciente, "mapa", id, versao).await?;
    tx.commit().await?;
    Ok(Json(a))
}

#[derive(Deserialize)]
pub struct Prova {
    id: Option<Uuid>,
    atendimento_id: Option<Uuid>,
    nivel: i16,
    libera: String,
    #[serde(default)]
    sinais: Vec<String>,
    parou_em: Option<String>,
    manobra: Option<String>,
    nota: Option<String>,
}

/// A prova não muda: a próxima da mesma consistência é que passa a valer. Engano na hora volta pelo Desfazer.
pub async fn prova(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(mut n): Corpo<Prova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, EditarProntuario, garganta()).await?;
    let errado = |t: &str| Err(Erro::invalido("prova_invalida", t));
    if !(0..=7).contains(&n.nivel) {
        return errado("Escolha a consistência, de 0 a 7.");
    }
    if !["sim", "cuidado", "nao"].contains(&n.libera.as_str()) {
        return errado("Diga se libera, se libera com cuidado ou se não libera.");
    }
    if n.sinais.iter().any(|x| !SINAIS.contains(&x.as_str())) {
        return errado("Escolha o que você viu na lista.");
    }
    if n.parou_em.as_deref().is_some_and(|l| !garganta().lugares.contains(&l)) {
        return errado("Escolha no desenho onde sobrou.");
    }
    n.sinais.sort_unstable();
    n.sinais.dedup();
    let manobra = texto(n.manobra, 300, "A manobra")?;
    let nota = texto(n.nota, 1000, "A nota")?;
    let id = n.id.unwrap_or_else(novo_id);
    let repetida: bool = sqlx::query_scalar("select exists (select 1 from degluticoes where id = $1)")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if !repetida {
        let entrou: Option<Uuid> = sqlx::query_scalar(
            "insert into degluticoes (clinica_id, id, paciente_id, atendimento_id, nivel, libera, sinais, parou_em, manobra, nota, feita_por) \
             select $1, $2, p.id, $4, $5, $6, $7, $8, $9, $10, $11 from pacientes p where p.id = $3 returning id",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(paciente)
        .bind(n.atendimento_id)
        .bind(n.nivel)
        .bind(&n.libera)
        .bind(&n.sinais)
        .bind(&n.parou_em)
        .bind(manobra)
        .bind(nota)
        .bind(s.usuario)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| traduz(e, "Registre a prova no próximo atendimento."))?;
        entrou.ok_or(Erro::NaoEncontrado)?;
        anota(&mut tx, &s, "provou_consistencia", paciente, "mapa", id, 1).await?;
    }
    let v: Value = sqlx::query_scalar(concat!(prova!(), "where d.id = $1 and d.paciente_id = $2"))
        .bind(id)
        .bind(paciente)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok((if repetida { StatusCode::OK } else { StatusCode::CREATED }, Json(v)))
}
