//! O grupo: a academia, o box, a turma. Serve para ver todos de uma vez e começar um plano para cada um a partir do
//! mesmo modelo. Cada plano nasce rascunho e segue sozinho: pôr para valer é um por um, com quem assina olhando.

use std::collections::{BTreeSet, HashMap};

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos, novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::{
    avisos::{Aviso, avisos},
    despensa::Despensa,
    nutrientes::arredonda,
    planos::{Meta, Refeicao, acha, caloria, citados, nomeia, traduz},
    tipos::{Dia, Hora, talvez, telefone, texto, veio},
};

/// Quantas pessoas cabem num grupo.
const CABEM: usize = 200;
/// Quantos planos começam de uma vez.
const DE_UMA_VEZ: usize = 60;

async fn entra(app: &App, s: &Sessao, p: Permissao) -> Resposta<Tx> {
    s.exige(p)?;
    app.exige_modulo(s, "grupos").await?;
    app.tx(s).await
}

#[derive(Serialize, sqlx::FromRow)]
struct Grupo {
    id: Uuid,
    nome: String,
    onde: Option<String>,
    contato: Option<String>,
    telefone: Option<String>,
    situacao: String,
    versao: i32,
    pessoas: i64,
}

macro_rules! grupo {
    ($resto:literal) => {
        concat!(
            "select g.id, g.nome, g.onde, g.contato, g.telefone, g.situacao, g.versao, \
                 (select count(*) from grupo_pessoas p where p.clinica_id = g.clinica_id and p.grupo_id = g.id) as pessoas \
             from grupos g where g.clinica_id = $1 ",
            $resto
        )
    };
}

#[derive(Deserialize)]
pub struct Quais {
    situacao: Option<String>,
}

fn situacao_certa(t: &str) -> Resposta<&str> {
    if matches!(t, "ativo" | "encerrado") {
        Ok(t)
    } else {
        Err(Erro::invalido("situacao_invalida", "O grupo fica ativo ou encerrado."))
    }
}

/// Os ativos primeiro, em ordem de nome.
pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Quais>) -> Resposta<Json<Value>> {
    let qual = q.situacao.as_deref().map(situacao_certa).transpose()?;
    let mut tx = entra(&app, &s, Permissao::VerFichaPaciente).await?;
    let l: Vec<Grupo> = sqlx::query_as(grupo!(
        "and ($2::text is null or g.situacao = $2) order by g.situacao, sem_acento(g.nome), g.id limit 200"
    ))
    .bind(s.clinica.id)
    .bind(qual)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l })))
}

#[derive(sqlx::FromRow)]
struct Pessoa {
    id: Uuid,
    nome: String,
    nascimento: Option<Dia>,
    entrou_em: Hora,
    avaliacao: Option<Jsonb<Value>>,
    plano: Option<Jsonb<Value>>,
    rascunho: Option<Jsonb<Value>>,
}

