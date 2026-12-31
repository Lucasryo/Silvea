//! O que cada clínica alcança. Quatro respostas, da mais forte para a mais fraca: a profissão da clínica, parado em todas, a exceção dada à
//! clínica, e o plano junto da liberação aos poucos. A conta mora em `nucleo::modulos`; aqui só se lê e se muda.

use std::collections::HashMap;

use axum::{Json, extract::State};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos::publica,
    modulos::{self, Ajuste, Ajustes, Alcance, Excecao, Fora, MODULOS, Modulo, Padrao, acha},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{Date, OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::{historia, medido},
    quem::{AtendeOuOpera, Opera, Quem},
};

/// O dia em Brasília, que é o do contrato. O Brasil não tem mais horário de verão.
pub fn hoje() -> Date {
    OffsetDateTime::now_utc().to_offset(UtcOffset::from_hms(-3, 0, 0).unwrap_or(UtcOffset::UTC)).date()
}

fn quando(t: OffsetDateTime) -> Option<String> {
    t.format(&Rfc3339).ok()
}

#[derive(FromRow, Clone)]
struct Dada {
    clinica_id: Uuid,
    modulo: String,
    estado: String,
    ate: Option<Date>,
    versao: i32,
}

impl Dada {
    fn vale(&self) -> bool {
        self.estado != "plano" && self.ate.is_none_or(|a| a >= hoje())
    }
}

/// Tudo o que decide o alcance, lido uma vez para muitas clínicas.
pub struct Regua {
    planos: HashMap<String, Vec<String>>,
    alcances: Vec<Alcance>,
    dadas: HashMap<Uuid, Vec<Dada>>,
    /// De que profissão é cada clínica. Decide antes do plano.
    areas: HashMap<Uuid, Vec<String>>,
    /// O que o plano não leva mais e ficou com quem já estava nele.
    ficaram: HashMap<Uuid, Vec<String>>,
}

/// `estoque desligado` vira ajuste. Quem usa dentro da clínica não chega à plataforma, nem precisa.
fn proprios(mudou: &[String]) -> Ajustes {
    mudou
        .iter()
        .filter_map(|x| x.split_once(' '))
        .map(|(m, e)| {
            let a = Ajuste {
                modulo: m.into(),
                estado: e.into(),
                cargos: vec![],
                usuarios: vec![],
                porcentagem: 100,
                versao: 1,
                fora: None,
            };
            (m.to_owned(), a)
        })
        .collect()
}

impl Regua {
    /// `so` limita as exceções às clínicas da página.
    pub async fn le(tx: &mut Tx, so: Option<&[Uuid]>) -> Resposta<Self> {
        let planos: Vec<(String, Vec<String>)> =
            sqlx::query_as("select id, fora from planos").fetch_all(&mut **tx).await?;
        let alcances = sqlx::query_as("select modulo, alcance, porcentagem, motivo, versao from recursos")
            .fetch_all(&mut **tx)
            .await?;
        let l: Vec<Dada> = sqlx::query_as(
            "select clinica_id, modulo, estado, ate, versao from recursos_clinica \
             where $1::uuid[] is null or clinica_id = any($1)",
        )
        .bind(so)
        .fetch_all(&mut **tx)
        .await?;
        let mut dadas = HashMap::<_, Vec<_>>::new();
        for d in l {
            dadas.entry(d.clinica_id).or_default().push(d);
        }
        let areas: Vec<(Uuid, Vec<String>)> = sqlx::query_as(
            "select clinica_id, areas from clinica_areas where $1::uuid[] is null or clinica_id = any($1)",
        )
        .bind(so)
        .fetch_all(&mut **tx)
        .await?;
        let ficaram: Vec<(Uuid, Vec<String>)> = sqlx::query_as(
            "select clinica_id, leva_de_antes from contratos \
             where leva_de_antes <> '{}' and ($1::uuid[] is null or clinica_id = any($1))",
        )
        .bind(so)
        .fetch_all(&mut **tx)
        .await?;
        Ok(Self {
            planos: planos.into_iter().collect(),
            alcances,
            dadas,
            areas: areas.into_iter().collect(),
            ficaram: ficaram.into_iter().collect(),
        })
    }

