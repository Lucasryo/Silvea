//! O cadastro para outros programas. Prontuário, alergia, observação e contato de emergência não saem daqui: nem são
//! lidos.

use axum::http::StatusCode;
use nucleo::{Erro, Resposta, banco::Tx, novo_id};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::FromRow;
use time::{Date, Duration, Month, OffsetDateTime};
use uuid::Uuid;

use super::{Ped, anota_leitura, campos::le_dia, desde, pagina};
use crate::comum::{Dia, Hora, so_numeros, texto};

const PAGINA: usize = 100;

/// Quem vem no horário: alguém que a clínica já tem, ou nome e telefone.
#[derive(Deserialize)]
pub struct Quem {
    id: Option<Uuid>,
    nome: Option<String>,
    telefone: Option<String>,
    nascimento: Option<Dia>,
    cpf: Option<String>,
    email: Option<String>,
}

#[derive(FromRow)]
struct Ficha {
    id: Uuid,
    nome: Option<String>,
    nome_social: Option<String>,
    nascimento: Option<Dia>,
    cpf: Option<String>,
    telefone: Option<String>,
    email: Option<String>,
    convenio: Option<String>,
    convenio_validade: Option<Dia>,
    versao: i32,
}
impl Ficha {
    /// Quem só grava recebe de volta o id e a versão: o resto pode ser de antes, e ler é outro alcance.
    fn json(&self, p: &Ped) -> Value {
        if !p.chave.pode("pacientes.ler") {
            return json!({ "id": self.id, "versao": self.versao });
        }
        json!({ "id": self.id, "versao": self.versao, "nome": self.nome, "nome_social": self.nome_social, "nascimento": self.nascimento,
            "cpf": self.cpf, "telefone": self.telefone, "email": self.email, "convenio": self.convenio, "convenio_validade": self.convenio_validade })
    }
}

macro_rules! ficha {
    ($depois:literal) => {
        concat!(
            "select c.id, c.nome, c.nome_social, c.nascimento, c.cpf, c.telefone, c.email, c.convenio, c.convenio_validade, c.versao from ",
            $depois
        )
    };
}

/// O mesmo telefone, escrito de dois jeitos: com ou sem 55, com ou sem o nove, com ou sem pontuação. O DDD, quando os
/// dois têm, precisa bater.
#[must_use]
pub fn mesmo_telefone(a: &str, b: &str) -> bool {
    let partes = |t: &str| {
        let n = so_numeros(t);
        let n = if n.len() > 11 { n.strip_prefix("55").map(str::to_owned).unwrap_or(n) } else { n };
        let ddd = (n.len() >= 10).then(|| n[..2].to_owned());
        (n.len() >= 8).then(|| (ddd, n[n.len() - 8..].to_owned()))
    };
    match (partes(a), partes(b)) {
        (Some((x, a)), Some((y, b))) => a == b && (x.is_none() || y.is_none() || x == y),
        _ => false,
    }
}

#[must_use]
pub fn cpf_certo(cpf: &str) -> bool {
    let n: Vec<u32> = cpf.chars().filter_map(|c| c.to_digit(10)).collect();
    n.len() == 11
        && cpf.len() == 11
        && n.iter().any(|d| *d != n[0])
        && [9usize, 10].into_iter().all(|k| {
            let soma: u32 = n[..k].iter().zip((2..=11).rev().skip(10 - k)).map(|(d, peso)| d * peso).sum();
            soma * 10 % 11 % 10 == n[k]
        })
}

fn cpf(t: &str) -> Resposta<String> {
    let n = so_numeros(t);
    if cpf_certo(&n) {
        Ok(n)
    } else {
        Err(Erro::invalido("cpf_invalido", "Este CPF não existe. Confira os números."))
    }
}

fn telefone(t: &str) -> Resposta<String> {
    if (10..=13).contains(&so_numeros(t).len()) {
        Ok(t.trim().to_owned())
    } else {
        Err(Erro::invalido("telefone_invalido", "Confira o telefone, com DDD."))
    }
}

fn email(t: &str) -> Resposta<String> {
    let t = t.trim().to_lowercase();
    if t.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.')) {
        Ok(t)
    } else {
        Err(Erro::invalido("email_invalido", "Confira o e-mail."))
    }
}

fn nascimento(d: Date) -> Resposta<()> {
    // Um dia de folga: o servidor está em outro fuso.
    let amanha = OffsetDateTime::now_utc().date().saturating_add(Duration::DAY);
    if d > amanha || Date::from_calendar_date(1900, Month::January, 1).is_ok_and(|a| d < a) {
        return Err(Erro::invalido("nascimento_invalido", "Confira a data de nascimento."));
    }
    Ok(())
}

fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    if e.regra() == Some("paciente_cpf") {
        return Erro::conflito(
            "cpf_repetido",
            "Este CPF já está em outro cadastro. Procure a pessoa antes de criar.",
        );
    }
    e
}

