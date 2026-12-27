//! Vacinas de gente e de animal. A data da próxima é a pessoa quem escreve: a Silvea não tem calendário próprio.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::{Date, Duration};
use uuid::Uuid;

use crate::comum::{
    Pagina, Versao, anota, cursor_de_dia, dia, em_pagina, hoje, le_cursor_de_dia, leu, nome, texto, veio,
    veio_dia, velha,
};

pub const MODULO: &str = "vacinas";

macro_rules! dose {
    () => {
        "jsonb_build_object('id', v.id, 'paciente_id', v.paciente_id, 'vacina', v.vacina, 'dose', v.dose, 'aplicada_em', v.aplicada_em, \
             'lote', v.lote, 'fabricante', v.fabricante, 'validade', v.validade, 'local', v.local, 'fora', v.fora, \
             'por', (select u.nome from usuarios u where u.clinica_id = v.clinica_id and u.id = v.registrada_por), \
             'proxima_em', v.proxima_em, 'pode_apagar', (select (v.criada_em at time zone c.fuso)::date = (now() at time zone c.fuso)::date \
                 from clinicas c where c.id = v.clinica_id), 'versao', v.versao)"
    };
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(p): Busca<Pagina>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let ate = le_cursor_de_dia(p.cursor.as_deref(), (Date::MAX, Uuid::max()))?;
    let mut tx = app.tx(&s).await?;
    leu(&mut tx, &s, paciente).await?;
    let itens: Vec<(Value, Date, Uuid)> = sqlx::query_as(concat!(
        "select ",
        dose!(),
        ", v.aplicada_em, v.id from vacinas v where v.paciente_id = $1 and (v.aplicada_em, v.id) < ($2, $3) \
         order by v.aplicada_em desc, v.id desc limit 31"
    ))
    .bind(paciente)
    .bind(ate.0)
    .bind(ate.1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens = itens.into_iter().map(|(v, d, id)| (v, (d, id))).collect();
    Ok(Json(em_pagina(itens, |(d, id)| cursor_de_dia(*d, *id))))
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    vacina: String,
    dose: Option<String>,
    #[serde(with = "dia")]
    aplicada_em: Date,
    lote: Option<String>,
    fabricante: Option<String>,
    #[serde(default, with = "dia::option")]
    validade: Option<Date>,
    local: Option<String>,
    #[serde(default)]
    fora: bool,
    #[serde(default, with = "dia::option")]
    proxima_em: Option<Date>,
    /// A pessoa viu que a mesma vacina já está neste dia e disse que é outra dose.
    #[serde(default)]
    outra: bool,
}

/// O que vai para o banco, conferido.
#[derive(sqlx::FromRow)]
struct Certa {
    vacina: String,
    dose: Option<String>,
    aplicada_em: Date,
    lote: Option<String>,
    fabricante: Option<String>,
    validade: Option<Date>,
    local: Option<String>,
    fora: bool,
    proxima_em: Option<Date>,
}

fn br(d: Date) -> String {
    ::papel::escrita::em_data(d)
}

impl Certa {
    fn confere(self, hoje: Date) -> Resposta<Self> {
        let c = Self {
            vacina: nome(&self.vacina, 120, "O nome da vacina")?,
            dose: texto(self.dose, 40, "A dose")?,
            lote: texto(self.lote, 40, "O lote")?,
            fabricante: texto(self.fabricante, 80, "O fabricante")?,
            local: texto(self.local, 80, "O local")?,
            ..self
        };
        if c.aplicada_em > hoje {
            return Err(Erro::invalido("data_futura", "A dose ainda não foi aplicada. Confira a data."));
        }
        if c.aplicada_em.year() < 1900 || [c.validade, c.proxima_em].iter().flatten().any(|d| d.year() > 2200)
        {
            return Err(Erro::invalido("data_invalida", "Confira as datas."));
        }
        // A que foi tomada em outro lugar entra como está na carteira: quem aplicou não foi esta clínica.
        if let Some(v) = c.validade.filter(|v| !c.fora && *v < c.aplicada_em) {
            return Err(Erro::invalido("lote_vencido", format!("Este lote venceu em {}. Use outro.", br(v))));
        }
        if c.proxima_em.is_some_and(|p| p <= c.aplicada_em) {
            return Err(Erro::invalido("proxima_antes", "A próxima dose precisa ser depois desta."));
        }
        Ok(c)
    }
}

/// A dose não vem antes de quem toma. Prende a ficha, para duas janelas não anotarem a mesma dose juntas.
async fn cabe_na_vida(tx: &mut Tx, paciente: Uuid, aplicada_em: Date) -> Resposta<()> {
    let nascimento: Option<Date> =
        sqlx::query_scalar("select nascimento from pacientes where id = $1 for no key update")
            .bind(paciente)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    match nascimento.filter(|n| aplicada_em < *n) {
        Some(n) => Err(Erro::invalido(
            "antes_do_nascimento",
            format!("Esta data é de antes do nascimento, em {}. Confira as duas.", br(n)),
        )),
        None => Ok(()),
    }
}

/// A mesma vacina no mesmo dia costuma ser a mesma dose anotada em duas telas. Pergunta, e quem sabe responde.
async fn ja_tem(tx: &mut Tx, paciente: Uuid, id: Uuid, c: &Certa) -> Resposta<()> {
    let quem: Option<String> = sqlx::query_scalar(
        "select u.nome from vacinas v join usuarios u on u.clinica_id = v.clinica_id and u.id = v.registrada_por \
         where v.paciente_id = $1 and v.aplicada_em = $2 and sem_acento(v.vacina) = sem_acento($3) \
           and not exists (select from vacinas m where m.id = $4) \
           and not exists (select from obitos o where o.paciente_id = v.paciente_id) limit 1",
    )
    .bind(paciente)
    .bind(c.aplicada_em)
    .bind(&c.vacina)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    match quem {
        Some(q) => Err(Erro::conflito(
            "ja_anotada",
            format!("{} já está na carteira em {}, anotada por {q}.", c.vacina, br(c.aplicada_em)),
        )),
        None => Ok(()),
    }
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(e): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige_cuidado()?;
    app.exige_modulo(&s, MODULO).await?;
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let c = Certa {
        vacina: e.vacina,
        dose: e.dose,
        aplicada_em: e.aplicada_em,
        lote: e.lote,
        fabricante: e.fabricante,
        validade: e.validade,
        local: e.local,
        fora: e.fora,
        proxima_em: e.proxima_em,
    }
    .confere(hoje(&mut tx, &s).await?)?;
    cabe_na_vida(&mut tx, paciente, c.aplicada_em).await?;
    if !e.outra {
        ja_tem(&mut tx, paciente, id, &c).await?;
    }
    let nova: Option<Value> = sqlx::query_scalar(concat!(
        "with v as (insert into vacinas (clinica_id, id, paciente_id, vacina, dose, aplicada_em, lote, fabricante, validade, local, fora, \
                 proxima_em, registrada_por) \
             select $1, $2, p.id, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13 from pacientes p where p.id = $3 \
             on conflict (clinica_id, id) do nothing returning *) select ",
        dose!(),
        " from v"
    ))
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(&c.vacina)
    .bind(&c.dose)
    .bind(c.aplicada_em)
    .bind(&c.lote)
    .bind(&c.fabricante)
    .bind(c.validade)
    .bind(&c.local)
    .bind(c.fora)
    .bind(c.proxima_em)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(v) = nova else {
        // Ou o paciente não existe, ou é o mesmo envio repetido.
        let v = uma(&mut tx, id, Some(paciente)).await?;
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(v)));
    };
    anota(&mut tx, &s, "registrou_vacina", paciente, "vacina", id, 1).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

