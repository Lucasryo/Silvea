//! As frases que a clínica escreve. A lista do que dá para dizer mora em `frases`.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    modulos, novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::{
    dia,
    frases::{
        self, ACOES, EXCETO, FIXAS, Fixa, QUANDO, Quando, Regra, acao_de, exceto_de, frase, vencida_por,
    },
    tipos::{Hora, Mudanca, registra, texto, traduz, veio},
};

const MAXIMO: usize = 60;

#[derive(FromRow)]
pub struct Linha {
    id: Uuid,
    quando: String,
    limite: Option<i32>,
    acao: String,
    exceto: Option<String>,
    profissional_id: Option<Uuid>,
    profissional: Option<String>,
    ligada: bool,
    versao: i32,
    historico: Jsonb<Vec<Versao>>,
}

#[derive(Serialize, Deserialize)]
struct Versao {
    versao: i32,
    quem: String,
    quando: Hora,
    dados: Value,
}

impl Linha {
    fn regra(&self) -> Regra {
        Regra {
            id: self.id,
            quando: self.quando.clone(),
            limite: self.limite,
            acao: self.acao.clone(),
            exceto: self.exceto.clone(),
            profissional: self.profissional_id,
            ligada: self.ligada,
        }
    }
}

#[derive(Serialize)]
pub struct Item {
    id: Uuid,
    frase: String,
    quando: String,
    limite: Option<i32>,
    acao: String,
    exceto: Option<String>,
    profissional_id: Option<Uuid>,
    ligada: bool,
    fixa: bool,
    /// O sistema já cumpre. Falso é regra escrita que ainda espera a tela que a cumpre.
    cumpre: bool,
    /// Outra regra, acima, manda o contrário. Vale a de cima.
    vencida_por: Option<Uuid>,
    historico: Vec<Versao>,
    versao: i32,
}

async fn todas(tx: &mut Tx) -> Resposta<Vec<Item>> {
    let l: Vec<Linha> = sqlx::query_as(
        "select r.id, r.quando, r.limite, r.acao, r.exceto, r.profissional_id, p.curto as profissional, r.ligada, \
                r.versao, coalesce(h.itens, '[]') as historico \
         from regras r left join profissionais p on p.clinica_id = r.clinica_id and p.id = r.profissional_id \
         left join lateral (select jsonb_agg(jsonb_build_object('versao', v.versao, 'quem', u.nome, \
                     'quando', v.quando, 'dados', v.dados) order by v.versao desc) as itens \
                   from (select * from regra_versoes where regra_id = r.id order by versao desc limit 20) v \
                   join usuarios u on u.clinica_id = v.clinica_id and u.id = v.usuario_id) h on true \
         order by r.ordem, r.id limit 100",
    )
    .fetch_all(&mut **tx)
    .await?;
    let regras: Vec<Regra> = l.iter().map(Linha::regra).collect();
    Ok(l.into_iter()
        .enumerate()
        .map(|(i, l)| Item {
            frase: frase(&regras[i], l.profissional.as_deref()),
            cumpre: frases::quando(&l.quando).is_some_and(|q| q.cumpre),
            vencida_por: vencida_por(&regras, i),
            id: l.id,
            quando: l.quando,
            limite: l.limite,
            acao: l.acao,
            exceto: l.exceto,
            profissional_id: l.profissional_id,
            ligada: l.ligada,
            fixa: false,
            historico: l.historico.0,
            versao: l.versao,
        })
        .collect())
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let mut tx = app.tx(&s).await?;
    let itens = todas(&mut tx).await?;
    let areas = nucleo::areas::da_casa(&mut tx).await?;
    tx.commit().await?;
    let receita = nucleo::areas::alguma(&areas, modulos::RECEITA);
    let da_casa = |f: &&Fixa| f.modulo.and_then(modulos::acha).is_none_or(|m| m.serve(&areas));
    let quando: Vec<Value> = QUANDO
        .iter()
        .filter(|q| q.area != "receita" || receita)
        .map(|q| json!({ "id": q.id, "area": q.area, "faixa": q.faixa, "texto": q.exemplo(), "cumpre": q.cumpre }))
        .collect();
    Ok(Json(json!({
        "itens": itens, "fixas": FIXAS.iter().filter(da_casa).collect::<Vec<_>>(),
        // Do que a frase pode ser feita. A tela monta os botões com isto.
        "pecas": { "quando": quando, "acoes": ACOES, "exceto": EXCETO },
    })))
}