/// O grupo com as pessoas. Peso e plano são prontuário: só vêm para quem lê prontuário, e aí fica anotado em cada
/// pessoa. Para os outros as chaves nem aparecem.
async fn mostra(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Json<Value>> {
    let g: Grupo = sqlx::query_as(grupo!("and g.id = $2"))
        .bind(s.clinica.id)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let clinico = s.permissoes.tem(Permissao::VerProntuario);
    let outra = nucleo::areas::de_outra(tx, s).await?.usuarios;
    let l: Vec<Pessoa> = sqlx::query_as(
        "select p.id, coalesce(p.nome_social, p.nome) as nome, p.nascimento, g.entrou_em, a.v as avaliacao, v.v as plano, r.v as rascunho, \
             case when $3 then anota_leitura($4, p.id) end as leu \
         from grupo_pessoas g join pacientes p on p.clinica_id = g.clinica_id and p.id = g.paciente_id \
         left join lateral (select jsonb_build_object('quando', a.quando, 'peso', a.valores -> 'peso') as v from avaliacoes a \
             where $3 and a.clinica_id = g.clinica_id and a.paciente_id = p.id and a.ficha = 'antropometria' and (a.feita_por = any($5)) is not true \
                 and not exists (select from atendimentos t where t.clinica_id = a.clinica_id and t.id = a.atendimento_id and t.enganado_em is not null) \
             order by a.quando desc, a.id desc limit 1) a on true \
         left join lateral (select jsonb_build_object('id', x.id, 'situacao', x.situacao, 'kcal', x.kcal) as v from planos_alimentares x \
             where $3 and x.clinica_id = g.clinica_id and x.paciente_id = p.id and x.situacao in ('valendo', 'rascunho') \
             order by x.situacao = 'valendo' desc, x.id desc limit 1) v on true \
         left join lateral (select jsonb_build_object('id', x.id, 'kcal', x.kcal) as v from planos_alimentares x \
             where $3 and x.clinica_id = g.clinica_id and x.paciente_id = p.id and x.situacao = 'rascunho' \
             order by x.id desc limit 1) r on true \
         where g.clinica_id = $1 and g.grupo_id = $2 order by sem_acento(coalesce(p.nome_social, p.nome)), p.id limit 200",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(clinico)
    .bind(s.usuario)
    .bind(outra)
    .fetch_all(&mut **tx)
    .await?;
    let pessoas: Vec<Value> = l
        .into_iter()
        .map(|p| {
            let mut v = json!({
                "paciente": { "id": p.id, "nome": p.nome, "nascimento": p.nascimento },
                "entrou_em": p.entrou_em,
            });
            if clinico {
                v["ultima_avaliacao"] = json!(p.avaliacao);
                v["plano"] = json!(p.plano);
                v["rascunho"] = json!(p.rascunho);
            }
            v
        })
        .collect();
    let mut v = json!(g);
    v["pessoas"] = json!(pessoas);
    Ok(Json(v))
}

pub async fn ve(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, Permissao::VerFichaPaciente).await?;
    let g = mostra(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(g)
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    nome: String,
    onde: Option<String>,
    contato: Option<String>,
    telefone: Option<String>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let id = e.id.unwrap_or_else(novo_id);
    let novo = sqlx::query(
        "insert into grupos (clinica_id, id, nome, onde, contato, telefone, criado_por) values ($1, $2, $3, $4, $5, $6, $7) \
         on conflict do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(texto(&e.nome, "o nome do grupo", 2, 120)?)
    .bind(talvez(e.onde.as_deref(), "o lugar", 200)?)
    .bind(talvez(e.contato.as_deref(), "o contato", 120)?)
    .bind(telefone(e.telefone.as_deref())?)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if novo {
        auditoria::registra(&mut tx, &s, "criou_grupo", "grupo", Some(id), None).await?;
        eventos::publica(&mut tx, s.clinica.id, "grupo", id, 1).await?;
    }
    let g = mostra(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, g))
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudanca {
    versao: i32,
    nome: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    onde: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    contato: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    telefone: Option<Option<String>>,
    situacao: Option<String>,
}

/// Preso até o fim: ninguém encerra o grupo no meio de quem entra. Devolve a situação e a versão.
async fn trava(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<(String, i32)> {
    sqlx::query_as("select situacao, versao from grupos where clinica_id = $1 and id = $2 for update")
        .bind(s.clinica.id)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

fn aberto(situacao: &str) -> Resposta<()> {
    if situacao == "ativo" {
        Ok(())
    } else {
        Err(Erro::conflito("grupo_encerrado", "Este grupo foi encerrado. Deixe ativo de novo antes."))
    }
}

/// `(veio, valor)`: o que não veio fica como está, e o que veio vazio limpa.
#[allow(clippy::option_option, clippy::ref_option)]
pub fn campo(v: &Option<Option<String>>, nome: &str, ate: usize) -> Resposta<(bool, Option<String>)> {
    match v {
        Some(v) => Ok((true, talvez(v.as_deref(), nome, ate)?)),
        None => Ok((false, None)),
    }
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let nome = e.nome.as_deref().map(|n| texto(n, "o nome do grupo", 2, 120)).transpose()?;
    let qual = e.situacao.as_deref().map(situacao_certa).transpose()?;
    let onde = campo(&e.onde, "o lugar", 200)?;
    let contato = campo(&e.contato, "o contato", 120)?;
    let fone = (e.telefone.is_some(), telefone(e.telefone.as_ref().and_then(Option::as_deref))?);
    if trava(&mut tx, &s, id).await?.1 != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    sqlx::query(
        "update grupos set nome = coalesce($3, nome), situacao = coalesce($4, situacao), onde = case when $5 then $6 else onde end, \
             contato = case when $7 then $8 else contato end, telefone = case when $9 then $10 else telefone end, versao = versao + 1 \
         where clinica_id = $1 and id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(nome)
    .bind(qual)
    .bind(onde.0)
    .bind(onde.1)
    .bind(contato.0)
    .bind(contato.1)
    .bind(fone.0)
    .bind(fone.1)
    .execute(&mut *tx)
    .await?;
    auditoria::registra(&mut tx, &s, "mudou_grupo", "grupo", Some(id), None).await?;
    eventos::publica(&mut tx, s.clinica.id, "grupo", id, e.versao + 1).await?;
    let g = mostra(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(g)
}

#[derive(Deserialize)]
pub struct Entram {
    paciente_id: Option<Uuid>,
    #[serde(default)]
    ids: Vec<Uuid>,
}

/// Quem já está no grupo continua como estava.
pub async fn poe(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Entram>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let quem: BTreeSet<Uuid> = e.ids.into_iter().chain(e.paciente_id).collect();
    if quem.is_empty() {
        return Err(Erro::invalido("sem_pessoas", "Escolha pelo menos uma pessoa."));
    }
    let (situacao, versao) = trava(&mut tx, &s, id).await?;
    aberto(&situacao)?;
    let cheio =
        || Erro::conflito("grupo_cheio", format!("Cabem até {CABEM} pessoas num grupo. Divida em dois."));
    if quem.len() > CABEM {
        return Err(cheio());
    }
    let ids: Vec<Uuid> = quem.iter().map(|_| novo_id()).collect();
    // `existem` conta quem é desta clínica. As três partes veem o grupo como era antes: o total é a soma.
    let (existem, entraram, antes): (i64, i64, i64) = sqlx::query_as(
        "with q as (select p.id as paciente, u.id from unnest($3::uuid[], $4::uuid[]) u(id, paciente) \
                 join pacientes p on p.clinica_id = $1 and p.id = u.paciente and p.junto_de is null), \
             n as (insert into grupo_pessoas (clinica_id, id, grupo_id, paciente_id, posta_por) \
                 select $1, q.id, $2, q.paciente, $5 from q on conflict (clinica_id, grupo_id, paciente_id) do nothing returning 1) \
         select (select count(*) from q), (select count(*) from n), \
             (select count(*) from grupo_pessoas where clinica_id = $1 and grupo_id = $2)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(ids)
    .bind(quem.iter().copied().collect::<Vec<_>>())
    .bind(s.usuario)
    .fetch_one(&mut *tx)
    .await?;
    if usize::try_from(existem).ok() != Some(quem.len()) {
        return Err(Erro::NaoEncontrado);
    }
    if usize::try_from(entraram + antes).is_ok_and(|n| n > CABEM) {
        return Err(cheio());
    }
    if entraram > 0 {
        let quantas = Some(json!({ "pessoas": entraram }));
        auditoria::registra(&mut tx, &s, "entrou_no_grupo", "grupo", Some(id), quantas).await?;
        eventos::publica(&mut tx, s.clinica.id, "grupo", id, versao).await?;
    }
    let g = mostra(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(g)
}

pub async fn tira(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((id, paciente)): Caminho<(Uuid, Uuid)>,
) -> Resposta<StatusCode> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    let (_, versao) = trava(&mut tx, &s, id).await?;
    let saiu =
        sqlx::query("delete from grupo_pessoas where clinica_id = $1 and grupo_id = $2 and paciente_id = $3")
            .bind(s.clinica.id)
            .bind(id)
            .bind(paciente)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    if saiu == 0 {
        return Err(Erro::NaoEncontrado);
    }
    auditoria::registra(&mut tx, &s, "saiu_do_grupo", "grupo", Some(id), None).await?;
    eventos::publica(&mut tx, s.clinica.id, "grupo", id, versao).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Lote {
    modelo_id: Uuid,
    pessoas: Vec<Pedido>,
}

#[derive(Deserialize)]
pub struct Pedido {
    paciente_id: Uuid,
    /// Escolhido pela tela: o toque repetido não faz dois.
    plano_id: Uuid,
    kcal: Option<f64>,
}

#[derive(Serialize)]
struct Comecado {
    paciente: Value,
    plano_id: Uuid,
    kcal: Option<i32>,
    avisos: Vec<Aviso>,
}

/// De 5 em 5 g, que é como se serve. O que pesa menos vai de grama em grama, e a pitada fica como está.
fn porcao(gramas: f64, vezes: f64) -> f64 {
    let v = gramas * vezes;
    if gramas < 1.0 {
        gramas
    } else if v < 5.0 {
        v.round().max(1.0)
    } else {
        ((v / 5.0).round() * 5.0).min(20_000.0)
    }
}

/// A medida acompanha o peso: 4 colheres de 100 g viram 5 de 125 g.
fn medida(quantidade: Option<f64>, antes: f64, agora: f64) -> Option<f64> {
    quantidade.map(|q| arredonda(q * agora / antes, 2).clamp(0.01, 1000.0))
}

/// A mesma comida, com o peso de tudo na mesma proporção.
fn escala(l: &[Refeicao], vezes: f64) -> Vec<Refeicao> {
    let mut l = l.to_vec();
    for i in l.iter_mut().flat_map(|r| &mut r.itens) {
        let g = porcao(i.gramas, vezes);
        i.quantidade = medida(i.quantidade, i.gramas, g);
        i.gramas = g;
        for t in &mut i.trocas {
            let g = porcao(t.gramas, vezes);
            t.quantidade = medida(t.quantidade, t.gramas, g);
            t.gramas = g;
        }
    }
    l
}

/// A meta do modelo na mesma proporção, com a caloria que foi pedida.
fn meta(m: Option<Meta>, kcal: f64, vezes: f64) -> Meta {
    let v = |x: Option<f64>| x.map(|x| arredonda(x * vezes, 0));
    Meta {
        kcal: Some(kcal),
        proteina: m.and_then(|m| v(m.proteina)),
        carbo: m.and_then(|m| v(m.carbo)),
        gordura: m.and_then(|m| v(m.gordura)),
    }
}

fn confere(l: &[Pedido]) -> Resposta<()> {
    if l.is_empty() {
        return Err(Erro::invalido("sem_pessoas", "Escolha pelo menos uma pessoa."));
    }
    if l.len() > DE_UMA_VEZ {
        return Err(Erro::invalido("pessoas_demais", format!("Comece até {DE_UMA_VEZ} planos de uma vez.")));
    }
    let (pessoas, planos): (BTreeSet<_>, BTreeSet<_>) = l.iter().map(|p| (p.paciente_id, p.plano_id)).unzip();
    if pessoas.len() < l.len() || planos.len() < l.len() {
        return Err(Erro::invalido("pessoa_repetida", "Uma pessoa apareceu duas vezes. Deixe só uma."));
    }
    if l.iter().filter_map(|p| p.kcal).any(|k| !(500.0..=8000.0).contains(&k)) {
        return Err(Erro::invalido("kcal_invalida", "Escreva a energia do dia entre 500 e 8.000 kcal."));
    }
    Ok(())
}

/// Nome e alergias de quem está no grupo, das pessoas pedidas.
async fn do_grupo(
    tx: &mut Tx,
    s: &Sessao,
    grupo: Uuid,
    quem: &[Uuid],
) -> Resposta<HashMap<Uuid, (String, Vec<String>)>> {
    let l: Vec<(Uuid, String, Vec<String>)> = sqlx::query_as(
        "select p.id, coalesce(p.nome_social, p.nome), array(select a.substancia from alergias a \
             where a.clinica_id = p.clinica_id and a.paciente_id = p.id and a.retirada_em is null order by a.id) \
         from grupo_pessoas g join pacientes p on p.clinica_id = g.clinica_id and p.id = g.paciente_id \
         where g.clinica_id = $1 and g.grupo_id = $2 and g.paciente_id = any($3)",
    )
    .bind(s.clinica.id)
    .bind(grupo)
    .bind(quem)
    .fetch_all(&mut **tx)
    .await?;
    Ok(l.into_iter().map(|(p, nome, alergias)| (p, (nome, alergias))).collect())
}

/// Um rascunho por pessoa, a partir do modelo. A alergia da ficha que bate com um alimento é aviso: não tira nada do
/// plano nem barra ninguém.
pub async fn planos(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Lote>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, Permissao::EditarProntuario).await?;
    confere(&e.pessoas)?;
    let (situacao, _) = trava(&mut tx, &s, id).await?;
    aberto(&situacao)?;
    let modelo = acha(&mut tx, &s, e.modelo_id, false).await?;
    if modelo.paciente_id.is_some() {
        return Err(Erro::conflito(
            "nao_e_modelo",
            "Este plano é de uma pessoa. Guarde como modelo e use o modelo.",
        ));
    }
    let quem: Vec<Uuid> = e.pessoas.iter().map(|p| p.paciente_id).collect();
    let gente = do_grupo(&mut tx, &s, id, &quem).await?;
    let mut base = modelo.refeicoes.0;
    let d = Despensa::busca(&mut tx, &citados(&base)).await?;
    nomeia(&mut base, &d);
    let do_modelo = caloria(&base, &d).map(f64::from).filter(|k| *k > 0.0);
    if do_modelo.is_none() && e.pessoas.iter().any(|p| p.kcal.is_some()) {
        return Err(Erro::conflito(
            "modelo_sem_energia",
            "O modelo não tem energia para fazer a proporção. Ponha alimentos nele, ou comece sem dizer as calorias.",
        ));
    }
    let da_casa = modelo.meta.map(|m| m.0);
    let (mut feitos, mut metas, mut comidas) = (vec![], vec![], vec![]);
    for p in &e.pessoas {
        let (nome, alergias) = gente.get(&p.paciente_id).ok_or_else(|| {
            Erro::invalido("fora_do_grupo", "Uma das pessoas não está neste grupo. Ponha no grupo antes.")
        })?;
        let (refeicoes, meta) = match p.kcal.zip(do_modelo) {
            // Pediu o que o modelo já tem: vai igual, sem arredondar de novo.
            Some((k, m)) if (k - m).abs() < 0.5 => (base.clone(), Some(meta(da_casa, k, 1.0))),
            Some((k, m)) => (escala(&base, k / m), Some(meta(da_casa, k, k / m))),
            None => (base.clone(), da_casa),
        };
        feitos.push(Comecado {
            paciente: json!({ "id": p.paciente_id, "nome": nome }),
            plano_id: p.plano_id,
            kcal: caloria(&refeicoes, &d),
            avisos: avisos(&refeicoes, &d, alergias),
        });
        metas.push(meta.map(Jsonb));
        comidas.push(Jsonb(refeicoes));
    }
    let planos: Vec<Uuid> = feitos.iter().map(|p| p.plano_id).collect();
    let novos: Vec<Uuid> = sqlx::query_scalar(
        "insert into planos_alimentares (clinica_id, id, paciente_id, modelo, nome, meta, refeicoes, orientacoes, kcal, criado_por) \
         select $1, u.id, u.paciente, false, $2, u.meta, u.refeicoes, $3, u.kcal, $4 \
         from unnest($5::uuid[], $6::uuid[], $7::jsonb[], $8::jsonb[], $9::int[]) u(id, paciente, meta, refeicoes, kcal) \
         on conflict do nothing returning id",
    )
    .bind(s.clinica.id)
    .bind(&modelo.nome)
    .bind(&modelo.orientacoes)
    .bind(s.usuario)
    .bind(&planos)
    .bind(&quem)
    .bind(metas)
    .bind(comidas)
    .bind(feitos.iter().map(|p| p.kcal).collect::<Vec<_>>())
    .fetch_all(&mut *tx)
    .await
    .map_err(traduz)?;
    if novos.len() < planos.len() {
        repetido(&mut tx, &s, &planos, &quem).await?;
    }
    if !novos.is_empty() {
        anota(&mut tx, &s, id, &novos).await?;
        // A tela junta avisos seguidos: a turma inteira vira uma busca só.
        sqlx::query("select avisa('plano_alimentar', p, 1) from unnest($1::uuid[]) p")
            .bind(&novos)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("select anota_leitura($1, p) from unnest($2::uuid[]) p order by p")
        .bind(s.usuario)
        .bind(&quem)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "pessoas": feitos }))))
}

/// O toque repetido passa. O id que já é o plano de outra pessoa, não.
async fn repetido(tx: &mut Tx, s: &Sessao, planos: &[Uuid], quem: &[Uuid]) -> Resposta<()> {
    let certos: i64 = sqlx::query_scalar(
        "select count(*) from planos_alimentares p join unnest($2::uuid[], $3::uuid[]) u(id, paciente) \
             on u.id = p.id and u.paciente = p.paciente_id where p.clinica_id = $1",
    )
    .bind(s.clinica.id)
    .bind(planos)
    .bind(quem)
    .fetch_one(&mut **tx)
    .await?;
    if usize::try_from(certos).ok() == Some(planos.len()) {
        Ok(())
    } else {
        Err(Erro::conflito("plano_repetido", "Um destes planos já existe em outra ficha. Recarregue a tela."))
    }
}

/// A primeira linha dá nome ao passo, e o lote volta inteiro. Depois vem uma por plano, na ficha de cada pessoa.
async fn anota(tx: &mut Tx, s: &Sessao, grupo: Uuid, novos: &[Uuid]) -> Resposta<()> {
    let quantos = Some(json!({ "planos": novos.len() }));
    auditoria::registra(tx, s, "comecou_planos", "grupo", Some(grupo), quantos).await?;
    let ids: Vec<Uuid> = novos.iter().map(|_| novo_id()).collect();
    sqlx::query(
        "insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
         select $1, u.id, $2, 'criou_plano_alimentar', 'plano_alimentar', u.plano from unnest($3::uuid[], $4::uuid[]) u(id, plano)",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(ids)
    .bind(novos)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Gasto {
    id: Uuid,
    nome: String,
    quando: Option<Hora>,
    kcal: Option<f64>,
    repouso: Option<f64>,
    falta: Option<String>,
}

/// O gasto do dia que a última antropometria já calculou. É conta publicada, com a fonte junto, e não diz quanto a
/// pessoa deve comer: quem decide a meta é quem assina.
pub async fn metas(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, Permissao::VerProntuario).await?;
    sqlx::query("select 1 from grupos where clinica_id = $1 and id = $2")
        .bind(s.clinica.id)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let outra = nucleo::areas::de_outra(&mut tx, &s).await?.usuarios;
    let l: Vec<Gasto> = sqlx::query_as(
        "select p.id, coalesce(p.nome_social, p.nome) as nome, a.quando, (a.contas ->> 'gasto_dia')::float8 as kcal, \
             (a.contas ->> 'gasto_repouso')::float8 as repouso, a.faltou ->> 'gasto_dia' as falta, anota_leitura($3, p.id) as leu \
         from grupo_pessoas g join pacientes p on p.clinica_id = g.clinica_id and p.id = g.paciente_id \
         left join lateral (select a.quando, a.contas, a.faltou from avaliacoes a \
             where a.clinica_id = g.clinica_id and a.paciente_id = p.id and a.ficha = 'antropometria' and (a.feita_por = any($4)) is not true \
                 and not exists (select from atendimentos t where t.clinica_id = a.clinica_id and t.id = a.atendimento_id and t.enganado_em is not null) \
             order by a.quando desc, a.id desc limit 1) a on true \
         where g.clinica_id = $1 and g.grupo_id = $2 order by sem_acento(coalesce(p.nome_social, p.nome)), p.id limit 200",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .bind(outra)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens: Vec<Value> = l
        .into_iter()
        .map(|g| {
            let falta = g.kcal.is_none().then(|| match (g.quando, g.falta) {
                (None, _) => "Falta a avaliação de medidas.".to_owned(),
                (_, Some(f)) => f,
                _ => "A última avaliação não tem o gasto do dia.".to_owned(),
            });
            json!({
                "paciente": { "id": g.id, "nome": g.nome }, "quando": g.quando,
                "kcal": g.kcal, "repouso": g.repouso, "falta": falta,
            })
        })
        .collect();
    Ok(Json(json!({
        "itens": itens,
        "formula": "Gasto de repouso vezes o nível de atividade",
        "fonte": "FAO, OMS e UNU, Human energy requirements, 2001, com o repouso de Mifflin e St Jeor, 1990",
    })))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_porcao_fica_de_servir() {
        for (g, vezes, certo) in [
            (100.0, 1.25, 125.0),
            (120.0, 0.8, 95.0),
            (30.0, 0.1, 3.0),
            (4.0, 0.2, 1.0),
            // Pitada de sal não dobra porque a pessoa come mais.
            (0.5, 2.0, 0.5),
            (19_000.0, 2.0, 20_000.0),
        ] {
            assert_eq!(porcao(g, vezes), certo, "{g} vezes {vezes}");
        }
        assert_eq!(medida(Some(4.0), 100.0, 125.0), Some(5.0));
        assert_eq!(medida(None, 100.0, 125.0), None);
    }
}
