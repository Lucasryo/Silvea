//! A boca quando o prontuário era de outra pessoa. O que foi marcado naquele atendimento sai de uma arcada e, se há
//! pessoa certa, entra na outra. O que já estava nas duas, e o que mudou fora dele, fica.

use std::collections::{BTreeMap, BTreeSet};

use nucleo::{Resposta, Sessao, banco::Tx};
use serde_json::{Map, Value, json};
use uuid::Uuid;

/// Uma marca da boca, no menor pedaço que se muda sozinho: a face, a marca, a nota ou o passo do plano.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Onde {
    Face(String, String),
    Campo(String, String),
    Plano(u64),
}

impl Onde {
    fn dente(&self) -> String {
        match self {
            Self::Face(n, _) | Self::Campo(n, _) => n.clone(),
            Self::Plano(n) => n.to_string(),
        }
    }
}

type Marcas = BTreeMap<Onde, Value>;

#[derive(Debug, Clone, sqlx::FromRow)]
struct Versao {
    dentes: Value,
    plano: Value,
    /// Nasceu no atendimento que está saindo.
    dele: bool,
}

fn abre(dentes: &Value, plano: &Value) -> Marcas {
    let mut m = Marcas::new();
    for (n, d) in dentes.as_object().into_iter().flatten() {
        for (campo, v) in d.as_object().into_iter().flatten() {
            if campo == "f" {
                for (face, v) in v.as_object().into_iter().flatten() {
                    m.insert(Onde::Face(n.clone(), face.clone()), v.clone());
                }
            } else {
                m.insert(Onde::Campo(n.clone(), campo.clone()), v.clone());
            }
        }
    }
    for p in plano.as_array().into_iter().flatten() {
        if let Some(n) = p["n"].as_u64() {
            m.insert(Onde::Plano(n), p.clone());
        }
    }
    m
}

/// De volta à forma da tela. A ordem do plano é a de antes, e o que chegou vai para o fim. Cada passo tem o seu `id`.
fn fecha(m: &Marcas, ordem: &Value) -> (Value, Value) {
    let mut dentes: Map<String, Value> = Map::new();
    for (onde, v) in m {
        match onde {
            Onde::Face(n, face) => {
                let d = dentes.entry(n.clone()).or_insert_with(|| json!({}));
                if d.get("f").is_none() {
                    d["f"] = json!({});
                }
                d["f"][face] = v.clone();
            }
            Onde::Campo(n, campo) => {
                dentes.entry(n.clone()).or_insert_with(|| json!({}))[campo] = v.clone();
            }
            Onde::Plano(_) => {}
        }
    }
    let antes: Vec<u64> = ordem.as_array().into_iter().flatten().filter_map(|p| p["n"].as_u64()).collect();
    let novos = m.keys().filter_map(|o| match o {
        Onde::Plano(n) if !antes.contains(n) => Some(*n),
        _ => None,
    });
    let mut ids = BTreeSet::new();
    let mut plano = Vec::new();
    for n in antes.iter().copied().chain(novos) {
        let Some(p) = m.get(&Onde::Plano(n)) else { continue };
        let mut p = p.clone();
        if !ids.insert(p["id"].to_string()) {
            p["id"] = json!(Uuid::now_v7());
            ids.insert(p["id"].to_string());
        }
        plano.push(p);
    }
    (Value::Object(dentes), Value::Array(plano))
}

/// O que ficou diferente entre uma versão e a seguinte.
fn mudou(antes: &Marcas, depois: &Marcas) -> Vec<(Onde, Option<Value>)> {
    antes
        .keys()
        .chain(depois.keys().filter(|k| !antes.contains_key(k)))
        .filter(|k| antes.get(k) != depois.get(k))
        .map(|k| (k.clone(), depois.get(k).cloned()))
        .collect()
}

fn poe(m: &mut Marcas, onde: Onde, v: Option<Value>) {
    match v {
        Some(v) => m.insert(onde, v),
        None => m.remove(&onde),
    };
}