/// Os mesmos cuidados da tela, com o que veio e só com ele. Vazio vira nulo.
pub(crate) fn arruma(m: &Map<String, Value>) -> Resposta<Map<String, Value>> {
    let mut sai = Map::new();
    for (k, v) in m.iter().filter(|(k, _)| !matches!(k.as_str(), "id" | "versao")) {
        let limite = match k.as_str() {
            "convenio" => 80,
            _ => 160,
        };
        let t = match v.as_str() {
            Some(t) => texto(Some(t.to_owned()), limite, "Texto")?,
            None => None,
        };
        let v = match (k.as_str(), t) {
            ("nome", t) => Value::from(
                t.filter(|t| t.chars().count() >= 2)
                    .ok_or_else(|| Erro::invalido("nome_invalido", "Mande o nome completo."))?,
            ),
            (_, None) => Value::Null,
            ("cpf", Some(t)) => cpf(&t)?.into(),
            ("telefone", Some(t)) => telefone(&t)?.into(),
            ("email", Some(t)) => email(&t)?.into(),
            ("nascimento", Some(t)) => {
                nascimento(le_dia(&t).ok_or_else(|| {
                    Erro::invalido("nascimento_invalido", "Confira a data de nascimento.")
                })?)?;
                t.into()
            }
            (_, Some(t)) => t.into(),
        };
        sai.insert(k.clone(), v);
    }
    Ok(sai)
}

async fn anota(
    p: &Ped,
    tx: &mut Tx,
    acao: &'static str,
    id: Uuid,
    campos: &Map<String, Value>,
) -> Resposta<()> {
    let nomes: Vec<&String> = campos.keys().collect();
    let detalhe = json!({ "chave": p.chave.quem(), "campos": nomes });
    nucleo::auditoria::registra_de(tx, p.clinica.id, None, acao, "paciente", Some(id), Some(detalhe)).await
}

/// `None` quando o id já existe.
async fn grava(p: &Ped, tx: &mut Tx, id: Uuid, campos: &Map<String, Value>) -> Resposta<Option<Ficha>> {
    sqlx::query_as(
        "insert into pacientes as c (clinica_id, id, nome, nome_social, nascimento, cpf, telefone, email, convenio, convenio_validade) \
         select $1, $2, r.nome, r.nome_social, r.nascimento, r.cpf, r.telefone, r.email, r.convenio, r.convenio_validade \
         from jsonb_populate_record(null::pacientes, $3) r on conflict (clinica_id, id) do nothing \
         returning id, nome, nome_social, nascimento, cpf, telefone, email, convenio, convenio_validade, versao",
    )
    .bind(p.clinica.id)
    .bind(id)
    .bind(Value::Object(campos.clone()))
    .fetch_optional(&mut **tx)
    .await
    .map_err(traduz)
}

/// A pessoa do horário. Quem já tem cadastro com o mesmo CPF, ou com o mesmo nome e telefone, não ganha outro.
pub async fn acha_ou_cria(p: &Ped, tx: &mut Tx, q: Quem) -> Resposta<Uuid> {
    if let Some(id) = q.id {
        return sqlx::query_scalar("select coalesce(junto_de, id) from pacientes where id = $1")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(Erro::NaoEncontrado);
    }
    let (Some(nome), Some(fone)) = (q.nome, q.telefone) else {
        return Err(Erro::invalido("falta_paciente", "Mande o id do paciente, ou o nome e o telefone."));
    };
    let campos = arruma(
        json!({ "nome": nome, "telefone": fone, "nascimento": q.nascimento, "cpf": q.cpf, "email": q.email })
            .as_object()
            .unwrap_or(&Map::new()),
    )?;
    let nome = campos["nome"].as_str().unwrap_or_default();
    let iguais: Vec<(Uuid, Option<String>, bool)> = sqlx::query_as(
        "select id, telefone, coalesce(cpf = $1, false) as pelo_cpf from pacientes \
         where junto_de is null and (cpf = $1 or (fim_do_telefone(telefone) = fim_do_telefone($2) and sem_acento(nome) = sem_acento($3) \
               and (cpf is null or $1::text is null) and (nascimento is null or $4::date is null or nascimento = $4))) \
         order by 3 desc, id limit 5",
    )
    .bind(campos["cpf"].as_str())
    .bind(&fone)
    .bind(nome)
    .bind(q.nascimento)
    .fetch_all(&mut **tx)
    .await?;
    if let Some(c) = iguais.iter().find(|c| c.2 || c.1.as_deref().is_some_and(|t| mesmo_telefone(t, &fone))) {
        return Ok(c.0);
    }
    let id = novo_id();
    anota(p, tx, "criou_pela_ligacao", id, &campos).await?;
    grava(p, tx, id, &campos).await?;
    Ok(id)
}

#[derive(Deserialize)]
struct Busca {
    telefone: Option<String>,
    cpf: Option<String>,
    mudou_desde: Option<Hora>,
    cursor: Option<Uuid>,
}