async fn uma(tx: &mut Tx, id: Uuid, paciente: Option<Uuid>) -> Resposta<Value> {
    sqlx::query_scalar(concat!(
        "select ",
        dose!(),
        " from vacinas v where v.id = $1 and ($2::uuid is null or v.paciente_id = $2)"
    ))
    .bind(id)
    .bind(paciente)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    vacina: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    dose: Option<Option<String>>,
    #[serde(default, with = "dia::option")]
    aplicada_em: Option<Date>,
    #[serde(default, deserialize_with = "veio")]
    lote: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    fabricante: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio_dia")]
    validade: Option<Option<Date>>,
    #[serde(default, deserialize_with = "veio")]
    local: Option<Option<String>>,
    fora: Option<bool>,
    #[serde(default, deserialize_with = "veio_dia")]
    proxima_em: Option<Option<Date>>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<Value>> {
    s.exige_cuidado()?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let dono: Uuid = sqlx::query_scalar("select paciente_id from vacinas where id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    if let Some(d) = e.aplicada_em {
        cabe_na_vida(&mut tx, dono, d).await?;
    }
    let a: Certa = sqlx::query_as(
        "select vacina, dose, aplicada_em, lote, fabricante, validade, local, fora, proxima_em from vacinas where id = $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let c = Certa {
        vacina: e.vacina.unwrap_or(a.vacina),
        dose: e.dose.unwrap_or(a.dose),
        aplicada_em: e.aplicada_em.unwrap_or(a.aplicada_em),
        lote: e.lote.unwrap_or(a.lote),
        fabricante: e.fabricante.unwrap_or(a.fabricante),
        validade: e.validade.unwrap_or(a.validade),
        local: e.local.unwrap_or(a.local),
        fora: e.fora.unwrap_or(a.fora),
        proxima_em: e.proxima_em.unwrap_or(a.proxima_em),
    }
    .confere(hoje(&mut tx, &s).await?)?;
    let (v, paciente, versao): (Value, Uuid, i32) = velha(
        sqlx::query_as(concat!(
            "with v as (update vacinas set vacina = $3, dose = $4, aplicada_em = $5, lote = $6, fabricante = $7, validade = $8, local = $9, \
                 fora = $10, proxima_em = $11, versao = versao + 1 where id = $1 and versao = $2 returning *) select ",
            dose!(),
            ", v.paciente_id, v.versao from v"
        ))
        .bind(id)
        .bind(e.versao)
        .bind(&c.vacina)
        .bind(&c.dose)
        .bind(c.aplicada_em)
        .bind(&c.lote)
        .bind(&c.fabricante)
        .bind(c.validade)
        .bind(&c.local)
        .bind(c.fora)
        .bind(c.proxima_em)
        .fetch_optional(&mut *tx)
        .await?,
    )?;
    anota(&mut tx, &s, "mudou_vacina", paciente, "vacina", id, versao).await?;
    tx.commit().await?;
    Ok(Json(v))
}

pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Versao>,
) -> Resposta<StatusCode> {
    s.exige_cuidado()?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    // Vale o dia em que foi anotada, e não o da dose: é a data errada que mais se tira.
    let foi: Option<Uuid> = sqlx::query_scalar(
        "delete from vacinas where id = $1 and versao = $2 \
             and (criada_em at time zone $3)::date = (now() at time zone $3)::date returning paciente_id",
    )
    .bind(id)
    .bind(e.versao)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(paciente) = foi else {
        let v = uma(&mut tx, id, None).await?;
        return Err(if v["versao"] == json!(e.versao) {
            Erro::conflito(
                "passou_o_dia",
                "Só dá para tirar no dia em que foi anotada. Agora isto faz parte do prontuário.",
            )
        } else {
            Erro::VersaoAntiga
        });
    };
    anota(&mut tx, &s, "apagou_vacina", paciente, "vacina", id, e.versao).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Janela {
    #[serde(default, with = "dia::option")]
    de: Option<Date>,
    #[serde(default, with = "dia::option")]
    ate: Option<Date>,
    cursor: Option<String>,
}

#[derive(sqlx::FromRow)]
struct Falta {
    id: Uuid,
    paciente_id: Uuid,
    nome: String,
    telefone: Option<String>,
    /// Só o animal tem: é com ele que se fala.
    tutor_id: Option<Uuid>,
    tutor: Option<String>,
    vacina: String,
    dose: Option<String>,
    proxima_em: Date,
}

/// Quem tem dose para tomar até o dia, com o recado pronto. Com `de`, os atrasados de antes dele ficam fora. Sai da
/// lista quem já tomou outra dose da mesma vacina depois, quem morreu e o cadastro que foi juntado em outro.
/// De gente, a vacina e a dose são prontuário: quem só chama recebe a pessoa, o telefone e o dia.
pub async fn vencendo(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Janela>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFichaPaciente)?;
    app.exige_modulo(&s, MODULO).await?;
    // O `date` do Postgres começa depois do `Date::MIN` daqui.
    let cedo = q.de.unwrap_or(Date::MIN).max(time::macros::date!(1900 - 01 - 01));
    // A página seguinte anda pelo cursor, e nunca volta para antes do primeiro dia pedido.
    let de = le_cursor_de_dia(q.cursor.as_deref(), (cedo, Uuid::nil()))?.max((cedo, Uuid::nil()));
    let mut tx = app.tx(&s).await?;
    let hoje = hoje(&mut tx, &s).await?;
    let ate = q.ate.unwrap_or(hoje + Duration::days(30));
    let itens: Vec<Falta> = sqlx::query_as(
        "select v.id, v.paciente_id, coalesce(p.nome_social, p.nome) as nome, coalesce(t.telefone, p.telefone) as telefone, \
             t.id as tutor_id, t.nome as tutor, v.vacina, v.dose, v.proxima_em \
         from vacinas v join pacientes p on p.clinica_id = v.clinica_id and p.id = v.paciente_id \
         left join animais a on a.clinica_id = v.clinica_id and a.paciente_id = v.paciente_id \
         left join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id \
         where v.proxima_em is not null and v.proxima_em <= $1 and (v.proxima_em, v.id) > ($2, $3) and p.junto_de is null \
             and not exists (select from pacientes_ficha f where f.clinica_id = p.clinica_id and f.paciente_id = p.id \
                 and (f.falecido_em is not null or not f.ativo)) \
             and not exists (select from vacinas d where d.clinica_id = v.clinica_id and d.paciente_id = v.paciente_id \
                 and d.aplicada_em > v.aplicada_em and sem_acento(d.vacina) = sem_acento(v.vacina)) \
         order by v.proxima_em, v.id limit 31",
    )
    .bind(ate)
    .bind(de.0)
    .bind(de.1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let clinico = s.permissoes.tem(Permissao::VerProntuario);
    let itens = itens
        .into_iter()
        .map(|f| {
            let qual = (clinico || f.tutor_id.is_some()).then_some(&f.vacina);
            let tutor = f.tutor_id.map(|id| json!({ "id": id, "nome": f.tutor, "telefone": f.telefone }));
            let v = json!({ "id": f.id, "tutor": tutor, "paciente": { "id": f.paciente_id, "nome": f.nome }, "telefone": f.telefone,
                "vacina": qual, "dose": qual.and(f.dose.as_ref()), "proxima_em": f.proxima_em.to_string(), "atrasada": f.proxima_em < hoje,
                "mensagem": recado(&f, qual, &s, hoje) });
            (v, (f.proxima_em, f.id))
        })
        .collect();
    Ok(Json(em_pagina(itens, |(d, id)| cursor_de_dia(*d, *id))))
}

/// Fala do nome de quem toma, sem dizer "você". Do animal, o recado chama o tutor pelo primeiro nome.
fn recado(f: &Falta, qual: Option<&String>, s: &Sessao, hoje: Date) -> String {
    let quando = if f.proxima_em < hoje { "estava marcada para" } else { "é em" };
    let ola = f
        .tutor
        .as_deref()
        .and_then(|t| t.split_whitespace().next())
        .map(|t| format!(", {t}"))
        .unwrap_or_default();
    let o_que = qual.map_or_else(|| "visita".into(), |v| format!("dose de {v}"));
    format!(
        "Olá{ola}. A próxima {o_que} de {} {quando} {}. Quer marcar um horário? {}",
        f.nome,
        br(f.proxima_em),
        s.clinica.nome
    )
}
