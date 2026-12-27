//! Esterilização, do lote ao paciente. O que barra um uso mora no banco: aqui fica o recado para quem está na pia.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    aparelhos::hoje,
    tipos::{Dia, Lista, achou, esteriliza, exige_texto, pessoa, registra, repetido, traduz},
};

const PAGINA: i64 = 30;
const PACOTES: usize = 200;

/// `c` é o lote, `p` o pacote e `u` o uso. `$1` é o fuso.
macro_rules! situacao {
    () => {
        "case when u.id is not null then 'usado' when p.recolhido_em is not null then 'recolhido' \
              when c.situacao = 'esperando' then 'esperando' when p.vence_em < (now() at time zone $1)::date then 'vencido' \
              else 'pronto' end"
    };
}

/// `$2` diz se quem pede vê o nome do paciente.
macro_rules! pacote {
    () => {
        concat!(
            "jsonb_build_object('id', p.id, 'codigo', p.codigo, 'o_que', p.o_que, 'vence_em', p.vence_em, 'ciclo_id', p.ciclo_id, \
                 'situacao', ",
            situacao!(),
            ", 'recolhido', case when p.recolhido_em is not null then jsonb_build_object('quando', p.recolhido_em, 'motivo', p.recolhido_motivo) end, \
                 'usado', case when u.id is not null then jsonb_build_object('id', u.id, 'quando', u.quando, 'por', ",
            pessoa!("up"),
            ", 'atendimento_id', case when $2 then u.atendimento_id end, 'paciente_id', case when $2 then u.paciente_id end, \
                 'paciente', case when $2 then jsonb_build_object('id', q.id, 'nome', coalesce(q.nome_social, q.nome)) else '{\"oculto\": true}' end) end, \
                 'versao', p.versao)"
        )
    };
}

macro_rules! pacotes {
    ($antes:literal, $filtro:literal) => {
        concat!(
            "select ",
            $antes,
            pacote!(),
            " from vig_pacotes p join vig_ciclos c on c.id = p.ciclo_id left join vig_usos u on u.pacote_id = p.id \
              left join usuarios up on up.id = u.por left join pacientes q on q.id = u.paciente_id ",
            $filtro
        )
    };
}

macro_rules! ciclos {
    ($filtro:literal) => {
        concat!(
            "select jsonb_build_object('id', c.id, 'numero', c.numero, 'aparelho_id', c.aparelho_id, 'aparelho', a.nome, \
                 'quando', c.quando, 'por', ",
            pessoa!("cp"),
            ", 'metodo', c.metodo, 'implante', c.implante, 'indicador', jsonb_build_object('quimico', c.quimico, 'biologico', c.biologico), \
                 'situacao', c.situacao, 'liberado', case when c.liberado_em is not null then jsonb_build_object('por', ",
            pessoa!("cl"),
            ", 'quando', c.liberado_em) end, 'reprovado', case when c.reprovado_em is not null then jsonb_build_object('por', ",
            pessoa!("cr"),
            ", 'quando', c.reprovado_em, 'motivo', c.motivo) end, \
                 'conta', (select jsonb_build_object('total', count(*), 'pronto', count(*) filter (where x.s = 'pronto'), \
                         'esperando', count(*) filter (where x.s = 'esperando'), 'usado', count(*) filter (where x.s = 'usado'), \
                         'vencido', count(*) filter (where x.s = 'vencido'), 'recolhido', count(*) filter (where x.s = 'recolhido')) \
                     from (select ",
            situacao!(),
            " as s from vig_pacotes p left join vig_usos u on u.pacote_id = p.id where p.ciclo_id = c.id) x), \
                 'versao', c.versao) \
             from vig_ciclos c join vig_aparelhos a on a.id = c.aparelho_id join usuarios cp on cp.id = c.por \
             left join usuarios cl on cl.id = c.liberado_por left join usuarios cr on cr.id = c.reprovado_por ",
            $filtro
        )
    };
}

fn ve(s: &Sessao) -> bool {
    s.permissoes.tem(Permissao::VerFichaPaciente)
}

