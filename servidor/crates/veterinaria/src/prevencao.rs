//! Vermífugo, pulga, carrapato e coleira. A data da próxima é a pessoa quem escreve: a Silvea não tem calendário próprio.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro,
    Permissao::{VerFichaPaciente, VerProntuario},
    Resposta, Sessao, auditoria,
    banco::Tx,
    bicho::{self, Antes, Medido},
    erro::{Busca, Caminho, Corpo},
    eventos, novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::{Date, Duration, macros::date};
use uuid::Uuid;

use crate::tipos::{Dia, cuida, entra, hoje, leu, talvez};

const MODULO: &str = "veterinaria";
const PAGINA: usize = 30;
const TIPOS: [(&str, &str); 4] =
    [("vermifugo", "vermífugo"), ("pulgas", "antipulgas"), ("carrapato", "carrapaticida"), ("outro", "")];

macro_rules! dada {
    () => {
        "jsonb_build_object('id', v.id, 'paciente_id', v.paciente_id, 'tipo', v.tipo, 'produto', v.produto, 'dado_em', v.dado_em, \
             'peso_kg', v.peso_kg::float8, 'proxima_em', v.proxima_em, 'em_casa', v.em_casa, \
             'por', (select u.nome from usuarios u where u.clinica_id = v.clinica_id and u.id = v.por), \
             'pode_apagar', (v.criada_em at time zone $1)::date = (now() at time zone $1)::date, 'versao', v.versao)"
    };
}

/// O dia e o id do último que apareceu.
fn le_cursor(c: Option<&str>, comeco: (Date, Uuid)) -> Resposta<(Date, Uuid)> {
    let Some(c) = c.filter(|c| !c.is_empty()) else { return Ok(comeco) };
    c.split_once('_')
        .and_then(|(d, id)| Some((Date::from_julian_day(d.parse().ok()?).ok()?, id.parse().ok()?)))
        .filter(|(d, _)| *d >= date!(1900 - 01 - 01))
        .ok_or_else(|| Erro::invalido("pedido_invalido", "O endereço veio incompleto."))
}

/// Corta a linha a mais, que só diz se tem outra página.
fn em_pagina(mut l: Vec<(Value, Date, Uuid)>) -> Json<Value> {
    let mais = l.len() > PAGINA;
    l.truncate(PAGINA);
    let cursor = l.last().filter(|_| mais).map(|(_, d, id)| format!("{}_{}", d.to_julian_day(), id.simple()));
    Json(json!({ "itens": l.into_iter().map(|(v, ..)| v).collect::<Vec<_>>(), "cursor": cursor }))
}