    /// O que o plano não leva, para esta clínica.
    fn do_plano(&self, clinica: Uuid, plano: &str) -> Vec<String> {
        let fica = self.ficaram.get(&clinica);
        let fora = self.planos.get(plano).into_iter().flatten();
        fora.filter(|m| fica.is_none_or(|l| !l.contains(m))).cloned().collect()
    }
    fn areas(&self, clinica: Uuid) -> &[String] {
        self.areas.get(&clinica).map_or(&[], Vec::as_slice)
    }
    fn dada(&self, clinica: Uuid, modulo: &str) -> Option<&Dada> {
        self.dadas.get(&clinica)?.iter().find(|d| d.modulo == modulo)
    }

    pub fn ajustes(&self, clinica: Uuid, plano: &str, mudou: &[String]) -> Ajustes {
        let excecoes: Vec<Excecao> = self
            .dadas
            .get(&clinica)
            .into_iter()
            .flatten()
            .filter(|d| d.vale())
            .map(|d| Excecao { modulo: d.modulo.clone(), estado: d.estado.clone() })
            .collect();
        modulos::junta(
            proprios(mudou),
            clinica,
            self.areas(clinica),
            &self.do_plano(clinica, plano),
            &self.alcances,
            &excecoes,
        )
    }

    pub fn funcionam(&self, clinica: Uuid, plano: &str, mudou: &[String]) -> Vec<&'static str> {
        let a = self.ajustes(clinica, plano, mudou);
        MODULOS.iter().filter(|m| modulos::funciona(&a, m)).map(|m| m.id).collect()
    }

    /// O que está emprestado, com o dia em que acaba.
    pub fn experimenta(&self, clinica: Uuid) -> Vec<Value> {
        let l = self.dadas.get(&clinica).into_iter().flatten();
        l.filter(|d| d.vale() && d.estado == "ligado")
            .filter(|d| acha(&d.modulo).is_some_and(|m| m.serve(self.areas(clinica))))
            .filter_map(|d| Some(json!({ "modulo": d.modulo, "ate": d.ate?.to_string() })))
            .collect()
    }

    fn alcance(&self, modulo: &str) -> Value {
        let a = self.alcances.iter().find(|a| a.modulo == modulo);
        json!({
            "alcance": a.map_or("todas", |a| &a.alcance), "porcentagem": a.map_or(100, |a| a.porcentagem),
            "motivo": a.and_then(|a| a.motivo.as_deref()), "versao": a.map_or(0, |a| a.versao),
        })
    }

    /// Como um módulo está numa clínica, e por quê.
    fn um(&self, c: &Uma, a: &Ajustes, m: &Modulo) -> Value {
        let d = self.dada(c.id, m.id);
        let vale = d.filter(|d| d.vale());
        json!({
            "usa": modulos::funciona(a, m), "fora": a.get(m.id).and_then(|a| a.fora),
            "no_plano": !self.do_plano(c.id, &c.plano_id).iter().any(|x| x == m.id),
            // O que a gerência de lá escolheu, se escolheu.
            "propria": c.mudou.iter().filter_map(|x| x.split_once(' ')).find(|(id, _)| *id == m.id).map(|x| x.1),
            "excecao": vale.map_or("plano", |d| &d.estado), "ate": vale.and_then(|d| d.ate).map(|d| d.to_string()),
            "versao": d.map_or(0, |d| d.versao), "lugar": modulos::lugar(c.id, m.id),
            "pediu": c.pediu(m.id),
        })
    }
}

#[derive(FromRow)]
struct Uma {
    id: Uuid,
    nome: String,
    plano_id: String,
    plano: String,
    situacao: String,
    #[sqlx(skip)]
    mudou: Vec<String>,
    #[sqlx(skip)]
    pedidos: Vec<Pedido>,
}

#[derive(FromRow)]
struct Pedido {
    clinica_id: Uuid,
    modulo: String,
    quem: String,
    em: OffsetDateTime,
}

impl Uma {
    fn pediu(&self, modulo: &str) -> Option<Value> {
        self.pedidos
            .iter()
            .find(|p| p.modulo == modulo)
            .map(|p| json!({ "quem": p.quem, "em": quando(p.em) }))
    }
}

