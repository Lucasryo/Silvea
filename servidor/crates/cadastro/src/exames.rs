//! Resultados de exame, item a item, para desenhar a linha no tempo. `fora` é o número comparado com a faixa que veio
//! escrita no laudo. Aqui ninguém diz se é bom ou ruim: quem lê é a pessoa.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, areas,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::comum::{Dia, Hora, Mudanca, motivo, registra, traduz};

const PAGINA: i64 = 50;
const ITENS_MAX: usize = 200;

#[derive(Serialize, sqlx::FromRow)]
pub struct Exame {
    id: Uuid,
    paciente_id: Uuid,
    nome: String,
    feito_em: Dia,
    laboratorio: Option<String>,
    anexo_id: Option<Uuid>,
    registrado_por: String,
    registrado_em: Hora,
    retirado_em: Option<Hora>,
    retirado_motivo: Option<String>,
    versao: i32,
    itens: Value,
}

macro_rules! colunas {
    () => {
        "select e.id, e.paciente_id, e.nome, e.feito_em, e.laboratorio, e.anexo_id, u.nome as registrado_por, e.registrado_em, \
           e.retirado_em, e.retirado_motivo, e.versao, \
           (select coalesce(jsonb_agg(to_jsonb(i) - '{clinica_id,exame_id,ordem}'::text[] order by i.ordem), '[]') from exame_itens i \
            where i.clinica_id = e.clinica_id and i.exame_id = e.id) as itens \
         from exames e join usuarios u on u.clinica_id = e.clinica_id and u.id = e.registrado_por "
    };
}

/// `outra` são as contas de quem é de outra profissão: o exame que registraram não existe para quem pergunta.
async fn pega(tx: &mut Tx, id: Uuid, outra: &[Uuid]) -> Resposta<Option<Exame>> {
    Ok(sqlx::query_as(concat!(colunas!(), "where e.id = $1 and (e.registrado_por = any($2)) is not true"))
        .bind(id)
        .bind(outra)
        .fetch_optional(&mut **tx)
        .await?)
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    nome: String,
    feito_em: Dia,
    laboratorio: Option<String>,
    anexo_id: Option<Uuid>,
    itens: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    nome: String,
    /// `5.6` ou `"5,6"`, como está no laudo.
    valor: Option<Value>,
    texto: Option<String>,
    unidade: Option<String>,
    faixa_min: Option<Value>,
    faixa_max: Option<Value>,
    faixa_texto: Option<String>,
}

/// O número do laudo, sem passar por conta nenhuma que o arredonde.
fn numero(v: Option<&Value>) -> Resposta<Option<String>> {
    let t = match v {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(t)) if t.trim().is_empty() => return Ok(None),
        Some(Value::String(t)) => t.trim().replace(',', "."),
        _ => String::new(),
    };
    let sem_sinal = t.strip_prefix('-').unwrap_or(&t);
    let (i, f) = sem_sinal.split_once('.').unwrap_or((sem_sinal, "0"));
    let so = |t: &str, max: usize| (1..=max).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit());
    if so(i, 11) && so(f, 8) {
        Ok(Some(t))
    } else {
        Err(Erro::invalido(
            "numero_invalido",
            "Confira os números do resultado. Texto vai no campo de texto.",
        ))
    }
}

fn curto(t: Option<&str>, max: usize, nome: &str) -> Resposta<Option<String>> {
    let t: String = t.unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
    match t.chars().count() {
        0 => Ok(None),
        n if n <= max => Ok(Some(t)),
        _ => Err(Erro::invalido("texto_longo", format!("{nome}: use até {max} letras."))),
    }
}

