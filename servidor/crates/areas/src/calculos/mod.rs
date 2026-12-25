//! A conta que se faria de cabeça ou num site, pronta com o que já está na ficha. Mostra o que usou, de onde veio e de
//! que dia; o que falta; a faixa publicada; a fonte e a ressalva. Só lê: guardar o número é das fichas.

mod contas;
mod formulas;
mod mesa;

use axum::{Json, extract::State};
use nucleo::{
    App, Permissao, Resposta, Sessao, areas,
    banco::Tx,
    erro::{Caminho, Corpo},
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::types::Json as Jsonb;
use time::Date;
use uuid::Uuid;

use self::mesa::{Creatinina, De, Mesa, Valor};
use crate::{
    comum::{hoje, leu},
    fichas::{FICHAS, dia_de},
};

const MODULO: &str = "calculos";
/// Exame de sangue de uma vida toda não passa disto, e a linha mostra os 24 últimos.
const EXAMES: i64 = 200;

pub async fn ve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    faz(&app, &s, paciente, &Map::new()).await
}

#[derive(Deserialize)]
pub struct Rascunho {
    #[serde(default)]
    valores: Map<String, Value>,
}

/// Troca um número e refaz. Vai no corpo, e não no endereço, porque é dado de saúde. Não grava.
pub async fn refaz(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<Rascunho>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    faz(&app, &s, paciente, &e.valores).await
}

async fn faz(app: &App, s: &Sessao, paciente: Uuid, trocados: &Map<String, Value>) -> Resposta<Json<Value>> {
    app.exige_modulo(s, MODULO).await?;
    let mut tx = app.tx(s).await?;
    leu(&mut tx, s, paciente).await?;
    let area = area_de(&mut tx, s).await?;
    let mut m = Mesa::nova(area, hoje(&mut tx, s).await?);
    if contas::AREAS.contains(&area) {
        do_cadastro(&mut tx, &mut m, paciente).await?;
        das_medidas(&mut tx, s, &mut m, paciente).await?;
        if area == "medica" {
            dos_exames(&mut tx, &mut m, paciente).await?;
            da_gestacao(&mut tx, s, &mut m, paciente).await?;
        }
    }
    tx.commit().await?;
    let fora = m.troca(trocados);
    Ok(Json(json!({ "contas": contas::da_area(&m), "fora": fora })))
}

/// A área de quem pede. É ela que diz quais contas existem para esta pessoa.
async fn area_de(tx: &mut Tx, s: &Sessao) -> Resposta<&'static str> {
    let (dita, conselho): (Option<String>, Option<String>) = sqlx::query_as(
        "select p.area, coalesce(f.conselho, p.conselho) from profissionais p \
         left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id where p.id = $1",
    )
    .bind(s.profissional)
    .fetch_optional(&mut **tx)
    .await?
    .unwrap_or_default();
    let casa = areas::da_casa(tx).await?;
    Ok(areas::da_pessoa(dita.as_deref(), conselho.as_deref(), &casa).id)
}

async fn do_cadastro(tx: &mut Tx, m: &mut Mesa, paciente: Uuid) -> Resposta<()> {
    let (nasceu, sexo, especie): (Option<Date>, Option<String>, Option<String>) = sqlx::query_as(
        "select p.nascimento, f.sexo, a.especie from pacientes p \
         left join pacientes_ficha f on f.clinica_id = p.clinica_id and f.paciente_id = p.id \
         left join animais a on a.clinica_id = p.clinica_id and a.paciente_id = p.id where p.id = $1",
    )
    .bind(paciente)
    .fetch_one(&mut **tx)
    .await?;
    (m.nasceu, m.especie) = (nasceu, especie);
    match sexo.as_deref() {
        Some("feminino") => m.poe("sexo", Valor::T("feminino"), De::Cadastro, None),
        Some("masculino") => m.poe("sexo", Valor::T("masculino"), De::Cadastro, None),
        Some("intersexo") => m.intersexo = true,
        _ => {}
    }
    Ok(())
}

