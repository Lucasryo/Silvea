//! A alergia que já está escrita em algum texto da pessoa e não está na ficha: consulta passada, complemento, documento,
//! resposta do celular e o que veio de outro sistema. Segura a receita e a folha de infusão até alguém registrar ou dizer
//! que não é dela, e a resposta vale para a frase que a pessoa leu.
//!
//! Negação mais nova não apaga afirmação antiga: pergunta. Cada texto se lê uma vez e fica na memória, pela marca da
//! linha no banco (`xmin`), que muda a cada gravação. Anotação sigilosa chega fechada e não entra aqui. Do texto de outra
//! profissão sai o nome do remédio, e nada mais.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock},
    time::Duration,
};

use axum::{extract::State, http::StatusCode};
use moka::future::Cache;
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    areas::{self, DeOutra},
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as Jsonb;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::{
    avisos::{mesma_alergia, so_o_nome},
    catalogo::{self, Catalogo},
    escrita::{self, Lido},
    texto::{aceita, palavras},
};

/// Clínica, o que é, linha e marca dela.
type Chave = (Uuid, i32, Uuid, i64);
static LIDOS: LazyLock<Cache<Chave, Arc<Lido>>> = LazyLock::new(|| {
    Cache::builder().max_capacity(300_000).time_to_idle(Duration::from_secs(86_400)).build()
});

/// De uma vez, para não trazer o prontuário inteiro para a memória.
const LEVA: usize = 250;
/// Quantas frases da mesma alergia cabem numa pergunta. As outras perguntam depois desta.
const FRASES: usize = 3;

/// O que cada número de `Fonte::tipo` é.
const DE: [&str; 5] = ["consulta", "complemento", "historico", "documento", "resposta"];

/// Um texto da pessoa, sem o texto.
#[derive(sqlx::FromRow)]
struct Fonte {
    tipo: i32,
    id: Uuid,
    marca: i64,
    /// Nada no histórico que chegou sem data.
    dia: Option<Date>,
    /// Desde quando o texto existe aqui: resposta dada antes disso era sobre outra conversa.
    desde: OffsetDateTime,
    /// De outra profissão.
    outra: bool,
}

/// Uma frase que diz a alergia.
#[derive(Debug, Clone, Serialize)]
pub struct Vez {
    /// Serve para responder. Não diz de que registro é.
    pub id: String,
    /// O dia do registro.
    pub em: Option<String>,
    /// `consulta`, `complemento`, `documento`, `resposta`, `historico` ou `outra`, de outra profissão da clínica.
    pub de: &'static str,
    /// Como está escrito. Nada quando é de outra profissão.
    pub frase: Option<String>,
    #[serde(skip)]
    dia: Option<Date>,
    #[serde(skip)]
    fonte: (Uuid, bool),
    #[serde(skip)]
    resumo: String,
}

/// Uma alergia escrita e fora da ficha.
#[derive(Debug, Clone, Serialize)]
pub struct Escrita {
    pub substancia: String,
    /// Da mais nova à mais antiga, cada frase uma vez.
    pub vezes: Vec<Vez>,
}

/// O dia em que um texto disse que não há alergia.
#[derive(Debug, Clone, Serialize)]
pub struct Negou {
    pub em: Option<String>,
}

#[derive(Debug, Default)]
pub struct Passado {
    pub escritas: Vec<Escrita>,
    /// Só quando nenhum texto diz que há.
    pub nega: Option<Negou>,
}

#[derive(Deserialize)]
struct DaFicha {
    substancia: String,
    #[serde(with = "time::serde::rfc3339::option", default)]
    retirada_em: Option<OffsetDateTime>,
}
#[derive(Deserialize)]
struct Respondida {
    substancia: String,
    frase: String,
    #[serde(with = "time::serde::rfc3339")]
    quando: OffsetDateTime,
}