/// `versoes` começa na de antes do atendimento, em ordem. Volta a boca sem ele e o que ele deixou marcado.
fn separa(comeco: &Versao, versoes: &[Versao]) -> (Marcas, Marcas) {
    let mut antes = abre(&comeco.dentes, &comeco.plano);
    let mut sem = antes.clone();
    // De cada lugar em que o atendimento mexeu: como estava na primeira vez e como ficou na última.
    let mut dele: BTreeMap<Onde, (Option<Value>, Option<Value>)> = BTreeMap::new();
    for v in versoes {
        let agora = abre(&v.dentes, &v.plano);
        for (onde, valor) in mudou(&antes, &agora) {
            if v.dele {
                let era = antes.get(&onde).cloned();
                dele.entry(onde).or_insert((era, None)).1 = valor;
            } else {
                poe(&mut sem, onde, valor);
            }
        }
        antes = agora;
    }
    // Tirar uma marca diz respeito à boca que estava aberta. Na outra, só entra o que foi visto.
    let leva = dele.into_iter().filter(|(_, (era, ficou))| era != ficou);
    (sem, leva.filter_map(|(onde, (_, ficou))| ficou.map(|v| (onde, v))).collect())
}

fn junta(boca: &Marcas, leva: &Marcas) -> Marcas {
    let mut m = boca.clone();
    m.extend(leva.iter().map(|(k, v)| (k.clone(), v.clone())));
    m
}

/// `11`, `11 e 12`, `11, 12 e 46`.
pub fn lista<'a>(v: impl IntoIterator<Item = &'a str>) -> String {
    let v: Vec<&str> = v.into_iter().collect();
    match v.split_last() {
        Some((fim, resto)) if !resto.is_empty() => format!("{} e {fim}", resto.join(", ")),
        _ => v.concat(),
    }
}

#[derive(sqlx::FromRow)]
struct Guardada {
    paciente_id: Uuid,
    dentes: Value,
    plano: Value,
    orcamento_id: Option<Uuid>,
}