/// O último peso e a última altura das fichas desta área. O que foi escrito no prontuário errado não conta.
async fn das_medidas(tx: &mut Tx, s: &Sessao, m: &mut Mesa, paciente: Uuid) -> Resposta<()> {
    let fichas: Vec<&str> =
        FICHAS.iter().filter(|f| f.id != "gestacao" && f.areas.contains(&m.area)).map(|f| f.id).collect();
    let l: Vec<(String, f64, Date)> = sqlx::query_as(
        "select distinct on (c.id) c.id, (v.valores ->> c.id)::float8, (v.quando at time zone $4)::date \
         from avaliacoes v cross join (values ('peso'), ('altura')) c(id) \
         where v.paciente_id = $1 and v.ficha = any($2) and jsonb_typeof(v.valores -> c.id) = 'number' \
           and (v.quando at time zone $4)::date <= $3 \
           and not exists (select from atendimentos a where a.clinica_id = v.clinica_id and a.id = v.atendimento_id and a.enganado_em is not null) \
         order by c.id, v.quando desc, v.id desc",
    )
    .bind(paciente)
    .bind(&fichas)
    .bind(m.hoje)
    .bind(&s.clinica.fuso)
    .fetch_all(&mut **tx)
    .await?;
    for (id, v, em) in l {
        m.poe(if id == "peso" { "peso" } else { "altura" }, Valor::N(v), De::Ficha, Some(em));
    }
    Ok(())
}

async fn dos_exames(tx: &mut Tx, m: &mut Mesa, paciente: Uuid) -> Resposta<()> {
    let l: Vec<(String, String, f64, Option<String>, Date)> = sqlx::query_as(
        "select e.nome, i.nome, i.valor::float8, i.unidade, e.feito_em from exames e \
         join exame_itens i on i.clinica_id = e.clinica_id and i.exame_id = e.id \
         where e.paciente_id = $1 and e.retirado_em is null and i.valor is not null and i.nome ilike '%creatinina%' \
           and e.feito_em <= $2 order by e.feito_em desc, e.id desc, i.ordem limit $3",
    )
    .bind(paciente)
    .bind(m.hoje)
    .bind(EXAMES)
    .fetch_all(&mut **tx)
    .await?;
    for (exame, item, v, unidade, em) in l.into_iter().rev() {
        if !mesa::creatinina(&exame, &item) {
            continue;
        }
        match mesa::em_mg_dl(v, unidade.as_deref()) {
            Some(mg_dl) => m.creatininas.push(Creatinina { em, mg_dl }),
            None => m.sem_unidade = Some(em),
        }
    }
    if let Some(c) = m.creatininas.last().copied() {
        // Um exame novo que não se sabe ler não deixa o antigo passar por atual.
        if m.sem_unidade.is_none_or(|d| d <= c.em) {
            m.poe("creatinina", Valor::N(c.mg_dl), De::Exame, Some(c.em));
        }
    }
    Ok(())
}

/// As datas da gestação que está andando. Para na ficha que diz que ela terminou: dali para trás é outra.
async fn da_gestacao(tx: &mut Tx, s: &Sessao, m: &mut Mesa, paciente: Uuid) -> Resposta<()> {
    let l: Vec<(Jsonb<Map<String, Value>>, Date)> = sqlx::query_as(
        "select v.valores, (v.quando at time zone $3)::date from avaliacoes v \
         where v.paciente_id = $1 and v.ficha = 'gestacao' and (v.quando at time zone $3)::date between $2 - 320 and $2 \
           and not exists (select from atendimentos a where a.clinica_id = v.clinica_id and a.id = v.atendimento_id and a.enganado_em is not null) \
         order by v.quando desc, v.id desc limit 30",
    )
    .bind(paciente)
    .bind(m.hoje)
    .bind(&s.clinica.fuso)
    .fetch_all(&mut **tx)
    .await?;
    for (Jsonb(v), em) in l {
        let dia = |id: &str| v.get(id).and_then(Value::as_str).and_then(dia_de);
        let n = |id: &str| v.get(id).and_then(Value::as_f64);
        if dia("terminou").is_some() {
            break;
        }
        if let Some(d) = dia("dum").filter(|_| !m.dados.contains_key("dum")) {
            m.poe("dum", Valor::D(d), De::Ficha, Some(em));
        }
        // O dia e as semanas são do mesmo ultrassom: não se junta um com o outro de outra ficha.
        if let (Some(d), Some(sem)) = (dia("us_dia"), n("us_semanas"))
            && !m.dados.contains_key("us_dia")
        {
            m.poe("us_dia", Valor::D(d), De::Ficha, Some(em));
            m.poe("us_semanas", Valor::N(sem), De::Ficha, Some(em));
            m.poe("us_dias", Valor::N(n("us_dias").unwrap_or(0.0)), De::Ficha, Some(em));
        }
    }
    Ok(())
}