async fn fontes(
    tx: &mut Tx,
    s: &Sessao,
    paciente: Uuid,
    agora: Option<Uuid>,
    outra: &DeOutra,
) -> Resposta<Vec<Fonte>> {
    Ok(sqlx::query_as::<_, Fonte>(
        "select x.tipo, x.id, x.marca, case when x.tem_dia then (x.quando at time zone $2)::date end as dia, x.desde, x.outra from ( \
             select 0 as tipo, a.id, a.xmin::text::int8 as marca, true as tem_dia, a.comecou_em as quando, \
                 a.comecou_em as desde, coalesce(a.profissional_id = any($3), false) as outra \
             from atendimentos a where a.paciente_id = $1 and a.enganado_em is null and a.id is distinct from $4 \
             union all \
             select 1, d.id, d.xmin::text::int8, true, d.criado_em, d.criado_em, coalesce(a.profissional_id = any($3), false) \
             from atendimentos a join adendos d on d.clinica_id = a.clinica_id and d.atendimento_id = a.id \
             where a.paciente_id = $1 and a.enganado_em is null \
             union all \
             select 2, t.id, t.xmin::text::int8, t.quando_texto is not null, t.quando, t.trazido_em, false \
             from trazidos t where t.paciente_id = $1 \
             union all \
             select 3, d.id, d.xmin::text::int8, true, d.quando, d.criado_em, \
                 coalesce(d.assina in ('profissional', 'os_dois') and d.profissional_id = any($3), false) \
             from documentos d where d.paciente_id = $1 and d.situacao <> 'cancelado' \
                 and not exists (select from atendimentos t where t.clinica_id = d.clinica_id and t.id = d.atendimento_id and t.enganado_em is not null) \
             union all \
             select 4, r.compromisso_id, r.xmin::text::int8, true, r.enviada_em, r.enviada_em, coalesce(k.profissional_id = any($3), false) \
             from compromissos k join preconsultas r on r.clinica_id = k.clinica_id and r.compromisso_id = k.id \
             where k.paciente_id = $1 and r.enviada_em is not null) x order by x.quando desc, x.id desc",
    )
    .bind(paciente)
    .bind(&s.clinica.fuso)
    .bind(&outra.profissionais)
    .bind(agora)
    .fetch_all(&mut **tx)
    .await?)
}

/// O texto de cada linha, com o `tipo` dela. O título do que veio de fora entra como nome da coluna: "Alergias no sistema antigo: AAS".
const TEXTOS: &str = "select 0, a.id, false as bloco, concat_ws(E'\\n', a.texto, (select string_agg(v #>> '{}', E'\\n') \
         from jsonb_path_query(jsonb_build_array(a.marcas, a.exame), 'strict $.** ? (@.type() == \"string\")') v)) as texto \
         from atendimentos a where a.id = any($1) \
     union all select 1, d.id, false, d.texto from adendos d where d.id = any($1) \
     union all select 2, t.id, t.tipo <> 'evolucao', case when t.titulo is null or strpos(t.texto, E'\\n') > 0 or strpos(t.texto, ':') > 0 \
         then concat_ws(E'\\n', t.titulo, t.texto) else t.titulo || ': ' || t.texto end from trazidos t where t.id = any($1) \
     union all select 3, d.id, false, d.texto from documentos d where d.id = any($1) \
     union all select 4, r.compromisso_id, false, concat_ws(E'\\n', r.respostas ->> 'motivo', r.respostas ->> 'conta', \
         (select string_agg(v #>> '{}', E'\\n') from jsonb_path_query(r.respostas -> 'perguntas', 'strict $.** ? (@.type() == \"string\")') v)) \
         from preconsultas r where r.compromisso_id = any($1)";