/// Confere se a frase faz sentido inteira: limite dentro da faixa, ação e exceção da mesma área.
fn confere(quando: &str, limite: Option<i32>, acao: &str, exceto: Option<&str>) -> Resposta<&'static Quando> {
    let q = frases::quando(quando)
        .ok_or_else(|| Erro::invalido("regra_desconhecida", "Escolha o que acontece."))?;
    let a = acao_de(acao).filter(|a| a.areas.contains(&q.area));
    if a.is_none() {
        return Err(Erro::invalido("acao_nao_serve", "Escolha o que o sistema faz neste caso."));
    }
    if exceto.is_some_and(|e| exceto_de(e).is_none_or(|e| !e.areas.contains(&q.area))) {
        return Err(Erro::invalido("excecao_nao_serve", "Esta exceção não serve para este caso."));
    }
    let cabe = match (q.faixa, limite) {
        (Some(f), Some(n)) => (f.min..=f.max).contains(&n),
        (None, Some(_)) => false,
        (_, None) => true,
    };
    if !cabe {
        let recado = q.faixa.map_or_else(
            || "Este caso não tem limite.".into(),
            |f| format!("{}: use de {} a {}.", f.nome, f.min, f.max),
        );
        return Err(Erro::invalido("fora_do_limite", recado));
    }
    Ok(q)
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    quando: String,
    limite: Option<i32>,
    acao: String,
    exceto: Option<String>,
    profissional_id: Option<Uuid>,
    nota: Option<String>,
}

fn dados(r: &Regra, nota: Option<&str>) -> Value {
    json!({ "quando": r.quando, "limite": r.limite, "acao": r.acao, "exceto": r.exceto,
        "profissional_id": r.profissional, "ligada": r.ligada, "nota": nota })
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Item>)> {
    s.exige(Permissao::ConfigurarModulos)?;
    let q = confere(&n.quando, n.limite, &n.acao, n.exceto.as_deref())?;
    let nota = texto(n.nota, 200, "Nota")?;
    let r = Regra {
        id: n.id.unwrap_or_else(novo_id),
        limite: n.limite.or(q.faixa.map(|f| f.inicial)),
        quando: n.quando,
        acao: n.acao,
        exceto: n.exceto,
        profissional: n.profissional_id,
        ligada: true,
    };
    let mut tx = app.tx(&s).await?;
    sqlx::query(
        "with r as (insert into regras (clinica_id, id, ordem, quando, limite, acao, exceto, profissional_id, criada_por) \
                    select $1, $2, coalesce((select max(ordem) from regras), 0) + 1, $3, $4, $5, $6, $7, $8 \
                    where (select count(*) from regras) < $10 \
                    on conflict (clinica_id, id) do nothing returning id), \
              v as (insert into regra_versoes (clinica_id, regra_id, versao, dados, usuario_id) \
                    select $1, id, 1, $9, $8 from r) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
         select $1, id_em_ordem(), $8, 'criou', 'regra', id, $9 from r",
    )
    .bind(s.clinica.id)
    .bind(r.id)
    .bind(&r.quando)
    .bind(r.limite)
    .bind(&r.acao)
    .bind(&r.exceto)
    .bind(r.profissional)
    .bind(s.usuario)
    .bind(dados(&r, nota.as_deref()))
    .bind(MAXIMO as i64)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    let item = todas(&mut tx).await?.into_iter().find(|i| i.id == r.id).ok_or_else(|| {
        Erro::conflito(
            "regras_demais",
            format!("Use até {MAXIMO} regras. Desligue ou mude uma que já existe."),
        )
    })?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(item)))
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    quando: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    limite: Option<Option<i32>>,
    acao: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    exceto: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    profissional_id: Option<Option<Uuid>>,
    ligada: Option<bool>,
    nota: Option<String>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<String>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Item>> {
    s.exige(Permissao::ConfigurarModulos)?;
    if FIXAS.iter().any(|f| f.id == id) {
        return Err(Erro::conflito("fixa", "Esta regra protege o paciente. Ela não muda nem desliga."));
    }
    let id: Uuid = id.parse().map_err(|_| Erro::NaoEncontrado)?;
    let nota = texto(m.nota.clone(), 200, "Nota")?;
    let mut tx = app.tx(&s).await?;
    let antes = todas(&mut tx).await?.into_iter().find(|i| i.id == id).ok_or(Erro::NaoEncontrado)?;
    if antes.versao != m.versao {
        return Err(Erro::VersaoAntiga);
    }
    let trocou = m.quando.as_ref().is_some_and(|q| *q != antes.quando);
    let mut r = Regra {
        id,
        quando: m.quando.unwrap_or(antes.quando),
        // Trocou o assunto, o limite antigo não quer dizer mais nada.
        limite: m.limite.unwrap_or(if trocou { None } else { antes.limite }),
        acao: m.acao.unwrap_or(antes.acao),
        exceto: m.exceto.unwrap_or(antes.exceto),
        profissional: m.profissional_id.unwrap_or(antes.profissional_id),
        ligada: m.ligada.unwrap_or(antes.ligada),
    };
    let q = confere(&r.quando, r.limite, &r.acao, r.exceto.as_deref())?;
    r.limite = r.limite.or(q.faixa.map(|f| f.inicial));
    let n = sqlx::query(
        "with r as (update regras set quando = $4, limite = $5, acao = $6, exceto = $7, profissional_id = $8, \
                      ligada = $9, versao = versao + 1 where id = $2 and versao = $3 returning id, versao), \
              v as (insert into regra_versoes (clinica_id, regra_id, versao, dados, usuario_id) \
                    select $1, id, versao, $11, $10 from r) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
         select $1, id_em_ordem(), $10, 'mudou', 'regra', id, $11 from r",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(m.versao)
    .bind(&r.quando)
    .bind(r.limite)
    .bind(&r.acao)
    .bind(&r.exceto)
    .bind(r.profissional)
    .bind(r.ligada)
    .bind(s.usuario)
    .bind(dados(&r, nota.as_deref()))
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if n == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let item = todas(&mut tx).await?.into_iter().find(|i| i.id == id).ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(Json(item))
}

#[derive(Deserialize)]
pub struct Ordem {
    ids: Vec<Uuid>,
}

pub async fn ordem(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(o): Corpo<Ordem>,
) -> Resposta<Json<Vec<Item>>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let mut tx = app.tx(&s).await?;
    // A lista precisa ser a mesma que está no banco: se alguém criou uma regra agora, a pessoa olha de novo.
    let n = sqlx::query(
        "with v as (select array_agg(id order by id) = (select array_agg(x order by x) from unnest($1::uuid[]) x) as bate \
                    from regras) \
         update regras r set ordem = o.n from unnest($1::uuid[]) with ordinality o(id, n), v \
         where v.bate and r.id = o.id",
    )
    .bind(&o.ids)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let m = Mudanca {
        acao: "mudou_a_ordem",
        alvo: "regra",
        id: s.clinica.id,
        versao: 0,
        detalhe: json!({ "ids": o.ids }),
        avisa: None,
    };
    registra(&mut tx, &s, m).await?;
    let itens = todas(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(itens))
}