/// As clínicas com contrato vivo e o que cada uma ligou, desligou e pediu.
async fn casas(tx: &mut Tx, so: Option<Uuid>) -> Resposta<Vec<Uma>> {
    let mut l: Vec<Uma> = sqlx::query_as(
        "select c.id, c.nome, k.plano_id, p.nome as plano, k.situacao from clinicas c \
         join contratos k on k.clinica_id = c.id join planos p on p.id = k.plano_id \
         where k.situacao <> 'encerrada' and ($1::uuid is null or c.id = $1) order by c.nome, c.id",
    )
    .bind(so)
    .fetch_all(&mut **tx)
    .await?;
    let mudou: Vec<(Uuid, String)> = sqlx::query_as(
        "select clinica_id, modulo || ' ' || estado from modulos_das_clinicas() \
         where $1::uuid is null or clinica_id = $1",
    )
    .bind(so)
    .fetch_all(&mut **tx)
    .await?;
    let pedidos: Vec<Pedido> = sqlx::query_as(
        "select clinica_id, modulo, quem, em from recursos_pedidos \
         where respondido_em is null and ($1::uuid is null or clinica_id = $1) order by em",
    )
    .bind(so)
    .fetch_all(&mut **tx)
    .await?;
    let onde: HashMap<Uuid, usize> = l.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
    for (c, m) in mudou {
        if let Some(i) = onde.get(&c) {
            l[*i].mudou.push(m);
        }
    }
    for p in pedidos {
        if let Some(i) = onde.get(&p.clinica_id) {
            l[*i].pedidos.push(p);
        }
    }
    Ok(l)
}

/// De cada clínica, quantos recursos estão ligados e quantos ela alcança. A base do sistema, que todas têm, não conta.
pub async fn usados(tx: &mut Tx) -> Resposta<HashMap<Uuid, (i64, i64)>> {
    let l = casas(tx, None).await?;
    let r = Regua::le(tx, None).await?;
    Ok(l.iter()
        .map(|c| {
            let a = r.ajustes(c.id, &c.plano_id, &c.mudou);
            let escolhas = || de_todos().filter(|m| m.padrao != Padrao::Fixo);
            let usa = escolhas().filter(|m| modulos::funciona(&a, m)).count();
            let pode = escolhas().filter(|m| a.get(m.id).and_then(|a| a.fora).is_none()).count();
            (c.id, (i64::try_from(usa).unwrap_or(0), i64::try_from(pode).unwrap_or(0)))
        })
        .collect())
}

fn de_todos() -> impl Iterator<Item = &'static Modulo> {
    MODULOS.iter().filter(|m| m.padrao != Padrao::EmBreve)
}

fn cola(mut a: Value, b: Value) -> Value {
    if let (Value::Object(a), Value::Object(b)) = (&mut a, b) {
        a.extend(b);
    }
    a
}

/// Todos os recursos. `mapa` tem uma letra por clínica, na ordem de `clinicas`: `u` usa, `p` pode e não usa, `f` fora,
/// `x` quando o recurso é de outra profissão e não se oferece a ela.
pub async fn lista(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let l = casas(&mut tx, None).await?;
    let r = Regua::le(&mut tx, None).await?;
    tx.commit().await?;
    let ajustes: Vec<Ajustes> = l.iter().map(|c| r.ajustes(c.id, &c.plano_id, &c.mudou)).collect();
    let itens: Vec<Value> = de_todos()
        .map(|m| {
            let mapa: String = ajustes
                .iter()
                .map(|a| match (modulos::funciona(a, m), a.get(m.id).and_then(|a| a.fora)) {
                    (true, _) => 'u',
                    (_, None) => 'p',
                    (_, Some(Fora::Area)) => 'x',
                    _ => 'f',
                })
                .collect();
            let experimentam = l
                .iter()
                .filter(|c| m.serve(r.areas(c.id)))
                .filter(|c| {
                    r.dada(c.id, m.id).is_some_and(|d| d.vale() && d.estado == "ligado" && d.ate.is_some())
                })
                .count();
            let resto = json!({
                "mapa": mapa, "pediram": l.iter().filter(|c| c.pediu(m.id).is_some()).count(),
                "experimentam": experimentam,
            });
            cola(cola(json!(m), r.alcance(m.id)), resto)
        })
        .collect();
    let clinicas: Vec<Value> = l.iter().map(|c| json!({ "id": c.id, "nome": c.nome })).collect();
    Ok(Json(json!({ "itens": itens, "clinicas": clinicas })))
}