impl Item {
    fn arruma(&self, ordem: usize) -> Resposta<Value> {
        let nome = curto(Some(&self.nome), 120, "Nome do item")?
            .ok_or_else(|| Erro::invalido("falta_nome", "Escreva o nome de cada item."))?;
        let (valor, texto) = (numero(self.valor.as_ref())?, curto(self.texto.as_deref(), 500, "Resultado")?);
        if valor.is_none() && texto.is_none() {
            return Err(Erro::invalido("falta_resultado", format!("Falta o resultado de {nome}.")));
        }
        Ok(json!({
            "ordem": ordem, "nome": nome, "valor": valor, "texto": texto,
            "unidade": curto(self.unidade.as_deref(), 30, "Unidade")?,
            "faixa_min": numero(self.faixa_min.as_ref())?, "faixa_max": numero(self.faixa_max.as_ref())?,
            "faixa_texto": curto(self.faixa_texto.as_deref(), 200, "Faixa")?,
        }))
    }
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Exame>)> {
    s.exige(Permissao::EditarProntuario)?;
    let nome = curto(Some(&e.nome), 120, "Nome do exame")?
        .filter(|n| n.chars().count() > 1)
        .ok_or_else(|| Erro::invalido("falta_nome", "Escreva o nome do exame."))?;
    let laboratorio = curto(e.laboratorio.as_deref(), 120, "Laboratório")?;
    if e.itens.is_empty() || e.itens.len() > ITENS_MAX {
        return Err(Erro::invalido("falta_resultado", "Registre de 1 a 200 itens."));
    }
    let hoje = time::OffsetDateTime::now_utc().date();
    // Um dia de folga: o servidor está em outro fuso.
    if e.feito_em.0 > hoje.saturating_add(time::Duration::DAY) || e.feito_em.0.year() < 1900 {
        return Err(Erro::invalido("data_invalida", "Confira a data do exame."));
    }
    let itens = e.itens.iter().enumerate().map(|(n, i)| i.arruma(n)).collect::<Resposta<Vec<_>>>()?;
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    // O arquivo de origem precisa ser deste paciente, do prontuário e da mesma profissão.
    let novo = sqlx::query(concat!(
        "with e as (insert into exames (clinica_id, id, paciente_id, nome, feito_em, laboratorio, anexo_id, registrado_por) \
             select $1, $2, $3, $4, $5, $6, $7, $8 where $7 is null or exists (select 1 from anexos a \
               where a.id = $7 and a.paciente_id = $3 and a.situacao = 'pronto' and a.tipo <> 'documento' and ",
        crate::anexos::da_profissao!("$10", "$11"),
        ") \
             on conflict (clinica_id, id) do nothing returning id) \
         insert into exame_itens (clinica_id, exame_id, ordem, nome, valor, texto, unidade, faixa_min, faixa_max, faixa_texto) \
         select $1, e.id, i.ordem, i.nome, i.valor, i.texto, i.unidade, i.faixa_min, i.faixa_max, i.faixa_texto \
         from e cross join jsonb_populate_recordset(null::exame_itens, $9) i",
    ))
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(nome)
    .bind(e.feito_em)
    .bind(laboratorio)
    .bind(e.anexo_id)
    .bind(s.usuario)
    .bind(Value::Array(itens))
    .bind(&outra.usuarios)
    .bind(&outra.profissionais)
    .execute(&mut *tx)
    .await
    .map_err(|e| match traduz(e.into()) {
        e if e.regra().is_some_and(|r| r.starts_with("exame_itens")) => {
            Erro::invalido("faixa_invalida", "A faixa começa depois de onde termina. Confira os números.")
        }
        e => e,
    })?;
    let x = pega(&mut tx, id, &outra.usuarios)
        .await?
        .filter(|x| novo.rows_affected() > 0 || x.paciente_id == paciente);
    let x = x.ok_or(Erro::NaoEncontrado)?;
    if novo.rows_affected() > 0 {
        let m = Mudanca {
            acao: "registrou_exame",
            alvo: "paciente",
            id: x.paciente_id,
            detalhe: json!({ "exame": id, "itens": novo.rows_affected() }),
            avisa: Some(("exame", 1)),
        };
        registra(&mut tx, &s, m).await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(x)))
}

#[derive(Deserialize)]
pub struct Filtro {
    cursor: Option<Uuid>,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    let mut tx = app.tx(&s).await?;
    le_prontuario(&mut tx, &s, paciente).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let mut l: Vec<Exame> = sqlx::query_as(concat!(
        colunas!(),
        "where e.paciente_id = $1 and ($2::uuid is null or (e.feito_em, e.id) < (select x.feito_em, x.id from exames x where x.id = $2)) \
           and (e.registrado_por = any($4)) is not true order by e.feito_em desc, e.id desc limit $3"
    ))
    .bind(paciente)
    .bind(f.cursor)
    .bind(PAGINA + 1)
    .bind(outra.usuarios)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mais = l.len() as i64 > PAGINA;
    if mais {
        l.pop();
    }
    let cursor = l.last().filter(|_| mais).map(|e| e.id);
    Ok(Json(json!({ "itens": l, "cursor": cursor })))
}