async fn guarda(
    tx: &mut Tx,
    s: &Sessao,
    atendimento: Uuid,
    de_quem: Uuid,
    (dentes, plano): (Value, Value),
) -> Resposta<()> {
    sqlx::query(
        "with a as (insert into arcadas (clinica_id, paciente_id, dentes, plano, mudada_por) values ($1, $2, $3, $4, $5) \
             on conflict (clinica_id, paciente_id) do update set dentes = $3, plano = $4, mudada_por = $5, mudada_em = now(), \
                 versao = arcadas.versao + 1 returning versao) \
         insert into arcada_versoes (clinica_id, paciente_id, versao, dentes, plano, usuario_id, atendimento_id) \
             select $1, $2, versao, $3, $4, $5, $6 from a",
    )
    .bind(s.clinica.id)
    .bind(de_quem)
    .bind(dentes)
    .bind(plano)
    .bind(s.usuario)
    .bind(atendimento)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Tira de `de` o que o atendimento marcou e, com `para`, põe na boca da pessoa certa. Volta o que aconteceu, em
/// frases, e nada quando o atendimento não mexeu na boca. Nenhuma versão some: as duas bocas ganham outra.
pub async fn separa_do_atendimento(
    tx: &mut Tx,
    s: &Sessao,
    atendimento: Uuid,
    de: (Uuid, &str),
    para: Option<(Uuid, &str)>,
) -> Resposta<Vec<String>> {
    let quem: Vec<Uuid> = [Some(de.0), para.map(|p| p.0)].into_iter().flatten().collect();
    let bocas = sqlx::query_as::<_, Guardada>(
        "select paciente_id, dentes, plano, orcamento_id from arcadas where paciente_id = any($1) order by paciente_id for update",
    )
    .bind(&quem)
    .fetch_all(&mut **tx)
    .await?;
    let boca = |q: Uuid| bocas.iter().find(|b| b.paciente_id == q);
    let Some(errada) = boca(de.0) else { return Ok(vec![]) };
    let mut versoes = sqlx::query_as::<_, Versao>(
        "with primeira as (select min(versao) as v from arcada_versoes where paciente_id = $1 and atendimento_id = $2) \
         select v.dentes, v.plano, v.atendimento_id is not distinct from $2 as dele from arcada_versoes v, primeira p \
         where v.paciente_id = $1 and v.versao >= coalesce((select max(x.versao) from arcada_versoes x \
             where x.paciente_id = $1 and x.versao < p.v), p.v) order by v.versao",
    )
    .bind(de.0)
    .bind(atendimento)
    .fetch_all(&mut **tx)
    .await?;
    // Sem versão anterior, a boca estava em branco quando o atendimento começou.
    let comeco = match versoes.first() {
        None => return Ok(vec![]),
        Some(v) if v.dele => Versao { dentes: json!({}), plano: json!([]), dele: false },
        Some(_) => versoes.remove(0),
    };
    let (sem, leva) = separa(&comeco, &versoes);
    let mut frases = vec![];
    if sem != abre(&errada.dentes, &errada.plano) {
        guarda(tx, s, atendimento, de.0, fecha(&sem, &errada.plano)).await?;
        frases.push(format!("A arcada de {} fica sem o que foi marcado neste atendimento.", de.1));
    }
    if let Some((id, nome)) = para.filter(|_| !leva.is_empty()) {
        let vazia = json!([]);
        let (tem, ordem) =
            boca(id).map_or_else(|| (Marcas::new(), &vazia), |b| (abre(&b.dentes, &b.plano), &b.plano));
        let junto = junta(&tem, &leva);
        if junto != tem {
            guarda(tx, s, atendimento, id, fecha(&junto, ordem)).await?;
        }
        let dentes: BTreeSet<String> = leva.keys().map(Onde::dente).collect();
        let (o, vai) = if dentes.len() == 1 { ("O dente", "vai") } else { ("Os dentes", "vão") };
        frases
            .push(format!("{o} {} {vai} para a arcada de {nome}.", lista(dentes.iter().map(String::as_str))));
    }
    if !frases.is_empty() {
        frases.extend(do_orcamento(tx, s, atendimento, errada.orcamento_id, de.1).await?);
    }
    Ok(frases)
}

/// O orçamento soma a boca de quem não era. O rascunho que nasceu ali, e que só tem o que veio da arcada, sai. O resto
/// já passou por outra mão: fica, e a pessoa fica sabendo.
async fn do_orcamento(
    tx: &mut Tx,
    s: &Sessao,
    atendimento: Uuid,
    orcamento: Option<Uuid>,
    nome: &str,
) -> Resposta<Option<String>> {
    let Some(id) = orcamento else { return Ok(None) };
    let (so_nosso, vale): (bool, bool) = sqlx::query_as(
        "select o.situacao = 'rascunho' and o.origem = 'arcada' and o.criado_em >= a.comecou_em \
                 and not exists (select from orcamento_itens i where i.orcamento_id = o.id and not i.detalhe ? 'tratamento'), \
             o.situacao in ('rascunho', 'enviado', 'fechado') \
         from orcamentos o, atendimentos a where o.id = $1 and a.id = $2 for update of o",
    )
    .bind(id)
    .bind(atendimento)
    .fetch_one(&mut **tx)
    .await?;
    if so_nosso {
        sqlx::query(
            "update orcamentos set situacao = 'cancelado', motivo = 'Era da boca de outra pessoa', versao = versao + 1 where id = $1",
        )
        .bind(id)
        .execute(&mut **tx)
        .await?;
        nucleo::eventos::publica(tx, s.clinica.id, "orcamento", id, 1).await?;
        return Ok(Some(format!("O orçamento em rascunho de {nome} é cancelado, porque saiu desta arcada.")));
    }
    Ok(vale.then(|| format!("O orçamento de {nome} fica como está. Confira os itens dele.")))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn v(dentes: Value, plano: Value, dele: bool) -> Versao {
        Versao { dentes, plano, dele }
    }
    fn boca(m: &Marcas) -> Value {
        fecha(m, &json!([])).0
    }

    #[test]
    fn sai_so_o_que_o_atendimento_marcou() {
        let comeco = v(json!({ "36": { "f": { "O": "carie" }, "nota": "Dói no frio" } }), json!([]), false);
        // Na mesma visita: uma face nova no dente que já tinha outra, um dente novo e um passo no plano.
        let nela = v(
            json!({ "36": { "f": { "O": "carie", "D": "carie" }, "nota": "Dói no frio" }, "21": { "trinca": 1 } }),
            json!([{ "id": 1, "n": 21, "k": "coroa" }]),
            true,
        );
        // Depois, fora dela, alguém marcou o 11.
        let fora = v(
            json!({ "11": { "falta": 1 }, "36": { "f": { "O": "carie", "D": "carie" }, "nota": "Dói no frio" }, "21": { "trinca": 1 } }),
            json!([{ "id": 1, "n": 21, "k": "coroa" }]),
            false,
        );
        let (sem, leva) = separa(&comeco, &[nela, fora]);
        assert_eq!(
            boca(&sem),
            json!({ "11": { "falta": 1 }, "36": { "f": { "O": "carie" }, "nota": "Dói no frio" } })
        );
        assert_eq!(boca(&leva), json!({ "21": { "trinca": 1 }, "36": { "f": { "D": "carie" } } }));
        // Na outra boca, o que já havia continua, também no mesmo dente.
        let outra = json!({ "36": { "f": { "M": "rest" } } });
        let plano = json!([{ "id": 1, "n": 46, "k": "canal" }]);
        let (dentes, plano) = fecha(&junta(&abre(&outra, &plano), &leva), &plano);
        assert_eq!(dentes, json!({ "21": { "trinca": 1 }, "36": { "f": { "D": "carie", "M": "rest" } } }));
        assert_eq!((plano[0]["n"].as_u64(), plano[1]["n"].as_u64()), (Some(46), Some(21)));
        assert_ne!(plano[0]["id"], plano[1]["id"], "cada passo com o seu");
    }

    #[test]
    fn o_que_foi_marcado_e_desfeito_nao_anda() {
        let vazia = v(json!({}), json!([]), false);
        let marcou = v(json!({ "46": { "canal": 1 } }), json!([]), true);
        let desfez = v(json!({}), json!([]), true);
        let (sem, leva) = separa(&vazia, &[marcou.clone(), desfez.clone()]);
        assert!(sem.is_empty() && leva.is_empty());
        // Refeito, volta a contar.
        let (sem, leva) = separa(&vazia, &[marcou.clone(), desfez, marcou]);
        assert!(sem.is_empty());
        assert_eq!(boca(&leva), json!({ "46": { "canal": 1 } }));
    }

    #[test]
    fn marca_tirada_volta_para_a_boca_certa_e_nao_mexe_na_outra() {
        let comeco = v(json!({ "36": { "f": { "O": "carie" } } }), json!([]), false);
        let tratou = v(json!({ "36": { "f": { "O": "rest" } } }), json!([]), true);
        let tirou = v(json!({}), json!([]), true);
        let (sem, leva) = separa(&comeco, std::slice::from_ref(&tratou));
        assert_eq!(boca(&sem), comeco.dentes);
        assert_eq!(boca(&leva), json!({ "36": { "f": { "O": "rest" } } }));
        let (sem, leva) = separa(&comeco, &[tratou, tirou]);
        assert_eq!(boca(&sem), comeco.dentes);
        assert!(leva.is_empty());
    }

    #[test]
    fn a_lista_de_dentes_se_le() {
        let l = |v: &[&str]| lista(v.iter().copied());
        assert_eq!(
            (l(&["46"]), l(&["36", "46"]), l(&["11", "36", "46"])),
            ("46".into(), "36 e 46".into(), "11, 36 e 46".into())
        );
    }
}