/// Falhas por pedido nas clínicas que usam o recurso, no dia antes da última mudança e desde ela.
async fn saude(tx: &mut Tx, modulo: &str, usam: &[Uuid]) -> Resposta<Option<Value>> {
    let l: Option<(OffsetDateTime, i64, i64, i64, i64)> = sqlx::query_as(
        "select r.mudou_em, \
           coalesce(sum(u.pedidos) filter (where u.hora < date_trunc('hour', r.mudou_em)), 0)::bigint, \
           coalesce(sum(u.falhas) filter (where u.hora < date_trunc('hour', r.mudou_em)), 0)::bigint, \
           coalesce(sum(u.pedidos) filter (where u.hora >= date_trunc('hour', r.mudou_em)), 0)::bigint, \
           coalesce(sum(u.falhas) filter (where u.hora >= date_trunc('hour', r.mudou_em)), 0)::bigint \
         from recursos r left join plataforma_uso_horas u on u.clinica_id = any($2) \
           and u.hora >= date_trunc('hour', r.mudou_em) - interval '24 hours' \
         where r.modulo = $1 group by r.mudou_em",
    )
    .bind(modulo)
    .bind(usam)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(l.map(|(t, ap, af, dp, df)| {
        json!({ "desde": quando(t), "antes": { "pedidos": ap, "falhas": af }, "depois": { "pedidos": dp, "falhas": df } })
    }))
}

async fn detalhe(tx: &mut Tx, m: &'static Modulo) -> Resposta<Value> {
    let l = casas(tx, None).await?;
    let r = Regua::le(tx, None).await?;
    let mut usam = vec![];
    let clinicas: Vec<Value> = l
        .iter()
        .filter(|c| m.serve(r.areas(c.id)))
        .map(|c| {
            let a = r.ajustes(c.id, &c.plano_id, &c.mudou);
            if modulos::funciona(&a, m) {
                usam.push(c.id);
            }
            let quem = json!({ "id": c.id, "nome": c.nome, "plano": c.plano, "situacao": c.situacao });
            cola(quem, r.um(c, &a, m))
        })
        .collect();
    let saude = saude(tx, m.id, &usam).await?;
    Ok(cola(cola(json!(m), r.alcance(m.id)), json!({ "clinicas": clinicas, "saude": saude })))
}

fn mexivel(id: &str) -> Resposta<&'static Modulo> {
    let m = acha(id).ok_or(Erro::NaoEncontrado)?;
    match m.padrao {
        Padrao::EmBreve => Err(Erro::conflito("em_breve", "Este recurso ainda não está pronto.")),
        Padrao::Fixo => Err(Erro::conflito(
            "fixo",
            "Este recurso é a base do sistema e fica ligado em todas as clínicas.",
        )),
        _ => Ok(m),
    }
}

pub async fn um(State(casa): State<Casa>, _q: Quem, Caminho(id): Caminho<String>) -> Resposta<Json<Value>> {
    let m = acha(&id).filter(|m| m.padrao != Padrao::EmBreve).ok_or(Erro::NaoEncontrado)?;
    let mut tx = casa.tx().await?;
    let d = detalhe(&mut tx, m).await?;
    tx.commit().await?;
    Ok(Json(d))
}

#[derive(Deserialize)]
pub struct MudaAlcance {
    versao: i32,
    alcance: String,
    porcentagem: Option<i16>,
    motivo: Option<String>,
}