/// O paciente existe, e a leitura fica anotada.
async fn le_prontuario(tx: &mut Tx, s: &Sessao, paciente: Uuid) -> Resposta<()> {
    sqlx::query("select anota_leitura($1, id) from pacientes where id = $2")
        .bind(s.usuario)
        .bind(paciente)
        .fetch_optional(&mut **tx)
        .await?
        .map(|_| ())
        .ok_or(Erro::NaoEncontrado)
}

/// Cada item com os seus pontos, do mais antigo ao mais novo. Mesmo nome com outra unidade é outra linha: mg e g não
/// se juntam no mesmo desenho.
pub async fn no_tempo(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    let mut tx = app.tx(&s).await?;
    le_prontuario(&mut tx, &s, paciente).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let l: Vec<Value> = sqlx::query_scalar(
        "with p as (select i.*, e.feito_em, sem_acento(i.nome) as chave, lower(coalesce(i.unidade, '')) as u, \
                      row_number() over (partition by sem_acento(i.nome), lower(coalesce(i.unidade, '')) order by e.feito_em desc, e.id desc) as ultimo \
                    from exames e join exame_itens i on i.clinica_id = e.clinica_id and i.exame_id = e.id \
                    where e.paciente_id = $1 and e.retirado_em is null and (e.registrado_por = any($2)) is not true) \
         select jsonb_build_object('nome', max(nome) filter (where ultimo = 1), 'unidade', max(unidade) filter (where ultimo = 1), \
                  'pontos', jsonb_agg(jsonb_build_object('exame_id', exame_id, 'feito_em', feito_em, 'valor', valor, 'texto', texto, \
                    'faixa_min', faixa_min, 'faixa_max', faixa_max, 'faixa_texto', faixa_texto, 'fora', fora) order by ultimo desc)) \
         from p where ultimo <= 100 group by chave, u order by max(feito_em) desc, chave limit 300",
    )
    .bind(paciente)
    .bind(outra.usuarios)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l })))
}

#[derive(Deserialize)]
pub struct Retirar {
    versao: i32,
    motivo: String,
}

pub async fn retira(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(r): Corpo<Retirar>,
) -> Resposta<Json<Exame>> {
    let motivo = motivo(&r.motivo)?;
    marca(&app, &s, id, r.versao, Some(motivo)).await
}

#[derive(Deserialize)]
pub struct Voltar {
    versao: i32,
}

pub async fn volta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Voltar>,
) -> Resposta<Json<Exame>> {
    marca(&app, &s, id, v.versao, None).await
}

async fn marca(
    app: &App,
    s: &Sessao,
    id: Uuid,
    versao: i32,
    motivo: Option<String>,
) -> Resposta<Json<Exame>> {
    s.exige(Permissao::EditarProntuario)?;
    let mut tx = app.tx(s).await?;
    let outra = areas::de_outra(&mut tx, s).await?.usuarios;
    let mudou = sqlx::query(
        "update exames set retirado_em = case when $3::text is not null then now() end, retirado_por = case when $3 is not null then $4 end, \
           retirado_motivo = $3, versao = versao + 1 where id = $1 and versao = $2 and (retirado_em is null) = ($3 is not null) \
           and (registrado_por = any($5)) is not true",
    )
    .bind(id)
    .bind(versao)
    .bind(&motivo)
    .bind(s.usuario)
    .bind(&outra)
    .execute(&mut *tx)
    .await?;
    let x = pega(&mut tx, id, &outra).await?.ok_or(Erro::NaoEncontrado)?;
    if mudou.rows_affected() == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let (acao, detalhe) = match motivo {
        Some(m) => ("retirou_exame", json!({ "exame": id, "motivo": m })),
        None => ("trouxe_exame", json!({ "exame": id })),
    };
    let avisa = Some(("exame", x.versao));
    registra(&mut tx, s, Mudanca { acao, alvo: "paciente", id: x.paciente_id, detalhe, avisa }).await?;
    tx.commit().await?;
    Ok(Json(x))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn numero_do_laudo() {
        let n = |v: Value| numero(Some(&v)).ok().flatten();
        assert_eq!(n(json!(5.6)).as_deref(), Some("5.6"));
        assert_eq!(n(json!(" 1,05 ")).as_deref(), Some("1.05"));
        assert_eq!(n(json!(-2)).as_deref(), Some("-2"));
        assert_eq!(n(json!("")), None);
        for ruim in
            [json!("NaN"), json!("1e5"), json!("< 5"), json!("1.2.3"), json!([1]), json!("999999999999")]
        {
            assert!(numero(Some(&ruim)).is_err(), "{ruim}");
        }
    }
}