#[derive(Deserialize)]
pub struct Testar {
    quando: String,
    limite: Option<i32>,
    acao: String,
    exceto: Option<String>,
    profissional_id: Option<Uuid>,
    /// Caso inventado na tela. Sem ele, vale o dia de hoje.
    caso: Option<Inventado>,
}

#[derive(Deserialize)]
struct Inventado {
    /// Na unidade do limite. Para o que é sim ou não, 1 ou 0.
    valor: i32,
    #[serde(default)]
    excecao: bool,
}

#[derive(Serialize)]
struct Resultado {
    caso: String,
    acontece: bool,
    porque: String,
}

fn julga(q: &Quando, t: &Testar, limite: i32, valor: i32, excecao: bool) -> (bool, String) {
    let acao = acao_de(&t.acao).map_or("", |a| a.fez);
    if !q.vale(limite, valor) {
        return (false, "Não chega ao limite. A regra só olha.".into());
    }
    if excecao && let Some(e) = t.exceto.as_deref().and_then(exceto_de) {
        return (false, format!("{} A exceção vale, e nada acontece.", e.sim));
    }
    (true, acao.into())
}

/// Mostra o que a regra faria. Não grava, não avisa ninguém e não muda nada.
pub async fn testa(State(app): State<App>, Quem(s): Quem, Corpo(t): Corpo<Testar>) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let q = confere(&t.quando, t.limite, &t.acao, t.exceto.as_deref())?;
    let limite = t.limite.or(q.faixa.map(|f| f.inicial)).unwrap_or(0);
    let r = Regra {
        id: Uuid::nil(),
        quando: t.quando.clone(),
        limite: Some(limite),
        acao: t.acao.clone(),
        exceto: t.exceto.clone(),
        profissional: t.profissional_id,
        ligada: true,
    };
    let mut casos = vec![];
    let mut nome = None;
    let de_hoje = t.caso.is_none() && s.permissoes.tem(Permissao::VerAgenda);
    if let Some(c) = &t.caso {
        let (acontece, porque) = julga(q, &t, limite, c.valor, c.excecao);
        casos.push(Resultado { caso: "Caso simulado".into(), acontece, porque });
    }
    if de_hoje || t.profissional_id.is_some() {
        (nome, casos) = no_dia(&app, &s, &t, q, limite, casos, de_hoje).await?;
    }
    Ok(Json(json!({
        "frase": frase(&r, nome.as_deref()), "cumpre": q.cumpre, "de_hoje": de_hoje, "casos": casos, "fez_algo": false,
    })))
}

async fn no_dia(
    app: &App,
    s: &Sessao,
    t: &Testar,
    q: &Quando,
    limite: i32,
    mut casos: Vec<Resultado>,
    de_hoje: bool,
) -> Resposta<(Option<String>, Vec<Resultado>)> {
    let mut tx = app.tx(s).await?;
    let (agora, nome): (Hora, Option<String>) =
        sqlx::query_as("select now(), (select curto from profissionais where id = $1)")
            .bind(t.profissional_id)
            .fetch_one(&mut *tx)
            .await?;
    if t.profissional_id.is_some() && nome.is_none() {
        return Err(Erro::NaoEncontrado);
    }
    let dia = if de_hoje { dia::le(&mut tx, &s.clinica.fuso, t.profissional_id).await? } else { vec![] };
    tx.commit().await?;
    for c in &dia {
        if let Some(valor) = c.mede(&t.quando, agora) {
            let (acontece, porque) = julga(q, t, limite, valor, c.caso().escapa(t.exceto.as_deref()));
            casos.push(Resultado { caso: c.paciente.clone(), acontece, porque });
        }
    }
    casos.sort_by_key(|c| !c.acontece);
    casos.truncate(20);
    Ok((nome, casos))
}
