//! Aparelhos e a temperatura de cada turno. O dia, o turno, a faixa que valia e a ocorrência quem decide é o banco.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Resposta, Sessao, areas,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{Date, Duration};
use uuid::Uuid;

use crate::{
    ocorrencias,
    roteiros::{REDE_DE_FRIO, VACINACAO},
    tipos::{
        Dia, achou, configura, exige_texto, pessoa, registra, repetido, rotina, texto, traduz, troca, veio,
    },
};

/// Um trimestre e um pouco: mais que isso é a pasta, em PDF.
const MAIOR_PERIODO: i64 = 100;
const TIPOS: [&str; 6] =
    ["geladeira_vacina", "geladeira_medicamento", "freezer", "ambiente", "autoclave", "outro"];
const TURNOS: [&str; 3] = ["manha", "tarde", "noite"];

/// `l` é a leitura e `lu` quem leu.
macro_rules! leitura {
    () => {
        concat!(
            "jsonb_build_object('id', l.id, 'aparelho_id', l.aparelho_id, 'quando', l.quando, 'dia', l.dia, 'turno', l.turno, \
                 'atual', trim_scale(l.atual), 'minima', trim_scale(l.minima), 'maxima', trim_scale(l.maxima), \
                 'faixa', case when l.de is not null then jsonb_build_object('de', trim_scale(l.de), 'ate', trim_scale(l.ate)) end, \
                 'fora', l.fora, 'nota', l.nota, 'corrige', l.corrige, 'motivo', l.motivo, 'ocorrencia_id', l.ocorrencia_id, \
                 'corrigida_por', (select c.id from vig_leituras c where c.corrige = l.id), 'por', ",
            pessoa!("lu"),
            ")"
        )
    };
}
pub(crate) use leitura;

/// `$1` é o fuso. O que muda é o filtro.
macro_rules! aparelhos {
    ($filtro:literal) => {
        concat!(
            "select jsonb_build_object('id', a.id, 'nome', a.nome, 'onde', a.onde, 'tipo', a.tipo, \
                 'faixa', case when a.de is not null then jsonb_build_object('de', trim_scale(a.de), 'ate', trim_scale(a.ate)) end, \
                 'turnos', a.turnos, 'todo_dia', a.todo_dia, 'calibrado_ate', a.calibrado_ate, 'revisado_ate', a.revisado_ate, \
                 'ativo', a.ativo, 'versao', a.versao, 'hoje', coalesce(h.hoje, '[]')) \
             from vig_aparelhos a left join (select t.aparelho_id, jsonb_agg(jsonb_build_object('turno', t.turno, \
                 'falta', t.pedido and t.comecou and t.leitura_id is null, 'comecou', t.comecou, \
                 'leitura', case when l.id is not null then ",
            leitura!(),
            " end) order by array_position('{manha,tarde,noite}', t.turno)) as hoje \
               from vig_turnos((now() at time zone $1)::date, (now() at time zone $1)::date, $1) t \
               left join vig_leituras l on l.id = t.leitura_id left join usuarios lu on lu.id = l.por group by 1) h \
               on h.aparelho_id = a.id ",
            $filtro
        )
    };
}