pub async fn lista(p: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    let b: Busca = Ped::le(&p.busca)?;
    let mut l: Vec<Ficha> = match (&b.telefone, &b.cpf, b.mudou_desde) {
        (Some(t), None, None) => {
            telefone(t)?;
            sqlx::query_as(ficha!("pacientes c where c.junto_de is null and fim_do_telefone(c.telefone) = fim_do_telefone($1) order by c.id limit 50"))
                .bind(t)
                .fetch_all(&mut **tx)
                .await?
        }
        (None, Some(c), None) => {
            sqlx::query_as(ficha!("pacientes c where c.junto_de is null and c.cpf = $1 limit 1"))
                .bind(cpf(c)?)
                .fetch_all(&mut **tx)
                .await?
        }
        (None, None, Some(h)) => {
            sqlx::query_as(ficha!(
                "(select distinct l.chave::uuid as id from passo_linhas l where l.passo_id >= $1 and l.tabela = 'pacientes' \
                    and ($2::uuid is null or l.chave::uuid > $2)) i \
                 join pacientes c on c.id = i.id and c.junto_de is null order by c.id limit 101"
            ))
            .bind(desde(h)?)
            .bind(b.cursor)
            .fetch_all(&mut **tx)
            .await?
        }
        _ => return Err(Erro::invalido("falta_busca", "Mande um destes: telefone, cpf ou mudou_desde.")),
    };
    if let Some(t) = &b.telefone {
        l.retain(|f| f.telefone.as_deref().is_some_and(|x| mesmo_telefone(x, t)));
    }
    let ids: Vec<Uuid> = l.iter().take(PAGINA).map(|f| f.id).collect();
    anota_leitura(p, tx, &ids).await?;
    Ok((StatusCode::OK, pagina(l.iter().map(|f| f.json(p)).collect(), PAGINA)))
}

pub async fn um(p: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    let f: Ficha = sqlx::query_as(ficha!("pacientes q join pacientes c on c.clinica_id = q.clinica_id and c.id = coalesce(q.junto_de, q.id) where q.id = $1"))
        .bind(p.id()?)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    anota_leitura(p, tx, &[f.id]).await?;
    Ok((StatusCode::OK, f.json(p)))
}

pub async fn cria(p: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    let campos = arruma(&p.corpo)?;
    let id = p.corpo.get("id").and_then(Value::as_str).and_then(|t| t.parse().ok()).unwrap_or_else(novo_id);
    let f = if let Some(f) = grava(p, tx, id, &campos).await? {
        anota(p, tx, "criou_pela_ligacao", id, &campos).await?;
        f
    } else {
        // Já existia: devolver a ficha é ler, e ler fica no histórico.
        if p.chave.pode("pacientes.ler") {
            anota_leitura(p, tx, &[id]).await?;
        }
        sqlx::query_as(ficha!("pacientes c where c.id = $1"))
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?
    };
    Ok((StatusCode::CREATED, f.json(p)))
}

pub async fn muda(p: &Ped, tx: &mut Tx) -> Resposta<(StatusCode, Value)> {
    let id = p.id()?;
    let campos = arruma(&p.corpo)?;
    let versao =
        p.corpo.get("versao").and_then(Value::as_i64).and_then(|v| i32::try_from(v).ok()).unwrap_or(0);
    // O registro começa igual ao que está no banco e só troca o que veio.
    let mudado: Option<Ficha> = sqlx::query_as(
        "update pacientes c set (nome, nome_social, nascimento, cpf, telefone, email, convenio, convenio_validade) = \
             (select r.nome, r.nome_social, r.nascimento, r.cpf, r.telefone, r.email, r.convenio, r.convenio_validade \
              from jsonb_populate_record(c, $3) r), versao = c.versao + 1 \
         where c.id = $1 and c.versao = $2 and c.junto_de is null \
         returning c.id, c.nome, c.nome_social, c.nascimento, c.cpf, c.telefone, c.email, c.convenio, c.convenio_validade, c.versao",
    )
    .bind(id)
    .bind(versao)
    .bind(Value::Object(campos.clone()))
    .fetch_optional(&mut **tx)
    .await
    .map_err(traduz)?;
    let Some(f) = mudado else {
        let existe =
            sqlx::query("select 1 from pacientes where id = $1").bind(id).fetch_optional(&mut **tx).await?;
        return Err(if existe.is_some() { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    };
    anota(p, tx, "mudou_pela_ligacao", id, &campos).await?;
    if campos.contains_key("nome") || campos.contains_key("nome_social") {
        sqlx::query("select avisa('paciente', $1, $2)").bind(id).bind(f.versao).execute(&mut **tx).await?;
    }
    Ok((StatusCode::OK, f.json(p)))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn telefone_bate_de_qualquer_jeito_escrito() {
        for (a, b) in [
            ("(11) 90000-0001", "5511900000001"),
            ("11 90000-0001", "1100000001"),
            ("90000-0001", "+55 11 90000-0001"),
        ] {
            assert!(mesmo_telefone(a, b), "{a} e {b}");
        }
        assert!(!mesmo_telefone("(11) 90000-0001", "(21) 90000-0001"), "outro DDD é outra pessoa");
        assert!(!mesmo_telefone("123", "123"));
    }

    #[test]
    fn cpf_confere() {
        assert!(cpf_certo("52998224725") && !cpf_certo("52998224724") && !cpf_certo("11111111111"));
    }
}
