//! O animal: um paciente com espécie, raça e tutor. Nome e nascimento moram em `pacientes`, como os de todo mundo.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro,
    Permissao::{EditarPaciente, VerFichaPaciente, VerProntuario},
    Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos, novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{Date, Month, OffsetDateTime};
use uuid::Uuid;

use crate::{
    tipos::{Dia, entra, talvez, texto, veio},
    tutores,
};

const ESPECIES: [&str; 9] = ["cao", "gato", "ave", "roedor", "coelho", "reptil", "cavalo", "bovino", "outro"];

#[derive(Serialize, sqlx::FromRow)]
pub struct Animal {
    paciente_id: Uuid,
    nome: String,
    tutor: Value,
    especie: String,
    raca: Option<String>,
    sexo: Option<String>,
    castrado: Option<bool>,
    pelagem: Option<String>,
    microchip: Option<String>,
    porte: Option<String>,
    nascimento: Option<Dia>,
    nascimento_estimado: bool,
    peso: Option<Value>,
    obito: Option<Value>,
    versao: i32,
}

async fn le(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Animal> {
    let mut a: Animal = sqlx::query_as(
        "select a.paciente_id, p.nome, jsonb_build_object('id', t.id, 'nome', t.nome, 'telefone', t.telefone) as tutor, a.especie, a.raca, \
             a.sexo, a.castrado, a.pelagem, a.microchip, a.porte, p.nascimento, a.nascimento_estimado, peso_do_animal(p.id) as peso, \
             obito_do_animal(p.id, true) as obito, a.versao \
         from animais a join pacientes p on p.clinica_id = a.clinica_id and p.id = a.paciente_id \
             join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id \
         where a.clinica_id = $1 and a.paciente_id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    // O que se escreveu do óbito é prontuário. O balcão só precisa saber que houve.
    if let Some(o) = a.obito.as_mut().filter(|_| !s.permissoes.tem(VerProntuario)) {
        o["nota"] = Value::Null;
    }
    Ok(a)
}

pub async fn ve(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Animal>> {
    let mut tx = entra(&app, &s, VerFichaPaciente, "veterinaria").await?;
    let a = le(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(a))
}

#[derive(Deserialize)]
pub struct Quais {
    ids: String,
}

/// De quem é cada um, para a agenda e o dia. Quem não é animal só não vem.
pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Quais>) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, VerFichaPaciente, "veterinaria").await?;
    let ids = q
        .ids
        .split(',')
        .filter(|i| !i.is_empty())
        .map(str::parse)
        .collect::<Result<Vec<Uuid>, _>>()
        .map_err(|_| Erro::invalido("ids_invalidos", "Não deu para entender quais pacientes são."))?;
    if ids.len() > 60 {
        return Err(Erro::invalido("ids_demais", "Peça até 60 de cada vez."));
    }
    let itens: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('paciente_id', a.paciente_id, 'especie', a.especie, 'raca', a.raca, \
             'obito', obito_do_animal(a.paciente_id), \
             'tutor', jsonb_build_object('id', t.id, 'nome', t.nome, 'telefone', t.telefone)) \
         from animais a join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id \
         where a.clinica_id = $1 and a.paciente_id = any($2)",
    )
    .bind(s.clinica.id)
    .bind(ids)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

fn especie(e: &str) -> Resposta<&str> {
    if ESPECIES.contains(&e) {
        Ok(e)
    } else {
        Err(Erro::invalido("especie_invalida", "Escolha a espécie na lista."))
    }
}
fn sexo(e: Option<&str>) -> Resposta<Option<&str>> {
    match e {
        None | Some("") => Ok(None),
        Some("macho" | "femea") => Ok(e),
        _ => Err(Erro::invalido("sexo_invalido", "Escolha macho ou fêmea.")),
    }
}
/// O leitor às vezes põe espaço e traço: guarda só letra e número.
fn microchip(t: Option<&str>) -> Resposta<Option<String>> {
    let t: Option<String> = t
        .map(|t| t.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase())
        .filter(|t| !t.is_empty());
    if t.as_ref().is_some_and(|t| !(6..=20).contains(&t.len())) {
        return Err(Erro::invalido("microchip_invalido", "Confira o número do microchip."));
    }
    Ok(t)
}
fn nascimento(d: Option<Dia>) -> Resposta<Option<Dia>> {
    // Um dia de folga: o servidor está em outro fuso.
    let amanha = OffsetDateTime::now_utc().date().saturating_add(time::Duration::DAY);
    let certo =
        |d: Dia| d.0 <= amanha && Date::from_calendar_date(1900, Month::January, 1).is_ok_and(|a| d.0 >= a);
    if d.is_some_and(|d| !certo(d)) {
        return Err(Erro::invalido("nascimento_invalido", "Confira o nascimento."));
    }
    Ok(d)
}

fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some("microchip_repetido") => Erro::conflito(
            "microchip_repetido",
            "Este microchip já está em outro animal. Confira o número ou procure por ele.",
        ),
        Some("animais_clinica_id_tutor_id_fkey") => Erro::NaoEncontrado,
        _ => e,
    }
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    tutor_id: Option<Uuid>,
    tutor: Option<tutores::Novo>,
    nome: String,
    especie: String,
    raca: Option<String>,
    sexo: Option<String>,
    castrado: Option<bool>,
    pelagem: Option<String>,
    microchip: Option<String>,
    porte: Option<String>,
    nascimento: Option<Dia>,
    #[serde(default)]
    nascimento_estimado: bool,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Animal>)> {
    let mut tx = entra(&app, &s, EditarPaciente, "veterinaria").await?;
    let nome = texto(&n.nome.split_whitespace().collect::<Vec<_>>().join(" "), "o nome do animal", 2, 160)?;
    let id = n.id.unwrap_or_else(novo_id);
    let tutor = match (n.tutor_id, &n.tutor) {
        (Some(t), None) => t,
        (None, Some(t)) => t.id(),
        _ => return Err(Erro::invalido("sem_tutor", "Diga quem é o tutor: escolha um ou cadastre na hora.")),
    };
    let nascimento = nascimento(n.nascimento)?;
    let novo = sqlx::query(
        "insert into pacientes (clinica_id, id, nome, nascimento) values ($1, $2, $3, $4) on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&nome)
    .bind(nascimento)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    // O mesmo pedido de novo devolve o animal que já existe, sem outro tutor.
    if novo || falta_o_animal(&mut tx, &s, id).await? {
        if let Some(t) = &n.tutor {
            tutores::grava(&mut tx, &s, tutor, t).await?;
        }
        let nascimento =
            if novo { nascimento } else { completa(&mut tx, &s, id, &nome, nascimento, tutor).await? };
        sqlx::query(
            "insert into animais (clinica_id, paciente_id, tutor_id, especie, raca, sexo, castrado, pelagem, microchip, porte, nascimento_estimado) \
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(tutor)
        .bind(especie(&n.especie)?)
        .bind(talvez(n.raca.as_deref(), "a raça", 2, 80)?)
        .bind(sexo(n.sexo.as_deref())?)
        .bind(n.castrado)
        .bind(talvez(n.pelagem.as_deref(), "a pelagem", 2, 80)?)
        .bind(microchip(n.microchip.as_deref())?)
        .bind(talvez(n.porte.as_deref(), "o porte", 2, 40)?)
        .bind(n.nascimento_estimado && nascimento.is_some())
        .execute(&mut *tx)
        .await
        .map_err(traduz)?;
        auditoria::registra(&mut tx, &s, "criou_animal", "paciente", Some(id), None).await?;
        if !novo {
            avisa(&mut tx, &s, id).await?;
        }
    }
    let a = le(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(a)))
}

/// A ficha existe e ainda não diz que animal é: veio de uma lista, ou a clínica ligou a veterinária depois. A linha fica
/// presa até o fim, para dois ao mesmo tempo não completarem a mesma. A que se juntou a outra não conta.
async fn falta_o_animal(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<bool> {
    let preso: Option<bool> = sqlx::query_scalar(
        "select junto_de is null from pacientes where clinica_id = $1 and id = $2 for update",
    )
    .bind(s.clinica.id)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    if preso != Some(true) {
        return Err(Erro::NaoEncontrado);
    }
    Ok(sqlx::query_scalar(
        "select not exists (select 1 from animais where clinica_id = $1 and paciente_id = $2)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .fetch_one(&mut **tx)
    .await?)
}

/// O contato e o CPF desta ficha eram do dono, e daqui em diante saem do tutor: o que ele ainda não tem fica com ele.
async fn completa(
    tx: &mut Tx,
    s: &Sessao,
    id: Uuid,
    nome: &str,
    nascimento: Option<Dia>,
    tutor: Uuid,
) -> Resposta<Option<Dia>> {
    sqlx::query(
        "update tutores t set cpf = coalesce(t.cpf, p.cpf), telefone = coalesce(t.telefone, p.telefone), email = coalesce(t.email, p.email), \
             versao = t.versao + 1 from pacientes p where p.clinica_id = $1 and p.id = $2 and t.clinica_id = $1 and t.id = $3 \
             and (t.cpf, t.telefone, t.email) is distinct from (coalesce(t.cpf, p.cpf), coalesce(t.telefone, p.telefone), coalesce(t.email, p.email))",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(tutor)
    .execute(&mut **tx)
    .await
    .map_err(tutores::traduz)?;
    Ok(sqlx::query_scalar(
        "update pacientes set nome = $3, nascimento = coalesce($4, nascimento), versao = versao + 1 \
         where clinica_id = $1 and id = $2 returning nascimento",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(nome)
    .bind(nascimento)
    .fetch_one(&mut **tx)
    .await?)
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    especie: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    raca: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    sexo: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    castrado: Option<Option<bool>>,
    #[serde(default, deserialize_with = "veio")]
    pelagem: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    microchip: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    porte: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    nascimento: Option<Option<Dia>>,
    nascimento_estimado: Option<bool>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Animal>> {
    let mut tx = entra(&app, &s, EditarPaciente, "veterinaria").await?;
    let mudou = sqlx::query(
        "update animais set especie = coalesce($4, especie), raca = case when $5 then $6 else raca end, sexo = case when $7 then $8 else sexo end, \
             castrado = case when $9 then $10 else castrado end, pelagem = case when $11 then $12 else pelagem end, \
             microchip = case when $13 then $14 else microchip end, porte = case when $15 then $16 else porte end, \
             nascimento_estimado = coalesce($17, nascimento_estimado), versao = versao + 1 \
         where clinica_id = $1 and paciente_id = $2 and versao = $3",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(m.versao)
    .bind(m.especie.as_deref().map(especie).transpose()?)
    .bind(m.raca.is_some())
    .bind(talvez(m.raca.flatten().as_deref(), "a raça", 2, 80)?)
    .bind(m.sexo.is_some())
    .bind(sexo(m.sexo.flatten().as_deref())?)
    .bind(m.castrado.is_some())
    .bind(m.castrado.flatten())
    .bind(m.pelagem.is_some())
    .bind(talvez(m.pelagem.flatten().as_deref(), "a pelagem", 2, 80)?)
    .bind(m.microchip.is_some())
    .bind(microchip(m.microchip.flatten().as_deref())?)
    .bind(m.porte.is_some())
    .bind(talvez(m.porte.flatten().as_deref(), "o porte", 2, 40)?)
    .bind(m.nascimento_estimado)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if mudou == 0 {
        le(&mut tx, &s, id).await?;
        return Err(Erro::VersaoAntiga);
    }
    if let Some(d) = m.nascimento {
        sqlx::query(
            "update pacientes set nascimento = $3, versao = versao + 1 where clinica_id = $1 and id = $2 and nascimento is distinct from $3",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(nascimento(d)?)
        .execute(&mut *tx)
        .await?;
    }
    auditoria::registra(&mut tx, &s, "mudou_animal", "paciente", Some(id), None).await?;
    avisa(&mut tx, &s, id).await?;
    let a = le(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(a))
}

async fn avisa(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<()> {
    let versao: i32 = sqlx::query_scalar("select versao from pacientes where clinica_id = $1 and id = $2")
        .bind(s.clinica.id)
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
    eventos::publica(tx, s.clinica.id, "paciente", id, versao).await
}

#[derive(Deserialize)]
pub struct Troca {
    tutor_id: Uuid,
    motivo: String,
    versao: Option<i32>,
}

pub async fn troca_tutor(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(t): Corpo<Troca>,
) -> Resposta<Json<Animal>> {
    let mut tx = entra(&app, &s, EditarPaciente, "veterinaria").await?;
    let motivo = texto(&t.motivo, "o motivo da troca", 3, 300)?;
    let (de, versao): (Uuid, i32) = sqlx::query_as(
        "select tutor_id, versao from animais where clinica_id = $1 and paciente_id = $2 for update",
    )
    .bind(s.clinica.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    // Tocar duas vezes não é trocar duas vezes.
    if de != t.tutor_id {
        if t.versao.is_some_and(|v| v != versao) {
            return Err(Erro::VersaoAntiga);
        }
        sqlx::query("update animais set tutor_id = $3, versao = versao + 1 where clinica_id = $1 and paciente_id = $2")
            .bind(s.clinica.id)
            .bind(id)
            .bind(t.tutor_id)
            .execute(&mut *tx)
            .await
            .map_err(traduz)?;
        let detalhe = json!({ "de": de, "para": t.tutor_id, "motivo": motivo });
        auditoria::registra(&mut tx, &s, "trocou_tutor", "paciente", Some(id), Some(detalhe)).await?;
        avisa(&mut tx, &s, id).await?;
    }
    let a = le(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(a))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn microchip_guarda_so_o_que_vale() {
        assert_eq!(microchip(Some("981 020-000 123 456")).unwrap().as_deref(), Some("981020000123456"));
        assert_eq!(microchip(Some(" - ")).unwrap(), None);
        assert!(microchip(Some("12345")).is_err());
        assert!(microchip(Some("123456789012345678901")).is_err());
    }
}