/// Ver em quem um pacote foi usado é ler um pedaço do prontuário, e fica no histórico de leitura de cada um.
async fn anota(tx: &mut Tx, s: &Sessao, pacotes: &Value) -> Resposta<()> {
    let mut quem: Vec<Uuid> = pacotes
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p["usado"]["paciente_id"].as_str()?.parse().ok())
        .collect();
    quem.sort_unstable();
    quem.dedup();
    if !quem.is_empty() {
        sqlx::query("select anota_leitura($1, p) from unnest($2::uuid[]) p")
            .bind(s.usuario)
            .bind(quem)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

pub async fn um(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Value> {
    let c: Option<Value> = sqlx::query_scalar(ciclos!("where c.id = $2"))
        .bind(&s.clinica.fuso)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;
    let mut c = achou(c)?;
    let l: Vec<Value> = sqlx::query_scalar(pacotes!("", "where p.ciclo_id = $3 order by p.n"))
        .bind(&s.clinica.fuso)
        .bind(ve(s))
        .bind(id)
        .fetch_all(&mut **tx)
        .await?;
    let l = Value::Array(l);
    anota(tx, s, &l).await?;
    c["pacotes"] = l;
    Ok(c)
}

#[derive(Deserialize)]
pub struct Quais {
    cursor: Option<Uuid>,
}

/// Os lotes, do mais novo, com a conta de cada um. Nome de paciente só no lote aberto.
pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Quais>) -> Resposta<Json<Value>> {
    esteriliza(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_scalar(ciclos!(
        "where $2::uuid is null or (c.quando, c.id) < (select x.quando, x.id from vig_ciclos x where x.id = $2) \
         order by c.quando desc, c.id desc limit $3"
    ))
    .bind(&s.clinica.fuso)
    .bind(q.cursor)
    .bind(PAGINA + 1)
    .fetch_all(&mut *tx)
    .await?;
    // O que já foi embalado aqui, com a validade que a clínica usou da última vez: ninguém escreve duas vezes.
    let antes: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('o_que', o_que, 'dias', dias, 'quantos', quantos) from ( \
             select distinct on (sem_acento(p.o_que)) p.o_que, p.vence_em - (c.quando at time zone $1)::date as dias, c.quando, \
                 count(*) over (partition by p.ciclo_id, sem_acento(p.o_que)) as quantos \
             from vig_pacotes p join vig_ciclos c on c.id = p.ciclo_id where c.quando > now() - interval '180 days' \
             order by sem_acento(p.o_que), c.quando desc) x order by quando desc, o_que limit 24",
    )
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    let metodos: Vec<String> = sqlx::query_scalar(
        "select metodo from vig_ciclos where quando > now() - interval '180 days' group by metodo order by max(quando) desc limit 6",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let l = Lista::corta(itens, usize::try_from(PAGINA).unwrap_or(30));
    Ok(Json(json!({ "itens": l.itens, "cursor": l.cursor, "antes": antes, "metodos": metodos })))
}

pub async fn abre(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    esteriliza(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let c = um(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(c))
}

#[derive(Deserialize)]
pub struct Embalado {
    o_que: String,
    /// A clínica define: a norma manda cada casa validar a própria data limite.
    vence_em: Dia,
    quantos: Option<u16>,
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    aparelho_id: Uuid,
    metodo: String,
    #[serde(default)]
    implante: bool,
    /// Vai um indicador biológico nesta carga.
    #[serde(default)]
    biologico: bool,
    pacotes: Vec<Embalado>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    esteriliza(&app, &s).await?;
    let metodo = exige_texto(c.metodo, 2, 80, "Método")?;
    if c.implante && !c.biologico {
        return Err(Erro::invalido(
            "implante_pede_biologico",
            "Carga com implante leva indicador biológico. Ponha um e marque aqui.",
        ));
    }
    let (mut nomes, mut datas) = (vec![], vec![]);
    let mut tx = app.tx(&s).await?;
    let agora = hoje(&mut tx, &s).await?;
    for p in c.pacotes {
        let quantos = usize::from(p.quantos.unwrap_or(1));
        if p.vence_em.0 < agora {
            return Err(Erro::invalido("ja_vencido", "A data limite de uso já passou. Confira."));
        }
        if quantos == 0 || nomes.len() + quantos > PACOTES {
            return Err(Erro::invalido("pacotes_demais", format!("Um lote tem de 1 a {PACOTES} pacotes.")));
        }
        let nome = exige_texto(p.o_que, 2, 80, "Pacote")?;
        nomes.extend(std::iter::repeat_n(nome, quantos));
        datas.extend(std::iter::repeat_n(p.vence_em, quantos));
    }
    if nomes.is_empty() {
        return Err(Erro::invalido("sem_pacote", "Diga o que entrou na carga."));
    }
    let id = c.id.unwrap_or_else(novo_id);
    // O gatilho dá o número antes de o banco ver o id repetido: o pedido que chegou duas vezes para aqui.
    let ja: Option<(Uuid, String)> =
        sqlx::query_as("select aparelho_id, metodo from vig_ciclos where id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    if ja.as_ref().is_some_and(|(a, m)| *a != c.aparelho_id || *m != metodo) {
        return Err(repetido());
    }
    if ja.is_none() {
        sqlx::query(
            "insert into vig_ciclos (clinica_id, id, aparelho_id, por, metodo, implante, biologico) \
             values ($1, $2, $3, $4, $5, $6, case when $7 then 'incubando' end)",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(c.aparelho_id)
        .bind(s.usuario)
        .bind(metodo)
        .bind(c.implante)
        .bind(c.biologico)
        .execute(&mut *tx)
        .await
        .map_err(traduz)?;
        sqlx::query(
            "insert into vig_pacotes (clinica_id, id, ciclo_id, n, o_que, vence_em) \
             select $1, id_em_ordem(), $2, n, o, v from unnest($3::text[], $4::date[]) with ordinality x(o, v, n)",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(&nomes)
        .bind(&datas)
        .execute(&mut *tx)
        .await
        .map_err(traduz)?;
        registra(&mut tx, &s, "ciclo", "abriu", id, 1, json!({ "pacotes": nomes.len() })).await?;
    }
    let v = um(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Quimico {
    Passou,
    Falhou,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Biologico {
    Negativo,
    Positivo,
}

#[derive(Deserialize)]
pub struct Resultado {
    versao: i32,
    quimico: Option<Quimico>,
    biologico: Option<Biologico>,
}

/// Indicador bom só fica anotado. Indicador ruim reprova na hora: ninguém precisa decidir se recolhe.
pub async fn resultado(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Resultado>,
) -> Resposta<Json<Value>> {
    esteriliza(&app, &s).await?;
    let motivo = match (c.quimico, c.biologico) {
        (None, None) => return Err(Erro::invalido("falta_resultado", "Diga o resultado do indicador.")),
        (_, Some(Biologico::Positivo)) => Some("Indicador biológico positivo"),
        (Some(Quimico::Falhou), _) => Some("Indicador químico falhou"),
        _ => None,
    };
    let mut tx = app.tx(&s).await?;
    let versao: Option<i32> = sqlx::query_scalar(
        "update vig_ciclos set quimico = coalesce($3, quimico), biologico = coalesce($4, biologico), versao = versao + 1, \
             situacao = case when $5::text is not null then 'reprovado' else situacao end, \
             reprovado_em = case when $5::text is not null then now() end, \
             reprovado_por = case when $5::text is not null then $6::uuid end, motivo = $5 \
         where id = $1 and versao = $2 returning versao",
    )
    .bind(id)
    .bind(c.versao)
    .bind(c.quimico.map(|q| if q == Quimico::Passou { "passou" } else { "falhou" }))
    .bind(c.biologico.map(|b| if b == Biologico::Negativo { "negativo" } else { "positivo" }))
    .bind(motivo)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let acao = if motivo.is_some() { "reprovou" } else { "anotou" };
    let d = json!({ "quimico": c.quimico, "biologico": c.biologico });
    fecha(tx, &s, id, versao, acao, d).await
}

#[derive(Deserialize)]
pub struct Liberar {
    versao: i32,
}

pub async fn libera(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Liberar>,
) -> Resposta<Json<Value>> {
    esteriliza(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let versao: Option<i32> = sqlx::query_scalar(
        "update vig_ciclos set situacao = 'liberado', liberado_em = now(), liberado_por = $3, versao = versao + 1 \
         where id = $1 and versao = $2 and situacao <> 'liberado' returning versao",
    )
    .bind(id)
    .bind(c.versao)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    fecha(tx, &s, id, versao, "liberou", json!({})).await
}

#[derive(Deserialize)]
pub struct Reprovar {
    versao: i32,
    motivo: String,
}

pub async fn reprova(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Reprovar>,
) -> Resposta<Json<Value>> {
    esteriliza(&app, &s).await?;
    let motivo = exige_texto(c.motivo, 3, 300, "Motivo")?;
    let mut tx = app.tx(&s).await?;
    let versao: Option<i32> = sqlx::query_scalar(
        "update vig_ciclos set situacao = 'reprovado', reprovado_em = now(), reprovado_por = $3, motivo = $4, versao = versao + 1 \
         where id = $1 and versao = $2 returning versao",
    )
    .bind(id)
    .bind(c.versao)
    .bind(s.usuario)
    .bind(&motivo)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    fecha(tx, &s, id, versao, "reprovou", json!({ "motivo": motivo })).await
}

/// Histórico, lote de volta e transação fechada. Sem `versao`, o lote não existe ou mudou antes.
async fn fecha(
    mut tx: Tx,
    s: &Sessao,
    id: Uuid,
    versao: Option<i32>,
    acao: &'static str,
    detalhe: Value,
) -> Resposta<Json<Value>> {
    let c = um(&mut tx, s, id).await?;
    let versao = versao.ok_or(Erro::VersaoAntiga)?;
    registra(&mut tx, s, "ciclo", acao, id, versao, detalhe).await?;
    tx.commit().await?;
    Ok(Json(c))
}

/// O código como a mão digita: sem traço, com espaço, com zero a menos.
fn codigo(t: &str) -> Resposta<String> {
    let partes: Vec<&str> = t.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).collect();
    let numero = |p: &str| p.parse::<u32>().ok().filter(|n| *n > 0);
    match partes[..] {
        [lote, n] => numero(lote).zip(numero(n)).map(|(l, n)| format!("{l}-{n:02}")),
        _ => None,
    }
    .ok_or(Erro::NaoEncontrado)
}

async fn pacote(tx: &mut Tx, s: &Sessao, codigo: &str) -> Resposta<Value> {
    let p: Option<Value> = sqlx::query_scalar(pacotes!(
        "jsonb_build_object('lote', c.numero, 'metodo', c.metodo, 'esterilizado_em', c.quando) || ",
        "where p.codigo = $3"
    ))
    .bind(&s.clinica.fuso)
    .bind(ve(s))
    .bind(codigo)
    .fetch_optional(&mut **tx)
    .await?;
    let p = Value::Array(vec![achou(p)?]);
    anota(tx, s, &p).await?;
    let Value::Array(mut p) = p else { return Err(Erro::NaoEncontrado) };
    achou(p.pop())
}

/// Quem aponta a câmera para a etiqueta ou digita o número.
pub async fn acha(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(c): Caminho<String>,
) -> Resposta<Json<Value>> {
    esteriliza(&app, &s).await?;
    let c = codigo(&c)?;
    let mut tx = app.tx(&s).await?;
    // Quem está com o pacote na mão precisa saber que o número é que não bate, e que por enquanto não se usa.
    let p = pacote(&mut tx, &s, &c).await.map_err(|e| match e {
        Erro::NaoEncontrado => Erro::Recusa {
            status: StatusCode::NOT_FOUND,
            codigo: "etiqueta_nao_achada",
            mensagem: format!(
                "Não achei o número {c}. Confira na etiqueta, e não use o pacote enquanto ele não aparecer aqui."
            ),
            espera: None,
        },
        e => e,
    })?;
    tx.commit().await?;
    Ok(Json(p))
}

#[derive(Deserialize)]
pub struct Usar {
    id: Option<Uuid>,
    /// Basta um dos dois. Com o atendimento, o paciente é o dele.
    paciente_id: Option<Uuid>,
    atendimento_id: Option<Uuid>,
}

pub async fn usa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(c): Caminho<String>,
    Corpo(u): Corpo<Usar>,
) -> Resposta<(StatusCode, Json<Value>)> {
    esteriliza(&app, &s).await?;
    s.exige(Permissao::VerFichaPaciente)?;
    let c = codigo(&c)?;
    let id = u.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let paciente: Uuid = match (u.atendimento_id, u.paciente_id) {
        (Some(a), _) => sqlx::query_scalar("select paciente_id from atendimentos where id = $1")
            .bind(a)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?,
        (None, Some(p)) => p,
        (None, None) => return Err(Erro::invalido("falta_paciente", "Diga em quem o pacote foi usado.")),
    };
    let pacote_id: Uuid = sqlx::query_scalar("select id from vig_pacotes where codigo = $1")
        .bind(&c)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let novo = sqlx::query(
        "insert into vig_usos (clinica_id, id, pacote_id, paciente_id, atendimento_id, por) values ($1, $2, $3, $4, $5, $6) \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(pacote_id)
    .bind(paciente)
    .bind(u.atendimento_id)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if novo == 1 {
        registra(&mut tx, &s, "uso_de_pacote", "usou", id, 1, json!({ "codigo": c })).await?;
    }
    let p = pacote(&mut tx, &s, &c).await?;
    if p["usado"]["id"] != json!(id) {
        return Err(repetido());
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(p)))
}

#[derive(Deserialize)]
pub struct Recolher {
    versao: i32,
    motivo: String,
}

/// Um pacote só: caiu, molhou, abriu.
pub async fn recolhe(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(c): Caminho<String>,
    Corpo(r): Corpo<Recolher>,
) -> Resposta<Json<Value>> {
    esteriliza(&app, &s).await?;
    let motivo = exige_texto(r.motivo, 3, 300, "Motivo")?;
    let c = codigo(&c)?;
    let mut tx = app.tx(&s).await?;
    let antes = pacote(&mut tx, &s, &c).await?;
    if antes["situacao"] == "usado" {
        return Err(Erro::conflito(
            "pacote_usado",
            "Este pacote já foi usado em alguém, e não dá para recolher.",
        ));
    }
    let feito: Option<(Uuid, i32)> = sqlx::query_as(
        "update vig_pacotes set recolhido_em = now(), recolhido_por = $3, recolhido_motivo = $4, versao = versao + 1 \
         where codigo = $1 and versao = $2 returning id, versao",
    )
    .bind(&c)
    .bind(r.versao)
    .bind(s.usuario)
    .bind(&motivo)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let (id, versao) = feito.ok_or(Erro::VersaoAntiga)?;
    registra(&mut tx, &s, "pacote", "recolheu", id, versao, json!({ "motivo": motivo })).await?;
    let p = pacote(&mut tx, &s, &c).await?;
    tx.commit().await?;
    Ok(Json(p))
}

/// O que já foi usado nesta pessoa, do mais novo.
pub async fn do_paciente(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Lista>> {
    esteriliza(&app, &s).await?;
    s.exige(Permissao::VerFichaPaciente)?;
    let mut tx = app.tx(&s).await?;
    sqlx::query("select from pacientes where id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let itens: Vec<Value> = sqlx::query_scalar(pacotes!(
        "jsonb_build_object('lote', c.numero, 'metodo', c.metodo, 'esterilizado_em', c.quando) || ",
        "where u.paciente_id = $3 order by u.quando desc, u.id desc limit 300"
    ))
    .bind(&s.clinica.fuso)
    .bind(ve(&s))
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query("select anota_leitura($1, $2)").bind(s.usuario).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(Lista::inteira(itens)))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    #[test]
    fn codigo_aceita_o_que_a_mao_digita() {
        for t in ["214-03", "214 3", "214-3", "0214.003", " 214 - 03 "] {
            assert_eq!(codigo(t).unwrap(), "214-03", "{t}");
        }
        for t in ["", "214", "214-03-1", "abc", "0-0", "99999999999-1"] {
            assert!(codigo(t).is_err(), "{t}");
        }
    }
}