/// Em todas, em parte delas ou em nenhuma. Vale na hora, em todas as telas abertas.
pub async fn alcanca(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Caminho(id): Caminho<String>,
    Corpo(c): Corpo<MudaAlcance>,
) -> Resposta<Json<Value>> {
    let m = mexivel(&id)?;
    let porcentagem = match c.alcance.as_str() {
        "todas" => 100,
        "nenhuma" => 0,
        "parte" => c
            .porcentagem
            .filter(|p| (1..=99).contains(p))
            .ok_or_else(|| Erro::invalido("porcentagem_invalida", "Escolha de 1 a 99 por cento."))?,
        _ => return Err(Erro::invalido("alcance_invalido", "Escolha todas, parte ou nenhuma.")),
    };
    let motivo = c.motivo.as_deref().map(|t| medido(t, 3, 200, "Motivo")).transpose()?;
    if c.alcance == "nenhuma" && motivo.is_none() {
        return Err(Erro::invalido("falta_motivo", "Escreva por que parou. A gerência das clínicas lê."));
    }
    let motivo = motivo.filter(|_| c.alcance == "nenhuma");
    let mut tx = casa.tx().await?;
    let antes: Option<Alcance> = sqlx::query_as(
        "select modulo, alcance, porcentagem, motivo, versao from recursos where modulo = $1 for update",
    )
    .bind(m.id)
    .fetch_optional(&mut *tx)
    .await?;
    if antes.as_ref().map_or(0, |a| a.versao) != c.versao {
        return Err(Erro::VersaoAntiga);
    }
    let fez = sqlx::query(
        "insert into recursos as r (modulo, alcance, porcentagem, motivo) values ($1, $2, $3, $4) \
         on conflict (modulo) do update set alcance = $2, porcentagem = $3, motivo = $4, mudou_em = now(), \
           versao = r.versao + 1 where r.versao = $5",
    )
    .bind(m.id)
    .bind(&c.alcance)
    .bind(porcentagem)
    .bind(&motivo)
    .bind(c.versao)
    .execute(&mut *tx)
    .await?;
    if fez.rows_affected() == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let de = antes.map_or_else(|| ("todas".to_owned(), 100), |a| (a.alcance, a.porcentagem));
    let detalhe_ = json!({ "modulo": m.id, "nome": m.nome, "motivo": motivo,
        "de": { "alcance": de.0, "porcentagem": de.1 }, "para": { "alcance": c.alcance, "porcentagem": porcentagem } });
    historia(&mut tx, &q, "mudou_recurso", None, detalhe_).await?;
    publica(&mut tx, Uuid::nil(), "modulos", Uuid::nil(), c.versao + 1).await?;
    let d = detalhe(&mut tx, m).await?;
    tx.commit().await?;
    casa.app.esquece_modulos_de_todas();
    Ok(Json(d))
}

async fn da_clinica(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    let l = casas(tx, Some(id)).await?;
    let c = l.first().ok_or(Erro::NaoEncontrado)?;
    let r = Regua::le(tx, Some(&[id])).await?;
    let a = r.ajustes(c.id, &c.plano_id, &c.mudou);
    let itens: Vec<Value> = de_todos()
        .filter(|m| m.serve(r.areas(id)))
        .map(|m| cola(cola(json!(m), r.alcance(m.id)), r.um(c, &a, m)))
        .collect();
    Ok(json!({ "itens": itens }))
}