pub async fn um(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Value> {
    let a = sqlx::query_scalar(aparelhos!("where a.id = $2"))
        .bind(&s.clinica.fuso)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;
    achou(a)
}

/// O que a tela oferece ao escolher o tipo. Só tem número o que tem fonte; o resto a clínica define.
fn sugestoes() -> Value {
    json!([{
        "tipo": "geladeira_vacina",
        "faixa": { "de": 2, "ate": 8 },
        "turnos": ["manha", "tarde"],
        "porque": "Vacina fica entre 2 e 8 °C, com leitura no começo e no fim da jornada. A máxima e a mínima se registram todo dia.",
        "normas": [REDE_DE_FRIO, VACINACAO],
        "onde": ["Pág. 67 e 93", "Art. 11, II"],
    }])
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    rotina(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Value> =
        sqlx::query_scalar(aparelhos!("order by a.ativo desc, sem_acento(a.nome), a.id limit 300"))
            .bind(&s.clinica.fuso)
            .fetch_all(&mut *tx)
            .await?;
    let turno: String = sqlx::query_scalar("select vig_turno((now() at time zone $1)::time)")
        .bind(&s.clinica.fuso)
        .fetch_one(&mut *tx)
        .await?;
    // Geladeira de vacina é de quem vacina.
    let vacina = areas::alguma(&areas::da_casa(&mut tx).await?, &["medica", "veterinaria"]);
    tx.commit().await?;
    let sugestoes = if vacina { sugestoes() } else { json!([]) };
    Ok(Json(json!({ "itens": itens, "turno": turno, "sugestoes": sugestoes })))
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
pub struct Faixa {
    de: f64,
    ate: f64,
}

/// O termômetro mostra uma casa. Mais que isso é dedo que escorregou.
fn grau(v: f64) -> Resposta<f64> {
    if v.is_finite() && (-99.0..=200.0).contains(&v) {
        Ok((v * 10.0).round() / 10.0)
    } else {
        Err(Erro::invalido("temperatura_impossivel", "Confira o número: ele não parece uma temperatura."))
    }
}

/// Longe demais para ser verdade sem olhar de novo: 85 numa geladeira de 2 a 8. Sair um pouco da faixa é achado, e entra
/// direto. Sem faixa, vale o que aquele tipo de aparelho alcança.
fn estranha(v: f64, tipo: &str, faixa: Option<(f64, f64)>) -> bool {
    let (de, ate) = match (faixa, tipo) {
        (Some((de, ate)), _) => {
            let folga = ((ate - de) * 3.0).max(10.0);
            (de - folga, ate + folga)
        }
        (None, "autoclave") => return false,
        (None, "freezer") => (-90.0, 30.0),
        (None, _) => (-30.0, 50.0),
    };
    v < de || v > ate
}

/// `5.2` vira `5,2`.
fn escrita(v: f64) -> String {
    v.to_string().replace('.', ",")
}

fn faixa(f: Option<Faixa>) -> Resposta<(Option<f64>, Option<f64>)> {
    let Some(f) = f else { return Ok((None, None)) };
    let (de, ate) = (grau(f.de)?, grau(f.ate)?);
    if de >= ate {
        return Err(Erro::invalido("faixa_invertida", "A menor temperatura vem antes da maior."));
    }
    Ok((Some(de), Some(ate)))
}

fn turnos(t: &[String]) -> Resposta<Vec<&'static str>> {
    if t.iter().any(|t| !TURNOS.contains(&t.as_str())) {
        return Err(Erro::invalido("turno_desconhecido", "Escolha entre manhã, tarde e noite."));
    }
    Ok(TURNOS.into_iter().filter(|x| t.iter().any(|t| t == x)).collect())
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    nome: String,
    onde: Option<String>,
    tipo: String,
    faixa: Option<Faixa>,
    #[serde(default)]
    turnos: Vec<String>,
    #[serde(default)]
    todo_dia: bool,
    calibrado_ate: Option<Dia>,
    revisado_ate: Option<Dia>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    configura(&app, &s).await?;
    let nome = exige_texto(c.nome, 2, 80, "Nome")?;
    let onde = texto(c.onde, 80, "Onde fica")?;
    if !TIPOS.contains(&c.tipo.as_str()) {
        return Err(Erro::invalido("tipo_desconhecido", "Escolha o tipo do aparelho."));
    }
    let ((de, ate), turnos) = (faixa(c.faixa)?, turnos(&c.turnos)?);
    let id = c.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let novo = sqlx::query(
        "insert into vig_aparelhos (clinica_id, id, nome, onde, tipo, de, ate, turnos, todo_dia, calibrado_ate, revisado_ate) \
         values ($1, $2, $3, $4, $5, $6::float8::numeric, $7::float8::numeric, $8, $9, $10, $11) \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&nome)
    .bind(onde)
    .bind(c.tipo)
    .bind(de)
    .bind(ate)
    .bind(turnos)
    .bind(c.todo_dia)
    .bind(c.calibrado_ate)
    .bind(c.revisado_ate)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if novo == 1 {
        registra(&mut tx, &s, "aparelho", "criou", id, 1, json!({ "nome": nome })).await?;
    }
    let a = um(&mut tx, &s, id).await?;
    if novo == 0 && a["nome"] != json!(nome) {
        return Err(repetido());
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(a)))
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    nome: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    onde: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    faixa: Option<Option<Faixa>>,
    turnos: Option<Vec<String>>,
    todo_dia: Option<bool>,
    #[serde(default, deserialize_with = "veio")]
    calibrado_ate: Option<Option<Dia>>,
    #[serde(default, deserialize_with = "veio")]
    revisado_ate: Option<Option<Dia>>,
    ativo: Option<bool>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    configura(&app, &s).await?;
    let nome = c.nome.map(|n| exige_texto(n, 2, 80, "Nome")).transpose()?;
    let (muda_onde, onde) = troca(c.onde, 80, "Onde fica")?;
    let (de, ate) = faixa(c.faixa.flatten())?;
    let turnos = c.turnos.as_deref().map(turnos).transpose()?;
    let mut tx = app.tx(&s).await?;
    let versao: Option<i32> = sqlx::query_scalar(
        "update vig_aparelhos set nome = coalesce($3, nome), onde = case when $4 then $5 else onde end, \
             de = case when $6 then $7::float8::numeric else de end, ate = case when $6 then $8::float8::numeric else ate end, \
             turnos = coalesce($9, turnos), todo_dia = coalesce($10, todo_dia), \
             calibrado_ate = case when $11 then $12 else calibrado_ate end, \
             revisado_ate = case when $13 then $14 else revisado_ate end, \
             ativo = coalesce($15, ativo), versao = versao + 1 \
         where id = $1 and versao = $2 returning versao",
    )
    .bind(id)
    .bind(c.versao)
    .bind(nome)
    .bind(muda_onde)
    .bind(onde)
    .bind(c.faixa.is_some())
    .bind(de)
    .bind(ate)
    .bind(turnos)
    .bind(c.todo_dia)
    .bind(c.calibrado_ate.is_some())
    .bind(c.calibrado_ate.flatten())
    .bind(c.revisado_ate.is_some())
    .bind(c.revisado_ate.flatten())
    .bind(c.ativo)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let a = um(&mut tx, &s, id).await?;
    let versao = versao.ok_or(Erro::VersaoAntiga)?;
    registra(&mut tx, &s, "aparelho", "mudou", id, versao, json!({ "nome": a["nome"] })).await?;
    tx.commit().await?;
    Ok(Json(a))
}

#[derive(Deserialize)]
pub struct Ler {
    id: Option<Uuid>,
    atual: f64,
    minima: Option<f64>,
    maxima: Option<f64>,
    nota: Option<String>,
    /// A leitura errada, que continua escrita ao lado desta.
    corrige: Option<Uuid>,
    motivo: Option<String>,
    /// A pessoa olhou de novo o visor, e o número estranho é aquele mesmo.
    #[serde(default)]
    confirmo: bool,
}

pub async fn le_agora(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(aparelho): Caminho<Uuid>,
    Corpo(c): Corpo<Ler>,
) -> Resposta<(StatusCode, Json<Value>)> {
    rotina(&app, &s).await?;
    let atual = grau(c.atual)?;
    let (minima, maxima) = (c.minima.map(grau).transpose()?, c.maxima.map(grau).transpose()?);
    let nota = texto(c.nota, 300, "Observação")?;
    let motivo = match c.corrige {
        Some(_) => Some(
            exige_texto(c.motivo.unwrap_or_default(), 3, 300, "Motivo")
                .map_err(|_| Erro::invalido("falta_motivo", "Diga por que está corrigindo."))?,
        ),
        None => None,
    };
    let id = c.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    // O gatilho abre a ocorrência antes de o banco ver o id repetido: o pedido que chegou duas vezes para aqui.
    let ja: Option<(Uuid, bool)> = sqlx::query_as(
        "select aparelho_id, atual = $2::float8::numeric(4,1) and por = $3 from vig_leituras where id = $1",
    )
    .bind(id)
    .bind(atual)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    if ja.is_some_and(|(a, igual)| a != aparelho || !igual) {
        return Err(repetido());
    }
    if ja.is_none() && !c.confirmo {
        let a: Option<(String, Option<f64>, Option<f64>)> =
            sqlx::query_as("select tipo, de::float8, ate::float8 from vig_aparelhos where id = $1")
                .bind(aparelho)
                .fetch_optional(&mut *tx)
                .await?;
        let (tipo, de, ate) = a.ok_or(Erro::NaoEncontrado)?;
        let faixa = de.zip(ate);
        if let Some(v) =
            [Some(atual), minima, maxima].into_iter().flatten().find(|v| estranha(*v, &tipo, faixa))
        {
            let longe = match faixa {
                Some((de, ate)) => format!("muito longe da faixa, de {} a {} °C", escrita(de), escrita(ate)),
                None => "fora do comum para este aparelho".to_owned(),
            };
            return Err(Erro::conflito(
                "confirme_a_temperatura",
                format!("{} °C está {longe}. Olhe de novo o visor antes de guardar.", escrita(v)),
            ));
        }
    }
    if ja.is_none() {
        sqlx::query(
            "insert into vig_leituras (clinica_id, id, aparelho_id, atual, minima, maxima, nota, corrige, motivo, por) \
             values ($1, $2, $3, $4::float8::numeric, $5::float8::numeric, $6::float8::numeric, $7, $8, $9, $10)",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(aparelho)
        .bind(atual)
        .bind(minima)
        .bind(maxima)
        .bind(nota)
        .bind(c.corrige)
        .bind(&motivo)
        .bind(s.usuario)
        .execute(&mut *tx)
        .await
        .map_err(traduz)?;
        let acao = if c.corrige.is_some() { "corrigiu" } else { "leu" };
        registra(&mut tx, &s, "leitura", acao, id, 1, json!({ "atual": atual, "motivo": motivo })).await?;
    }
    let leitura: Value = sqlx::query_scalar(concat!(
        "select ",
        leitura!(),
        " from vig_leituras l join usuarios lu on lu.id = l.por where l.id = $1"
    ))
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    let ocorrencia = match leitura["ocorrencia_id"].as_str().and_then(|o| o.parse().ok()) {
        Some(o) => Some(ocorrencias::uma(&mut tx, &s, o).await?),
        None => None,
    };
    let a = um(&mut tx, &s, aparelho).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "leitura": leitura, "aparelho": a, "ocorrencia": ocorrencia }))))
}