/// O que cada texto diz, lendo só o que ainda não se leu.
async fn lidos(
    tx: &mut Tx,
    s: &Sessao,
    c: &Arc<Catalogo>,
    l: &[Fonte],
) -> Resposta<HashMap<(i32, Uuid), Arc<Lido>>> {
    let chave = |f: &Fonte| (s.clinica.id, f.tipo, f.id, f.marca);
    let mut tudo = HashMap::with_capacity(l.len());
    let mut faltam: Vec<&Fonte> = vec![];
    for f in l {
        match LIDOS.get(&chave(f)).await {
            Some(x) => _ = tudo.insert((f.tipo, f.id), x),
            None => faltam.push(f),
        }
    }
    for leva in faltam.chunks(LEVA) {
        let ids: Vec<Uuid> = leva.iter().map(|f| f.id).collect();
        let textos: Vec<(i32, Uuid, bool, String)> =
            sqlx::query_as(TEXTOS).bind(ids).fetch_all(&mut **tx).await?;
        let c = c.clone();
        let prontos = tokio::task::spawn_blocking(move || {
            textos
                .into_iter()
                .map(|(tipo, id, bloco, t)| ((tipo, id), Arc::new(escrita::le(&t, bloco, &c))))
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|e| Erro::Interno(e.to_string()))?;
        tudo.extend(prontos);
        for f in leva {
            if let Some(x) = tudo.get(&(f.tipo, f.id)) {
                LIDOS.insert(chave(f), x.clone()).await;
            }
        }
    }
    Ok(tudo)
}

impl Passado {
    /// `agora` é a consulta aberta na tela, que `relido` lê: aqui ela não conta.
    ///
    /// # Errors
    /// Quando o banco não responde.
    pub(crate) async fn le(
        tx: &mut Tx,
        s: &Sessao,
        c: &Arc<Catalogo>,
        paciente: Uuid,
        agora: Option<Uuid>,
        outra: &DeOutra,
    ) -> Resposta<Self> {
        let fontes = fontes(tx, s, paciente, agora, outra).await?;
        let lidos = lidos(tx, s, c, &fontes).await?;
        let mut l: Vec<Escrita> = vec![];
        if lidos.values().any(|x| !x.achadas.is_empty()) {
            let (ficha, respostas): (Jsonb<Vec<DaFicha>>, Jsonb<Vec<Respondida>>) = sqlx::query_as(
                "select (select coalesce(jsonb_agg(jsonb_build_object('substancia', a.substancia, 'retirada_em', a.retirada_em)), '[]') \
                     from alergias a where a.paciente_id = $1), \
                     (select coalesce(jsonb_agg(jsonb_build_object('substancia', d.substancia, 'frase', d.frase, 'quando', d.quando)), '[]') \
                     from alergias_de_outro d where d.paciente_id = $1)",
            )
            .bind(paciente)
            .fetch_one(&mut **tx)
            .await?;
            for f in &fontes {
                for a in lidos.get(&(f.tipo, f.id)).into_iter().flat_map(|x| &x.achadas) {
                    let Some(nome) = (if f.outra { so_o_nome(&a.nome, c) } else { Some(a.nome.clone()) })
                    else {
                        continue;
                    };
                    let chave = palavras(&nome).join(" ");
                    // A retirada com motivo responde pelo que já estava escrito, e só pelo mesmo nome.
                    let na_ficha = ficha.iter().any(|x| {
                        mesma_alergia(&nome, &x.substancia, c)
                            && x.retirada_em
                                .is_none_or(|q| q >= f.desde && mesma_alergia(&x.substancia, &nome, c))
                    });
                    let respondida = respostas
                        .iter()
                        .any(|r| r.frase == a.frase && r.quando >= f.desde && r.substancia == chave);
                    if na_ficha || respondida {
                        continue;
                    }
                    let i = l.iter().position(|e| palavras(&e.substancia).join(" ") == chave).unwrap_or_else(
                        || {
                            l.push(Escrita { substancia: nome, vezes: vec![] });
                            l.len() - 1
                        },
                    );
                    if l[i].vezes.iter().any(|v| v.resumo == a.frase) {
                        continue;
                    }
                    l[i].vezes.push(Vez {
                        id: crate::relido::resumo_da(&format!("{} {chave}", f.id))[..32].to_owned(),
                        em: f.dia.filter(|_| !f.outra).map(|d| d.to_string()),
                        dia: f.dia.filter(|_| !f.outra),
                        de: if f.outra { "outra" } else { DE[f.tipo as usize] },
                        frase: (!f.outra).then(|| a.trecho.clone()),
                        fonte: (f.id, f.tipo == 0),
                        resumo: a.frase.clone(),
                    });
                }
            }
        }
        let nega = (fontes.iter().filter(|_| l.is_empty()))
            .find(|f| !f.outra && lidos.get(&(f.tipo, f.id)).is_some_and(|x| x.nega))
            .map(|f| Negou { em: f.dia.map(|d| d.to_string()) });
        // Nomes do mesmo remédio perguntam um de cada vez: registrar o primeiro costuma responder aos outros.
        let mut saem: Vec<Escrita> = vec![];
        for mut e in l {
            let repete = |x: &Escrita| mesma_alergia(&e.substancia, &x.substancia, c);
            if !saem.iter().any(repete) {
                e.vezes.truncate(FRASES);
                saem.push(e);
            }
        }
        Ok(Self { escritas: saem, nega })
    }

    /// Segura a assinatura até ir para a ficha, ou até alguém dizer que não é desta pessoa.
    pub(crate) fn trava(&self, paciente: &str) -> Option<Erro> {
        let e = self.escritas.first()?;
        let v = e.vezes.first()?;
        let onde = match (&v.frase, v.dia) {
            (Some(f), Some(d)) => {
                format!("Em {:02}/{:02}/{} está escrito: \"{f}\", e", d.day(), u8::from(d.month()), d.year())
            }
            (Some(f), None) => format!("No que veio de outro sistema está escrito: \"{f}\", e"),
            _ => format!("Outro registro desta clínica diz alergia a {}, e", e.substancia),
        };
        Some(Erro::conflito(
            "alergia_no_texto",
            format!("{onde} a ficha não tem. Registre a alergia, ou diga que não é de {paciente}."),
        ))
    }
}

#[derive(Deserialize)]
pub struct NaoEDela {
    substancia: String,
    /// Os `id` das frases que a tela mostrou.
    frases: Vec<String>,
}

/// `POST /pacientes/{id}/alergias-de-outro`: "não é alergia dela". Vale para as frases que a pessoa leu, no que já estava
/// escrito. Frase nova, ou a mesma escrita depois, pergunta de novo.
pub async fn nao_e_da_pessoa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<NaoEDela>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::EditarProntuario)?;
    let chave = palavras(&aceita(e.substancia, 120)?).join(" ");
    let c = catalogo::do_banco(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    sqlx::query("select from pacientes where id = $1")
        .bind(paciente)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let p = Passado::le(&mut tx, &s, &c, paciente, None, &outra).await?;
    let lidas: Vec<&Vez> = (p.escritas.iter())
        .filter(|x| palavras(&x.substancia).join(" ") == chave)
        .flat_map(|x| &x.vezes)
        .filter(|v| e.frases.contains(&v.id))
        .collect();
    // Já respondida, ou o texto mudou: não há o que guardar.
    if lidas.is_empty() {
        return Ok(StatusCode::NO_CONTENT);
    }
    let ids: Vec<Uuid> = lidas.iter().map(|_| novo_id()).collect();
    // Na consulta, a resposta fica nela também: a receita de lá não pergunta de novo.
    let consultas: Vec<Option<Uuid>> = lidas.iter().map(|v| v.fonte.1.then_some(v.fonte.0)).collect();
    let textos: Vec<Uuid> = lidas.iter().map(|v| v.fonte.0).collect();
    let frases: Vec<&str> = lidas.iter().map(|v| v.resumo.as_str()).collect();
    sqlx::query(
        "with nova as ( \
             insert into alergias_de_outro (clinica_id, id, atendimento_id, texto_id, paciente_id, substancia, frase, usuario_id) \
             select $1, f.id, f.consulta, case when f.consulta is null then f.texto end, $2, $3, f.frase, $4 \
             from unnest($5::uuid[], $6::uuid[], $7::uuid[], $8::text[]) f(id, consulta, texto, frase) \
             on conflict do nothing returning id) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
         select $1, $9, $4, 'disse_de_outro', 'paciente', $2 where exists (select from nova)",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .bind(chave)
    .bind(s.usuario)
    .bind(ids)
    .bind(consultas)
    .bind(textos)
    .bind(frases)
    .bind(novo_id())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