pub async fn da_casa(
    State(casa): State<Casa>,
    _q: Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let v = da_clinica(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct MudaDada {
    versao: i32,
    /// `ligado` dá, `fora` tira, `plano` volta a valer o contrato.
    estado: String,
    ate: Option<String>,
}

pub fn dia(t: &str) -> Resposta<Date> {
    let errado = || Erro::invalido("dia_invalido", "Este dia não existe.");
    let f = time::macros::format_description!("[year]-[month]-[day]");
    Date::parse(t, f).map_err(|_| errado())
}

/// Dá, empresta ou tira um recurso de uma clínica só. Dar leva junto aquilo de que ele depende.
pub async fn da(
    State(casa): State<Casa>,
    AtendeOuOpera(q): AtendeOuOpera,
    Caminho((id, modulo)): Caminho<(Uuid, String)>,
    Corpo(c): Corpo<MudaDada>,
) -> Resposta<Json<Value>> {
    let m = mexivel(&modulo)?;
    if !["ligado", "fora", "plano"].contains(&c.estado.as_str()) {
        return Err(Erro::invalido("estado_invalido", "Escolha dar, tirar ou deixar com o plano."));
    }
    let ate = c.ate.as_deref().filter(|_| c.estado == "ligado").map(dia).transpose()?;
    if ate.is_some_and(|a| a < hoje()) {
        return Err(Erro::invalido("dia_passado", "Escolha um dia de hoje em diante."));
    }
    let mut tx = casa.tx().await?;
    let l = casas(&mut tx, Some(id)).await?;
    let clinica = l.first().ok_or(Erro::NaoEncontrado)?;
    let r = Regua::le(&mut tx, Some(&[id])).await?;
    if r.dada(id, m.id).map_or(0, |d| d.versao) != c.versao {
        return Err(Erro::VersaoAntiga);
    }
    if !m.serve(r.areas(id)) {
        return Err(Erro::conflito(
            "de_outra_area",
            format!("{} é de outra profissão. Mude o tipo da clínica antes.", m.nome),
        ));
    }
    let a = r.ajustes(id, &clinica.plano_id, &clinica.mudou);
    let mut juntos = vec![m];
    if c.estado == "ligado" {
        let mut baixo = m.depende.and_then(acha);
        while let Some(d) = baixo {
            if !modulos::funciona(&a, d) {
                juntos.push(d);
            }
            baixo = d.depende.and_then(acha);
        }
        for x in &juntos {
            if r.alcances.iter().any(|a| a.modulo == x.id && a.alcance == "nenhuma") {
                return Err(Erro::conflito(
                    "parado",
                    format!("{} está parado em todas as clínicas. Libere antes.", x.nome),
                ));
            }
        }
    }
    for x in &juntos {
        sqlx::query(
            "insert into recursos_clinica as r (clinica_id, modulo, estado, ate) values ($1, $2, $3, $4) \
             on conflict (clinica_id, modulo) do update set estado = $3, ate = $4, mudou_em = now(), \
               versao = r.versao + 1",
        )
        .bind(id)
        .bind(x.id)
        .bind(&c.estado)
        .bind(ate)
        .execute(&mut *tx)
        .await?;
    }
    let ids: Vec<&str> = juntos.iter().map(|x| x.id).collect();
    // Dar ou tirar responde o pedido da gerência.
    sqlx::query(
        "update recursos_pedidos set respondido_em = now() \
         where clinica_id = $1 and modulo = any($2) and respondido_em is null",
    )
    .bind(id)
    .bind(&ids)
    .execute(&mut *tx)
    .await?;
    let antes = r.dada(id, m.id).filter(|d| d.vale());
    let detalhe = json!({ "modulo": m.id, "nome": m.nome, "juntos": juntos[1..].iter().map(|x| x.nome).collect::<Vec<_>>(),
        "de": antes.map_or("plano", |d| &d.estado), "para": c.estado, "ate": ate.map(|d| d.to_string()) });
    historia(&mut tx, &q, "mudou_recurso_da_clinica", id, detalhe).await?;
    publica(&mut tx, id, "modulos", id, c.versao + 1).await?;
    let v = da_clinica(&mut tx, id).await?;
    tx.commit().await?;
    casa.app.esquece_modulos(id).await;
    Ok(Json(v))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn excecao_vencida_volta_ao_plano() {
        let c = Uuid::now_v7();
        let da = |estado: &str, ate| Dada {
            clinica_id: c,
            modulo: "estoque".into(),
            estado: estado.into(),
            ate,
            versao: 1,
        };
        let r = |d| Regua {
            planos: HashMap::from([("a".to_owned(), vec!["estoque".to_owned()])]),
            alcances: vec![],
            dadas: HashMap::from([(c, vec![d])]),
            areas: HashMap::new(),
            ficaram: HashMap::new(),
        };
        let usa = |d| r(d).funcionam(c, "a", &[]).contains(&"estoque");
        assert!(usa(da("ligado", None)) && usa(da("ligado", Some(hoje()))));
        assert!(!usa(da("ligado", hoje().previous_day())) && !usa(da("plano", None)));
        // Saiu do plano, e quem já estava ficou com ele.
        let mut ficou = r(da("plano", None));
        ficou.ficaram.insert(c, vec!["estoque".into()]);
        assert!(ficou.funcionam(c, "a", &[]).contains(&"estoque"));
        assert_eq!(r(da("ligado", Some(hoje()))).experimenta(c).len(), 1);
        assert!(r(da("ligado", None)).experimenta(c).is_empty(), "dado de vez não é empréstimo");
    }

    #[test]
    fn modulo_ligado_e_o_padrao_mais_o_que_mudou() {
        let r = Regua {
            planos: HashMap::new(),
            alcances: vec![],
            dadas: HashMap::new(),
            areas: HashMap::new(),
            ficaram: HashMap::new(),
        };
        let l = r.funcionam(
            Uuid::nil(),
            "x",
            &["estoque desligado".into(), "infusao ligado".into(), "agenda desligado".into()],
        );
        assert!(!l.contains(&"estoque") && l.contains(&"infusao") && l.contains(&"recados"));
        assert!(l.contains(&"agenda"), "a base não desliga");
        assert!(!l.contains(&"parecer"), "em breve não conta");
    }
}