#[derive(Deserialize)]
pub struct Periodo {
    pub de: Option<Dia>,
    pub ate: Option<Dia>,
}

impl Periodo {
    /// Sem dizer, os últimos `dias` até hoje.
    pub fn fecha(&self, hoje: Date, dias: i64, maior: i64) -> Resposta<(Dia, Dia)> {
        let ate = self.ate.map_or(hoje, |d| d.0).min(hoje);
        let de = self.de.map_or_else(|| ate.saturating_sub(Duration::days(dias - 1)), |d| d.0);
        if de > ate {
            return Err(Erro::invalido("periodo_invertido", "O começo do período vem antes do fim."));
        }
        if (ate - de).whole_days() >= maior {
            return Err(Erro::invalido("periodo_longo", format!("Escolha até {maior} dias.")));
        }
        Ok((Dia(de), Dia(ate)))
    }
}

pub async fn hoje(tx: &mut Tx, s: &Sessao) -> Resposta<Date> {
    let d: Dia = sqlx::query_scalar("select (now() at time zone $1)::date")
        .bind(&s.clinica.fuso)
        .fetch_one(&mut **tx)
        .await?;
    Ok(d.0)
}

/// Todas as leituras, também as corrigidas, e os turnos que ficaram sem.
pub async fn leituras(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(aparelho): Caminho<Uuid>,
    Busca(q): Busca<Periodo>,
) -> Resposta<Json<Value>> {
    rotina(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let ha = sqlx::query("select from vig_aparelhos where id = $1")
        .bind(aparelho)
        .fetch_optional(&mut *tx)
        .await?;
    ha.ok_or(Erro::NaoEncontrado)?;
    let (de, ate) = q.fecha(hoje(&mut tx, &s).await?, 30, MAIOR_PERIODO)?;
    let itens: Vec<Value> = sqlx::query_scalar(concat!(
        "select ",
        leitura!(),
        " from vig_leituras l join usuarios lu on lu.id = l.por \
         where l.aparelho_id = $1 and l.dia between $2 and $3 order by l.quando desc, l.id desc limit 2000"
    ))
    .bind(aparelho)
    .bind(de)
    .bind(ate)
    .fetch_all(&mut *tx)
    .await?;
    let faltas: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('dia', dia, 'turno', turno) from vig_turnos($2, $3, $4) \
         where aparelho_id = $1 and pedido and comecou and leitura_id is null \
         order by dia desc, array_position('{manha,tarde,noite}', turno) desc",
    )
    .bind(aparelho)
    .bind(de)
    .bind(ate)
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "de": de, "ate": ate, "itens": itens, "faltas": faltas })))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod testes {
    use time::macros::date;

    use super::*;

    #[test]
    fn temperatura_fica_com_uma_casa_e_o_impossivel_nao_passa() {
        assert_eq!(grau(5.24).unwrap(), 5.2);
        assert_eq!(grau(-18.0).unwrap(), -18.0);
        for v in [f64::NAN, f64::INFINITY, 520.0, -120.0] {
            assert!(grau(v).is_err(), "{v}");
        }
        assert!(faixa(Some(Faixa { de: 8.0, ate: 2.0 })).is_err());
    }

    #[test]
    fn longe_demais_pede_outra_olhada_e_perto_da_faixa_nao() {
        let geladeira = Some((2.0, 8.0));
        for (v, pede) in
            [(85.0, true), (52.0, true), (-20.0, true), (9.4, false), (15.0, false), (0.5, false)]
        {
            assert_eq!(estranha(v, "geladeira_vacina", geladeira), pede, "{v}");
        }
        assert!(!estranha(134.0, "autoclave", None) && !estranha(-18.0, "freezer", None));
        assert!(estranha(85.0, "ambiente", None));
    }

    #[test]
    fn turno_sai_na_ordem_do_dia_e_sem_repetir() {
        let t = |v: &[&str]| turnos(&v.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>());
        assert_eq!(t(&["noite", "manha", "noite"]).unwrap(), ["manha", "noite"]);
        assert!(t(&["madrugada"]).is_err());
    }

    #[test]
    fn periodo_para_em_hoje() {
        let hoje = date!(2026 - 12 - 21);
        let p = Periodo { de: None, ate: Some(Dia(date!(2027 - 01 - 10))) };
        assert_eq!(p.fecha(hoje, 30, 100).unwrap(), (Dia(date!(2026 - 11 - 22)), Dia(hoje)));
        assert!(Periodo { de: Some(Dia(date!(2025 - 01 - 01))), ate: None }.fecha(hoje, 30, 100).is_err());
    }
}