#[derive(Deserialize)]
pub struct Pagina {
    cursor: Option<String>,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(p): Busca<Pagina>,
) -> Resposta<Json<Value>> {
    let ate = le_cursor(p.cursor.as_deref(), (date!(9999 - 12 - 31), Uuid::max()))?;
    let mut tx = entra(&app, &s, VerProntuario, MODULO).await?;
    leu(&mut tx, &s, paciente).await?;
    let itens = sqlx::query_as(concat!(
        "select ",
        dada!(),
        ", v.dado_em, v.id from prevencoes v where v.paciente_id = $2 and (v.dado_em, v.id) < ($3, $4) \
         order by v.dado_em desc, v.id desc limit 31"
    ))
    .bind(&s.clinica.fuso)
    .bind(paciente)
    .bind(ate.0)
    .bind(ate.1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(em_pagina(itens))
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    tipo: String,
    produto: String,
    dado_em: Dia,
    peso_kg: Option<f64>,
    proxima_em: Option<Dia>,
    #[serde(default)]
    em_casa: bool,
    /// A pessoa viu que o mesmo produto já está neste dia e disse que foi dado de novo.
    #[serde(default)]
    outra: bool,
    /// A pessoa olhou de novo o peso que a Silvea estranhou.
    #[serde(default)]
    conferido: bool,
}

impl Nova {
    fn confere(&self, hoje: Date) -> Resposta<()> {
        if !TIPOS.iter().any(|t| t.0 == self.tipo) {
            return Err(Erro::invalido("tipo_invalido", "Escolha vermífugo, pulgas, carrapato ou outro."));
        }
        if self.dado_em.0 > hoje {
            return Err(Erro::invalido("data_futura", "Isto ainda não foi dado. Confira a data."));
        }
        if self.dado_em.0.year() < 1900 || self.proxima_em.is_some_and(|d| d.0.year() > 2200) {
            return Err(Erro::invalido("data_invalida", "Confira as datas."));
        }
        if self.proxima_em.is_some_and(|p| p <= self.dado_em) {
            return Err(Erro::invalido("proxima_antes", "A próxima precisa ser depois desta."));
        }
        if self.peso_kg.is_some_and(|p| !(0.01..=5000.0).contains(&p)) {
            return Err(Erro::invalido("peso_invalido", "Confira o peso, em quilos."));
        }
        Ok(())
    }
}

/// O peso da ficha, com o dia, para comparar com o que está sendo escrito.
async fn ultimo_peso(tx: &mut Tx, paciente: Uuid) -> Resposta<Option<Antes>> {
    let l: Option<(Option<f64>, Option<Date>, bool)> = sqlx::query_as(
        "select (w.p ->> 'kg')::float8, ((w.p ->> 'em')::timestamptz at time zone c.fuso)::date, \
             coalesce(p.nascimento > (now() - interval '18 months')::date, false) \
         from pacientes p join clinicas c on c.id = p.clinica_id, lateral (select peso_do_animal(p.id) as p) w where p.id = $1",
    )
    .bind(paciente)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(l.and_then(|(kg, em, cresce)| Some(Antes { kg: kg?, em: em?, cresce })))
}

/// Nada se dá antes de nascer, e o mesmo produto no mesmo dia costuma ser a mesma dose anotada em duas telas: pergunta,
/// e quem sabe responde. Prende a ficha, para as duas não entrarem juntas.
async fn cabe(tx: &mut Tx, paciente: Uuid, id: Uuid, n: &Nova, produto: &str) -> Resposta<()> {
    let nascimento: Option<Dia> =
        sqlx::query_scalar("select nascimento from pacientes where id = $1 for no key update")
            .bind(paciente)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    if let Some(d) = nascimento.filter(|d| n.dado_em < *d) {
        return Err(Erro::invalido(
            "antes_do_nascimento",
            format!(
                "Esta data é de antes do nascimento, em {}. Confira as duas.",
                ::papel::escrita::em_data(d.0)
            ),
        ));
    }
    // O mesmo envio de novo já passou por aqui.
    let repetiu: bool = sqlx::query_scalar("select exists (select from prevencoes where id = $1)")
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
    if repetiu {
        return Ok(());
    }
    if n.peso_kg.is_some() {
        let especie: Option<String> =
            sqlx::query_scalar("select especie from animais where paciente_id = $1")
                .bind(paciente)
                .fetch_optional(&mut **tx)
                .await?;
        let m = Medido { peso: n.peso_kg, ..Medido::default() };
        bicho::confere(especie.as_deref(), &m, ultimo_peso(tx, paciente).await?, n.conferido)?;
    }
    if n.outra {
        return Ok(());
    }
    let quem: Option<String> = sqlx::query_scalar(
        "select u.nome from prevencoes v join usuarios u on u.clinica_id = v.clinica_id and u.id = v.por \
         where v.paciente_id = $1 and v.dado_em = $2 and v.tipo = $3 and sem_acento(v.produto) = sem_acento($4) \
           and not exists (select from obitos o where o.paciente_id = v.paciente_id) limit 1",
    )
    .bind(paciente)
    .bind(n.dado_em)
    .bind(&n.tipo)
    .bind(produto)
    .fetch_optional(&mut **tx)
    .await?;
    match quem {
        Some(q) => Err(Erro::conflito(
            "ja_anotada",
            format!(
                "{produto} já está na carteira em {}, anotado por {q}.",
                ::papel::escrita::em_data(n.dado_em.0)
            ),
        )),
        None => Ok(()),
    }
}

async fn uma(tx: &mut Tx, s: &Sessao, id: Uuid, paciente: Option<Uuid>) -> Resposta<Value> {
    sqlx::query_scalar(concat!(
        "select ",
        dada!(),
        " from prevencoes v where v.id = $2 and ($3::uuid is null or v.paciente_id = $3)"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .bind(paciente)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, cuida(&s), MODULO).await?;
    n.confere(hoje(&mut tx, &s).await?)?;
    let produto = talvez(Some(&n.produto), "o nome do produto", 2, 120)?
        .ok_or_else(|| Erro::invalido("texto_invalido", "Escreva o nome do produto."))?;
    let id = n.id.unwrap_or_else(novo_id);
    cabe(&mut tx, paciente, id, &n, &produto).await?;
    // `segue_cadastro` leva para a ficha certa quem escreveu na que já foi juntada.
    let dono: Option<Uuid> = sqlx::query_scalar(
        "insert into prevencoes (clinica_id, id, paciente_id, tipo, produto, dado_em, peso_kg, proxima_em, em_casa, por) \
         select $1, $2, p.id, $4, $5, $6, round($7::numeric, 2), $8, $9, $10 from pacientes p where p.id = $3 \
         on conflict (clinica_id, id) do nothing returning paciente_id",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(&n.tipo)
    .bind(produto)
    .bind(n.dado_em)
    .bind(n.peso_kg)
    .bind(n.proxima_em)
    .bind(n.em_casa)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(dono) = dono else {
        // Ou o paciente não existe, ou é o mesmo envio repetido.
        let v = uma(&mut tx, &s, id, Some(paciente)).await?;
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(v)));
    };
    anota(&mut tx, &s, "registrou_prevencao", dono, id, 1).await?;
    let v = uma(&mut tx, &s, id, None).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

/// Só o id no detalhe: o histórico a gerência lê sem abrir prontuário.
async fn anota(
    tx: &mut Tx,
    s: &Sessao,
    acao: &'static str,
    paciente: Uuid,
    id: Uuid,
    versao: i32,
) -> Resposta<()> {
    auditoria::registra(tx, s, acao, "paciente", Some(paciente), Some(json!({ "id": id }))).await?;
    eventos::publica(tx, s.clinica.id, "prevencao", paciente, versao).await
}

#[derive(Deserialize)]
pub struct Versao {
    versao: i32,
}

pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Versao>,
) -> Resposta<StatusCode> {
    let mut tx = entra(&app, &s, cuida(&s), MODULO).await?;
    let (paciente, versao, no_dia): (Uuid, i32, bool) = sqlx::query_as(
        "select paciente_id, versao, (criada_em at time zone $2)::date = (now() at time zone $2)::date \
         from prevencoes where id = $1 for update",
    )
    .bind(id)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    if !no_dia {
        return Err(Erro::conflito(
            "passou_o_dia",
            "Só dá para apagar no dia em que foi anotado. Agora isto faz parte do prontuário.",
        ));
    }
    sqlx::query("delete from prevencoes where id = $1").bind(id).execute(&mut *tx).await?;
    anota(&mut tx, &s, "apagou_prevencao", paciente, id, versao + 1).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Ate {
    ate: Option<Dia>,
    cursor: Option<String>,
}

#[derive(sqlx::FromRow)]
struct Falta {
    id: Uuid,
    paciente_id: Uuid,
    nome: String,
    telefone: Option<String>,
    tutor_id: Option<Uuid>,
    tutor: Option<String>,
    tipo: String,
    produto: String,
    proxima_em: Dia,
}

/// Quem tem prevenção para renovar até o dia, com o recado pronto. Sai da lista quem já recebeu outra do mesmo tipo
/// depois, quem morreu, quem está inativo e a ficha que foi juntada em outra.
pub async fn vencendo(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Ate>) -> Resposta<Json<Value>> {
    let de = le_cursor(q.cursor.as_deref(), (date!(1900 - 01 - 01), Uuid::nil()))?;
    let mut tx = entra(&app, &s, VerFichaPaciente, MODULO).await?;
    let hoje = hoje(&mut tx, &s).await?;
    let ate = q.ate.map_or(hoje + Duration::days(30), |d| d.0);
    let itens: Vec<Falta> = sqlx::query_as(
        "select v.id, v.paciente_id, coalesce(p.nome_social, p.nome) as nome, coalesce(t.telefone, p.telefone) as telefone, \
             t.id as tutor_id, t.nome as tutor, v.tipo, v.produto, v.proxima_em \
         from prevencoes v join pacientes p on p.clinica_id = v.clinica_id and p.id = v.paciente_id \
         left join animais a on a.clinica_id = v.clinica_id and a.paciente_id = v.paciente_id \
         left join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id \
         where v.proxima_em is not null and v.proxima_em <= $1 and (v.proxima_em, v.id) > ($2, $3) and p.junto_de is null \
             and not exists (select from pacientes_ficha f where f.clinica_id = p.clinica_id and f.paciente_id = p.id \
                 and (f.falecido_em is not null or not f.ativo)) \
             and not exists (select from prevencoes d where d.clinica_id = v.clinica_id and d.paciente_id = v.paciente_id \
                 and d.tipo = v.tipo and (d.dado_em, d.id) > (v.dado_em, v.id) \
                 and (v.tipo <> 'outro' or sem_acento(d.produto) = sem_acento(v.produto))) \
         order by v.proxima_em, v.id limit 31",
    )
    .bind(ate)
    .bind(de.0)
    .bind(de.1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens = itens
        .into_iter()
        .map(|f| {
            let tutor = f.tutor_id.map(|id| json!({ "id": id, "nome": f.tutor, "telefone": f.telefone }));
            let v = json!({ "id": f.id, "paciente": { "id": f.paciente_id, "nome": f.nome }, "tutor": tutor, "telefone": f.telefone,
                "tipo": f.tipo, "produto": f.produto, "proxima_em": f.proxima_em, "atrasada": f.proxima_em.0 < hoje,
                "mensagem": recado(&f, &s.clinica.nome, hoje) });
            (v, f.proxima_em.0, f.id)
        })
        .collect();
    Ok(em_pagina(itens))
}

/// Chama o tutor pelo primeiro nome e fala do animal pelo nome dele.
fn recado(f: &Falta, clinica: &str, hoje: Date) -> String {
    let ola = f
        .tutor
        .as_deref()
        .and_then(|t| t.split_whitespace().next())
        .map(|t| format!(", {t}"))
        .unwrap_or_default();
    let tipo = TIPOS.iter().find(|t| t.0 == f.tipo).map_or("", |t| t.1);
    let o_que = if tipo.is_empty() { f.produto.clone() } else { format!("{tipo} ({})", f.produto) };
    let quando = if f.proxima_em.0 < hoje { "estava para" } else { "é em" };
    format!(
        "Olá{ola}. A próxima vez de {o_que} de {} {quando} {}. Quer marcar um horário? {clinica}",
        f.nome,
        papel::escrita::em_data(f.proxima_em.0),
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn recado_fala_com_o_tutor() {
        let mut f = Falta {
            id: Uuid::nil(),
            paciente_id: Uuid::nil(),
            nome: "Thor".into(),
            telefone: None,
            tutor_id: None,
            tutor: Some("Helena Tavares".into()),
            tipo: "pulgas".into(),
            produto: "Coleira Exemplo".into(),
            proxima_em: Dia(date!(2026 - 12 - 28)),
        };
        assert_eq!(
            recado(&f, "Quintal", date!(2026 - 12 - 21)),
            "Olá, Helena. A próxima vez de antipulgas (Coleira Exemplo) de Thor é em 28/12/2026. Quer marcar um horário? Quintal"
        );
        (f.tutor, f.tipo) = (None, "outro".into());
        let r = recado(&f, "Quintal", date!(2026 - 12 - 30));
        assert!(r.starts_with("Olá. A próxima vez de Coleira Exemplo de Thor estava para"), "{r}");
    }

    #[test]
    fn cursor_estranho_e_recusado() {
        let c = (date!(2026 - 12 - 21), Uuid::nil());
        assert_eq!(le_cursor(None, c).unwrap(), c);
        assert_eq!(
            le_cursor(Some(&format!("{}_{}", c.0.to_julian_day(), c.1.simple())), (Date::MAX, c.1)).unwrap(),
            c
        );
        for t in ["x", "_", "1_00000000000000000000000000000007", "9999999999_x"] {
            assert!(le_cursor(Some(t), c).is_err(), "{t}");
        }
    }
}
